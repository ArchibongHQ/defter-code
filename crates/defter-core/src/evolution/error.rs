//! Evolution errors — Phase 2, DF-2.04.
//!
//! One error type for the minimal evolution run, wrapping the
//! store, skill, snapshot, provider, and I/O failures it can hit.
//! No variant carries a secret: messages name paths and skill names
//! only. A refused run is not an error — see
//! [`EvolutionStatus::Refused`](super::run::EvolutionStatus).

use thiserror::Error;

use crate::llm::LlmError;
use crate::skills::SkillError;
use crate::skills::curator::CuratorError;
use crate::store::StoreError;

/// What can go wrong in an evolution run.
#[derive(Debug, Error)]
pub enum EvolutionError {
    /// The SQLite store failed (usage history, ledger).
    #[error("store error: {0}")]
    Store(#[from] StoreError),
    /// A skill file failed to load or parse.
    #[error("skill error: {0}")]
    Skill(#[from] SkillError),
    /// A filesystem failure (snapshot copy, staged-proposal write).
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    /// The curator snapshot guarding the run failed.
    #[error("snapshot error: {0}")]
    Snapshot(#[from] CuratorError),
    /// The reflection provider call failed (after its retry).
    #[error("provider error: {0}")]
    Provider(#[from] LlmError),
    /// A config value is out of range, or the reflection provider
    /// names no provider row.
    #[error("evolution config error: {0}")]
    Config(String),
    /// A reflection proposal could not be applied (unknown section,
    /// a second section, a variant that will not render).
    #[error("reflection proposal error: {0}")]
    Proposal(String),
}
