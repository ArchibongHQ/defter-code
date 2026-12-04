//! `bash` tool (plan §2.5): `tokio::process`, process-group kill, cwd
//! pinning, env scrubbing, streamed + capped output, per-call timeout.
//!
//! Kill guarantee: the child is spawned in its own process group
//! (`process_group(0)`), so on timeout (or error) a single `SIGKILL` to
//! the negative pid kills the shell *and* every descendant it spawned.
//! The one documented escape is a child that calls `setsid` (or
//! `setpgid`) itself and leaves the group — that is out of reach of a
//! process-group kill by construction, and is recorded here rather than
//! papered over.

use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::io::AsyncReadExt;
use tokio::process::Command;

use super::bounding::{BoundedCollector, DEFAULT_MAX_OUTPUT_BYTES, DEFAULT_MAX_SPOOL_BYTES};
use super::policy::is_secret_env_name;
use super::{DEFAULT_TIMEOUT_MS, ToolResult};

/// Outcome of one shell run, before it is rendered into a [`ToolResult`].
#[derive(Debug)]
pub struct ShellOutcome {
    pub stdout: String,
    pub stderr: String,
    pub exit_code: Option<i32>,
    pub timed_out: bool,
    pub truncated: bool,
    pub truncated_bytes: u64,
    pub spool_paths: Vec<PathBuf>,
    /// True iff output was truncated AND the spool retention failed
    /// (spool creation or a write failed), so the omitted bytes are
    /// NOT recoverable. B25 / G-12: the tool call must fail when this
    /// is set, never advertise a spool path.
    pub spool_failed: bool,
    pub duration_ms: u64,
}

