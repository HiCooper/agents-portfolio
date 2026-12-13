use anyhow::{Result, bail};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::decide::load_decision;
use crate::commands::emit_json;
use crate::db;
use crate::render;

pub const OUTCOME_STATUSES: [&str; 4] = ["success", "failure", "partial", "reverted"];
pub const CORRECTNESS: [&str; 3] = ["yes", "no", "unknown"];
pub const MAX_LINKS: usize = 20;

fn trimmed(value: Option<&str>) -> Value {
    match value.map(str::trim).filter(|value| !value.is_empty()) {
        Some(value) => json!(value),
        None => Value::Null,
    }
}

pub fn artifacts(
    task: Option<&str>,
    pr: Option<&str>,
    commit: Option<&str>,
    links: &[String],
) -> Result<Value> {
    let links: Vec<&str> = links
        .iter()
        .map(|link| link.trim())
        .filter(|link| !link.is_empty())
        .collect();
    if links.len() > MAX_LINKS {
        bail!(
            "at most {MAX_LINKS} --link values are allowed, got {}",
            links.len()
        );
    }
    Ok(json!({
        "task": trimmed(task),
        "pr": trimmed(pr),
        "commit": trimmed(commit),
        "links": links,
    }))
}

#[allow(clippy::too_many_arguments)]
pub fn run(
    cli: &Cli,
    conn: &mut Connection,
    decision_id: &str,
    status: &str,
    evidence: &str,
    correct: Option<&str>,
    note: Option<&str>,
    task: Option<&str>,
    pr: Option<&str>,
    commit: Option<&str>,
    links: &[String],
) -> Result<i32> {
    if !OUTCOME_STATUSES.contains(&status) {
        bail!("status must be one of {OUTCOME_STATUSES:?}, got {status:?}");
    }
    let correct = correct.unwrap_or("unknown");
    if !CORRECTNESS.contains(&correct) {
        bail!("correct must be one of {CORRECTNESS:?}, got {correct:?}");
    }
    let evidence = evidence.trim();
    if evidence.is_empty() {
        bail!("evidence must not be empty");
    }
    let note = note.map(str::trim).filter(|value| !value.is_empty());
    let artifacts = artifacts(task, pr, commit, links)?;

    let tx = conn.transaction()?;
    let decision = load_decision(&tx, decision_id)?;
    let decision_status = decision
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if decision_status != "decided" {
        bail!(
            "decision {decision_id} is {decision_status}; only decided decisions can record an outcome"
        );
    }

    let option_id = decision
        .pointer("/decided/option_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let recommended_option_id = decision
        .pointer("/recommendation/option_id")
        .and_then(Value::as_str)
        .map(str::to_string);
    let human_override = match (&option_id, &recommended_option_id) {
        (Some(actual), Some(recommended)) => Some(actual != recommended),
        _ => None,
    };
    let recommendation_correct = match correct {
        "yes" => Value::Bool(true),
        "no" => Value::Bool(false),
        _ => Value::Null,
    };
    let correctness_source = if correct == "unknown" {
        Value::Null
    } else {
        json!("human")
    };

    let outcome = json!({
        "status": status,
        "recorded_at": db::now_iso(),
        "evidence": evidence,
        "recommendation_correct": recommendation_correct,
        "correctness_source": correctness_source,
        "note": note,
        "option_id": option_id,
        "recommended_option_id": recommended_option_id,
        "human_override": human_override,
        "auto_applied": false,
        "artifacts": artifacts,
    });

    let changed = tx.execute(
        "UPDATE decisions SET outcome_json = ?2, updated_at = ?3
         WHERE id = ?1 AND status = 'decided'",
        params![decision_id, outcome.to_string(), db::now_iso()],
    )?;
    if changed == 0 {
        bail!("decision {decision_id} is no longer decided; refusing to record an outcome");
    }
    db::log_event(
        &tx,
        "outcome",
        "decision",
        Some(decision_id),
        json!({
            "status": status,
            "recommendation_correct": recommendation_correct,
            "human_override": human_override,
        }),
    )?;
    tx.commit()?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "decision_id": decision_id,
            "outcome": outcome,
        }));
    } else {
        println!("{}", render::outcome(decision_id, &outcome));
    }
    Ok(0)
}
