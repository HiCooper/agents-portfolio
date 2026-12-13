use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::{batch_from_row, decision_from_row};
use crate::render;

pub fn run(
    cli: &Cli,
    conn: &mut Connection,
    decision_id: &str,
    option_id: &str,
    note: Option<&str>,
) -> Result<i32> {
    let tx = conn.transaction()?;
    let decision = load_decision(&tx, decision_id)?;
    let status = decision
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if !matches!(status.as_str(), "open" | "deferred") {
        bail!("decision {decision_id} is {status}; only open or deferred decisions can be decided");
    }
    let options = decision
        .get("options")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let valid_ids: Vec<String> = options
        .iter()
        .filter_map(|option| option.get("id").and_then(Value::as_str))
        .map(str::to_string)
        .collect();
    if !valid_ids.iter().any(|id| id == option_id) {
        bail!(
            "option {option_id:?} is not valid for decision {decision_id}; options: {}",
            valid_ids.join(", ")
        );
    }

    let now = db::now_iso();
    let decided = json!({
        "option_id": option_id,
        "decided_at": now,
        "decided_by": "human",
        "rationale": note,
    });
    tx.execute(
        "UPDATE decisions SET status = 'decided', decided_json = ?2, updated_at = ?3 WHERE id = ?1",
        params![decision_id, decided.to_string(), now],
    )?;
    let new_windows = sync_batches_for_decision(&tx, decision_id)?;

    let config = db::config(&tx)?;
    let date = db::today();
    let mut attention = db::load_attention(&tx, &date, &config)?;
    attention.cards_used += 1;
    let project_id = decision
        .get("project_id")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    let was_known_project = attention.cards_by_project.contains_key(&project_id);
    let counter = attention
        .cards_by_project
        .entry(project_id.clone())
        .or_insert_with(|| json!(0));
    *counter = json!(counter.as_i64().unwrap_or(0) + 1);
    if !was_known_project {
        attention.context_switches += 1;
    }
    attention.windows_used += new_windows;
    let minutes = decision
        .get("display")
        .and_then(|display| display.get("time_to_decide_minutes"))
        .and_then(Value::as_i64)
        .unwrap_or(0);
    attention.human_minutes += minutes;
    db::save_attention(&tx, &date, &mut attention, &config)?;

    db::log_event(
        &tx,
        "decide",
        "decision",
        Some(decision_id),
        json!({"project_id": project_id, "option_id": option_id}),
    )?;
    tx.commit()?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "decision": {"id": decision_id, "status": "decided", "decided": decided},
            "attention": attention.to_json()
        }));
    } else {
        println!(
            "{}",
            render::decide(decision_id, option_id, Some(&attention.to_json()))
        );
    }
    Ok(0)
}

pub fn load_decision(conn: &Connection, decision_id: &str) -> Result<Value> {
    let decision = conn
        .query_row(
            "SELECT * FROM decisions WHERE id = ?1",
            params![decision_id],
            decision_from_row,
        )
        .optional()?;
    decision.ok_or_else(|| anyhow::anyhow!("decision not found: {decision_id}"))
}

/// Mark the batch referenced by `decisions.batch_id` (falling back to a scan
/// for legacy rows without a batch_id) as active or done.
///
/// Returns how many batches moved out of `planned`, capped at 1: one human
/// decision must consume at most one attention window even when stale planned
/// batches still mention the same card.
pub fn sync_batches_for_decision(conn: &Connection, decision_id: &str) -> Result<i64> {
    let batch_id: Option<String> = conn
        .query_row(
            "SELECT batch_id FROM decisions WHERE id = ?1",
            params![decision_id],
            |row| row.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten();

    let batches = match &batch_id {
        Some(id) => {
            let batch = conn
                .query_row(
                    "SELECT * FROM batches WHERE id = ?1 AND status IN ('planned','active')",
                    params![id],
                    batch_from_row,
                )
                .optional()?;
            batch.into_iter().collect::<Vec<_>>()
        }
        None => {
            let mut stmt =
                conn.prepare("SELECT * FROM batches WHERE status IN ('planned','active')")?;
            stmt.query_map([], batch_from_row)?
                .collect::<rusqlite::Result<Vec<_>>>()?
        }
    };

    let mut newly_used = 0;
    for batch in batches {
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
        if !ids.iter().any(|id| id == decision_id) {
            continue;
        }
        let mut all_handled = !ids.is_empty();
        for id in &ids {
            let status: Option<String> = conn
                .query_row(
                    "SELECT status FROM decisions WHERE id = ?1",
                    params![id],
                    |row| row.get(0),
                )
                .optional()?;
            match status.as_deref() {
                Some("decided") | Some("deferred") | Some("expired") | Some("cancelled") => {}
                _ => {
                    all_handled = false;
                    break;
                }
            }
        }
        let current = batch
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if current == "planned" {
            newly_used += 1;
        }
        let new_status = if all_handled { "done" } else { "active" };
        let id = batch.get("id").and_then(Value::as_str).unwrap_or_default();
        conn.execute(
            "UPDATE batches SET status = ?2 WHERE id = ?1",
            params![id, new_status],
        )?;
    }
    Ok(newly_used.min(1))
}
