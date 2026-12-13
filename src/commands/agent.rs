use anyhow::{Result, bail};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::cli::{AgentCommand, Cli};
use crate::commands::{checkpoint, emit_json};
use crate::db;
use crate::models::{Agent, MAX_AGENTS};

pub fn run(cli: &Cli, conn: &mut Connection, command: &AgentCommand) -> Result<i32> {
    match command {
        AgentCommand::Start {
            project,
            role,
            task,
        } => start(cli, conn, project, role, task.as_deref()),
        AgentCommand::Finish { project, role } => finish(cli, conn, project, role),
        AgentCommand::List { project } => list(cli, conn, project),
    }
}

fn start(
    cli: &Cli,
    conn: &mut Connection,
    project_id: &str,
    role: &str,
    task: Option<&str>,
) -> Result<i32> {
    let role = valid_role(role)?.to_string();
    let task = task
        .filter(|value| !value.trim().is_empty())
        .map(str::to_string);
    checkpoint::load_project(conn, project_id)?;

    let now = db::now_iso();
    let tx = conn.transaction()?;
    let mut agents = load_agents(&tx, project_id)?;
    let agent = Agent {
        role: role.clone(),
        status: "running".to_string(),
        task: task.clone(),
    };
    match agents.iter().position(|item| item.role == role) {
        Some(index) => agents[index] = agent,
        None => {
            if agents.len() >= MAX_AGENTS {
                bail!("project {project_id} already has {MAX_AGENTS} agents; finish one first");
            }
            agents.push(agent);
        }
    }
    save_agents(&tx, project_id, &agents, &now)?;
    tx.commit()?;

    if cli.json {
        emit_json(&json!({"ok": true, "project": project_id, "agents": agents}));
    } else {
        println!(
            "agent {role}: running{}",
            task.map(|task| format!(" · {task}")).unwrap_or_default()
        );
    }
    Ok(0)
}

fn finish(cli: &Cli, conn: &mut Connection, project_id: &str, role: &str) -> Result<i32> {
    let role = valid_role(role)?.to_string();
    checkpoint::load_project(conn, project_id)?;

    let tx = conn.transaction()?;
    let mut agents = load_agents(&tx, project_id)?;
    let removed = agents.iter().position(|item| item.role == role);
    let noop = removed.is_none();
    if let Some(index) = removed {
        agents.remove(index);
        save_agents(&tx, project_id, &agents, &db::now_iso())?;
    }
    tx.commit()?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "project": project_id,
            "noop": noop,
            "agents": agents
        }));
    } else if noop {
        println!("agent {role} was not running (noop)");
    } else {
        println!("agent {role}: finished");
    }
    Ok(0)
}

fn list(cli: &Cli, conn: &mut Connection, project_id: &str) -> Result<i32> {
    checkpoint::load_project(conn, project_id)?;
    let agents = load_agents(conn, project_id)?;
    if cli.json {
        emit_json(&json!({"ok": true, "project": project_id, "agents": agents}));
    } else if agents.is_empty() {
        println!("no agents for {project_id}");
    } else {
        for agent in &agents {
            match &agent.task {
                Some(task) => println!("{}: {} · {task}", agent.role, agent.status),
                None => println!("{}: {}", agent.role, agent.status),
            }
        }
    }
    Ok(0)
}

fn valid_role(role: &str) -> Result<&str> {
    let role = role.trim();
    if role.is_empty() {
        bail!("role must not be empty");
    }
    Ok(role)
}

fn load_agents(conn: &Connection, project_id: &str) -> Result<Vec<Agent>> {
    let raw: String = conn.query_row(
        "SELECT state_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let state = db::parse_json_column(&raw);
    let Some(items) = state.get("agents").and_then(Value::as_array) else {
        return Ok(Vec::new());
    };
    Ok(items
        .iter()
        .filter_map(|item| serde_json::from_value::<Agent>(item.clone()).ok())
        .collect())
}

fn save_agents(conn: &Connection, project_id: &str, agents: &[Agent], now: &str) -> Result<()> {
    let raw: String = conn.query_row(
        "SELECT state_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut state = db::parse_json_column(&raw);
    let Some(state_map) = state.as_object_mut() else {
        bail!("project {project_id} state_json is not an object");
    };
    state_map.insert("agents".to_string(), json!(agents));
    // Agent activity is not a project status report: reported_at stays put.
    conn.execute(
        "UPDATE projects SET state_json = ?2, updated_at = ?3 WHERE id = ?1",
        params![project_id, state.to_string(), now],
    )?;
    Ok(())
}
