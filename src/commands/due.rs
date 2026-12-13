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
        Some(index) if index + 1 < parsed.len() => {
            (parsed[index + 1].0.clone(), today.to_string())
        }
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

/// Read-only due view. Never writes batches, attention, events or meta.
pub fn compute(conn: &Connection, now: DateTime<FixedOffset>) -> Result<Value> {
    let config = db::config(conn)?;
    let date = now.date_naive().to_string();
    let window_times = db::config_strings(&config, "window_times");
    let decision_windows = db::config_i64(&config, "decision_windows", 4).max(1) as usize;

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

    let open_decisions = count_open(conn, false)?;
    let p0 = count_open(conn, true)?;
    let audit_due = audit_window_passed(now, &window_times, decision_windows) && !audit_closed;

    let (notify_kind, reason) = if audit_due {
        ("audit", "今日审计待关闭".to_string())
    } else if pending_batch > 0 && slot.kind == "decision" {
        (
            "decision",
            format!("当前批有 {pending_batch} 张决策卡"),
        )
    } else if p0 > 0 {
        ("p0", format!("有 {p0} 个 P0 待决策"))
    } else if pending_batch > 0 && slot.kind == "before" {
        ("", "未到决策窗口".to_string())
    } else if slot.kind == "after" {
        ("", "今日已收尾".to_string())
    } else {
        ("", "当前无需提醒".to_string())
    };

    let window_label = slot
        .window
        .clone()
        .unwrap_or_else(|| slot.next_window.clone());
    let token = if notify_kind.is_empty() {
        "quiet"
    } else {
        notify_kind
    };
    let notify_key = format!("{date}:{window_label}:{token}");

    Ok(json!({
        "ok": true,
        "now": db::iso(now),
        "date": date,
        "window": slot.window,
        "window_kind": slot.kind,
        "next_window": slot.next_window,
        "next_window_date": slot.next_window_date,
        "pending_batch": pending_batch,
        "open_decisions": open_decisions,
        "p0": p0,
        "audit_due": audit_due,
        "audit_closed": audit_closed,
        "should_notify": !notify_kind.is_empty(),
        "notify_key": notify_key,
        "reason": reason,
    }))
}

fn audit_exists(conn: &Connection, date: &str) -> Result<bool> {
    let count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM audits WHERE date = ?1",
        params![date],
        |row| row.get(0),
    )?;
    Ok(count > 0)
}

fn count_open(conn: &Connection, p0_only: bool) -> Result<i64> {
    let sql = if p0_only {
        "SELECT COUNT(*) FROM decisions d
         JOIN projects p ON p.id = d.project_id
         WHERE p.status = 'active' AND d.status = 'open' AND d.priority = 'P0'"
    } else {
        "SELECT COUNT(*) FROM decisions d
         JOIN projects p ON p.id = d.project_id
         WHERE p.status = 'active' AND d.status = 'open'"
    };
    let count: i64 = conn.query_row(sql, [], |row| row.get(0))?;
    Ok(count)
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
