use anyhow::{Result, bail};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, params_from_iter};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::decision_from_row;
use crate::planner::priority_rank;
use crate::render;

pub const MAX_HISTORY_LIMIT: i64 = 100;

const OPEN_SELECT: &str = "SELECT d.*, p.name AS project_name, p.status AS project_status,
        p.workspace AS workspace
   FROM decisions d
   JOIN projects p ON p.id = d.project_id
  WHERE d.status IN ('open','deferred') AND p.status = 'active'";

const HISTORY_SELECT: &str = "SELECT d.*, p.name AS project_name, p.status AS project_status,
        p.workspace AS workspace
   FROM decisions d
   JOIN projects p ON p.id = d.project_id
  WHERE d.status IN ('decided','expired','cancelled') AND p.status != 'archived'";

pub fn run(cli: &Cli, conn: &Connection, project: Option<&str>, limit: i64) -> Result<i32> {
    let view = build(conn, project, limit)?;
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::backlog(&view));
    }
    Ok(0)
}

/// Read-only view: open+deferred cards from active projects (untruncated) and
/// recent history from non-archived projects. Never writes batches, attention,
/// events or meta.
pub fn build(conn: &Connection, project: Option<&str>, limit: i64) -> Result<Value> {
    if !(1..=MAX_HISTORY_LIMIT).contains(&limit) {
        bail!("limit must be between 1 and {MAX_HISTORY_LIMIT}, got {limit}");
    }
    if let Some(id) = project {
        let exists: i64 =
            conn.query_row("SELECT COUNT(*) FROM projects WHERE id = ?1", [id], |row| {
                row.get(0)
            })?;
        if exists == 0 {
            bail!("project not found: {id}");
        }
    }

    let mut open = query_decisions(conn, OPEN_SELECT, project)?;
    open.sort_by(|left, right| {
        open_rank(left)
            .cmp(&open_rank(right))
            .then_with(|| id_of(left).cmp(&id_of(right)))
    });

    let mut history = query_decisions(conn, HISTORY_SELECT, project)?;
    history.sort_by(|left, right| {
        history_rank(left)
            .cmp(&history_rank(right))
            .then_with(|| id_of(right).cmp(&id_of(left)))
    });

    let open_count = open
        .iter()
        .filter(|decision| status_of(decision) == "open")
        .count();
    let deferred_count = open
        .iter()
        .filter(|decision| status_of(decision) == "deferred")
        .count();
    let history_count = history.len();
    history.truncate(limit as usize);

    Ok(json!({
        "ok": true,
        "open": open,
        "history": history,
        "counts": {
            "open": open_count,
            "deferred": deferred_count,
            "history": history_count,
            "returned_history": history.len(),
        }
    }))
}

fn query_decisions(conn: &Connection, base: &str, project: Option<&str>) -> Result<Vec<Value>> {
    let (sql, params) = match project {
        Some(id) => (
            format!("{base} AND d.project_id = ?1 ORDER BY d.id"),
            vec![SqlValue::Text(id.to_string())],
        ),
        None => (format!("{base} ORDER BY d.id"), Vec::new()),
    };
    let mut stmt = conn.prepare(&sql)?;
    let rows = stmt.query_map(params_from_iter(params), |row| {
        let mut decision = decision_from_row(row)?;
        decision["project_name"] = json!(row.get::<_, String>("project_name")?);
        decision["project_status"] = json!(row.get::<_, String>("project_status")?);
        decision["workspace"] = json!(row.get::<_, Option<String>>("workspace")?);
        Ok(decision)
    })?;
    Ok(rows.collect::<rusqlite::Result<Vec<_>>>()?)
}

fn priority_of(decision: &Value) -> u8 {
    priority_rank(
        decision
            .get("priority")
            .and_then(Value::as_str)
            .unwrap_or("P3"),
    )
}

/// Priority first, then the effective deadline (deferred cards use their
/// deferred-until value), then oldest-created first. Missing deadlines sort last.
fn open_rank(decision: &Value) -> (u8, i64, i64) {
    let deadline = decision
        .get("deadline")
        .and_then(Value::as_str)
        .and_then(|raw| db::parse_iso(raw).ok())
        .map(|value| value.timestamp())
        .unwrap_or(i64::MAX);
    let created = decision
        .get("created_at")
        .and_then(Value::as_str)
        .and_then(|raw| db::parse_iso(raw).ok())
        .map(|value| value.timestamp())
        .unwrap_or(i64::MAX);
    (priority_of(decision), deadline, created)
}

/// Newest decision first. Missing `decided_at` falls back to `updated_at`; rows
/// with neither sort last.
fn history_rank(decision: &Value) -> (u8, i64) {
    let raw = decision
        .pointer("/decided/decided_at")
        .and_then(Value::as_str)
        .or_else(|| decision.get("updated_at").and_then(Value::as_str));
    match raw.and_then(|value| db::parse_iso(value).ok()) {
        Some(timestamp) => (0, -timestamp.timestamp()),
        None => (1, 0),
    }
}

fn status_of(decision: &Value) -> &str {
    decision.get("status").and_then(Value::as_str).unwrap_or("")
}

fn id_of(decision: &Value) -> &str {
    decision.get("id").and_then(Value::as_str).unwrap_or("")
}
