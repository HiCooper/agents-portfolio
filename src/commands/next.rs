use anyhow::Result;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::decision_from_row;
use crate::planner::{self, Candidate, cost_rank, priority_rank};
use crate::render;

pub fn run(cli: &Cli, conn: &mut Connection, peek: bool) -> Result<i32> {
    let config = db::config(conn)?;
    let now = db::now();
    let batch = today_batch(conn, &config, now, peek)?;
    if cli.json {
        match &batch {
            Some(batch) => emit_json(&json!({"ok": true, "next_batch": batch})),
            None => emit_json(&json!({
                "ok": true,
                "quiet": true,
                "message": "No decisions; protect the time."
            })),
        }
    } else {
        let view = match &batch {
            Some(batch) => json!({
                "ok": true,
                "next_batch": batch,
                "quiet": false
            }),
            None => json!({
                "ok": true,
                "quiet": true,
                "message": "No decisions; protect the time."
            }),
        };
        println!("{}", render::next(&view));
    }
    Ok(0)
}

/// The batch a page/CLI should show right now.
///
/// Continuity first: an `active` batch (a human already handled one card), then
/// the newest `planned` batch, is resumed with its remaining open/deferred
/// cards. Only when nothing is in flight is a new batch planned. `peek` never
/// writes; non-peek reuse stamps ownership and cleans duplicate planned rows.
pub fn today_batch(
    conn: &Connection,
    config: &Value,
    now: chrono::DateTime<chrono::FixedOffset>,
    peek: bool,
) -> Result<Option<Value>> {
    if let Some(batch) = current_batch(conn, config, now)? {
        if !peek {
            let batch_id = batch
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();
            let decision_ids: Vec<String> = batch
                .get("decision_ids")
                .and_then(Value::as_array)
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default();
            stamp_current_batch(conn, &batch_id, &decision_ids)?;
        }
        return Ok(Some(batch));
    }
    if peek {
        peek_next_batch(conn, config, now)
    } else {
        plan_next_batch(conn, config, now)
    }
}

