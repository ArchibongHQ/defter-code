//! Protocol-conformance tests for the `defter-driver` binary, run
//! over real stdio (NDJSON in, NDJSON out) against the built binary.
//!
//! These are the contract §8 checks that need a process: the
//! initialize → tools/list → tools/call → shutdown flow, the
//! fail-closed no-key rule (exit 3, nothing on stdout), version
//! refusal (exit 2), and EOF exit 0. In-process session behaviour
//! (approval, budgets, isolation, ledger) is covered by the
//! `defter-core` driver unit tests instead.

use std::io::{BufRead, BufReader, Read, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use serde_json::{Value, json};
use tempfile::TempDir;

struct Proc {
    child: Child,
    stdin: ChildStdin,
    lines: mpsc::Receiver<String>,
    stderr_buf: Arc<Mutex<String>>,
}

impl Proc {
    fn spawn(args: &[&str], extra_env: &[(&str, &str)]) -> Self {
        let bin = env!("CARGO_BIN_EXE_defter-driver");
        let mut cmd = Command::new(bin);
        cmd.args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        // Clean env: no *_API_KEY anywhere, so the fail-closed check
        // only fires when a test sets one deliberately.
        cmd.env_clear();
        cmd.env("PATH", std::env::var("PATH").unwrap_or_default());
        for (k, v) in extra_env {
            cmd.env(k, v);
        }
        let mut child = cmd.spawn().expect("defter-driver must spawn");
        let stdin = child.stdin.take().unwrap();
        let stdout = child.stdout.take().unwrap();
        let stderr = child.stderr.take().unwrap();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let mut reader = BufReader::new(stdout);
            loop {
                let mut line = String::new();
                match reader.read_line(&mut line) {
                    Ok(0) => break,
                    Ok(_) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        let stderr_buf = Arc::new(Mutex::new(String::new()));
        let buf = Arc::clone(&stderr_buf);
        std::thread::spawn(move || {
            let mut text = String::new();
            let mut reader = BufReader::new(stderr);
            let _ = reader.read_to_string(&mut text);
            *buf.lock().unwrap() = text;
        });
        Proc {
            child,
            stdin,
            lines: rx,
            stderr_buf,
        }
    }

    fn send(&mut self, request: &Value) {
        writeln!(self.stdin, "{request}").unwrap();
        self.stdin.flush().unwrap();
    }

    fn recv(&self) -> Value {
        let line = self
            .lines
            .recv_timeout(Duration::from_secs(20))
            .expect("timed out waiting for a driver response");
        serde_json::from_str(&line).expect("driver stdout must be one JSON value per line")
    }

    /// Close stdin (EOF) and wait for exit; returns (exit code, stderr).
    fn finish(mut self) -> (Option<i32>, String) {
        drop(self.stdin);
        let status = self.child.wait().expect("driver must exit");
        // Give the stderr-collector thread a moment to flush.
        std::thread::sleep(Duration::from_millis(200));
        let stderr = self.stderr_buf.lock().unwrap().clone();
        (status.code(), stderr)
    }
}

struct Env {
    _tmp: TempDir,
    home: std::path::PathBuf,
    proj: std::path::PathBuf,
    data: std::path::PathBuf,
}

fn env() -> Env {
    let tmp = tempfile::tempdir().unwrap();
    let home = tmp.path().join("home");
    let proj = tmp.path().join("proj");
    let data = tmp.path().join("data");
    for dir in [&home, &proj, &data] {
        std::fs::create_dir_all(dir).unwrap();
    }
    Env {
        _tmp: tmp,
        home,
        proj,
        data,
    }
}

fn seed_skills_dir() -> std::path::PathBuf {
    // The bundled starter library in this repo (read-only here).
    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../seed/skills")
}

fn driver_args(env: &Env) -> Vec<String> {
    vec![
        "--project-root".to_string(),
        env.proj.to_string_lossy().into_owned(),
        "--data-dir".to_string(),
        env.data.to_string_lossy().into_owned(),
        "--skills-dir".to_string(),
        seed_skills_dir().to_string_lossy().into_owned(),
    ]
}

fn initialize(proc: &mut Proc, version: &str) -> Value {
    proc.send(&json!({
        "jsonrpc": "2.0", "id": 1, "method": "initialize",
        "params": {
            "protocol_version": version,
            "client_name": "jarvis-stdio-test",
            "client_version": "0.1.0-test",
        },
    }));
    proc.recv()
}

#[test]
fn protocol_conformance_initialize_list_call_shutdown() {
    let env = env();
    let args = driver_args(&env);
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut proc = Proc::spawn(&arg_refs, &[("HOME", env.home.to_str().unwrap())]);
    let init = initialize(&mut proc, "1.0");
    assert!(init.get("error").is_none(), "{init}");
    assert_eq!(init["result"]["protocol_version"], "1.0");
    assert_eq!(init["result"]["server_name"], "deftercode");
    assert!(init["result"]["session_id"].is_string());
    assert_eq!(init["result"]["capabilities"]["approval_policy"], "default");
    assert_eq!(init["result"]["capabilities"]["max_output_bytes"], 204_800);

    proc.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/list", "params": {}}));
    let list = proc.recv();
    let tools = list["result"]["tools"].as_array().unwrap();
    assert_eq!(tools.len(), 13);
    assert!(tools.iter().any(|t| t["name"] == "bash"));
    assert!(
        tools
            .iter()
            .find(|t| t["name"] == "bash")
            .unwrap()
            .get("output_cap_bytes")
            .is_some_and(|v| v.as_u64() == Some(204_800))
    );

    proc.send(&json!({"jsonrpc": "2.0", "id": 3, "method": "tools/call",
        "params": {"name": "bash", "arguments": {"command": "echo hello-stdio"}}}));
    let out = proc.recv();
    assert!(out.get("error").is_none(), "{out}");
    assert_eq!(out["result"]["isError"], false);
    assert!(
        out["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("hello-stdio")
    );
    assert_eq!(out["result"]["data"]["exit_code"], 0);

    // A real write + read through the driver (approved per call).
    proc.send(&json!({"jsonrpc": "2.0", "id": 4, "method": "tools/call",
        "params": {"name": "write", "arguments": {"path": "hello.txt", "content": "via driver\n"}, "approved": true}}));
    let wrote = proc.recv();
    assert_eq!(wrote["result"]["isError"], false, "{wrote}");
    proc.send(&json!({"jsonrpc": "2.0", "id": 5, "method": "tools/call",
        "params": {"name": "read", "arguments": {"path": "hello.txt"}}}));
    let read = proc.recv();
    assert_eq!(read["result"]["content"][0]["text"], "via driver\n");

    // The driver session is listed (one persisted driver session).
    proc.send(&json!({"jsonrpc": "2.0", "id": 6, "method": "session/list", "params": {}}));
    let sessions = proc.recv();
    assert_eq!(sessions["result"]["total"], 1);

    // Skills come from the bundled library.
    proc.send(&json!({"jsonrpc": "2.0", "id": 7, "method": "skills/list", "params": {}}));
    let skills = proc.recv();
    assert!(skills["result"]["total"].as_u64().unwrap() >= 10);

    proc.send(&json!({"jsonrpc": "2.0", "id": 8, "method": "shutdown", "params": {}}));
    let down = proc.recv();
    assert_eq!(down["result"]["ok"], true);

    let (code, stderr) = proc.finish();
    assert_eq!(code, Some(0), "stderr: {stderr}");
    // Token accounting: every event line records zero LLM tokens.
    assert!(
        stderr.contains("\"llm_tokens\":0"),
        "expected llm_tokens:0 in driver log, stderr was: {stderr}"
    );
    assert!(!stderr.contains("panicked"), "stderr: {stderr}");
}

#[test]
fn fail_closed_with_api_key_in_env() {
    let env = env();
    let args = driver_args(&env);
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let proc = Proc::spawn(
        &arg_refs,
        &[
            ("HOME", env.home.to_str().unwrap()),
            ("DEFTER_API_KEY", "sk-test-key"),
        ],
    );
    let (code, stderr) = proc.finish();
    assert_eq!(code, Some(3), "stderr: {stderr}");
    assert!(
        stderr.contains("driver mode refuses to start: provider key configured"),
        "stderr: {stderr}"
    );
    assert!(stderr.contains("DEFTER_API_KEY"), "stderr: {stderr}");
    assert!(
        !stderr.contains("sk-test-key"),
        "stderr must never echo a key"
    );
}

#[test]
fn fail_closed_with_any_api_key_var() {
    let env = env();
    let args = driver_args(&env);
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let proc = Proc::spawn(
        &arg_refs,
        &[
            ("HOME", env.home.to_str().unwrap()),
            ("SOME_PROVIDER_API_KEY", "x"),
        ],
    );
    let (code, stderr) = proc.finish();
    assert_eq!(code, Some(3), "stderr: {stderr}");
}

#[test]
fn fail_closed_with_key_in_config_file() {
    let env = env();
    let config = env.home.join("config.toml");
    std::fs::write(
        &config,
        "[providers.meta]\nbase_url = \"https://api.example.test/v1\"\nmodel = \"m\"\nsurface = \"responses\"\napi_key = \"sk-live-key\"\n",
    )
    .unwrap();
    let mut args = driver_args(&env);
    args.push("--config".to_string());
    args.push(config.to_string_lossy().into_owned());
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let proc = Proc::spawn(&arg_refs, &[("HOME", env.home.to_str().unwrap())]);
    let (code, stderr) = proc.finish();
    assert_eq!(code, Some(3), "stderr: {stderr}");
    assert!(stderr.contains("api_key"), "stderr: {stderr}");
    assert!(
        !stderr.contains("sk-live-key"),
        "stderr must never echo a key"
    );
}

#[test]
fn config_api_key_env_unset_starts_fine() {
    let env = env();
    let config = env.home.join("config.toml");
    std::fs::write(
        &config,
        "[providers.meta]\nbase_url = \"https://api.example.test/v1\"\nmodel = \"m\"\nsurface = \"responses\"\napi_key_env = \"DEFTER_API_KEY\"\n",
    )
    .unwrap();
    let mut args = driver_args(&env);
    args.push("--config".to_string());
    args.push(config.to_string_lossy().into_owned());
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut proc = Proc::spawn(&arg_refs, &[("HOME", env.home.to_str().unwrap())]);
    let init = initialize(&mut proc, "1.0");
    assert!(init.get("error").is_none(), "{init}");
    proc.send(&json!({"jsonrpc": "2.0", "id": 2, "method": "shutdown", "params": {}}));
    let _ = proc.recv();
    let (code, _) = proc.finish();
    assert_eq!(code, Some(0));
}

#[test]
fn version_unsupported_exits_two() {
    let env = env();
    let args = driver_args(&env);
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut proc = Proc::spawn(&arg_refs, &[("HOME", env.home.to_str().unwrap())]);
    let resp = initialize(&mut proc, "2.0");
    assert_eq!(resp["error"]["code"], -32001, "{resp}");
    let (code, _) = proc.finish();
    assert_eq!(code, Some(2));
}

#[test]
fn eof_exits_zero() {
    let env = env();
    let args = driver_args(&env);
    let arg_refs: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    let mut proc = Proc::spawn(&arg_refs, &[("HOME", env.home.to_str().unwrap())]);
    let init = initialize(&mut proc, "1.0");
    assert!(init.get("error").is_none(), "{init}");
    let (code, _) = proc.finish();
    assert_eq!(code, Some(0));
}
