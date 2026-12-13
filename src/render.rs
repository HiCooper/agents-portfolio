use serde_json::Value;

fn text(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

/// Peek batches have no id; show a stable label instead of an empty slot.
fn batch_label(batch: &Value) -> String {
    match batch.get("id").and_then(Value::as_str) {
        Some(id) if !id.is_empty() => id.to_string(),
        _ => "peek".to_string(),
    }
}

fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
}

pub fn init(path: &str, demo_seeded: Option<usize>) -> String {
    match demo_seeded {
        Some(count) => format!("Initialized {path}\nSeeded {count} demo projects."),
        None => format!("Initialized {path}"),
    }
}

pub fn project_list(projects: &[Value]) -> String {
    if projects.is_empty() {
        return "No projects.".to_string();
    }
    let mut lines = vec![format!(
        "{:<14} {:<18} {:<8} {:<10} {:<8}",
        "ID", "NAME", "PHASE", "AUTONOMY", "STATUS"
    )];
    for project in projects {
        lines.push(format!(
            "{:<14} {:<18} {:<8} {:<10} {:<8}",
            text(project, "id"),
            text(project, "name"),
            text(project, "phase"),
            text(project, "autonomy"),
            text(project, "status"),
        ));
    }
    lines.join("\n")
}

pub fn project_detail(project: &Value) -> String {
    pretty(project)
}

pub fn report(accepted: &[String], updated: &[String], warnings: &[String]) -> String {
    let mut lines = vec![
        format!("accepted: {}", list_or_dash(accepted)),
        format!("updated: {}", list_or_dash(updated)),
    ];
    for warning in warnings {
        lines.push(format!("warning: {warning}"));
    }
    lines.join("\n")
}

pub fn decisions(project_id: &str, decisions: &[Value]) -> String {
    if decisions.is_empty() {
        return format!("No decisions for {project_id}.");
    }
    let mut lines = vec![format!("Decisions for {project_id}:")];
    for decision in decisions {
        let mut line = format!(
            "  {:<14} {:<8} {:<8} {}",
            text(decision, "id"),
            text(decision, "priority"),
            text(decision, "status"),
            text(decision, "title"),
        );
        if let Some(option) = decision
            .get("decided")
            .and_then(|value| value.get("option_id"))
            .and_then(Value::as_str)
        {
            line.push_str(&format!(" -> {option}"));
        }
        if let Some(until) = decision.get("deferred_until").and_then(Value::as_str) {
            line.push_str(&format!(" (deferred until {until})"));
        }
        lines.push(line);
    }
    lines.join("\n")
}

pub fn today(view: &Value) -> String {
    let date = text(view, "date");
    let attention = view.get("attention").cloned().unwrap_or(Value::Null);
    let queue_open: i64 = view
        .get("projects")
        .and_then(Value::as_array)
        .map(|projects| {
            projects
                .iter()
                .filter_map(|project| project.get("open_decisions").and_then(Value::as_i64))
                .sum()
        })
        .unwrap_or(0);
    let decided_today = attention
        .get("cards_used")
        .and_then(Value::as_i64)
        .unwrap_or(0);
    let mut lines = vec![
        format!("Portfolio {date}"),
        format!("queue: {queue_open} open · {decided_today} decided today"),
    ];
    lines.push("projects:".to_string());
    if let Some(projects) = view.get("projects").and_then(Value::as_array) {
        for project in projects {
            lines.push(format!(
                "  {:<10} {:<12} [{} {} {}] {}",
                text(project, "id"),
                text(project, "name"),
                text(project, "phase"),
                text(project, "autonomy"),
                text(project, "status"),
                text(project, "summary"),
            ));
            let goal = text(project, "goal");
            if !goal.is_empty() {
                lines.push(format!("  goal: {goal}"));
            }
            let work = text(project, "current_work");
            if !work.is_empty() {
                lines.push(format!("  work: {work}"));
            }
            let agent_count = project
                .get("agents")
                .and_then(Value::as_array)
                .map(Vec::len)
                .unwrap_or(0);
            if agent_count == 0 {
                lines.push("  agents: -".to_string());
            } else {
                let running = project
                    .get("agents_running")
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                lines.push(format!("  agents: {running} running / {agent_count} total"));
            }
        }
    }
    if let Some(batch) = view.get("next_batch").filter(|value| !value.is_null()) {
        lines.push(format!(
            "next batch {} ({})",
            batch_label(batch),
            batch
                .get("project_ids")
                .and_then(Value::as_array)
                .map(|ids| ids
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(","))
                .unwrap_or_default()
        ));
        if let Some(decisions) = batch.get("decisions").and_then(Value::as_array) {
            for decision in decisions {
                lines.push(format!(
                    "  {:<8} {:<14} {}",
                    text(decision, "priority"),
                    text(decision, "id"),
                    text(decision, "title"),
                ));
            }
        }
    } else {
        lines.push("quiet: No decisions; protect the time.".to_string());
    }
    if let Some(warnings) = view.get("warnings").and_then(Value::as_array) {
        for warning in warnings {
            if let Some(warning) = warning.as_str() {
                lines.push(format!("warning: {warning}"));
            }
        }
    }
    lines.join("\n")
}

