use std::collections::{HashMap, HashSet};

use anyhow::Result;
use chrono::NaiveTime;
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::{MAX_AGENTS, batch_from_row, decision_from_row};
use crate::render;

pub fn run(cli: &Cli, conn: &Connection) -> Result<i32> {
    let (errors, warnings) = check(conn)?;
    let view = json!({
        "ok": errors.is_empty(),
        "errors": errors,
        "warnings": warnings
    });
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::doctor(&errors, &warnings));
    }
    Ok(if errors.is_empty() { 0 } else { 2 })
}

pub fn check(conn: &Connection) -> Result<(Vec<String>, Vec<String>)> {
    let mut errors = Vec::new();
    let mut warnings = Vec::new();
    let config = db::config(conn)?;
    let now = db::now();

    let version = db::get_meta(conn, "schema_version")?.unwrap_or_default();
    if version != "1" {
        errors.push(format!("schema_version must be 1, got {version:?}"));
    }

    let l1: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects
         WHERE is_demo = 0 AND status = 'active' AND autonomy_level = 'L1'",
        [],
        |row| row.get(0),
    )?;
    if l1 > db::config_i64(&config, "max_l1_projects", 1) {
        errors.push(format!(
            "found {l1} L1 projects; at most {} allowed",
            db::config_i64(&config, "max_l1_projects", 1)
        ));
    }

    let max_cards = db::config_i64(&config, "max_cards_per_window", 3).max(1);
    let mut stmt = conn.prepare("SELECT * FROM decisions")?;
    let decisions = stmt
        .query_map([], decision_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut project_of: HashMap<String, String> = HashMap::new();
    for decision in &decisions {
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
        project_of.insert(id.clone(), project_id);
        let status = decision
            .get("status")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let openish = matches!(status, "open" | "deferred");

        if decision.get("risk_class").and_then(Value::as_str) == Some("R3") {
            let requires_human = decision
                .pointer("/default_action/requires_human")
                .and_then(Value::as_bool);
            if requires_human != Some(true) {
                errors.push(format!(
                    "decision {id}: R3 default_action.requires_human must be true"
                ));
            }
        }

        let recommendation = decision
            .get("recommendation")
            .cloned()
            .unwrap_or(Value::Null);
        let default_action = decision
            .get("default_action")
            .cloned()
            .unwrap_or(Value::Null);
        let options = decision
            .get("options")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let evidence = decision
            .get("evidence")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        let option_ids: Vec<&str> = options
            .iter()
            .filter_map(|option| option.get("id").and_then(Value::as_str))
            .collect();

        if openish {
            if !nonempty_object(&recommendation) {
                errors.push(format!(
                    "decision {id}: open/deferred decision is missing recommendation"
                ));
            }
            if options.len() < 2 {
                errors.push(format!(
                    "decision {id}: open/deferred decision needs at least 2 options"
                ));
            }
            if !nonempty_object(&default_action) {
                errors.push(format!(
                    "decision {id}: open/deferred decision is missing default_action"
                ));
            }
            if recommendation
                .get("rationale")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            {
                errors.push(format!(
                    "decision {id}: open/deferred decision needs recommendation.rationale"
                ));
            }
            match recommendation.get("confidence").and_then(Value::as_i64) {
                Some(confidence) if (0..=100).contains(&confidence) => {}
                Some(confidence) => errors.push(format!(
                    "decision {id}: recommendation.confidence must be 0..100, got {confidence}"
                )),
                None => errors.push(format!(
                    "decision {id}: recommendation.confidence is required (0..100)"
                )),
            }
            let execute_at = default_action
                .get("execute_at")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("");
            if execute_at.is_empty() {
                errors.push(format!(
                    "decision {id}: open/deferred decision needs default_action.execute_at"
                ));
            } else if let Err(error) = db::parse_iso(execute_at) {
                errors.push(format!(
                    "decision {id}: invalid default_action.execute_at: {error}"
                ));
            }
        }
        if evidence.is_empty() {
            errors.push(format!("decision {id}: evidence must not be empty"));
        }
        for item in &evidence {
            if item
                .get("type")
                .and_then(Value::as_str)
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
                || item
                    .get("ref")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
                || item
                    .get("summary")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("")
                    .is_empty()
            {
                errors.push(format!(
                    "decision {id}: every evidence item needs type, ref and summary"
                ));
                break;
            }
            if item.get("verified").and_then(Value::as_bool).is_none() {
                errors.push(format!(
                    "decision {id}: every evidence item needs an explicit verified boolean"
                ));
                break;
            }
        }
        if let Some(option_id) = recommendation.get("option_id").and_then(Value::as_str)
            && !option_ids.contains(&option_id)
        {
            errors.push(format!(
                "decision {id}: recommendation.option_id {option_id:?} is not in options"
            ));
        }
        if let Some(option_id) = default_action.get("option_id").and_then(Value::as_str)
            && !option_ids.contains(&option_id)
        {
            errors.push(format!(
                "decision {id}: default_action.option_id {option_id:?} is not in options"
            ));
        }
        let priority = decision
            .get("priority")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let deadline = decision.get("deadline").and_then(Value::as_str);
        if matches!(priority, "P0" | "P1") && deadline.map(str::trim).unwrap_or("").is_empty() {
            errors.push(format!("decision {id}: {priority} requires deadline"));
        }
        if openish
            && let Some(deadline) = deadline.and_then(|raw| db::parse_iso(raw).ok())
            && deadline < now
        {
            warnings.push(format!(
                "decision {id}: overdue since {}",
                db::iso(deadline)
            ));
        }
    }

    let orphans: i64 = conn.query_row(
        "SELECT COUNT(*) FROM decisions d LEFT JOIN projects p ON p.id = d.project_id WHERE p.id IS NULL",
        [],
        |row| row.get(0),
    )?;
    if orphans > 0 {
        errors.push(format!("{orphans} decision(s) reference a missing project"));
    }

    let mut stmt = conn.prepare("SELECT * FROM batches")?;
    let batches = stmt
        .query_map([], batch_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for batch in &batches {
        let batch_id = batch.get("id").and_then(Value::as_str).unwrap_or_default();
        let project_ids = batch
            .get("project_ids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if project_ids.len() > 1 {
            errors.push(format!(
                "batch {batch_id}: contains {} projects; a batch must contain exactly one",
                project_ids.len()
            ));
        }
        let decision_ids = batch
            .get("decision_ids")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if decision_ids.len() as i64 > max_cards {
            errors.push(format!(
                "batch {batch_id}: contains {} cards; at most {max_cards}",
                decision_ids.len()
            ));
        }
        let mut distinct = std::collections::HashSet::new();
        for decision_id in &decision_ids {
            if let Some(decision_id) = decision_id.as_str()
                && let Some(project_id) = project_of.get(decision_id)
            {
                distinct.insert(project_id.clone());
            }
        }
        if distinct.len() > 1 {
            errors.push(format!(
                "batch {batch_id}: decisions span {} projects",
                distinct.len()
            ));
        }
    }

    let mut stmt = conn
        .prepare("SELECT id, state_json FROM projects WHERE status = 'active' AND is_demo = 0")?;
    let active_projects = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, state_raw) in active_projects {
        let state = db::parse_json_column(&state_raw);
        if state
            .get("summary")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
        {
            errors.push(format!(
                "project {id}: active project is missing state.summary (run `cs report`)"
            ));
        }
    }

    // Agent/report hygiene: stale reports, done projects with running agents,
    // and corrupted agent lists (over limit or duplicate roles).
    let mut stmt = conn.prepare("SELECT id, state_json FROM projects ORDER BY id")?;
    let project_states = stmt
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (id, state_raw) in project_states {
        let state = db::parse_json_column(&state_raw);
        let agents = state
            .get("agents")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();
        if agents.len() > MAX_AGENTS {
            errors.push(format!(
                "project {id}: agents has {} entries; at most {MAX_AGENTS}",
                agents.len()
            ));
        }
        let mut seen_roles = HashSet::new();
        for agent in &agents {
            if let Some(role) = agent.get("role").and_then(Value::as_str)
                && !seen_roles.insert(role.to_string())
            {
                errors.push(format!("project {id}: duplicate agent role {role:?}"));
            }
        }
        if state.get("status").and_then(Value::as_str) == Some("done") {
            let running = agents
                .iter()
                .filter(|agent| agent.get("status").and_then(Value::as_str) == Some("running"))
                .count();
            if running > 0 {
                warnings.push(format!(
                    "project {id}: done but {running} agent(s) still running"
                ));
            }
        }
        if let Some(reported_at) = state.get("reported_at").and_then(Value::as_str)
            && let Ok(timestamp) = db::parse_iso(reported_at)
            && now.signed_duration_since(timestamp) > chrono::Duration::hours(24)
        {
            warnings.push(format!("project {id}: last report older than 24h"));
        }
    }

    let active_real: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE is_demo = 0 AND status = 'active'",
        [],
        |row| row.get(0),
    )?;
    let max_projects = db::config_i64(&config, "max_active_projects", 3);
    if active_real > max_projects {
        errors.push(format!(
            "found {active_real} active real projects; max_active_projects is {max_projects}"
        ));
    }

    // Inactive projects keep their open decisions; warn so they are not
    // silently forgotten, but do not block doctor.
    let mut stmt = conn.prepare(
        "SELECT p.id, p.status, COUNT(d.id)
         FROM projects p
         JOIN decisions d ON d.project_id = p.id AND d.status = 'open'
         WHERE p.status IN ('paused','queued','archived')
         GROUP BY p.id, p.status
         ORDER BY p.id",
    )?;
    let inactive_with_decisions = stmt
        .query_map([], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    for (project_id, status, open_count) in inactive_with_decisions {
        warnings.push(format!(
            "project {project_id} is {status} but has {open_count} open decision(s)"
        ));
    }

    let date = now.date_naive().to_string();
    let windows_used: Option<i64> = conn
        .query_row(
            "SELECT windows_used FROM attention_days WHERE date = ?1",
            params![date],
            |row| row.get(0),
        )
        .optional()?;
    let decision_windows = db::config_i64(&config, "decision_windows", 4);
    if windows_used.unwrap_or(0) > decision_windows {
        warnings.push(format!(
            "today attention used {} windows; planned {decision_windows}",
            windows_used.unwrap_or(0)
        ));
    }

    let audit_closed: Option<String> = conn
        .query_row(
            "SELECT id FROM audits WHERE date = ?1 AND type = 'daily' LIMIT 1",
            params![date],
            |row| row.get(0),
        )
        .optional()?;
    let window_times = db::config_strings(&config, "window_times");
    if let Some(last) = window_times.last()
        && let Ok(last_time) = NaiveTime::parse_from_str(last, "%H:%M")
        && now.time() > last_time
        && audit_closed.is_none()
    {
        warnings.push(format!(
            "today's audit window ({last}) passed; run `cs audit --close`"
        ));
    }

    let focus_until = db::get_meta(conn, "focus_until")?.unwrap_or_default();
    if !focus_until.trim().is_empty()
        && let Ok(until) = db::parse_iso(&focus_until)
        && until > now
    {
        warnings.push(format!("focus is active until {}", db::iso(until)));
    }

    let demo_rows: i64 = conn.query_row(
        "SELECT (SELECT COUNT(*) FROM projects WHERE is_demo = 1)
              + (SELECT COUNT(*) FROM decisions WHERE is_demo = 1)
              + (SELECT COUNT(*) FROM batches WHERE is_demo = 1)
              + (SELECT COUNT(*) FROM audits WHERE is_demo = 1)
              + (SELECT COUNT(*) FROM actions WHERE is_demo = 1)
              + (SELECT COUNT(*) FROM promotions WHERE is_demo = 1)",
        [],
        |row| row.get(0),
    )?;
    if demo_rows > 0 {
        warnings.push("demo data is present; run `cs demo reset` before real use".to_string());
    }

    Ok((errors, warnings))
}

fn nonempty_object(value: &Value) -> bool {
    value
        .as_object()
        .map(|object| {
            !object.is_empty()
                && object
                    .get("option_id")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .map(|id| !id.is_empty())
                    .unwrap_or(false)
        })
        .unwrap_or(false)
}
