use std::env;
use std::process::Command;

use anyhow::{Result, anyhow};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::{due, emit_json};
use crate::db;

const TITLE: &str = "组合驾驶舱";
const COCKPIT_URL: &str = "http://127.0.0.1:8765/";

pub fn run(cli: &Cli, conn: &Connection, dry_run: bool, force: bool) -> Result<i32> {
    let due = due::compute(conn, db::now())?;
    let key = due
        .get("notify_key")
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string();

    if due.get("should_notify").and_then(Value::as_bool) != Some(true) {
        return emit(
            cli,
            json!({
                "ok": true,
                "sent": false,
                "skipped": true,
                "reason": "quiet",
                "notify_key": key
            }),
        );
    }

    // One notification per notify_key; `--force` re-sends the same window.
    let last = db::get_meta(conn, "notify.last_key")?;
    if !force && last.as_deref() == Some(key.as_str()) {
        return emit(
            cli,
            json!({
                "ok": true,
                "sent": false,
                "skipped": true,
                "reason": "duplicate",
                "notify_key": key
            }),
        );
    }

    let (title, body) = message(&due);
    if dry_run {
        return emit(
            cli,
            json!({
                "ok": true,
                "sent": false,
                "skipped": true,
                "dry_run": true,
                "reason": "dry-run",
                "notify_key": key,
                "title": title,
                "body": body
            }),
        );
    }

    match send(&title, &body) {
        SendOutcome::Sent => {
            // Only a delivered notification is recorded, so failures can retry.
            db::set_meta(conn, "notify.last_key", &key)?;
            emit(
                cli,
                json!({
                    "ok": true,
                    "sent": true,
                    "skipped": false,
                    "reason": "sent",
                    "notify_key": key,
                    "title": title,
                    "body": body
                }),
            )
        }
        SendOutcome::Unavailable(message) => emit(
            cli,
            json!({
                "ok": true,
                "sent": false,
                "skipped": true,
                "reason": "unavailable",
                "message": message,
                "notify_key": key
            }),
        ),
        SendOutcome::Failed(error) => Err(anyhow!("failed to send notification: {error}")),
    }
}

fn message(due: &Value) -> (String, String) {
    let key = due
        .get("notify_key")
        .and_then(Value::as_str)
        .unwrap_or_default();
    let pending = due
        .get("pending_batch")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let open = due
        .get("open_decisions")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let p0 = due.get("p0").and_then(Value::as_i64).unwrap_or(0);
    let body = if key.ends_with(":audit") {
        format!("今日审计待关闭；打开 {COCKPIT_URL} 处理")
    } else if key.ends_with(":decision") {
        format!("当前批 {pending} 张决策，共 {open} 个待决策；打开 {COCKPIT_URL}")
    } else {
        format!("有 {p0} 个 P0 待决策；打开 {COCKPIT_URL}")
    };
    (TITLE.to_string(), body)
}

enum SendOutcome {
    Sent,
    Unavailable(String),
    Failed(String),
}

fn send(title: &str, body: &str) -> SendOutcome {
    if !cfg!(target_os = "macos") {
        return SendOutcome::Unavailable(
            "当前系统不是 macOS，无法使用 osascript 发送通知；未发送".to_string(),
        );
    }
    // Test seam: point this at a stub executable to avoid real notifications.
    let binary = env::var("CS_NOTIFY_OSASCRIPT").unwrap_or_else(|_| "osascript".to_string());
    let script = format!(
        "display notification {} with title {} sound name \"Glass\"",
        apple_string(body),
        apple_string(title)
    );
    match Command::new(&binary).arg("-e").arg(script).output() {
        Ok(output) if output.status.success() => SendOutcome::Sent,
        Ok(output) => SendOutcome::Failed(format!(
            "{binary} exited {}: {}",
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => SendOutcome::Unavailable(
            format!("未找到 {binary}（需要 macOS osascript）；未发送"),
        ),
        Err(error) => SendOutcome::Failed(error.to_string()),
    }
}

fn apple_string(value: &str) -> String {
    let escaped = value
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', " ");
    format!("\"{escaped}\"")
}

fn emit(cli: &Cli, value: Value) -> Result<i32> {
    if cli.json {
        emit_json(&value);
    } else {
        println!("{}", human(&value));
    }
    Ok(0)
}

fn human(value: &Value) -> String {
    let key = value
        .get("notify_key")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match value.get("reason").and_then(Value::as_str).unwrap_or("") {
        "quiet" => "quiet: 当前无需提醒".to_string(),
        "duplicate" => format!("skipped: 本窗口已提醒 ({key})"),
        "dry-run" => format!(
            "dry-run: {}\n{}\nkey: {key}",
            text(value, "title"),
            text(value, "body")
        ),
        "unavailable" => format!("skipped: {}", text(value, "message")),
        "sent" => format!("sent: {}\n{}", text(value, "title"), text(value, "body")),
        other => other.to_string(),
    }
}

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}