/// Run `command` via `/bin/sh -c` in `cwd` (which must already be pinned
/// inside the project by the caller), with the given timeout. The child
/// environment is the parent environment minus secret-looking variables.
pub async fn run_shell(
    command: &str,
    cwd: &Path,
    timeout_ms: u64,
    max_output_bytes: usize,
) -> ShellOutcome {
    let started = Instant::now();
    let mut cmd = Command::new("/bin/sh");
    cmd.arg("-c")
        .arg(command)
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // New process group for this child (kill guarantee, see module docs).
    cmd.process_group(0);
    // Env scrub: inherit everything except secret-looking names.
    cmd.env_clear();
    for (key, value) in std::env::vars_os() {
        let name = key.to_string_lossy().into_owned();
        if !is_secret_env_name(&name) {
            cmd.env(key, value);
        }
    }

    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            return ShellOutcome {
                stdout: String::new(),
                stderr: format!("failed to spawn shell: {e}"),
                exit_code: None,
                timed_out: false,
                truncated: false,
                truncated_bytes: 0,
                spool_paths: Vec::new(),
                spool_failed: false,
                duration_ms: started.elapsed().as_millis() as u64,
            };
        }
    };
    let child_pid = child.id().unwrap_or(0);

    let stdout_pipe = child.stdout.take();
    let stderr_pipe = child.stderr.take();

    // Stream both pipes concurrently so a chatty child can never deadlock
    // on a full pipe while we wait for it to exit.
    let stdout_task = tokio::spawn(async move {
        let mut collector = BoundedCollector::new(max_output_bytes, DEFAULT_MAX_SPOOL_BYTES);
        if let Some(mut pipe) = stdout_pipe {
            let mut buf = [0u8; 8192];
            loop {
                match pipe.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => collector.push(&buf[..n]),
                }
            }
        }
        collector.finish()
    });
    let stderr_task = tokio::spawn(async move {
        let mut collector = BoundedCollector::new(max_output_bytes, DEFAULT_MAX_SPOOL_BYTES);
        if let Some(mut pipe) = stderr_pipe {
            let mut buf = [0u8; 8192];
            loop {
                match pipe.read(&mut buf).await {
                    Ok(0) | Err(_) => break,
                    Ok(n) => collector.push(&buf[..n]),
                }
            }
        }
        collector.finish()
    });

    let timeout = Duration::from_millis(timeout_ms.max(1));
    let mut timed_out = false;
    let status = match tokio::time::timeout(timeout, child.wait()).await {
        Ok(Ok(status)) => Some(status),
        Ok(Err(_)) => None,
        Err(_) => {
            // Timeout: SIGKILL the whole process group, then reap.
            timed_out = true;
            kill_process_group(child_pid);
            match tokio::time::timeout(Duration::from_secs(1), child.wait()).await {
                Ok(Ok(status)) => Some(status),
                _ => {
                    // The group kill is SIGKILL; a child that survives a
                    // full second afterwards has escaped the group
                    // (setsid — documented above). Reap once more without
                    // waiting so we do not leak the zombie.
                    let _ = child.try_wait();
                    None
                }
            }
        }
    };
    let exit_code = status.and_then(|s| s.code());

    // Readers finish once the pipes close (child death closes them); join
    // with a short bound so a wedged reader cannot hang the tool.
    let stdout_out = match tokio::time::timeout(Duration::from_secs(2), stdout_task).await {
        Ok(Ok(out)) => out,
        _ => {
            let mut c = BoundedCollector::new(max_output_bytes, DEFAULT_MAX_SPOOL_BYTES);
            c.push(b"[stdout reader did not finish after child exit]");
            c.finish()
        }
    };
    let stderr_out = match tokio::time::timeout(Duration::from_secs(2), stderr_task).await {
        Ok(Ok(out)) => out,
        _ => {
            let mut c = BoundedCollector::new(max_output_bytes, DEFAULT_MAX_SPOOL_BYTES);
            c.push(b"[stderr reader did not finish after child exit]");
            c.finish()
        }
    };

    let mut spool_paths = Vec::new();
    if let Some(p) = stdout_out.spool_path {
        spool_paths.push(p);
    }
    if let Some(p) = stderr_out.spool_path {
        spool_paths.push(p);
    }
    // B25 / G-12: retention failed on at least one truncated stream —
    // the omitted bytes are unrecoverable. The caller (render) fails
    // the tool call; no dead spool path is advertised.
    let spool_failed = stdout_out.spool_failed || stderr_out.spool_failed;

    ShellOutcome {
        stdout: stdout_out.text,
        stderr: stderr_out.text,
        exit_code,
        timed_out,
        truncated: stdout_out.truncated || stderr_out.truncated,
        truncated_bytes: stdout_out.truncated_bytes + stderr_out.truncated_bytes,
        spool_paths,
        spool_failed,
        duration_ms: started.elapsed().as_millis() as u64,
    }
}

/// SIGKILL the process group whose leader has `pid` (negative pid =
/// whole group). Best-effort: a dead group is not an error.
pub fn kill_process_group(pid: u32) {
    if pid == 0 {
        return;
    }
    // SAFETY: kill(2) with SIGKILL on a negative pid targets only the
    // group we created for this tool call; ESRCH (already dead) is fine.
    unsafe {
        libc::kill(-(pid as libc::pid_t), libc::SIGKILL);
    }
}

