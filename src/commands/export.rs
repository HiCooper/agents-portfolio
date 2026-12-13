use std::fs;
use std::path::Path;

use anyhow::{Context, Result};
use rusqlite::Connection;
use serde_json::{Map, Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::render;

pub fn run(cli: &Cli, conn: &Connection, out: Option<&Path>, compact: bool) -> Result<i32> {
    let snapshot = build_snapshot(conn)?;
    let text = if compact {
        serde_json::to_string(&snapshot)?
    } else {
        serde_json::to_string_pretty(&snapshot)?
    };

    match out {
        Some(path) => {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent)
                    .with_context(|| format!("creating {}", parent.display()))?;
            }
            fs::write(path, text.as_bytes())
                .with_context(|| format!("writing snapshot {}", path.display()))?;
            db::log_event(
                conn,
                "export",
                "snapshot",
                None,
                json!({"path": path.display().to_string(), "bytes": text.len()}),
            )?;
            if cli.json {
                emit_json(&json!({
                    "ok": true,
                    "path": path.display().to_string(),
                    "bytes": text.len()
                }));
            } else {
                println!(
                    "{}",
                    render::export(Some(&path.display().to_string()), text.len())
                );
            }
        }
        None => {
            println!("{text}");
        }
    }
    Ok(0)
}

pub fn build_snapshot(conn: &Connection) -> Result<Value> {
    let mut meta = Map::new();
    for row in db::query_rows_json(conn, "SELECT key, value FROM meta ORDER BY key")? {
        if let (Some(key), Some(value)) = (
            row.get("key").and_then(Value::as_str),
            row.get("value").and_then(Value::as_str),
        ) {
            meta.insert(key.to_string(), json!(value));
        }
    }
    let schema_version = db::get_meta(conn, "schema_version")?
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .unwrap_or(3);
    Ok(json!({
        "schema_version": schema_version,
        "generated_at": db::now_iso(),
        "meta": Value::Object(meta),
        "projects": db::query_rows_json(conn, "SELECT * FROM projects ORDER BY id")?,
        "decisions": db::query_rows_json(conn, "SELECT * FROM decisions ORDER BY id")?,
        "batches": db::query_rows_json(conn, "SELECT * FROM batches ORDER BY id")?,
        "audits": db::query_rows_json(conn, "SELECT * FROM audits ORDER BY id")?,
        "actions": db::query_rows_json(conn, "SELECT * FROM actions ORDER BY id")?,
        "attention_days": db::query_rows_json(conn, "SELECT * FROM attention_days ORDER BY date")?,
        "promotions": db::query_rows_json(conn, "SELECT * FROM promotions ORDER BY id")?,
        "events": db::query_rows_json(conn, "SELECT * FROM events ORDER BY id")?,
    }))
}
