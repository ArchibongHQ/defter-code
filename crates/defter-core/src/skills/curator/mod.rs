//! Deterministic curator — Phase 2, DF-2.03.
//!
//! Plain: a tidy-up pass that finds skills nobody has used for a
//! while and archives them, so the skill library stays small and
//! the model is not forced to read dead instructions.
//!
//! Technical: a deterministic (no LLM) pass that runs on inactivity
//! or on explicit invocation — never on a cron schedule, never
//! inside a cron session. A skill unused for 14 days is marked
//! stale (reported, not moved); unused for 30 days it is archived
//! (moved to `.archive/`, never deleted). Pinned skills, names in
//! config `curator.disabled`, and bundled (seed-library) skills are
//! exempt. Every real run takes a snapshot of the skill library
//! first (directory-tree copy + `manifest.json` under
//! `.curator_backups/<utc-iso>/`), so any run can be rolled back.
//!
//! The LLM fork on top of this pass is DF-2.12 (opt-in proposer
//! only) — not this module.

pub mod assess;
pub mod config;
pub mod error;
pub mod pass;
pub mod snapshot;
pub mod time;

pub use assess::{ExemptReason, SkillAssessment, Verdict, assess_library};
pub use config::{
    CuratorConfig, DEFAULT_ARCHIVE_DAYS, DEFAULT_IDLE_HOURS, DEFAULT_INTERVAL_DAYS,
    DEFAULT_STALE_DAYS,
};
pub use error::CuratorError;
pub use pass::{CuratorDue, CuratorOutcome, CuratorStatus, curator_due, run_curator};
pub use snapshot::{
    BACKUPS_DIR, CuratorSnapshot, RollbackOutcome, SnapshotSummary, list_snapshots, load_manifest,
    rollback, take_snapshot,
};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "curator ready (Phase 2, DF-2.03: deterministic curator)"
}
