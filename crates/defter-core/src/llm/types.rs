//! Shared LLM types — Phase 1 slice 1.1 (plan §2.6, §2.4).
//!
//! These types are provider-neutral: the agent loop, the prompt builder
//! and the TUI all speak these, never `async-openai` types directly, so
//! a provider can be swapped (or the raw-reqwest fallback used) without
//! touching the loop. No API key ever appears in any type here.

use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

use crate::tools::{ToolCall, ToolResult};

/// Which provider surface a request uses. Recorded in config, never
/// auto-detected per request (contract 02-provider-config §1.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Surface {
    /// Responses API (default where offered).
    Responses,
    /// Chat Completions API (fallback).
    ChatCompletions,
}

impl Surface {
    pub fn as_str(self) -> &'static str {
        match self {
            Surface::Responses => "responses",
            Surface::ChatCompletions => "chat-completions",
        }
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "responses" => Some(Surface::Responses),
            "chat-completions" => Some(Surface::ChatCompletions),
            _ => None,
        }
    }
}

/// Token usage for one LLM call. `cached_tokens` / `reasoning_tokens`
/// are 0 when the provider does not report them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
}

impl Usage {
    pub fn total(&self) -> u64 {
        self.prompt_tokens + self.completion_tokens
    }

    /// Tokens that were NOT served from cache (the uncached prompt part).
    pub fn uncached_prompt_tokens(&self) -> u64 {
        self.prompt_tokens.saturating_sub(self.cached_tokens)
    }
}

/// One conversation message, in provider-neutral form.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum LlmMessage {
    System(String),
    User(String),
    /// Assistant text, optionally with the tool calls it made.
    Assistant {
        content: String,
        tool_calls: Vec<ToolCallRequest>,
    },
    /// The result of one tool call, keyed by its id.
    Tool {
        tool_call_id: String,
        name: String,
        content: String,
    },
}

impl LlmMessage {
    /// Rough token estimate (chars / 4) — an estimate only, used for
    /// budget planning and for the usage *split* when the provider
    /// reports totals but no per-part breakdown. Never presented as a
    /// measured count.
    pub fn estimated_tokens(&self) -> u64 {
        let chars = match self {
            LlmMessage::System(t) | LlmMessage::User(t) => t.chars().count(),
            LlmMessage::Assistant {
                content,
                tool_calls,
            } => {
                content.chars().count()
                    + tool_calls
                        .iter()
                        .map(|c| c.name.chars().count() + c.arguments.to_string().chars().count())
                        .sum::<usize>()
            }
            LlmMessage::Tool { content, .. } => content.chars().count(),
        };
        (chars / 4).max(1) as u64
    }
}

/// One tool call the model asked for.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCallRequest {
    /// Provider-assigned id; the tool result must carry it back.
    pub id: String,
    pub name: String,
    /// Arguments as a JSON object (parsed; invalid JSON becomes an
    /// error result for that call, never a panic).
    pub arguments: Value,
}

impl ToolCallRequest {
    /// Convert to the registry's [`ToolCall`] (timeout/cwd defaulted).
    pub fn to_tool_call(&self) -> ToolCall {
        ToolCall::new(&self.name, self.arguments.clone())
    }
}

/// What the loop sends to a provider for one step.
#[derive(Debug, Clone)]
pub struct LlmRequest {
    /// Full message history for this step (system first).
    pub messages: Vec<LlmMessage>,
    /// Tool definitions the model may call (JSON Schema `parameters`).
    pub tools: Vec<crate::tools::ToolDefinition>,
    /// Token split of the *system* message, for accounting: the
    /// harness "tax" (plan §2.6). Estimated when the provider gives no
    /// breakdown.
    pub system_split: UsageSplit,
}

/// Estimated token split of the prompt, by part. All fields are
/// estimates (chars / 4) unless `known` is true — which only happens
/// when a provider reports a real breakdown (none does in v1, so
/// `known` is false and the split is recorded as an estimate).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UsageSplit {
    pub system_prompt: u64,
    pub skill_index: u64,
    pub tool_definitions: u64,
    pub user: u64,
    pub output: u64,
    /// True only when the split comes from measured provider data.
    pub known: bool,
}

/// What one provider call returns.
#[derive(Debug, Clone, Default)]
pub struct LlmResponse {
    /// Assistant text for this step (empty when only tool calls).
    pub text: String,
    /// Tool calls the model asked for (empty when it is done).
    pub tool_calls: Vec<ToolCallRequest>,
    /// Token usage reported by the provider for this call.
    pub usage: Usage,
    /// Provider surface that actually served the call.
    pub surface: Option<Surface>,
}

/// Events the agent loop emits; the TUI consumes them and nothing else.
/// This is the contract fixed in `COORDINATION.md`: the TUI stub is
/// replaced by this enum at 1.1 integration.
///
/// No `PartialEq`/`Eq`: the payload types (`ToolCall`, `ToolResult`,
/// owned by slice 1.3's registry) do not derive them, and this slice
/// does not own that file.
#[derive(Debug, Clone)]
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

