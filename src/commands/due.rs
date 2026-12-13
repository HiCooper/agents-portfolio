use anyhow::Result;
use chrono::{DateTime, FixedOffset, NaiveTime};
use rusqlite::{Connection, params};
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::{emit_json, next};
use crate::db;
use crate::render;

/// Where `now` sits relative to the configured touchpoints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowSlot {
    /// Most recent touchpoint that has already passed (None before the first).
    pub window: Option<String>,
    /// `before` | `decision` | `audit` | `after`
    pub kind: &'static str,
    pub next_window: String,
    pub next_window_date: String,
}

pub fn run(cli: &Cli, conn: &Connection) -> Result<i32> {
    let view = compute(conn, db::now())?;
    if cli.json {
        emit_json(&view);
    } else {
        println!("{}", render::due(&view));
    }
    Ok(0)
}

/// Pure window classification. `audit_closed` only changes the label after the
/// audit touchpoint: an open audit is `audit`, a closed one is `after`.
pub fn window_slot(
    now: DateTime<FixedOffset>,
    window_times: &[String],
    decision_windows: usize,
    audit_closed: bool,
) -> WindowSlot {
    let parsed: Vec<(String, NaiveTime)> = window_times
        .iter()
        .filter_map(|raw| {
            NaiveTime::parse_from_str(raw.trim(), "%H:%M")
                .ok()
                .map(|time| (raw.trim().to_string(), time))
        })
        .collect();
    let today = now.date_naive();
    let tomorrow = today.succ_opt().unwrap_or(today);
    if parsed.is_empty() {
        return WindowSlot {
            window: None,
            kind: "before",
            next_window: String::new(),
            next_window_date: today.to_string(),
        };
    }

    let mut passed = None;
    for (index, (_, time)) in parsed.iter().enumerate() {
        if now.time() >= *time {
            passed = Some(index);
        } else {
            break;
        }
    }

    let (next_window, next_date) = match passed {
        Some(index) if index + 1 < parsed.len() => (parsed[index + 1].0.clone(), today.to_string()),
        Some(_) => (parsed[0].0.clone(), tomorrow.to_string()),
        None => (parsed[0].0.clone(), today.to_string()),
    };

    let audit_index = (decision_windows < parsed.len()).then_some(decision_windows);
    match passed {
        None => WindowSlot {
            window: None,
            kind: "before",
            next_window,
            next_window_date: next_date,
        },
        Some(index) => {
            let is_audit = audit_index.is_some_and(|audit| index >= audit);
            let kind = if !is_audit {
                "decision"
            } else if audit_closed {
                "after"
            } else {
                "audit"
            };
            WindowSlot {
                window: Some(parsed[index].0.clone()),
                kind,
                next_window,
                next_window_date: next_date,
            }
        }
    }
}

/// One open decision on an active project, reduced to the fields due cares about.
struct OpenDecision {
    id: String,
    p0: bool,
    /// Parsed deadline. Unparseable deadlines are ignored for due math.
    deadline: Option<DateTime<FixedOffset>>,
    created_at: Option<DateTime<FixedOffset>>,
}

