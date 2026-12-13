use anyhow::{Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::audit_from_row;
use crate::render;

pub fn run(cli: &Cli, conn: &mut Connection, close: bool, note: Option<&str>) -> Result<i32> {
    let config = db::config(conn)?;
    let date = db::today();
    let attention = db::load_attention(conn, &date, &config)?;
    let existing = conn
        .query_row(
            "SELECT * FROM audits WHERE date = ?1 AND type = 'daily' ORDER BY created_at DESC LIMIT 1",
            params![date],
            audit_from_row,
        )
        .optional()?;

    let counts = json!({
        "open_decisions": count(conn, "SELECT COUNT(*) FROM decisions WHERE status = 'open'")?,
        "decided_today": count_like(conn, "SELECT COUNT(*) FROM decisions WHERE status = 'decided' AND decided_json LIKE ?1", &format!("%{date}%"))?,
        "deferred_today": count_like(conn, "SELECT COUNT(*) FROM decisions WHERE status = 'deferred' AND updated_at LIKE ?1", &format!("{date}%"))?,
    });

    if !close {
        let view = json!({
            "ok": true,
            "date": date,
            "closed": existing.is_some(),
            "audit": existing,
            "attention": attention.to_json(),
            "counts": counts
        });
        if cli.json {
            emit_json(&view);
        } else {
            println!("{}", render::audit(&view));
        }
        return Ok(0);
    }

    if let Some(existing) = &existing {
        let id = existing
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        bail!("audit already closed for {date} ({id})");
    }

    let summary = note.map(str::to_string).unwrap_or_else(|| {
        let open = counts
            .get("open_decisions")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let decided = counts
            .get("decided_today")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        let deferred = counts
            .get("deferred_today")
            .and_then(Value::as_i64)
            .unwrap_or(0);
        format!("Daily audit {date}: {open} open, {decided} decided, {deferred} deferred")
    });
    let payload = json!({
        "attention": attention.to_json(),
        "counts": counts,
    });
    let demo_projects: i64 = count(conn, "SELECT COUNT(*) FROM projects WHERE is_demo = 1")?;
    let real_projects: i64 = count(conn, "SELECT COUNT(*) FROM projects WHERE is_demo = 0")?;
    let is_demo = if real_projects == 0 && demo_projects > 0 {
        1
    } else {
        0
    };
    let id = db::audit_id(conn, &date)?;
    let created_at = db::now_iso();
    let tx = conn.transaction()?;
    tx.execute(
        "INSERT INTO audits(id, date, type, summary, payload_json, is_demo, created_at)
         VALUES(?1, ?2, 'daily', ?3, ?4, ?5, ?6)",
        params![id, date, summary, payload.to_string(), is_demo, created_at],
    )?;
    db::log_event(
        &tx,
        "audit.close",
        "audit",
        Some(&id),
        json!({"date": date}),
    )?;
    tx.commit()?;

    let audit = json!({
        "id": id,
        "date": date,
        "type": "daily",
        "summary": summary,
        "payload": payload,
        "is_demo": is_demo == 1,
        "created_at": created_at
    });
    let view = json!({
        "ok": true,
        "date": date,
        "closed": true,
        "audit": audit,
        "attention": attention.to_json(),
        "counts": counts
    });
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::audit(&view));
    }
    Ok(0)
}

fn count(conn: &Connection, sql: &str) -> Result<i64> {
    let value = conn.query_row(sql, [], |row| row.get(0))?;
    Ok(value)
}

fn count_like(conn: &Connection, sql: &str, pattern: &str) -> Result<i64> {
    let value = conn.query_row(sql, params![pattern], |row| row.get(0))?;
    Ok(value)
}
