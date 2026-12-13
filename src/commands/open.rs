use std::env;
use std::process::{Command, Stdio};

use anyhow::{Context, Result, bail};
use rusqlite::{Connection, OptionalExtension, params};
use serde_json::json;

use crate::cli::Cli;
use crate::commands::emit_json;

/// Escape a path for a POSIX single-quoted shell word: `'` → `'\''`.
pub fn shell_quote(raw: &str) -> String {
    format!("'{}'", raw.replace('\'', "'\\''"))
}

/// `cd '<workspace>' && dsh web`
pub fn dsh_command(workspace: &str) -> String {
    format!("cd {} && dsh web", shell_quote(workspace))
}

pub fn run(cli: &Cli, conn: &Connection, project_id: &str, exec: bool) -> Result<i32> {
    let workspace: Option<Option<String>> = conn
        .query_row(
            "SELECT workspace FROM projects WHERE id = ?1",
            params![project_id],
            |row| row.get(0),
        )
        .optional()?;
    let Some(workspace) = workspace else {
        bail!("project not found: {project_id}");
    };
    let Some(workspace) = workspace else {
        bail!(
            "project {project_id} has no workspace; run cs project update {project_id} --workspace <path>"
        );
    };
    let command = dsh_command(&workspace);

    let mut view = json!({
        "ok": true,
        "project_id": project_id,
        "workspace": workspace,
        "command": command,
        "executed": false,
    });

    if exec {
        let bin = env::var("CS_DSH_BIN")
            .ok()
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| "dsh".to_string());
        let child = Command::new(&bin)
            .arg("web")
            .current_dir(&workspace)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .with_context(|| {
                format!("starting {bin} web in {workspace}; is dsh installed or CS_DSH_BIN set?")
            })?;
        view["executed"] = json!(true);
        view["pid"] = json!(child.id());
    }

    if cli.json {
        emit_json(&view);
    } else if exec {
        println!(
            "Started dsh web in {} (pid {})",
            view["workspace"].as_str().unwrap_or_default(),
            view["pid"].as_u64().unwrap_or(0)
        );
    } else {
        println!("{command}");
    }
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quotes_single_quotes_for_the_shell() {
        assert_eq!(shell_quote("/tmp/plain"), "'/tmp/plain'");
        assert_eq!(shell_quote("/tmp/it's"), "'/tmp/it'\\''s'");
        assert_eq!(dsh_command("/tmp/it's"), "cd '/tmp/it'\\''s' && dsh web");
    }
}
