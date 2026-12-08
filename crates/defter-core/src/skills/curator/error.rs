//! Curator errors — Phase 2, DF-2.03.
//!
//! One error type for the deterministic curator pass, wrapping the
//! store, skill, snapshot, and I/O failures it can hit. No variant
//! carries a secret: messages name paths and skill names only.

use thiserror::Error;

use crate::skills::SkillError;
use crate::store::StoreError;

/// What can go wrong in a curator run.
#[derive(Debug, Error)]
pub enum CuratorError {
    /// The SQLite store failed (usage history, curator state, ledger).
    #[error("store error: {0}")]
    Store(#[from] StoreError),
    /// A skill file failed to load, parse, archive, or restore.
    #[error("skill error: {0}")]
    Skill(#[from] SkillError),
    /// A filesystem failure (snapshot copy, manifest write, rollback).
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// A snapshot id or manifest is missing, malformed, or unsafe.
    #[error("snapshot error: {0}")]
    Snapshot(String),
    /// A config value is out of range (stale/archive days, interval,
    /// idle hours) or a disabled name is not a valid skill name.
    #[error("curator config error: {0}")]
    Config(String),
    /// The run was refused for a stated reason (paused, cron session,
    /// nothing to do). Not a failure — the caller maps it to exit 2.
    #[error("curator run refused: {0}")]
    Refused(String),
}
