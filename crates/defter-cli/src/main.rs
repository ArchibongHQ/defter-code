//! `defter` — thin CLI binary wiring the DefterCode surfaces together.
//!
//! Slice 1.1 adds `--print` (one-shot Mode A coding task, end to end
//! through the agent loop) and `config-check` (validate `config.toml`
//! and report provider availability — names only, never keys).
//! Slice 1.8 wires `driver`: it launches the `defter-driver` binary
//! (same workspace) with stdio passthrough — thin wiring only, all
//! driver behaviour lives in `defter-driver`.

use std::path::PathBuf;
use std::sync::Arc;

use anyhow::{Context, Result, anyhow};
use clap::{Parser, Subcommand};
use tracing_subscriber::{EnvFilter, fmt};

use defter_core::eval::{
    CheckRunner, CommandCheckRunner, DEFAULT_CHECK_TIMEOUT, EvalSet, EvaluatorVersion,
    MachineCheck, Outcome, canonical_eval_sets, load_eval_sets, score_variant, verify_seed,
};
use defter_core::learning::{
    LearningConfig, PassDeps, PassStatus, Trigger, WriteGate, assess_all, default_evals_dir,
    run_pass,
};
use defter_core::llm::{
    AgentConfig, AgentLoop, LoopSubagentRunner, MockProvider, load_config, load_config_or_default,
    provider_for,
};
use defter_core::safety::{CheckpointStore, RewindMode};
use defter_core::skills::{SkillIndex, load_user_or_bundled, user_skills_dir};
use defter_core::store::Store;
use defter_core::tools::dispatchers::{SkillIndexLoader, StoreSessionSearcher};
use defter_core::tools::{ToolConfig, ToolRegistry};

/// DefterCode — a lean Rust coding agent.
#[derive(Parser)]
#[command(
    name = "defter",
    version,
    about = "DefterCode — a lean Rust coding agent"
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    /// Show the core library description.
    Version,
    /// Launch the full-screen TUI.
    Tui {
        /// Draw one frame on a test backend and exit 0 (no TTY required).
        #[arg(long)]
        smoke_test: bool,
    },
    /// Launch the agent-driver binary (same workspace) with stdio
    /// passthrough. Thin wiring only (slice 1.8): the driver binary
    /// owns the protocol; this subcommand only finds it, forwards
    /// stdio + args, and propagates its exit code.
    Driver {
        /// Arguments forwarded verbatim to `defter-driver`
        /// (e.g. `--project-root`, `--data-dir`, `--protocol-version`).
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        args: Vec<String>,
    },
    /// Run one coding task end-to-end (Mode A) and print the result.
    /// Needs a provider key in the environment (e.g. DEFTER_API_KEY)
    /// unless `--mock` is given.
    Print {
        /// The coding task, as one prompt.
        prompt: String,
        /// Provider row from config.toml (default: the default provider).
        #[arg(long)]
        provider: Option<String>,
        /// Model id override (default: the provider row's model).
        #[arg(long)]
        model: Option<String>,
        /// Config file (default: first existing default location, else
        /// the built-in Meta default row).
        #[arg(long)]
        config: Option<PathBuf>,
        /// Project root (default: current directory).
        #[arg(long)]
        project_root: Option<PathBuf>,
        /// Run against the in-process mock provider (no key, no
        /// network): one canned `read`, then a final answer.
        #[arg(long)]
        mock: bool,
    },
    /// Validate config.toml and report provider availability.
    /// Prints provider names, models and surfaces only — never keys.
    ConfigCheck {
        /// Config file (default: first existing default location).
        #[arg(long)]
        config: Option<PathBuf>,
    },
    /// Per-turn checkpoints (slice 1.10): capture the working tree at
    /// a turn boundary, or list the checkpoints for a session.
    Checkpoint {
        #[command(subcommand)]
        command: CheckpointCommand,
    },
    /// Rewind to a checkpoint (slice 1.10). Two modes: `revert-files`
    /// restores the working tree to the checkpoint; `keep-files`
    /// restores session/state only and leaves files on disk as they
    /// are. A rewind that cannot complete fails with an error, never
    /// partial success; a rewind is refused when another active
    /// session shares the checkpoint's directory.
    Rewind {
        /// Checkpoint id to rewind to.
        checkpoint: String,
        /// `revert-files` or `keep-files`.
        #[arg(long)]
        mode: String,
        /// Project root / worktree (default: current directory).
        #[arg(long)]
        project_root: Option<PathBuf>,
        /// Data directory holding the checkpoint store + session store
        /// (default: `~/.local/share/deftercode`).
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Session id doing the rewind (excluded from the
        /// shared-directory check; default: the checkpoint's session).
        #[arg(long)]
        session: Option<String>,
    },
    /// Seed commands (Phase 2, DF-2.02): verify the approved seed
    /// against its manifest. Read-only; never runs an eval or changes
    /// a file.
    Seed {
        #[command(subcommand)]
        command: SeedCommand,
    },
    /// Frozen-evaluator commands (Phase 2, DF-2.02): score a skill
    /// variant against the versioned eval sets, or show the evaluator
    /// pin. The evaluator never writes a skill itself.
    Eval {
        #[command(subcommand)]
        command: EvalCommand,
    },
    /// Background-learning-pass commands (Phase 2, DF-2.01): run one
    /// review pass for a finished session, or report which reviews
    /// are due. A pass runs after the answer only, never mid-answer;
    /// cron sessions skip the review entirely.
    Learn {
        #[command(subcommand)]
        command: LearnCommand,
    },
}

/// `defter seed` subcommands.
#[derive(Subcommand)]
enum SeedCommand {
    /// Verify the approved seed: every file matches the manifest
    /// (size + SHA-256), skill files are well-formed, eval files have
    /// the recorded splits, memory files are within caps. Exit 0 when
    /// the seed verifies, 1 when it does not.
    Verify {
        /// Repo root holding `seed/` (default: current directory).
        #[arg(long)]
        repo_root: Option<PathBuf>,
    },
}