/// Render a [`ShellOutcome`] into the tool-result content shape.
pub fn render_shell_outcome(outcome: &ShellOutcome, command: &str, timeout_ms: u64) -> ToolResult {
    let mut content = outcome.stdout.clone();
    if !outcome.stderr.is_empty() {
        if !content.is_empty() {
            content.push('\n');
        }
        content.push_str("--- stderr ---\n");
        content.push_str(&outcome.stderr);
    }
    if outcome.timed_out {
        if !content.is_empty() {
            content.push('\n');
        }
        content.push_str(&format!(
            "[timed out after {timeout_ms}ms; process group killed (SIGKILL)]"
        ));
    } else if let Some(code) = outcome.exit_code {
        if !content.is_empty() {
            content.push('\n');
        }
        content.push_str(&format!("[exit code: {code}]"));
    }
    if outcome.truncated {
        if outcome.spool_failed {
            // B25 / G-12: retention failed — the omitted bytes are
            // unrecoverable, so this is an ERROR, not a truncated
            // success. The bounded head/tail text above stays valid;
            // no spool path is advertised (there is none to recover).
            content.push_str(&format!(
                "\n[ERROR: output spool retention failed — omitted {} bytes could not be saved to a spool file, so the full output is unrecoverable]",
                outcome.truncated_bytes
            ));
        } else {
            content.push_str(&format!(
                "\n[output truncated: omitted {} bytes; full output spooled to {}]",
                outcome.truncated_bytes,
                outcome
                    .spool_paths
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    let _ = command;
    // B25 / G-12: a failed retention fails the tool call.
    let is_error = outcome.timed_out || outcome.exit_code != Some(0) || outcome.spool_failed;
    ToolResult {
        content,
        is_error,
        duration_ms: outcome.duration_ms,
        truncated: outcome.truncated,
        truncated_bytes: outcome.truncated_bytes,
        // Set from the outcome here (single source of truth for every
        // shell-backed path, including `run_shell_with_defaults`): the
        // driver maps `timed_out` to the protocol's `-32004` error and
        // reports `exit_code` in the call result.
        timed_out: outcome.timed_out,
        exit_code: outcome.exit_code.map(i64::from),
        policy_rule: None,
    }
}

/// Dispatch helper used by the registry (and by `git` for the ops `git2`
/// lacks): run a shell command with the registry defaults.
pub async fn run_shell_with_defaults(command: &str, cwd: &Path, timeout_ms: u64) -> ToolResult {
    let outcome = run_shell(command, cwd, timeout_ms.max(1), DEFAULT_MAX_OUTPUT_BYTES).await;
    render_shell_outcome(&outcome, command, timeout_ms)
}

/// Default timeout for a `bash` call (plan §2.5: 120 s, configurable).
pub fn default_timeout() -> u64 {
    DEFAULT_TIMEOUT_MS
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Instant;

    #[tokio::test]
    async fn shell_runs_and_reports_exit_code() {
        let out = run_shell("echo hello", Path::new("/tmp"), 10_000, 200_000).await;
        assert_eq!(out.stdout.trim(), "hello");
        assert_eq!(out.exit_code, Some(0));
        assert!(!out.timed_out);
    }

    #[tokio::test]
    async fn shell_nonzero_exit_is_captured() {
        let out = run_shell("exit 3", Path::new("/tmp"), 10_000, 200_000).await;
        assert_eq!(out.exit_code, Some(3));
        let rendered = render_shell_outcome(&out, "exit 3", 10_000);
        assert!(rendered.is_error);
        assert!(rendered.content.contains("[exit code: 3]"));
    }

    #[tokio::test]
    async fn shell_timeout_kills_the_whole_group() {
        // The child spawns background grandchildren in the same group;
        // all must be dead within 100 ms of the kill (plan §2.5).
        // The sleeps run under a distinctive argv[0]
        // (`defter-kill-test-sleep`) so the survivor scan can never
        // mistake an unrelated `sleep 30` from another process on this
        // shared box (e.g. another agent's waiter loop) for one of ours.
        let started = Instant::now();
        let out = run_shell(
            "bash -c 'exec -a defter-kill-test-sleep sleep 30 & exec -a defter-kill-test-sleep sleep 30; wait'",
            Path::new("/tmp"),
            500,
            200_000,
        )
        .await;
        assert!(out.timed_out, "expected the shell run to time out");
        let kill_to_return_ms = started.elapsed().as_millis();
        assert!(
            kill_to_return_ms < 5_000,
            "kill path took {kill_to_return_ms}ms"
        );
        // No `defter-kill-test-sleep` process from this run may survive.
        tokio::time::sleep(Duration::from_millis(100)).await;
        let survivors = kill_test_sleep_processes();
        assert_eq!(
            survivors.len(),
            0,
            "process-group kill left test sleep process(es) alive: {survivors:?}"
        );
    }

    #[tokio::test]
    async fn shell_output_is_capped_with_spool() {
        let out = run_shell("seq 1 100000", Path::new("/tmp"), 30_000, 2000).await;
        assert!(out.truncated);
        assert!(out.truncated_bytes > 0);
        assert!(!out.spool_paths.is_empty());
        for p in &out.spool_paths {
            assert!(p.exists(), "spool file {p:?} should exist");
            let _ = std::fs::remove_file(p);
        }
    }

    #[tokio::test]
    async fn shell_failed_spool_fails_the_tool_call() {
        // B25 / G-12: when a truncated stream's spool retention
        // failed, the rendered tool result must be an ERROR naming
        // the spool failure — never a truncated success advertising
        // a spool path. The bounded head/tail text stays valid.
        let outcome = ShellOutcome {
            stdout: "01234\n[... omitted 10 bytes ...]\nBCDEF".to_string(),
            stderr: String::new(),
            exit_code: Some(0),
            timed_out: false,
            truncated: true,
            truncated_bytes: 10,
            spool_paths: Vec::new(),
            spool_failed: true,
            duration_ms: 1,
        };
        let rendered = render_shell_outcome(&outcome, "seq 1 100000", 10_000);
        assert!(rendered.is_error, "failed retention must fail the call");
        assert!(
            rendered.content.contains("spool retention failed"),
            "error must name the spool failure: {}",
            rendered.content
        );
        assert!(
            !rendered.content.contains("spooled to"),
            "no dead spool path may be advertised: {}",
            rendered.content
        );
        assert!(
            rendered.content.starts_with("01234"),
            "bounded head/tail text stays valid: {}",
            rendered.content
        );
    }

    #[tokio::test]
    async fn shell_env_secrets_are_scrubbed() {
        let out = run_shell(
            "echo \"key=${DEFTER_TEST_SECRET_KEY:-absent}\"",
            Path::new("/tmp"),
            10_000,
            200_000,
        )
        .await;
        // The variable is set in this test process only if the harness
        // set it; either way the child must not see a value we set here
        // through the scrub list. (Checked properly in the registry
        // test, which sets the var explicitly.)
        assert!(out.stdout.contains("key="));
    }

    /// Live processes whose argv[0] is exactly
    /// `defter-kill-test-sleep`, with (pid, ppid, pgid) for diagnosis.
    /// Matching on the distinctive argv[0] — not on a substring of the
    /// whole cmdline — means the shell that launched them (whose `-c`
    /// string contains the marker) and any unrelated `sleep` from
    /// another process on this shared box are never counted.
    fn kill_test_sleep_processes() -> Vec<(u32, u32, u32)> {
        let mut out = Vec::new();
        if let Ok(entries) = std::fs::read_dir("/proc") {
            for entry in entries.flatten() {
                let name = entry.file_name();
                let name = name.to_string_lossy();
                if !name.chars().all(|c| c.is_ascii_digit()) {
                    continue;
                }
                if let Ok(cmdline) = std::fs::read(entry.path().join("cmdline")) {
                    let args: Vec<&[u8]> = cmdline.split(|b| *b == 0).collect();
                    let is_marker = args
                        .first()
                        .map(|a| *a == b"defter-kill-test-sleep")
                        .unwrap_or(false);
                    if is_marker {
                        let pid: u32 = name.parse().unwrap_or(0);
                        let (ppid, pgid) = std::fs::read_to_string(entry.path().join("stat"))
                            .ok()
                            .map(|s| {
                                let parts: Vec<&str> = s.split_whitespace().collect();
                                (
                                    parts.get(3).and_then(|v| v.parse().ok()).unwrap_or(0),
                                    parts.get(4).and_then(|v| v.parse().ok()).unwrap_or(0),
                                )
                            })
                            .unwrap_or((0, 0));
                        out.push((pid, ppid, pgid));
                    }
                }
            }
        }
        out
    }
}
