use anyhow::Result;
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::{emit_json, next};
use crate::db;
use crate::models::project_from_row;
use crate::render;

pub fn run(cli: &Cli, conn: &mut Connection, peek: bool) -> Result<i32> {
    let config = db::config(conn)?;
    let now = db::now();
    let date = now.date_naive().to_string();
    // Peek is strictly read-only: no attention row, no planned batch, no event.
    let attention = if peek {
        db::load_attention_readonly(conn, &date, &config)?
    } else {
        db::load_attention(conn, &date, &config)?
    };
    // Resume the in-flight batch first; only plan when nothing is pending.
    let next_batch = next::today_batch(conn, &config, now, peek)?;

    let mut warnings = Vec::new();
    let focus_until = db::get_meta(conn, "focus_until")?.unwrap_or_default();
    if !focus_until.trim().is_empty()
        && let Ok(until) = db::parse_iso(&focus_until)
        && until > now
    {
        warnings.push(format!("focus active until {}", db::iso(until)));
    }

    let mut stmt = conn.prepare("SELECT * FROM projects WHERE status != 'archived' ORDER BY id")?;
    let project_rows = stmt
        .query_map([], project_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut projects = Vec::new();
    for project in project_rows {
        let id = project
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let open_decisions: i64 = conn.query_row(
            "SELECT COUNT(*) FROM decisions WHERE project_id = ?1 AND status = 'open'",
            params![id],
            |row| row.get(0),
        )?;
        let state = project.get("state").cloned().unwrap_or(Value::Null);
        let attention_minutes = project
            .get("attention")
            .and_then(|attention| attention.get("minutes_this_week"))
            .and_then(Value::as_i64)
            .unwrap_or(0);
        // Project detail fields live in state_json; missing values degrade to null/[].
        let agents = state
            .get("agents")
            .filter(|value| value.is_array())
            .cloned()
            .unwrap_or_else(|| json!([]));
        let agents_running = agents
            .as_array()
            .map(|items| {
                items
                    .iter()
                    .filter(|agent| agent.get("status").and_then(Value::as_str) == Some("running"))
                    .count()
            })
            .unwrap_or(0);
        projects.push(json!({
            "id": id,
            "name": project.get("name").cloned().unwrap_or(Value::Null),
            "status": project.get("status").cloned().unwrap_or(Value::Null),
            "phase": project.get("phase").cloned().unwrap_or(Value::Null),
            "autonomy": project.get("autonomy").cloned().unwrap_or(Value::Null),
            "goal": project.get("goal").cloned().unwrap_or(Value::Null),
            "workspace": project.get("workspace").cloned().unwrap_or(Value::Null),
            "summary": state.get("summary").cloned().unwrap_or(Value::Null),
            "current_work": state.get("current_work").cloned().unwrap_or(Value::Null),
            "next_human_action": state.get("next_human_action").cloned().unwrap_or(Value::Null),
            "agents": agents,
            "agents_running": agents_running,
            "reported_at": state.get("reported_at").cloned().unwrap_or(Value::Null),
            "open_decisions": open_decisions,
            "risks": state.get("risks").cloned().unwrap_or_else(|| json!([])),
            "attention_minutes_this_week": attention_minutes,
        }));
    }

    let view = json!({
        "ok": true,
        "date": date,
        "config": config,
        "attention": attention.to_json(),
        "projects": projects,
        "next_batch": next_batch,
        "warnings": warnings
    });
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::today(&view));
    }
    Ok(0)
}
