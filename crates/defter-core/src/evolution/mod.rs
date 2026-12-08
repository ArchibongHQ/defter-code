//! Minimal evolution — Phase 2, DF-2.04.
//!
//! Plain: when a skill keeps failing the same way, try small
//! rewrites of its wording, test each rewrite, and keep only the
//! ones that measurably score better — the wording improves by
//! experiment, not by guesswork.
//!
//! Technical: a minimal reflective-evolution loop over skill text
//! (tier 1 only). A population of prompt variants, each with a
//! parent id and full ancestry; reflection = one LLM call on
//! (skill, 3 failing traces, score) proposing a revised instruction
//! for one section (round-robin); the Pareto keep-set is the
//! per-example best union (specialists survive even if mediocre
//! overall); the gate is the frozen evaluator (DF-2.02) — held-out
//! set, full test suite 100%, skill ≤15 KB, no semantic drift.
//! Deployment is as a staged proposal only, never a direct live
//! write; no evolved content is hot-swapped into an active
//! conversation. The curator's snapshot/rollback (DF-2.03) is the
//! safety net: every real run snapshots first.
//!
//! Rules enforced here, in code:
//! * **Evaluator gates every change.** Nothing lands on a single
//!   model's say-so: a variant is staged only on a `Keep` verdict
//!   from the frozen evaluator. The keyword-overlap fitness
//!   heuristic from the reference is not shipped — the real
//!   evaluator scores instead.
//! * **Tier 1 only.** Skills, nothing else. Tool descriptions,
//!   system-prompt sections, and tool code are not evolvable here.
//! * **Staged only.** Kept variants land as files under the data
//!   dir; the live skill file is never written by evolution.
//! * **Convergence stops the run.** The M1 tracker (N = 3
//!   noise-discards, oscillation) ends a plateauing run early.
//! * **Guard 1.** The run refuses on an unverified seed, and cron
//!   sessions never run evolution.

pub mod candidate;
pub mod config;
pub mod error;
pub mod pareto;
pub mod reflection;
pub mod run;
pub mod stage;

pub use candidate::{Candidate, Population};
pub use config::{
    DEFAULT_EVAL_SET_SIZE, DEFAULT_ITERATIONS, DEFAULT_PARALLELISM, DEFAULT_POPULATION,
    EvolutionConfig,
};
pub use error::EvolutionError;
pub use pareto::{ParetoResult, pareto_keep_set};
pub use reflection::{
    ReflectionProposal, ReflectionTrace, parse_reflection, replace_section, slot_for_iteration,
};
pub use run::{EvolutionDeps, EvolutionOutcome, EvolutionStatus, run_evolution};
pub use stage::{StagedProposal, list_staged, stage_proposal};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "evolution ready (Phase 2, DF-2.04: minimal evolution, tier 1 skills only)"
}
