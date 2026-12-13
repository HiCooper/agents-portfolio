use std::fs;
use std::path::Path;

use anyhow::{Context, Result, bail};
use rusqlite::types::Value as SqlValue;
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use serde_json::{Map, Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::{self, project_from_row};
use crate::render;

const UPDATE_FILE_FIELDS: [&str; 14] = [
    "name",
    "goal",
    "phase",
    "autonomy",
    "autonomy_level",
    "status",
    "workspace",
    "non_goals",
    "risk_caps",
    "envelope",
    "attention",
    "state",
    "metrics",
    "memory",
];

/// Validate a workspace path and store it canonicalized. A project never creates
/// directories or git repos on its own; the directory must already exist.
pub(crate) fn normalize_workspace(raw: &str) -> Result<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        bail!("workspace must not be empty");
    }
    let path = Path::new(trimmed);
    if !path.is_absolute() {
        bail!("workspace must be an absolute path: {trimmed}");
    }
    if !path.exists() {
        bail!("workspace does not exist: {trimmed}");
    }
    if !path.is_dir() {
        bail!("workspace is not a directory: {trimmed}");
    }
    let canonical = path
        .canonicalize()
        .with_context(|| format!("resolving workspace {trimmed}"))?;
    Ok(canonical.display().to_string())
}

fn load_project(conn: &Connection, id: &str) -> Result<Value> {
    conn.query_row(
        "SELECT * FROM projects WHERE id = ?1",
        params![id],
        project_from_row,
    )
    .optional()?
    .ok_or_else(|| anyhow::anyhow!("project not found: {id}"))
}

fn project_str(project: &Value, key: &str) -> String {
    project
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// Count only active real projects. Demo, queued, paused and archived projects
/// do not occupy a WIP slot.
fn active_real_count(conn: &Connection) -> Result<i64> {
    Ok(conn.query_row(
        "SELECT COUNT(*) FROM projects WHERE is_demo = 0 AND status = 'active'",
        [],
        |row| row.get(0),
    )?)
}

/// Reject a transition into `active` when the WIP limit is already reached.
/// Callers only use this when the target project is not currently active (or
/// is new), so the target itself is not part of the count.
pub(crate) fn ensure_active_capacity(conn: &Connection) -> Result<()> {
    let config = db::config(conn)?;
    let max_active = db::config_i64(&config, "max_active_projects", 3);
    let active_real = active_real_count(conn)?;
    if active_real >= max_active {
        bail!(
            "cannot activate project: {active_real} active real project(s), max_active_projects is {max_active}; pause or archive one first"
        );
    }
    Ok(())
}

/// A second active real L1 is rejected; demo and inactive L1 projects never
/// block. `exclude_id` keeps a project from colliding with itself on update.
pub(crate) fn ensure_l1_capacity(
    conn: &Connection,
    exclude_id: Option<&str>,
    autonomy: &str,
) -> Result<()> {
    if autonomy != "L1" {
        return Ok(());
    }
    let config = db::config(conn)?;
    let max_l1 = db::config_i64(&config, "max_l1_projects", 1);
    let other_l1: i64 = conn.query_row(
        "SELECT COUNT(*) FROM projects
         WHERE is_demo = 0 AND status = 'active' AND autonomy_level = 'L1' AND id != ?1",
        params![exclude_id.unwrap_or("")],
        |row| row.get(0),
    )?;
    if other_l1 >= max_l1 {
        bail!(
            "cannot activate L1 project: {other_l1} other active real L1 project(s), max_l1_projects is {max_l1}; raise it to L2 or pause it first"
        );
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub fn add(
    cli: &Cli,
    conn: &Connection,
    id: &str,
    name: &str,
    goal: &str,
    phase: Option<&str>,
    autonomy: Option<&str>,
    workspace: Option<&Path>,
    file: Option<&Path>,
) -> Result<i32> {
    let mut extra = Value::Object(Default::default());
    if let Some(path) = file {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("reading project file {}", path.display()))?;
        let parsed: Value = serde_json::from_str(&raw)
            .with_context(|| format!("{} is not valid JSON", path.display()))?;
        if !parsed.is_object() {
            bail!("project file {} must contain a JSON object", path.display());
        }
        extra = parsed;
    }

    if id.trim().is_empty() {
        bail!("project id must not be empty");
    }
    if name.trim().is_empty() {
        bail!("project name must not be empty");
    }
    if goal.trim().is_empty() {
        bail!("project goal must not be empty");
    }
    if let Some(value) = extra.get("workspace")
        && !value.is_null()
        && !value.is_string()
    {
        bail!("project field \"workspace\" must be a string or null");
    }
    let workspace = match workspace {
        Some(path) => Some(normalize_workspace(&path.display().to_string())?),
        None => extra
            .get("workspace")
            .and_then(Value::as_str)
            .map(normalize_workspace)
            .transpose()?,
    };
    let phase = phase
        .or_else(|| extra.get("phase").and_then(Value::as_str))
        .unwrap_or("new");
    let autonomy = autonomy
        .or_else(|| extra.get("autonomy").and_then(Value::as_str))
        .or_else(|| extra.get("autonomy_level").and_then(Value::as_str))
        .unwrap_or("L0");
    let status = extra
        .get("status")
        .and_then(Value::as_str)
        .unwrap_or("active");
    if !models::PHASES.contains(&phase) {
        bail!("phase must be one of {:?}, got {phase:?}", models::PHASES);
    }
    if !models::AUTONOMY_LEVELS.contains(&autonomy) {
        bail!(
            "autonomy must be one of {:?}, got {autonomy:?}",
            models::AUTONOMY_LEVELS
        );
    }
    if !models::PROJECT_STATUSES.contains(&status) {
        bail!(
            "status must be one of {:?}, got {status:?}",
            models::PROJECT_STATUSES
        );
    }

    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM projects WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_some() {
        bail!("project {id} already exists");
    }

    if status == "active" {
        ensure_active_capacity(conn)?;
        ensure_l1_capacity(conn, Some(id), autonomy)?;
    }

    let field = |key: &str, fallback: &str| -> String {
        extra
            .get(key)
            .map(|value| value.to_string())
            .unwrap_or_else(|| fallback.to_string())
    };
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO projects(
            id, name, status, phase, goal, non_goals_json, autonomy_level,
            risk_caps_json, envelope_json, attention_json, state_json,
            metrics_json, memory_json, workspace, is_demo, created_at, updated_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, 0, ?15, ?15)",
        params![
            id,
            name,
            status,
            phase,
            goal,
            field("non_goals", "[]"),
            autonomy,
            field("risk_caps", "{}"),
            field("envelope", "{}"),
            field("attention", "{}"),
            field("state", "{}"),
            field("metrics", "{}"),
            field("memory", "{}"),
            workspace,
            now
        ],
    )
    .with_context(|| format!("inserting project {id}"))?;
    db::log_event(
        conn,
        "project.add",
        "project",
        Some(id),
        json!({"name": name, "phase": phase, "autonomy": autonomy}),
    )?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "project_id": id,
            "project": {"id": id, "name": name, "phase": phase, "autonomy": autonomy, "status": status}
        }));
    } else {
        println!("Added project {id} ({name})");
    }
    Ok(0)
}

