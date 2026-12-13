use std::path::Path;

use anyhow::Result;
use serde_json::json;

use crate::cli::Cli;
use crate::commands::{demo, emit_json};
use crate::db;
use crate::render;

pub fn run(cli: &Cli, path: &Path, with_demo: bool) -> Result<i32> {
    let mut conn = db::init(path)?;
    let mut seeded = None;
    if with_demo {
        let count = demo::seed_if_clear(&mut conn)?;
        if count > 0 {
            seeded = Some(count);
        }
    }
    if seeded.is_none() {
        db::log_event(&conn, "init", "database", None, json!({"demo": with_demo}))?;
    }
    let path_text = path.display().to_string();
    if cli.json {
        emit_json(&json!({
            "ok": true,
            "db": path_text,
            "demo_seeded": seeded.unwrap_or(0)
        }));
    } else {
        println!("{}", render::init(&path_text, seeded));
    }
    Ok(0)
}
