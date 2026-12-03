//! Local stub of the agent-loop event type.
//!
//! TODO(1.1): replace with `defter_core::llm::AgentEvent` at integration.
//! Slice 1.1 has not landed yet, so the TUI builds against this stub,
//! which mirrors the contract fixed in COORDINATION.md exactly:
//! `llm::AgentEvent::{TextDelta(String), ToolCallStarted(ToolCall),
//! ToolResult(ToolResult), Done(Usage), Error(String)}` with
//! `ToolCall { name, arguments: serde_json::Value, timeout_ms, cwd }` and
//! `ToolResult { content, is_error, duration_ms, truncated }`.
//! The coordinator adapts this module at integration; do NOT invent a
//! different event shape.

use serde_json::Value;

/// A tool call requested by the agent loop (contract from 1.3 / 1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolCall {
    pub name: String,
    pub arguments: Value,
    pub timeout_ms: u64,
    pub cwd: String,
}

impl ToolCall {
    pub fn new(name: impl Into<String>, arguments: Value) -> Self {
        Self {
            name: name.into(),
            arguments,
            timeout_ms: 120_000,
            cwd: String::new(),
        }
    }
}

/// The result of executing one tool call (contract from 1.3 / 1.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolResult {
    pub content: String,
    pub is_error: bool,
    pub duration_ms: u64,
    pub truncated: bool,
}

impl ToolResult {
    pub fn ok(content: impl Into<String>) -> Self {
        Self {
            content: content.into(),
            is_error: false,
            duration_ms: 0,
            truncated: false,
        }
    }
}

/// Token usage reported when a turn finishes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
}

/// Events the agent loop emits; the TUI consumes them and nothing else.
///
/// TODO(1.1): replace with `defter_core::llm::AgentEvent` at integration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AgentEvent {
    /// One streamed chunk of assistant text.
    TextDelta(String),
    /// The loop is about to execute a tool call.
    ToolCallStarted(ToolCall),
    /// A tool call finished.
    ToolResult(ToolResult),
    /// The turn finished; carries token usage.
    Done(Usage),
    /// The turn failed.
    Error(String),
}
