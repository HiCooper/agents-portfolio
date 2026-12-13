use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use rusqlite::OptionalExtension;
use serde_json::{Value, json};
use tempfile::TempDir;

static UNIQUE: AtomicUsize = AtomicUsize::new(0);

fn bin() -> &'static str {
    env!("CARGO_BIN_EXE_cs")
}

struct Env {
    dir: TempDir,
    db: PathBuf,
}

impl Env {
    fn new() -> Self {
        let dir = TempDir::new().unwrap();
        let db = dir.path().join("portfolio.db");
        Self { dir, db }
    }

    fn command(&self, args: &[&str]) -> Command {
        let mut command = Command::new(bin());
        command
            .arg("--db")
            .arg(&self.db)
            .args(args)
            .env_remove("PORTFOLIO_DB")
            .env_remove("PORTFOLIO_NOW")
            .env_remove("CS_NOTIFY_OSASCRIPT");
        command
    }

    fn run(&self, args: &[&str]) -> Output {
        self.command(args).output().unwrap()
    }

    fn run_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> Output {
        let mut command = self.command(args);
        for (key, value) in envs {
            command.env(key, value);
        }
        command.output().unwrap()
    }

    fn json(&self, args: &[&str]) -> Value {
        self.json_from(self.run(args), args)
    }

    fn json_with_env(&self, args: &[&str], envs: &[(&str, &str)]) -> Value {
        self.json_from(self.run_with_env(args, envs), args)
    }

    fn json_from(&self, output: Output, args: &[&str]) -> Value {
        assert!(
            output.status.success(),
            "cs {args:?} failed\nstderr: {}\nstdout: {}",
            String::from_utf8_lossy(&output.stderr),
            String::from_utf8_lossy(&output.stdout)
        );
        serde_json::from_slice(&output.stdout).unwrap_or_else(|error| {
            panic!(
                "cs {args:?} did not emit JSON: {error}\nstdout: {}",
                String::from_utf8_lossy(&output.stdout)
            )
        })
    }

    fn fail(&self, args: &[&str]) -> Output {
        let output = self.run(args);
        assert!(
            !output.status.success(),
            "cs {args:?} unexpectedly succeeded: {}",
            String::from_utf8_lossy(&output.stdout)
        );
        output
    }

    fn init_demo(&self) {
        let output = self.run(&["init", "--demo"]);
        assert!(
            output.status.success(),
            "init --demo failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn add_project(&self, id: &str) {
        let output = self.run(&[
            "project",
            "add",
            "--id",
            id,
            "--name",
            "Test project",
            "--goal",
            "Ship v0",
        ]);
        assert!(
            output.status.success(),
            "project add failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn add_project_with_file(&self, id: &str, extra: &Value) {
        let path = self.write_payload(extra);
        let output = self.run(&[
            "project",
            "add",
            "--id",
            id,
            "--name",
            id,
            "--goal",
            "goal",
            "--file",
            path.to_str().unwrap(),
        ]);
        assert!(
            output.status.success(),
            "project add --file failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }

    fn report_ok(&self, payload: &Value) -> Value {
        let path = self.write_payload(payload);
        let project = payload["project_id"].as_str().unwrap().to_string();
        self.json(&[
            "report",
            "--project",
            &project,
            "--file",
            path.to_str().unwrap(),
            "--json",
        ])
    }

    fn write_payload(&self, payload: &Value) -> PathBuf {
        let n = UNIQUE.fetch_add(1, Ordering::SeqCst);
        let path = self.dir.path().join(format!("report-{n}.json"));
        fs::write(&path, serde_json::to_vec_pretty(payload).unwrap()).unwrap();
        path
    }

    fn conn(&self) -> rusqlite::Connection {
        rusqlite::Connection::open(&self.db).unwrap()
    }
}

fn card(id: &str, priority: &str, deadline: Option<&str>) -> Value {
    let mut value = json!({
        "id": id,
        "title": format!("Card {id}"),
        "question": "Proceed?",
        "type": "choose",
        "priority": priority,
        "impact": "high",
        "reversibility": "costly",
        "risk_class": "R2",
        "cost_of_delay": "high",
        "requested_by": "backend",
        "recommendation": {"option_id": "a", "rationale": "tested", "confidence": 80},
        "options": [
            {"id": "a", "label": "A", "description": "first", "tradeoffs": "none"},
            {"id": "b", "label": "B", "description": "second", "tradeoffs": "some"}
        ],
        "evidence": [
            {"type": "test", "ref": "tests/cli.rs", "summary": "passing", "verified": true}
        ],
        "default_action": {"option_id": "a", "execute_at": FUTURE, "requires_human": false},
        "links": [],
        "display": {"time_to_decide_minutes": 2}
    });
    if let Some(deadline) = deadline {
        value["deadline"] = json!(deadline);
    }
    value
}

fn report_payload(project: &str, cards: Vec<Value>) -> Value {
    json!({
        "project_id": project,
        "status": "running",
        "summary": "checkpoint reported",
        "current_work": "v0",
        "next_human_action": "review",
        "risks": [],
        "decisions": cards,
        "attention_minutes_this_week": 5
    })
}

/// Same state-only checkpoint, but with the `agents` field explicitly present.
fn report_payload_with_agents(project: &str, agents: Value) -> Value {
    let mut payload = report_payload(project, Vec::new());
    payload["agents"] = agents;
    payload
}

fn project_by_id<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["id"] == id)
        .unwrap_or_else(|| panic!("project {id} missing from today view"))
}

const FUTURE: &str = "2030-01-01T09:00:00+08:00";
const NOW_BEFORE: &str = "2026-12-13T08:00:00+08:00";
const NOW_DECISION: &str = "2026-12-13T11:35:00+08:00";
const NOW_AUDIT: &str = "2026-12-13T18:00:00+08:00";

#[test]
fn init_creates_schema_and_is_idempotent() {
    let env = Env::new();
    let first = env.run(&["init"]);
    assert!(first.status.success());
    let second = env.run(&["init"]);
    assert!(second.status.success(), "init must be idempotent");
    let conn = env.conn();
    for table in [
        "meta",
        "projects",
        "decisions",
        "batches",
        "audits",
        "actions",
        "attention_days",
        "promotions",
        "events",
    ] {
        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM sqlite_master WHERE type='table' AND name=?1",
                [table],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(count, 1, "missing table {table}");
    }
    let version: String = conn
        .query_row(
            "SELECT value FROM meta WHERE key='schema_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "3");
}

#[test]
fn init_demo_seeds_three_projects() {
    let env = Env::new();
    env.init_demo();
    let view = env.json(&["project", "list", "--json"]);
    assert_eq!(view["ok"], true);
    let projects = view["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 3);
    assert!(projects.iter().all(|project| project["is_demo"] == true));
}

#[test]
fn demo_seed_assigns_representative_classes_and_can_be_rebuilt() {
    let env = Env::new();
    env.init_demo();
    let classes = |project: &str| -> Vec<String> {
        env.json(&["decisions", "--project", project, "--json"])["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|decision| decision["class"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(classes("demo-b"), vec!["architecture"]);
    let mut demo_c = classes("demo-c");
    demo_c.sort();
    assert_eq!(demo_c, vec!["local_code", "production"]);

    env.json(&["demo", "reset", "--json"]);
    env.init_demo();
    assert_eq!(classes("demo-b"), vec!["architecture"]);
}

#[test]
fn project_add_list_show() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let list = env.json(&["project", "list", "--json"]);
    assert_eq!(list["projects"].as_array().unwrap().len(), 1);
    let show = env.json(&["project", "show", "p1", "--json"]);
    assert_eq!(show["project"]["id"], "p1");
    assert_eq!(show["project"]["autonomy"], "L0");

    let file = env.write_payload(&json!({
        "phase": "mature",
        "autonomy_level": "L2",
        "state": {"summary": "from file"}
    }));
    let output = env.run(&[
        "project",
        "add",
        "--id",
        "p2",
        "--name",
        "P2",
        "--goal",
        "g",
        "--file",
        file.to_str().unwrap(),
    ]);
    assert!(
        output.status.success(),
        "project add --file failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let show = env.json(&["project", "show", "p2", "--json"]);
    assert_eq!(show["project"]["phase"], "mature");
    assert_eq!(show["project"]["autonomy"], "L2");
    let duplicate = env.fail(&["project", "add", "--id", "p1", "--name", "x", "--goal", "y"]);
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already exists"));
    let missing = env.fail(&["project", "show", "nope"]);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("not found"));
}

#[test]
fn today_json_shape_with_demo() {
    let env = Env::new();
    env.init_demo();
    let view = env.json(&["today", "--json"]);
    assert_eq!(view["ok"], true);
    assert_eq!(view["projects"].as_array().unwrap().len(), 3);
    assert!(view["attention"]["windows_planned"].as_i64().unwrap() >= 1);
    let batch = &view["next_batch"];
    assert!(!batch.is_null(), "demo data must produce a next batch");
    let decisions = batch["decisions"].as_array().unwrap();
    assert!(!decisions.is_empty());
    assert!(decisions.len() <= 3);
    let project_ids = batch["project_ids"].as_array().unwrap();
    assert_eq!(project_ids.len(), 1);
    let project = project_ids[0].as_str().unwrap();
    assert!(
        decisions
            .iter()
            .all(|decision| decision["project_id"] == project)
    );
    assert!(
        decisions
            .iter()
            .all(|decision| decision["batch_id"] == batch["id"]),
        "today cards must carry next_batch.id"
    );

    let second = env.json(&["today", "--json"]);
    assert_eq!(
        second["next_batch"]["id"], batch["id"],
        "planned batch must be reused"
    );
}

#[test]
fn init_demo_refuses_real_projects() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("real1");
    let output = env.fail(&["init", "--demo"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("real project"));
}

#[test]
fn portfolio_db_env_overrides_default_path() {
    let dir = TempDir::new().unwrap();
    let db = dir.path().join("env.db");
    let output = Command::new(bin())
        .env("PORTFOLIO_DB", &db)
        .args(["init", "--demo"])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "init via PORTFOLIO_DB failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let output = Command::new(bin())
        .env("PORTFOLIO_DB", &db)
        .args(["project", "list", "--json"])
        .output()
        .unwrap();
    assert!(output.status.success());
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(view["projects"].as_array().unwrap().len(), 3);
}

#[test]
fn report_validates_summary_rationale_confidence_and_execute_at() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let mut empty_summary = report_payload("p1", vec![card("D-SUM", "P2", None)]);
    empty_summary["summary"] = json!("");
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&empty_summary).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("summary"));

    let mut empty_rationale = card("D-RAT", "P2", None);
    empty_rationale["recommendation"]["rationale"] = json!("");
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload("p1", vec![empty_rationale]))
            .to_str()
            .unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("rationale"));

    let mut bad_confidence = card("D-CONF", "P2", None);
    bad_confidence["recommendation"]["confidence"] = json!(101);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload("p1", vec![bad_confidence]))
            .to_str()
            .unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("0..100"));

    let mut no_execute_at = card("D-AT", "P2", None);
    no_execute_at["default_action"]
        .as_object_mut()
        .unwrap()
        .remove("execute_at");
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload(
            "p1",
            vec![card("D-AT-GOOD", "P2", None), no_execute_at],
        ))
        .to_str()
        .unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("execute_at"));
    let count: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM decisions WHERE id='D-AT-GOOD'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "a failed report must not write any card");

    let mut invalid_execute_at = card("D-AT2", "P2", None);
    invalid_execute_at["default_action"]["execute_at"] = json!("tomorrow");
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload("p1", vec![invalid_execute_at]))
            .to_str()
            .unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("execute_at"));
}

#[test]
fn report_is_atomic_and_dry_run_does_not_write() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let mut invalid = card("D-BAD", "P2", None);
    invalid["options"] = json!([{"id": "a", "label": "A"}]);
    let payload = report_payload("p1", vec![card("D-GOOD", "P2", None), invalid]);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&payload).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("at least 2"));
    let count: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM decisions WHERE id='D-GOOD'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "a failed report must not write any card");

    let dry = env.write_payload(&report_payload("p1", vec![card("D-DRY", "P2", None)]));
    let view = env.json(&[
        "report",
        "--project",
        "p1",
        "--file",
        dry.to_str().unwrap(),
        "--dry-run",
        "--json",
    ]);
    assert_eq!(view["would_accept"][0], "D-DRY");
    let count: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM decisions WHERE id='D-DRY'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "--dry-run must not write");
}

#[test]
fn report_accepts_one_to_three_cards_and_rejects_a_fourth() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let two = report_payload(
        "p1",
        vec![card("D-P1-1", "P2", None), card("D-P1-2", "P3", None)],
    );
    let accepted = env.report_ok(&two);
    assert_eq!(accepted["accepted"].as_array().unwrap().len(), 2);

    let four = report_payload(
        "p1",
        vec![
            card("D-P1-3", "P3", None),
            card("D-P1-4", "P3", None),
            card("D-P1-5", "P3", None),
            card("D-P1-6", "P3", None),
        ],
    );
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&four).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("at most 3"));
}

#[test]
fn report_validates_evidence_default_and_r3() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let mut no_evidence = card("D-EVID", "P2", None);
    no_evidence["evidence"] = json!([]);
    let payload = report_payload("p1", vec![no_evidence]);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&payload).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("evidence"));

    let mut no_default = card("D-DEFAULT", "P2", None);
    no_default.as_object_mut().unwrap().remove("default_action");
    let payload = report_payload("p1", vec![no_default]);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&payload).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("default_action"));

    let mut r3_auto = card("D-R3", "P2", None);
    r3_auto["risk_class"] = json!("R3");
    r3_auto["default_action"]["requires_human"] = json!(false);
    let payload = report_payload("p1", vec![r3_auto]);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&payload).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("requires_human"));

    let mut missing_verified = card("D-VERIFIED", "P2", None);
    missing_verified["evidence"][0]
        .as_object_mut()
        .unwrap()
        .remove("verified");
    let payload = report_payload("p1", vec![missing_verified]);
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&payload).to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("verified"));
}

#[test]
fn report_updates_open_card_and_rejects_after_decision() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let first = report_payload("p1", vec![card("D-UPD", "P2", None)]);
    env.report_ok(&first);

    let mut changed = card("D-UPD", "P2", None);
    changed["title"] = json!("Updated title");
    let second = env.report_ok(&report_payload("p1", vec![changed]));
    assert_eq!(second["updated"].as_array().unwrap().len(), 1);
    assert_eq!(second["accepted"].as_array().unwrap().len(), 0);

    let decide = env.run(&["decide", "D-UPD", "a"]);
    assert!(decide.status.success());

    let third = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload("p1", vec![card("D-UPD", "P2", None)]))
            .to_str()
            .unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&third.stderr).contains("only open"));
}

