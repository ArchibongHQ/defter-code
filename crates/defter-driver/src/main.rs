//! `defter-driver` — thin binary: Jarvis-driver mode (Phase 0 stub).
//!
//! Phase 0: stub only. The stdio JSON-RPC protocol is frozen by slice 0.3
//! as documentation; no protocol implementation exists yet, and this binary
//! performs no tool execution and makes no LLM call.

use anyhow::Result;
use clap::Parser;

/// DefterCode driver mode (Phase 0 — stub, no protocol yet).
#[derive(Parser)]
#[command(
    name = "defter-driver",
    version,
    about = "DefterCode Jarvis-driver mode (stdio JSON-RPC executor)"
)]
struct Args {
    /// Print the frozen protocol version and exit (stub).
    #[arg(long)]
    protocol_version: bool,
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.protocol_version {
        // Protocol version frozen by slice 0.3; echoed here as a stub.
        println!("driver protocol_version: 1");
        return Ok(());
    }
    println!("defter-driver: Phase 0 stub — driver protocol not implemented yet (Phase 1.5).");
    println!("See docs/contracts/01-driver-protocol.md (slice 0.3) for the frozen protocol.");
    Ok(())
}

#[cfg(test)]
mod tests {
    #[test]
    fn cli_parses_protocol_version_flag() {
        use clap::Parser;
        let args = super::Args::try_parse_from(["defter-driver", "--protocol-version"])
            .expect("--protocol-version must parse");
        assert!(args.protocol_version);
    }
}
