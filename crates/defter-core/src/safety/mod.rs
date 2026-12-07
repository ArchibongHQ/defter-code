//! Safety: permission policy, OS sandbox, snapshots/rollback, diff review.
//!
//! Phase 1 slice 1.7 (plan §2.5, §5; contract `05-permission-policy.md`
//! v1.0). The library stays UI-free: nothing here writes to stdout —
//! policy decisions go to the `tracing` log, diffs are rendered as text
//! for the TUI/driver to show.
//!
//! * [`policy::Policy`] — allow/ask/deny, last-match-wins, granular
//!   patterns, per-agent overrides, deny-by-default for destructive
//!   actions. Policy is data (TOML), not code; see
//!   [`policy::DEFAULT_POLICY_TOML`] for the shipped default.
//! * [`sandbox::Sandbox`] — best-effort OS confinement: landlock for the
//!   current process where the kernel supports it, bubblewrap for tool
//!   child processes, and a documented, loudly logged no-op fallback when
//!   neither is available. Never a hard failure, never a pretend-sandbox.
//! * [`snapshot::Snapshot`] — copy a file/tree before a write, restore it
//!   byte-identically with [`snapshot::rollback`].
//! * [`diff::DiffReview`] — render a [`diff::FileDiff`] as a unified diff
//!   for per-turn review before a write lands.
//! * [`checkpoint::CheckpointStore`] — per-turn checkpoints on top of the
//!   snapshot machinery, with two-mode rewind (slice 1.10).
//! * [`plan_mode::PlanModeState`] — plan mode + permission mode: two
//!   independent switches (slice 1.9). Plan mode denies mutating tools
//!   until the draft plan is approved; the permission mode (allow / ask
//!   / deny) tightens mutating calls, hardening-only, and never
//!   loosens a policy `Deny`.

pub mod checkpoint;
pub mod diff;
pub mod glob;
pub mod plan_mode;
pub mod policy;
pub mod sandbox;
pub mod snapshot;

pub use plan_mode::{
    InteractionMode, ModeGate, PERMISSION_MODE_RULE_ID, PLAN_MODE_RULE_ID, PermissionMode,
    PlanModeError, PlanModeState, is_mutating_tool,
};

pub use checkpoint::{
    CHECKPOINT_REF_PREFIX, Checkpoint, CheckpointError, CheckpointStore,
    MAX_CHECKPOINTS_PER_SESSION, RewindMode, RewindOutcome, is_checkpoint_ref, refuse_push_of_ref,
};
pub use diff::{DiffReview, DiffSummary, FileDiff, ReviewOutcome};
pub use glob::{glob_match, glob_match_path};
pub use policy::{
    Action, DEFAULT_POLICY_TOML, Decision, DecisionRecord, KNOWN_TOOLS, Policy, PolicyError,
    is_secrets_path, match_string,
};
pub use sandbox::{NetworkPolicy, Sandbox, SandboxBackend, SandboxConfig, SandboxOutcome};
pub use snapshot::{Snapshot, rollback};

/// Status string for the skeleton wiring (cf. the other modules' `status()`).
pub fn status() -> &'static str {
    "safety: permission policy + best-effort sandbox + snapshots/rollback + diff review + plan mode (Phase 1.7, 1.9)"
}