#[allow(clippy::too_many_arguments)]
pub fn update(
    cli: &Cli,
    conn: &Connection,
    id: &str,
    name: Option<&str>,
    goal: Option<&str>,
    phase: Option<&str>,
    autonomy: Option<&str>,
    status: Option<&str>,
    workspace: Option<&str>,
    file: Option<&Path>,
) -> Result<i32> {
    let current = load_project(conn, id)?;

    let mut file_fields = Map::new();
    if let Some(path) = file {
        let raw = fs::read_to_string(path)
            .with_context(|| format!("reading project file {}", path.display()))?;
        let parsed: Value = serde_json::from_str(&raw)
            .with_context(|| format!("{} is not valid JSON", path.display()))?;
        match parsed {
            Value::Object(object) => file_fields = object,
            _ => bail!("project file {} must contain a JSON object", path.display()),
        }
    }

    if file_fields.contains_key("id") {
        bail!("project id cannot be changed");
    }
    for key in file_fields.keys() {
        if !UPDATE_FILE_FIELDS.contains(&key.as_str()) {
            bail!("unsupported project field {key:?}");
        }
    }
    for key in [
        "name",
        "goal",
        "phase",
        "autonomy",
        "autonomy_level",
        "status",
    ] {
        if let Some(value) = file_fields.get(key)
            && !value.is_string()
        {
            bail!("project field {key:?} must be a string");
        }
    }
    if let Some(value) = file_fields.get("workspace")
        && !value.is_null()
        && !value.is_string()
    {
        bail!("project field \"workspace\" must be a string or null");
    }

    let file_text = |key: &str| {
        file_fields
            .get(key)
            .and_then(Value::as_str)
            .map(str::to_string)
    };
    let provided_name = name.map(str::to_string).or_else(|| file_text("name"));
    let provided_goal = goal.map(str::to_string).or_else(|| file_text("goal"));
    let provided_phase = phase.map(str::to_string).or_else(|| file_text("phase"));
    let provided_autonomy = autonomy
        .map(str::to_string)
        .or_else(|| file_text("autonomy"))
        .or_else(|| file_text("autonomy_level"));
    let provided_status = status.map(str::to_string).or_else(|| file_text("status"));
    // Outer None keeps the current value; Some(None) clears it; Some(Some(path))
    // stores the canonical path. An explicit flag always overrides the file.
    let provided_workspace: Option<Option<String>> = match workspace {
        Some(raw) if raw.trim().is_empty() => Some(None),
        Some(raw) => Some(Some(normalize_workspace(raw)?)),
        None => match file_fields.get("workspace") {
            None => None,
            Some(Value::Null) => Some(None),
            Some(Value::String(raw)) if raw.trim().is_empty() => Some(None),
            Some(Value::String(raw)) => Some(Some(normalize_workspace(raw)?)),
            Some(_) => unreachable!("workspace shape validated above"),
        },
    };

    let mut changes: Vec<(&'static str, Option<String>)> = Vec::new();
    let mut changed: Vec<&'static str> = Vec::new();

    if let Some(value) = provided_name {
        if value.trim().is_empty() {
            bail!("project name must not be empty");
        }
        changes.push(("name", Some(value)));
        changed.push("name");
    }
    if let Some(value) = provided_goal {
        if value.trim().is_empty() {
            bail!("project goal must not be empty");
        }
        changes.push(("goal", Some(value)));
        changed.push("goal");
    }
    if let Some(value) = provided_phase {
        if !models::PHASES.contains(&value.as_str()) {
            bail!("phase must be one of {:?}, got {value:?}", models::PHASES);
        }
        changes.push(("phase", Some(value)));
        changed.push("phase");
    }
    if let Some(value) = &provided_autonomy {
        if !models::AUTONOMY_LEVELS.contains(&value.as_str()) {
            bail!(
                "autonomy must be one of {:?}, got {value:?}",
                models::AUTONOMY_LEVELS
            );
        }
        changes.push(("autonomy_level", Some(value.clone())));
        changed.push("autonomy");
    }
    if let Some(value) = &provided_status {
        if !models::PROJECT_STATUSES.contains(&value.as_str()) {
            bail!(
                "status must be one of {:?}, got {value:?}",
                models::PROJECT_STATUSES
            );
        }
        changes.push(("status", Some(value.clone())));
        changed.push("status");
    }
    if let Some(value) = provided_workspace {
        changes.push(("workspace", value));
        changed.push("workspace");
    }
    for (key, column) in [
        ("non_goals", "non_goals_json"),
        ("risk_caps", "risk_caps_json"),
        ("envelope", "envelope_json"),
        ("attention", "attention_json"),
        ("state", "state_json"),
        ("metrics", "metrics_json"),
        ("memory", "memory_json"),
    ] {
        if let Some(value) = file_fields.get(key) {
            changes.push((column, Some(value.to_string())));
            changed.push(key);
        }
    }

    if changes.is_empty() {
        bail!("no changes");
    }

    let current_status = project_str(&current, "status");
    let current_autonomy = project_str(&current, "autonomy");
    let resulting_status = provided_status
        .clone()
        .unwrap_or_else(|| current_status.clone());
    let resulting_autonomy = provided_autonomy
        .clone()
        .unwrap_or_else(|| current_autonomy.clone());

    // Rule 1: becoming active must respect WIP and L1 limits. Changing an
    // already active project's autonomy to L1 must also respect the L1 limit.
    if resulting_status == "active" {
        if current_status != "active" {
            ensure_active_capacity(conn)?;
            ensure_l1_capacity(conn, Some(id), &resulting_autonomy)?;
        } else if provided_autonomy.is_some() {
            ensure_l1_capacity(conn, Some(id), &resulting_autonomy)?;
        }
    }

    let now = db::now_iso();
    let tx = conn.unchecked_transaction()?;
    let mut assignments: Vec<String> = Vec::new();
    let mut values: Vec<SqlValue> = Vec::new();
    for (column, value) in &changes {
        assignments.push(format!("{column} = ?{}", values.len() + 1));
        values.push(match value {
            Some(value) => SqlValue::Text(value.clone()),
            None => SqlValue::Null,
        });
    }
    assignments.push(format!("updated_at = ?{}", values.len() + 1));
    values.push(SqlValue::Text(now));
    let id_index = values.len() + 1;
    values.push(SqlValue::Text(id.to_string()));
    let sql = format!(
        "UPDATE projects SET {} WHERE id = ?{id_index}",
        assignments.join(", ")
    );
    tx.execute(&sql, params_from_iter(values))?;
    db::log_event(
        &tx,
        "project.update",
        "project",
        Some(id),
        json!({"changed": changed}),
    )?;
    tx.commit()?;

    let project = load_project(conn, id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project, "changed": changed}));
    } else {
        println!("Updated project {id}");
        println!("{}", render::project_detail(&project));
    }
    Ok(0)
}

