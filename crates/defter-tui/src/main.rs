//! `defter-tui` — thin binary: launch the DefterCode full-screen TUI.
//!
//! Phase 0: empty TUI only. `--smoke-test` draws one frame on a test
//! backend and exits 0 (CI, no TTY required).

use anyhow::Result;
use clap::Parser;
use defter_tui::{run_interactive, smoke_test};

/// DefterCode TUI (Phase 0 — empty).
#[derive(Parser)]
#[command(name = "defter-tui", version, about = "DefterCode full-screen TUI")]
struct Args {
    /// Draw one frame on a test backend and exit 0 (no TTY required).
    #[arg(long)]
    smoke_test: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.smoke_test {
        smoke_test()
    } else {
        run_interactive()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn cli_parses_smoke_test_flag() {
        use clap::Parser;
        let args = super::Args::try_parse_from(["defter-tui", "--smoke-test"])
            .expect("--smoke-test must parse");
        assert!(args.smoke_test);
    }
}
