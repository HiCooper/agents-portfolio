use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::{Context, Result, bail};
use chrono::{DateTime, FixedOffset, SecondsFormat, Utc};
use rusqlite::{Connection, OpenFlags, OptionalExtension, params, types::ValueRef};
use serde_json::{Map, Number, Value, json};

pub const MIGRATION: &str = include_str!("../migrations/001_init.sql");
pub const MIGRATION_002: &str = include_str!("../migrations/002_decision_quality.sql");
pub const MIGRATION_003: &str = include_str!("../migrations/003_project_workspace.sql");

/// Migrations applied on top of 001, in order. Each script bumps
/// `meta.schema_version` to its target version.
const PENDING_MIGRATIONS: [(i64, &str, &str); 2] = [
    (2, MIGRATION_002, "migrations/002_decision_quality.sql"),
    (3, MIGRATION_003, "migrations/003_project_workspace.sql"),
];

/// v0 pins the portfolio timezone to Asia/Shanghai (UTC+08:00, no DST).
pub fn tz() -> FixedOffset {
    FixedOffset::east_opt(8 * 3600).expect("+08:00 is a valid offset")
}

/// Current time. `PORTFOLIO_NOW` (RFC 3339) overrides the clock; used by tests
/// and manual dry runs so window decisions are reproducible. Unset/invalid
/// values fall back to the real clock.
pub fn now() -> DateTime<FixedOffset> {
    if let Ok(raw) = env::var("PORTFOLIO_NOW")
        && let Ok(value) = parse_iso(&raw)
    {
        return value;
    }
    Utc::now().with_timezone(&tz())
}

pub fn iso(dt: DateTime<FixedOffset>) -> String {
    dt.to_rfc3339_opts(SecondsFormat::Secs, false)
}

pub fn now_iso() -> String {
    iso(now())
}

pub fn today() -> String {
    now().date_naive().to_string()
}

pub fn parse_iso(value: &str) -> Result<DateTime<FixedOffset>> {
    DateTime::parse_from_rfc3339(value.trim())
        .with_context(|| format!("invalid ISO 8601 timestamp: {value}"))
}

/// Resolve the database path: --db > PORTFOLIO_DB > ~/Projects/portfolio/data/portfolio.db
pub fn resolve_db_path(flag: Option<&Path>) -> PathBuf {
    if let Some(path) = flag {
        return path.to_path_buf();
    }
    if let Ok(value) = env::var("PORTFOLIO_DB")
        && !value.trim().is_empty()
    {
        return PathBuf::from(value);
    }
    let home = env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("Projects/portfolio/data/portfolio.db")
}

fn configure(conn: &Connection) -> Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", "ON")?;
    Ok(())
}

/// Apply pending migrations one version at a time. Each script runs in its own
/// transaction guarded by `meta.schema_version`, so it can never run twice or
/// leave a half-migrated table. The loop re-reads the version after every
/// commit, so a v1 database goes 1→2→3 in one call.
fn apply_pending(conn: &mut Connection) -> Result<()> {
    loop {
        let version = get_meta(conn, "schema_version")?
            .and_then(|raw| raw.trim().parse::<i64>().ok())
            .unwrap_or(0);
        let Some((target, sql, name)) = PENDING_MIGRATIONS
            .iter()
            .find(|(target, _, _)| version < *target)
        else {
            return Ok(());
        };
        let tx = conn.transaction()?;
        tx.execute_batch(sql)
            .with_context(|| format!("applying {name}"))?;
        let applied = get_meta(&tx, "schema_version")?
            .and_then(|raw| raw.trim().parse::<i64>().ok())
            .unwrap_or(0);
        if applied != *target {
            bail!("{name} left schema_version at {applied}, expected {target}");
        }
        tx.commit()?;
    }
}