#[test]
fn report_reads_payload_from_stdin() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let payload = report_payload("p1", vec![card("D-STDIN", "P2", None)]);
    let mut child = env
        .command(&["report", "--project", "p1", "--file", "-", "--json"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(payload.to_string().as_bytes())
        .unwrap();
    let output = child.wait_with_output().unwrap();
    assert!(
        output.status.success(),
        "stdin report failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(view["accepted"][0], "D-STDIN");
}

#[test]
fn report_agents_flow_into_today_project_details() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let agents = json!([
        {"role": "architect", "status": "running", "task": "冻结接口契约"},
        {"role": "frontend", "status": "running", "task": "重做页面"},
        {"role": "backend", "status": "idle", "task": null},
        {"role": "qa", "status": "blocked"}
    ]);
    env.report_ok(&report_payload_with_agents("p1", agents));

    let today = env.json(&["today", "--json"]);
    let project = project_by_id(&today, "p1");
    assert_eq!(project["goal"], "Ship v0");
    assert_eq!(project["current_work"], "v0");
    assert_eq!(project["agents"].as_array().unwrap().len(), 4);
    assert_eq!(project["agents"][0]["role"], "architect");
    assert_eq!(project["agents"][0]["status"], "running");
    assert_eq!(project["agents"][2]["task"], Value::Null);
    assert_eq!(project["agents"][3]["task"], Value::Null);
    assert_eq!(project["agents_running"], 2);
    assert!(
        project["reported_at"].as_str().unwrap().ends_with("+08:00"),
        "reported_at must be an ISO 8601 +08:00 timestamp: {}",
        project["reported_at"]
    );
}

#[test]
fn today_project_details_default_to_null_and_empty() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    // No report yet: goal survives, detail fields degrade to null/[].
    let today = env.json(&["today", "--json"]);
    let project = project_by_id(&today, "p1");
    assert_eq!(project["goal"], "Ship v0");
    assert_eq!(project["current_work"], Value::Null);
    assert_eq!(project["agents"], json!([]));
    assert_eq!(project["agents_running"], 0);
    assert_eq!(project["reported_at"], Value::Null);
}

#[test]
fn report_rejects_invalid_agents() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let bad_status = report_payload_with_agents(
        "p1",
        json!([{"role": "backend", "status": "busy", "task": null}]),
    );
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&bad_status).to_str().unwrap(),
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("status must be one of"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let empty_role = report_payload_with_agents("p1", json!([{"role": "  ", "status": "idle"}]));
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&empty_role).to_str().unwrap(),
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("role must not be empty"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    let too_many = report_payload_with_agents(
        "p1",
        Value::Array(
            (0..21)
                .map(|index| json!({"role": format!("agent-{index}"), "status": "idle"}))
                .collect(),
        ),
    );
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&too_many).to_str().unwrap(),
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("at most 20"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );

    // Rejected reports must not persist anything, including agents.
    let raw: String = env
        .conn()
        .query_row("SELECT state_json FROM projects WHERE id='p1'", [], |row| {
            row.get(0)
        })
        .unwrap();
    let state: Value = serde_json::from_str(&raw).unwrap();
    assert!(
        state.get("agents").is_none(),
        "invalid agents must not be written: {state}"
    );
}

#[test]
fn report_without_agents_preserves_and_empty_agents_clears() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    env.report_ok(&report_payload_with_agents(
        "p1",
        json!([{"role": "backend", "status": "running", "task": "迁移"}]),
    ));

    // Field absent: keep the previous list.
    let absent = report_payload("p1", Vec::new());
    assert!(absent.get("agents").is_none());
    env.report_ok(&absent);
    let today = env.json(&["today", "--json"]);
    let project = project_by_id(&today, "p1");
    assert_eq!(project["agents"].as_array().unwrap().len(), 1);
    assert_eq!(project["agents"][0]["role"], "backend");
    assert_eq!(project["agents_running"], 1);

    // Field present as []: clear it.
    env.report_ok(&report_payload_with_agents("p1", json!([])));
    let today = env.json(&["today", "--json"]);
    let project = project_by_id(&today, "p1");
    assert_eq!(project["agents"], json!([]));
    assert_eq!(project["agents_running"], 0);
}

#[test]
fn today_human_output_shows_goal_work_and_agents() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload_with_agents(
        "p1",
        json!([
            {"role": "backend", "status": "running"},
            {"role": "qa", "status": "idle"}
        ]),
    ));
    let output = env.run(&["today"]);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("goal: Ship v0"), "stdout: {text}");
    assert!(text.contains("work: v0"), "stdout: {text}");
    assert!(
        text.contains("agents: 1 running / 2 total"),
        "stdout: {text}"
    );
    assert!(
        text.contains("queue: 0 open · 0 decided today"),
        "human output must describe the decision queue: {text}"
    );
    assert!(
        !text.contains("window") && !text.contains("budget"),
        "human output must not expose window/budget quotas: {text}"
    );
}

#[test]
fn human_output_is_decision_queue_oriented() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-HUMAN", "P2", Some("2026-12-13T12:00:00+08:00"))],
    ));
    let envs = [("PORTFOLIO_NOW", NOW_BEFORE)];

    let today = env.run_with_env(&["today"], &envs);
    assert!(today.status.success());
    let text = String::from_utf8_lossy(&today.stdout);
    assert!(
        text.contains("queue: 1 open · 0 decided today"),
        "today: {text}"
    );
    assert!(text.contains("next batch"), "today: {text}");
    assert!(
        !text.contains("window") && !text.contains("budget"),
        "today must not show window/budget: {text}"
    );

    let next = env.run_with_env(&["next"], &envs);
    assert!(next.status.success());
    let text = String::from_utf8_lossy(&next.stdout);
    assert!(text.contains("Next batch"), "next: {text}");
    assert!(
        !text.contains("window"),
        "next must not show a window: {text}"
    );

    let due = env.run_with_env(&["due"], &envs);
    assert!(due.status.success());
    let text = String::from_utf8_lossy(&due.stdout);
    assert!(
        text.starts_with(
            "due 2026-12-13 · open 1 · due 1 (overdue 0) · P0 0 · audit none · notify:"
        ),
        "due: {text}"
    );
    assert!(
        !text.contains("window") && !text.contains("next_window"),
        "due must not show windows: {text}"
    );
}

#[test]
fn next_sorts_limits_one_project_and_respects_focus() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("q1");
    let payload = report_payload(
        "p1",
        vec![
            card("D-P2", "P2", None),
            card("D-P1", "P1", Some(FUTURE)),
            card("D-P0", "P0", Some(FUTURE)),
        ],
    );
    env.report_ok(&payload);
    env.report_ok(&report_payload("q1", vec![card("D-P3", "P3", None)]));

    let next = env.json(&["next", "--json"]);
    let decisions = next["next_batch"]["decisions"].as_array().unwrap();
    assert_eq!(decisions.len(), 3);
    assert_eq!(decisions[0]["id"], "D-P0");
    assert_eq!(decisions[1]["id"], "D-P1");
    assert_eq!(decisions[2]["id"], "D-P2");
    assert_eq!(
        next["next_batch"]["project_ids"].as_array().unwrap().len(),
        1
    );
    assert_eq!(next["next_batch"]["project_ids"][0], "p1");
    let batch_id = next["next_batch"]["id"].clone();
    assert!(
        decisions
            .iter()
            .all(|decision| decision["batch_id"] == batch_id),
        "planned cards must carry their batch_id"
    );

    let focus = env.run(&["focus", "2h"]);
    assert!(focus.status.success());
    let focused = env.json(&["next", "--json"]);
    let decisions = focused["next_batch"]["decisions"].as_array().unwrap();
    assert_eq!(decisions.len(), 1);
    assert_eq!(decisions[0]["id"], "D-P0");
    assert_eq!(decisions[0]["batch_id"], focused["next_batch"]["id"]);

    let p1 = env.json(&["decisions", "--project", "p1", "--json"]);
    let rows = p1["decisions"].as_array().unwrap();
    let by_id = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap();
    assert_eq!(by_id("D-P0")["batch_id"], focused["next_batch"]["id"]);
    assert!(
        by_id("D-P1")["batch_id"].is_null(),
        "cards removed from a reused batch must be released"
    );
    assert!(by_id("D-P2")["batch_id"].is_null());
}

#[test]
fn next_returns_quiet_when_nothing_is_due() {
    let env = Env::new();
    env.run(&["init"]);
    let view = env.json(&["next", "--json"]);
    assert_eq!(view["quiet"], true);
    assert_eq!(view["message"], "No decisions; protect the time.");
}

#[test]
fn decide_counts_one_window_even_with_a_stale_planned_batch() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-WIN", "P2", None)]));

    let next = env.json(&["next", "--json"]);
    let batch_id = next["next_batch"]["id"].as_str().unwrap().to_string();
    let date = next["next_batch"]["date"].as_str().unwrap().to_string();
    let conn = env.conn();
    conn.execute(
        "INSERT INTO batches(id, date, window, type, status, project_ids_json, decision_ids_json, is_demo)
         VALUES('B-STALE', ?1, '09:30', 'decision', 'planned', '[\"p1\"]', '[\"D-WIN\"]', 0)",
        [date.as_str()],
    )
    .unwrap();
    let linked: Option<String> = conn
        .query_row(
            "SELECT batch_id FROM decisions WHERE id = 'D-WIN'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked.as_deref(), Some(batch_id.as_str()));

    let decided = env.json(&["decide", "D-WIN", "a", "--json"]);
    assert_eq!(
        decided["attention"]["windows_used"], 1,
        "one decision must consume at most one window"
    );

    let stale: String = env
        .conn()
        .query_row(
            "SELECT status FROM batches WHERE id = 'B-STALE'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(
        stale, "planned",
        "sync must not touch unrelated planned batches"
    );
}

#[test]
fn next_detaches_cards_from_stale_planned_batches() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-MOVE", "P2", None)]));

    let first = env.json(&["next", "--json"]);
    let date = first["next_batch"]["date"].as_str().unwrap().to_string();
    env.conn()
        .execute(
            "INSERT INTO batches(id, date, window, type, status, project_ids_json, decision_ids_json, is_demo)
             VALUES('B-OLD', ?1, '09:30', 'decision', 'planned', '[\"p1\"]', '[\"D-MOVE\"]', 0)",
            [date.as_str()],
        )
        .unwrap();

    let second = env.json(&["next", "--json"]);
    let current = second["next_batch"]["id"].as_str().unwrap().to_string();
    let (status, ids_raw): (String, String) = env
        .conn()
        .query_row(
            "SELECT status, decision_ids_json FROM batches WHERE id = 'B-OLD'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(
        status, "skipped",
        "empty stale planned batch must be skipped"
    );
    let ids: Value = serde_json::from_str(&ids_raw).unwrap();
    assert_eq!(ids, json!([]));
    let linked: Option<String> = env
        .conn()
        .query_row(
            "SELECT batch_id FROM decisions WHERE id = 'D-MOVE'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(linked.as_deref(), Some(current.as_str()));

    let decided = env.json(&["decide", "D-MOVE", "a", "--json"]);
    assert_eq!(decided["attention"]["windows_used"], 1);
}

#[test]
fn decide_records_option_and_updates_attention() {
    let env = Env::new();
    env.init_demo();
    env.json(&["today", "--json"]);
    let decide = env.json(&["decide", "D-DEMO-003", "backoff", "--json"]);
    assert_eq!(decide["decision"]["status"], "decided");
    assert_eq!(decide["decision"]["decided"]["option_id"], "backoff");
    assert_eq!(decide["attention"]["cards_used"], 1);
    assert_eq!(decide["attention"]["windows_used"], 1);

    let decisions = env.json(&[
        "decisions",
        "--project",
        "demo-c",
        "--status",
        "decided",
        "--json",
    ]);
    let list = decisions["decisions"].as_array().unwrap();
    assert!(list.iter().any(|decision| {
        decision["id"] == "D-DEMO-003" && decision["decided"]["option_id"] == "backoff"
    }));

    let output = env.fail(&["decide", "D-DEMO-001", "nope"]);
    assert!(String::from_utf8_lossy(&output.stderr).contains("not valid"));

    let today = env.json(&["today", "--json"]);
    assert_eq!(today["attention"]["cards_used"], 1);
}

#[test]
fn defer_reschedules_candidate_until_due() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-DEFER", "P2", None)]));

    let future = env.run(&["defer", "D-DEFER", "--until", "2099-01-01T00:00:00+08:00"]);
    assert!(future.status.success());
    let quiet = env.json(&["next", "--json"]);
    assert_eq!(quiet["quiet"], true);

    let past = env.run(&["defer", "D-DEFER", "--until", "2020-01-01T00:00:00+08:00"]);
    assert!(past.status.success());
    let next = env.json(&["next", "--json"]);
    let decisions = next["next_batch"]["decisions"].as_array().unwrap();
    assert!(decisions.iter().any(|decision| decision["id"] == "D-DEFER"));
}

#[test]
fn audit_close_writes_once() {
    let env = Env::new();
    env.init_demo();
    env.json(&["today", "--json"]);
    env.json(&["decide", "D-DEMO-003", "backoff", "--json"]);
    let closed = env.json(&["audit", "--close", "--json"]);
    assert_eq!(closed["closed"], true);
    assert_eq!(closed["audit"]["type"], "daily");
    assert_eq!(closed["audit"]["is_demo"], true);
    assert_eq!(closed["counts"]["decided_today"], 1);
    let summary = closed["audit"]["summary"].as_str().unwrap();
    assert!(
        summary.contains("2 open, 1 decided, 0 deferred"),
        "audit summary must describe the decision queue: {summary}"
    );
    assert!(
        !summary.contains("window") && !summary.contains("cards"),
        "audit summary must not use window/card quotas: {summary}"
    );
    assert!(closed["audit"]["id"].as_str().unwrap().starts_with("A-"));
    let duplicate = env.fail(&["audit", "--close"]);
    assert!(String::from_utf8_lossy(&duplicate.stderr).contains("already closed"));

    let reset = env.json(&["demo", "reset", "--json"]);
    assert_eq!(reset["deleted"]["audits"], 1);
    let audits: i64 = env
        .conn()
        .query_row("SELECT COUNT(*) FROM audits", [], |row| row.get(0))
        .unwrap();
    assert_eq!(audits, 0, "demo reset must remove demo audits");
}

#[test]
fn audit_with_real_project_is_not_demo() {
    let env = Env::new();
    env.init_demo();
    env.add_project("real1");
    let closed = env.json(&["audit", "--close", "--json"]);
    assert_eq!(closed["audit"]["is_demo"], false);
    let reset = env.json(&["demo", "reset", "--json"]);
    assert_eq!(reset["deleted"]["audits"], 0);
    let audits: i64 = env
        .conn()
        .query_row("SELECT COUNT(*) FROM audits", [], |row| row.get(0))
        .unwrap();
    assert_eq!(
        audits, 1,
        "audits made with real projects must survive reset"
    );
}

#[test]
fn doctor_passes_demo_and_detects_violations() {
    let env = Env::new();
    env.init_demo();
    let ok = env.run(&["doctor"]);
    assert!(
        ok.status.success(),
        "doctor must pass demo: {}",
        String::from_utf8_lossy(&ok.stdout)
    );
    assert!(
        !String::from_utf8_lossy(&ok.stdout).contains("overdue"),
        "fresh demo deadlines must not be overdue: {}",
        String::from_utf8_lossy(&ok.stdout)
    );

    let conn = env.conn();
    conn.execute(
        "UPDATE decisions SET default_action_json = ?1 WHERE id = 'D-DEMO-002'",
        [json!({"option_id": "approve", "requires_human": false}).to_string()],
    )
    .unwrap();
    conn.execute(
        "UPDATE decisions SET default_action_json = ?1 WHERE id = 'D-DEMO-003'",
        [json!({"option_id": "backoff", "requires_human": false}).to_string()],
    )
    .unwrap();
    conn.execute(
        "UPDATE decisions SET recommendation_json = ?1 WHERE id = 'D-DEMO-003'",
        [json!({"option_id": "backoff", "rationale": "", "confidence": 200}).to_string()],
    )
    .unwrap();
    let now = "2026-12-12T12:00:00+08:00";
    // Two active real L1 projects are a violation; demo L1s no longer count.
    conn.execute(
        "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, state_json, is_demo, created_at, updated_at)
         VALUES('l1-extra','Extra','active','new','goal','L1','{\"summary\":\"x\"}',0,?1,?1),
               ('l1-extra2','Extra2','active','new','goal','L1','{\"summary\":\"x\"}',0,?1,?1)",
        [now],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO batches(id, date, window, type, status, project_ids_json, decision_ids_json, is_demo)
         VALUES('B-BAD','2026-12-12','11:30','decision','planned','[\"demo-a\",\"demo-b\"]','[\"D-DEMO-001\",\"D-DEMO-002\",\"D-DEMO-003\",\"D-X\"]',0)",
        [],
    )
    .unwrap();

    let bad = env.run(&["doctor"]);
    assert_eq!(bad.status.code(), Some(2), "doctor violations must exit 2");
    let text = String::from_utf8_lossy(&bad.stdout);
    assert!(text.contains("requires_human"), "missing R3 error: {text}");
    assert!(text.contains("L1"), "missing L1 error: {text}");
    assert!(
        text.contains("at most 3"),
        "missing batch size error: {text}"
    );
    assert!(
        text.contains("exactly one"),
        "missing batch project error: {text}"
    );
    assert!(
        text.contains("execute_at"),
        "missing execute_at error: {text}"
    );
    assert!(text.contains("0..100"), "missing confidence error: {text}");
    assert!(
        text.contains("rationale"),
        "missing rationale error: {text}"
    );
}

