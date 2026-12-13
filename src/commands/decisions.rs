use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::decision_from_row;
use crate::render;

pub fn run(
    cli: &Cli,
    conn: &Connection,
    project_id: &str,
    status: &str,
    since: Option<&str>,
) -> Result<i32> {
    if !matches!(status, "open" | "decided" | "deferred" | "all") {
        bail!("status must be one of open, decided, deferred, all; got {status:?}");
    }
    let project_exists: Option<String> = conn
        .query_row(
            "SELECT id FROM projects WHERE id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?;
    if project_exists.is_none() {
        bail!("project not found: {project_id}");
    }
    let since = match since {
        Some(raw) => Some(db::parse_iso(raw)?),
        None => None,
    };

    let mut stmt =
        conn.prepare("SELECT * FROM decisions WHERE project_id = ?1 ORDER BY created_at, id")?;
    let rows = stmt
        .query_map(params![project_id], decision_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;

    let mut decisions = Vec::new();
    for decision in rows {
        let row_status = decision
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        if status != "all" && row_status != status {
            continue;
        }
        if let Some(since) = since {
            let created = decision
                .get("created_at")
                .and_then(Value::as_str)
                .and_then(|raw| db::parse_iso(raw).ok());
            match created {
                Some(created) if created >= since => {}
                _ => continue,
            }
        }
        let display = decision.get("display").cloned().unwrap_or(Value::Null);
        let mut entry = json!({
            "id": decision.get("id").cloned().unwrap_or(Value::Null),
            "title": decision.get("title").cloned().unwrap_or(Value::Null),
            "status": row_status,
            "class": decision.get("class").cloned().unwrap_or(Value::Null),
            "priority": decision.get("priority").cloned().unwrap_or(Value::Null),
            "deadline": decision.get("deadline").cloned().unwrap_or(Value::Null),
            "batch_id": decision.get("batch_id").cloned().unwrap_or(Value::Null),
            "decided": decision.get("decided").cloned().unwrap_or(Value::Null),
            "outcome": decision.get("outcome").cloned().unwrap_or(Value::Null),
        });
        if row_status == "deferred" {
            entry["deferred_until"] = decision.get("deadline").cloned().unwrap_or(Value::Null);
            entry["defer_reason"] = display.get("defer_reason").cloned().unwrap_or(Value::Null);
        }
        decisions.push(entry);
    }

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "project_id": project_id,
            "decisions": decisions
        }));
    } else {
        println!("{}", render::decisions(project_id, &decisions));
    }
    Ok(0)
}