/// Create (if needed) and migrate the database. Idempotent.
pub fn init(path: &Path) -> Result<Connection> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .with_context(|| format!("creating database directory {}", parent.display()))?;
    }
    let mut conn =
        Connection::open(path).with_context(|| format!("opening database {}", path.display()))?;
    configure(&conn)?;
    conn.execute_batch(MIGRATION)
        .context("applying migrations/001_init.sql")?;
    apply_pending(&mut conn)?;
    Ok(conn)
}

/// Open an existing database; never silently creates one. Pending migrations are
/// applied here too so any command upgrades an old schema before reading rows.
pub fn open(path: &Path) -> Result<Connection> {
    if !path.exists() {
        bail!(
            "database not found at {}; run `cs init` first",
            path.display()
        );
    }
    let mut conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .with_context(|| format!("opening database {}", path.display()))?;
    configure(&conn)?;
    let has_meta: i64 = conn.query_row(
        "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name = 'meta'",
        [],
        |row| row.get(0),
    )?;
    if has_meta > 0 {
        apply_pending(&mut conn)?;
    }
    Ok(conn)
}

pub fn get_meta(conn: &Connection, key: &str) -> Result<Option<String>> {
    let value = conn
        .query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()?;
    Ok(value)
}

pub fn set_meta(conn: &Connection, key: &str, value: &str) -> Result<()> {
    conn.execute(
        "INSERT INTO meta(key, value) VALUES(?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        params![key, value],
    )?;
    Ok(())
}

pub fn config(conn: &Connection) -> Result<Value> {
    let raw = get_meta(conn, "config_json")?.unwrap_or_else(|| "{}".to_string());
    let parsed: Value = serde_json::from_str(&raw).context("meta.config_json is not valid JSON")?;
    Ok(parsed)
}

pub fn config_i64(config: &Value, key: &str, default: i64) -> i64 {
    config.get(key).and_then(Value::as_i64).unwrap_or(default)
}

pub fn config_strings(config: &Value, key: &str) -> Vec<String> {
    config
        .get(key)
        .and_then(Value::as_array)
        .map(|items| {
            items
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default()
}

pub fn parse_json_column(raw: &str) -> Value {
    serde_json::from_str(raw).unwrap_or(Value::Null)
}

/// Convert a homogeneous SELECT result into JSON objects keyed by column name.
pub fn query_rows_json(conn: &Connection, sql: &str) -> Result<Vec<Value>> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt.column_names().map(str::to_string).collect();
    let mut rows = stmt.query([])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let mut map = Map::new();
        for (index, name) in names.iter().enumerate() {
            let value = match row.get_ref(index)? {
                ValueRef::Null => Value::Null,
                ValueRef::Integer(number) => json!(number),
                ValueRef::Real(number) => Number::from_f64(number)
                    .map(Value::Number)
                    .unwrap_or(Value::Null),
                ValueRef::Text(text) => Value::String(String::from_utf8_lossy(text).to_string()),
                ValueRef::Blob(_) => Value::String("<blob>".to_string()),
            };
            map.insert(name.clone(), value);
        }
        out.push(Value::Object(map));
    }
    Ok(out)
}

pub fn log_event(
    conn: &Connection,
    event_type: &str,
    entity: &str,
    entity_id: Option<&str>,
    payload: Value,
) -> Result<()> {
    conn.execute(
        "INSERT INTO events(ts, type, entity, entity_id, payload_json)
         VALUES(?1, ?2, ?3, ?4, ?5)",
        params![
            now_iso(),
            event_type,
            entity,
            entity_id,
            payload.to_string()
        ],
    )?;
    Ok(())
}

/// B-YYYYMMDD-NN / A-YYYYMMDD-NN sequence, one sequence per date.
fn next_numbered_id(conn: &Connection, prefix: &str, table: &str, date: &str) -> Result<String> {
    let compact = date.replace('-', "");
    let pattern = format!("{prefix}-{compact}-%");
    let sql = format!("SELECT id FROM {table} WHERE id LIKE ?1");
    let mut stmt = conn.prepare(&sql)?;
    let ids = stmt
        .query_map(params![pattern], |row| row.get::<_, String>(0))?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let mut max = 0_i64;
    for id in ids {
        if let Some(suffix) = id.rsplit('-').next()
            && let Ok(number) = suffix.parse::<i64>()
        {
            max = max.max(number);
        }
    }
    Ok(format!("{prefix}-{compact}-{:02}", max + 1))
}