/// Resume an in-flight batch without writing. Selection is deterministic:
/// `active` before `planned`; within the same status the newest
/// `(date, window, id)` wins. A card only counts toward the batch that owns it
/// (`decisions.batch_id`), so a stale planned row cannot pull old cards back.
pub fn current_batch(
    conn: &Connection,
    config: &Value,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> Result<Option<Value>> {
    let focus_only_p0 = focus_active(conn, now)?;
    let mut stmt = conn.prepare(
        "SELECT * FROM batches
         WHERE type = 'decision' AND status IN ('active','planned')
         ORDER BY id",
    )?;
    let batches = stmt
        .query_map([], crate::models::batch_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut chosen: Option<(BatchRank, Value)> = None;
    for batch in batches {
        let batch_id = batch
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let ids: Vec<String> = batch
            .get("decision_ids")
            .and_then(Value::as_array)
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let mut cards = Vec::new();
        for id in &ids {
            if let Some(card) = load_remaining_card(conn, id, &batch_id)? {
                cards.push(card);
            }
        }
        if cards.is_empty() {
            continue;
        }
        if focus_only_p0
            && cards
                .iter()
                .any(|card| card.get("priority").and_then(Value::as_str) != Some("P0"))
        {
            // A focus window narrows the plan; let the planner rebuild it.
            continue;
        }
        let rank = BatchRank::new(&batch, config);
        let better = chosen
            .as_ref()
            .map(|(current, _)| rank.is_better_than(current))
            .unwrap_or(true);
        if better {
            chosen = Some((rank, with_remaining(batch, cards)));
        }
    }
    Ok(chosen.map(|(_, batch)| batch))
}

/// A card belongs to the batch its `batch_id` points at. Cards owned by another
/// batch (or by a paused/queued project) are not "remaining" here.
fn load_remaining_card(conn: &Connection, id: &str, batch_id: &str) -> Result<Option<Value>> {
    let card = conn
        .query_row(
            "SELECT d.* FROM decisions d
             JOIN projects p ON p.id = d.project_id
             WHERE d.id = ?1
               AND d.status IN ('open','deferred')
               AND p.status = 'active'
               AND (d.batch_id IS NULL OR d.batch_id = ?2)",
            params![id, batch_id],
            decision_from_row,
        )
        .optional()?;
    Ok(card)
}

fn with_remaining(mut batch: Value, cards: Vec<Value>) -> Value {
    let ids: Vec<String> = cards
        .iter()
        .filter_map(|card| card.get("id").and_then(Value::as_str).map(str::to_string))
        .collect();
    batch["decision_ids"] = json!(ids);
    batch["decisions"] = Value::Array(cards);
    batch
}

fn stamp_current_batch(conn: &Connection, batch_id: &str, decision_ids: &[String]) -> Result<()> {
    for id in decision_ids {
        conn.execute(
            "UPDATE decisions SET batch_id = ?2
             WHERE id = ?1 AND status IN ('open','deferred')",
            params![id, batch_id],
        )?;
    }
    detach_from_other_planned_batches(conn, batch_id, decision_ids)
}

struct BatchRank {
    status: u8,
    date: String,
    window: usize,
    id: String,
}

impl BatchRank {
    fn new(batch: &Value, config: &Value) -> Self {
        let status = if batch.get("status").and_then(Value::as_str) == Some("active") {
            0
        } else {
            1
        };
        let window = batch
            .get("window")
            .and_then(Value::as_str)
            .unwrap_or_default();
        Self {
            status,
            date: batch
                .get("date")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
            window: window_rank(window, config),
            id: batch
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string(),
        }
    }

    fn is_better_than(&self, other: &Self) -> bool {
        if self.status != other.status {
            return self.status < other.status;
        }
        if self.date != other.date {
            return self.date > other.date;
        }
        if self.window != other.window {
            return self.window > other.window;
        }
        self.id > other.id
    }
}

fn window_rank(window: &str, config: &Value) -> usize {
    let times = db::config_strings(config, "window_times");
    if let Some(index) = times.iter().position(|time| time == window) {
        return index;
    }
    if window == "next" {
        times.len()
    } else {
        times.len() + 1
    }
}

/// Plan or reuse the next decision batch. Writes a planned batch row.
pub fn plan_next_batch(
    conn: &Connection,
    config: &Value,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> Result<Option<Value>> {
    let focus_active = focus_active(conn, now)?;
    let entries = collect_candidates(conn, now)?;
    let candidates: Vec<Candidate> = entries
        .iter()
        .map(|(_, candidate)| candidate.clone())
        .collect();

    let max_cards = db::config_i64(config, "max_cards_per_window", 3).max(1) as usize;
    let Some((project_id, decision_ids)) = planner::plan_batch(candidates, focus_active, max_cards)
    else {
        return Ok(None);
    };

    let date = now.date_naive().to_string();
    let window_times = db::config_strings(config, "window_times");
    let decision_windows = db::config_i64(config, "decision_windows", 4).max(1) as usize;
    let window = planner::next_window(now, &window_times, decision_windows);
    let decision_ids_json = json!(decision_ids).to_string();
    let project_ids_json = json!([project_id]).to_string();

    let existing: Option<String> = conn
        .query_row(
            "SELECT id FROM batches
             WHERE date = ?1 AND window = ?2 AND type = 'decision' AND status = 'planned'
             ORDER BY id LIMIT 1",
            params![date, window],
            |row| row.get(0),
        )
        .optional()?;

    let old_decision_ids: Vec<String> = match &existing {
        Some(id) => {
            let raw: Option<String> = conn
                .query_row(
                    "SELECT decision_ids_json FROM batches WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            raw.and_then(|value| serde_json::from_str::<Value>(&value).ok())
                .and_then(|value| value.as_array().cloned())
                .map(|items| {
                    items
                        .iter()
                        .filter_map(Value::as_str)
                        .map(str::to_string)
                        .collect()
                })
                .unwrap_or_default()
        }
        None => Vec::new(),
    };

    let batch_id = match &existing {
        Some(id) => {
            conn.execute(
                "UPDATE batches SET project_ids_json = ?2, decision_ids_json = ?3 WHERE id = ?1",
                params![id, project_ids_json, decision_ids_json],
            )?;
            id.clone()
        }
        None => {
            let id = db::batch_id(conn, &date)?;
            let is_demo: i64 = conn.query_row(
                "SELECT is_demo FROM projects WHERE id = ?1",
                params![project_id],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO batches(
                    id, date, window, type, status, project_ids_json,
                    decision_ids_json, is_demo
                 ) VALUES(?1, ?2, ?3, 'decision', 'planned', ?4, ?5, ?6)",
                params![
                    id,
                    date,
                    window,
                    project_ids_json,
                    decision_ids_json,
                    is_demo
                ],
            )?;
            db::log_event(
                conn,
                "batch.plan",
                "batch",
                Some(&id),
                json!({"project_ids": [project_id], "decision_ids": decision_ids.clone()}),
            )?;
            id
        }
    };

    // Remove these cards from other planned batches so a stale window does not
    // keep claiming them (and cannot double-count windows when decided).
    detach_from_other_planned_batches(conn, &batch_id, &decision_ids)?;

    // A reused planned batch may shrink: release open/deferred cards that no
    // longer belong to it, then stamp the current membership.
    for old in &old_decision_ids {
        if !decision_ids.iter().any(|id| id == old) {
            conn.execute(
                "UPDATE decisions SET batch_id = NULL
                 WHERE id = ?1 AND batch_id = ?2 AND status IN ('open','deferred')",
                params![old, batch_id],
            )?;
        }
    }
    for id in &decision_ids {
        conn.execute(
            "UPDATE decisions SET batch_id = ?2
             WHERE id = ?1 AND status IN ('open','deferred')",
            params![id, batch_id],
        )?;
    }

    let batch = conn.query_row(
        "SELECT * FROM batches WHERE id = ?1",
        params![batch_id],
        crate::models::batch_from_row,
    )?;
    let mut decisions = Vec::new();
    for id in &decision_ids {
        let decision = conn
            .query_row(
                "SELECT * FROM decisions WHERE id = ?1",
                params![id],
                decision_from_row,
            )
            .optional()?;
        if let Some(decision) = decision {
            decisions.push(decision);
        }
    }
    let mut batch = batch;
    batch["decisions"] = json!(decisions);
    Ok(Some(batch))
}

/// Read-only version of `plan_next_batch`: identical selection, but no batch
/// upsert, no `decisions.batch_id` stamping, no attention row and no events.
/// Used by `cs today --peek`, `cs next --peek` and the cockpit refresh loop.
pub fn peek_next_batch(
    conn: &Connection,
    config: &Value,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> Result<Option<Value>> {
    let focus_active = focus_active(conn, now)?;
    let entries = collect_candidates(conn, now)?;
    let candidates: Vec<Candidate> = entries
        .iter()
        .map(|(_, candidate)| candidate.clone())
        .collect();

    let max_cards = db::config_i64(config, "max_cards_per_window", 3).max(1) as usize;
    let Some((project_id, decision_ids)) = planner::plan_batch(candidates, focus_active, max_cards)
    else {
        return Ok(None);
    };

    let decisions: Vec<Value> = decision_ids
        .iter()
        .filter_map(|id| {
            entries
                .iter()
                .find(|(decision, _)| {
                    decision.get("id").and_then(Value::as_str) == Some(id.as_str())
                })
                .map(|(decision, _)| decision.clone())
        })
        .collect();

    let window_times = db::config_strings(config, "window_times");
    let decision_windows = db::config_i64(config, "decision_windows", 4).max(1) as usize;
    let window = planner::next_window(now, &window_times, decision_windows);
    Ok(Some(json!({
        "id": Value::Null,
        "date": now.date_naive().to_string(),
        "window": window,
        "type": "decision",
        "status": "planned",
        "project_ids": [project_id],
        "decision_ids": decision_ids,
        "human_minutes": Value::Null,
        "outcome": Value::Null,
        "is_demo": false,
        "decisions": decisions
    })))
}

fn focus_active(conn: &Connection, now: chrono::DateTime<chrono::FixedOffset>) -> Result<bool> {
    let focus_until = db::get_meta(conn, "focus_until")?.unwrap_or_default();
    Ok(!focus_until.trim().is_empty()
        && db::parse_iso(&focus_until)
            .map(|until| until > now)
            .unwrap_or(false))
}

/// Open/deferred candidates from active projects, paired with their planner key.
fn collect_candidates(
    conn: &Connection,
    now: chrono::DateTime<chrono::FixedOffset>,
) -> Result<Vec<(Value, Candidate)>> {
    // Only active projects feed the planner. Paused/queued/archived decisions
    // stay in the database and re-enter candidates after `project resume`.
    let mut stmt = conn.prepare(
        "SELECT d.* FROM decisions d
         JOIN projects p ON p.id = d.project_id
         WHERE d.status IN ('open','deferred') AND p.status = 'active'
         ORDER BY d.id",
    )?;
    let rows = stmt
        .query_map([], decision_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut entries = Vec::new();
    for decision in rows {
        let status = decision
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let deadline = decision
            .get("deadline")
            .and_then(Value::as_str)
            .and_then(|raw| db::parse_iso(raw).ok());
        if status == "deferred" {
            match deadline {
                Some(value) if value <= now => {}
                _ => continue,
            }
        }
        let id = decision
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let project_id = decision
            .get("project_id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let candidate = Candidate {
            id,
            project_id,
            priority: priority_rank(
                decision
                    .get("priority")
                    .and_then(Value::as_str)
                    .unwrap_or("P3"),
            ),
            deadline,
            cost_of_delay: cost_rank(
                decision
                    .get("cost_of_delay")
                    .and_then(Value::as_str)
                    .unwrap_or("low"),
            ),
            created_at: decision
                .get("created_at")
                .and_then(Value::as_str)
                .and_then(|raw| db::parse_iso(raw).ok())
                .unwrap_or(now),
        };
        entries.push((decision, candidate));
    }
    Ok(entries)
}

/// Planned batches are mutable views of the next window. When cards move to a
/// new/reused batch, drop them from every other planned batch; empty leftovers
/// are marked `skipped` so they no longer look actionable.
fn detach_from_other_planned_batches(
    conn: &Connection,
    current_batch_id: &str,
    decision_ids: &[String],
) -> Result<()> {
    let mut stmt = conn.prepare(
        "SELECT id, decision_ids_json FROM batches
         WHERE type = 'decision' AND status = 'planned' AND id != ?1",
    )?;
    let rows = stmt
        .query_map(params![current_batch_id], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    for (batch_id, raw) in rows {
        let old: Vec<String> = serde_json::from_str::<Value>(&raw)
            .ok()
            .and_then(|value| value.as_array().cloned())
            .map(|items| {
                items
                    .iter()
                    .filter_map(Value::as_str)
                    .map(str::to_string)
                    .collect()
            })
            .unwrap_or_default();
        let remaining: Vec<String> = old
            .iter()
            .filter(|id| !decision_ids.iter().any(|moved| moved == *id))
            .cloned()
            .collect();
        if remaining.len() == old.len() {
            continue;
        }
        if remaining.is_empty() {
            conn.execute(
                "UPDATE batches
                 SET status = 'skipped', decision_ids_json = '[]', project_ids_json = '[]'
                 WHERE id = ?1",
                params![batch_id],
            )?;
            db::log_event(
                conn,
                "batch.skip",
                "batch",
                Some(&batch_id),
                json!({"reason": "cards moved to a newer planned batch"}),
            )?;
        } else {
            conn.execute(
                "UPDATE batches SET decision_ids_json = ?2 WHERE id = ?1",
                params![batch_id, json!(remaining).to_string()],
            )?;
        }
    }
    Ok(())
}
