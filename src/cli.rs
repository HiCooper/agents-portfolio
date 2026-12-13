use std::path::PathBuf;

use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(
    name = "cs",
    version,
    about = "Deterministic portfolio state, decision batches and audits",
    disable_help_subcommand = true
)]
pub struct Cli {
    /// Database path (overrides PORTFOLIO_DB)
    #[arg(long, global = true, value_name = "PATH")]
    pub db: Option<PathBuf>,

    /// Machine-readable JSON output
    #[arg(long, global = true)]
    pub json: bool,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand, Debug)]
pub enum Command {
    /// Create the database and apply migrations
    Init {
        /// Seed the three demo projects when no real project exists
        #[arg(long)]
        demo: bool,
    },
    /// Manage projects
    Project {
        #[command(subcommand)]
        command: ProjectCommand,
    },
    /// Report project state and 1-3 decision cards
    Report {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
        /// Payload path, or - for stdin
        #[arg(long, value_name = "PATH")]
        file: String,
        /// Validate only, do not write
        #[arg(long = "dry-run")]
        dry_run: bool,
    },
    /// Report project status and agents without creating decision cards
    Checkpoint {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
        #[arg(long, value_name = "running|waiting|blocked|done")]
        status: String,
        #[arg(long, value_name = "TEXT")]
        summary: String,
        #[arg(long = "current-work", value_name = "TEXT")]
        current_work: Option<String>,
        #[arg(long = "next-human-action", value_name = "TEXT")]
        next_human_action: Option<String>,
        /// Repeatable ROLE=STATUS[:TASK]; a later duplicate role wins
        #[arg(long = "agent", value_name = "ROLE=STATUS[:TASK]")]
        agent: Vec<String>,
        /// Clear all agents; mutually exclusive with --agent
        #[arg(long = "clear-agents")]
        clear_agents: bool,
    },
    /// Start, finish or list a project's running agents
    Agent {
        #[command(subcommand)]
        command: AgentCommand,
    },
    /// Query decision results for a project session
    Decisions {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
        #[arg(long, value_name = "open|decided|deferred|all", default_value = "all")]
        status: String,
        #[arg(long, value_name = "ISO8601")]
        since: Option<String>,
    },
    /// Portfolio view, attention budget and next batch
    Today {
        /// Read-only planning: do not write batches, attention or events
        #[arg(long)]
        peek: bool,
    },
    /// Plan (or reuse) the next decision batch
    Next {
        /// Read-only planning: do not write batches, attention or events
        #[arg(long)]
        peek: bool,
    },
    /// Read-only reminder state for the current window
    Due,
    /// Send a macOS notification when due (deduped via meta)
    Notify {
        /// Print the message without sending or writing state
        #[arg(long = "dry-run")]
        dry_run: bool,
        /// Send even when this notify_key was already delivered
        #[arg(long)]
        force: bool,
    },
    /// Record a human decision
    Decide {
        decision_id: String,
        option_id: String,
        #[arg(long)]
        note: Option<String>,
    },
    /// Record the observed outcome of a decided card
    Outcome {
        decision_id: String,
        #[arg(long, value_name = "success|failure|partial|reverted")]
        status: String,
        #[arg(long, value_name = "TEXT")]
        evidence: String,
        #[arg(long, value_name = "yes|no|unknown")]
        correct: Option<String>,
        #[arg(long, value_name = "TEXT")]
        note: Option<String>,
        /// Artefact reference, e.g. task id
        #[arg(long, value_name = "REF")]
        task: Option<String>,
        /// Pull/merge request URL
        #[arg(long, value_name = "URL")]
        pr: Option<String>,
        /// Commit SHA
        #[arg(long, value_name = "SHA")]
        commit: Option<String>,
        /// Repeatable supporting link (max 20)
        #[arg(long = "link", value_name = "URL")]
        link: Vec<String>,
    },
    /// List all open/deferred decisions plus recent history (read-only)
    Backlog {
        #[arg(long, value_name = "PROJECT_ID")]
        project: Option<String>,
        /// History rows to return (1..=100, default 20)
        #[arg(long, value_name = "N", default_value_t = 20)]
        limit: i64,
    },
    /// Print (or start) the DSH web session for a project workspace
    Open {
        project_id: String,
        /// Spawn `dsh web` in the workspace instead of only printing the command
        #[arg(long)]
        exec: bool,
    },
    /// Calibration: accuracy and override rate by class and confidence bucket
    Calibration {
        #[arg(long, value_name = "PROJECT_ID")]
        project: Option<String>,
    },
    /// Defer a decision until a timestamp
    Defer {
        decision_id: String,
        #[arg(long, value_name = "ISO8601")]
        until: String,
        #[arg(long)]
        reason: Option<String>,
    },
    /// Set or clear the focus window (90m, 2h, off)
    Focus { duration: String },
    /// Daily audit; --close writes the audit record
    Audit {
        #[arg(long)]
        close: bool,
        #[arg(long)]
        note: Option<String>,
    },
    /// Check invariants
    Doctor,
    /// Export a JSON snapshot
    Export {
        #[arg(long, value_name = "PATH")]
        out: Option<PathBuf>,
        #[arg(long)]
        compact: bool,
    },
    /// Demo data management
    Demo {
        #[command(subcommand)]
        command: DemoCommand,
    },
    /// Start the local cockpit on 127.0.0.1 (foreground, single user)
    Serve {
        /// TCP port (only 127.0.0.1 is bound)
        #[arg(long, value_name = "PORT", default_value_t = 8765)]
        port: u16,
        /// Open the URL in the default browser after startup
        #[arg(long)]
        open: bool,
    },
}