/// Read-only due view. Never writes batches, attention, events or meta.
///
/// Reminders are decision-driven: overdue, due within `due_lead_hours`, P0 or an
/// open audit. Fixed windows are still reported for compatibility but no longer
/// gate notifications.
pub fn compute(conn: &Connection, now: DateTime<FixedOffset>) -> Result<Value> {
    let config = db::config(conn)?;
    let date = now.date_naive().to_string();
    let window_times = db::config_strings(&config, "window_times");
    let decision_windows = db::config_i64(&config, "decision_windows", 4).max(1) as usize;
    let lead_hours = db::config_i64(&config, "due_lead_hours", 4).clamp(0, 72);

    let audit_closed = audit_exists(conn, &date)?;
    let slot = window_slot(now, &window_times, decision_windows, audit_closed);

    // Peek planning keeps this command strictly read-only.
    let batch = next::today_batch(conn, &config, now, true)?;
    let pending_batch = batch
        .as_ref()
        .and_then(|batch| batch.get("decisions"))
        .and_then(Value::as_array)
        .map(Vec::len)
        .unwrap_or(0) as i64;

    let decisions = load_open_decisions(conn)?;
    let cutoff = now + chrono::Duration::hours(lead_hours);
    let mut due_decision_ids = Vec::new();
    let mut overdue_ids = Vec::new();
    let mut p0_ids = Vec::new();
    let mut oldest_open_age_hours = 0_i64;
    for decision in &decisions {
        if decision.p0 {
            p0_ids.push(decision.id.clone());
        }
        if let Some(deadline) = decision.deadline {
            if deadline <= cutoff {
                due_decision_ids.push(decision.id.clone());
            }
            if deadline < now {
                overdue_ids.push(decision.id.clone());
            }
        }
        if let Some(created_at) = decision.created_at {
            let age = now.signed_duration_since(created_at).num_hours().max(0);
            oldest_open_age_hours = oldest_open_age_hours.max(age);
        }
    }
    due_decision_ids.sort();
    overdue_ids.sort();
    p0_ids.sort();

    let open_decisions = decisions.len() as i64;
    let p0 = p0_ids.len() as i64;
    let due_decisions = due_decision_ids.len() as i64;
    let overdue = overdue_ids.len() as i64;
    let audit_due = audit_window_passed(now, &window_times, decision_windows) && !audit_closed;
    let should_notify = audit_due || p0 > 0 || due_decisions > 0;

    let (notify_kind, reason) = if audit_due {
        ("audit", "今日审计待关闭".to_string())
    } else if p0 > 0 {
        ("p0", format!("有 {p0} 个 P0 待决策"))
    } else if overdue > 0 {
        let due_soon = due_decisions - overdue;
        let reason = if due_soon > 0 {
            format!("有 {overdue} 个逾期、{due_soon} 个 {lead_hours} 小时内到期")
        } else {
            format!("有 {overdue} 个逾期")
        };
        ("overdue", reason)
    } else if due_decisions > 0 {
        (
            "due",
            format!("有 {due_decisions} 个 {lead_hours} 小时内到期"),
        )
    } else {
        ("", "当前无需提醒".to_string())
    };

    let token = if notify_kind.is_empty() {
        "quiet"
    } else {
        notify_kind
    };
    let notify_key = format!(
        "{date}:{token}:{:08x}",
        notify_hash(token, audit_due, &due_decision_ids, &p0_ids)
    );

    Ok(json!({
        "ok": true,
        "now": db::iso(now),
        "date": date,
        "lead_hours": lead_hours,
        "window": slot.window,
        "window_kind": slot.kind,
        "next_window": slot.next_window,
        "next_window_date": slot.next_window_date,
        "pending_batch": pending_batch,
        "open_decisions": open_decisions,
        "due_decisions": due_decisions,
        "overdue": overdue,
        "p0": p0,
        "due_decision_ids": due_decision_ids,
        "overdue_ids": overdue_ids,
        "p0_ids": p0_ids,
        "oldest_open_age_hours": oldest_open_age_hours,
        "audit_due": audit_due,
        "audit_closed": audit_closed,
        "should_notify": should_notify,
        "notify_key": notify_key,
        "notify_kind": notify_kind,
        "reason": reason,
    }))
}

/// Stable FNV-1a over the sorted due/P0 IDs, the audit flag and the kind. Any
/// change in the notifying set produces a new key; an unchanged set is deduped.
fn notify_hash(kind: &str, audit_due: bool, due_ids: &[String], p0_ids: &[String]) -> u32 {
    let mut items: Vec<&str> = due_ids.iter().map(String::as_str).collect();
    items.extend(p0_ids.iter().map(String::as_str));
    items.sort_unstable();
    items.dedup();

    let mut hash = 2_166_136_261_u32;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u32::from(*byte);
            hash = hash.wrapping_mul(16_777_619);
        }
    };
    feed(kind.as_bytes());
    feed(&[u8::from(audit_due)]);
    for item in items {
        feed(item.as_bytes());
        feed(b"\0");
    }
    hash
}

