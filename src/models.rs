use std::collections::HashSet;

use anyhow::{Result, bail};
use rusqlite::{Result as SqlResult, Row};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::db::parse_json_column;

pub const PROJECT_STATUSES: [&str; 4] = ["active", "paused", "queued", "archived"];
pub const PHASES: [&str; 4] = ["new", "active", "mature", "maintenance"];
pub const AUTONOMY_LEVELS: [&str; 5] = ["L0", "L1", "L2", "L3", "L4"];
pub const DECISION_TYPES: [&str; 5] = ["approve", "choose", "prioritize", "accept_risk", "review"];
pub const DECISION_CLASSES: [&str; 9] = [
    "general",
    "local_code",
    "tests_docs",
    "dep_patch",
    "dev_config",
    "architecture",
    "schema",
    "external",
    "production",
];
pub const PRIORITIES: [&str; 4] = ["P0", "P1", "P2", "P3"];
pub const IMPACTS: [&str; 4] = ["low", "medium", "high", "critical"];
pub const REVERSIBILITY: [&str; 3] = ["reversible", "costly", "irreversible"];
pub const RISK_CLASSES: [&str; 4] = ["R0", "R1", "R2", "R3"];
pub const COST_OF_DELAY: [&str; 3] = ["low", "medium", "high"];
pub const AGENT_STATUSES: [&str; 3] = ["running", "idle", "blocked"];
pub const MAX_AGENTS: usize = 20;