#[test]
fn export_writes_valid_json_snapshot() {
    let env = Env::new();
    env.init_demo();
    let path = env.dir.path().join("snapshots/demo.json");
    let result = env.json(&[
        "export",
        "--out",
        path.to_str().unwrap(),
        "--compact",
        "--json",
    ]);
    assert_eq!(result["ok"], true);
    let raw = fs::read_to_string(&path).unwrap();
    let snapshot: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(snapshot["schema_version"], 3);
    assert_eq!(snapshot["projects"].as_array().unwrap().len(), 3);
    assert!(snapshot["decisions"].as_array().unwrap().len() >= 3);
    assert!(
        snapshot["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .all(|decision| decision["class"].is_string()),
        "export must carry decision class"
    );

    let stdout = env.run(&["export", "--json"]);
    assert!(stdout.status.success());
    let snapshot: Value = serde_json::from_slice(&stdout.stdout).unwrap();
    assert_eq!(snapshot["schema_version"], 3);
}

#[test]
fn demo_reset_only_removes_demo_rows() {
    let env = Env::new();
    env.init_demo();
    env.json(&["today", "--json"]);
    env.add_project("real1");
    let before: i64 = env
        .conn()
        .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
        .unwrap();

    let reset = env.json(&["demo", "reset", "--json"]);
    assert_eq!(reset["deleted"]["projects"], 3);

    let list = env.json(&["project", "list", "--json"]);
    let projects = list["projects"].as_array().unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0]["id"], "real1");

    let conn = env.conn();
    let demo_decisions: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM decisions WHERE is_demo=1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let demo_batches: i64 = conn
        .query_row("SELECT COUNT(*) FROM batches WHERE is_demo=1", [], |row| {
            row.get(0)
        })
        .unwrap();
    let after: i64 = conn
        .query_row("SELECT COUNT(*) FROM events", [], |row| row.get(0))
        .unwrap();
    assert_eq!(demo_decisions, 0);
    assert_eq!(demo_batches, 0);
    assert!(after > before, "events are append-only and must be kept");
}

#[test]
fn project_update_changes_fields_and_writes_event() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let file = env.write_payload(&json!({
        "non_goals": ["no ads"],
        "risk_caps": {"R3": 0},
        "envelope": {"max_spend": 100},
        "state": {"summary": "updated"}
    }));
    let view = env.json(&[
        "project",
        "update",
        "p1",
        "--name",
        "Renamed",
        "--goal",
        "New goal",
        "--phase",
        "mature",
        "--autonomy",
        "L2",
        "--file",
        file.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(view["ok"], true);
    assert_eq!(view["project"]["id"], "p1");
    assert_eq!(view["project"]["name"], "Renamed");
    assert_eq!(view["project"]["goal"], "New goal");
    assert_eq!(view["project"]["phase"], "mature");
    assert_eq!(view["project"]["autonomy"], "L2");
    assert_eq!(view["project"]["non_goals"], json!(["no ads"]));
    assert_eq!(view["project"]["risk_caps"], json!({"R3": 0}));
    assert_eq!(view["project"]["envelope"], json!({"max_spend": 100}));
    assert_eq!(view["project"]["state"], json!({"summary": "updated"}));

    let show = env.json(&["project", "show", "p1", "--json"]);
    assert_eq!(show["project"]["name"], "Renamed");
    assert_eq!(show["project"]["autonomy"], "L2");
    assert_eq!(show["project"]["envelope"], json!({"max_spend": 100}));

    let conn = env.conn();
    let payload: String = conn
        .query_row(
            "SELECT payload_json FROM events WHERE type = 'project.update' ORDER BY id DESC LIMIT 1",
            [],
            |row| row.get(0),
        )
        .unwrap();
    let payload: Value = serde_json::from_str(&payload).unwrap();
    let changed: Vec<&str> = payload["changed"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    for field in [
        "name",
        "goal",
        "phase",
        "autonomy",
        "non_goals",
        "risk_caps",
        "envelope",
        "state",
    ] {
        assert!(changed.contains(&field), "event missing {field}: {payload}");
    }
}

#[test]
fn project_update_file_merge_flags_override_and_validation() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let file = env.write_payload(&json!({
        "name": "FromFile",
        "goal": "File goal",
        "phase": "mature",
        "autonomy_level": "L3",
        "status": "paused",
        "memory": {"note": "from file"}
    }));
    let view = env.json(&[
        "project",
        "update",
        "p1",
        "--name",
        "FlagName",
        "--file",
        file.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(view["project"]["name"], "FlagName");
    assert_eq!(view["project"]["goal"], "File goal");
    assert_eq!(view["project"]["phase"], "mature");
    assert_eq!(view["project"]["autonomy"], "L3");
    assert_eq!(view["project"]["status"], "paused");
    assert_eq!(view["project"]["memory"], json!({"note": "from file"}));

    let no_change = env.fail(&["project", "update", "p1"]);
    assert!(String::from_utf8_lossy(&no_change.stderr).contains("no changes"));
    let empty_file = env.write_payload(&json!({}));
    let no_change = env.fail(&[
        "project",
        "update",
        "p1",
        "--file",
        empty_file.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&no_change.stderr).contains("no changes"));

    let id_file = env.write_payload(&json!({"id": "p2", "name": "x"}));
    let immutable = env.fail(&[
        "project",
        "update",
        "p1",
        "--file",
        id_file.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&immutable.stderr).contains("id cannot be changed"));

    let missing = env.fail(&["project", "update", "nope", "--name", "x"]);
    assert!(String::from_utf8_lossy(&missing.stderr).contains("not found"));

    let bad_phase = env.fail(&["project", "update", "p1", "--phase", "bogus"]);
    assert!(String::from_utf8_lossy(&bad_phase.stderr).contains("phase must be one of"));
    let bad_autonomy = env.fail(&["project", "update", "p1", "--autonomy", "L9"]);
    assert!(String::from_utf8_lossy(&bad_autonomy.stderr).contains("autonomy must be one of"));
    let bad_status = env.fail(&["project", "update", "p1", "--status", "nope"]);
    assert!(String::from_utf8_lossy(&bad_status.stderr).contains("status must be one of"));
}

#[test]
fn project_pause_resume_are_idempotent_and_resume_checks_wip() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("p2");
    env.add_project("p3");

    let paused = env.json(&["project", "pause", "p1", "--json"]);
    assert_eq!(paused["changed"], true);
    assert_eq!(paused["project"]["status"], "paused");
    let again = env.json(&["project", "pause", "p1", "--json"]);
    assert_eq!(again["ok"], true);
    assert_eq!(again["changed"], false);
    assert_eq!(again["project"]["status"], "paused");

    // p2 + p3 are active; adding p4 fills the third slot.
    env.add_project("p4");
    let rejected = env.fail(&["project", "resume", "p1"]);
    assert!(
        String::from_utf8_lossy(&rejected.stderr).contains("max_active_projects"),
        "resume must respect WIP: {}",
        String::from_utf8_lossy(&rejected.stderr)
    );
    let show = env.json(&["project", "show", "p1", "--json"]);
    assert_eq!(show["project"]["status"], "paused");

    let already = env.json(&["project", "resume", "p4", "--json"]);
    assert_eq!(already["ok"], true);
    assert_eq!(already["changed"], false);

    env.json(&["project", "pause", "p2", "--json"]);
    let resumed = env.json(&["project", "resume", "p1", "--json"]);
    assert_eq!(resumed["changed"], true);
    assert_eq!(resumed["project"]["status"], "active");
    let active: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM projects WHERE is_demo = 0 AND status = 'active'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(active, 3);
}

#[test]
fn project_add_wip_counts_only_active_real_projects() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("p2");
    env.add_project("p3");

    let fourth = env.fail(&[
        "project", "add", "--id", "p4", "--name", "P4", "--goal", "g",
    ]);
    assert!(
        String::from_utf8_lossy(&fourth.stderr).contains("max_active_projects"),
        "4th active project must be rejected: {}",
        String::from_utf8_lossy(&fourth.stderr)
    );

    env.add_project_with_file("q1", &json!({"status": "queued"}));
    let list = env.json(&["project", "list", "--json"]);
    let q1 = list["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["id"] == "q1")
        .unwrap();
    assert_eq!(q1["status"], "queued");

    // Queued does not occupy a slot, but promoting it to active does.
    let promote = env.fail(&["project", "update", "q1", "--status", "active"]);
    assert!(String::from_utf8_lossy(&promote.stderr).contains("max_active_projects"));

    env.json(&["project", "pause", "p2", "--json"]);
    env.add_project("p4");
    let show = env.json(&["project", "show", "p4", "--json"]);
    assert_eq!(show["project"]["status"], "active");
}

#[test]
fn project_l1_wip_counts_only_active_real_l1() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project_with_file("p1", &json!({"autonomy_level": "L1"}));

    let second_file = env.write_payload(&json!({"autonomy_level": "L1"}));
    let second = env.fail(&[
        "project",
        "add",
        "--id",
        "p2",
        "--name",
        "P2",
        "--goal",
        "g",
        "--file",
        second_file.to_str().unwrap(),
    ]);
    assert!(
        String::from_utf8_lossy(&second.stderr).contains("L1"),
        "second active L1 must be rejected: {}",
        String::from_utf8_lossy(&second.stderr)
    );

    env.add_project_with_file("p3", &json!({"autonomy": "L2"}));
    let promote = env.fail(&["project", "update", "p3", "--autonomy", "L1"]);
    assert!(String::from_utf8_lossy(&promote.stderr).contains("L1"));

    env.json(&["project", "pause", "p1", "--json"]);
    env.add_project_with_file("p4", &json!({"autonomy_level": "L1"}));
    let show = env.json(&["project", "show", "p4", "--json"]);
    assert_eq!(show["project"]["autonomy"], "L1");
    assert_eq!(show["project"]["status"], "active");
}

#[test]
fn demo_projects_do_not_block_real_wip() {
    let env = Env::new();
    env.init_demo();
    // Demo A/B/C are active and C is L1, but is_demo=1 must not count.
    env.add_project_with_file(
        "real1",
        &json!({"autonomy_level": "L1", "state": {"summary": "ok"}}),
    );
    let show = env.json(&["project", "show", "real1", "--json"]);
    assert_eq!(show["project"]["autonomy"], "L1");
    let doctor = env.run(&["doctor"]);
    assert!(
        doctor.status.success(),
        "demo must not block real WIP: {}",
        String::from_utf8_lossy(&doctor.stdout)
    );
}

#[test]
fn next_ignores_paused_projects_and_resume_restores() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-PAUSE", "P2", None)]));

    let first = env.json(&["next", "--json"]);
    assert!(
        first["next_batch"]["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|decision| decision["id"] == "D-PAUSE")
    );

    env.json(&["project", "pause", "p1", "--json"]);
    let paused = env.json(&["next", "--json"]);
    assert_eq!(paused["quiet"], true, "paused project must not plan");
    let stored = env.json(&["decisions", "--project", "p1", "--status", "open", "--json"]);
    assert_eq!(
        stored["decisions"].as_array().unwrap().len(),
        1,
        "paused project's open decision must be kept"
    );

    env.json(&["project", "update", "p1", "--status", "queued", "--json"]);
    let queued = env.json(&["next", "--json"]);
    assert_eq!(queued["quiet"], true, "queued project must not plan");

    let resumed = env.json(&["project", "resume", "p1", "--json"]);
    assert_eq!(resumed["project"]["status"], "active");
    let again = env.json(&["next", "--json"]);
    assert!(
        again["next_batch"]["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|decision| decision["id"] == "D-PAUSE"),
        "resume must restore the candidate"
    );
}

#[test]
fn doctor_counts_only_active_real_projects() {
    let env = Env::new();
    env.run(&["init"]);
    for id in ["p1", "p2", "p3"] {
        env.add_project_with_file(id, &json!({"state": {"summary": "ok"}}));
    }
    env.add_project_with_file("q1", &json!({"status": "queued"}));
    let ok = env.run(&["doctor"]);
    assert!(
        ok.status.success(),
        "3 active + 1 queued must pass: {}",
        String::from_utf8_lossy(&ok.stdout)
    );

    let now = "2026-12-12T12:00:00+08:00";
    env.conn()
        .execute(
            "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, state_json, is_demo, created_at, updated_at)
             VALUES('p4','P4','active','new','g','L2','{\"summary\":\"x\"}',0,?1,?1)",
            [now],
        )
        .unwrap();
    let bad = env.run(&["doctor"]);
    assert_eq!(
        bad.status.code(),
        Some(2),
        "4 active real projects must fail"
    );
    assert!(
        String::from_utf8_lossy(&bad.stdout).contains("active real projects"),
        "missing active WIP error: {}",
        String::from_utf8_lossy(&bad.stdout)
    );
}

#[test]
fn doctor_l1_counts_only_active_real_l1() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project_with_file(
        "l1a",
        &json!({"autonomy_level": "L1", "state": {"summary": "ok"}}),
    );
    env.add_project_with_file("l1p", &json!({"autonomy_level": "L1", "status": "paused"}));
    let ok = env.run(&["doctor"]);
    assert!(
        ok.status.success(),
        "one active L1 + one paused L1 must pass: {}",
        String::from_utf8_lossy(&ok.stdout)
    );

    let now = "2026-12-12T12:00:00+08:00";
    env.conn()
        .execute(
            "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, state_json, is_demo, created_at, updated_at)
             VALUES('l1b','L1B','active','new','g','L1','{\"summary\":\"x\"}',0,?1,?1)",
            [now],
        )
        .unwrap();
    let bad = env.run(&["doctor"]);
    assert_eq!(bad.status.code(), Some(2), "two active real L1s must fail");
    assert!(
        String::from_utf8_lossy(&bad.stdout).contains("L1"),
        "missing L1 error: {}",
        String::from_utf8_lossy(&bad.stdout)
    );
}

#[test]
fn doctor_warns_about_inactive_projects_with_open_decisions() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-OPEN", "P2", None)]));

    env.json(&["project", "pause", "p1", "--json"]);
    let paused = env.run(&["doctor"]);
    assert!(paused.status.success(), "warnings must not block doctor");
    let text = String::from_utf8_lossy(&paused.stdout);
    assert!(
        text.contains("paused") && text.contains("open decision"),
        "missing paused warning: {text}"
    );

    env.json(&["project", "update", "p1", "--status", "queued", "--json"]);
    let text = String::from_utf8_lossy(&env.run(&["doctor"]).stdout).to_string();
    assert!(
        text.contains("queued") && text.contains("open decision"),
        "missing queued warning: {text}"
    );

    env.json(&["project", "update", "p1", "--status", "archived", "--json"]);
    let text = String::from_utf8_lossy(&env.run(&["doctor"]).stdout).to_string();
    assert!(
        text.contains("archived") && text.contains("open decision"),
        "missing archived warning: {text}"
    );
}