/// `defter eval` subcommands.
#[derive(Subcommand)]
enum EvalCommand {
    /// Score a skill variant against the versioned eval sets.
    /// Exit 0 when the variant is kept, 2 when it is discarded, 1 on
    /// error. The verdict and the per-category table are printed, and
    /// the run is recorded in the experiment log (the store's ledger).
    Run {
        /// Skill (category) the variant belongs to.
        #[arg(long)]
        skill: String,
        /// Skill file holding the variant text (frontmatter + body).
        #[arg(long)]
        variant: PathBuf,
        /// Skill file holding the original (baseline) text. Defaults
        /// to the skill's live file from the skill library.
        #[arg(long)]
        original: Option<PathBuf>,
        /// Eval sets directory (default: `<repo-root>/evals/1.0.0`).
        #[arg(long)]
        evals_dir: Option<PathBuf>,
        /// Repo root (default: current directory). The suite command
        /// runs here.
        #[arg(long)]
        repo_root: Option<PathBuf>,
        /// Full test suite command, run as the suite gate (default:
        /// `cargo test -p defter-core`). A keep requires it to pass.
        #[arg(long, default_value = "cargo test -p defter-core")]
        suite_command: String,
        /// Skip the suite gate. A keep is then impossible (the run is
        /// recorded as suite-not-run); use only for a dry scoring.
        #[arg(long)]
        no_suite: bool,
        /// What changed: `skill text` (default), `tool`, `data`, or
        /// `harness`. A non-skill mechanism is flagged in the report.
        #[arg(long, default_value = "skill text")]
        mechanism: String,
        /// Data directory holding the session store (default:
        /// `~/.local/share/deftercode`). The run is recorded there.
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// Show the frozen evaluator: version, pin, thresholds, and the
    /// eval sets loaded.
    Show {
        /// Eval sets directory (default: `<repo-root>/evals/1.0.0`).
        #[arg(long)]
        evals_dir: Option<PathBuf>,
        /// Repo root (default: current directory).
        #[arg(long)]
        repo_root: Option<PathBuf>,
    },
}

/// `defter learn` subcommands.
#[derive(Subcommand)]
enum LearnCommand {
    /// Run one background learning pass for a finished session.
    /// Exit 0 when the pass completed, 2 when it was abandoned (no
    /// review due, cron session, unverified seed, or a failed pass),
    /// 1 on error. Proposed skill patches land only on a `Keep`
    /// verdict from the frozen evaluator.
    Run {
        /// Session to review (must already exist in the store).
        #[arg(long)]
        session: String,
        /// Trigger to run: `memory_review`, `skill_review`,
        /// `recovered_failure`, or `manual`. Defaults to the first
        /// due trigger; exits 2 when none is due.
        #[arg(long)]
        trigger: Option<String>,
        /// Provider row from config.toml (default: the default provider).
        #[arg(long)]
        provider: Option<String>,
        /// Model id override (default: the provider row's model).
        #[arg(long)]
        model: Option<String>,
        /// Config file (default: first existing default location, else
        /// the built-in Meta default row).
        #[arg(long)]
        config: Option<PathBuf>,
        /// Repo root (default: current directory). The seed is
        /// verified here, and the suite command runs here.
        #[arg(long)]
        project_root: Option<PathBuf>,
        /// Run against the in-process mock provider (no key, no
        /// network): the fork proposes nothing.
        #[arg(long)]
        mock: bool,
        /// Score and report only; nothing is written.
        #[arg(long)]
        dry_run: bool,
        /// Data directory holding the session store (default:
        /// `~/.local/share/deftercode`).
        #[arg(long)]
        data_dir: Option<PathBuf>,
        /// Skill library on disk (default: config `skills_dir`, else
        /// `~/.deftercode/skills`).
        #[arg(long)]
        skills_dir: Option<PathBuf>,
        /// Eval sets directory (default: `<repo-root>/evals/1.0.0`).
        #[arg(long)]
        evals_dir: Option<PathBuf>,
        /// Full test suite command, run once as the suite gate
        /// (default: `cargo test -p defter-core`). A keep requires it
        /// to pass.
        #[arg(long, default_value = "cargo test -p defter-core")]
        suite_command: String,
        /// Skip the suite gate. A keep is then impossible (the run is
        /// recorded as suite-not-run); use only for a dry scoring.
        #[arg(long)]
        no_suite: bool,
    },
    /// Report which reviews are due for a session (no provider call,
    /// nothing written). Exit 0 always.
    Due {
        /// Session to assess.
        #[arg(long)]
        session: String,
        /// Config file (default: first existing default location, else
        /// the built-in Meta default row).
        #[arg(long)]
        config: Option<PathBuf>,
        /// Data directory holding the session store (default:
        /// `~/.local/share/deftercode`).
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

/// `defter checkpoint` subcommands.
#[derive(Subcommand)]
enum CheckpointCommand {
    /// Capture a checkpoint of the working tree for a session turn.
    Create {
        /// Owning session id.
        #[arg(long)]
        session: String,
        /// Turn index within the session (default 0).
        #[arg(long, default_value_t = 0)]
        turn: u64,
        /// Project root / worktree (default: current directory).
        #[arg(long)]
        project_root: Option<PathBuf>,
        /// Data directory holding the checkpoint store + session store
        /// (default: `~/.local/share/deftercode`).
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
    /// List checkpoints, newest last. With `--session`, only that
    /// session's checkpoints.
    List {
        /// Only this session's checkpoints.
        #[arg(long)]
        session: Option<String>,
        /// Data directory holding the checkpoint store
        /// (default: `~/.local/share/deftercode`).
        #[arg(long)]
        data_dir: Option<PathBuf>,
    },
}

fn main() -> Result<()> {
    fmt()
        .with_env_filter(EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    let cli = Cli::parse();
    match cli.command {
        None => {
            println!("{}", defter_core::describe());
            println!("Run `defter --help` for subcommands.");
            Ok(())
        }
        Some(Command::Version) => {
            println!("{}", defter_core::describe());
            Ok(())
        }
        Some(Command::Tui { smoke_test }) => {
            if smoke_test {
                defter_tui::smoke_test()
            } else {
                defter_tui::run_interactive()
            }
        }
        Some(Command::Driver { args }) => run_driver(args),
        Some(Command::Print {
            prompt,
            provider,
            model,
            config,
            project_root,
            mock,
        }) => run_print(prompt, provider, model, config, project_root, mock),
        Some(Command::ConfigCheck { config }) => run_config_check(config),
        Some(Command::Checkpoint { command }) => match command {
            CheckpointCommand::Create {
                session,
                turn,
                project_root,
                data_dir,
            } => run_checkpoint_create(session, turn, project_root, data_dir),
            CheckpointCommand::List { session, data_dir } => run_checkpoint_list(session, data_dir),
        },
        Some(Command::Rewind {
            checkpoint,
            mode,
            project_root,
            data_dir,
            session,
        }) => run_rewind(checkpoint, mode, project_root, data_dir, session),
        Some(Command::Seed { command }) => match command {
            SeedCommand::Verify { repo_root } => run_seed_verify(repo_root),
        },
        Some(Command::Eval { command }) => match command {
            EvalCommand::Run {
                skill,
                variant,
                original,
                evals_dir,
                repo_root,
                suite_command,
                no_suite,
                mechanism,
                data_dir,
            } => run_eval_run(
                skill,
                variant,
                original,
                evals_dir,
                repo_root,
                suite_command,
                no_suite,
                mechanism,
                data_dir,
            ),
            EvalCommand::Show {
                evals_dir,
                repo_root,
            } => run_eval_show(evals_dir, repo_root),
        },
        Some(Command::Learn { command }) => match command {
            LearnCommand::Run {
                session,
                trigger,
                provider,
                model,
                config,
                project_root,
                mock,
                dry_run,
                data_dir,
                skills_dir,
                evals_dir,
                suite_command,
                no_suite,
            } => run_learn_run(
                session,
                trigger,
                provider,
                model,
                config,
                project_root,
                mock,
                dry_run,
                data_dir,
                skills_dir,
                evals_dir,
                suite_command,
                no_suite,
            ),
            LearnCommand::Due {
                session,
                config,
                data_dir,
            } => run_learn_due(session, config, data_dir),
        },
    }
}

/// Slice 1.8 — `defter driver` wiring (thin only).
///
/// Locates the `defter-driver` binary shipped beside `defter`
/// (same `target/release/` dir when built/installed together),
/// falling back to a `defter-driver` on PATH, spawns it with
/// inherited stdio (the driver protocol is NDJSON on stdio, so
/// nothing may be buffered or rewritten here), and propagates its
/// exit code unchanged — including exit 3, the driver's fail-closed
/// "provider key configured" refusal.
fn run_driver(args: Vec<String>) -> Result<()> {
    let driver = locate_driver_binary()?;
    let status = std::process::Command::new(&driver)
        .args(&args)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .with_context(|| format!("spawning driver binary {}", driver.display()))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(code) => std::process::exit(code),
        None => Err(anyhow!("defter-driver terminated by signal")),
    }
}

fn locate_driver_binary() -> Result<PathBuf> {
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let candidate = dir.join("defter-driver");
        if candidate.is_file() {
            return Ok(candidate);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            let candidate = dir.join("defter-driver");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Err(anyhow!(
        "defter-driver binary not found next to `defter` or on PATH (build the workspace first: cargo build --release)"
    ))
}

fn load_app_config(config: Option<PathBuf>) -> Result<defter_core::llm::AppConfig> {
    match config {
        Some(path) => load_config(&path),
        None => load_config_or_default(),
    }
    .map_err(|e| anyhow!("{e}"))
}

fn data_dir_for(config: &defter_core::llm::AppConfig) -> PathBuf {
    if let Some(dir) = &config.data_dir {
        return dir.clone();
    }
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home {
        Some(h) => h.join(".local/share/deftercode"),
        None => PathBuf::from(".deftercode-data"),
    }
}

/// Slice 1.10 — default data directory (same default as
/// `data_dir_for` without needing a provider config).
fn default_data_dir() -> PathBuf {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home {
        Some(h) => h.join(".local/share/deftercode"),
        None => PathBuf::from(".deftercode-data"),
    }
}

fn checkpoint_store_for(data_dir: &Option<PathBuf>) -> Result<CheckpointStore> {
    let dir = data_dir.clone().unwrap_or_else(default_data_dir);
    CheckpointStore::new(dir.join("checkpoints"))
        .with_context(|| format!("opening checkpoint store at {}", dir.display()))
}

/// Slice 1.10 — record a checkpoint/rewind event in the session
/// store's ledger (best-effort: a ledger failure is warned on stderr
/// and never fails the checkpoint/rewind itself — the checkpoint is
/// the record; the ledger row is the cross-reference). The ledger's
/// `session_id` is a foreign key, so a session the store has never
/// seen (e.g. a CLI-only checkpoint for a session id with no messages
/// yet) falls back to an unlinked row whose detail still names the
/// session — the event is kept, never dropped.
fn record_checkpoint_ledger(data_dir: &Option<PathBuf>, session: &str, kind: &str, detail: &str) {
    let dir = data_dir.clone().unwrap_or_else(default_data_dir);
    match Store::open(dir.join("deftercode.db")) {
        Ok(store) => {
            if store.record_ledger(Some(session), kind, detail).is_err()
                && let Err(e) = store.record_ledger(None, kind, detail)
            {
                eprintln!("warning: ledger record failed ({e}); continuing");
            }
        }
        Err(e) => eprintln!("warning: session store unavailable ({e}); continuing"),
    }
}

fn run_checkpoint_create(
    session: String,
    turn: u64,
    project_root: Option<PathBuf>,
    data_dir: Option<PathBuf>,
) -> Result<()> {
    let worktree = project_root
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let store = checkpoint_store_for(&data_dir)?;
    // Message count at capture time, from the session store when it
    // opens; 0 when the session has no messages yet.
    let message_count = data_dir
        .clone()
        .map(|d| d.join("deftercode.db"))
        .and_then(|db| Store::open(db).ok())
        .and_then(|s| s.message_count(&session).ok())
        .unwrap_or(0);
    let checkpoint = store.create(&session, turn, message_count, &worktree)?;
    record_checkpoint_ledger(
        &data_dir,
        &session,
        "checkpoint",
        &format!(
            "{{\"id\":\"{}\",\"session\":\"{}\",\"turn\":{},\"worktree\":\"{}\",\"ref\":{}}}",
            checkpoint.id,
            checkpoint.session_id,
            checkpoint.turn_index,
            checkpoint.worktree.display(),
            checkpoint
                .git_ref
                .as_deref()
                .map(|r| format!("\"{r}\""))
                .unwrap_or_else(|| "null".to_string()),
        ),
    );
    println!(
        "checkpoint {} created for session {} turn {} ({} entries{})",
        checkpoint.id,
        checkpoint.session_id,
        checkpoint.turn_index,
        checkpoint.entries.len(),
        checkpoint
            .git_ref
            .as_deref()
            .map(|r| format!(", ref {r}"))
            .unwrap_or_default(),
    );
    Ok(())
}

fn run_checkpoint_list(session: Option<String>, data_dir: Option<PathBuf>) -> Result<()> {
    let store = checkpoint_store_for(&data_dir)?;
    let checkpoints = match &session {
        Some(id) => store.list(id)?,
        None => store.list_all()?,
    };
    if checkpoints.is_empty() {
        println!("No checkpoints.");
        return Ok(());
    }
    for checkpoint in checkpoints {
        println!(
            "{} session={} turn={} {} worktree={}{}",
            checkpoint.id,
            checkpoint.session_id,
            checkpoint.turn_index,
            checkpoint.created_at,
            checkpoint.worktree.display(),
            checkpoint
                .git_ref
                .as_deref()
                .map(|r| format!(" ref={r}"))
                .unwrap_or_default(),
        );
    }
    Ok(())
}

fn run_rewind(
    checkpoint_id: String,
    mode: String,
    project_root: Option<PathBuf>,
    data_dir: Option<PathBuf>,
    session: Option<String>,
) -> Result<()> {
    let mode = RewindMode::parse(&mode).map_err(|e| anyhow!("{e}"))?;
    let store = checkpoint_store_for(&data_dir)?;
    // `--project-root`, when given, must be the checkpoint's worktree:
    // rewinding from the wrong directory is refused rather than
    // applied to a tree the caller did not mean.
    if let Some(root) = &project_root {
        let checkpoint = store.get(&checkpoint_id)?;
        let given = std::fs::canonicalize(root).unwrap_or_else(|_| root.clone());
        if given != checkpoint.worktree {
            return Err(anyhow!(
                "checkpoint {} belongs to worktree {}, not {}",
                checkpoint_id,
                checkpoint.worktree.display(),
                given.display()
            ));
        }
    }
    // Other active sessions' working directories, for the
    // shared-directory refusal. The rewinding session itself (the
    // checkpoint's session, or `--session` when given) is excluded.
    let mut other_active_cwds: Vec<PathBuf> = Vec::new();
    let dir = data_dir.clone().unwrap_or_else(default_data_dir);
    match Store::open(dir.join("deftercode.db")) {
        Ok(session_store) => {
            if let Ok(checkpoint) = store.get(&checkpoint_id) {
                let self_id = session
                    .clone()
                    .unwrap_or_else(|| checkpoint.session_id.clone());
                if let Ok(sessions) = session_store.list_sessions(Some("active")) {
                    for s in sessions {
                        if s.id != self_id && !s.cwd.is_empty() {
                            other_active_cwds.push(PathBuf::from(s.cwd));
                        }
                    }
                }
            }
        }
        // The shared-directory refusal depends on the session store:
        // if it cannot be opened, say so loudly rather than silently
        // rewinding without the check.
        Err(e) => {
            eprintln!("warning: session store unavailable ({e}); shared-directory check skipped")
        }
    }
    // A rewind that cannot complete returns an error (never Ok-partial)
    // — `?` propagates it and this function prints no success line.
    let outcome = store.rewind(&checkpoint_id, mode, &other_active_cwds)?;
    let session_id = session.unwrap_or_else(|| {
        store
            .get(&checkpoint_id)
            .map(|c| c.session_id)
            .unwrap_or_default()
    });
    record_checkpoint_ledger(
        &data_dir,
        &session_id,
        "rewind",
        &format!(
            "{{\"id\":\"{}\",\"session\":\"{}\",\"mode\":\"{}\",\"restored\":{},\"removed\":{}}}",
            outcome.checkpoint_id,
            session_id,
            outcome.mode.as_str(),
            outcome.files_restored,
            outcome.files_removed,
        ),
    );
    println!(
        "rewound to checkpoint {} (mode {}, {} file(s) restored, {} removed)",
        outcome.checkpoint_id,
        outcome.mode.as_str(),
        outcome.files_restored,
        outcome.files_removed,
    );
    Ok(())
}

fn run_config_check(config: Option<PathBuf>) -> Result<()> {
    let cfg = load_app_config(config)?;
    println!("config ok: default provider `{}`", cfg.default_provider);
    let mut names: Vec<&String> = cfg.providers.keys().collect();
    names.sort();
    for name in names {
        let p = &cfg.providers[name];
        let key = if p.is_available() {
            "key available"
        } else {
            "key MISSING (env var unset/empty)"
        };
        println!(
            "  {name}: {} model={} surface={} key_env={} [{key}]",
            p.base_url,
            p.model,
            p.surface.as_str(),
            p.api_key_env
        );
    }
    println!(
        "caps: max_tokens_per_session={} max_tokens_per_day={} max_tool_calls_per_session={} max_wall_clock_ms={}",
        cfg.caps.max_tokens_per_session,
        cfg.caps.max_tokens_per_day,
        cfg.caps.max_tool_calls_per_session,
        cfg.caps.max_wall_clock_ms_per_session
    );
    Ok(())
}

/// Phase 2, DF-2.02 — `defter seed verify`: the full seed check
/// (read-only). Prints one line per check plus the overall verdict;
/// exits 1 when the seed does not verify.
fn run_seed_verify(repo_root: Option<PathBuf>) -> Result<()> {
    let root =
        repo_root.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let report = verify_seed(&root);
    for check in &report.checks {
        println!(
            "{} {} {}",
            if check.passed { "PASS" } else { "FAIL" },
            check.name,
            check.detail
        );
    }
    println!("{}", report.verdict);
    if report.passed {
        Ok(())
    } else {
        std::process::exit(1);
    }
}

/// Phase 2, DF-2.02 — `defter eval show`: the frozen evaluator's
/// version, pin, thresholds, and the loaded eval sets.
fn run_eval_show(evals_dir: Option<PathBuf>, repo_root: Option<PathBuf>) -> Result<()> {
    let root =
        repo_root.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let dir = evals_dir.unwrap_or_else(|| root.join("evals/1.0.0"));
    let sets: Vec<EvalSet> = load_eval_sets(&dir)
        .map_err(|e| anyhow!("loading eval sets from {}: {e}", dir.display()))?;
    let evaluator = EvaluatorVersion::v1_0_0(&canonical_eval_sets(&sets));
    println!("evaluator version {}", evaluator.version);
    println!("pin sha256 {}", evaluator.sha256);
    println!(
        "thresholds: noise_discard_limit={} drift_threshold={:.2} static_checks_version={}",
        evaluator.noise_discard_limit, evaluator.drift_threshold, evaluator.static_checks_version
    );
    println!("eval sets: {} (from {})", sets.len(), dir.display());
    for set in &sets {
        println!(
            "  {}: {} examples (train {}, val {}, holdout {})",
            set.skill,
            set.examples.len(),
            set.examples.iter().filter(|e| e.split == "train").count(),
            set.val().len(),
            set.holdout().len()
        );
    }
    Ok(())
}

/// Phase 2, DF-2.02 — `defter eval run`: score one skill variant
/// against the versioned eval sets.
///
/// Machine-executable example checks run in scratch directories under
/// the data dir; the suite command runs in the repo root. Outcomes for
/// prose-only checks are `NotRun` (never counted as passes). The run
/// is recorded in the experiment log (the store's ledger, kind
/// `eval_run`). Exit 0 on keep, 2 on discard, 1 on error.
#[allow(clippy::too_many_arguments)]
fn run_eval_run(
    skill: String,
    variant: PathBuf,
    original: Option<PathBuf>,
    evals_dir: Option<PathBuf>,
    repo_root: Option<PathBuf>,
    suite_command: String,
    no_suite: bool,
    mechanism: String,
    data_dir: Option<PathBuf>,
) -> Result<()> {
    let root =
        repo_root.unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let dir = evals_dir.unwrap_or_else(|| root.join("evals/1.0.0"));
    let sets: Vec<EvalSet> = load_eval_sets(&dir)
        .map_err(|e| anyhow!("loading eval sets from {}: {e}", dir.display()))?;
    let evaluator = EvaluatorVersion::v1_0_0(&canonical_eval_sets(&sets));
    let variant_content = std::fs::read_to_string(&variant)
        .with_context(|| format!("reading variant file {}", variant.display()))?;
    let original_path = match original {
        Some(path) => path,
        None => match load_user_or_bundled() {
            Ok(index) => index
                .get(&skill)
                .map(|entry| entry.path.clone())
                .ok_or_else(|| anyhow!("skill `{skill}` not found in the skill library"))?,
            Err(e) => {
                return Err(anyhow!(
                    "skill library unavailable ({e}); pass --original explicitly"
                ));
            }
        },
    };
    let original_content = std::fs::read_to_string(&original_path)
        .with_context(|| format!("reading original file {}", original_path.display()))?;

    // Machine-executable example checks (v1.0.0 has none — every
    // example is prose-only, so every outcome here is NotRun until a
    // later evaluator version adds executable checks).
    let data = data_dir.unwrap_or_else(default_data_dir);
    let runner = CommandCheckRunner;
    let mut variant_outcomes: Vec<(String, Outcome)> = Vec::new();
    for set in &sets {
        for example in &set.examples {
            match &example.check {
                Some(MachineCheck::Command { .. }) => {
                    let scratch = data.join("eval-runs").join(&set.skill).join(&example.id);
                    std::fs::create_dir_all(&scratch)
                        .with_context(|| format!("creating scratch dir {}", scratch.display()))?;
                    let outcome = runner.run(
                        example.check.as_ref().expect("checked above"),
                        &scratch,
                        DEFAULT_CHECK_TIMEOUT,
                    );
                    match outcome {
                        defter_core::eval::CheckOutcome::Pass { .. } => {
                            variant_outcomes.push((example.id.clone(), Outcome::Pass));
                        }
                        defter_core::eval::CheckOutcome::Fail { reason, .. } => {
                            eprintln!("check {} failed: {reason}", example.id);
                            variant_outcomes.push((example.id.clone(), Outcome::Fail));
                        }
                    }
                }
                None => {
                    variant_outcomes.push((example.id.clone(), Outcome::NotRun));
                }
            }
        }
    }
    // Baseline outcomes: the original skill has no harness run in this
    // invocation, so its behavioural outcomes are NotRun too — the
    // comparison rests on the static scores (measurable) plus any
    // machine checks that ran above.
    let baseline_outcomes: Vec<(String, Outcome)> = variant_outcomes
        .iter()
        .map(|(id, _)| (id.clone(), Outcome::NotRun))
        .collect();

    let suite_passed = if no_suite {
        None
    } else {
        let argv: Vec<String> = suite_command
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let check = MachineCheck::Command {
            argv,
            expect_exit: 0,
            output_contains: None,
        };
        match runner.run(&check, &root, std::time::Duration::from_secs(600)) {
            defter_core::eval::CheckOutcome::Pass { .. } => Some(true),
            defter_core::eval::CheckOutcome::Fail { reason, .. } => {
                eprintln!("suite gate failed: {reason}");
                Some(false)
            }
        }
    };

    let report = score_variant(
        &evaluator,
        &skill,
        &original_content,
        &variant_content,
        &baseline_outcomes,
        &variant_outcomes,
        &sets,
        suite_passed,
        false,
        &mechanism,
    );
    // Record the run in the experiment log (best-effort: a ledger
    // failure is warned, never fails the scoring itself — the printed
    // report is the record).
    match Store::open(data.join("deftercode.db")) {
        Ok(store) => {
            if let Err(e) = defter_core::eval::score::record_eval_run(&store, &report) {
                eprintln!("warning: experiment-log record failed ({e})");
            }
        }
        Err(e) => eprintln!("warning: session store unavailable ({e}); run not logged"),
    }

    println!(
        "evaluator {} (pin {})",
        report.evaluator_version, report.evaluator_sha256
    );
    println!(
        "skill {skill}: static {}/{} (baseline {}/{}) drift {:.2} suite {:?}",
        report.static_report.score.0,
        report.static_report.score.1,
        report.static_baseline.score.0,
        report.static_baseline.score.1,
        report.drift.similarity,
        report.suite_passed
    );
    for category in &report.categories {
        println!(
            "  {}: val {}/{} -> {}/{} holdout {}/{} -> {}/{} static {}/{} -> {}/{}",
            category.skill,
            category.val_baseline.0,
            category.val_baseline.1,
            category.val_variant.0,
            category.val_variant.1,
            category.holdout_baseline.0,
            category.holdout_baseline.1,
            category.holdout_variant.0,
            category.holdout_variant.1,
            category.static_baseline.0,
            category.static_baseline.1,
            category.static_variant.0,
            category.static_variant.1,
        );
    }
    match &report.verdict {
        defter_core::eval::EvalVerdict::Keep { reason } => {
            println!("verdict: KEEP — {reason}");
            Ok(())
        }
        defter_core::eval::EvalVerdict::Discard { reason } => {
            println!("verdict: DISCARD — {reason}");
            std::process::exit(2);
        }
    }
}

/// `defter learn due` — report which reviews are due for a session.
/// Read-only: no provider call, nothing written.
fn run_learn_due(
    session: String,
    config: Option<PathBuf>,
    data_dir: Option<PathBuf>,
) -> Result<()> {
    let cfg = load_app_config(config)?;
    let data = data_dir.unwrap_or_else(|| data_dir_for(&cfg));
    let store = Store::open(data.join("deftercode.db"))
        .with_context(|| format!("opening store at {}", data.display()))?;
    let learning_cfg = LearningConfig::from_app_config(&cfg);
    for assessment in assess_all(&store, &session, &learning_cfg)? {
        println!(
            "{}: {} — {}",
            assessment.trigger.as_str(),
            if assessment.due { "due" } else { "not due" },
            assessment.reason
        );
    }
    Ok(())
}

/// `defter learn run` — run one background learning pass for a
/// finished session. Exit 0 when the pass completed, 2 when it was
/// abandoned, 1 on error.
#[allow(clippy::too_many_arguments)]
fn run_learn_run(
    session: String,
    trigger: Option<String>,
    provider_name: Option<String>,
    model_override: Option<String>,
    config_path: Option<PathBuf>,
    project_root: Option<PathBuf>,
    mock: bool,
    dry_run: bool,
    data_dir: Option<PathBuf>,
    skills_dir: Option<PathBuf>,
    evals_dir: Option<PathBuf>,
    suite_command: String,
    no_suite: bool,
) -> Result<()> {
    let cfg = load_app_config(config_path)?;
    let root = project_root
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));
    let data = data_dir.unwrap_or_else(|| data_dir_for(&cfg));
    let store = Arc::new(
        Store::open(data.join("deftercode.db"))
            .with_context(|| format!("opening store at {}", data.display()))?,
    );
    // The session must exist; a pass reviews a finished turn, never
    // a session that never happened.
    let _ = store
        .get_session(&session)
        .with_context(|| format!("session `{session}` not found in the store"))?;

    let learning_cfg = LearningConfig::from_app_config(&cfg);
    let trigger = match trigger {
        Some(name) => Trigger::parse(&name)
            .ok_or_else(|| anyhow!("unknown trigger `{name}` (memory_review | skill_review | recovered_failure | manual)"))?,
        None => {
            let due = assess_all(&store, &session, &learning_cfg)?;
            match due.into_iter().find(|a| a.due) {
                Some(assessment) => {
                    println!("trigger: {} — {}", assessment.trigger.as_str(), assessment.reason);
                    assessment.trigger
                }
                None => {
                    println!("no review due for session {session}");
                    std::process::exit(2);
                }
            }
        }
    };

    // Guard 1: the loop optimises only toward the approved seed.
    // A seed that does not verify refuses the pass outright — the
    // repo seed is currently in exactly that state (stale manifest),
    // so a real pass needs a re-issued manifest first.
    let seed_report = verify_seed(&root);
    if !seed_report.passed {
        println!("seed not verified — learning pass refused (Guard 1)");
        for check in &seed_report.checks {
            if !check.passed {
                println!("  {}: {}", check.name, check.detail);
            }
        }
        std::process::exit(2);
    }

    let mut provider_cfg = match &provider_name {
        Some(name) => cfg
            .providers
            .get(name)
            .cloned()
            .ok_or_else(|| anyhow!("unknown provider `{name}`"))?,
        None => cfg.default_provider_config()?.clone(),
    };
    if let Some(model) = model_override {
        provider_cfg.model = model;
    }
    let provider: Arc<dyn defter_core::llm::LlmProvider> = if mock {
        Arc::new(MockProvider::answer_only("{\"writes\": []}"))
    } else {
        provider_for(&provider_cfg)
            .map_err(|e| anyhow!("{e}"))
            .map(Arc::from)?
    };

    let skills_dir = skills_dir
        .or_else(|| cfg.skills_dir.clone())
        .unwrap_or_else(user_skills_dir);
    let mut registry = ToolRegistry::new(ToolConfig {
        project_root: root.clone(),
        max_output_bytes: cfg.caps.max_output_bytes_per_tool_call,
        ..ToolConfig::default()
    });
    if let Ok(index) = SkillIndex::load(&skills_dir) {
        registry = registry.with_skill_loader(Arc::new(SkillIndexLoader::new(Arc::new(index))));
    } else {
        eprintln!(
            "warning: skill library unavailable at {}; the fork's `skill` calls will fail",
            skills_dir.display()
        );
    }
    registry = registry.with_session_searcher(Arc::new(StoreSessionSearcher::new(store.clone())));
    let registry = Arc::new(registry);

    // Evaluator gate: the suite runs once per pass, not once per
    // proposal. A keep requires it to pass.
    let evals = evals_dir.unwrap_or_else(|| default_evals_dir(&root));
    let sets: Vec<EvalSet> = load_eval_sets(&evals)
        .map_err(|e| anyhow!("loading eval sets from {}: {e}", evals.display()))?;
    let evaluator = EvaluatorVersion::v1_0_0(&canonical_eval_sets(&sets));
    let runner = CommandCheckRunner;
    let suite_passed = if no_suite {
        None
    } else {
        let argv: Vec<String> = suite_command
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let check = MachineCheck::Command {
            argv,
            expect_exit: 0,
            output_contains: None,
        };
        match runner.run(&check, &root, std::time::Duration::from_secs(600)) {
            defter_core::eval::CheckOutcome::Pass { .. } => Some(true),
            defter_core::eval::CheckOutcome::Fail { reason, .. } => {
                eprintln!("suite gate failed: {reason}");
                Some(false)
            }
        }
    };
    let gate = WriteGate::new(evaluator, sets, suite_passed, data.clone());

    let deps = PassDeps {
        provider,
        registry,
        gate,
        skills_dir,
        seed_verified: true,
        dry_run,
    };
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building tokio runtime")?;
    let outcome = rt
        .block_on(run_pass(&store, &session, trigger, &learning_cfg, deps))
        .map_err(|e| anyhow!("learning pass failed: {e}"))?;

    println!(
        "learn {} pass {}: {:?} — {} (iterations {}, input {} tokens, partial_context {})",
        trigger.as_str(),
        outcome.pass_id,
        outcome.status,
        outcome.reason,
        outcome.iterations,
        outcome.input_tokens,
        outcome.partial_context
    );
    match outcome.status {
        PassStatus::Completed => Ok(()),
        PassStatus::Abandoned => std::process::exit(2),
    }
}

fn run_print(
    prompt: String,
    provider_name: Option<String>,
    model_override: Option<String>,
    config_path: Option<PathBuf>,
    project_root: Option<PathBuf>,
    mock: bool,
) -> Result<()> {
    let cfg = load_app_config(config_path)?;
    let mut provider_cfg = match &provider_name {
        Some(name) => cfg
            .providers
            .get(name)
            .cloned()
            .ok_or_else(|| anyhow!("unknown provider `{name}`"))?,
        None => cfg.default_provider_config()?.clone(),
    };
    if let Some(model) = model_override {
        provider_cfg.model = model;
    }
    let project_root = project_root
        .unwrap_or_else(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")));

    // Store (token accounting, durable inbox, session history).
    let db_path = data_dir_for(&cfg).join("deftercode.db");
    let store = Arc::new(
        Store::open(&db_path).with_context(|| format!("opening store at {}", db_path.display()))?,
    );

    // Skill index (bundled starter library when no user library
    // exists); a broken index degrades to "no skills", never a crash.
    let skill_index: Option<Arc<SkillIndex>> = match load_user_or_bundled() {
        Ok(index) => Some(Arc::new(index)),
        Err(e) => {
            eprintln!("warning: skill index unavailable ({e}); continuing without skills");
            None
        }
    };

    let budgets = cfg.caps.to_budgets();
    let provider: Arc<dyn defter_core::llm::LlmProvider> = if mock {
        Arc::new(MockProvider::read_then_answer(
            "README.md",
            "Mock run complete: the task was executed against the mock provider (no LLM call, no key).",
        ))
    } else {
        provider_for(&provider_cfg)
            .map_err(|e| anyhow!("{e}"))
            .map(Arc::from)?
    };

    // Registry + subagent wiring (the cycle is broken by the runner's
    // set-once registry slot — see `LoopSubagentRunner`).
    let tool_cfg = ToolConfig {
        project_root: project_root.clone(),
        max_output_bytes: cfg.caps.max_output_bytes_per_tool_call,
        ..ToolConfig::default()
    };
    let runner = Arc::new(LoopSubagentRunner::new(
        provider.clone(),
        Some(store.clone()),
        skill_index.clone(),
        budgets,
        project_root.clone(),
    ));
    let mut registry = ToolRegistry::new(tool_cfg).with_subagent(runner.clone());
    if let Some(index) = &skill_index {
        registry = registry.with_skill_loader(Arc::new(SkillIndexLoader::new(index.clone())));
    }
    registry = registry.with_session_searcher(Arc::new(StoreSessionSearcher::new(store.clone())));
    let registry = Arc::new(registry);
    runner.set_registry(registry.clone());

    let mut agent_loop = AgentLoop::new(
        provider,
        registry,
        Some(store),
        skill_index,
        AgentConfig {
            project_root,
            budgets,
            max_retries: provider_cfg.max_retries,
        },
    );

    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .context("building tokio runtime")?;
    let outcome = rt
        .block_on(agent_loop.run_task(&prompt, None))
        .map_err(|e| anyhow!("agent loop failed: {e}"))?;

    println!("{}", outcome.text);
    eprintln!(
        "defter --print done: session={} steps={} tool_calls={} tokens={} prompt + {} completion ({} cached, {} reasoning){}",
        outcome.session_id,
        outcome.steps,
        outcome.tool_calls,
        outcome.usage.prompt_tokens,
        outcome.usage.completion_tokens,
        outcome.usage.cached_tokens,
        outcome.usage.reasoning_tokens,
        if outcome.compacted {
            " [compacted]"
        } else {
            ""
        }
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_parses_no_subcommand() {
        let cli = Cli::try_parse_from(["defter"]).expect("bare defter must parse");
        assert!(cli.command.is_none());
    }

    #[test]
    fn cli_parses_tui_smoke_test() {
        let cli = Cli::try_parse_from(["defter", "tui", "--smoke-test"])
            .expect("defter tui --smoke-test must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Tui { smoke_test: true })
        ));
    }

    #[test]
    fn cli_parses_print() {
        let cli = Cli::try_parse_from(["defter", "print", "--mock", "fix the bug"])
            .expect("defter print must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Print { mock: true, .. })
        ));
    }

    #[test]
    fn cli_parses_driver_passthrough() {
        let cli = Cli::try_parse_from([
            "defter",
            "driver",
            "--protocol-version",
            "--project-root",
            "/tmp/proj",
        ])
        .expect("defter driver must parse with passthrough args");
        assert!(matches!(
            cli.command,
            Some(Command::Driver { args })
                if args == vec!["--protocol-version", "--project-root", "/tmp/proj"]
        ));
    }

    #[test]
    fn cli_parses_config_check() {
        let cli = Cli::try_parse_from(["defter", "config-check"])
            .expect("defter config-check must parse");
        assert!(matches!(cli.command, Some(Command::ConfigCheck { .. })));
    }

    #[test]
    fn cli_parses_rewind_modes() {
        for mode in ["revert-files", "keep-files"] {
            let cli = Cli::try_parse_from(["defter", "rewind", "abc-123", "--mode", mode])
                .expect("defter rewind must parse");
            assert!(matches!(
                cli.command,
                Some(Command::Rewind { checkpoint, .. }) if checkpoint == "abc-123"
            ));
        }
    }

    #[test]
    fn cli_parses_checkpoint_create_and_list() {
        let cli = Cli::try_parse_from([
            "defter",
            "checkpoint",
            "create",
            "--session",
            "sess-1",
            "--turn",
            "3",
        ])
        .expect("defter checkpoint create must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Checkpoint {
                command: CheckpointCommand::Create { turn: 3, .. }
            })
        ));
        let cli = Cli::try_parse_from(["defter", "checkpoint", "list", "--session", "sess-1"])
            .expect("defter checkpoint list must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Checkpoint {
                command: CheckpointCommand::List { .. }
            })
        ));
    }

    #[test]
    fn cli_parses_seed_verify_and_eval() {
        let cli = Cli::try_parse_from(["defter", "seed", "verify"])
            .expect("defter seed verify must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Seed {
                command: SeedCommand::Verify { .. }
            })
        ));
        let cli = Cli::try_parse_from([
            "defter",
            "eval",
            "run",
            "--skill",
            "test-first-change",
            "--variant",
            "/tmp/variant.md",
        ])
        .expect("defter eval run must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Eval {
                command: EvalCommand::Run { .. }
            })
        ));
        let cli =
            Cli::try_parse_from(["defter", "eval", "show"]).expect("defter eval show must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Eval {
                command: EvalCommand::Show { .. }
            })
        ));
    }

    // Plan §8.3 B8: CLI options are scoped per command. The model /
    // prompt flags (--provider, --model, --mock) live only on `print`;
    // lifecycle commands (tui, config-check, version) must reject
    // them. `driver` is trailing passthrough by design, so defter
    // forwards the flags verbatim and the driver binary rejects them.
    #[test]
    fn cli_options_scoped_per_command() {
        for sub in ["tui", "config-check", "version", "rewind"] {
            for flag in ["--model", "--provider", "--mock"] {
                assert!(
                    Cli::try_parse_from(["defter", sub, flag, "x"]).is_err(),
                    "defter {sub} must reject {flag}"
                );
            }
        }
        let cli = Cli::try_parse_from([
            "defter",
            "print",
            "--model",
            "m",
            "--provider",
            "p",
            "--mock",
            "fix the bug",
        ])
        .expect("defter print must accept the model flags");
        assert!(matches!(
            cli.command,
            Some(Command::Print {
                model: Some(_),
                provider: Some(_),
                mock: true,
                ..
            })
        ));
        let cli = Cli::try_parse_from(["defter", "driver", "--model", "x"])
            .expect("defter driver forwards args verbatim");
        assert!(matches!(
            cli.command,
            Some(Command::Driver { args }) if args == vec!["--model", "x"]
        ));
    }

    #[test]
    fn cli_parses_learn_run_and_due() {
        let cli = Cli::try_parse_from([
            "defter",
            "learn",
            "run",
            "--session",
            "sess-1",
            "--trigger",
            "memory_review",
            "--mock",
            "--dry-run",
        ])
        .expect("defter learn run must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Learn {
                command: LearnCommand::Run {
                    session,
                    trigger: Some(_),
                    mock: true,
                    dry_run: true,
                    ..
                }
            }) if session == "sess-1"
        ));
        let cli = Cli::try_parse_from(["defter", "learn", "due", "--session", "sess-1"])
            .expect("defter learn due must parse");
        assert!(matches!(
            cli.command,
            Some(Command::Learn {
                command: LearnCommand::Due { session, .. }
            }) if session == "sess-1"
        ));
    }
}
