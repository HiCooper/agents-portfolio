use std::fs;
use std::io::Read;

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::models::{DecisionInput, ReportPayload, validate_agents, validate_decision};
use crate::render;

const MAX_CARDS_PER_REPORT: usize = 3;

pub fn run(
    cli: &Cli,
    conn: &mut Connection,
    project_id: &str,
    file: &str,
    dry_run: bool,
) -> Result<i32> {
    let raw = if file == "-" {
        let mut buffer = String::new();
        std::io::stdin()
            .read_to_string(&mut buffer)
            .context("reading report payload from stdin")?;
        buffer
    } else {
        fs::read_to_string(file).with_context(|| format!("reading report payload {file}"))?
    };
    let payload: ReportPayload =
        serde_json::from_str(&raw).context("report payload is not valid JSON")?;

    if payload.project_id != project_id {
        bail!(
            "payload.project_id {:?} does not match --project {:?}",
            payload.project_id,
            project_id
        );
    }
    if payload.decisions.len() > MAX_CARDS_PER_REPORT {
        bail!(
            "report contains {} decisions; at most {} per report",
            payload.decisions.len(),
            MAX_CARDS_PER_REPORT
        );
    }
    if payload.status.trim().is_empty() {
        bail!("report status must not be empty");
    }
    if payload.summary.trim().is_empty() {
        bail!("report summary must not be empty");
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

    for decision in &payload.decisions {
        validate_decision(decision)?;
    }
    if let Some(agents) = &payload.agents {
        validate_agents(agents)?;
    }
    let existing = classify_existing(conn, project_id, &payload.decisions)?;
    let mut accepted = Vec::new();
    let mut updated = Vec::new();
    for (decision, state) in payload.decisions.iter().zip(existing.iter()) {
        match state {
            Existing::New => accepted.push(decision.id.clone()),
            Existing::Update => updated.push(decision.id.clone()),
        }
    }
    let warnings: Vec<String> = Vec::new();

    if dry_run {
        let mut would_accept: Vec<String> = accepted.clone();
        would_accept.extend(updated.iter().cloned());
        if cli.json {
            emit_json(&json!({
                "ok": true,
                "would_accept": would_accept,
                "warnings": warnings
            }));
        } else {
            println!("dry-run: would accept {} card(s)", would_accept.len());
            for warning in &warnings {
                println!("warning: {warning}");
            }
        }
        return Ok(0);
    }

    let tx = conn.transaction()?;
    apply_project_state(&tx, &payload, project_id)?;
    for (decision, state) in payload.decisions.iter().zip(existing.iter()) {
        match state {
            Existing::New => insert_decision(&tx, project_id, decision)?,
            Existing::Update => update_decision(&tx, decision)?,
        }
    }
    db::log_event(
        &tx,
        "report",
        "project",
        Some(project_id),
        json!({"accepted": accepted, "updated": updated}),
    )?;
    tx.commit()?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "accepted": accepted,
            "updated": updated,
            "warnings": warnings
        }));
    } else {
        println!("{}", render::report(&accepted, &updated, &warnings));
    }
    Ok(0)
}

enum Existing {
    New,
    Update,
}