/// Errors from the LLM layer. No variant ever carries a key.
#[derive(Debug, Error)]
pub enum LlmError {
    /// No key is available for the provider (env var unset/empty).
    /// Never retried: a missing key will not appear on retry.
    #[error("provider key missing (env {0} is unset or empty)")]
    KeyMissing(String),
    /// The provider rejected the request permanently (4xx other than
    /// 429, bad arguments, unknown model). Never retried.
    #[error("provider rejected the request: {0}")]
    Permanent(String),
    /// Rate limit (429) or provider-internal error (5xx) — retryable.
    #[error("provider rate limit / internal error: {0}")]
    Retryable(String),
    /// The request may or may not have been delivered (transport error,
    /// timeout, stream broke mid-response) — retryable, because the
    /// loop is idempotent at the step level (tool calls are claimed
    /// durably before execution; a retried step re-reads history).
    #[error("request delivery unknown: {0}")]
    UnknownDelivery(String),
    /// The response was malformed (bad JSON, bad tool-call arguments
    /// shape the provider produced). Not retried: the same model
    /// answer would fail the same way.
    #[error("malformed provider response: {0}")]
    Malformed(String),
    /// A budget (tokens / tool calls / wall-clock) stopped the loop.
    /// Not an error in the provider; surfaced so `--print` can exit
    /// non-zero with a clear reason.
    #[error("budget exceeded: {0}")]
    Budget(String),
    /// Anything else (config, store, I/O) — never retried.
    #[error("{0}")]
    Other(#[from] anyhow::Error),
}

impl LlmError {
    /// True only for the failures plan §2.4 allows retrying:
    /// rate-limit / provider-internal / unsent-or-unknown-delivery.
    pub fn is_retryable(&self) -> bool {
        matches!(self, LlmError::Retryable(_) | LlmError::UnknownDelivery(_))
    }

    /// Classify an HTTP status code (shared by both providers).
    pub fn from_status(status: u16, body: &str) -> Self {
        let body = redact::redact_text(body, 500);
        match status {
            429 => LlmError::Retryable(format!("HTTP 429: {body}")),
            500..=599 => LlmError::Retryable(format!("HTTP {status}: {body}")),
            _ => LlmError::Permanent(format!("HTTP {status}: {body}")),
        }
    }
}

/// The provider trait (plan §2.6). One method, streaming, with the
/// text callback invoked per streamed chunk (never buffered to the
/// end — the loop forwards deltas to the TUI as they arrive).
///
/// The callback is `FnMut(&str)` rather than a channel so providers
/// stay testable without a runtime channel; the loop passes a closure
/// that `try_send`s into its event channel.
pub trait LlmProvider: Send + Sync {
    fn provider_name(&self) -> &str;
    fn model(&self) -> &str;
    fn surface(&self) -> Surface;

    fn complete<'a>(
        &'a self,
        request: &'a LlmRequest,
        on_text: &'a mut (dyn FnMut(&str) + Send + 'a),
    ) -> Pin<Box<dyn Future<Output = Result<LlmResponse, LlmError>> + Send + 'a>>;
}

/// Budgets enforced by the harness at the execution layer (plan §2.4),
/// never by asking the model to be frugal.
#[derive(Debug, Clone, Copy)]
pub struct Budgets {
    /// Max input+output tokens per session (0 = uncapped).
    pub max_tokens_per_session: u64,
    /// Max input+output tokens per UTC day (0 = uncapped; enforced
    /// only when a store is present to sum the day).
    pub max_tokens_per_day: u64,
    /// Max tool calls per session.
    pub max_tool_calls_per_session: u32,
    /// Max wall-clock per session.
    pub max_wall_clock: Duration,
    /// Max LLM steps (one step = one streamed call) per turn.
    pub max_steps_per_turn: u32,
    /// Compact the session when estimated prompt tokens exceed this.
    pub compact_threshold_tokens: u64,
    /// Max subagent nesting depth for the `task` tool.
    pub max_task_depth: u8,
}

impl Default for Budgets {
    fn default() -> Self {
        Self {
            max_tokens_per_session: 0,
            max_tokens_per_day: 0,
            max_tool_calls_per_session: 1000,
            max_wall_clock: Duration::from_secs(3600),
            max_steps_per_turn: 50,
            compact_threshold_tokens: 100_000,
            max_task_depth: 3,
        }
    }
}

/// Per-turn token accounting, split by prompt part (plan §2.6).
/// Recorded in the store's `turns` table by `accounting.rs`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TurnAccounting {
    pub prompt_tokens: u64,
    pub completion_tokens: u64,
    pub cached_tokens: u64,
    pub reasoning_tokens: u64,
    /// Split of the prompt tokens (estimated unless `split_known`).
    pub split: UsageSplit,
    /// The harness "tax": system prompt + tool definitions subtotal.
    pub harness_tax_tokens: u64,
}

