use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow, bail};
use axum::Router;
use axum::body::Bytes;
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use serde_json::{Value, json};

const HTML: &str = include_str!("../../assets/index.html");

#[derive(Clone)]
struct AppState {
    db: PathBuf,
    /// Current binary; subcommands are invoked with the same semantics as the CLI.
    bin: PathBuf,
    token: String,
    port: u16,
    html: Arc<String>,
}

pub fn run(path: &Path, port: u16, open: bool) -> Result<i32> {
    if !path.exists() {
        bail!(
            "database not found at {}; run `cs init` first",
            path.display()
        );
    }
    let bin = std::env::current_exe().context("resolving the current cs executable")?;
    let token = random_token()?;
    let html = HTML.replace("__CSRF_TOKEN__", &token);

    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .context("building the cockpit runtime")?;

    runtime.block_on(async move {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", port))
            .await
            .with_context(|| format!("binding 127.0.0.1:{port}"))?;
        let bound_port = listener
            .local_addr()
            .context("reading the bound cockpit address")?
            .port();
        let url = format!("http://127.0.0.1:{bound_port}/");
        println!("cs serve listening on {url}");
        std::io::stdout().flush().ok();
        if open {
            // macOS: best effort; the URL is printed above either way.
            let _ = Command::new("open").arg(&url).spawn();
        }

        let state = AppState {
            db: path.to_path_buf(),
            bin,
            token,
            port: bound_port,
            html: Arc::new(html),
        };
        axum::serve(listener, router(state))
            .await
            .context("serving the cockpit")?;
        Ok(0)
    })
}

fn router(state: AppState) -> Router {
    Router::new()
        .route("/", get(index))
        .route("/api/today", get(api_today))
        .route("/api/due", get(api_due))
        .route("/api/calibration", get(api_calibration))
        .route("/api/backlog", get(api_backlog))
        .route("/api/audit", get(api_audit))
        .route("/api/doctor", get(api_doctor))
        .route("/api/decide", post(api_decide))
        .route("/api/defer", post(api_defer))
        .route("/api/audit/close", post(api_audit_close))
        .layer(DefaultBodyLimit::max(64 * 1024))
        .with_state(state)
}

async fn index(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, "text/html; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
            (
                header::CONTENT_SECURITY_POLICY,
                "default-src 'none'; style-src 'unsafe-inline'; script-src 'unsafe-inline'; connect-src 'self'; img-src 'self' data:; base-uri 'none'; form-action 'none'",
            ),
        ],
        state.html.as_str().to_string(),
    )
        .into_response()
}