pub fn due(view: &Value) -> String {
    let audit = if view
        .get("audit_due")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        "due"
    } else if view
        .get("audit_closed")
        .and_then(Value::as_bool)
        .unwrap_or(false)
    {
        "closed"
    } else {
        "none"
    };
    format!(
        "due {} · open {} · due {} (overdue {}) · P0 {} · audit {} · notify: {}",
        text(view, "date"),
        view.get("open_decisions")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        view.get("due_decisions")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        view.get("overdue").and_then(Value::as_i64).unwrap_or(0),
        view.get("p0").and_then(Value::as_i64).unwrap_or(0),
        audit,
        text(view, "reason"),
    )
}

fn percent(value: &Value) -> String {
    match value.as_f64() {
        Some(ratio) => format!("{:.1}%", ratio * 100.0),
        None => "-".to_string(),
    }
}

fn calibration_line(prefix: &str, stats: &Value) -> String {
    format!(
        "{prefix}: {} decided, {} with outcome, success {}, accuracy {}, override {}, rework {}",
        stats.get("decided").and_then(Value::as_i64).unwrap_or(0),
        stats
            .get("with_outcome")
            .and_then(Value::as_i64)
            .unwrap_or(0),
        stats.get("success").and_then(Value::as_i64).unwrap_or(0),
        percent(&stats.get("accuracy").cloned().unwrap_or(Value::Null)),
        percent(&stats.get("override_rate").cloned().unwrap_or(Value::Null)),
        percent(&stats.get("rework_rate").cloned().unwrap_or(Value::Null)),
    )
}

pub fn calibration(view: &Value) -> String {
    let mut lines = vec![calibration_line(
        "overall",
        view.get("overall").unwrap_or(&Value::Null),
    )];
    if let Some(classes) = view.get("classes").and_then(Value::as_array)
        && !classes.is_empty()
    {
        lines.push("classes:".to_string());
        for stats in classes {
            lines.push(format!(
                "  {}",
                calibration_line(text(stats, "class").as_str(), stats)
            ));
        }
    }
    if let Some(buckets) = view.get("confidence_buckets").and_then(Value::as_array) {
        lines.push("confidence buckets:".to_string());
        for stats in buckets {
            lines.push(format!(
                "  {}",
                calibration_line(text(stats, "bucket").as_str(), stats)
            ));
        }
    }
    lines.join("\n")
}

pub fn outcome(decision_id: &str, outcome: &Value) -> String {
    let mut line = format!(
        "Recorded outcome for {decision_id}: {}",
        text(outcome, "status")
    );
    let evidence = text(outcome, "evidence");
    if !evidence.is_empty() {
        line.push_str(&format!(" ({evidence})"));
    }
    match outcome.get("recommendation_correct") {
        Some(Value::Bool(true)) => line.push_str("; recommendation correct"),
        Some(Value::Bool(false)) => line.push_str("; recommendation incorrect"),
        _ => {}
    }
    if outcome.get("human_override").and_then(Value::as_bool) == Some(true) {
        line.push_str("; human overrode the recommendation");
    }
    line
}

