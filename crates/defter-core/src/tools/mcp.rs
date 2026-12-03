//! MCP client (plan §2.5): JSON-RPC 2.0 over stdio, hand-rolled on
//! `tokio::process` + `serde_json`. Client only in Phase 1.
//!
//! Rules:
//! * One server = one config entry (`McpServerConfig`): command, args,
//!   env, and a tool allowlist. A tool not on the allowlist never runs.
//! * Each call spawns the server fresh, runs `initialize`, sends the
//!   `tools/call` request, reads one response line, then kills the
//!   process group on timeout/error (same guarantee as `bash`).
//! * Server stderr is captured and surfaced (bounded) on failure; it is
//!   never executed or trusted as a result.

use std::collections::HashMap;
use std::path::Path;
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, anyhow};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;

use super::bash::kill_process_group;
use super::bounding::{DEFAULT_MAX_OUTPUT_BYTES, cap_text};

/// Configuration for one MCP server (from the user's config file).
#[derive(Debug, Clone)]
pub struct McpServerConfig {
    /// Server id, used in `mcp` tool arguments (`server` field).
    pub name: String,
    /// Command to spawn (absolute path or a name on `PATH`).
    pub command: String,
    /// Arguments to the command.
    pub args: Vec<String>,
    /// Extra environment variables for the server process.
    pub env: HashMap<String, String>,
    /// Tools this server may expose to DefterCode. Empty = none allowed.
    pub allowed_tools: Vec<String>,
}

/// Call one tool on one MCP server over stdio JSON-RPC.
///
/// Returns the concatenated `text` content blocks of the result.
pub async fn call_mcp_tool(
    server: &McpServerConfig,
    tool_name: &str,
    arguments: &Value,
    cwd: &Path,
    timeout_ms: u64,
) -> Result<String> {
    if !server.allowed_tools.iter().any(|t| t == tool_name) {
        return Err(anyhow!(
            "MCP tool `{tool_name}` is not on server `{}`'s allowlist",
            server.name
        ));
    }
    let mut cmd = Command::new(&server.command);
    cmd.args(&server.args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // Own process group, so a timeout kill reaches the server too.
    cmd.process_group(0);
    for (k, v) in &server.env {
        cmd.env(k, v);
    }
    let mut child = cmd
        .spawn()
        .with_context(|| format!("spawning MCP server `{}`", server.name))?;
    let child_pid = child.id().unwrap_or(0);
    let mut stdin = child.stdin.take().context("MCP server has no stdin")?;
    let stdout = child.stdout.take().context("MCP server has no stdout")?;
    let stderr = child.stderr.take().context("MCP server has no stderr")?;

    let run = async {
        let mut reader = BufReader::new(stdout).lines();
        let mut next_id: u64 = 1;
        // initialize
        let init = json!({
            "jsonrpc": "2.0",
            "id": next_id,
            "method": "initialize",
            "params": {
                "protocolVersion": "2024-11-05",
                "capabilities": {},
                "clientInfo": {"name": "DefterCode", "version": crate::VERSION},
            },
        });
        next_id += 1;
        send_line(&mut stdin, &init).await?;
        let init_response = read_line(&mut reader).await?;
        check_rpc_error(&init_response, "initialize")?;
        // notifications/initialized (no id, no response expected)
        let notified = json!({
            "jsonrpc": "2.0",
            "method": "notifications/initialized",
        });
        send_line(&mut stdin, &notified).await?;
        // tools/call
        let call = json!({
            "jsonrpc": "2.0",
            "id": next_id,
            "method": "tools/call",
            "params": {"name": tool_name, "arguments": arguments},
        });
        send_line(&mut stdin, &call).await?;
        let call_response = read_line(&mut reader).await?;
        check_rpc_error(&call_response, "tools/call")?;
        let text = extract_text_content(&call_response)?;
        Ok::<String, anyhow::Error>(text)
    };

    let timeout = Duration::from_millis(timeout_ms.max(1));
    let outcome = tokio::time::timeout(timeout, run).await;
    // Capture stderr (bounded) for diagnostics.
    let stderr_text = {
        let mut err_reader = BufReader::new(stderr);
        let mut buf = String::new();
        let _ =
            tokio::time::timeout(Duration::from_millis(200), err_reader.read_line(&mut buf)).await;
        buf
    };
    // The server is done: close stdin so it can exit, reap it, and kill
    // the group if it lingers.
    drop(stdin);
    match tokio::time::timeout(Duration::from_secs(2), child.wait()).await {
        Ok(_) => {}
        Err(_) => {
            kill_process_group(child_pid);
            let _ = tokio::time::timeout(Duration::from_secs(1), child.wait()).await;
        }
    }
    match outcome {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(e)) => Err(e.context(format!(
            "MCP server `{}` failed{}",
            server.name,
            bounded_stderr_note(&stderr_text)
        ))),
        Err(_) => Err(anyhow!(
            "MCP server `{}` timed out after {timeout_ms}ms (process group killed){}",
            server.name,
            bounded_stderr_note(&stderr_text)
        )),
    }
}

