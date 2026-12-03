//! `task` tool (plan §2.5): spawn a bounded sub-loop with its own
//! budget, a depth cap, and the same registry/policy as the parent.
//!
//! The actual sub-loop needs the agent loop (slice 1.1), which has not
//! landed — and tools never call an LLM themselves. So this module owns
//! the *bounds* (depth cap, budget validation, child-registry creation)
//! and delegates the run to a [`SubagentRunner`](super::dispatchers::SubagentRunner)
//! wired by the coordinator at integration. With no runner wired, the
//! tool returns an honest error naming the missing piece instead of
//! pretending to run a subagent.

use anyhow::{Result, anyhow};

use super::dispatchers::TaskBudget;

/// Default maximum subagent depth (top level = 0; a task spawned by a
/// task is depth 1, and so on).
pub const DEFAULT_MAX_TASK_DEPTH: u8 = 3;
/// Default maximum tool calls for one sub-loop.
pub const DEFAULT_TASK_MAX_TOOL_CALLS: u32 = 25;

/// Validate a `task` call's budget and depth. Returns the resolved
/// budget, or an error explaining why the task cannot run.
pub fn resolve_task_budget(
    prompt: &str,
    max_tool_calls: Option<u32>,
    timeout_ms: Option<u64>,
    depth: u8,
    max_depth: u8,
) -> Result<TaskBudget> {
    if prompt.trim().is_empty() {
        return Err(anyhow!("`task` needs a non-empty prompt"));
    }
    if depth >= max_depth {
        return Err(anyhow!(
            "subagent depth cap reached (depth {depth} >= max {max_depth}); refusing to spawn a nested task"
        ));
    }
    let max_tool_calls = max_tool_calls.unwrap_or(DEFAULT_TASK_MAX_TOOL_CALLS);
    if max_tool_calls == 0 {
        return Err(anyhow!("`task` max_tool_calls must be at least 1"));
    }
    Ok(TaskBudget {
        max_tool_calls,
        timeout_ms: timeout_ms.unwrap_or(super::DEFAULT_TIMEOUT_MS),
        depth: depth + 1,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn depth_cap_refuses_nesting() {
        let err = resolve_task_budget("do it", None, None, 3, 3).unwrap_err();
        assert!(err.to_string().contains("depth cap"));
    }

    #[test]
    fn empty_prompt_refused() {
        assert!(resolve_task_budget("  ", None, None, 0, 3).is_err());
    }

    #[test]
    fn budget_defaults() {
        let b = resolve_task_budget("do it", None, None, 0, 3).unwrap();
        assert_eq!(b.max_tool_calls, DEFAULT_TASK_MAX_TOOL_CALLS);
        assert_eq!(b.depth, 1);
    }
}