pub fn batch_id(conn: &Connection, date: &str) -> Result<String> {
    next_numbered_id(conn, "B", "batches", date)
}

pub fn audit_id(conn: &Connection, date: &str) -> Result<String> {
    next_numbered_id(conn, "A", "audits", date)
}

#[derive(Debug, Clone)]
pub struct Attention {
    pub windows_planned: i64,
    pub windows_used: i64,
    pub windows_skipped: i64,
    pub cards_used: i64,
    pub cards_by_project: Map<String, Value>,
    pub reserve_used: i64,
    pub p0_interrupts: i64,
    pub deferrals: i64,
    pub context_switches: i64,
    pub human_minutes: i64,
    pub budget_status: String,
}

impl Attention {
    pub fn to_json(&self) -> Value {
        json!({
            "windows_planned": self.windows_planned,
            "windows_used": self.windows_used,
            "windows_skipped": self.windows_skipped,
            "cards_used": self.cards_used,
            "cards_by_project": Value::Object(self.cards_by_project.clone()),
            "reserve_used": self.reserve_used,
            "p0_interrupts": self.p0_interrupts,
            "deferrals": self.deferrals,
            "context_switches": self.context_switches,
            "human_minutes": self.human_minutes,
            "budget_status": self.budget_status,
        })
    }

    pub fn budget(
        config: &Value,
        windows_planned: i64,
        windows_used: i64,
        cards_used: i64,
    ) -> &'static str {
        let max_cards_per_window = config_i64(config, "max_cards_per_window", 3).max(1);
        let max_cards = (windows_planned.max(1)) * max_cards_per_window;
        if windows_used > windows_planned || cards_used > max_cards {
            "over"
        } else if windows_used >= windows_planned || cards_used * 4 >= max_cards * 3 {
            "tight"
        } else {
            "ok"
        }
    }
}

/// Read today's attention row without creating it. Peek paths must not write.
pub fn load_attention_readonly(conn: &Connection, date: &str, config: &Value) -> Result<Attention> {
    let planned = config_i64(config, "decision_windows", 4).max(1);
    let row = conn
        .query_row(
            "SELECT windows_planned, windows_used, windows_skipped, cards_used,
                    cards_by_project_json, reserve_used, p0_interrupts, deferrals,
                    context_switches, human_minutes, budget_status
             FROM attention_days WHERE date = ?1",
            params![date],
            |row| {
                let raw: String = row.get(4)?;
                let cards = serde_json::from_str::<Value>(&raw)
                    .ok()
                    .and_then(|value| value.as_object().cloned())
                    .unwrap_or_default();
                Ok(Attention {
                    windows_planned: row.get(0)?,
                    windows_used: row.get(1)?,
                    windows_skipped: row.get(2)?,
                    cards_used: row.get(3)?,
                    cards_by_project: cards,
                    reserve_used: row.get(5)?,
                    p0_interrupts: row.get(6)?,
                    deferrals: row.get(7)?,
                    context_switches: row.get(8)?,
                    human_minutes: row.get(9)?,
                    budget_status: row.get(10)?,
                })
            },
        )
        .optional()?;
    Ok(row.unwrap_or(Attention {
        windows_planned: planned,
        windows_used: 0,
        windows_skipped: 0,
        cards_used: 0,
        cards_by_project: Map::new(),
        reserve_used: 0,
        p0_interrupts: 0,
        deferrals: 0,
        context_switches: 0,
        human_minutes: 0,
        budget_status: "ok".to_string(),
    }))
}

