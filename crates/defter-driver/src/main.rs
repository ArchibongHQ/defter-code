//! `defter-driver` — thin binary: agent-driver mode (Phase 1 slice 1.5).
//!
//! Stdio NDJSON JSON-RPC executor (frozen protocol v1.0,
//! `docs/contracts/01-driver-protocol.md`). No LLM client is linked
//! into this binary: it only executes tools. A coding agent does the
//! reasoning; this process burns zero LLM tokens.
//!
//! Startup order (contract §6.5): the fail-closed key check runs
//! FIRST, before any protocol I/O — a configured provider key
//! refuses startup with exit code 3 and nothing on stdout. Then the
//! server is built and the stdio loop runs until `shutdown`, EOF, or
//! a signal (graceful exit, 5 s cap — cleanup here is just dropping
//! the server, which closes the store).

use std::path::PathBuf;
use std::process::ExitCode;

use anyhow::Result;
use clap::Parser;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use defter_core::driver::{
    DriverConfig, DriverServer, ServerExit, check_fail_closed, default_db_path,
    protocol::{ERR_PARSE, error_response, null_id},
};
use defter_core::driver::{MAX_MESSAGE_BYTES, PROTOCOL_VERSION};
use defter_core::safety::Policy;

/// DefterCode driver mode (stdio JSON-RPC executor, no LLM inside).
#[derive(Parser)]
#[command(
    name = "defter-driver",
    version,
    about = "DefterCode agent-driver mode (stdio JSON-RPC executor)"
)]
struct Args {
    /// Print the frozen protocol version and exit.
    #[arg(long)]
    protocol_version: bool,
    /// Project root tools are pinned inside (default: current directory).
    #[arg(long)]
    project_root: Option<PathBuf>,
    /// Data directory holding deftercode.db
    /// (default: ~/.local/share/deftercode).
    #[arg(long)]
    data_dir: Option<PathBuf>,
    /// Skill library directory (default: user library, else bundled).
    #[arg(long)]
    skills_dir: Option<PathBuf>,
    /// Provider config file scanned by the fail-closed key check, in
    /// addition to ./config.toml and ~/.deftercode/config.toml.
    #[arg(long)]
    config: Option<PathBuf>,
    /// Permission policy file (default: shipped default policy).
    #[arg(long)]
    policy: Option<PathBuf>,
    /// Maximum tool calls per session (default 1000).
    #[arg(long)]
    max_tool_calls: Option<u64>,
    /// Maximum wall-clock per session in ms (default 3600000).
    #[arg(long)]
    max_wall_clock_ms: Option<u64>,
}

#[tokio::main]
async fn main() -> ExitCode {
    let args = Args::parse();
    if args.protocol_version {
        println!("driver protocol_version: {PROTOCOL_VERSION}");
        return ExitCode::from(0);
    }
    // Tracing goes to stderr only — stdout is protocol responses.
    tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_writer(std::io::stderr)
        .init();
    match run(args).await {
        Ok(code) => ExitCode::from(code),
        Err(e) => {
            eprintln!("defter-driver: {e:#}");
            ExitCode::from(1)
        }
    }
}

async fn run(args: Args) -> Result<u8> {
    // 1. Fail-closed key check BEFORE any protocol I/O (contract §6.5).
    let mut config_paths = vec![PathBuf::from("config.toml")];
    if let Some(home) = std::env::var_os("HOME") {
        config_paths.push(PathBuf::from(home).join(".deftercode").join("config.toml"));
    }
    if let Some(extra) = &args.config {
        config_paths.push(extra.clone());
    }
    if let Err(source) = check_fail_closed(&config_paths) {
        // One line to stderr, exit 3, NOTHING on stdout.
        eprintln!("driver mode refuses to start: provider key configured ({source})");
        return Ok(3);
    }
    // 2. Build the server.
    let project_root = match args.project_root {
        Some(p) => p,
        None => std::env::current_dir()?,
    };
    let db_path = match args.data_dir {
        Some(dir) => dir.join("deftercode.db"),
        None => default_db_path(),
    };
    let policy = match &args.policy {
        Some(path) => Some(
            Policy::from_file(path)
                .map_err(|e| anyhow::anyhow!("cannot load policy {}: {e}", path.display()))?,
        ),
        None => None,
    };
    let mut config = DriverConfig {
        project_root,
        db_path,
        skills_dir: args.skills_dir,
        policy,
        ..DriverConfig::default()
    };
    if let Some(n) = args.max_tool_calls {
        config.max_tool_calls_per_session = n;
    }
    if let Some(ms) = args.max_wall_clock_ms {
        config.max_wall_clock_ms_per_session = ms;
    }
    let mut server = DriverServer::new(config)?;
    // 3. Stdio loop until shutdown, EOF, or a signal.
    run_stdio(&mut server).await
}