pub fn pause(cli: &Cli, conn: &Connection, id: &str) -> Result<i32> {
    let project = load_project(conn, id)?;
    let current = project_str(&project, "status");
    let changed = current != "paused";
    if changed {
        let now = db::now_iso();
        let tx = conn.unchecked_transaction()?;
        tx.execute(
            "UPDATE projects SET status = 'paused', updated_at = ?1 WHERE id = ?2",
            params![now, id],
        )?;
        db::log_event(
            &tx,
            "project.pause",
            "project",
            Some(id),
            json!({"from": current, "to": "paused"}),
        )?;
        tx.commit()?;
    }
    let project = load_project(conn, id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project, "changed": changed}));
    } else if changed {
        println!("Paused project {id}");
    } else {
        println!("Project {id} is already paused");
    }
    Ok(0)
}

pub fn resume(cli: &Cli, conn: &Connection, id: &str) -> Result<i32> {
    let project = load_project(conn, id)?;
    let current = project_str(&project, "status");
    if current == "active" {
        if cli.json {
            emit_json(&json!({"ok": true, "project": project, "changed": false}));
        } else {
            println!("Project {id} is already active");
        }
        return Ok(0);
    }

    let autonomy = project_str(&project, "autonomy");
    ensure_active_capacity(conn)?;
    ensure_l1_capacity(conn, Some(id), &autonomy)?;

    let now = db::now_iso();
    let tx = conn.unchecked_transaction()?;
    tx.execute(
        "UPDATE projects SET status = 'active', updated_at = ?1 WHERE id = ?2",
        params![now, id],
    )?;
    db::log_event(
        &tx,
        "project.resume",
        "project",
        Some(id),
        json!({"from": current, "to": "active"}),
    )?;
    tx.commit()?;

    let project = load_project(conn, id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project, "changed": true}));
    } else {
        println!("Resumed project {id}");
    }
    Ok(0)
}