fn load_open_decisions(conn: &Connection) -> Result<Vec<OpenDecision>> {
    let mut stmt = conn.prepare(
        "SELECT d.id, d.priority, d.deadline, d.created_at FROM decisions d
         JOIN projects p ON p.id = d.project_id
         WHERE p.status = 'active' AND d.status = 'open'
         ORDER BY d.id",
    )?;
    let rows = stmt
        .query_map([], |row| {
            let id: String = row.get(0)?;
            let priority: String = row.get(1)?;
            let deadline: Option<String> = row.get(2)?;
            let created_at: Option<String> = row.get(3)?;
            Ok(OpenDecision {
                id,
                p0: priority == "P0",
                deadline: deadline.and_then(|raw| db::parse_iso(&raw).ok()),
                created_at: created_at.and_then(|raw| db::parse_iso(&raw).ok()),
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(rows)
}

fn audit_exists(conn: &Connection, date: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audits WHERE date = ?1",
        params![date],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

/// The audit window is the first touchpoint after the decision windows.
fn audit_window_passed(
    now: DateTime<FixedOffset>,
    window_times: &[String],
    decision_windows: usize,
) -> bool {
    window_times
        .get(decision_windows)
        .and_then(|raw| NaiveTime::parse_from_str(raw.trim(), "%H:%M").ok())
        .map(|time| now.time() >= time)
        .unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    fn at(hour: u32, minute: u32) -> DateTime<FixedOffset> {
        FixedOffset::east_opt(8 * 3600)
            .unwrap()
            .with_ymd_and_hms(2026, 12, 13, hour, minute, 0)
            .unwrap()
    }

    fn times() -> Vec<String> {
        ["09:30", "11:30", "14:00", "16:00", "17:30"]
            .iter()
            .map(|value| value.to_string())
            .collect()
    }

    #[test]
    fn before_first_window_points_at_first_slot() {
        let slot = window_slot(at(8, 0), &times(), 4, false);
        assert_eq!(slot.kind, "before");
        assert_eq!(slot.window, None);
        assert_eq!(slot.next_window, "09:30");
        assert_eq!(slot.next_window_date, "2026-12-13");
    }

    #[test]
    fn decision_window_uses_the_last_passed_slot() {
        let slot = window_slot(at(11, 35), &times(), 4, false);
        assert_eq!(slot.kind, "decision");
        assert_eq!(slot.window.as_deref(), Some("11:30"));
        assert_eq!(slot.next_window, "14:00");
        assert_eq!(slot.next_window_date, "2026-12-13");
    }

    #[test]
    fn exact_window_boundary_counts_as_passed() {
        let slot = window_slot(at(9, 30), &times(), 4, false);
        assert_eq!(slot.kind, "decision");
        assert_eq!(slot.window.as_deref(), Some("09:30"));
        assert_eq!(slot.next_window, "11:30");
    }

    #[test]
    fn audit_window_is_open_until_it_is_closed() {
        let open = window_slot(at(17, 45), &times(), 4, false);
        assert_eq!(open.kind, "audit");
        assert_eq!(open.window.as_deref(), Some("17:30"));
        assert_eq!(open.next_window, "09:30");
        assert_eq!(open.next_window_date, "2026-12-14");

        let closed = window_slot(at(17, 45), &times(), 4, true);
        assert_eq!(closed.kind, "after");
        assert_eq!(closed.window.as_deref(), Some("17:30"));
        assert_eq!(closed.next_window_date, "2026-12-14");
    }

    #[test]
    fn after_last_window_rolls_to_tomorrow() {
        let slot = window_slot(at(23, 0), &times(), 4, false);
        assert_eq!(slot.kind, "audit");
        assert_eq!(slot.next_window, "09:30");
        assert_eq!(slot.next_window_date, "2026-12-14");
    }
}