fn classify_existing(
    conn: &Connection,
    project_id: &str,
    decisions: &[DecisionInput],
) -> Result<Vec<Existing>> {
    let mut states = Vec::with_capacity(decisions.len());
    for decision in decisions {
        let row: Option<(String, String)> = conn
            .query_row(
                "SELECT project_id, status FROM decisions WHERE id = ?1",
                params![decision.id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()?;
        match row {
            None => states.push(Existing::New),
            Some((existing_project, status)) => {
                if existing_project != project_id {
                    bail!(
                        "decision {} already belongs to project {}",
                        decision.id,
                        existing_project
                    );
                }
                if status != "open" {
                    bail!(
                        "decision {} is {}; only open decisions can be updated",
                        decision.id,
                        status
                    );
                }
                states.push(Existing::Update);
            }
        }
    }
    Ok(states)
}

fn apply_project_state(conn: &Connection, payload: &ReportPayload, project_id: &str) -> Result<()> {
    let raw: String = conn.query_row(
        "SELECT state_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut state = db::parse_json_column(&raw);
    let Some(state_map) = state.as_object_mut() else {
        bail!("project {project_id} state_json is not an object");
    };
    state_map.insert("status".to_string(), json!(payload.status));
    state_map.insert("summary".to_string(), json!(payload.summary));
    state_map.insert(
        "current_work".to_string(),
        payload
            .current_work
            .as_ref()
            .map(|value| json!(value))
            .unwrap_or(Value::Null),
    );
    state_map.insert(
        "next_human_action".to_string(),
        payload
            .next_human_action
            .as_ref()
            .map(|value| json!(value))
            .unwrap_or(Value::Null),
    );
    state_map.insert("risks".to_string(), json!(payload.risks));
    // Only touch agents when the field was present; `[]` cleared it is intentional.
    if let Some(agents) = &payload.agents {
        state_map.insert("agents".to_string(), json!(agents));
    }
    state_map.insert("reported_at".to_string(), json!(db::now_iso()));

    let attention_raw: String = conn.query_row(
        "SELECT attention_json FROM projects WHERE id = ?1",
        params![project_id],
        |row| row.get(0),
    )?;
    let mut attention = db::parse_json_column(&attention_raw);
    if !attention.is_object() {
        attention = json!({});
    }
    if let Some(minutes) = payload.attention_minutes_this_week {
        attention
            .as_object_mut()
            .expect("attention was normalized to an object")
            .insert("minutes_this_week".to_string(), json!(minutes));
    }

    conn.execute(
        "UPDATE projects SET state_json = ?2, attention_json = ?3, updated_at = ?4 WHERE id = ?1",
        params![
            project_id,
            state.to_string(),
            attention.to_string(),
            db::now_iso()
        ],
    )?;
    Ok(())
}

fn insert_decision(conn: &Connection, project_id: &str, decision: &DecisionInput) -> Result<()> {
    let now = db::now_iso();
    conn.execute(
        "INSERT INTO decisions(
            id, project_id, title, question, type, status, priority, impact,
            reversibility, risk_class, cost_of_delay, delay_impact, created_at,
            deadline, requested_by, decision_maker, recommendation_json,
            options_json, evidence_json, default_action_json, links_json,
            display_json, class, is_demo, updated_at
         ) VALUES(?1, ?2, ?3, ?4, ?5, 'open', ?6, ?7,
                  ?8, ?9, ?10, ?11, ?12, ?13, ?14, 'human', ?15, ?16, ?17, ?18,
                  ?19, ?20, ?21, 0, ?12)",
        params![
            decision.id,
            project_id,
            decision.title,
            decision.question,
            decision.kind,
            decision.priority,
            decision.impact,
            decision.reversibility,
            decision.risk_class,
            decision.cost_of_delay,
            decision.delay_impact,
            now,
            decision.deadline,
            decision.requested_by,
            decision.recommendation_json(),
            decision.options_json(),
            decision.evidence_json(),
            decision.default_action_json(),
            decision.links_json(),
            decision.display_json(),
            decision.effective_class()
        ],
    )
    .with_context(|| format!("inserting decision {}", decision.id))?;
    Ok(())
}

fn update_decision(conn: &Connection, decision: &DecisionInput) -> Result<()> {
    let changed = conn
        .execute(
            "UPDATE decisions SET
            title = ?2, question = ?3, type = ?4, priority = ?5, impact = ?6,
            reversibility = ?7, risk_class = ?8, cost_of_delay = ?9,
            delay_impact = ?10, deadline = ?11, requested_by = ?12,
            recommendation_json = ?13, options_json = ?14, evidence_json = ?15,
            default_action_json = ?16, links_json = ?17, display_json = ?18,
            class = COALESCE(?19, class), updated_at = ?20
         WHERE id = ?1 AND status = 'open'",
            params![
                decision.id,
                decision.title,
                decision.question,
                decision.kind,
                decision.priority,
                decision.impact,
                decision.reversibility,
                decision.risk_class,
                decision.cost_of_delay,
                decision.delay_impact,
                decision.deadline,
                decision.requested_by,
                decision.recommendation_json(),
                decision.options_json(),
                decision.evidence_json(),
                decision.default_action_json(),
                decision.links_json(),
                decision.display_json(),
                decision.class.as_deref(),
                db::now_iso()
            ],
        )
        .with_context(|| format!("updating decision {}", decision.id))?;
    if changed == 0 {
        bail!(
            "decision {} is no longer open; refusing to overwrite",
            decision.id
        );
    }
    Ok(())
}
