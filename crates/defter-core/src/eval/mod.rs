//! Frozen deterministic evaluator — Phase 2, DF-2.02 (the precondition
//! for the learning pass DF-2.01 and evolution DF-2.04).
//!
//! Plain: a fixed, unchanging test that scores whether a skill change
//! actually helped — so the loop can prove an improvement instead of
//! believing its own press release.
//!
//! The evaluator is a **pinned artefact**: a version plus a SHA-256 over
//! the eval sets and the gate thresholds. A new version is a
//! human-approved bump, never an automatic write. The evaluator version
//! is recorded in the experiment log (the store's `ledger`) for every run
//! it scores.
//!
//! Rules enforced here, in code:
//! * **Deterministic only.** No LLM call anywhere in this module, and
//!   no LLM-as-judge as scorer: a generative judge can be gamed and
//!   cannot be hashed into a pin. Behavioural outcomes arrive from the
//!   caller (a harness run); the evaluator aggregates and decides.
//! * **Benchmarks are gates, not fitness.** A variant improving one
//!   category while dropping another is rejected — per-category results
//!   are reported as counts, never as a single blended percentage.
//! * **Holdout governs.** Train examples are for learning only and are
//!   never used to claim an improvement; val tunes; holdout decides.
//! * **No silent truncation.** A run on partial context is flagged
//!   `partial_context` and its result can never justify a keep.
//! * **The full test suite must pass 100%** for a keep; the suite result
//!   is supplied by the caller and recorded, never assumed.
//! * **Convergence stop rule.** A run stops early on N consecutive
//!   noise-discards (N = 3, recorded in the evaluator version) or on
//!   oscillation (a kept body re-proposed after being replaced).
//!
//! What this module does NOT do: run the agent loop, propose skill
//! text, or write skills. Scoring is the whole job.

pub mod convergence;
pub mod gates;
pub mod runner;
pub mod score;
pub mod seed_verify;
pub mod set;
pub mod version;

pub use convergence::{ConvergenceDecision, ConvergenceTracker};
pub use gates::{DriftCheck, StaticReport, check_drift, run_static_gates};
pub use runner::{CheckOutcome, CheckRunner, CommandCheckRunner, DEFAULT_CHECK_TIMEOUT};
pub use score::{CategoryScore, EvalReport, EvalVerdict, Outcome, score_variant};
pub use seed_verify::{SeedCheck, SeedVerifyReport, verify_seed};
pub use set::{EvalExample, EvalSet, MachineCheck, canonical_eval_sets, load_eval_sets};
pub use version::{EvaluatorVersion, pin_evaluator};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "eval ready (Phase 2, DF-2.02: frozen deterministic evaluator v1.0.0)"
}