// --- reminders (`cs due` / `cs notify`) -----------------------------------

#[test]
fn due_reports_decision_window_and_is_read_only() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![
            card("D-DUE-1", "P2", Some("2026-12-13T14:00:00+08:00")),
            card("D-DUE-2", "P2", Some("2026-12-13T12:00:00+08:00")),
        ],
    ));

    let before = table_counts(&env.db);
    let meta_before = meta_count(&env.db);
    let view = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_DECISION)]);
    assert_eq!(view["ok"], true);
    assert_eq!(view["date"], "2026-12-13");
    assert_eq!(view["lead_hours"], 4);
    assert_eq!(view["window"], "11:30");
    assert_eq!(view["window_kind"], "decision");
    assert_eq!(view["next_window"], "14:00");
    assert_eq!(view["next_window_date"], "2026-12-13");
    assert_eq!(view["pending_batch"], 2);
    assert_eq!(view["open_decisions"], 2);
    assert_eq!(view["due_decisions"], 2);
    assert_eq!(view["overdue"], 0);
    assert_eq!(view["p0"], 0);
    assert_eq!(view["audit_due"], false);
    assert_eq!(view["audit_closed"], false);
    assert_eq!(view["should_notify"], true);
    assert_eq!(view["notify_kind"], "due");
    assert!(
        view["notify_key"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-13:due:"),
        "notify_key must be date:kind:hash: {view}"
    );
    assert!(
        view["reason"].as_str().unwrap().contains("2"),
        "reason must mention the due cards: {view}"
    );
    assert_eq!(
        table_counts(&env.db),
        before,
        "due must not write batches, attention or events"
    );
    assert_eq!(meta_count(&env.db), meta_before, "due must not write meta");
}

#[test]
fn due_notifies_outside_windows_and_tracks_overdue_and_stable_keys() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-OUT-1", "P2", Some("2026-12-13T09:00:00+08:00"))],
    ));

    // 08:00 is before every window, but the card is due within 4h.
    let due = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_BEFORE)]);
    assert_eq!(due["window_kind"], "before");
    assert_eq!(due["should_notify"], true);
    assert_eq!(due["due_decisions"], 1);
    assert_eq!(due["notify_kind"], "due");
    let first_key = due["notify_key"].as_str().unwrap().to_string();

    // Same set, same key.
    let again = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_BEFORE)]);
    assert_eq!(again["notify_key"], first_key.as_str());

    // A new due card changes the set and therefore the key.
    env.report_ok(&report_payload(
        "p1",
        vec![
            card("D-OUT-1", "P2", Some("2026-12-13T09:00:00+08:00")),
            card("D-OUT-2", "P2", Some("2026-12-13T10:00:00+08:00")),
        ],
    ));
    let changed = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_BEFORE)]);
    assert_eq!(changed["due_decisions"], 2);
    assert_ne!(changed["notify_key"], first_key.as_str());

    // An overdue card is reported separately.
    let overdue = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_DECISION)]);
    assert_eq!(overdue["overdue"], 2);
    assert_eq!(overdue["notify_kind"], "overdue");
    assert!(
        overdue["reason"].as_str().unwrap().contains("逾期"),
        "reason must mention overdue: {overdue}"
    );
    assert_eq!(
        overdue["overdue_ids"],
        json!(["D-OUT-1", "D-OUT-2"]),
        "overdue ids must be sorted and stable"
    );
}

#[test]
fn due_classifies_before_audit_after_and_p0() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-DUE-W", "P2", Some("2026-12-14T20:00:00+08:00"))],
    ));

    let before = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_BEFORE)]);
    assert_eq!(before["window_kind"], "before");
    assert_eq!(before["window"], Value::Null);
    assert_eq!(before["next_window"], "09:30");
    assert_eq!(before["due_decisions"], 0);
    assert_eq!(before["should_notify"], false);
    assert_eq!(before["pending_batch"], 1);
    assert_eq!(before["reason"], "当前无需提醒");

    let audit = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_AUDIT)]);
    assert_eq!(audit["window_kind"], "audit");
    assert_eq!(audit["window"], "17:30");
    assert_eq!(audit["next_window"], "09:30");
    assert_eq!(audit["next_window_date"], "2026-12-14");
    assert_eq!(audit["audit_due"], true);
    assert_eq!(audit["audit_closed"], false);
    assert_eq!(audit["should_notify"], true);
    assert!(
        audit["notify_key"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-13:audit:")
    );
    assert_eq!(audit["reason"], "今日审计待关闭");

    env.json_with_env(
        &["audit", "--close", "--json"],
        &[("PORTFOLIO_NOW", NOW_AUDIT)],
    );
    let after = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_AUDIT)]);
    assert_eq!(after["window_kind"], "after");
    assert_eq!(after["audit_closed"], true);
    assert_eq!(after["audit_due"], false);
    assert_eq!(
        after["should_notify"], false,
        "closed audit and no due work must be quiet"
    );

    // P0 overrides quiet/after: the user still needs to look.
    env.conn()
        .execute(
            "UPDATE decisions SET priority = 'P0', deadline = ?1 WHERE id = 'D-DUE-W'",
            ["2026-12-13T23:00:00+08:00"],
        )
        .unwrap();
    let p0 = env.json_with_env(&["due", "--json"], &[("PORTFOLIO_NOW", NOW_AUDIT)]);
    assert_eq!(p0["p0"], 1);
    assert_eq!(p0["should_notify"], true);
    assert!(
        p0["notify_key"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-13:p0:")
    );
    assert!(p0["reason"].as_str().unwrap().contains("P0"));
}

#[test]
fn notify_dry_run_and_quiet_do_not_write_or_send() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![
            card("D-N1", "P2", Some("2026-12-13T13:00:00+08:00")),
            card("D-N2", "P2", Some("2026-12-13T14:00:00+08:00")),
        ],
    ));
    let meta_before = meta_count(&env.db);

    // Nonexistent osascript proves `--dry-run` never calls the sender.
    let dry = env.json_with_env(
        &["notify", "--dry-run", "--json"],
        &[
            ("PORTFOLIO_NOW", NOW_DECISION),
            ("CS_NOTIFY_OSASCRIPT", "/nonexistent-osascript"),
        ],
    );
    assert_eq!(dry["ok"], true);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(dry["sent"], false);
    assert_eq!(dry["skipped"], true);
    assert!(
        dry["notify_key"]
            .as_str()
            .unwrap()
            .starts_with("2026-12-13:due:")
    );
    assert_eq!(dry["title"], "组合驾驶舱");
    assert!(
        dry["body"].as_str().unwrap().contains("4 小时内到期"),
        "dry-run body must explain the due reason: {dry}"
    );
    assert!(
        !dry["body"].as_str().unwrap().contains("未到决策窗口"),
        "notifications must never use the old window excuse: {dry}"
    );
    assert!(
        dry["body"]
            .as_str()
            .unwrap()
            .contains("http://127.0.0.1:8765/")
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "dry-run must not write meta"
    );

    let quiet = env.json_with_env(&["notify", "--json"], &[("PORTFOLIO_NOW", NOW_BEFORE)]);
    assert_eq!(quiet["ok"], true);
    assert_eq!(quiet["reason"], "quiet");
    assert_eq!(quiet["sent"], false);
    assert_eq!(quiet["skipped"], true);
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "quiet must not write meta"
    );
}

#[test]
fn notify_dedupes_per_key_and_force_resends() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-N3", "P2", Some("2026-12-13T12:00:00+08:00"))],
    ));
    let envs = [
        ("PORTFOLIO_NOW", NOW_DECISION),
        ("CS_NOTIFY_OSASCRIPT", "/usr/bin/true"),
    ];

    let first = env.json_with_env(&["notify", "--json"], &envs);
    assert_eq!(first["sent"], true);
    assert_eq!(first["skipped"], false);
    let first_key = first["notify_key"].as_str().unwrap().to_string();
    assert!(first_key.starts_with("2026-12-13:due:"));
    assert_eq!(
        meta_value(&env.db, "notify.last_key").as_deref(),
        Some(first_key.as_str())
    );
    for forbidden in ["已自动决策", "已执行"] {
        assert!(
            !first["body"].as_str().unwrap().contains(forbidden),
            "notification must not claim autonomous execution: {first}"
        );
    }

    let again = env.json_with_env(&["notify", "--json"], &envs);
    assert_eq!(again["sent"], false);
    assert_eq!(again["skipped"], true);
    assert_eq!(again["reason"], "duplicate");

    let forced = env.json_with_env(&["notify", "--force", "--json"], &envs);
    assert_eq!(forced["sent"], true);
    assert_eq!(forced["skipped"], false);
    assert_eq!(
        meta_value(&env.db, "notify.last_key").as_deref(),
        Some(first_key.as_str())
    );
}

#[test]
fn notify_missing_osascript_explains_and_does_not_write_meta() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-N4", "P2", Some("2026-12-13T12:00:00+08:00"))],
    ));
    let meta_before = meta_count(&env.db);

    let view = env.json_with_env(
        &["notify", "--json"],
        &[
            ("PORTFOLIO_NOW", NOW_DECISION),
            ("CS_NOTIFY_OSASCRIPT", "/nonexistent-osascript"),
        ],
    );
    assert_eq!(view["ok"], true);
    assert_eq!(view["reason"], "unavailable");
    assert_eq!(view["sent"], false);
    assert!(
        view["message"].as_str().unwrap().contains("osascript"),
        "unavailable must explain the missing sender: {view}"
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "a missing sender must not record notify.last_key"
    );
}

// --- V1.1 decision quality (migration 002 / class / outcome / calibration) --

#[test]
fn schema_v1_database_auto_migrates_to_v2() {
    let env = Env::new();
    // Simulate a database created by migration 001 only.
    let conn = rusqlite::Connection::open(&env.db).unwrap();
    conn.execute_batch(include_str!("../migrations/001_init.sql"))
        .unwrap();
    conn.execute(
        "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, state_json,
                              is_demo, created_at, updated_at)
         VALUES('p1','P1','active','new','g','L0','{\"summary\":\"ok\"}',0,
                '2026-12-12T12:00:00+08:00','2026-12-12T12:00:00+08:00')",
        [],
    )
    .unwrap();
    conn.execute(
        "INSERT INTO decisions(
            id, project_id, title, question, type, status, priority, impact,
            reversibility, risk_class, cost_of_delay, created_at, requested_by,
            recommendation_json, options_json, evidence_json, default_action_json, updated_at)
         VALUES('D-OLD','p1','Old','?','choose','open','P2','low','reversible','R1','low',
                '2026-12-12T12:00:00+08:00','backend',
                '{\"option_id\":\"a\",\"rationale\":\"r\",\"confidence\":50}',
                '[{\"id\":\"a\",\"label\":\"A\"},{\"id\":\"b\",\"label\":\"B\"}]',
                '[{\"type\":\"t\",\"ref\":\"r\",\"summary\":\"s\",\"verified\":true}]',
                '{\"option_id\":\"a\",\"execute_at\":\"2030-01-01T09:00:00+08:00\",\"requires_human\":false}',
                '2026-12-12T12:00:00+08:00')",
        [],
    )
    .unwrap();
    drop(conn);

    // Any command must upgrade the schema before reading.
    let view = env.json(&["decisions", "--project", "p1", "--json"]);
    assert_eq!(view["ok"], true);

    let conn = env.conn();
    let version: String = conn
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "3");
    let (class, outcome): (String, Option<String>) = conn
        .query_row(
            "SELECT class, outcome_json FROM decisions WHERE id = 'D-OLD'",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    assert_eq!(class, "general");
    assert!(outcome.is_none());
    drop(conn);

    // Running again is a no-op, not a duplicate ALTER TABLE.
    let again = env.json(&["decisions", "--project", "p1", "--json"]);
    assert_eq!(again["ok"], true);
    let version: String = env
        .conn()
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "3");
}