#[derive(Subcommand, Debug)]
pub enum ProjectCommand {
    /// Add a project
    Add {
        #[arg(long)]
        id: String,
        #[arg(long)]
        name: String,
        #[arg(long)]
        goal: String,
        #[arg(long, value_name = "new|active|mature|maintenance")]
        phase: Option<String>,
        #[arg(long, value_name = "L0..L4")]
        autonomy: Option<String>,
        /// Existing absolute directory used as the project workspace
        #[arg(long, value_name = "ABS_PATH")]
        workspace: Option<PathBuf>,
        /// Optional JSON file with extra project fields
        #[arg(long, value_name = "PATH")]
        file: Option<PathBuf>,
    },
    /// Update a project (id is immutable)
    Update {
        id: String,
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        goal: Option<String>,
        #[arg(long, value_name = "new|active|mature|maintenance")]
        phase: Option<String>,
        #[arg(long, value_name = "L0..L4")]
        autonomy: Option<String>,
        #[arg(long, value_name = "active|paused|queued|archived")]
        status: Option<String>,
        /// Set to an existing absolute directory; an empty string clears it
        #[arg(long, value_name = "ABS_PATH")]
        workspace: Option<String>,
        /// Optional JSON file with project fields; flags override it
        #[arg(long, value_name = "PATH")]
        file: Option<PathBuf>,
    },
    /// Pause a project (idempotent)
    Pause { id: String },
    /// Resume a paused/queued/archived project as active (idempotent, checks WIP)
    Resume { id: String },
    /// List projects
    List,
    /// Show one project
    Show { id: String },
}

#[derive(Subcommand, Debug)]
pub enum AgentCommand {
    /// Mark a role as running (upsert)
    Start {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
        #[arg(long, value_name = "ROLE")]
        role: String,
        #[arg(long, value_name = "TEXT")]
        task: Option<String>,
    },
    /// Remove a role (idempotent noop when absent)
    Finish {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
        #[arg(long, value_name = "ROLE")]
        role: String,
    },
    /// List the project's reported agents
    List {
        #[arg(long, value_name = "PROJECT_ID")]
        project: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum DemoCommand {
    /// Delete demo rows; events are kept
    Reset,
}
