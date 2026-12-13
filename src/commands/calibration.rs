use std::collections::BTreeMap;

use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::render;

const BUCKETS: [&str; 4] = ["0-59", "60-79", "80-100", "unknown"];

#[derive(Default)]
struct Stats {
    decided: i64,
    with_outcome: i64,
    success: i64,
    failure: i64,
    partial: i64,
    reverted: i64,
    correct: i64,
    incorrect: i64,
    unknown: i64,
    override_true: i64,
    override_known: i64,
    auto_applied: i64,
}

impl Stats {
    fn add(&mut self, outcome: Option<&Value>) {
        self.decided += 1;
        let Some(outcome) = outcome else {
            return;
        };
        if !outcome.is_object() {
            return;
        }
        self.with_outcome += 1;
        match outcome.get("status").and_then(Value::as_str) {
            Some("success") => self.success += 1,
            Some("failure") => self.failure += 1,
            Some("partial") => self.partial += 1,
            Some("reverted") => self.reverted += 1,
            _ => {}
        }
        match outcome.get("recommendation_correct") {
            Some(Value::Bool(true)) => self.correct += 1,
            Some(Value::Bool(false)) => self.incorrect += 1,
            _ => self.unknown += 1,
        }
        if let Some(Value::Bool(value)) = outcome.get("human_override") {
            self.override_known += 1;
            if *value {
                self.override_true += 1;
            }
        }
        if outcome.get("auto_applied").and_then(Value::as_bool) == Some(true) {
            self.auto_applied += 1;
        }
    }

    fn to_json(&self) -> Value {
        json!({
            "decided": self.decided,
            "with_outcome": self.with_outcome,
            "success": self.success,
            "failure": self.failure,
            "partial": self.partial,
            "reverted": self.reverted,
            "correct": self.correct,
            "incorrect": self.incorrect,
            "unknown": self.unknown,
            "accuracy": ratio(self.correct, self.correct + self.incorrect),
            "override_rate": ratio(self.override_true, self.override_known),
            "rework_rate": ratio(self.reverted, self.with_outcome),
            "auto_applied": self.auto_applied,
        })
    }
}

fn ratio(numerator: i64, denominator: i64) -> Value {
    if denominator == 0 {
        Value::Null
    } else {
        json!((numerator as f64 / denominator as f64 * 1000.0).round() / 1000.0)
    }
}

fn bucket_of(confidence: Option<i64>) -> usize {
    match confidence {
        Some(value) if value < 60 => 0,
        Some(value) if value <= 79 => 1,
        Some(value) if value <= 100 => 2,
        _ => 3,
    }
}

pub fn run(cli: &Cli, conn: &Connection, project: Option<&str>) -> Result<i32> {
    let view = compute(conn, project)?;
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::calibration(&view));
    }
    Ok(0)
}

/// Read-only calibration over all decided decisions (optionally one project).
pub fn compute(conn: &Connection, project: Option<&str>) -> Result<Value> {
    if let Some(project_id) = project {
        let exists: Option<String> = conn
            .query_row(
                "SELECT id FROM projects WHERE id = ?1",
                params![project_id],
                |row| row.get(0),
            )
            .optional()?;
        if exists.is_none() {
            bail!("project not found: {project_id}");
        }
    }

    let sql = if project.is_some() {
        "SELECT class, recommendation_json, outcome_json FROM decisions
         WHERE status = 'decided' AND project_id = ?1"
    } else {
        "SELECT class, recommendation_json, outcome_json FROM decisions
         WHERE status = 'decided'"
    };
    let mut rows = Vec::new();
    {
        let mut stmt = conn.prepare(sql)?;
        let map_row = |row: &rusqlite::Row<'_>| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, Option<String>>(2)?,
            ))
        };
        match project {
            Some(project_id) => {
                let iter = stmt.query_map(params![project_id], map_row)?;
                for row in iter {
                    rows.push(row?);
                }
            }
            None => {
                let iter = stmt.query_map([], map_row)?;
                for row in iter {
                    rows.push(row?);
                }
            }
        }
    }

    let mut overall = Stats::default();
    let mut classes: BTreeMap<String, Stats> = BTreeMap::new();
    let mut buckets: [Stats; 4] = std::array::from_fn(|_| Stats::default());

    for (class, recommendation_raw, outcome_raw) in rows {
        let recommendation = db_parse(&recommendation_raw);
        let outcome = outcome_raw
            .as_deref()
            .map(db_parse)
            .filter(Value::is_object);
        let confidence = recommendation.get("confidence").and_then(Value::as_i64);

        overall.add(outcome.as_ref());
        classes.entry(class).or_default().add(outcome.as_ref());
        buckets[bucket_of(confidence)].add(outcome.as_ref());
    }

    let classes_json: Vec<Value> = classes
        .into_iter()
        .map(|(class, stats)| {
            let mut value = stats.to_json();
            value["class"] = json!(class);
            value
        })
        .collect();
    let buckets_json: Vec<Value> = buckets
        .iter()
        .enumerate()
        .map(|(index, stats)| {
            let mut value = stats.to_json();
            value["bucket"] = json!(BUCKETS[index]);
            value
        })
        .collect();

    Ok(json!({
        "ok": true,
        "overall": overall.to_json(),
        "classes": classes_json,
        "confidence_buckets": buckets_json,
    }))
}

fn db_parse(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or(Value::Null)
}
