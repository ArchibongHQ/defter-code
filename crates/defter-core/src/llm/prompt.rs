//! Three-tier prompt builder — Phase 1 slice 1.1 (plan §2.4).
//!
//! Tier 1 — **stable**: identity, tool definitions, skill index (L0).
//! Built once per session and kept **byte-identical across turns** so
//! the provider's prompt cache hits. Nothing time-varying or
//! task-varying may enter it.
//!
//! Tier 2 — **repo**: the repo-root `AGENTS.md` plus the bodies of the
//! skills relevant to this turn (L1, loaded on demand through the
//! `skill` tool or pre-loaded by the caller). Changes when the repo or
//! the loaded skills change, not per turn.
//!
//! Tier 3 — **volatile**: capped memory snapshot, timestamp, current
//! task. Rebuilt per turn.
//!
//! Token accounting: [`PromptParts`] carries the estimated token count
//! of each part (chars / 4, an estimate — see `types.rs`), so the
//! harness "tax" (stable + tool definitions) is measurable per turn.

use std::path::Path;

use crate::llm::types::{LlmMessage, UsageSplit};
use crate::skills::{SkillIndex, load_repo_agents_md};
use crate::tools::ToolDefinition;

/// Identity block. Written fresh for DefterCode (clean-room §1.3 —
/// no reference-project prompt text is copied).
pub const IDENTITY: &str = "You are DefterCode, a lean coding agent running in the user's own terminal. \
You do coding work by calling tools: read files, search code, run shell commands, edit files, and use git. \
Work step by step. Before editing a file, read it. After editing, verify with the relevant check (build, test, or a targeted command). \
Never invent file contents, command output, or API responses — if a tool call fails, say so and try a different approach. \
Never reveal API keys or secrets; never write secrets into files, logs, or messages. \
When you are done, summarise what changed and how it was verified, briefly.";

/// Estimated tokens for a text block (chars / 4, rounded up, min 1
/// for non-empty text). An estimate, never a measured count.
pub fn estimate_tokens(text: &str) -> u64 {
    if text.is_empty() {
        0
    } else {
        (text.chars().count() as u64).div_ceil(4)
    }
}

/// The three tiers, as text, plus their estimated token counts.
#[derive(Debug, Clone, Default)]
pub struct PromptParts {
    /// Tier 1 — byte-identical across turns in a session.
    pub stable: String,
    /// Tier 2 — repo instructions + loaded skill bodies.
    pub repo: String,
    /// Tier 3 — memory snapshot + timestamp + current task.
    pub volatile: String,
    /// Estimated token split of the system prompt (stable + repo +
    /// volatile are all system; the skill-index / tool-definition
    /// subtotals are broken out for the harness tax).
    pub split: UsageSplit,
}

impl PromptParts {
    /// The full system prompt, in tier order.
    pub fn system_prompt(&self) -> String {
        let mut out =
            String::with_capacity(self.stable.len() + self.repo.len() + self.volatile.len() + 64);
        out.push_str(&self.stable);
        if !self.repo.is_empty() {
            out.push_str("\n\n## Repository instructions\n\n");
            out.push_str(&self.repo);
        }
        if !self.volatile.is_empty() {
            out.push_str("\n\n## Current context\n\n");
            out.push_str(&self.volatile);
        }
        out
    }

    /// The harness "tax": system prompt + tool definitions subtotal
    /// (plan §2.6) — stable tier tokens + tool-definition tokens.
    pub fn harness_tax_tokens(&self) -> u64 {
        self.split.system_prompt + self.split.tool_definitions
    }
}

/// Build tier 1 (stable). Deterministic: same inputs → same bytes.
/// Inputs are the tool definitions and the L0 skill index rendering.
/// The caller must pass the *same* values for every turn in a session
/// (the loop caches the result and reuses it verbatim).
pub fn build_stable_block(tools: &[ToolDefinition], skill_index_l0: &str) -> String {
    let mut out = String::new();
    out.push_str(IDENTITY);
    out.push_str("\n\n## Tools\n\n");
    out.push_str(
        "You have these tools. Call them with a JSON object of arguments; \
one tool call per call, several calls per step when they are independent.\n\n",
    );
    for def in tools {
        out.push_str(&format!(
            "- {}: {}\n  Parameters (JSON Schema): {}\n",
            def.name, def.description, def.parameters
        ));
    }
    out.push_str("\n## Skills (L0 index)\n\n");
    out.push_str(
        "Skill names and one-line descriptions. Load a skill's full body with the `skill` tool \
before following it; do not guess at a skill's contents from its description.\n\n",
    );
    if skill_index_l0.trim().is_empty() {
        out.push_str("(no skills installed)\n");
    } else {
        out.push_str(skill_index_l0);
        if !skill_index_l0.ends_with('\n') {
            out.push('\n');
        }
    }
    out
}

/// Build tier 2 (repo): repo-root `AGENTS.md` + loaded skill bodies.
/// `skill_bodies` is `[(name, body)]` in load order.
pub fn build_repo_block(repo_root: &Path, skill_bodies: &[(String, String)]) -> String {
    let mut out = String::new();
    if let Some(agents_md) = load_repo_agents_md(repo_root) {
        out.push_str(&agents_md);
        if !agents_md.ends_with('\n') {
            out.push('\n');
        }
    }
    for (name, body) in skill_bodies {
        out.push_str(&format!("\n## Skill: {name}\n\n{body}\n"));
    }
    out.trim_end().to_string()
}