#[test]
fn report_class_defaults_to_general_and_rejects_unknown() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let plain = card("D-CLASS-DEFAULT", "P2", None);
    assert!(plain.get("class").is_none());
    env.report_ok(&report_payload("p1", vec![plain]));

    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    let stored = &decisions["decisions"][0];
    assert_eq!(stored["class"], "general");

    let today = env.json(&["today", "--json"]);
    let cards = today["next_batch"]["decisions"].as_array().unwrap();
    assert!(
        cards
            .iter()
            .any(|card| card["id"] == "D-CLASS-DEFAULT" && card["class"] == "general"),
        "today must expose the decision class: {today}"
    );

    let mut explicit = card("D-CLASS-EXPLICIT", "P2", None);
    explicit["class"] = json!("local_code");
    env.report_ok(&report_payload("p1", vec![explicit]));
    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    assert!(
        decisions["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|decision| decision["id"] == "D-CLASS-EXPLICIT"
                && decision["class"] == "local_code")
    );

    let mut good = card("D-CLASS-GOOD", "P2", None);
    good["class"] = json!("tests_docs");
    let mut bad = card("D-CLASS-BAD", "P2", None);
    bad["class"] = json!("bogus");
    let output = env.fail(&[
        "report",
        "--project",
        "p1",
        "--file",
        env.write_payload(&report_payload("p1", vec![good, bad]))
            .to_str()
            .unwrap(),
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("class"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let count: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM decisions WHERE id = 'D-CLASS-GOOD'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(count, 0, "an invalid class must roll back the whole report");
}

#[test]
fn report_update_preserves_class_when_omitted() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let stored_class = || -> String {
        env.conn()
            .query_row(
                "SELECT class FROM decisions WHERE id = 'D-CLASS-KEEP'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    };

    let mut original = card("D-CLASS-KEEP", "P2", None);
    original["class"] = json!("local_code");
    env.report_ok(&report_payload("p1", vec![original]));

    // Re-reporting without `class` must keep the previous class.
    let omitted = card("D-CLASS-KEEP", "P2", None);
    assert!(omitted.get("class").is_none());
    let updated = env.report_ok(&report_payload("p1", vec![omitted]));
    assert_eq!(updated["updated"].as_array().unwrap().len(), 1);
    assert_eq!(stored_class(), "local_code");
    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    assert!(
        decisions["decisions"]
            .as_array()
            .unwrap()
            .iter()
            .any(|decision| decision["id"] == "D-CLASS-KEEP" && decision["class"] == "local_code"),
        "omitted class must not reset the stored class: {decisions}"
    );

    // An explicit class overwrites it.
    let mut changed = card("D-CLASS-KEEP", "P2", None);
    changed["class"] = json!("production");
    env.report_ok(&report_payload("p1", vec![changed]));
    assert_eq!(stored_class(), "production");

    // And a later omitted update preserves the new value too.
    env.report_ok(&report_payload(
        "p1",
        vec![card("D-CLASS-KEEP", "P2", None)],
    ));
    assert_eq!(stored_class(), "production");
}

#[test]
fn outcome_requires_decided_card_and_round_trips() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let mut first = card("D-OUT", "P2", None);
    first["class"] = json!("local_code");
    let mut second = card("D-OUT-2", "P2", None);
    second["class"] = json!("local_code");
    env.report_ok(&report_payload("p1", vec![first, second]));

    // Open cards cannot record an outcome.
    let output = env.fail(&[
        "outcome",
        "D-OUT",
        "--status",
        "success",
        "--evidence",
        "ci passed",
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("only decided"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let outcome: Option<String> = env
        .conn()
        .query_row(
            "SELECT outcome_json FROM decisions WHERE id = 'D-OUT'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(outcome.is_none());

    env.json(&["decide", "D-OUT", "a", "--json"]);
    let view = env.json(&[
        "outcome",
        "D-OUT",
        "--status",
        "success",
        "--evidence",
        "  CI 通过，回滚演练完成  ",
        "--correct",
        "yes",
        "--json",
    ]);
    assert_eq!(view["ok"], true);
    assert_eq!(view["decision_id"], "D-OUT");
    let outcome = &view["outcome"];
    assert_eq!(outcome["status"], "success");
    assert_eq!(outcome["recommendation_correct"], true);
    assert_eq!(outcome["correctness_source"], "human");
    assert_eq!(outcome["option_id"], "a");
    assert_eq!(outcome["recommended_option_id"], "a");
    assert_eq!(outcome["human_override"], false);
    assert_eq!(outcome["auto_applied"], false);
    assert_eq!(outcome["evidence"], "CI 通过，回滚演练完成");
    assert!(outcome["recorded_at"].as_str().unwrap().ends_with("+08:00"));

    let decisions = env.json(&[
        "decisions",
        "--project",
        "p1",
        "--status",
        "decided",
        "--json",
    ]);
    let stored = decisions["decisions"]
        .as_array()
        .unwrap()
        .iter()
        .find(|decision| decision["id"] == "D-OUT")
        .unwrap();
    assert_eq!(stored["class"], "local_code");
    assert_eq!(stored["outcome"]["status"], "success");

    // A later record overwrites the previous outcome (success -> reverted).
    let view = env.json(&[
        "outcome",
        "D-OUT",
        "--status",
        "reverted",
        "--evidence",
        "rollback drill",
        "--correct",
        "no",
        "--note",
        "reverted after smoke",
        "--json",
    ]);
    assert_eq!(view["outcome"]["status"], "reverted");
    assert_eq!(view["outcome"]["recommendation_correct"], false);
    assert_eq!(view["outcome"]["note"], "reverted after smoke");

    // Invalid enums fail before any write.
    env.fail(&["outcome", "D-OUT", "--status", "maybe", "--evidence", "x"]);
    env.fail(&[
        "outcome",
        "D-OUT",
        "--status",
        "success",
        "--evidence",
        "x",
        "--correct",
        "sure",
    ]);
    env.fail(&[
        "outcome",
        "D-OUT",
        "--status",
        "success",
        "--evidence",
        "   ",
    ]);
    let stored: String = env
        .conn()
        .query_row(
            "SELECT outcome_json FROM decisions WHERE id = 'D-OUT'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(
        stored.contains("\"reverted\""),
        "failed outcome writes must not change the stored value: {stored}"
    );

    // Human override: decide the other option than the recommendation.
    env.json(&["decide", "D-OUT-2", "b", "--json"]);
    let view = env.json(&[
        "outcome",
        "D-OUT-2",
        "--status",
        "failure",
        "--evidence",
        "regression found",
        "--correct",
        "no",
        "--json",
    ]);
    assert_eq!(view["outcome"]["option_id"], "b");
    assert_eq!(view["outcome"]["recommended_option_id"], "a");
    assert_eq!(view["outcome"]["human_override"], true);

    let outcomes: i64 = env
        .conn()
        .query_row(
            "SELECT COUNT(*) FROM events WHERE type = 'outcome'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(outcomes, 3, "every accepted outcome writes an event");
}

#[test]
fn calibration_reports_overall_classes_and_buckets() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let mut low = card("D-CAL-1", "P2", None);
    low["class"] = json!("local_code");
    low["recommendation"]["confidence"] = json!(50);
    let mut mid = card("D-CAL-2", "P2", None);
    mid["class"] = json!("local_code");
    mid["recommendation"]["confidence"] = json!(70);
    let mut high = card("D-CAL-3", "P2", None);
    high["class"] = json!("architecture");
    high["recommendation"]["confidence"] = json!(90);
    env.report_ok(&report_payload("p1", vec![low, mid, high]));

    for (id, option) in [("D-CAL-1", "a"), ("D-CAL-2", "b"), ("D-CAL-3", "a")] {
        env.json(&["decide", id, option, "--json"]);
    }

    // No outcomes yet: accuracy is null, never 0.
    let empty = env.json(&["calibration", "--json"]);
    assert_eq!(empty["ok"], true);
    assert_eq!(empty["overall"]["decided"], 3);
    assert_eq!(empty["overall"]["with_outcome"], 0);
    assert_eq!(empty["overall"]["accuracy"], Value::Null);
    assert_eq!(empty["overall"]["override_rate"], Value::Null);
    assert_eq!(empty["overall"]["rework_rate"], Value::Null);
    assert_eq!(empty["confidence_buckets"].as_array().unwrap().len(), 4);

    env.json(&[
        "outcome",
        "D-CAL-1",
        "--status",
        "success",
        "--evidence",
        "ci green",
        "--correct",
        "yes",
        "--json",
    ]);
    env.json(&[
        "outcome",
        "D-CAL-2",
        "--status",
        "failure",
        "--evidence",
        "regression",
        "--correct",
        "no",
        "--json",
    ]);
    env.json(&[
        "outcome",
        "D-CAL-3",
        "--status",
        "partial",
        "--evidence",
        "still watching",
        "--json",
    ]);

    let view = env.json(&["calibration", "--json"]);
    assert_eq!(view["ok"], true);
    let overall = &view["overall"];
    assert_eq!(overall["decided"], 3);
    assert_eq!(overall["with_outcome"], 3);
    assert_eq!(overall["success"], 1);
    assert_eq!(overall["failure"], 1);
    assert_eq!(overall["partial"], 1);
    assert_eq!(overall["reverted"], 0);
    assert_eq!(overall["correct"], 1);
    assert_eq!(overall["incorrect"], 1);
    assert_eq!(overall["unknown"], 1);
    assert_eq!(overall["accuracy"], 0.5);
    assert_eq!(overall["override_rate"], 0.333);
    assert_eq!(overall["rework_rate"], 0.0);
    assert_eq!(overall["auto_applied"], 0);

    let classes = view["classes"].as_array().unwrap();
    assert_eq!(classes.len(), 2);
    assert_eq!(classes[0]["class"], "architecture");
    assert_eq!(classes[0]["decided"], 1);
    assert_eq!(classes[0]["unknown"], 1);
    assert_eq!(classes[0]["accuracy"], Value::Null);
    assert_eq!(classes[0]["rework_rate"], 0.0);
    assert_eq!(classes[1]["class"], "local_code");
    assert_eq!(classes[1]["decided"], 2);
    assert_eq!(classes[1]["accuracy"], 0.5);
    assert_eq!(classes[1]["override_rate"], 0.5);
    assert_eq!(classes[1]["rework_rate"], 0.0);

    let buckets = view["confidence_buckets"].as_array().unwrap();
    let bucket = |name: &str| {
        buckets
            .iter()
            .find(|bucket| bucket["bucket"] == name)
            .unwrap()
    };
    assert_eq!(bucket("0-59")["decided"], 1);
    assert_eq!(bucket("0-59")["accuracy"], 1.0);
    assert_eq!(bucket("0-59")["rework_rate"], 0.0);
    assert_eq!(bucket("60-79")["decided"], 1);
    assert_eq!(bucket("60-79")["accuracy"], 0.0);
    assert_eq!(bucket("80-100")["decided"], 1);
    assert_eq!(bucket("80-100")["accuracy"], Value::Null);
    assert_eq!(bucket("unknown")["decided"], 0);

    let filtered = env.json(&["calibration", "--project", "p1", "--json"]);
    assert_eq!(filtered["overall"]["decided"], 3);
    env.fail(&["calibration", "--project", "missing"]);
}

#[test]
fn calibration_reports_rework_rate_for_reverted_outcomes() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    let mut low = card("D-RW-1", "P2", None);
    low["class"] = json!("local_code");
    low["recommendation"]["confidence"] = json!(50);
    let mut high = card("D-RW-2", "P2", None);
    high["class"] = json!("local_code");
    high["recommendation"]["confidence"] = json!(90);
    env.report_ok(&report_payload("p1", vec![low, high]));
    env.json(&["decide", "D-RW-1", "a", "--json"]);
    env.json(&["decide", "D-RW-2", "a", "--json"]);

    // No outcome yet: rework_rate is null, never 0.
    let empty = env.json(&["calibration", "--json"]);
    assert_eq!(empty["overall"]["with_outcome"], 0);
    assert_eq!(empty["overall"]["rework_rate"], Value::Null);
    assert_eq!(empty["classes"][0]["rework_rate"], Value::Null);

    env.json(&[
        "outcome",
        "D-RW-1",
        "--status",
        "success",
        "--evidence",
        "shipped",
        "--correct",
        "yes",
        "--json",
    ]);
    env.json(&[
        "outcome",
        "D-RW-2",
        "--status",
        "reverted",
        "--evidence",
        "rolled back",
        "--correct",
        "no",
        "--json",
    ]);

    let view = env.json(&["calibration", "--json"]);
    let overall = &view["overall"];
    assert_eq!(overall["with_outcome"], 2);
    assert_eq!(overall["reverted"], 1);
    assert_eq!(overall["rework_rate"], 0.5);
    assert_eq!(view["classes"][0]["rework_rate"], 0.5);

    let buckets = view["confidence_buckets"].as_array().unwrap();
    let bucket = |name: &str| {
        buckets
            .iter()
            .find(|bucket| bucket["bucket"] == name)
            .unwrap()
    };
    assert_eq!(bucket("0-59")["rework_rate"], 0.0);
    assert_eq!(bucket("80-100")["rework_rate"], 1.0);
    assert_eq!(bucket("unknown")["rework_rate"], Value::Null);

    let human = env.run(&["calibration"]);
    assert!(human.status.success());
    let text = String::from_utf8_lossy(&human.stdout);
    assert!(
        text.contains("rework 50.0%"),
        "human calibration must show rework percentage: {text}"
    );
}

#[test]
fn doctor_no_longer_warns_about_windows_used() {
    let env = Env::new();
    env.run(&["init"]);
    env.conn()
        .execute(
            "INSERT INTO attention_days(date, windows_planned, windows_used)
             VALUES('2026-12-13', 4, 9)",
            [],
        )
        .unwrap();

    let output = env.run_with_env(&["doctor", "--json"], &[("PORTFOLIO_NOW", NOW_DECISION)]);
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(view["ok"], true, "doctor must not block on window usage");
    let text = view.to_string();
    assert!(
        !text.contains("windows"),
        "doctor must not report window quota warnings: {view}"
    );
}

// --- cockpit (`cs serve`) -------------------------------------------------

struct Serve {
    child: Child,
    port: u16,
}

impl Serve {
    fn start(env: &Env) -> Self {
        let mut command = env.command(&["serve", "--port", "0"]);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = command.spawn().unwrap();
        let stdout = child.stdout.take().unwrap();
        let mut reader = BufReader::new(stdout);
        let deadline = Instant::now() + Duration::from_secs(15);
        let mut line = String::new();
        let port = loop {
            line.clear();
            let read = reader.read_line(&mut line).unwrap();
            if read == 0 {
                let mut stderr = String::new();
                if let Some(mut pipe) = child.stderr.take() {
                    pipe.read_to_string(&mut stderr).ok();
                }
                panic!("serve exited before printing a URL: {stderr}");
            }
            if let Some(index) = line.find("http://127.0.0.1:") {
                let rest = &line[index + "http://127.0.0.1:".len()..];
                let port = rest.split('/').next().unwrap();
                break port.parse::<u16>().unwrap();
            }
            assert!(
                Instant::now() < deadline,
                "timed out waiting for the serve URL"
            );
        };
        Serve { child, port }
    }

    fn host(&self) -> String {
        format!("127.0.0.1:{}", self.port)
    }

    fn get(&self, path: &str) -> HttpResponse {
        http(self.port, "GET", path, &self.host(), &[], None)
    }

    fn token(&self) -> String {
        csrf_token(&self.get("/").body)
    }

    fn post(&self, path: &str, token: &str, body: &str) -> HttpResponse {
        http(
            self.port,
            "POST",
            path,
            &self.host(),
            &[
                ("Content-Type", "application/json"),
                ("X-CSRF-Token", token),
            ],
            Some(body),
        )
    }
}

impl Drop for Serve {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

struct HttpResponse {
    status: u16,
    headers: String,
    body: String,
}

impl HttpResponse {
    fn json(&self) -> Value {
        serde_json::from_str(&self.body)
            .unwrap_or_else(|error| panic!("response is not JSON: {error}\nbody: {}", self.body))
    }
}

fn http(
    port: u16,
    method: &str,
    path: &str,
    host: &str,
    headers: &[(&str, &str)],
    body: Option<&str>,
) -> HttpResponse {
    let mut stream = TcpStream::connect(("127.0.0.1", port)).unwrap();
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .unwrap();
    let mut request = format!("{method} {path} HTTP/1.1\r\nHost: {host}\r\nConnection: close\r\n");
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    if let Some(body) = body {
        request.push_str(&format!("Content-Length: {}\r\n", body.len()));
    }
    request.push_str("\r\n");
    if let Some(body) = body {
        request.push_str(body);
    }
    stream.write_all(request.as_bytes()).unwrap();
    let mut raw = String::new();
    stream.read_to_string(&mut raw).unwrap();
    let (head, body) = raw.split_once("\r\n\r\n").unwrap_or((&raw, ""));
    let status = head
        .lines()
        .next()
        .and_then(|line| line.split_whitespace().nth(1))
        .and_then(|code| code.parse().ok())
        .unwrap_or(0);
    HttpResponse {
        status,
        headers: head.to_string(),
        body: body.to_string(),
    }
}

fn csrf_token(html: &str) -> String {
    let marker = "name=\"csrf-token\" content=\"";
    let start = html.find(marker).expect("page must inject a csrf meta tag") + marker.len();
    let end = start + html[start..].find('"').expect("csrf meta must be closed");
    html[start..end].to_string()
}

fn table_counts(db: &Path) -> (i64, i64, i64) {
    let conn = rusqlite::Connection::open(db).unwrap();
    let count = |table: &str| -> i64 {
        conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |row| {
            row.get(0)
        })
        .unwrap()
    };
    (count("batches"), count("attention_days"), count("events"))
}

fn meta_count(db: &Path) -> i64 {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM meta", [], |row| row.get(0))
        .unwrap()
}

fn meta_value(db: &Path, key: &str) -> Option<String> {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.query_row("SELECT value FROM meta WHERE key = ?1", [key], |row| {
        row.get(0)
    })
    .optional()
    .unwrap()
}

fn decision_status(db: &Path, id: &str) -> (String, Option<Value>) {
    let conn = rusqlite::Connection::open(db).unwrap();
    let (status, decided): (String, Option<String>) = conn
        .query_row(
            "SELECT status, decided_json FROM decisions WHERE id = ?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .unwrap();
    (
        status,
        decided.map(|raw| serde_json::from_str(&raw).unwrap()),
    )
}

fn batch_status(db: &Path, id: &str) -> String {
    rusqlite::Connection::open(db)
        .unwrap()
        .query_row("SELECT status FROM batches WHERE id = ?1", [id], |row| {
            row.get(0)
        })
        .unwrap()
}

#[test]
fn next_resumes_current_batch_until_all_cards_are_handled() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("q1");
    env.report_ok(&report_payload(
        "p1",
        vec![
            card("D-FIRST", "P1", Some(FUTURE)),
            card("D-SECOND", "P2", None),
        ],
    ));
    env.report_ok(&report_payload("q1", vec![card("D-LATER", "P3", None)]));

    let first = env.json(&["next", "--json"]);
    let batch_id = first["next_batch"]["id"].as_str().unwrap().to_string();
    let ids = |view: &Value| -> Vec<String> {
        view["next_batch"]["decisions"]
            .as_array()
            .map(|cards| {
                cards
                    .iter()
                    .filter_map(|card| card["id"].as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default()
    };
    assert_eq!(ids(&first), vec!["D-FIRST", "D-SECOND"]);

    // A stale planned row citing the same cards must not become "current".
    let date = first["next_batch"]["date"].as_str().unwrap().to_string();
    env.conn()
        .execute(
            "INSERT INTO batches(id, date, window, type, status, project_ids_json, decision_ids_json, is_demo)
             VALUES('B-19700101-01', ?1, '09:30', 'decision', 'planned', '[\"p1\"]', '[\"D-SECOND\"]', 0)",
            [date.as_str()],
        )
        .unwrap();

    let before = table_counts(&env.db);
    let peek = env.json(&["today", "--peek", "--json"]);
    assert_eq!(peek["next_batch"]["id"], batch_id.as_str());
    assert_eq!(ids(&peek), vec!["D-FIRST", "D-SECOND"]);
    assert_eq!(
        table_counts(&env.db),
        before,
        "peek must stay read-only while resuming a batch"
    );

    env.json(&["decide", "D-FIRST", "a", "--json"]);
    assert_eq!(batch_status(&env.db, &batch_id), "active");

    let after_decide = table_counts(&env.db);
    let peek = env.json(&["today", "--peek", "--json"]);
    assert_eq!(
        peek["next_batch"]["id"],
        batch_id.as_str(),
        "the same batch must stay on screen after the first card"
    );
    assert_eq!(peek["next_batch"]["status"], "active");
    assert_eq!(ids(&peek), vec!["D-SECOND"]);
    assert_eq!(table_counts(&env.db), after_decide);

    let peek_next = env.json(&["next", "--peek", "--json"]);
    assert_eq!(peek_next["next_batch"]["id"], batch_id.as_str());
    assert_eq!(ids(&peek_next), vec!["D-SECOND"]);

    // Non-peek today resumes the same batch too; it must not plan another one.
    let batches_before = table_counts(&env.db).0;
    let today = env.json(&["today", "--json"]);
    assert_eq!(today["next_batch"]["id"], batch_id.as_str());
    assert_eq!(ids(&today), vec!["D-SECOND"]);
    assert_eq!(
        table_counts(&env.db).0,
        batches_before,
        "today must reuse the in-flight batch"
    );

    env.json(&["decide", "D-SECOND", "a", "--json"]);
    assert_eq!(batch_status(&env.db, &batch_id), "done");

    let peek = env.json(&["today", "--peek", "--json"]);
    assert_eq!(peek["next_batch"]["project_ids"], json!(["q1"]));
    assert_eq!(ids(&peek), vec!["D-LATER"]);
    assert!(
        peek["next_batch"]["id"].is_null(),
        "the next project is only planned after the current batch is done"
    );

    let next = env.json(&["next", "--json"]);
    assert_eq!(next["next_batch"]["project_ids"], json!(["q1"]));
    assert_ne!(next["next_batch"]["id"], batch_id.as_str());
    assert_eq!(ids(&next), vec!["D-LATER"]);
}

#[test]
fn today_and_next_peek_are_read_only() {
    let env = Env::new();
    env.init_demo();
    let before = table_counts(&env.db);

    let today = env.json(&["today", "--peek", "--json"]);
    assert_eq!(today["ok"], true);
    assert!(
        !today["next_batch"].is_null(),
        "demo must produce a peek batch"
    );
    assert!(
        today["next_batch"]["id"].is_null(),
        "peek must not fabricate a batch id"
    );
    assert_eq!(today["attention"]["windows_planned"], 4);
    assert_eq!(
        table_counts(&env.db),
        before,
        "today --peek must not write batches, attention or events"
    );

    let next = env.json(&["next", "--peek", "--json"]);
    assert_eq!(next["ok"], true);
    assert!(next["next_batch"]["id"].is_null());
    assert!(
        !next["next_batch"]["decisions"]
            .as_array()
            .unwrap()
            .is_empty()
    );
    assert_eq!(
        table_counts(&env.db),
        before,
        "next --peek must not write batches, attention or events"
    );

    // The non-peek path is still allowed to plan and stamp batches.
    env.json(&["today", "--json"]);
    let after = table_counts(&env.db);
    assert!(after.0 > before.0, "today must still plan a batch");
    assert!(after.1 > before.1, "today must still create attention");
}

#[test]
fn peek_on_empty_database_is_quiet_and_read_only() {
    let env = Env::new();
    env.run(&["init"]);
    let before = table_counts(&env.db);

    let today = env.json(&["today", "--peek", "--json"]);
    assert_eq!(today["ok"], true);
    assert_eq!(today["projects"].as_array().unwrap().len(), 0);
    assert!(today["next_batch"].is_null());

    let next = env.json(&["next", "--peek", "--json"]);
    assert_eq!(next["ok"], true);
    assert_eq!(next["quiet"], true);
    assert_eq!(table_counts(&env.db), before);
}

#[test]
fn serve_returns_html_and_json_without_external_resources() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);

    let page = serve.get("/");
    assert_eq!(page.status, 200);
    let headers = page.headers.to_lowercase();
    assert!(headers.contains("content-type: text/html; charset=utf-8"));
    assert!(headers.contains("cache-control: no-store"));
    assert_eq!(csrf_token(&page.body).len(), 64);
    assert!(page.body.contains("组合驾驶舱"));
    assert!(page.body.contains("当前没有需要你处理的事"));
    assert!(!page.body.contains("Portfolio cockpit"));
    assert!(!page.body.contains("Nothing needs you"));
    assert!(page.body.contains("拍板按钮已禁用"));
    // Cockpit structure and safety copy that must survive future edits.
    assert!(page.body.contains("智能体"));
    assert!(page.body.contains("R3 不可逆/生产"));
    assert!(page.body.contains("延后处理…"));
    assert!(page.body.contains("返回，不做决定"));
    assert!(page.body.contains("关闭今日审计"));
    assert!(page.body.contains("快捷键"));
    assert!(page.body.contains("详情已收起"));
    assert!(
        !page.body.contains("slice(0,3)") && !page.body.contains("slice(0, 3)"),
        "the project list must render every project instead of slicing to the first three"
    );
    assert!(
        !page.body.contains("http://") && !page.body.contains("https://"),
        "the page must not reference external resources"
    );

    let before = table_counts(&env.db);
    let today = serve.get("/api/today");
    assert_eq!(today.status, 200);
    let view = today.json();
    assert_eq!(view["ok"], true);
    assert_eq!(view["projects"].as_array().unwrap().len(), 3);
    assert!(!view["next_batch"].is_null());
    assert_eq!(
        table_counts(&env.db),
        before,
        "GET /api/today must not create batches or attention rows"
    );

    let audit = serve.get("/api/audit");
    assert_eq!(audit.status, 200);
    assert_eq!(audit.json()["ok"], true);

    let doctor = serve.get("/api/doctor");
    assert_eq!(doctor.status, 200);
    let doctor = doctor.json();
    assert!(doctor["errors"].is_array());
    assert!(doctor["warnings"].is_array());
}

#[test]
fn serve_rejects_bad_host_csrf_and_json() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);

    let bad_host = http(serve.port, "GET", "/api/today", "evil.example", &[], None);
    assert_eq!(bad_host.status, 403);
    assert!(bad_host.json()["error"].as_str().unwrap().contains("Host"));

    let localhost = http(
        serve.port,
        "GET",
        "/api/today",
        &format!("localhost:{}", serve.port),
        &[],
        None,
    );
    assert_eq!(localhost.status, 200, "localhost must be an allowed Host");

    let no_token = http(
        serve.port,
        "POST",
        "/api/decide",
        &serve.host(),
        &[("Content-Type", "application/json")],
        Some("{}"),
    );
    assert_eq!(no_token.status, 403);

    let wrong_token = serve.post("/api/decide", "deadbeef", "{}");
    assert_eq!(wrong_token.status, 403);

    let token = serve.token();
    let bad_json = serve.post("/api/decide", &token, "{not json");
    assert_eq!(bad_json.status, 400);
    assert!(bad_json.json()["error"].as_str().unwrap().contains("JSON"));
}

#[test]
fn serve_r3_requires_explicit_confirmation() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);
    let token = serve.token();

    let today = serve.get("/api/today").json();
    let decisions = today["next_batch"]["decisions"].as_array().unwrap();
    assert!(
        decisions
            .iter()
            .any(|card| card["id"] == "D-DEMO-002" && card["risk_class"] == "R3")
    );

    let blocked = serve.post(
        "/api/decide",
        &token,
        r#"{"id":"D-DEMO-002","option_id":"approve"}"#,
    );
    assert_eq!(blocked.status, 400);
    assert_eq!(blocked.json()["error"], "R3 requires explicit confirmation");
    assert_eq!(decision_status(&env.db, "D-DEMO-002").0, "open");

    let confirmed = serve.post(
        "/api/decide",
        &token,
        r#"{"id":"D-DEMO-002","option_id":"approve","note":"confirmed","confirm_r3":true}"#,
    );
    assert_eq!(confirmed.status, 200, "body: {}", confirmed.body);
    let body = confirmed.json();
    assert_eq!(body["ok"], true);
    assert_eq!(body["decision"]["status"], "decided");
    assert_eq!(body["today"]["ok"], true);

    let (status, decided) = decision_status(&env.db, "D-DEMO-002");
    assert_eq!(status, "decided");
    assert_eq!(decided.unwrap()["option_id"], "approve");
}

#[test]
fn serve_decide_defer_and_audit_close() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);
    let token = serve.token();

    let decided = serve.post(
        "/api/decide",
        &token,
        r#"{"id":"D-DEMO-003","option_id":"backoff","note":"smoke"}"#,
    );
    assert_eq!(decided.status, 200, "body: {}", decided.body);
    let body = decided.json();
    assert_eq!(body["ok"], true);
    assert_eq!(body["today"]["attention"]["cards_used"], 1);
    assert_eq!(body["today"]["attention"]["windows_used"], 1);
    let (status, decided_json) = decision_status(&env.db, "D-DEMO-003");
    assert_eq!(status, "decided");
    assert_eq!(decided_json.unwrap()["option_id"], "backoff");

    let deferred = serve.post(
        "/api/defer",
        &token,
        r#"{"id":"D-DEMO-002","until":"2099-01-01T09:00:00+08:00","reason":"later"}"#,
    );
    assert_eq!(deferred.status, 200, "body: {}", deferred.body);
    assert_eq!(deferred.json()["ok"], true);
    assert_eq!(decision_status(&env.db, "D-DEMO-002").0, "deferred");

    let today = serve.get("/api/today").json();
    assert_eq!(today["ok"], true);
    let ids: Vec<String> = today["next_batch"]["decisions"]
        .as_array()
        .map(|cards| {
            cards
                .iter()
                .filter_map(|card| card["id"].as_str().map(str::to_string))
                .collect()
        })
        .unwrap_or_default();
    assert!(
        !ids.iter()
            .any(|id| id == "D-DEMO-002" || id == "D-DEMO-003")
    );

    let closed = serve.post("/api/audit/close", &token, r#"{"note":"smoke audit"}"#);
    assert_eq!(closed.status, 200, "body: {}", closed.body);
    let closed = closed.json();
    assert_eq!(closed["ok"], true);
    assert_eq!(closed["closed"], true);
    assert!(closed["audit"]["id"].as_str().unwrap().starts_with("A-"));

    let duplicate = serve.post("/api/audit/close", &token, "{}");
    assert_eq!(duplicate.status, 409);
    assert!(
        duplicate.json()["error"]
            .as_str()
            .unwrap()
            .contains("already closed")
    );
    let audits: i64 = rusqlite::Connection::open(&env.db)
        .unwrap()
        .query_row("SELECT COUNT(*) FROM audits", [], |row| row.get(0))
        .unwrap();
    assert_eq!(audits, 1);
}

#[test]
fn serve_empty_database_shows_onboarding_state() {
    let env = Env::new();
    env.run(&["init"]);
    let serve = Serve::start(&env);

    let today = serve.get("/api/today").json();
    assert_eq!(today["ok"], true);
    assert_eq!(today["projects"].as_array().unwrap().len(), 0);
    assert!(today["next_batch"].is_null());

    let page = serve.get("/");
    assert_eq!(page.status, 200);
    assert!(page.body.contains("还没有项目"));
    assert!(page.body.contains("cs project add"));
}

#[test]
fn serve_due_endpoint_is_read_only() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);
    let before = table_counts(&env.db);
    let meta_before = meta_count(&env.db);

    let due = serve.get("/api/due");
    assert_eq!(due.status, 200);
    let view = due.json();
    assert_eq!(view["ok"], true);
    assert!(view["should_notify"].is_boolean());
    assert!(view["notify_key"].as_str().is_some());
    assert!(view["window_kind"].as_str().is_some());
    assert_eq!(
        table_counts(&env.db),
        before,
        "GET /api/due must not write batches, attention or events"
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "GET /api/due must not write meta"
    );
}

