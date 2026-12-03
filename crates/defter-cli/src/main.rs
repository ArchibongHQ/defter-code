//! `defter` — thin CLI binary wiring the DefterCode surfaces together.
//!
//! Phase 0: `--help` / `--version` work; subcommands are stubs that report
//! their Phase 1 slice. No LLM call, no tool execution.

use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{EnvFilter, fmt};

/// DefterCode — a lean Rust coding agent (Phase 0 skeleton).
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
    /// Show the core library description (Phase 0 stub).
    Version,
    /// Launch the full-screen TUI (Phase 0: empty TUI).
    Tui {
        /// Draw one frame on a test backend and exit 0 (no TTY required).
        #[arg(long)]
        smoke_test: bool,
    },
    /// Run Jarvis-driver mode (Phase 0 stub — no protocol yet).
    Driver,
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
            println!("Run `defter --help` for subcommands. Phase 0 skeleton — no features yet.");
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
        Some(Command::Driver) => {
            println!(
                "defter driver: Phase 0 stub — driver protocol not implemented yet (Phase 1.5)."
            );
            Ok(())
        }
    }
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
}