async fn send_line(stdin: &mut tokio::process::ChildStdin, value: &Value) -> Result<()> {
    let mut line = serde_json::to_string(value)?;
    line.push('\n');
    stdin
        .write_all(line.as_bytes())
        .await
        .context("writing to MCP server stdin")?;
    stdin.flush().await.context("flushing MCP server stdin")?;
    Ok(())
}

async fn read_line(
    reader: &mut tokio::io::Lines<BufReader<tokio::process::ChildStdout>>,
) -> Result<Value> {
    match tokio::time::timeout(Duration::from_secs(30), reader.next_line()).await {
        Ok(Ok(Some(line))) => {
            serde_json::from_str(&line).context("MCP server returned invalid JSON")
        }
        Ok(Ok(None)) => Err(anyhow!("MCP server closed stdout unexpectedly")),
        Ok(Err(e)) => Err(anyhow!("reading MCP server stdout: {e}")),
        Err(_) => Err(anyhow!("MCP server did not answer within 30s")),
    }
}

fn check_rpc_error(response: &Value, method: &str) -> Result<()> {
    if let Some(error) = response.get("error") {
        let message = error
            .get("message")
            .and_then(|m| m.as_str())
            .unwrap_or("unknown error");
        let code = error.get("code").and_then(|c| c.as_i64()).unwrap_or(0);
        return Err(anyhow!("MCP `{method}` failed (code {code}): {message}"));
    }
    Ok(())
}

fn extract_text_content(response: &Value) -> Result<String> {
    let result = response
        .get("result")
        .ok_or_else(|| anyhow!("MCP response has no `result`"))?;
    // tools/call result: { content: [{type: "text", text: "..."}], isError? }
    if result.get("isError").and_then(|v| v.as_bool()) == Some(true) {
        let detail = result
            .get("content")
            .and_then(|c| c.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        return Err(anyhow!("MCP tool reported an error: {detail}"));
    }
    let content = result.get("content").and_then(|c| c.as_array());
    match content {
        Some(blocks) => {
            let mut text = String::new();
            for block in blocks {
                if block.get("type").and_then(|t| t.as_str()) == Some("text")
                    && let Some(t) = block.get("text").and_then(|t| t.as_str())
                {
                    if !text.is_empty() {
                        text.push('\n');
                    }
                    text.push_str(t);
                }
            }
            Ok(text)
        }
        None => Ok(result.to_string()),
    }
}

fn bounded_stderr_note(stderr: &str) -> String {
    if stderr.trim().is_empty() {
        return String::new();
    }
    let bounded = cap_text(stderr.trim(), DEFAULT_MAX_OUTPUT_BYTES / 4);
    format!("; server stderr: {}", bounded.text)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal fake MCP server (Python stdio JSON-RPC) used by the tests.
    /// Kept as a string so the test does not depend on a fixture file.
    pub const FAKE_MCP_SERVER: &str = r#"
import sys, json
def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n"); sys.stdout.flush()
for line in sys.stdin:
    try:
        req = json.loads(line)
    except Exception:
        continue
    method = req.get("method")
    rid = req.get("id")
    if method == "initialize":
        send({"jsonrpc": "2.0", "id": rid, "result": {"protocolVersion": "2024-11-05", "capabilities": {}, "serverInfo": {"name": "fake", "version": "0"}}})
    elif method == "tools/call":
        name = req.get("params", {}).get("name")
        if name == "echo":
            args = req.get("params", {}).get("arguments", {})
            send({"jsonrpc": "2.0", "id": rid, "result": {"content": [{"type": "text", "text": "echo:" + json.dumps(args)}], "isError": False}})
        else:
            send({"jsonrpc": "2.0", "id": rid, "error": {"code": -32602, "message": "unknown tool"}})
"#;

    fn fake_server_config(allowed: &[&str]) -> McpServerConfig {
        McpServerConfig {
            name: "fake".to_string(),
            command: "python3".to_string(),
            args: vec!["-c".to_string(), FAKE_MCP_SERVER.to_string()],
            env: HashMap::new(),
            allowed_tools: allowed.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[tokio::test]
    async fn mcp_call_round_trips() {
        let server = fake_server_config(&["echo"]);
        let out = call_mcp_tool(
            &server,
            "echo",
            &json!({"msg": "hi"}),
            Path::new("/tmp"),
            15_000,
        )
        .await
        .unwrap();
        assert!(out.contains("echo:"));
        assert!(out.contains("hi"));
    }

    #[tokio::test]
    async fn mcp_tool_not_on_allowlist_is_refused() {
        let server = fake_server_config(&["echo"]);
        let err = call_mcp_tool(
            &server,
            "delete_everything",
            &json!({}),
            Path::new("/tmp"),
            15_000,
        )
        .await
        .unwrap_err();
        assert!(err.to_string().contains("allowlist"));
    }

    #[tokio::test]
    async fn mcp_unknown_tool_surfaces_server_error() {
        let server = fake_server_config(&["echo", "nope"]);
        let err = call_mcp_tool(&server, "nope", &json!({}), Path::new("/tmp"), 15_000)
            .await
            .unwrap_err();
        // anyhow's alternate Debug (`{err:#}`) prints the whole cause
        // chain; `to_string()` shows only the outer context.
        assert!(
            format!("{err:#}").contains("unknown tool"),
            "error chain was: {err:#}"
        );
    }
}
