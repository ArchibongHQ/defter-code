//! agent-driver protocol — Phase 1 slice 1.5 (Mode B, plan §4.2).
//!
//! DefterCode in driver mode is a local stdio JSON-RPC tool executor
//! with **no language-model call inside it**. A coding agent (in the Muse
//! runtime) does all the reasoning and sends tool calls; DefterCode
//! executes shell/file/web tools fast and returns results. The
//! protocol is frozen v1.0 (`docs/contracts/01-driver-protocol.md`);
//! this module implements it, it does not change it.
//!
//! Layout:
//!
//! * [`protocol`] — envelope helpers, error codes, version
//!   negotiation (tolerate ±1 minor).
//! * [`fail_closed`] — the fail-closed no-key rule: the driver
//!   refuses to start if a provider key is configured (contract
//!   §6.5). No LLM client is linked into the driver path at all.
//! * [`ledger`] — per-call accounting in the SQLite `tool_calls`
//!   table, plus the stderr JSONL event log (every line carries
//!   `llm_tokens: 0` — Mode B burns zero LLM tokens).
//! * [`server`] — the stateful session: registry wired to the landed
//!   skill index and session store, approval gate, budgets, and the
//!   nine protocol methods (`initialize`, `tools/list`, `tools/call`,
//!   `session/list`, `session/read`, `skills/list`, `skills/read`,
//!   `memory/read`, `shutdown`).
//!
//! The stdio framing (one JSON-RPC message per line on stdin/stdout,
//! signals, exit codes) lives in the `defter-driver` binary, so the
//! session is testable without a subprocess.

pub mod fail_closed;
pub mod ledger;
pub mod protocol;
pub mod server;

pub use fail_closed::check_fail_closed;
pub use protocol::{MAX_MESSAGE_BYTES, PROTOCOL_VERSION};
pub use server::{
    DEFAULT_MAX_OUTPUT_BYTES, DriverConfig, DriverServer, ServerExit, default_data_dir,
    default_db_path,
};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "driver protocol implemented (Phase 1.5: stdio JSON-RPC, no LLM inside)"
}
