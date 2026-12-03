//! `defter-tui` — thin binary: launch the DefterCode full-screen TUI.
//!
//! `--smoke-test` draws one frame on a test backend and exits 0 (CI, no
//! TTY required). `--demo-events` runs the interactive TUI against a
//! scripted stub agent loop (fake `AgentEvent`s, no LLM call) so the TUI
//! can be exercised on a real coding task before slice 1.1 lands.

use anyhow::Result;
use clap::{Parser, ValueEnum};
use defter_tui::{run_interactive_with, smoke_test, theme::Theme};

/// Theme choice for the TUI.
#[derive(Debug, Clone, Copy, ValueEnum)]
enum ThemeArg {
    Dark,
    Light,
}

impl From<ThemeArg> for Theme {
    fn from(arg: ThemeArg) -> Self {
        match arg {
            ThemeArg::Dark => Theme::DARK,
            ThemeArg::Light => Theme::LIGHT,
        }
    }
}

/// DefterCode TUI (Phase 1, slice 1.2).
#[derive(Parser)]
#[command(name = "defter-tui", version, about = "DefterCode full-screen TUI")]
struct Args {
    /// Draw one frame on a test backend and exit 0 (no TTY required).
    #[arg(long)]
    smoke_test: bool,
    /// Answer every prompt with a scripted stub agent-event stream
    /// (no LLM call; for testing before slice 1.1 lands).
    #[arg(long)]
    demo_events: bool,
    /// Colour theme.
    #[arg(long, value_enum, default_value = "dark")]
    theme: ThemeArg,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.smoke_test {
        smoke_test()
    } else {
        run_interactive_with(args.theme.into(), args.demo_events)
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cli_parses_smoke_test_and_demo_flags() {
        use clap::Parser;
        let args = super::Args::try_parse_from([
            "defter-tui",
            "--smoke-test",
            "--demo-events",
            "--theme",
            "light",
        ])
        .expect("flags must parse");
        assert!(args.smoke_test);
        assert!(args.demo_events);
        assert!(matches!(args.theme, super::ThemeArg::Light));
    }
}