async fn run_stdio(server: &mut DriverServer) -> Result<u8> {
    let stdin = tokio::io::stdin();
    let mut reader = BufReader::new(stdin);
    let mut stdout = tokio::io::stdout();
    let mut sigint = Box::pin(tokio::signal::ctrl_c());
    let mut sigterm = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())?;
    loop {
        let mut buf: Vec<u8> = Vec::new();
        tokio::select! {
            result = reader.read_until(b'\n', &mut buf) => {
                let n = result?;
                if n == 0 {
                    // EOF: exit 0 after finishing any in-flight call
                    // (the loop is sequential, so nothing is in flight).
                    return Ok(0);
                }
                if buf.len() > MAX_MESSAGE_BYTES {
                    // Oversized message: -32700, connection NOT torn
                    // down (contract §2). `read_until` already consumed
                    // the whole line; a hostile multi-MB line is held
                    // in memory once — acceptable for local stdio.
                    let resp = error_response(
                        &null_id(),
                        ERR_PARSE,
                        "Parse error: message exceeds 1 MiB",
                        None,
                    );
                    write_response(&mut stdout, &resp).await?;
                    continue;
                }
                let text = match std::str::from_utf8(&buf) {
                    Ok(t) => t,
                    Err(_) => {
                        let resp = error_response(
                            &null_id(),
                            ERR_PARSE,
                            "Parse error: message is not UTF-8",
                            None,
                        );
                        write_response(&mut stdout, &resp).await?;
                        continue;
                    }
                };
                let (response, exit) = server.handle(text).await;
                write_response(&mut stdout, &response).await?;
                if let ServerExit::Exit(code) = exit {
                    return Ok(code as u8);
                }
            }
            _ = &mut sigint => {
                eprintln!("defter-driver: SIGINT received, shutting down");
                return Ok(0);
            }
            _ = sigterm.recv() => {
                eprintln!("defter-driver: SIGTERM received, shutting down");
                return Ok(0);
            }
        }
    }
}

async fn write_response(
    stdout: &mut tokio::io::Stdout,
    response: &serde_json::Value,
) -> Result<()> {
    let mut text = serde_json::to_string(response)?;
    text.push('\n');
    stdout.write_all(text.as_bytes()).await?;
    stdout.flush().await?;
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

    #[test]
    fn cli_parses_driver_flags() {
        use clap::Parser;
        let args = super::Args::try_parse_from([
            "defter-driver",
            "--project-root",
            "/tmp/proj",
            "--data-dir",
            "/tmp/data",
            "--skills-dir",
            "/tmp/skills",
            "--config",
            "/tmp/config.toml",
            "--policy",
            "/tmp/policy.toml",
            "--max-tool-calls",
            "10",
            "--max-wall-clock-ms",
            "60000",
        ])
        .expect("driver flags must parse");
        assert_eq!(args.project_root.unwrap().to_str().unwrap(), "/tmp/proj");
        assert_eq!(args.data_dir.unwrap().to_str().unwrap(), "/tmp/data");
        assert_eq!(args.skills_dir.unwrap().to_str().unwrap(), "/tmp/skills");
        assert_eq!(args.config.unwrap().to_str().unwrap(), "/tmp/config.toml");
        assert_eq!(args.policy.unwrap().to_str().unwrap(), "/tmp/policy.toml");
        assert_eq!(args.max_tool_calls, Some(10));
        assert_eq!(args.max_wall_clock_ms, Some(60_000));
    }
}