#[test]
fn serve_calibration_endpoint_is_read_only() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);
    let before = table_counts(&env.db);
    let meta_before = meta_count(&env.db);

    let calibration = serve.get("/api/calibration");
    assert_eq!(calibration.status, 200);
    let view = calibration.json();
    assert_eq!(view["ok"], true);
    assert!(view["overall"].is_object());
    assert!(view["classes"].is_array());
    assert_eq!(view["confidence_buckets"].as_array().unwrap().len(), 4);
    assert_eq!(
        table_counts(&env.db),
        before,
        "GET /api/calibration must not write batches, attention or events"
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "GET /api/calibration must not write meta"
    );

    let filtered = serve.get("/api/calibration?project=demo-b");
    assert_eq!(filtered.status, 200);
    assert_eq!(filtered.json()["ok"], true);

    let missing = serve.get("/api/calibration?project=missing");
    assert_eq!(missing.status, 400);
    assert_eq!(missing.json()["ok"], false);
}

#[test]
fn checkpoint_writes_state_and_flows_into_today_without_decisions() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let view = env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "契约已定，进入实现",
        "--current-work",
        "实现上报",
        "--next-human-action",
        "无",
        "--agent",
        "backend=running:迁移:回滚",
        "--agent",
        "architect=idle",
        "--json",
    ]);
    assert_eq!(view["ok"], true);
    let state = &view["project"]["state"];
    assert_eq!(state["status"], "running");
    assert_eq!(state["summary"], "契约已定，进入实现");
    assert_eq!(state["current_work"], "实现上报");
    assert_eq!(state["next_human_action"], "无");
    assert_eq!(state["agents"].as_array().unwrap().len(), 2);
    assert_eq!(state["agents"][0]["role"], "backend");
    assert_eq!(state["agents"][0]["status"], "running");
    assert_eq!(state["agents"][0]["task"], "迁移:回滚");
    assert_eq!(state["agents"][1]["status"], "idle");
    assert!(state["reported_at"].as_str().unwrap().ends_with("+08:00"));

    // Checkpoint is state-only: no decisions, no attention row.
    let decisions: i64 = env
        .conn()
        .query_row("SELECT COUNT(*) FROM decisions", [], |row| row.get(0))
        .unwrap();
    assert_eq!(decisions, 0);
    let attention: i64 = env
        .conn()
        .query_row("SELECT COUNT(*) FROM attention_days", [], |row| row.get(0))
        .unwrap();
    assert_eq!(attention, 0);

    let today = env.json(&["today", "--json"]);
    let project = project_by_id(&today, "p1");
    assert_eq!(project["current_work"], "实现上报");
    assert_eq!(project["agents"].as_array().unwrap().len(), 2);
    assert_eq!(project["agents_running"], 1);
}

