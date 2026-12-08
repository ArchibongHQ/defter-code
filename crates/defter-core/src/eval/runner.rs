//! Check runner — executes one machine-executable eval check.
//!
//! The evaluator itself never runs anything: it aggregates outcomes
//! the caller supplies. This module is the caller-side machinery that
//! produces those outcomes by running a check command in a scratch
//! directory, with a wall-clock timeout. A command that times out is a
//! failure, never a pass; a command that cannot spawn is a failure,
//! never a pass.
//!
//! Quiet-mode rule (from the auto-revert design): checks run in verbose
//! mode — the full output is captured and returned with the outcome, so
//! a pass is always evidenced, never asserted.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

use thiserror::Error;

use crate::eval::set::MachineCheck;

/// Errors running a check (distinct from a check failing: a failure is
/// an [`CheckOutcome::Fail`], an error means the runner itself could
/// not do its job).
#[derive(Debug, Error)]
pub enum CheckRunnerError {
    /// The check command could not be spawned.
    #[error("check command could not start: {0}")]
    Spawn(String),
    /// The check's argv was empty.
    #[error("check command argv is empty")]
    EmptyArgv,
}

/// Outcome of running one machine check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckOutcome {
    /// The check passed (exit code matched, output contained the
    /// required substring when one was set).
    Pass {
        /// Combined stdout+stderr, for the evidence record.
        output: String,
    },
    /// The check failed: exit code, missing output, or timeout.
    Fail {
        /// Why, in one line (exit code, missing substring, timeout).
        reason: String,
        /// Combined stdout+stderr captured before the failure.
        output: String,
    },
}

/// Runs machine checks. Implemented as a trait so tests inject a fake
/// and the evaluator stays deterministic without a process spawn.
/// `Send + Sync`: the evolution run (DF-2.04) shares one runner
/// across the threads that run the sampled train checks in parallel.
pub trait CheckRunner: Send + Sync {
    /// Run one check in `cwd`, with a wall-clock timeout.
    fn run(&self, check: &MachineCheck, cwd: &Path, timeout: Duration) -> CheckOutcome;
}

/// The real runner: spawns the command, captures combined output,
/// kills it on timeout.
#[derive(Debug, Default, Clone)]
pub struct CommandCheckRunner;

impl CheckRunner for CommandCheckRunner {
    fn run(&self, check: &MachineCheck, cwd: &Path, timeout: Duration) -> CheckOutcome {
        let MachineCheck::Command {
            argv,
            expect_exit,
            output_contains,
        } = check;
        let Some((program, args)) = argv.split_first() else {
            return CheckOutcome::Fail {
                reason: "empty argv".to_string(),
                output: String::new(),
            };
        };
        let mut child = match Command::new(program)
            .args(args)
            .current_dir(cwd)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
        {
            Ok(child) => child,
            Err(e) => {
                return CheckOutcome::Fail {
                    reason: format!("could not start `{program}`: {e}"),
                    output: String::new(),
                };
            }
        };
        let deadline = std::time::Instant::now() + timeout;
        loop {
            match child.try_wait() {
                Ok(Some(status)) => {
                    let output = read_child_output(&mut child);
                    let code = status.code().unwrap_or(-1);
                    if code != *expect_exit {
                        return CheckOutcome::Fail {
                            reason: format!("exit code {code}, expected {expect_exit}"),
                            output,
                        };
                    }
                    if let Some(needle) = output_contains
                        && !output.contains(needle.as_str())
                    {
                        return CheckOutcome::Fail {
                            reason: format!("output does not contain `{needle}`"),
                            output,
                        };
                    }
                    return CheckOutcome::Pass { output };
                }
                Ok(None) => {
                    if std::time::Instant::now() >= deadline {
                        let _ = child.kill();
                        let _ = child.wait();
                        let output = read_child_output(&mut child);
                        return CheckOutcome::Fail {
                            reason: format!("timed out after {}s", timeout.as_secs()),
                            output,
                        };
                    }
                    std::thread::sleep(Duration::from_millis(25));
                }
                Err(e) => {
                    return CheckOutcome::Fail {
                        reason: format!("could not wait for `{program}`: {e}"),
                        output: String::new(),
                    };
                }
            }
        }
    }
}