impl From<Usage> for TurnAccounting {
    fn from(u: Usage) -> Self {
        Self {
            prompt_tokens: u.prompt_tokens,
            completion_tokens: u.completion_tokens,
            cached_tokens: u.cached_tokens,
            reasoning_tokens: u.reasoning_tokens,
            split: UsageSplit::default(),
            harness_tax_tokens: 0,
        }
    }
}

/// Small helpers shared by providers.
pub mod helpers {
    use super::*;

    /// Split a provider-reported prompt total across prompt parts by
    /// their estimated sizes. Returns `(split, known=false)` — the
    /// split is an estimate, recorded as such.
    pub fn split_prompt_tokens(total_prompt: u64, split: UsageSplit) -> UsageSplit {
        let est_total =
            split.system_prompt + split.skill_index + split.tool_definitions + split.user;
        if est_total == 0 || total_prompt == 0 {
            return UsageSplit {
                system_prompt: 0,
                skill_index: 0,
                tool_definitions: 0,
                user: total_prompt,
                output: 0,
                known: false,
            };
        }
        let scale =
            |est: u64| -> u64 { ((est as u128 * total_prompt as u128) / est_total as u128) as u64 };
        let mut out = UsageSplit {
            system_prompt: scale(split.system_prompt),
            skill_index: scale(split.skill_index),
            tool_definitions: scale(split.tool_definitions),
            user: scale(split.user),
            output: 0,
            known: false,
        };
        // Fix rounding so the parts sum to the reported total.
        let sum = out.system_prompt + out.skill_index + out.tool_definitions + out.user;
        out.user = out.user.saturating_add(total_prompt.saturating_sub(sum));
        out
    }

    /// Parse a tool-call `arguments` string. Invalid JSON is an error
    /// result for that call, never a panic, and the raw string is kept
    /// (truncated) in the message for diagnosis.
    pub fn parse_tool_arguments(raw: &str) -> Result<Value, String> {
        if raw.trim().is_empty() {
            return Ok(Value::Object(Default::default()));
        }
        serde_json::from_str(raw).map_err(|e| {
            format!(
                "invalid tool-call arguments JSON ({e}); raw (truncated): {}",
                crate::llm::types::redact::redact_text(raw, 200)
            )
        })
    }

    /// Accumulate streamed tool-call chunks (Chat Completions SSE):
    /// chunks arrive per index, each carrying a partial id / name /
    /// arguments fragment.
    #[derive(Debug, Default)]
    pub struct ToolCallAccumulator {
        calls: HashMap<u32, (String, String, String)>,
    }

    impl ToolCallAccumulator {
        pub fn new() -> Self {
            Self::default()
        }

        pub fn push(
            &mut self,
            index: u32,
            id: Option<&str>,
            name: Option<&str>,
            arguments: Option<&str>,
        ) {
            let entry = self.calls.entry(index).or_default();
            if let Some(id) = id.filter(|s| !s.is_empty()) {
                entry.0 = id.to_string();
            }
            if let Some(name) = name.filter(|s| !s.is_empty()) {
                entry.1 = name.to_string();
            }
            if let Some(args) = arguments {
                entry.2.push_str(args);
            }
        }

        /// Finalise, in index order. A call with an empty name is
        /// dropped (a provider artefact, never dispatched).
        pub fn finish(self) -> Vec<ToolCallRequest> {
            let mut indices: Vec<u32> = self.calls.keys().copied().collect();
            indices.sort_unstable();
            indices
                .into_iter()
                .filter_map(|i| {
                    let (id, name, arguments) = self.calls.get(&i)?.clone();
                    if name.is_empty() {
                        return None;
                    }
                    Some(ToolCallRequest {
                        id: if id.is_empty() {
                            format!("call_{i}")
                        } else {
                            id
                        },
                        name,
                        arguments: parse_tool_arguments(&arguments)
                            .unwrap_or_else(|_| Value::String(arguments.clone())),
                    })
                })
                .collect()
        }
    }
}

/// Redaction helpers: keys must never reach logs, errors, or the DB.
pub mod redact {
    /// Truncate text to `max_chars` (with an omission note). Used for
    /// error bodies so a provider error cannot leak a long payload.
    pub fn redact_text(text: &str, max_chars: usize) -> String {
        let mut out: String = text.chars().take(max_chars).collect();
        if text.chars().count() > max_chars {
            out.push_str("… [truncated]");
        }
        out
    }

    /// True when an env-var name looks like a key variable.
    pub fn looks_like_key_var(name: &str) -> bool {
        name.ends_with("_API_KEY")
            || name.contains("TOKEN")
            || name.contains("SECRET")
            || name.contains("PASSWORD")
    }
}