#[test]
fn checkpoint_agent_parsing_dedupes_and_keeps_colons_in_task() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    // A later duplicate role wins, and the task keeps every colon.
    let view = env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "x",
        "--agent",
        "backend=idle:old",
        "--agent",
        "backend=running:new:with:colons",
        "--json",
    ]);
    let agents = view["project"]["state"]["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0]["role"], "backend");
    assert_eq!(agents[0]["status"], "running");
    assert_eq!(agents[0]["task"], "new:with:colons");
}

#[test]
fn checkpoint_agents_replace_clear_and_mutually_exclusive() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "x",
        "--agent",
        "backend=running",
        "--agent",
        "qa=running",
        "--json",
    ]);
    // Providing --agent replaces the whole list.
    let view = env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "waiting",
        "--summary",
        "x",
        "--agent",
        "backend=blocked",
        "--json",
    ]);
    let agents = view["project"]["state"]["agents"].as_array().unwrap();
    assert_eq!(agents.len(), 1);
    assert_eq!(agents[0]["status"], "blocked");

    // --clear-agents empties the list.
    let view = env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "waiting",
        "--summary",
        "x",
        "--clear-agents",
        "--json",
    ]);
    assert_eq!(view["project"]["state"]["agents"], json!([]));

    let output = env.fail(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "waiting",
        "--summary",
        "x",
        "--agent",
        "qa=running",
        "--clear-agents",
    ]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("conflicts"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn checkpoint_omitted_agents_preserve_previous_list() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "x",
        "--agent",
        "backend=running",
        "--json",
    ]);
    let view = env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "waiting",
        "--summary",
        "y",
        "--json",
    ]);
    assert_eq!(
        view["project"]["state"]["agents"].as_array().unwrap().len(),
        1
    );
    assert_eq!(view["project"]["state"]["agents"][0]["role"], "backend");
}

#[test]
fn checkpoint_rejects_invalid_input_and_does_not_write() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    env.json(&[
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "sentinel",
        "--json",
    ]);
    let before: String = env
        .conn()
        .query_row("SELECT state_json FROM projects WHERE id='p1'", [], |row| {
            row.get(0)
        })
        .unwrap();

    let cases: Vec<Vec<&str>> = vec![
        vec![
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "busy",
            "--summary",
            "x",
        ],
        vec![
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "running",
            "--summary",
            "   ",
        ],
        vec![
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "running",
            "--summary",
            "x",
            "--agent",
            "=running",
        ],
        vec![
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "running",
            "--summary",
            "x",
            "--agent",
            "backend",
        ],
        vec![
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "running",
            "--summary",
            "x",
            "--agent",
            "backend=busy",
        ],
        vec![
            "checkpoint",
            "--project",
            "missing",
            "--status",
            "running",
            "--summary",
            "x",
        ],
    ];
    for args in cases {
        env.fail(&args);
    }

    let mut too_many = vec![
        "checkpoint",
        "--project",
        "p1",
        "--status",
        "running",
        "--summary",
        "x",
    ];
    for _ in 0..21 {
        too_many.push("--agent");
        too_many.push("qa=running");
    }
    env.fail(&too_many);

    let after: String = env
        .conn()
        .query_row("SELECT state_json FROM projects WHERE id='p1'", [], |row| {
            row.get(0)
        })
        .unwrap();
    assert_eq!(before, after, "rejected checkpoints must not write");
}

#[test]
fn agent_start_finish_list_flow_is_idempotent_and_keeps_reported_at() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.json_with_env(
        &[
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "running",
            "--summary",
            "x",
            "--json",
        ],
        &[("PORTFOLIO_NOW", NOW_BEFORE)],
    );
    let reported_at: Value = {
        let raw: String = env
            .conn()
            .query_row("SELECT state_json FROM projects WHERE id='p1'", [], |row| {
                row.get(0)
            })
            .unwrap();
        serde_json::from_str::<Value>(&raw).unwrap()["reported_at"].clone()
    };
    assert_eq!(reported_at.as_str().unwrap(), NOW_BEFORE);

    let view = env.json(&[
        "agent",
        "start",
        "--project",
        "p1",
        "--role",
        "backend",
        "--task",
        "实现",
        "--json",
    ]);
    assert_eq!(view["agents"].as_array().unwrap().len(), 1);
    assert_eq!(view["agents"][0]["status"], "running");
    env.json(&[
        "agent",
        "start",
        "--project",
        "p1",
        "--role",
        "qa",
        "--json",
    ]);
    // Upsert replaces the existing role instead of appending a duplicate.
    let view = env.json(&[
        "agent",
        "start",
        "--project",
        "p1",
        "--role",
        "backend",
        "--task",
        "复测",
        "--json",
    ]);
    assert_eq!(view["agents"].as_array().unwrap().len(), 2);
    assert_eq!(view["agents"][0]["task"], "复测");

    let list = env.json(&["agent", "list", "--project", "p1", "--json"]);
    assert_eq!(list["agents"].as_array().unwrap().len(), 2);

    let view = env.json(&[
        "agent",
        "finish",
        "--project",
        "p1",
        "--role",
        "backend",
        "--json",
    ]);
    assert_eq!(view["noop"], false);
    assert_eq!(view["agents"].as_array().unwrap().len(), 1);
    let view = env.json(&[
        "agent",
        "finish",
        "--project",
        "p1",
        "--role",
        "backend",
        "--json",
    ]);
    assert_eq!(view["noop"], true);
    assert_eq!(view["agents"].as_array().unwrap().len(), 1);

    // Agent activity is not a report; reported_at must not move.
    let raw: String = env
        .conn()
        .query_row("SELECT state_json FROM projects WHERE id='p1'", [], |row| {
            row.get(0)
        })
        .unwrap();
    let state: Value = serde_json::from_str(&raw).unwrap();
    assert_eq!(state["reported_at"], reported_at);

    env.fail(&["agent", "start", "--project", "p1", "--role", "  "]);
    env.fail(&["agent", "finish", "--project", "p1", "--role", ""]);
    env.fail(&["agent", "list", "--project", "missing"]);
}

#[test]
fn agent_start_caps_agents_at_twenty() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    for index in 0..20 {
        let role = format!("role-{index}");
        env.json(&[
            "agent",
            "start",
            "--project",
            "p1",
            "--role",
            &role,
            "--json",
        ]);
    }
    let output = env.fail(&["agent", "start", "--project", "p1", "--role", "role-20"]);
    assert!(
        String::from_utf8_lossy(&output.stderr).contains("already has 20 agents"),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn doctor_warns_about_done_with_running_agents_and_stale_report() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.json_with_env(
        &[
            "checkpoint",
            "--project",
            "p1",
            "--status",
            "done",
            "--summary",
            "完成",
            "--agent",
            "qa=running",
            "--json",
        ],
        &[("PORTFOLIO_NOW", NOW_DECISION)],
    );

    let output = env.run_with_env(
        &["doctor", "--json"],
        &[("PORTFOLIO_NOW", "2026-12-14T12:00:00+08:00")],
    );
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = view["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .contains("done but 1 agent(s) still running")),
        "warnings: {warnings:?}"
    );
    assert!(
        warnings.iter().any(|warning| warning
            .as_str()
            .unwrap()
            .contains("last report older than 24h")),
        "warnings: {warnings:?}"
    );

    // Finishing the agent clears the done+running warning.
    env.json(&[
        "agent",
        "finish",
        "--project",
        "p1",
        "--role",
        "qa",
        "--json",
    ]);
    let output = env.run_with_env(
        &["doctor", "--json"],
        &[("PORTFOLIO_NOW", "2026-12-14T12:00:00+08:00")],
    );
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    let warnings = view["warnings"].as_array().unwrap();
    assert!(
        !warnings
            .iter()
            .any(|warning| warning.as_str().unwrap().contains("still running"))
    );
}

#[test]
fn doctor_errors_on_agent_overflow_and_duplicate_roles() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("p2");

    let overflow: Vec<Value> = (0..21)
        .map(|index| json!({"role": format!("role-{index}"), "status": "idle"}))
        .collect();
    let duplicated = json!([
        {"role": "backend", "status": "running"},
        {"role": "backend", "status": "idle"}
    ]);
    let conn = env.conn();
    conn.execute(
        "UPDATE projects SET state_json = ?1 WHERE id = 'p1'",
        [json!({"summary": "x", "agents": overflow}).to_string()],
    )
    .unwrap();
    conn.execute(
        "UPDATE projects SET state_json = ?1 WHERE id = 'p2'",
        [json!({"summary": "x", "agents": duplicated}).to_string()],
    )
    .unwrap();

    let output = env.run(&["doctor", "--json"]);
    assert!(
        !output.status.success(),
        "agent corruption must fail doctor"
    );
    let view: Value = serde_json::from_slice(&output.stdout).unwrap();
    let errors = view["errors"].as_array().unwrap();
    assert!(
        errors.iter().any(|error| error
            .as_str()
            .unwrap()
            .contains("agents has 21 entries; at most 20")),
        "errors: {errors:?}"
    );
    assert!(
        errors.iter().any(|error| error
            .as_str()
            .unwrap()
            .contains("duplicate agent role \"backend\"")),
        "errors: {errors:?}"
    );
}

// --- M3 workspace / open / backlog / outcome artifacts --------------------

fn project_entry<'a>(view: &'a Value, id: &str) -> &'a Value {
    view["projects"]
        .as_array()
        .unwrap()
        .iter()
        .find(|project| project["id"] == id)
        .unwrap_or_else(|| panic!("project {id} missing from view"))
}

fn decision_entry<'a>(items: &'a [Value], id: &str) -> &'a Value {
    items
        .iter()
        .find(|decision| decision["id"] == id)
        .unwrap_or_else(|| panic!("decision {id} missing: {items:?}"))
}

#[test]
fn schema_v2_database_auto_migrates_to_v3_with_null_workspace() {
    let env = Env::new();
    let conn = rusqlite::Connection::open(&env.db).unwrap();
    conn.execute_batch(include_str!("../migrations/001_init.sql"))
        .unwrap();
    conn.execute_batch(include_str!("../migrations/002_decision_quality.sql"))
        .unwrap();
    conn.execute(
        "INSERT INTO projects(id, name, status, phase, goal, autonomy_level, state_json,
                              is_demo, created_at, updated_at)
         VALUES('p1','P1','active','new','g','L0','{\"summary\":\"ok\"}',0,
                '2026-12-12T12:00:00+08:00','2026-12-12T12:00:00+08:00')",
        [],
    )
    .unwrap();
    drop(conn);

    // Any command opens the database and must apply 003 before reading rows.
    let list = env.json(&["project", "list", "--json"]);
    assert_eq!(list["ok"], true);
    assert_eq!(list["projects"][0]["workspace"], Value::Null);

    let version: String = env
        .conn()
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "3");
    let workspace: Option<String> = env
        .conn()
        .query_row(
            "SELECT workspace FROM projects WHERE id = 'p1'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert!(workspace.is_none(), "old projects keep workspace=NULL");

    // Second run is a no-op, not a duplicate ALTER TABLE.
    let again = env.json(&["project", "list", "--json"]);
    assert_eq!(again["ok"], true);
    let version: String = env
        .conn()
        .query_row(
            "SELECT value FROM meta WHERE key = 'schema_version'",
            [],
            |row| row.get(0),
        )
        .unwrap();
    assert_eq!(version, "3");
}

