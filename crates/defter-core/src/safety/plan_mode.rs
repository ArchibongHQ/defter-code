//! Plan mode + permission mode: two independent switches
//! (plan §5 slice 1.9; DF-1.01 + DF-1.04, T3 Rank 7).
//!
//! "Plan" is a switch for *how* the agent works, "permission" a
//! switch for *what* it may do. Neither is derived from the other:
//! plan mode denies writes under every permission mode, and the
//! permission mode tightens or loosens nothing about plan mode.
//! The permission policy (`safety::Policy`) still runs afterwards
//! — a mode `Allow` is never a policy override, and a policy `Deny`
//! still denies under permission `Allow`.
//!
//! # Plan mode
//!
//! Read-only planning before edits: the agent explores and writes a
//! plan, and touches nothing until the plan is approved. While plan
//! mode is on, every mutating tool call is denied — including one
//! carrying the per-call `approved` flag (a Deny is never
//! overturned, same as a policy Deny). Approval is per-plan:
//! approving plan X unblocks writes for that plan only; entering
//! plan mode again with a new plan needs a fresh approval.
//! Approvals live one session (settled decision 2).
//!
//! # Permission mode (hardening-only)
//!
//! * `Allow` (default) — defer to the policy. This does NOT mean
//!   "allow everything": the contract forbids a global
//!   default-allow, so no mode loosens a policy `Deny`.
//! * `Ask` — every mutating tool call needs approval, even one the
//!   policy would allow. Read-only tools are unaffected.
//! * `Deny` — every mutating tool call is denied outright.
//!   Read-only tools are unaffected.
//!
//! # What counts as mutating
//!
//! A tool that can change local state: `write`, `edit`, `bash`
//! (denied whole — the registry cannot prove a shell command has
//! no side effect), `task` (a subagent can mutate), `mcp` (an
//! external tool can mutate), and `git` with a mutating subcommand
//! (anything outside `git::READ_ONLY_SUBCOMMANDS`; an unknown git
//! subcommand fails closed). Read-only: `read`, `search`,
//! `session_search`, `question`, `skill`, `fetch`, `websearch`
//! (network reads touch no user file). The guarantee is *no local
//! state change*, not *no network*.

use std::fmt;

use serde::{Deserialize, Serialize};

use crate::llm::agent::Plan;
use crate::tools::git::READ_ONLY_SUBCOMMANDS;

/// Rule id reported on `ToolResult::policy_rule` when plan mode
/// denies a call, so the driver reports it under the existing
/// `PERMISSION_DENIED` mapping.
pub const PLAN_MODE_RULE_ID: &str = "plan-mode";

/// Rule id reported when the permission mode denies a call.
pub const PERMISSION_MODE_RULE_ID: &str = "permission-mode";

/// How the agent works: normal execution, or read-only planning.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum InteractionMode {
    Normal,
    Plan,
}

impl InteractionMode {
    /// Short label for the TUI status bar and logs.
    pub fn label(self) -> &'static str {
        match self {
            InteractionMode::Normal => "normal",
            InteractionMode::Plan => "plan",
        }
    }
}

impl fmt::Display for InteractionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// What the agent may do: defer to the policy, ask for every
/// mutation, or deny every mutation. Hardening-only — no value
/// loosens a policy `Deny`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum PermissionMode {
    Allow,
    Ask,
    Deny,
}

impl PermissionMode {
    /// Short label for the TUI status bar and logs.
    pub fn label(self) -> &'static str {
        match self {
            PermissionMode::Allow => "allow",
            PermissionMode::Ask => "ask",
            PermissionMode::Deny => "deny",
        }
    }
}

impl fmt::Display for PermissionMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.label())
    }
}

/// Outcome of the mode gate for one tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModeGate {
    /// Run the call (the policy gate still runs afterwards).
    Allow,
    /// Needs approval for this call only; satisfied by the
    /// per-call `approved` flag, exactly like a policy Ask.
    Ask(String),
    /// Never runs; the per-call `approved` flag cannot overturn it.
    Deny(String),
}

/// Error from a plan-mode transition.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanModeError {
    /// `approve_plan` with no draft plan in plan mode.
    NoPlan,
    /// A plan transition was asked for outside plan mode.
    NotInPlanMode,
}

impl fmt::Display for PlanModeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanModeError::NoPlan => write!(f, "no plan to approve: plan mode holds no draft plan"),
            PlanModeError::NotInPlanMode => {
                write!(f, "not in plan mode")
            }
        }
    }
}

impl std::error::Error for PlanModeError {}

