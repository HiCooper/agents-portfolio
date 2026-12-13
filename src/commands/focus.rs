use anyhow::{Result, bail};
use rusqlite::Connection;
use serde_json::{Value, json};

use crate::cli::Cli;
use crate::commands::emit_json;
use crate::db;
use crate::render;

pub fn run(cli: &Cli, conn: &Connection, duration: &str) -> Result<i32> {
    let value = duration.trim().to_ascii_lowercase();
    let focus_until = if value == "off" {
        String::new()
    } else {
        let minutes = parse_duration_minutes(&value)?;
        db::iso(db::now() + chrono::Duration::minutes(minutes))
    };
    db::set_meta(conn, "focus_until", &focus_until)?;
    db::log_event(
        conn,
        "focus",
        "portfolio",
        None,
        json!({"focus_until": focus_until, "duration": duration}),
    )?;

    if cli.json {
        emit_json(&json!({
            "ok": true,
            "focus_until": if focus_until.is_empty() { Value::Null } else { json!(focus_until) }
        }));
    } else {
        println!(
            "{}",
            render::focus(if focus_until.is_empty() {
                None
            } else {
                Some(&focus_until)
            })
        );
    }
    Ok(0)
}

pub fn parse_duration_minutes(value: &str) -> Result<i64> {
    let (number, unit) = value.split_at(value.len().saturating_sub(1));
    let parsed: i64 = number.parse().map_err(|_| {
        anyhow::anyhow!("focus duration must look like 90m, 2h or off; got {value:?}")
    })?;
    let minutes = match unit {
        "m" => parsed,
        "h" => parsed * 60,
        _ => bail!("focus duration must look like 90m, 2h or off; got {value:?}"),
    };
    if minutes <= 0 {
        bail!("focus duration must be positive");
    }
    Ok(minutes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_minutes_and_hours() {
        assert_eq!(parse_duration_minutes("90m").unwrap(), 90);
        assert_eq!(parse_duration_minutes("2h").unwrap(), 120);
    }

    #[test]
    fn rejects_other_forms() {
        assert!(parse_duration_minutes("soon").is_err());
        assert!(parse_duration_minutes("0m").is_err());
        assert!(parse_duration_minutes("2d").is_err());
    }
}