#[test]
fn project_workspace_add_update_views_and_validation() {
    let env = Env::new();
    env.run(&["init"]);

    let ws1 = env.dir.path().join("repo one");
    fs::create_dir_all(&ws1).unwrap();
    let ws1_canon = fs::canonicalize(&ws1).unwrap().display().to_string();
    let added = env.run(&[
        "project",
        "add",
        "--id",
        "p1",
        "--name",
        "P1",
        "--goal",
        "g",
        "--workspace",
        ws1.to_str().unwrap(),
    ]);
    assert!(
        added.status.success(),
        "project add --workspace failed: {}",
        String::from_utf8_lossy(&added.stderr)
    );

    let show = env.json(&["project", "show", "p1", "--json"]);
    assert_eq!(show["project"]["workspace"], ws1_canon);
    let list = env.json(&["project", "list", "--json"]);
    assert_eq!(project_entry(&list, "p1")["workspace"], ws1_canon);
    let today = env.json(&["today", "--json"]);
    assert_eq!(project_entry(&today, "p1")["workspace"], ws1_canon);

    // Project JSON accepts workspace too.
    let ws2 = env.dir.path().join("repo-two");
    fs::create_dir_all(&ws2).unwrap();
    let ws2_canon = fs::canonicalize(&ws2).unwrap().display().to_string();
    env.add_project_with_file("p2", &json!({"workspace": ws2.to_str().unwrap()}));
    let show = env.json(&["project", "show", "p2", "--json"]);
    assert_eq!(show["project"]["workspace"], ws2_canon);

    // Relative, missing, and file paths are rejected and never created.
    let relative = env.fail(&[
        "project",
        "add",
        "--id",
        "p3",
        "--name",
        "P3",
        "--goal",
        "g",
        "--workspace",
        "relative/dir",
    ]);
    assert!(
        String::from_utf8_lossy(&relative.stderr).contains("absolute"),
        "relative workspace must be rejected"
    );
    let missing = env.dir.path().join("missing-workspace");
    let rejected = env.fail(&[
        "project",
        "add",
        "--id",
        "p3",
        "--name",
        "P3",
        "--goal",
        "g",
        "--workspace",
        missing.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("does not exist"));
    assert!(!missing.exists(), "workspace must not be created");
    let file = env.dir.path().join("not-a-dir");
    fs::write(&file, "x").unwrap();
    let rejected = env.fail(&[
        "project",
        "add",
        "--id",
        "p3",
        "--name",
        "P3",
        "--goal",
        "g",
        "--workspace",
        file.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("not a directory"));
    assert!(env.fail(&["project", "show", "p3"]).status.code() == Some(1));

    // Update: set, keep when omitted, clear with "", clear with JSON null.
    let ws3 = env.dir.path().join("repo-three");
    fs::create_dir_all(&ws3).unwrap();
    let ws3_canon = fs::canonicalize(&ws3).unwrap().display().to_string();
    let updated = env.json(&[
        "project",
        "update",
        "p1",
        "--workspace",
        ws3.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(updated["project"]["workspace"], ws3_canon);
    let renamed = env.json(&["project", "update", "p1", "--name", "Renamed", "--json"]);
    assert_eq!(renamed["project"]["workspace"], ws3_canon);
    let cleared = env.json(&["project", "update", "p1", "--workspace", "", "--json"]);
    assert_eq!(cleared["project"]["workspace"], Value::Null);

    let file_ws = env.write_payload(&json!({"workspace": ws1.to_str().unwrap()}));
    let from_file = env.json(&[
        "project",
        "update",
        "p1",
        "--file",
        file_ws.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(from_file["project"]["workspace"], ws1_canon);
    let file_null = env.write_payload(&json!({"workspace": null}));
    let cleared = env.json(&[
        "project",
        "update",
        "p1",
        "--file",
        file_null.to_str().unwrap(),
        "--json",
    ]);
    assert_eq!(cleared["project"]["workspace"], Value::Null);

    // A rejected update leaves the stored workspace untouched.
    env.json(&[
        "project",
        "update",
        "p1",
        "--workspace",
        ws3.to_str().unwrap(),
        "--json",
    ]);
    let rejected = env.fail(&[
        "project",
        "update",
        "p1",
        "--workspace",
        missing.to_str().unwrap(),
    ]);
    assert!(String::from_utf8_lossy(&rejected.stderr).contains("does not exist"));
    let show = env.json(&["project", "show", "p1", "--json"]);
    assert_eq!(show["project"]["workspace"], ws3_canon);
}

#[test]
fn open_prints_quoted_command_and_rejects_missing_workspace() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");

    let missing = env.fail(&["open", "p1", "--json"]);
    let text = String::from_utf8_lossy(&missing.stdout);
    assert!(text.contains("has no workspace"), "got {text}");
    assert!(text.contains("cs project update p1 --workspace"));
    assert!(
        env.fail(&["open", "nope", "--json"])
            .stdout
            .windows(9)
            .any(|window| window == b"not found")
    );

    // A workspace containing a single quote must be shell-escaped.
    let ws = env.dir.path().join("it's repo");
    fs::create_dir_all(&ws).unwrap();
    let ws_canon = fs::canonicalize(&ws).unwrap().display().to_string();
    env.json(&[
        "project",
        "update",
        "p1",
        "--workspace",
        ws.to_str().unwrap(),
        "--json",
    ]);

    let view = env.json(&["open", "p1", "--json"]);
    assert_eq!(view["ok"], true);
    assert_eq!(view["project_id"], "p1");
    assert_eq!(view["workspace"], ws_canon);
    assert_eq!(view["executed"], false);
    let quoted = format!("'{}'", ws_canon.replace('\'', "'\\''"));
    let expected = format!("cd {quoted} && dsh web");
    assert_eq!(view["command"], expected);

    let raw = env.run(&["open", "p1"]);
    assert!(raw.status.success());
    assert_eq!(String::from_utf8_lossy(&raw.stdout).trim(), expected);
}

#[test]
fn open_exec_spawns_dsh_in_workspace_and_returns_immediately() {
    use std::os::unix::fs::PermissionsExt;

    let env = Env::new();
    env.run(&["init"]);
    let ws = env.dir.path().join("spawn-ws");
    fs::create_dir_all(&ws).unwrap();
    let ws_canon = fs::canonicalize(&ws).unwrap().display().to_string();
    env.add_project("p1");
    env.json(&[
        "project",
        "update",
        "p1",
        "--workspace",
        ws.to_str().unwrap(),
        "--json",
    ]);

    let out = env.dir.path().join("dsh-out.txt");
    let stub = env.dir.path().join("dsh-stub");
    fs::write(
        &stub,
        "#!/bin/sh\npwd > \"$CS_DSH_OUT\"\nprintf '%s\\n' \"$@\" >> \"$CS_DSH_OUT\"\nsleep 2\n",
    )
    .unwrap();
    let mut permissions = fs::metadata(&stub).unwrap().permissions();
    permissions.set_mode(0o755);
    fs::set_permissions(&stub, permissions).unwrap();

    // The stub sleeps for two seconds; the command must still return at once.
    let started = Instant::now();
    let view = env.json_with_env(
        &["open", "p1", "--exec", "--json"],
        &[
            ("CS_DSH_BIN", stub.to_str().unwrap()),
            ("CS_DSH_OUT", out.to_str().unwrap()),
        ],
    );
    assert!(
        started.elapsed() < Duration::from_secs(1),
        "open --exec must not wait for the child"
    );
    assert_eq!(view["ok"], true);
    assert_eq!(view["executed"], true);
    assert!(view["pid"].as_u64().unwrap() > 0);

    let deadline = Instant::now() + Duration::from_secs(10);
    let lines = loop {
        if let Ok(raw) = fs::read_to_string(&out) {
            let lines: Vec<String> = raw.lines().map(str::to_string).collect();
            if lines.len() >= 2 {
                break lines;
            }
        }
        assert!(
            Instant::now() < deadline,
            "stub dsh did not report cwd/args"
        );
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(lines[0], ws_canon, "dsh must run inside the workspace");
    assert_eq!(lines[1], "web");

    let missing = env.run_with_env(
        &["open", "p1", "--exec"],
        &[("CS_DSH_BIN", "/nonexistent/cs-dsh-missing")],
    );
    assert!(!missing.status.success());
    let text = String::from_utf8_lossy(&missing.stderr);
    assert!(
        text.contains("CS_DSH_BIN") || text.contains("dsh"),
        "missing executable must explain the seam: {text}"
    );
}

#[test]
fn backlog_lists_open_deferred_history_filters_and_is_read_only() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.add_project("p2");
    let ws = env.dir.path().join("p1-ws");
    fs::create_dir_all(&ws).unwrap();
    let ws_canon = fs::canonicalize(&ws).unwrap().display().to_string();
    env.json(&[
        "project",
        "update",
        "p1",
        "--workspace",
        ws.to_str().unwrap(),
        "--json",
    ]);

    env.report_ok(&report_payload(
        "p1",
        vec![
            card("D-LOW", "P2", None),
            card("D-HIGH", "P1", Some("2030-03-01T09:00:00+08:00")),
            card("D-DEF", "P1", Some("2030-06-01T09:00:00+08:00")),
        ],
    ));
    env.report_ok(&report_payload("p1", vec![card("D-DONE", "P2", None)]));
    env.report_ok(&report_payload(
        "p2",
        vec![card("D-OTHER", "P0", Some("2030-02-01T09:00:00+08:00"))],
    ));

    env.json(&["decide", "D-DONE", "a", "--json"]);
    env.json(&[
        "outcome",
        "D-DONE",
        "--status",
        "success",
        "--evidence",
        "CI green",
        "--task",
        "T-123",
        "--pr",
        "https://example.test/pr/9",
        "--commit",
        "abc123",
        "--link",
        "https://example.test/log",
        "--json",
    ]);
    env.json(&[
        "defer",
        "D-DEF",
        "--until",
        "2030-06-01T09:00:00+08:00",
        "--reason",
        "later",
        "--json",
    ]);
    // Planning writes batches/attention; measure read-only behaviour afterwards.
    env.json(&["today", "--json"]);

    let backlog = env.json(&["backlog", "--json"]);
    assert_eq!(backlog["ok"], true);
    assert_eq!(
        backlog["open"].as_array().unwrap().len(),
        4,
        "open + deferred must not be hidden by the current batch: {backlog}"
    );
    let open: Vec<&str> = backlog["open"]
        .as_array()
        .unwrap()
        .iter()
        .map(|decision| decision["id"].as_str().unwrap())
        .collect();
    assert_eq!(open, vec!["D-OTHER", "D-HIGH", "D-DEF", "D-LOW"]);
    assert_eq!(backlog["counts"]["open"], 3);
    assert_eq!(backlog["counts"]["deferred"], 1);
    assert_eq!(backlog["counts"]["history"], 1);
    assert_eq!(backlog["counts"]["returned_history"], 1);
    assert_eq!(
        decision_entry(backlog["open"].as_array().unwrap(), "D-DEF")["deadline"],
        "2030-06-01T09:00:00+08:00"
    );
    assert_eq!(
        decision_entry(backlog["open"].as_array().unwrap(), "D-DEF")["status"],
        "deferred"
    );
    let p1_high = decision_entry(backlog["open"].as_array().unwrap(), "D-HIGH");
    assert_eq!(p1_high["project_name"], "Test project");
    assert_eq!(p1_high["project_status"], "active");
    assert_eq!(p1_high["workspace"], ws_canon);
    assert_eq!(
        decision_entry(backlog["open"].as_array().unwrap(), "D-OTHER")["workspace"],
        Value::Null
    );

    let history = backlog["history"].as_array().unwrap();
    assert_eq!(history.len(), 1);
    let done = decision_entry(history, "D-DONE");
    assert_eq!(done["outcome"]["status"], "success");
    assert_eq!(done["outcome"]["artifacts"]["task"], "T-123");
    assert_eq!(
        done["outcome"]["artifacts"]["pr"],
        "https://example.test/pr/9"
    );
    assert_eq!(done["outcome"]["artifacts"]["commit"], "abc123");
    assert_eq!(
        done["outcome"]["artifacts"]["links"],
        json!(["https://example.test/log"])
    );

    env.json(&["decide", "D-HIGH", "a", "--json"]);
    env.json(&[
        "outcome",
        "D-HIGH",
        "--status",
        "partial",
        "--evidence",
        "half",
        "--json",
    ]);
    let limited = env.json(&["backlog", "--limit", "1", "--json"]);
    assert_eq!(limited["counts"]["history"], 2);
    assert_eq!(limited["counts"]["returned_history"], 1);
    assert_eq!(limited["history"].as_array().unwrap().len(), 1);
    assert_eq!(limited["history"][0]["id"], "D-HIGH");
    assert!(limited["history"][0]["outcome"]["artifacts"].is_object());

    let filtered = env.json(&["backlog", "--project", "p2", "--json"]);
    assert_eq!(filtered["open"].as_array().unwrap().len(), 1);
    assert_eq!(filtered["open"][0]["id"], "D-OTHER");
    assert_eq!(filtered["history"].as_array().unwrap().len(), 0);
    assert_eq!(filtered["counts"]["history"], 0);

    let missing = env.fail(&["backlog", "--project", "nope", "--json"]);
    assert!(String::from_utf8_lossy(&missing.stdout).contains("not found"));
    let zero = env.fail(&["backlog", "--limit", "0", "--json"]);
    assert!(String::from_utf8_lossy(&zero.stdout).contains("between 1 and 100"));
    let too_many = env.fail(&["backlog", "--limit", "101", "--json"]);
    assert!(String::from_utf8_lossy(&too_many.stdout).contains("between 1 and 100"));

    let before = table_counts(&env.db);
    let meta_before = meta_count(&env.db);
    let read = env.json(&["backlog", "--json"]);
    assert_eq!(read["ok"], true);
    assert_eq!(
        table_counts(&env.db),
        before,
        "backlog must not write batches, attention or events"
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "backlog must not write meta"
    );
}

#[test]
fn outcome_artifacts_round_trip_and_legacy_outcomes_still_read() {
    let env = Env::new();
    env.run(&["init"]);
    env.add_project("p1");
    env.report_ok(&report_payload("p1", vec![card("D-ART", "P2", None)]));
    env.json(&["decide", "D-ART", "a", "--json"]);

    let view = env.json(&[
        "outcome",
        "D-ART",
        "--status",
        "success",
        "--evidence",
        "CI green",
        "--correct",
        "yes",
        "--task",
        " T-7 ",
        "--pr",
        " https://example.test/pr/7 ",
        "--commit",
        "deadbeef",
        "--link",
        "https://example.test/a",
        "--link",
        " https://example.test/b ",
        "--json",
    ]);
    assert_eq!(view["outcome"]["artifacts"]["task"], "T-7");
    assert_eq!(
        view["outcome"]["artifacts"]["pr"],
        "https://example.test/pr/7"
    );
    assert_eq!(view["outcome"]["artifacts"]["commit"], "deadbeef");
    assert_eq!(
        view["outcome"]["artifacts"]["links"],
        json!(["https://example.test/a", "https://example.test/b"])
    );

    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    let art = decision_entry(decisions["decisions"].as_array().unwrap(), "D-ART");
    assert_eq!(art["outcome"]["artifacts"]["task"], "T-7");

    // More than 20 links is rejected before writing, leaving the outcome intact.
    let mut args: Vec<String> = vec![
        "outcome".into(),
        "D-ART".into(),
        "--status".into(),
        "failure".into(),
        "--evidence".into(),
        "too many".into(),
    ];
    for index in 0..21 {
        args.push("--link".into());
        args.push(format!("https://example.test/{index}"));
    }
    args.push("--json".into());
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let rejected = env.fail(&refs);
    assert!(String::from_utf8_lossy(&rejected.stdout).contains("at most 20"));
    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    let art = decision_entry(decisions["decisions"].as_array().unwrap(), "D-ART");
    assert_eq!(art["outcome"]["status"], "success");
    assert_eq!(art["outcome"]["artifacts"]["task"], "T-7");

    // New writes always carry an artifacts object, even with no flags.
    let view = env.json(&[
        "outcome",
        "D-ART",
        "--status",
        "success",
        "--evidence",
        "no artefacts",
        "--json",
    ]);
    assert_eq!(view["outcome"]["artifacts"]["task"], Value::Null);
    assert_eq!(view["outcome"]["artifacts"]["pr"], Value::Null);
    assert_eq!(view["outcome"]["artifacts"]["commit"], Value::Null);
    assert_eq!(view["outcome"]["artifacts"]["links"], json!([]));

    // Legacy rows written before M3 have no artifacts key; reading still works.
    env.conn()
        .execute(
            "UPDATE decisions SET outcome_json = ?2 WHERE id = 'D-ART'",
            rusqlite::params![
                "ignored",
                r#"{"status":"success","evidence":"legacy","recorded_at":"2026-12-13T10:00:00+08:00"}"#
            ],
        )
        .unwrap();
    let decisions = env.json(&["decisions", "--project", "p1", "--json"]);
    let art = decision_entry(decisions["decisions"].as_array().unwrap(), "D-ART");
    assert_eq!(art["outcome"]["status"], "success");
    assert_eq!(art["outcome"]["evidence"], "legacy");
    assert!(art["outcome"].get("artifacts").is_none() || art["outcome"]["artifacts"].is_null());
    let backlog = env.json(&["backlog", "--json"]);
    assert_eq!(backlog["history"][0]["outcome"]["evidence"], "legacy");
}

#[test]
fn serve_backlog_endpoint_matches_cli_and_is_read_only() {
    let env = Env::new();
    env.init_demo();
    let serve = Serve::start(&env);
    let before = table_counts(&env.db);
    let meta_before = meta_count(&env.db);

    let response = serve.get("/api/backlog");
    assert_eq!(response.status, 200);
    let view = response.json();
    assert_eq!(view["ok"], true);
    assert!(view["open"].is_array());
    assert!(view["history"].is_array());
    assert!(view["counts"]["history"].as_i64().is_some());
    assert_eq!(
        table_counts(&env.db),
        before,
        "GET /api/backlog must not write batches, attention or events"
    );
    assert_eq!(
        meta_count(&env.db),
        meta_before,
        "GET /api/backlog must not write meta"
    );

    let cli = env.json(&["backlog", "--json"]);
    assert_eq!(view["counts"], cli["counts"]);
    assert_eq!(
        view["open"].as_array().unwrap().len(),
        cli["open"].as_array().unwrap().len()
    );

    let filtered = serve.get("/api/backlog?project=demo-b");
    assert_eq!(filtered.status, 200);
    let filtered = filtered.json();
    assert_eq!(filtered["ok"], true);
    assert!(
        filtered["open"]
            .as_array()
            .unwrap()
            .iter()
            .all(|decision| decision["project_id"] == "demo-b")
    );
    assert_eq!(filtered["history"].as_array().unwrap().len(), 0);

    let limited = serve.get("/api/backlog?limit=1");
    assert_eq!(limited.status, 200);
    assert!(
        limited.json()["counts"]["returned_history"]
            .as_i64()
            .unwrap()
            <= 1
    );

    for path in [
        "/api/backlog?project=missing",
        "/api/backlog?limit=0",
        "/api/backlog?limit=101",
        "/api/backlog?limit=abc",
    ] {
        let response = serve.get(path);
        assert_eq!(response.status, 400, "{path} must be rejected");
        assert_eq!(response.json()["ok"], false);
    }
}
