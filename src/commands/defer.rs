use anyhow::Result;
use rusqlite::params;
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::decide::{load_decision, sync_batches_for_decision};
use crate::commands::emit_json;
use crate::db;
use crate::render;

pub fn run(
    cli: &Cli,
    conn: &mut rusqlite::Connection,
    decision_id: &str,
    until: &str,
    reason: Option<&str>,
) -> Result<i32> {
    let until_dt = db::parse_iso(until)?;
    let tx = conn.transaction()?;
    let decision = load_decision(&tx, decision_id)?;
    let status = decision
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();
    if !matches!(status.as_str(), "open" | "deferred") {
        anyhow::bail!(
            "decision {decision_id} is {status}; only open or deferred decisions can be deferred"
        );
    }

    let mut display = decision
        .get("display")
        .cloned()
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}));
    if let Some(reason) = reason {
        display["defer_reason"] = json!(reason);
    }
    let now = db::now_iso();
    tx.execute(
        "UPDATE decisions SET status = 'deferred', deadline = ?2, display_json = ?3, updated_at = ?4 WHERE id = ?1",
        params![decision_id, db::iso(until_dt), display.to_string(), now],
    )?;
    let new_windows = sync_batches_for_decision(&tx, decision_id)?;

    let config = db::config(&tx)?;
    let date = db::today();
    let mut attention = db::load_attention(&tx, &date, &config)?;
    attention.deferrals += 1;
    attention.windows_used += new_windows;
    db::save_attention(&tx, &date, &mut attention, &config)?;

    db::log_event(
        &tx,
        "defer",
        "decision",
        Some(decision_id),
        json!({"until": db::iso(until_dt), "reason": reason}),
    )?;
    tx.commit()?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "decision_id": decision_id,
            "status": "deferred",
            "until": db::iso(until_dt),
            "attention": attention.to_json()
        }));
    } else {
        println!("{}", render::defer(decision_id, &db::iso(until_dt)));
    }
    Ok(0)
}