pub fn next(view: &Value) -> String {
    if view.get("quiet").and_then(Value::as_bool).unwrap_or(false) {
        return text(view, "message");
    }
    match view.get("next_batch").filter(|value| !value.is_null()) {
        Some(batch) => {
            let mut lines = vec![format!(
                "Next batch {} ({})",
                batch_label(batch),
                batch
                    .get("project_ids")
                    .and_then(Value::as_array)
                    .map(|ids| ids
                        .iter()
                        .filter_map(Value::as_str)
                        .collect::<Vec<_>>()
                        .join(","))
                    .unwrap_or_default()
            )];
            if let Some(decisions) = batch.get("decisions").and_then(Value::as_array) {
                for decision in decisions {
                    lines.push(format!(
                        "  {:<8} {:<14} {}",
                        text(decision, "priority"),
                        text(decision, "id"),
                        text(decision, "title"),
                    ));
                }
            }
            lines.join("\n")
        }
        None => "No next batch.".to_string(),
    }
}

pub fn decide(decision_id: &str, option_id: &str, attention: Option<&Value>) -> String {
    let mut line = format!("Decided {decision_id} -> {option_id}");
    if let Some(attention) = attention {
        line.push_str(&format!(
            " (cards today: {})",
            attention
                .get("cards_used")
                .and_then(Value::as_i64)
                .unwrap_or(0)
        ));
    }
    line
}

pub fn defer(decision_id: &str, until: &str) -> String {
    format!("Deferred {decision_id} until {until}")
}

pub fn focus(until: Option<&str>) -> String {
    match until {
        Some(until) => format!("Focus until {until}"),
        None => "Focus off".to_string(),
    }
}

pub fn audit(view: &Value) -> String {
    if let Some(audit) = view.get("audit").filter(|value| !value.is_null()) {
        format!(
            "Audit {} closed for {}: {}",
            text(audit, "id"),
            text(audit, "date"),
            text(audit, "summary")
        )
    } else if view.get("closed").and_then(Value::as_bool).unwrap_or(false) {
        format!("Audit for {} is closed.", text(view, "date"))
    } else {
        format!(
            "Audit for {} is open (close it with `cs audit --close`).",
            text(view, "date")
        )
    }
}

pub fn doctor(errors: &[String], warnings: &[String]) -> String {
    let mut lines = Vec::new();
    for error in errors {
        lines.push(format!("error: {error}"));
    }
    for warning in warnings {
        lines.push(format!("warning: {warning}"));
    }
    if errors.is_empty() {
        lines.push(format!("doctor: ok ({} warning(s))", warnings.len()));
    } else {
        lines.push(format!(
            "doctor: {} error(s), {} warning(s)",
            errors.len(),
            warnings.len()
        ));
    }
    lines.join("\n")
}

pub fn export(path: Option<&str>, bytes: usize) -> String {
    match path {
        Some(path) => format!("Exported snapshot to {path} ({bytes} bytes)"),
        None => "Exported snapshot to stdout".to_string(),
    }
}

pub fn demo_reset(projects: i64, batches: i64, audits: i64) -> String {
    format!("Removed {projects} demo project(s), {batches} batch(es), {audits} audit(s).")
}

pub fn backlog(view: &Value) -> String {
    let counts = view.get("counts").cloned().unwrap_or(Value::Null);
    let count = |key: &str| counts.get(key).and_then(Value::as_i64).unwrap_or(0);
    let mut lines = vec![format!(
        "Backlog: {} open · {} deferred · {} history",
        count("open"),
        count("deferred"),
        count("history")
    )];
    if let Some(open) = view.get("open").and_then(Value::as_array) {
        lines.push("open:".to_string());
        if open.is_empty() {
            lines.push("  (none)".to_string());
        }
        for decision in open {
            lines.push(format!(
                "  {:<3} {:<14} {:<10} {:<9} {}",
                text(decision, "priority"),
                text(decision, "id"),
                text(decision, "project_id"),
                text(decision, "status"),
                text(decision, "title"),
            ));
        }
    }
    if let Some(history) = view.get("history").and_then(Value::as_array) {
        lines.push("history:".to_string());
        if history.is_empty() {
            lines.push("  (none)".to_string());
        }
        for decision in history {
            let outcome = decision
                .get("outcome")
                .and_then(|value| value.get("status"))
                .and_then(Value::as_str)
                .unwrap_or("-");
            lines.push(format!(
                "  {:<14} {:<10} {:<9} {:<8} {}",
                text(decision, "id"),
                text(decision, "project_id"),
                text(decision, "status"),
                outcome,
                text(decision, "title"),
            ));
        }
    }
    lines.join("\n")
}

fn list_or_dash(items: &[String]) -> String {
    if items.is_empty() {
        "-".to_string()
    } else {
        items.join(", ")
    }
}