async fn api_today(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    match call_cs(
        &state,
        &[
            "today".to_string(),
            "--peek".to_string(),
            "--json".to_string(),
        ],
    ) {
        Ok(value) => {
            if value.get("ok").and_then(Value::as_bool) == Some(true) {
                json_response(StatusCode::OK, value)
            } else {
                json_response(StatusCode::INTERNAL_SERVER_ERROR, value)
            }
        }
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

/// Reminder state for Warp/DSH badges. Equivalent to `cs due --json`, read-only.
async fn api_due(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    match call_cs(&state, &["due".to_string(), "--json".to_string()]) {
        Ok(value) => {
            if value.get("ok").and_then(Value::as_bool) == Some(true) {
                json_response(StatusCode::OK, value)
            } else {
                json_response(StatusCode::INTERNAL_SERVER_ERROR, value)
            }
        }
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

/// Calibration stats for the cockpit. Read-only, no CSRF required.
async fn api_calibration(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    let mut args = vec!["calibration".to_string(), "--json".to_string()];
    if let Some(project) = params
        .get("project")
        .filter(|value| !value.trim().is_empty())
    {
        args.push("--project".to_string());
        args.push(project.clone());
    }
    match call_cs(&state, &args) {
        Ok(value) => {
            if value.get("ok").and_then(Value::as_bool) == Some(true) {
                json_response(StatusCode::OK, value)
            } else {
                cli_error_response(&value)
            }
        }
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

/// Open/deferred decisions plus recent history. Same semantics as
/// `cs backlog --json`; read-only, no CSRF. Invalid project/limit → 400.
async fn api_backlog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    let mut args = vec!["backlog".to_string(), "--json".to_string()];
    if let Some(project) = params
        .get("project")
        .filter(|value| !value.trim().is_empty())
    {
        args.push("--project".to_string());
        args.push(project.clone());
    }
    if let Some(raw) = params.get("limit").filter(|value| !value.trim().is_empty()) {
        match raw.trim().parse::<i64>() {
            Ok(limit) if (1..=crate::commands::backlog::MAX_HISTORY_LIMIT).contains(&limit) => {
                args.push("--limit".to_string());
                args.push(limit.to_string());
            }
            _ => {
                return error_response(
                    StatusCode::BAD_REQUEST,
                    &format!(
                        "limit must be between 1 and {}",
                        crate::commands::backlog::MAX_HISTORY_LIMIT
                    ),
                );
            }
        }
    }
    match call_cs(&state, &args) {
        Ok(value) => {
            if value.get("ok").and_then(Value::as_bool) == Some(true) {
                json_response(StatusCode::OK, value)
            } else {
                cli_error_response(&value)
            }
        }
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

async fn api_audit(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    match call_cs(&state, &["audit".to_string(), "--json".to_string()]) {
        Ok(value) => json_response(StatusCode::OK, value),
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}
async fn api_doctor(State(state): State<AppState>, headers: HeaderMap) -> Response {
    if let Err(response) = guard(&headers, &state, false) {
        return response;
    }
    // `cs doctor --json` exits 2 when it finds errors; a parseable JSON payload
    // is still a successful API response so the page can render the errors.
    match call_cs(&state, &["doctor".to_string(), "--json".to_string()]) {
        Ok(value) => json_response(StatusCode::OK, value),
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

async fn api_decide(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    if let Err(response) = guard(&headers, &state, true) {
        return response;
    }
    let body = match parse_body(&body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(id) = non_empty_str(&body, "id") else {
        return error_response(StatusCode::BAD_REQUEST, "id is required");
    };
    let Some(option_id) = non_empty_str(&body, "option_id") else {
        return error_response(StatusCode::BAD_REQUEST, "option_id is required");
    };
    let note = body.get("note").and_then(Value::as_str);
    let confirm_r3 = body.get("confirm_r3").and_then(Value::as_bool) == Some(true);

    let today = match peek_today(&state) {
        Ok(today) => today,
        Err(response) => return response,
    };
    let Some(decision) = find_decision(&today, id) else {
        return error_response(StatusCode::NOT_FOUND, &format!("decision not found: {id}"));
    };
    let risk_class = decision
        .get("risk_class")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if risk_class == "R3" && !confirm_r3 {
        return error_response(StatusCode::BAD_REQUEST, "R3 requires explicit confirmation");
    }

    // Planning is written by `cs next`, exactly like the CLI flow; the API never
    // decides on its own, it only records the human click it received.
    let _ = call_cs(&state, &["next".to_string(), "--json".to_string()]);

    let mut args = vec![
        "decide".to_string(),
        id.to_string(),
        option_id.to_string(),
        "--json".to_string(),
    ];
    if let Some(note) = note.filter(|note| !note.trim().is_empty()) {
        args.push("--note".to_string());
        args.push(note.to_string());
    }
    let decided = match call_cs(&state, &args) {
        Ok(value) => value,
        Err(error) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    };
    if decided.get("ok").and_then(Value::as_bool) != Some(true) {
        return cli_error_response(&decided);
    }

    let today = peek_today(&state).unwrap_or_else(|response| {
        // The decision is already committed; returning the raw error would hide
        // that fact. Report the success with the CLI payload instead.
        let _ = response;
        json!({"ok": false, "error": "decision recorded but today refresh failed"})
    });
    json_response(
        StatusCode::OK,
        json!({
            "ok": true,
            "decision": decided.get("decision").cloned().unwrap_or(Value::Null),
            "today": today
        }),
    )
}

async fn api_defer(State(state): State<AppState>, headers: HeaderMap, body: Bytes) -> Response {
    if let Err(response) = guard(&headers, &state, true) {
        return response;
    }
    let body = match parse_body(&body) {
        Ok(body) => body,
        Err(response) => return response,
    };
    let Some(id) = non_empty_str(&body, "id") else {
        return error_response(StatusCode::BAD_REQUEST, "id is required");
    };
    let Some(until) = non_empty_str(&body, "until") else {
        return error_response(StatusCode::BAD_REQUEST, "until is required");
    };
    let reason = body.get("reason").and_then(Value::as_str);

    let today = match peek_today(&state) {
        Ok(today) => today,
        Err(response) => return response,
    };
    if find_decision(&today, id).is_none() {
        return error_response(StatusCode::NOT_FOUND, &format!("decision not found: {id}"));
    }

    let _ = call_cs(&state, &["next".to_string(), "--json".to_string()]);

    let mut args = vec![
        "defer".to_string(),
        id.to_string(),
        "--until".to_string(),
        until.to_string(),
        "--json".to_string(),
    ];
    if let Some(reason) = reason.filter(|reason| !reason.trim().is_empty()) {
        args.push("--reason".to_string());
        args.push(reason.to_string());
    }
    let deferred = match call_cs(&state, &args) {
        Ok(value) => value,
        Err(error) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    };
    if deferred.get("ok").and_then(Value::as_bool) != Some(true) {
        return cli_error_response(&deferred);
    }

    let today = peek_today(&state).unwrap_or(Value::Null);
    json_response(StatusCode::OK, json!({"ok": true, "today": today}))
}

async fn api_audit_close(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    if let Err(response) = guard(&headers, &state, true) {
        return response;
    }
    let body = if body.is_empty() {
        json!({})
    } else {
        match parse_body(&body) {
            Ok(body) => body,
            Err(response) => return response,
        }
    };
    let note = body
        .get("note")
        .and_then(Value::as_str)
        .filter(|note| !note.trim().is_empty());

    let mut args = vec![
        "audit".to_string(),
        "--close".to_string(),
        "--json".to_string(),
    ];
    if let Some(note) = note {
        args.push("--note".to_string());
        args.push(note.to_string());
    }
    match call_cs(&state, &args) {
        Ok(value) => {
            if value.get("ok").and_then(Value::as_bool) == Some(true) {
                json_response(StatusCode::OK, value)
            } else {
                let message = value
                    .get("error")
                    .and_then(Value::as_str)
                    .unwrap_or("audit close failed");
                let status = if message.contains("already closed") {
                    StatusCode::CONFLICT
                } else {
                    StatusCode::BAD_REQUEST
                };
                error_response(status, message)
            }
        }
        Err(error) => error_response(StatusCode::INTERNAL_SERVER_ERROR, &error),
    }
}

/// Host allow-list plus, for write endpoints, the CSRF token emitted in the page.
fn guard(headers: &HeaderMap, state: &AppState, require_csrf: bool) -> Result<(), Response> {
    if !host_allowed(headers, state.port) {
        return Err(error_response(StatusCode::FORBIDDEN, "invalid Host header"));
    }
    if require_csrf && !csrf_allowed(headers, &state.token) {
        return Err(error_response(
            StatusCode::FORBIDDEN,
            "invalid or missing CSRF token",
        ));
    }
    Ok(())
}

fn host_allowed(headers: &HeaderMap, port: u16) -> bool {
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let host = host.trim();
    host.eq_ignore_ascii_case(&format!("127.0.0.1:{port}"))
        || host.eq_ignore_ascii_case(&format!("localhost:{port}"))
}

fn csrf_allowed(headers: &HeaderMap, token: &str) -> bool {
    headers
        .get("x-csrf-token")
        .and_then(|value| value.to_str().ok())
        .map(|value| value == token)
        .unwrap_or(false)
}

fn non_empty_str<'a>(body: &'a Value, key: &str) -> Option<&'a str> {
    body.get(key)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

fn find_decision(today: &Value, id: &str) -> Option<Value> {
    today
        .pointer("/next_batch/decisions")?
        .as_array()?
        .iter()
        .find(|decision| decision.get("id").and_then(Value::as_str) == Some(id))
        .cloned()
}

fn peek_today(state: &AppState) -> Result<Value, Response> {
    match call_cs(
        state,
        &[
            "today".to_string(),
            "--peek".to_string(),
            "--json".to_string(),
        ],
    ) {
        Ok(value) if value.get("ok").and_then(Value::as_bool) == Some(true) => Ok(value),
        Ok(value) => Err(cli_error_response(&value)),
        Err(error) => Err(error_response(StatusCode::INTERNAL_SERVER_ERROR, &error)),
    }
}

fn parse_body(body: &Bytes) -> Result<Value, Response> {
    serde_json::from_slice(body)
        .map_err(|_| error_response(StatusCode::BAD_REQUEST, "invalid JSON body"))
}

fn cli_error_response(value: &Value) -> Response {
    let message = value
        .get("error")
        .and_then(Value::as_str)
        .unwrap_or("command failed");
    error_response(StatusCode::BAD_REQUEST, message)
}

fn json_response(status: StatusCode, value: Value) -> Response {
    let body = serde_json::to_vec(&value)
        .unwrap_or_else(|_| br#"{"ok":false,"error":"failed to encode response"}"#.to_vec());
    (
        status,
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
            (header::X_CONTENT_TYPE_OPTIONS, "nosniff"),
        ],
        body,
    )
        .into_response()
}

fn error_response(status: StatusCode, message: &str) -> Response {
    json_response(status, json!({"ok": false, "error": message}))
}

/// Run a subcommand of the current binary against the same database.
fn call_cs(state: &AppState, args: &[String]) -> Result<Value, String> {
    let output = Command::new(&state.bin)
        .arg("--db")
        .arg(&state.db)
        .args(args)
        .env_remove("PORTFOLIO_DB")
        .output()
        .map_err(|error| format!("failed to run cs: {error}"))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    let trimmed = stdout.trim();
    if let Ok(value) = serde_json::from_str::<Value>(trimmed) {
        return Ok(value);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let command = args.first().map(String::as_str).unwrap_or("cs");
    Err(format!("cs {command} failed: {}", stderr.trim()))
}

fn random_token() -> Result<String> {
    let mut bytes = [0_u8; 32];
    getrandom::fill(&mut bytes).map_err(|error| anyhow!("generating CSRF token: {error}"))?;
    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}
