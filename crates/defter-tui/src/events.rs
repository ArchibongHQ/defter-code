//! Agent-loop events — the real types from `defter_core::llm`.
//!
//! Slice 1.1 replaced the 1.2 stub with this re-export: the TUI
//! consumes `defter_core::llm::AgentEvent` (contract in
//! `COORDINATION.md`) and the registry's `ToolCall` / `ToolResult`,
//! so the loop and the TUI can never drift apart again. No event type
//! is defined in the TUI itself.

pub use defter_core::llm::{AgentEvent, Usage};
pub use defter_core::tools::{ToolCall, ToolResult};
