pub mod agent;
pub mod audit;
pub mod backlog;
pub mod calibration;
pub mod checkpoint;
pub mod decide;
pub mod decisions;
pub mod defer;
pub mod demo;
pub mod doctor;
pub mod due;
pub mod export;
pub mod focus;
pub mod init;
pub mod next;
pub mod notify;
pub mod open;
pub mod outcome;
pub mod project;
pub mod report;
pub mod serve;
pub mod today;

use anyhow::Result;
use serde_json::Value;

use crate::cli::{Cli, Command, DemoCommand, ProjectCommand};
use crate::db;

pub fn run(cli: &Cli) -> Result<i32> {
    let path = db::resolve_db_path(cli.db.as_deref());
    match &cli.command {
        Command::Init { demo } => init::run(cli, &path, *demo),
        Command::Project { command } => {
            let conn = db::open(&path)?;
            match command {
                ProjectCommand::Add {
                    id,
                    name,
                    goal,
                    phase,
                    autonomy,
                    workspace,
                    file,
                } => project::add(
                    cli,
                    &conn,
                    id,
                    name,
                    goal,
                    phase.as_deref(),
                    autonomy.as_deref(),
                    workspace.as_deref(),
                    file.as_deref(),
                ),
                ProjectCommand::Update {
                    id,
                    name,
                    goal,
                    phase,
                    autonomy,
                    status,
                    workspace,
                    file,
                } => project::update(
                    cli,
                    &conn,
                    id,
                    name.as_deref(),
                    goal.as_deref(),
                    phase.as_deref(),
                    autonomy.as_deref(),
                    status.as_deref(),
                    workspace.as_deref(),
                    file.as_deref(),
                ),
                ProjectCommand::Pause { id } => project::pause(cli, &conn, id),
                ProjectCommand::Resume { id } => project::resume(cli, &conn, id),
                ProjectCommand::List => project::list(cli, &conn),
                ProjectCommand::Show { id } => project::show(cli, &conn, id),
            }
        }
        Command::Report {
            project,
            file,
            dry_run,
        } => {
            let mut conn = db::open(&path)?;
            report::run(cli, &mut conn, project, file, *dry_run)
        }
        Command::Checkpoint {
            project,
            status,
            summary,
            current_work,
            next_human_action,
            agent,
            clear_agents,
        } => {
            let mut conn = db::open(&path)?;
            checkpoint::run(
                cli,
                &mut conn,
                project,
                status,
                summary,
                current_work.as_deref(),
                next_human_action.as_deref(),
                agent,
                *clear_agents,
            )
        }
        Command::Agent { command } => {
            let mut conn = db::open(&path)?;
            agent::run(cli, &mut conn, command)
        }
        Command::Decisions {
            project,
            status,
            since,
        } => {
            let conn = db::open(&path)?;
            decisions::run(cli, &conn, project, status, since.as_deref())
        }
        Command::Today { peek } => {
            let mut conn = db::open(&path)?;
            today::run(cli, &mut conn, *peek)
        }
        Command::Next { peek } => {
            let mut conn = db::open(&path)?;
            next::run(cli, &mut conn, *peek)
        }
        Command::Due => {
            let conn = db::open(&path)?;
            due::run(cli, &conn)
        }
        Command::Notify { dry_run, force } => {
            let conn = db::open(&path)?;
            notify::run(cli, &conn, *dry_run, *force)
        }
        Command::Decide {
            decision_id,
            option_id,
            note,
        } => {
            let mut conn = db::open(&path)?;
            decide::run(cli, &mut conn, decision_id, option_id, note.as_deref())
        }
        Command::Outcome {
            decision_id,
            status,
            evidence,
            correct,
            note,
            task,
            pr,
            commit,
            link,
        } => {
            let mut conn = db::open(&path)?;
            outcome::run(
                cli,
                &mut conn,
                decision_id,
                status,
                evidence,
                correct.as_deref(),
                note.as_deref(),
                task.as_deref(),
                pr.as_deref(),
                commit.as_deref(),
                link,
            )
        }
        Command::Backlog { project, limit } => {
            let conn = db::open(&path)?;
            backlog::run(cli, &conn, project.as_deref(), *limit)
        }
        Command::Open { project_id, exec } => {
            let conn = db::open(&path)?;
            open::run(cli, &conn, project_id, *exec)
        }
        Command::Calibration { project } => {
            let conn = db::open(&path)?;
            calibration::run(cli, &conn, project.as_deref())
        }
        Command::Defer {
            decision_id,
            until,
            reason,
        } => {
            let mut conn = db::open(&path)?;
            defer::run(cli, &mut conn, decision_id, until, reason.as_deref())
        }
        Command::Focus { duration } => {
            let conn = db::open(&path)?;
            focus::run(cli, &conn, duration)
        }
        Command::Audit { close, note } => {
            let mut conn = db::open(&path)?;
            audit::run(cli, &mut conn, *close, note.as_deref())
        }
        Command::Doctor => {
            let conn = db::open(&path)?;
            doctor::run(cli, &conn)
        }
        Command::Export { out, compact } => {
            let conn = db::open(&path)?;
            export::run(cli, &conn, out.as_deref(), *compact)
        }
        Command::Demo { command } => {
            let mut conn = db::open(&path)?;
            match command {
                DemoCommand::Reset => demo::reset(cli, &mut conn),
            }
        }
        Command::Serve { port, open } => serve::run(&path, *port, *open),
    }
}

pub fn emit_json(value: &Value) {
    println!(
        "{}",
        serde_json::to_string_pretty(value).unwrap_or_else(|_| "{}".to_string())
    );
}
