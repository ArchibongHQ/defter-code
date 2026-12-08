//! Background learning pass — Phase 2, DF-2.01.
//!
//! Plain: while work goes on, DefterCode quietly reviews its own
//! past turns in the background and writes down what it learned —
//! better instructions for itself (skills) and a short memory — so
//! it gets better over time without being asked.
//!
//! Technical: a background fork of the agent loop, triggered after
//! the answer (memory review every 10 user turns; skill review when
//! a turn used ≥10 tool iterations), whitelisted to memory+skills
//! tools only, ≤16 iterations, input ≤75% of context capped at
//! 600k tokens. It writes only through the scored write path
//! (patch the loaded skill first, then the umbrella skill, then a
//! support file, then a new skill), with the frozen evaluator
//! (DF-2.02) scoring every proposed skill change (keep/discard)
//! before it lands.
//!
//! Rules enforced here, in code:
//! * **After the answer only.** The pass is invoked on a finished
//!   turn; it never runs mid-answer. Cron sessions skip the review
//!   entirely.
//! * **Digest, never transcript.** The fork receives a 24-message
//!   tail rendered as structured lines, with anything omitted
//!   counted and flagged `partial_context` — no silent truncation.
//!   A partial-context review can never justify a keep.
//! * **Whitelist.** The fork may call `skill` and `session_search`
//!   only. Writes are not tools: the pass code applies proposals
//!   through the skill/memory write APIs after scoring. The model
//!   never holds a write tool.
//! * **Evaluator gates every skill change.** A patch lands only on
//!   a `Keep` verdict from the frozen evaluator; new skills pass
//!   the static hard gates. Every scored run is recorded in the
//!   experiment log.
//! * **Blocklist on every write.** Secrets, credentials, one-off
//!   paths, and transient state never land in a skill or memory
//!   file. The digest redacts secret shapes before the fork sees
//!   them, too.
//! * **Guard 1.** The pass refuses to run on an unverified seed:
//!   the caller verifies the seed and passes the result in.
//! * **Never deletes.** The pass only patches, appends, and
//!   creates. Pinned skills are never patched by a background pass.

pub mod blocklist;
pub mod config;
pub mod digest;
pub mod gate;
pub mod pass;
pub mod proposal;
pub mod trigger;
pub mod whitelist;
pub mod write_path;

pub use blocklist::{check_proposal, proposal_text_blocked};
pub use config::{LearningConfig, MAX_INPUT_TOKENS};
pub use digest::{Digest, build_digest, estimate_tokens};
pub use gate::{WriteGate, default_evals_dir};
pub use pass::{PassDeps, PassOutcome, PassStatus, run_pass};
pub use proposal::{ProposedWrite, parse_proposals};
pub use trigger::{Trigger, TriggerAssessment, assess_all};
pub use whitelist::{FORK_ALLOWED_TOOLS, is_allowed};
pub use write_path::{DisposeOutcome, WriteStep, dispose_proposals};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "learning ready (Phase 2, DF-2.01: background learning pass)"
}