/// A sub-agent reported by the project coordinator. Not auto-detected.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Agent {
    pub role: String,
    pub status: String,
    #[serde(default)]
    pub task: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Risk {
    pub id: String,
    pub description: String,
    pub severity: String,
    #[serde(default)]
    pub mitigation: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Recommendation {
    pub option_id: String,
    #[serde(default)]
    pub rationale: Option<String>,
    #[serde(default)]
    pub confidence: Option<i64>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct OptionItem {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub tradeoffs: Option<String>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct Evidence {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(rename = "ref")]
    pub reference: String,
    pub summary: String,
    /// Must be present explicitly; serde rejects a missing field.
    pub verified: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DefaultAction {
    pub option_id: String,
    #[serde(default)]
    pub execute_at: Option<String>,
    #[serde(default)]
    pub conditions: Option<String>,
    pub requires_human: bool,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct DecisionInput {
    pub id: String,
    pub title: String,
    pub question: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// `None` means the field was omitted. Inserts default to `general`;
    /// updates keep the existing class unless a value is supplied explicitly.
    #[serde(default)]
    pub class: Option<String>,
    pub priority: String,
    pub impact: String,
    pub reversibility: String,
    pub risk_class: String,
    pub cost_of_delay: String,
    #[serde(default)]
    pub delay_impact: Option<String>,
    #[serde(default)]
    pub deadline: Option<String>,
    pub requested_by: String,
    pub recommendation: Recommendation,
    pub options: Vec<OptionItem>,
    pub evidence: Vec<Evidence>,
    pub default_action: DefaultAction,
    #[serde(default)]
    pub links: Vec<Value>,
    #[serde(default)]
    pub display: Value,
}

impl DecisionInput {
    pub fn effective_class(&self) -> &str {
        self.class.as_deref().unwrap_or("general")
    }

    pub fn options_json(&self) -> String {
        serde_json::to_string(&self.options).unwrap_or_else(|_| "[]".to_string())
    }
    pub fn recommendation_json(&self) -> String {
        serde_json::to_string(&self.recommendation).unwrap_or_else(|_| "{}".to_string())
    }
    pub fn evidence_json(&self) -> String {
        serde_json::to_string(&self.evidence).unwrap_or_else(|_| "[]".to_string())
    }
    pub fn default_action_json(&self) -> String {
        serde_json::to_string(&self.default_action).unwrap_or_else(|_| "{}".to_string())
    }
    pub fn links_json(&self) -> String {
        serde_json::to_string(&self.links).unwrap_or_else(|_| "[]".to_string())
    }
    pub fn display_json(&self) -> String {
        if self.display.is_null() {
            "{}".to_string()
        } else {
            self.display.to_string()
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct ReportPayload {
    pub project_id: String,
    pub status: String,
    pub summary: String,
    #[serde(default)]
    pub current_work: Option<String>,
    #[serde(default)]
    pub next_human_action: Option<String>,
    /// Absent => keep existing agents; present (including `[]`) => replace.
    #[serde(default)]
    pub agents: Option<Vec<Agent>>,
    #[serde(default)]
    pub risks: Vec<Risk>,
    #[serde(default)]
    pub decisions: Vec<DecisionInput>,
    #[serde(default)]
    pub attention_minutes_this_week: Option<i64>,
}

pub fn valid_decision_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("D-") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || matches!(ch, '.' | '_' | '-'))
}

fn one_of(value: &str, allowed: &[&str], field: &str) -> Result<()> {
    if allowed.contains(&value) {
        Ok(())
    } else {
        bail!("{field} must be one of {allowed:?}, got {value:?}")
    }
}

fn non_empty(value: &str, field: &str) -> Result<()> {
    if value.trim().is_empty() {
        bail!("{field} must not be empty");
    }
    Ok(())
}

pub fn validate_decision(decision: &DecisionInput) -> Result<()> {
    let prefix = format!("decision {}", decision.id);
    if !valid_decision_id(&decision.id) {
        bail!(
            "decision id {:?} must match ^D-[A-Za-z0-9._-]+$",
            decision.id
        );
    }
    non_empty(&decision.title, &format!("{prefix}: title"))?;
    non_empty(&decision.question, &format!("{prefix}: question"))?;
    one_of(&decision.kind, &DECISION_TYPES, &format!("{prefix}: type"))?;
    one_of(
        decision.effective_class(),
        &DECISION_CLASSES,
        &format!("{prefix}: class"),
    )?;
    one_of(
        &decision.priority,
        &PRIORITIES,
        &format!("{prefix}: priority"),
    )?;
    one_of(&decision.impact, &IMPACTS, &format!("{prefix}: impact"))?;
    one_of(
        &decision.reversibility,
        &REVERSIBILITY,
        &format!("{prefix}: reversibility"),
    )?;
    one_of(
        &decision.risk_class,
        &RISK_CLASSES,
        &format!("{prefix}: risk_class"),
    )?;
    one_of(
        &decision.cost_of_delay,
        &COST_OF_DELAY,
        &format!("{prefix}: cost_of_delay"),
    )?;
    non_empty(&decision.requested_by, &format!("{prefix}: requested_by"))?;

    if decision.options.len() < 2 {
        bail!(
            "{prefix}: options must contain at least 2 entries, got {}",
            decision.options.len()
        );
    }
    let mut option_ids = HashSet::new();
    for option in &decision.options {
        non_empty(&option.id, &format!("{prefix}: option id"))?;
        non_empty(&option.label, &format!("{prefix}: option label"))?;
        if !option_ids.insert(option.id.as_str()) {
            bail!("{prefix}: duplicate option id {:?}", option.id);
        }
    }
    if !option_ids.contains(decision.recommendation.option_id.as_str()) {
        bail!(
            "{prefix}: recommendation.option_id {:?} is not one of the options",
            decision.recommendation.option_id
        );
    }
    non_empty(
        decision.recommendation.rationale.as_deref().unwrap_or(""),
        &format!("{prefix}: recommendation.rationale"),
    )?;
    match decision.recommendation.confidence {
        Some(confidence) if (0..=100).contains(&confidence) => {}
        Some(confidence) => {
            bail!("{prefix}: recommendation.confidence must be 0..100, got {confidence}")
        }
        None => bail!("{prefix}: recommendation.confidence is required (0..100)"),
    }
    if !option_ids.contains(decision.default_action.option_id.as_str()) {
        bail!(
            "{prefix}: default_action.option_id {:?} is not one of the options",
            decision.default_action.option_id
        );
    }

    if decision.evidence.is_empty() {
        bail!("{prefix}: evidence must not be empty");
    }
    for evidence in &decision.evidence {
        non_empty(&evidence.kind, &format!("{prefix}: evidence.type"))?;
        non_empty(&evidence.reference, &format!("{prefix}: evidence.ref"))?;
        non_empty(&evidence.summary, &format!("{prefix}: evidence.summary"))?;
    }

    if let Some(deadline) = &decision.deadline
        && !deadline.trim().is_empty()
    {
        crate::db::parse_iso(deadline)
            .map_err(|error| anyhow::anyhow!("{prefix}: invalid deadline: {error}"))?;
    }
    if matches!(decision.priority.as_str(), "P0" | "P1")
        && decision
            .deadline
            .as_deref()
            .map(str::trim)
            .unwrap_or("")
            .is_empty()
    {
        bail!("{prefix}: priority {} requires deadline", decision.priority);
    }

    if decision.risk_class == "R3" && !decision.default_action.requires_human {
        bail!("{prefix}: R3 requires default_action.requires_human=true; a human must decide");
    }
    let execute_at = decision
        .default_action
        .execute_at
        .as_deref()
        .map(str::trim)
        .unwrap_or("");
    if execute_at.is_empty() {
        bail!("{prefix}: default_action.execute_at must not be empty");
    }
    crate::db::parse_iso(execute_at)
        .map_err(|error| anyhow::anyhow!("{prefix}: invalid execute_at: {error}"))?;
    Ok(())
}

pub fn validate_agents(agents: &[Agent]) -> Result<()> {
    if agents.len() > MAX_AGENTS {
        bail!(
            "agents must contain at most {MAX_AGENTS} entries, got {}",
            agents.len()
        );
    }
    for (index, agent) in agents.iter().enumerate() {
        non_empty(&agent.role, &format!("agents[{index}]: role"))?;
        one_of(
            &agent.status,
            &AGENT_STATUSES,
            &format!("agents[{index}]: status"),
        )?;
    }
    Ok(())
}

pub fn project_from_row(row: &Row<'_>) -> SqlResult<Value> {
    let get_json = |name: &str| -> SqlResult<Value> {
        let raw: String = row.get(name)?;
        Ok(parse_json_column(&raw))
    };
    Ok(json!({
        "id": row.get::<_, String>("id")?,
        "name": row.get::<_, String>("name")?,
        "status": row.get::<_, String>("status")?,
        "phase": row.get::<_, String>("phase")?,
        "goal": row.get::<_, String>("goal")?,
        "non_goals": get_json("non_goals_json")?,
        "autonomy": row.get::<_, String>("autonomy_level")?,
        "risk_caps": get_json("risk_caps_json")?,
        "envelope": get_json("envelope_json")?,
        "attention": get_json("attention_json")?,
        "state": get_json("state_json")?,
        "metrics": get_json("metrics_json")?,
        "memory": get_json("memory_json")?,
        "is_demo": row.get::<_, i64>("is_demo")? == 1,
        "workspace": row.get::<_, Option<String>>("workspace")?,
        "created_at": row.get::<_, String>("created_at")?,
        "updated_at": row.get::<_, String>("updated_at")?,
    }))
}

pub fn decision_from_row(row: &Row<'_>) -> SqlResult<Value> {
    let get_json = |name: &str| -> SqlResult<Value> {
        let raw: String = row.get(name)?;
        Ok(parse_json_column(&raw))
    };
    let decided: Option<String> = row.get("decided_json")?;
    let outcome: Option<String> = row.get("outcome_json")?;
    Ok(json!({
        "id": row.get::<_, String>("id")?,
        "project_id": row.get::<_, String>("project_id")?,
        "title": row.get::<_, String>("title")?,
        "question": row.get::<_, String>("question")?,
        "type": row.get::<_, String>("type")?,
        "class": row.get::<_, String>("class")?,
        "status": row.get::<_, String>("status")?,
        "priority": row.get::<_, String>("priority")?,
        "impact": row.get::<_, String>("impact")?,
        "reversibility": row.get::<_, String>("reversibility")?,
        "risk_class": row.get::<_, String>("risk_class")?,
        "cost_of_delay": row.get::<_, String>("cost_of_delay")?,
        "delay_impact": row.get::<_, Option<String>>("delay_impact")?,
        "created_at": row.get::<_, String>("created_at")?,
        "deadline": row.get::<_, Option<String>>("deadline")?,
        "batch_id": row.get::<_, Option<String>>("batch_id")?,
        "requested_by": row.get::<_, String>("requested_by")?,
        "decision_maker": row.get::<_, String>("decision_maker")?,
        "recommendation": get_json("recommendation_json")?,
        "options": get_json("options_json")?,
        "evidence": get_json("evidence_json")?,
        "default_action": get_json("default_action_json")?,
        "decided": decided.map(|raw| parse_json_column(&raw)),
        "outcome": outcome.map(|raw| parse_json_column(&raw)),
        "links": get_json("links_json")?,
        "display": get_json("display_json")?,
        "is_demo": row.get::<_, i64>("is_demo")? == 1,
        "updated_at": row.get::<_, String>("updated_at")?,
    }))
}

pub fn batch_from_row(row: &Row<'_>) -> SqlResult<Value> {
    let get_json = |name: &str| -> SqlResult<Value> {
        let raw: String = row.get(name)?;
        Ok(parse_json_column(&raw))
    };
    Ok(json!({
        "id": row.get::<_, String>("id")?,
        "date": row.get::<_, String>("date")?,
        "window": row.get::<_, String>("window")?,
        "type": row.get::<_, String>("type")?,
        "status": row.get::<_, String>("status")?,
        "project_ids": get_json("project_ids_json")?,
        "decision_ids": get_json("decision_ids_json")?,
        "human_minutes": row.get::<_, Option<i64>>("human_minutes")?,
        "outcome": row.get::<_, Option<String>>("outcome_json")?.map(|raw| parse_json_column(&raw)),
        "is_demo": row.get::<_, i64>("is_demo")? == 1,
    }))
}

pub fn audit_from_row(row: &Row<'_>) -> SqlResult<Value> {
    let payload: String = row.get("payload_json")?;
    Ok(json!({
        "id": row.get::<_, String>("id")?,
        "date": row.get::<_, String>("date")?,
        "type": row.get::<_, String>("type")?,
        "summary": row.get::<_, String>("summary")?,
        "payload": parse_json_column(&payload),
        "is_demo": row.get::<_, i64>("is_demo")? == 1,
        "created_at": row.get::<_, String>("created_at")?,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_decision() -> DecisionInput {
        serde_json::from_value(json!({
            "id": "D-TEST-001",
            "title": "Approve migration",
            "question": "Run it tonight?",
            "type": "approve",
            "priority": "P1",
            "impact": "high",
            "reversibility": "costly",
            "risk_class": "R3",
            "cost_of_delay": "high",
            "deadline": "2026-12-12T17:00:00+08:00",
            "requested_by": "backend",
            "recommendation": {"option_id": "approve", "rationale": "tested", "confidence": 80},
            "options": [
                {"id": "approve", "label": "Approve"},
                {"id": "reject", "label": "Reject"}
            ],
            "evidence": [
                {"type": "test", "ref": "tests/cli.rs", "summary": "passing", "verified": true}
            ],
            "default_action": {
                "option_id": "approve",
                "execute_at": "2026-12-12T17:00:00+08:00",
                "requires_human": true
            }
        }))
        .unwrap()
    }

    #[test]
    fn valid_decision_id_shape() {
        assert!(valid_decision_id("D-DEMO-001"));
        assert!(valid_decision_id("D-a.b_c-9"));
        assert!(!valid_decision_id("demo-1"));
        assert!(!valid_decision_id("D-"));
        assert!(!valid_decision_id("D-has space"));
    }

    #[test]
    fn accepts_a_well_formed_decision() {
        validate_decision(&valid_decision()).unwrap();
    }

    #[test]
    fn rejects_short_option_list() {
        let mut decision = valid_decision();
        decision.options.pop();
        let error = validate_decision(&decision).unwrap_err().to_string();
        assert!(error.contains("at least 2"));
    }

    #[test]
    fn rejects_recommendation_outside_options() {
        let mut decision = valid_decision();
        decision.recommendation.option_id = "other".to_string();
        let error = validate_decision(&decision).unwrap_err().to_string();
        assert!(error.contains("recommendation.option_id"));
    }

    #[test]
    fn rejects_empty_evidence() {
        let mut decision = valid_decision();
        decision.evidence.clear();
        assert!(validate_decision(&decision).is_err());
    }

    #[test]
    fn rejects_p1_without_deadline() {
        let mut decision = valid_decision();
        decision.deadline = None;
        let error = validate_decision(&decision).unwrap_err().to_string();
        assert!(error.contains("requires deadline"));
    }

    #[test]
    fn rejects_r3_without_human_default() {
        let mut decision = valid_decision();
        decision.default_action.requires_human = false;
        let error = validate_decision(&decision).unwrap_err().to_string();
        assert!(error.contains("requires_human"));
    }

    #[test]
    fn rejects_duplicate_option_ids() {
        let mut decision = valid_decision();
        decision.options[1].id = "approve".to_string();
        let error = validate_decision(&decision).unwrap_err().to_string();
        assert!(error.contains("duplicate option"));
    }

    #[test]
    fn rejects_missing_rationale_or_bad_confidence() {
        let mut no_rationale = valid_decision();
        no_rationale.recommendation.rationale = None;
        let error = validate_decision(&no_rationale).unwrap_err().to_string();
        assert!(error.contains("rationale"));

        let mut bad_confidence = valid_decision();
        bad_confidence.recommendation.confidence = Some(101);
        let error = validate_decision(&bad_confidence).unwrap_err().to_string();
        assert!(error.contains("0..100"));

        let mut no_confidence = valid_decision();
        no_confidence.recommendation.confidence = None;
        assert!(validate_decision(&no_confidence).is_err());
    }

    #[test]
    fn validates_agent_role_status_and_count() {
        let good = vec![Agent {
            role: "backend".to_string(),
            status: "running".to_string(),
            task: None,
        }];
        validate_agents(&good).unwrap();

        let mut bad_status = good.clone();
        bad_status[0].status = "busy".to_string();
        let error = validate_agents(&bad_status).unwrap_err().to_string();
        assert!(error.contains("status must be one of"));

        let mut empty_role = good.clone();
        empty_role[0].role = "   ".to_string();
        let error = validate_agents(&empty_role).unwrap_err().to_string();
        assert!(error.contains("role must not be empty"));

        let too_many: Vec<Agent> = (0..=MAX_AGENTS)
            .map(|index| Agent {
                role: format!("agent-{index}"),
                status: "idle".to_string(),
                task: None,
            })
            .collect();
        let error = validate_agents(&too_many).unwrap_err().to_string();
        assert!(error.contains("at most 20"));
    }

    #[test]
    fn rejects_missing_or_invalid_execute_at() {
        let mut missing = valid_decision();
        missing.default_action.execute_at = None;
        let error = validate_decision(&missing).unwrap_err().to_string();
        assert!(error.contains("execute_at"));

        let mut invalid = valid_decision();
        invalid.default_action.execute_at = Some("tomorrow".to_string());
        assert!(validate_decision(&invalid).is_err());
    }
}