/// Load (creating if needed) today's attention row.
pub fn load_attention(conn: &Connection, date: &str, config: &Value) -> Result<Attention> {
    let planned = config_i64(config, "decision_windows", 4).max(1);
    conn.execute(
        "INSERT OR IGNORE INTO attention_days(date, windows_planned) VALUES(?1, ?2)",
        params![date, planned],
    )?;
    let attention = conn.query_row(
        "SELECT windows_planned, windows_used, windows_skipped, cards_used,
                cards_by_project_json, reserve_used, p0_interrupts, deferrals,
                context_switches, human_minutes, budget_status
         FROM attention_days WHERE date = ?1",
        params![date],
        |row| {
            let raw: String = row.get(4)?;
            let cards = serde_json::from_str::<Value>(&raw)
                .ok()
                .and_then(|value| value.as_object().cloned())
                .unwrap_or_default();
            Ok(Attention {
                windows_planned: row.get(0)?,
                windows_used: row.get(1)?,
                windows_skipped: row.get(2)?,
                cards_used: row.get(3)?,
                cards_by_project: cards,
                reserve_used: row.get(5)?,
                p0_interrupts: row.get(6)?,
                deferrals: row.get(7)?,
                context_switches: row.get(8)?,
                human_minutes: row.get(9)?,
                budget_status: row.get(10)?,
            })
        },
    )?;
    Ok(attention)
}

pub fn save_attention(
    conn: &Connection,
    date: &str,
    attention: &mut Attention,
    config: &Value,
) -> Result<()> {
    attention.budget_status = Attention::budget(
        config,
        attention.windows_planned,
        attention.windows_used,
        attention.cards_used,
    )
    .to_string();
    conn.execute(
        "UPDATE attention_days SET
            windows_planned = ?2, windows_used = ?3, windows_skipped = ?4,
            cards_used = ?5, cards_by_project_json = ?6, reserve_used = ?7,
            p0_interrupts = ?8, deferrals = ?9, context_switches = ?10,
            human_minutes = ?11, budget_status = ?12
         WHERE date = ?1",
        params![
            date,
            attention.windows_planned,
            attention.windows_used,
            attention.windows_skipped,
            attention.cards_used,
            Value::Object(attention.cards_by_project.clone()).to_string(),
            attention.reserve_used,
            attention.p0_interrupts,
            attention.deferrals,
            attention.context_switches,
            attention.human_minutes,
            attention.budget_status
        ],
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn memory_db() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(MIGRATION).unwrap();
        apply_pending(&mut conn).unwrap();
        conn
    }

    #[test]
    fn batch_ids_increment_per_date() {
        let conn = memory_db();
        assert_eq!(batch_id(&conn, "2026-12-12").unwrap(), "B-20261212-01");
        conn.execute(
            "INSERT INTO batches(id, date, window, type, status) VALUES('B-20261212-01','2026-12-12','09:30','decision','planned')",
            [],
        )
        .unwrap();
        assert_eq!(batch_id(&conn, "2026-12-12").unwrap(), "B-20261212-02");
        assert_eq!(batch_id(&conn, "2026-12-13").unwrap(), "B-20261213-01");
    }

    #[test]
    fn audit_ids_increment_per_date() {
        let conn = memory_db();
        assert_eq!(audit_id(&conn, "2026-12-12").unwrap(), "A-20261212-01");
        conn.execute(
            "INSERT INTO audits(id, date, type, summary, created_at) VALUES('A-20261212-01','2026-12-12','daily','x','2026-12-12T17:30:00+08:00')",
            [],
        )
        .unwrap();
        assert_eq!(audit_id(&conn, "2026-12-12").unwrap(), "A-20261212-02");
    }

    #[test]
    fn attention_budget_thresholds() {
        assert_eq!(Attention::budget(&json!({}), 4, 0, 0), "ok");
        assert_eq!(Attention::budget(&json!({}), 4, 4, 1), "tight");
        assert_eq!(Attention::budget(&json!({}), 4, 5, 1), "over");
        assert_eq!(Attention::budget(&json!({}), 4, 1, 13), "over");
    }
}
