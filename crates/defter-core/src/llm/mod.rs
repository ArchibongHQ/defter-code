//! LLM provider layer — Phase 1 slice 1.1 (plan §2.6, §2.4).
//!
//! Generic OpenAI-compatible provider (Responses + Chat Completions)
//! over `async-openai` 0.43.0, with a raw-`reqwest` fallback, a
//! three-tier prompt builder, token accounting in SQLite, a durable
//! inbox + write-ahead claim for tool calls, narrow retry (≤ 4,
//! jittered backoff), and the one-step-one-LLM-call agent loop.
//!
//! No LLM call happens without a provider key from the environment;
//! no key ever appears in code, logs, or the database.

pub mod accounting;
pub mod agent;
pub mod config;
pub mod inbox;
pub mod mock;
pub mod prompt;
pub mod provider;
pub mod retry;
pub mod types;

pub use accounting::{
    check_spend_caps, day_token_total, read_turn, record_turn, session_token_total,
};
pub use agent::{AgentConfig, AgentLoop, LoopSubagentRunner, TurnOutcome, complete_with_retry};
pub use config::{
    AppConfig, Caps, ConfigError, ProviderConfig, default_config_paths, load_config,
    load_config_or_default, parse_config,
};
pub use inbox::{ClaimStatus, claim_tool_call, complete_tool_call, list_orphan_claims};
pub use mock::{LlmErrorKind, MockProvider, MockStep};
pub use prompt::{
    PromptParts, build_prompt, build_repo_block, build_stable_block, build_volatile_block,
    estimate_tokens,
};
pub use provider::{OpenAiProvider, ReqwestProvider, provider_for, reqwest_provider_for};
pub use retry::{MAX_RETRIES, backoff_delay_ms, max_attempts, next_retry};
pub use types::{
    AgentEvent, Budgets, LlmError, LlmMessage, LlmProvider, LlmRequest, LlmResponse, Surface,
    ToolCallRequest, TurnAccounting, Usage, UsageSplit,
};

/// Module status string for the skeleton wiring test in `lib.rs`.
pub fn status() -> &'static str {
    "llm provider + agent loop implemented (Phase 1.1: async-openai 0.43.0 + raw-reqwest fallback, three-tier prompt, token accounting, durable inbox, retry ≤4)"
}
