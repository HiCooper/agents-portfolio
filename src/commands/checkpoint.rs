use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::{Agent, MAX_AGENTS, project_from_row, validate_agents};

const CHECKPOINT_STATUSES: [&str; 4] = ["running", "waiting", "blocked", "done"];

/// Report a lightweight checkpoint. Only project state/agents change: no
/// decisions, no attention and no default actions.
#[allow(clippy::too_many_arguments)]
pub fn run(
    cli: &Cli,
    conn: &mut Connection,
    project_id: &str,
    status: &str,
    summary: &str,
    current_work: Option<&str>,
    next_human_action: Option<&str>,
    agent_specs: &[String],
    clear_agents: bool,
) -> Result<i32> {
    if clear_agents && !agent_specs.is_empty() {
        bail!("--clear-agents conflicts with --agent");
    }
    if !CHECKPOINT_STATUSES.contains(&status) {
        bail!("status must be one of {CHECKPOINT_STATUSES:?}, got {status:?}");
    }
    if summary.trim().is_empty() {
        bail!("summary must not be empty");
    }
    let agents = parse_agents(agent_specs)?;

    let exists: Option<String> = conn
        .query_row(
            "SELECT id FROM projects WHERE id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?;
    if exists.is_none() {
        bail!("project not found: {project_id}");
    }

    let now = db::now_iso();
    let tx = conn.transaction()?;
    let raw: String = tx.query_row(
        "SELECT state_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut state = db::parse_json_column(&raw);
    let Some(state_map) = state.as_object_mut() else {
        bail!("project {project_id} state_json is not an object");
    };
    state_map.insert("status".to_string(), json!(status));
    state_map.insert("summary".to_string(), json!(summary));
    state_map.insert(
        "current_work".to_string(),
        current_work
            .map(|value| json!(value))
            .unwrap_or(Value::Null),
    );
    state_map.insert(
        "next_human_action".to_string(),
        next_human_action
            .map(|value| json!(value))
            .unwrap_or(Value::Null),
    );
    // Absent agents keep the previous list; --clear-agents writes `[]`.
    if clear_agents {
        state_map.insert("agents".to_string(), json!([]));
    } else if !agent_specs.is_empty() {
        state_map.insert("agents".to_string(), json!(agents));
    }
    state_map.insert("reported_at".to_string(), json!(now));
    // Count what actually lands in state (agents may have been preserved).
    let persisted = state_map
        .get("agents")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();
    let running = persisted
        .iter()
        .filter(|agent| agent.get("status").and_then(Value::as_str) == Some("running"))
        .count();

    tx.execute(
        "UPDATE projects SET state_json = ?2, updated_at = ?3 WHERE id = ?1",
        params![project_id, state.to_string(), now],
    )?;
    db::log_event(
        &tx,
        "checkpoint",
        "project",
        Some(project_id),
        json!({"status": status, "agents": persisted.len()}),
    )?;
    tx.commit()?;

    let project = load_project(conn, project_id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project}));
    } else {
        println!(
            "checkpoint {project_id}: {status} (agents: {running} running / {} total)",
            persisted.len()
        );
    }
    Ok(0)
}

/// Parse repeatable `ROLE=STATUS[:TASK]` flags. A later duplicate role wins.
pub fn parse_agents(specs: &[String]) -> Result<Vec<Agent>> {
    if specs.len() > MAX_AGENTS {
        bail!(
            "--agent may be repeated at most {MAX_AGENTS} times, got {}",
            specs.len()
        );
    }
    let mut agents: Vec<Agent> = Vec::new();
    for spec in specs {
        let Some((role, rest)) = spec.split_once('=') else {
            bail!("agent {spec:?} must be formatted as ROLE=STATUS[:TASK]");
        };
        let role = role.trim();
        if role.is_empty() {
            bail!("agent role must not be empty in {spec:?}");
        }
        let (status, task) = match rest.split_once(':') {
            // Keep the remainder verbatim so task text may contain colons.
            Some((status, task)) => (status.trim(), Some(task.to_string())),
            None => (rest.trim(), None),
        };
        if !crate::models::AGENT_STATUSES.contains(&status) {
            bail!(
                "agent {role:?}: status must be one of {:?}, got {status:?}",
                crate::models::AGENT_STATUSES
            );
        }
        let task = task.filter(|value| !value.trim().is_empty());
        let agent = Agent {
            role: role.to_string(),
            status: status.to_string(),
            task,
        };
        match agents.iter().position(|item| item.role == role) {
            Some(index) => agents[index] = agent,
            None => agents.push(agent),
        }
    }
    validate_agents(&agents)?;
    Ok(agents)
}

pub fn load_project(conn: &Connection, id: &str) -> Result<Value> {
    conn.query_row(
        "SELECT * FROM projects WHERE id = ?1",
        params![id],
        project_from_row,
    )
    .optional()?
    .with_context(|| format!("project not found: {id}"))
}