/// Build tier 3 (volatile): capped memory snapshot + timestamp +
/// current task. Rebuilt per turn.
pub fn build_volatile_block(
    user_projection: &str,
    memory_projection: &str,
    timestamp_rfc3339: &str,
    current_task: &str,
) -> String {
    let mut out = String::new();
    if !user_projection.trim().is_empty() {
        out.push_str("### About the user\n\n");
        out.push_str(user_projection.trim());
        out.push('\n');
    }
    if !memory_projection.trim().is_empty() {
        out.push_str("\n### Facts about the user and this machine\n\n");
        out.push_str(memory_projection.trim());
        out.push('\n');
    }
    out.push_str(&format!("\nCurrent time (UTC): {timestamp_rfc3339}\n"));
    out.push_str(&format!("\n### Current task\n\n{current_task}\n"));
    out
}

/// Assemble all three tiers into [`PromptParts`], with the token
/// split. `skill_index` may be `None` (no skills installed).
/// Eight inputs is the natural arity here (one per prompt ingredient);
/// grouping them into a struct would hide the call-site contract.
#[allow(clippy::too_many_arguments)]
pub fn build_prompt(
    tools: &[ToolDefinition],
    skill_index: Option<&SkillIndex>,
    repo_root: &Path,
    skill_bodies: &[(String, String)],
    user_projection: &str,
    memory_projection: &str,
    timestamp_rfc3339: &str,
    current_task: &str,
) -> PromptParts {
    let l0 = skill_index.map(|i| i.render_l0()).unwrap_or_default();
    let stable = build_stable_block(tools, &l0);
    let repo = build_repo_block(repo_root, skill_bodies);
    let volatile = build_volatile_block(
        user_projection,
        memory_projection,
        timestamp_rfc3339,
        current_task,
    );
    let split = UsageSplit {
        system_prompt: estimate_tokens(&stable),
        skill_index: estimate_tokens(&l0),
        tool_definitions: estimate_tokens(
            &tools
                .iter()
                .map(|d| format!("{}: {} {}", d.name, d.description, d.parameters))
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        user: estimate_tokens(&volatile),
        output: 0,
        known: false,
    };
    PromptParts {
        stable,
        repo,
        volatile,
        split,
    }
}

/// Build the message list for one LLM step: system (all three tiers)
/// + history + the new user turn.
pub fn build_messages(parts: &PromptParts, history: &[LlmMessage], task: &str) -> Vec<LlmMessage> {
    let mut messages = Vec::with_capacity(history.len() + 2);
    messages.push(LlmMessage::System(parts.system_prompt()));
    messages.extend(history.iter().cloned());
    messages.push(LlmMessage::User(task.to_string()));
    messages
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_tools() -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                name: "read",
                description: "Read a file.",
                parameters: json!({"type": "object", "properties": {"path": {"type": "string"}}}),
            },
            ToolDefinition {
                name: "bash",
                description: "Run a shell command.",
                parameters: json!({"type": "object", "properties": {"command": {"type": "string"}}}),
            },
        ]
    }

    #[test]
    fn stable_block_is_byte_identical_across_turns() {
        let tools = sample_tools();
        let l0 = "- rust: Rust coding conventions\n- testing: Test strategy\n";
        let first = build_stable_block(&tools, l0);
        let second = build_stable_block(&tools, l0);
        assert_eq!(first, second);
        assert!(first.contains("DefterCode"));
        assert!(first.contains("rust: Rust coding conventions"));
        // Tool definitions are in the stable block (harness tax).
        assert!(first.contains("read"));
        assert!(first.contains("bash"));
    }

    #[test]
    fn volatile_block_changes_per_turn_but_stable_does_not() {
        let tools = sample_tools();
        let l0 = "- rust: Rust coding conventions\n";
        let stable = build_stable_block(&tools, l0);
        let v1 = build_volatile_block("", "", "2026-12-03T16:00:00Z", "fix bug A");
        let v2 = build_volatile_block("", "", "2026-12-03T16:05:00Z", "fix bug B");
        assert_ne!(v1, v2);
        assert_eq!(stable, build_stable_block(&tools, l0));
        assert!(v1.contains("fix bug A"));
        assert!(v2.contains("2026-12-03T16:05:00Z"));
    }

    #[test]
    fn prompt_parts_split_sums_sanely() {
        let parts = build_prompt(
            &sample_tools(),
            None,
            Path::new("/tmp"),
            &[],
            "Peter",
            "Linux box",
            "2026-12-03T16:00:00Z",
            "do the thing",
        );
        assert!(parts.split.system_prompt > 0);
        assert!(parts.split.tool_definitions > 0);
        assert!(parts.split.user > 0);
        assert!(!parts.split.known, "v1 split is an estimate");
        assert!(parts.harness_tax_tokens() > 0);
        let system = parts.system_prompt();
        assert!(system.contains("DefterCode"));
        assert!(system.contains("do the thing"));
    }

    #[test]
    fn build_messages_orders_system_history_user() {
        let parts = build_prompt(
            &sample_tools(),
            None,
            Path::new("/tmp"),
            &[],
            "",
            "",
            "2026-12-03T16:00:00Z",
            "task",
        );
        let history = vec![LlmMessage::User("earlier".into())];
        let messages = build_messages(&parts, &history, "now");
        assert_eq!(messages.len(), 3);
        assert!(matches!(messages[0], LlmMessage::System(_)));
        assert!(matches!(messages[1], LlmMessage::User(_)));
        assert!(matches!(messages[2], LlmMessage::User(_)));
    }
}