/// Can this tool call change local state? `write` / `edit` /
/// `bash` / `task` / `mcp` always can; `git` can only with a
/// mutating subcommand (anything outside `READ_ONLY_SUBCOMMANDS`;
/// an unknown subcommand fails closed). Everything else — `read`,
/// `search`, `session_search`, `question`, `skill`, `fetch`,
/// `websearch` — reads, and never writes a user file.
pub fn is_mutating_tool(tool_name: &str, args: &serde_json::Value) -> bool {
    match tool_name {
        "write" | "edit" | "bash" | "task" | "mcp" => true,
        "git" => !is_read_only_git_call(args),
        _ => false,
    }
}

/// Is this `git` call one of the read-only subcommands
/// (`status`, `diff`, `log`, `branch`, `show`)? The subcommand
/// comes from `subcommand`, else from `command` (with an optional
/// leading `git `), else from the first `args` element. A call with
/// no recognisable subcommand is NOT read-only (fail closed).
fn is_read_only_git_call(args: &serde_json::Value) -> bool {
    let subcommand = args
        .get("subcommand")
        .and_then(|v| v.as_str())
        .map(str::to_string)
        .or_else(|| {
            args.get("command").and_then(|v| v.as_str()).map(|cmd| {
                cmd.strip_prefix("git ")
                    .unwrap_or(cmd)
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_string()
            })
        })
        .or_else(|| {
            args.get("args")
                .and_then(|v| v.as_array())
                .and_then(|items| items.first())
                .and_then(|v| v.as_str())
                .map(str::to_string)
        });
    match subcommand {
        Some(name) => READ_ONLY_SUBCOMMANDS.contains(&name.as_str()),
        None => false,
    }
}

/// The two switches plus the draft plan, held by the tool
/// registry (shared with child registries, so a `task` sub-loop
/// sees the same switches — a subagent cannot escape plan mode
/// by nesting).
#[derive(Debug, Clone)]
pub struct PlanModeState {
    interaction: InteractionMode,
    permission: PermissionMode,
    plan: Option<Plan>,
    approved_plan_id: Option<String>,
}

impl Default for PlanModeState {
    fn default() -> Self {
        Self::new()
    }
}

impl PlanModeState {
    pub fn new() -> Self {
        Self {
            interaction: InteractionMode::Normal,
            permission: PermissionMode::Allow,
            plan: None,
            approved_plan_id: None,
        }
    }

    /// Current interaction mode (how the agent works).
    pub fn interaction(&self) -> InteractionMode {
        self.interaction
    }

    /// Current permission mode (what the agent may do).
    pub fn permission(&self) -> PermissionMode {
        self.permission
    }

    /// Set the interaction mode directly, without a plan. The
    /// driver uses this for its `--plan-mode` startup flag
    /// (enforcement only — the driver holds no draft plan, and
    /// plan approval in driver mode needs a protocol v1.1 method).
    pub fn set_interaction_mode(&mut self, mode: InteractionMode) {
        self.interaction = mode;
        if mode == InteractionMode::Normal {
            self.plan = None;
        }
    }

    /// Set the permission mode. Independent of the interaction
    /// mode: toggling it never moves the other switch.
    pub fn set_permission_mode(&mut self, mode: PermissionMode) {
        self.permission = mode;
    }

    /// The draft plan held in plan mode, if any.
    pub fn plan(&self) -> Option<&Plan> {
        self.plan.as_ref()
    }

    /// Id of the plan approved most recently this session, if any.
    /// Approval is per-plan: a new plan needs a fresh approval.
    pub fn approved_plan_id(&self) -> Option<&str> {
        self.approved_plan_id.as_deref()
    }

    /// Enter plan mode with a draft plan. The plan is stored so
    /// the loop and the TUI can show it and so `approve_plan`
    /// knows what it approves.
    pub fn enter_plan_mode(&mut self, plan: Plan) {
        self.interaction = InteractionMode::Plan;
        self.plan = Some(plan);
    }

    /// Replace the stored draft plan (the loop refreshes it as
    /// files are touched during exploration). Only meaningful in
    /// plan mode; a no-op otherwise.
    pub fn set_plan(&mut self, plan: Plan) {
        if self.interaction == InteractionMode::Plan {
            self.plan = Some(plan);
        }
    }

    /// Approve the draft plan: it becomes the approved plan for
    /// this session, plan mode exits, and writes are unblocked.
    /// The approval covers this plan only.
    pub fn approve_plan(&mut self) -> Result<Plan, PlanModeError> {
        if self.interaction != InteractionMode::Plan {
            return Err(PlanModeError::NotInPlanMode);
        }
        let Some(plan) = self.plan.take() else {
            return Err(PlanModeError::NoPlan);
        };
        self.approved_plan_id = Some(plan.id.clone());
        self.interaction = InteractionMode::Normal;
        Ok(plan)
    }