/// Read whatever stdout/stderr the child produced (best-effort; a
/// child that already exited has its pipes drained here).
fn read_child_output(child: &mut std::process::Child) -> String {
    let mut out = String::new();
    if let Some(mut stdout) = child.stdout.take() {
        let _ = stdout.read_to_string(&mut out);
    }
    if let Some(mut stderr) = child.stderr.take() {
        let mut err = String::new();
        let _ = stderr.read_to_string(&mut err);
        if !err.is_empty() {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&err);
        }
    }
    out
}

/// The default timeout for one check command (60 s). A check that
/// needs longer is split, not stretched: a slow check is a slow gate.
pub const DEFAULT_CHECK_TIMEOUT: Duration = Duration::from_secs(60);

/// Where a check runs: a scratch directory under the caller's data
/// dir, never the live repo. Callers create it; this helper only names
/// it deterministically.
pub fn scratch_dir_for(data_dir: &Path, skill: &str, example_id: &str) -> PathBuf {
    data_dir.join("eval-runs").join(skill).join(example_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn check(argv: &[&str], expect_exit: i32) -> MachineCheck {
        MachineCheck::Command {
            argv: argv.iter().map(|s| s.to_string()).collect(),
            expect_exit,
            output_contains: None,
        }
    }

    #[test]
    fn passing_command_passes_with_its_output() {
        let runner = CommandCheckRunner;
        let outcome = runner.run(
            &check(&["sh", "-c", "echo hello"], 0),
            Path::new("/tmp"),
            DEFAULT_CHECK_TIMEOUT,
        );
        match outcome {
            CheckOutcome::Pass { output } => assert!(output.contains("hello")),
            other => panic!("expected pass, got {other:?}"),
        }
    }

    #[test]
    fn wrong_exit_code_is_a_failure_not_an_error() {
        let runner = CommandCheckRunner;
        let outcome = runner.run(
            &check(&["sh", "-c", "exit 3"], 0),
            Path::new("/tmp"),
            DEFAULT_CHECK_TIMEOUT,
        );
        assert!(matches!(
            outcome,
            CheckOutcome::Fail { reason, .. } if reason.contains("exit code 3")
        ));
    }

    #[test]
    fn missing_output_substring_is_a_failure() {
        let runner = CommandCheckRunner;
        let outcome = runner.run(
            &MachineCheck::Command {
                argv: vec!["sh".to_string(), "-c".to_string(), "echo hello".to_string()],
                expect_exit: 0,
                output_contains: Some("goodbye".to_string()),
            },
            Path::new("/tmp"),
            DEFAULT_CHECK_TIMEOUT,
        );
        assert!(matches!(
            outcome,
            CheckOutcome::Fail { reason, .. } if reason.contains("does not contain")
        ));
    }

    #[test]
    fn timeout_is_a_failure() {
        let runner = CommandCheckRunner;
        let outcome = runner.run(
            &check(&["sh", "-c", "sleep 5"], 0),
            Path::new("/tmp"),
            Duration::from_millis(100),
        );
        assert!(matches!(
            outcome,
            CheckOutcome::Fail { reason, .. } if reason.contains("timed out")
        ));
    }

    #[test]
    fn unspawnable_command_is_a_failure() {
        let runner = CommandCheckRunner;
        let outcome = runner.run(
            &check(&["definitely-not-a-real-binary-xyz"], 0),
            Path::new("/tmp"),
            DEFAULT_CHECK_TIMEOUT,
        );
        assert!(matches!(
            outcome,
            CheckOutcome::Fail { reason, .. } if reason.contains("could not start")
        ));
    }
}
