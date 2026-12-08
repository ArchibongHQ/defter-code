//! Fork tool whitelist — Phase 2, DF-2.01.
//!
//! The background fork may call memory + skills tools only. In this
//! codebase the registry's only tools in those families are:
//!
//! * `skill` — read a skill body (L1) or a reference file (L2), or
//!   list skill names (L0). Read-only.
//! * `session_search` — search past sessions. Read-only.
//!
//! There is no `skill_manage` / `memory` tool in the registry: the
//! spec's write tools are the reference's names. In DefterCode the
//! write path is code, not a tool — the pass applies proposals
//! through `skills::write` + `memory::add_memory` after the
//! evaluator scores them (see `write_path.rs`). The model never
//! holds a write tool, so it cannot write except through the scored
//! path. A denied call is counted, recorded in the pass row, and fed
//! back to the fork as a denial message; the pass continues.

use crate::tools::{ToolDefinition, ToolRegistry};

/// The only tools the learning-pass fork may call.
pub const FORK_ALLOWED_TOOLS: [&str; 2] = ["skill", "session_search"];

/// True when the fork may call a tool of this name.
pub fn is_allowed(name: &str) -> bool {
    FORK_ALLOWED_TOOLS.contains(&name)
}

/// Tool definitions offered to the fork's provider: only the
/// whitelisted tools, so the model is never even offered a tool it
/// may not use.
pub fn allowed_tool_definitions() -> Vec<ToolDefinition> {
    ToolRegistry::tool_definitions()
        .into_iter()
        .filter(|def| is_allowed(def.name))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn whitelist_is_memory_plus_skills_only() {
        assert!(is_allowed("skill"));
        assert!(is_allowed("session_search"));
        for denied in [
            "bash",
            "read",
            "write",
            "edit",
            "search",
            "fetch",
            "websearch",
            "git",
            "question",
            "task",
            "mcp",
        ] {
            assert!(!is_allowed(denied), "{denied} must be denied to the fork");
        }
    }

    #[test]
    fn offered_definitions_are_the_whitelist_only() {
        let defs = allowed_tool_definitions();
        assert_eq!(defs.len(), 2);
        assert!(defs.iter().all(|d| is_allowed(d.name)));
    }
}