    /// Abandon the draft plan without approval: plan mode exits,
    /// the draft is returned for the caller to record, and nothing
    /// was approved. A no-op outside plan mode (returns `None`).
    pub fn abandon_plan(&mut self) -> Option<Plan> {
        if self.interaction != InteractionMode::Plan {
            return None;
        }
        self.interaction = InteractionMode::Normal;
        self.plan.take()
    }

    /// Gate one tool call through both switches. Plan mode denies
    /// mutating tools first; the permission mode then tightens
    /// further. The policy gate still runs afterwards.
    pub fn gate(&self, tool_name: &str, args: &serde_json::Value) -> ModeGate {
        if !is_mutating_tool(tool_name, args) {
            return ModeGate::Allow;
        }
        if self.interaction == InteractionMode::Plan {
            return ModeGate::Deny(format!(
                "plan mode: `{tool_name}` would change state, but the plan is not approved yet — approve the plan first"
            ));
        }
        match self.permission {
            PermissionMode::Allow => ModeGate::Allow,
            PermissionMode::Ask => ModeGate::Ask(format!(
                "permission mode is ask: `{tool_name}` needs approval for this call"
            )),
            PermissionMode::Deny => {
                ModeGate::Deny(format!("permission mode is deny: `{tool_name}` is denied"))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn draft_plan() -> Plan {
        Plan::new("fix the bug")
    }

    #[test]
    fn defaults_are_normal_and_allow_with_no_plan() {
        let state = PlanModeState::new();
        assert_eq!(state.interaction(), InteractionMode::Normal);
        assert_eq!(state.permission(), PermissionMode::Allow);
        assert!(state.plan().is_none());
        assert!(state.approved_plan_id().is_none());
    }

    #[test]
    fn mutating_tools_classified() {
        for tool in ["write", "edit", "bash", "task", "mcp"] {
            assert!(
                is_mutating_tool(tool, &json!({})),
                "{tool} must be mutating"
            );
        }
        for tool in [
            "read",
            "search",
            "session_search",
            "question",
            "skill",
            "fetch",
            "websearch",
        ] {
            assert!(
                !is_mutating_tool(tool, &json!({})),
                "{tool} must be read-only"
            );
        }
        // Unknown tools fail closed as read-only only when they are
        // not in the mutating list — an unknown tool name is not a
        // write tool, and the registry rejects it as unknown anyway.
        assert!(!is_mutating_tool("teleport", &json!({})));
    }

    #[test]
    fn git_read_only_subcommands_allowed_mutating_denied() {
        for sub in ["status", "diff", "log", "branch", "show"] {
            assert!(
                !is_mutating_tool("git", &json!({"subcommand": sub})),
                "git {sub} must be read-only"
            );
        }
        for sub in ["add", "commit", "push", "pull", "fetch", "stash"] {
            assert!(
                is_mutating_tool("git", &json!({"subcommand": sub})),
                "git {sub} must be mutating"
            );
        }
        // No recognisable subcommand fails closed (mutating).
        assert!(is_mutating_tool("git", &json!({})));
        assert!(is_mutating_tool("git", &json!({"subcommand": "teleport"})));
        // `command` form, with and without the `git ` prefix.
        assert!(!is_mutating_tool("git", &json!({"command": "git status"})));
        assert!(is_mutating_tool("git", &json!({"command": "push"})));
    }

    #[test]
    fn plan_mode_denies_every_write_tool_even_when_approved() {
        // The gate itself never sees the approved flag: a Deny is
        // a Deny. The registry test proves the flag is ignored.
        let mut state = PlanModeState::new();
        state.enter_plan_mode(draft_plan());
        for (tool, args) in [
            ("write", json!({"path": "a.rs", "content": "x"})),
            (
                "edit",
                json!({"path": "a.rs", "old_text": "x", "new_text": "y"}),
            ),
            ("bash", json!({"command": "ls"})),
            ("git", json!({"subcommand": "commit", "message": "m"})),
            ("task", json!({"prompt": "do it"})),
            ("mcp", json!({"server": "s", "tool": "t"})),
        ] {
            assert!(
                matches!(state.gate(tool, &args), ModeGate::Deny(_)),
                "{tool} must deny in plan mode"
            );
        }
    }

    #[test]
    fn plan_mode_allows_read_tools() {
        let mut state = PlanModeState::new();
        state.enter_plan_mode(draft_plan());
        for (tool, args) in [
            ("read", json!({"path": "a.rs"})),
            ("search", json!({"pattern": "x"})),
            ("session_search", json!({"query": "x"})),
            ("question", json!({"question": "q?"})),
            ("skill", json!({"name": "s"})),
            ("fetch", json!({"url": "https://example.com"})),
            ("websearch", json!({"query": "x"})),
            ("git", json!({"subcommand": "status"})),
            ("git", json!({"subcommand": "diff"})),
        ] {
            assert!(
                matches!(state.gate(tool, &args), ModeGate::Allow),
                "{tool} must allow in plan mode"
            );
        }
    }

    #[test]
    fn approval_unblocks_writes_and_is_per_plan() {
        let mut state = PlanModeState::new();
        let first = draft_plan();
        let first_id = first.id.clone();
        state.enter_plan_mode(first);
        let approved = state.approve_plan().expect("approve must succeed");
        assert_eq!(approved.id, first_id);
        assert_eq!(state.interaction(), InteractionMode::Normal);
        assert_eq!(state.approved_plan_id(), Some(first_id.as_str()));
        assert!(
            matches!(
                state.gate("write", &json!({"path": "a.rs"})),
                ModeGate::Allow
            ),
            "write must allow after approval"
        );
        // A second plan needs a second approval.
        state.enter_plan_mode(draft_plan());
        assert!(
            matches!(
                state.gate("write", &json!({"path": "a.rs"})),
                ModeGate::Deny(_)
            ),
            "a new plan must need its own approval"
        );
        assert_eq!(state.approved_plan_id(), Some(first_id.as_str()));
    }

    #[test]
    fn approve_without_plan_or_outside_plan_mode_errors() {
        let mut state = PlanModeState::new();
        assert_eq!(state.approve_plan(), Err(PlanModeError::NotInPlanMode));
        // In plan mode with no plan (bare switch, driver style):
        state.set_interaction_mode(InteractionMode::Plan);
        assert_eq!(state.approve_plan(), Err(PlanModeError::NoPlan));
    }

    #[test]
    fn abandon_discards_without_approving() {
        let mut state = PlanModeState::new();
        state.enter_plan_mode(draft_plan());
        let abandoned = state.abandon_plan().expect("abandon returns the draft");
        assert_eq!(abandoned.goal, "fix the bug");
        assert_eq!(state.interaction(), InteractionMode::Normal);
        assert!(state.approved_plan_id().is_none());
        assert!(state.abandon_plan().is_none());
    }

    #[test]
    fn permission_modes_vary_independently_of_plan_mode() {
        // Plan mode denies writes under every permission mode.
        for permission in [
            PermissionMode::Allow,
            PermissionMode::Ask,
            PermissionMode::Deny,
        ] {
            let mut state = PlanModeState::new();
            state.set_permission_mode(permission);
            state.enter_plan_mode(draft_plan());
            assert!(
                matches!(
                    state.gate("write", &json!({"path": "a.rs"})),
                    ModeGate::Deny(_)
                ),
                "plan mode must deny under permission {permission}"
            );
            // And toggling permission never moved the interaction switch.
            assert_eq!(state.interaction(), InteractionMode::Plan);
        }
        // Permission mode applies in Normal mode too.
        let mut state = PlanModeState::new();
        state.set_permission_mode(PermissionMode::Ask);
        assert_eq!(state.interaction(), InteractionMode::Normal);
        assert!(
            matches!(
                state.gate("write", &json!({"path": "a.rs"})),
                ModeGate::Ask(_)
            ),
            "Ask must ask in Normal mode"
        );
        state.set_permission_mode(PermissionMode::Deny);
        assert!(
            matches!(
                state.gate("write", &json!({"path": "a.rs"})),
                ModeGate::Deny(_)
            ),
            "Deny must deny in Normal mode"
        );
        assert_eq!(state.interaction(), InteractionMode::Normal);
        // Permission mode never touches read tools.
        for permission in [
            PermissionMode::Allow,
            PermissionMode::Ask,
            PermissionMode::Deny,
        ] {
            let mut state = PlanModeState::new();
            state.set_permission_mode(permission);
            assert!(
                matches!(
                    state.gate("read", &json!({"path": "a.rs"})),
                    ModeGate::Allow
                ),
                "read must allow under permission {permission}"
            );
        }
    }

    #[test]
    fn allow_defers_to_policy_never_loosens_it() {
        // Allow + Normal: the gate allows, so the policy decides
        // afterwards (the registry test proves a policy Deny still
        // denies). The gate itself must not deny anything the
        // policy would allow.
        let state = PlanModeState::new();
        assert!(matches!(
            state.gate("bash", &json!({"command": "ls"})),
            ModeGate::Allow
        ));
    }

    #[test]
    fn set_plan_only_sticks_in_plan_mode() {
        let mut state = PlanModeState::new();
        state.set_plan(draft_plan());
        assert!(state.plan().is_none(), "no plan outside plan mode");
        state.enter_plan_mode(draft_plan());
        let replacement = Plan::new("second goal");
        state.set_plan(replacement.clone());
        assert_eq!(state.plan().map(|p| p.goal.as_str()), Some("second goal"));
    }
}
