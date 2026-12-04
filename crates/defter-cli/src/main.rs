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

use defter_core::llm::{
    AgentConfig, AgentLoop, LoopSubagentRunner, MockProvider, load_config, load_config_or_default,
    provider_for,
};
use defter_core::skills::{SkillIndex, load_user_or_bundled};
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

    // Plan §8.3 B8: CLI options are scoped per command. The model /
    // prompt flags (--provider, --model, --mock) live only on `print`;
    // lifecycle commands (tui, config-check, version) must reject
    // them. `driver` is trailing passthrough by design, so defter
    // forwards the flags verbatim and the driver binary rejects them.
    #[test]
    fn cli_options_scoped_per_command() {
        for sub in ["tui", "config-check", "version"] {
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
}