pub fn list(cli: &Cli, conn: &Connection) -> Result<i32> {
    let mut stmt = conn.prepare("SELECT * FROM projects ORDER BY created_at, id")?;
    let projects = stmt
        .query_map([], project_from_row)?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    if cli.json {
        emit_json(&json!({"ok": true, "projects": projects}));
    } else {
        println!("{}", render::project_list(&projects));
    }
    Ok(0)
}

pub fn show(cli: &Cli, conn: &Connection, id: &str) -> Result<i32> {
    let project = load_project(conn, id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project}));
    } else {
        println!("{}", render::project_detail(&project));
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(db::MIGRATION).unwrap();
        conn
    }

    fn insert_project(conn: &Connection, id: &str, status: &str, autonomy: &str, demo: i64) {
        conn.execute(
            "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, is_demo, created_at, updated_at)
             VALUES(?1, ?1, ?2, 'new', 'goal', ?3, ?4, '2026-12-12T09:00:00+08:00', '2026-12-12T09:00:00+08:00')",
            params![id, status, autonomy, demo],
        )
        .unwrap();
    }

    #[test]
    fn active_capacity_ignores_demo_paused_and_queued() {
        let conn = memory_db();
        insert_project(&conn, "p1", "active", "L2", 0);
        insert_project(&conn, "p2", "paused", "L2", 0);
        insert_project(&conn, "p3", "queued", "L2", 0);
        insert_project(&conn, "demo", "active", "L3", 1);
        ensure_active_capacity(&conn).unwrap();

        insert_project(&conn, "p4", "active", "L2", 0);
        insert_project(&conn, "p5", "active", "L2", 0);
        let error = ensure_active_capacity(&conn).unwrap_err().to_string();
        assert!(error.contains("max_active_projects"), "got {error}");
    }

    #[test]
    fn l1_capacity_excludes_demo_inactive_and_self() {
        let conn = memory_db();
        insert_project(&conn, "p1", "active", "L1", 0);
        insert_project(&conn, "demo", "active", "L1", 1);

        // The existing L1 does not collide with itself.
        ensure_l1_capacity(&conn, Some("p1"), "L1").unwrap();
        // A new L1 is rejected while p1 is active.
        let error = ensure_l1_capacity(&conn, None, "L1")
            .unwrap_err()
            .to_string();
        assert!(error.contains("L1"), "got {error}");
        // L2 is never limited.
        ensure_l1_capacity(&conn, None, "L2").unwrap();

        // Paused L1 does not occupy the limit.
        conn.execute("UPDATE projects SET status = 'paused' WHERE id = 'p1'", [])
            .unwrap();
        ensure_l1_capacity(&conn, None, "L1").unwrap();
    }
}
