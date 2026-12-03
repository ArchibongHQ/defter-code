//! Agent loop — Phase 1 slice 1.1 (plan §2.4).
//!
//! One step = one streamed LLM call, reloaded from history (no hidden
//! in-memory tool loop — this is what makes every step
//! crash-recoverable, with the durable log as the single source of
//! truth). Per step: assemble the three-tier prompt, stream the model
//! response, execute each tool call through the registry (approval
//! gate → execute → cap output → append result), repeat until the
//! model stops calling tools or a budget (tokens / tool calls /
//! wall-clock) is hit, then compact if over threshold.
//!
//! Durable inbox: every tool call is claimed in the store before
//! dispatch (see `inbox.rs`); orphan claims from a crashed process
//! are reconciled on restart (failed, never replayed).
//!
//! Retry is narrow and observable: initial request + at most 4
//! retries, jittered exponential backoff, for rate-limit /
//! provider-internal / unsent-or-unknown-delivery failures only
//! (see `retry.rs`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::mpsc;

use crate::llm::accounting::{check_spend_caps, record_turn};
use crate::llm::inbox::{ClaimStatus, claim_tool_call, complete_tool_call, list_orphan_claims};
use crate::llm::prompt::{build_repo_block, build_volatile_block};
use crate::llm::retry::next_retry;
use crate::llm::types::{
    AgentEvent, Budgets, LlmError, LlmMessage, LlmProvider, LlmRequest, LlmResponse, Usage,
    UsageSplit,
};
use crate::skills::SkillIndex;
use crate::store::{Store, now_rfc3339};
use crate::tools::dispatchers::{SubagentRunner, TaskBudget};
use crate::tools::{ToolRegistry, ToolResult};

/// Outcome of one user turn.
#[derive(Debug, Clone)]
pub struct TurnOutcome {
    /// Final assistant text.
    pub text: String,
    /// Total usage across all steps of the turn.
    pub usage: Usage,
    /// LLM steps taken (one step = one streamed call).
    pub steps: u32,
    /// Tool calls executed in the turn.
    pub tool_calls: u32,
    /// Whether the session was compacted during the turn.
    pub compacted: bool,
    /// Session id (for `--print` reporting / resume).
    pub session_id: String,
}

/// Configuration for one [`AgentLoop`].
#[derive(Debug, Clone)]
pub struct AgentConfig {
    pub project_root: PathBuf,
    pub budgets: Budgets,
    /// Max retries after the initial request (plan §2.4: ≤ 4).
    pub max_retries: u32,
}

impl Default for AgentConfig {
    fn default() -> Self {
        Self {
            project_root: std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
            budgets: Budgets::default(),
            max_retries: 4,
        }
    }
}

/// The agent loop. Owns the provider, the registry, the (optional)
/// store, and the in-memory history for this session.
pub struct AgentLoop {
    provider: Arc<dyn LlmProvider>,
    registry: Arc<ToolRegistry>,
    store: Option<Arc<Store>>,
    skill_index: Option<Arc<SkillIndex>>,
    config: AgentConfig,
    session_id: String,
    /// In-memory history (system prompt excluded; rebuilt per step).
    history: Vec<LlmMessage>,
    /// Stable tier-1 block, built once and reused byte-identically.
    stable_block: String,
    turn_index: i64,
    tokens_used_session: u64,
    tool_calls_session: u32,
    started: Instant,
}

impl AgentLoop {
    /// Create a loop for a fresh session (new UUID). When a store is
    /// present the session row is created immediately.
    pub fn new(
        provider: Arc<dyn LlmProvider>,
        registry: Arc<ToolRegistry>,
        store: Option<Arc<Store>>,
        skill_index: Option<Arc<SkillIndex>>,
        config: AgentConfig,
    ) -> Self {
        let session_id = uuid::Uuid::new_v4().to_string();
        Self::open(provider, registry, store, skill_index, config, session_id)
    }

    /// Create (or resume) a loop for `session_id`. On resume the
    /// history is reloaded from the store's messages (text only: an
    /// assistant message's tool calls are recorded in the message text
    /// as a `[tool calls: …]` marker line — see `record_assistant` —
    /// and the tool results survive as `tool` messages, so a resumed
    /// turn still sees what was done, just not the structured call
    /// that produced it; the durable `tool_calls` table remains the
    /// source of truth for claims).
    pub fn open(
        provider: Arc<dyn LlmProvider>,
        registry: Arc<ToolRegistry>,
        store: Option<Arc<Store>>,
        skill_index: Option<Arc<SkillIndex>>,
        config: AgentConfig,
        session_id: String,
    ) -> Self {
        let stable_block = {
            let l0 = skill_index
                .as_ref()
                .map(|i| i.render_l0())
                .unwrap_or_default();
            crate::llm::prompt::build_stable_block(&ToolRegistry::tool_definitions(), &l0)
        };
        let mut history = Vec::new();
        if let Some(store) = &store
            && let Ok(messages) = store.read_session_messages(&session_id, None)
        {
            for m in messages {
                let msg = match m.role.as_str() {
                    "user" => LlmMessage::User(m.content),
                    "assistant" => LlmMessage::Assistant {
                        content: m.content,
                        tool_calls: vec![],
                    },
                    "tool" => LlmMessage::Tool {
                        tool_call_id: m.tool_call_id.unwrap_or_default(),
                        name: m.tool_name.unwrap_or_default(),
                        content: m.content,
                    },
                    _ => continue,
                };
                history.push(msg);
            }
            // A missing session row is created implicitly by the first
            // `record_message` call (store behaviour); nothing to do
            // here — creating a row here would mint the wrong id.
        }
        Self {
            provider,
            registry,
            store,
            skill_index,
            config,
            session_id,
            history,
            stable_block,
            turn_index: 0,
            tokens_used_session: 0,
            tool_calls_session: 0,
            started: Instant::now(),
        }
    }

    pub fn session_id(&self) -> &str {
        &self.session_id
    }

    pub fn history(&self) -> &[LlmMessage] {
        &self.history
    }

    /// Run one user turn to completion. Emits [`AgentEvent`]s on
    /// `events` when provided (the TUI consumes them).
    pub async fn run_task(
        &mut self,
        task: &str,
        events: Option<&mpsc::Sender<AgentEvent>>,
    ) -> Result<TurnOutcome, LlmError> {
        // Orphan check: a previous process must never leave a claim
        // this session would replay. Store::open reconciles on open;
        // if any are still `started` here, refuse to run.
        if let Some(store) = &self.store {
            let orphans = list_orphan_claims(store, &self.session_id)
                .map_err(|e| LlmError::Other(e.into()))?;
            if !orphans.is_empty() {
                return Err(LlmError::Other(anyhow::anyhow!(
                    "refusing to run: {} orphan tool-call claim(s) in session {} (restart reconciles them; they are never replayed)",
                    orphans.len(),
                    self.session_id
                )));
            }
        }
        self.history.push(LlmMessage::User(task.to_string()));
        if let Some(store) = &self.store {
            let _ = store.record_message(&self.session_id, "user", task);
        }

        let mut total_usage = Usage::default();
        let mut steps: u32 = 0;
        let mut tool_calls_made: u32 = 0;
        let mut compacted = false;
        let final_text: String;

        loop {
            // -- budget checks (harness-enforced, never by the model) --
            if self.started.elapsed() > self.config.budgets.max_wall_clock {
                return Err(LlmError::Budget(format!(
                    "wall-clock cap hit: {:?} > {:?}",
                    self.started.elapsed(),
                    self.config.budgets.max_wall_clock
                )));
            }
            if steps >= self.config.budgets.max_steps_per_turn {
                return Err(LlmError::Budget(format!(
                    "step cap hit: {steps} steps in one turn"
                )));
            }
            if let Some(store) = &self.store
                && let Some(hit) = check_spend_caps(
                    store,
                    &self.session_id,
                    self.config.budgets.max_tokens_per_session,
                    self.config.budgets.max_tokens_per_day,
                )
                .map_err(|e| LlmError::Other(e.into()))?
            {
                return Err(LlmError::Budget(hit));
            }

            // -- assemble the prompt (three tiers) --
            let parts = self.build_prompt_parts(task);
            let mut messages = vec![LlmMessage::System(parts.system_prompt())];
            messages.extend(self.history.iter().cloned());
            let request = LlmRequest {
                messages,
                tools: ToolRegistry::tool_definitions(),
                system_split: parts.split,
            };

            // -- one streamed LLM call, with narrow retry --
            let events_for_text = events;
            let mut on_text = |chunk: &str| {
                if let Some(tx) = events_for_text {
                    let _ = tx.try_send(AgentEvent::TextDelta(chunk.to_string()));
                }
            };
            let response = complete_with_retry(
                self.provider.as_ref(),
                &request,
                self.config.max_retries,
                &mut on_text,
            )
            .await?;
            steps += 1;
            total_usage.prompt_tokens += response.usage.prompt_tokens;
            total_usage.completion_tokens += response.usage.completion_tokens;
            total_usage.cached_tokens += response.usage.cached_tokens;
            total_usage.reasoning_tokens += response.usage.reasoning_tokens;
            self.tokens_used_session += response.usage.total();

            // -- token accounting (per turn, in SQLite) --
            if let Some(store) = &self.store {
                let _ = record_turn(
                    store,
                    &self.session_id,
                    self.turn_index,
                    self.provider.model(),
                    response.usage,
                    request.system_split,
                );
            }
            self.turn_index += 1;

            // -- record the assistant message (text + tool calls) --
            let assistant_text = response.text.clone();
            self.history.push(LlmMessage::Assistant {
                content: assistant_text.clone(),
                tool_calls: response.tool_calls.clone(),
            });
            if let Some(store) = &self.store {
                let stored = record_assistant_text(&assistant_text, &response.tool_calls);
                let _ = store.record_message(&self.session_id, "assistant", &stored);
            }

            if response.tool_calls.is_empty() {
                final_text = assistant_text;
                if let Some(tx) = events {
                    let _ = tx.try_send(AgentEvent::Done(total_usage));
                }
                break;
            }

            // -- execute each tool call (claim → dispatch → complete) --
            for call in &response.tool_calls {
                if self.tool_calls_session >= self.config.budgets.max_tool_calls_per_session {
                    return Err(LlmError::Budget(format!(
                        "tool-call cap hit: {} calls in this session",
                        self.tool_calls_session
                    )));
                }
                let tool_call = call.to_tool_call();
                if let Some(tx) = events {
                    let _ = tx.try_send(AgentEvent::ToolCallStarted(tool_call.clone()));
                }
                let claim_id = if let Some(store) = &self.store {
                    Some(
                        claim_tool_call(
                            store,
                            &self.session_id,
                            Some(self.turn_index - 1),
                            &call.name,
                            &call.arguments,
                            tool_call.approved,
                        )
                        .map_err(|e| LlmError::Other(e.into()))?,
                    )
                } else {
                    None
                };
                let result: ToolResult = self.registry.dispatch(&tool_call).await;
                let status = if result.is_error {
                    ClaimStatus::Failed
                } else {
                    ClaimStatus::Succeeded
                };
                if let (Some(store), Some(claim)) = (&self.store, &claim_id) {
                    let _ = complete_tool_call(
                        store,
                        claim,
                        status,
                        result.duration_ms,
                        result.truncated,
                        result.truncated_bytes,
                        if result.is_error {
                            Some("tool_error")
                        } else {
                            None
                        },
                    );
                }
                if let Some(tx) = events {
                    let _ = tx.try_send(AgentEvent::ToolResult(result.clone()));
                }
                self.history.push(LlmMessage::Tool {
                    tool_call_id: call.id.clone(),
                    name: call.name.clone(),
                    content: result.content.clone(),
                });
                if let Some(store) = &self.store {
                    let _ = store.record_message_full(
                        &self.session_id,
                        "tool",
                        &result.content,
                        Some(&call.name),
                        Some(&call.id),
                    );
                }
                self.tool_calls_session += 1;
                tool_calls_made += 1;
            }

            // -- compact if over threshold --
            if !compacted
                && self.estimated_prompt_tokens() > self.config.budgets.compact_threshold_tokens
            {
                compacted = self.maybe_compact();
            }
        }

        Ok(TurnOutcome {
            text: final_text,
            usage: total_usage,
            steps,
            tool_calls: tool_calls_made,
            compacted,
            session_id: self.session_id.clone(),
        })
    }

    fn build_prompt_parts(&self, task: &str) -> crate::llm::prompt::PromptParts {
        let (user_proj, mem_proj) = match &self.store {
            Some(store) => store.export_memory_projections().unwrap_or_default(),
            None => (String::new(), String::new()),
        };
        // Tier 2 is built per turn (AGENTS.md may change between
        // turns); tier 1 is the cached stable block.
        let repo = build_repo_block(&self.config.project_root, &[]);
        let volatile = build_volatile_block(&user_proj, &mem_proj, &now_rfc3339(), task);
        let l0 = self
            .skill_index
            .as_ref()
            .map(|i| i.render_l0())
            .unwrap_or_default();
        let split = UsageSplit {
            system_prompt: crate::llm::prompt::estimate_tokens(&self.stable_block),
            skill_index: crate::llm::prompt::estimate_tokens(&l0),
            tool_definitions: crate::llm::prompt::estimate_tokens(
                &ToolRegistry::tool_definitions()
                    .iter()
                    .map(|d| format!("{}: {} {}", d.name, d.description, d.parameters))
                    .collect::<Vec<_>>()
                    .join("\n"),
            ),
            user: crate::llm::prompt::estimate_tokens(&volatile),
            output: 0,
            known: false,
        };
        crate::llm::prompt::PromptParts {
            stable: self.stable_block.clone(),
            repo,
            volatile,
            split,
        }
    }

    fn estimated_prompt_tokens(&self) -> u64 {
        self.history.iter().map(LlmMessage::estimated_tokens).sum()
    }

    /// Compact the session via the store (digest + omitted spans,
    /// `partial_context = true` because the digest is an extractive
    /// head-only summary). Returns true when a compaction ran.
    fn maybe_compact(&mut self) -> bool {
        let Some(store) = &self.store else {
            return false;
        };
        let keep = 10usize;
        if self.history.len() <= keep {
            return false;
        }
        let digest_lines: Vec<String> = self.history[..self.history.len() - keep]
            .iter()
            .map(|m| {
                let (role, text) = match m {
                    LlmMessage::System(t) => ("system", t.as_str()),
                    LlmMessage::User(t) => ("user", t.as_str()),
                    LlmMessage::Assistant { content, .. } => ("assistant", content.as_str()),
                    LlmMessage::Tool { content, .. } => ("tool", content.as_str()),
                };
                let head: String = text.chars().take(200).collect();
                format!("{role}: {head}")
            })
            .collect();
        let digest = format!(
            "[compacted {} messages; extractive head-only digest — partial context]\n{}",
            digest_lines.len(),
            digest_lines.join("\n")
        );
        match store.compact_session(&self.session_id, &digest, keep, true) {
            Ok(_) => {
                // Reload the kept tail from the store.
                if let Ok(messages) = store.read_session_messages(&self.session_id, None) {
                    self.history = messages
                        .into_iter()
                        .filter_map(|m| match m.role.as_str() {
                            "user" => Some(LlmMessage::User(m.content)),
                            "assistant" => Some(LlmMessage::Assistant {
                                content: m.content,
                                tool_calls: vec![],
                            }),
                            "tool" => Some(LlmMessage::Tool {
                                tool_call_id: m.tool_call_id.unwrap_or_default(),
                                name: m.tool_name.unwrap_or_default(),
                                content: m.content,
                            }),
                            _ => None,
                        })
                        .collect();
                }
                true
            }
            Err(_) => false,
        }
    }
}

/// Assistant message text as stored: the text, plus a marker line
/// naming the tool calls (so a resumed session still sees them).
fn record_assistant_text(text: &str, tool_calls: &[crate::llm::types::ToolCallRequest]) -> String {
    if tool_calls.is_empty() {
        return text.to_string();
    }
    let names: Vec<String> = tool_calls
        .iter()
        .map(|c| format!("{}({})", c.name, c.id))
        .collect();
    format!("{text}\n[tool calls: {}]", names.join(", "))
}

/// One provider call with narrow retry: initial request + at most
/// `max_retries` retries, jittered exponential backoff, for
/// retryable failures only. Every attempt is counted by the caller
/// (the mock provider's `calls_made` exposes it in tests).
pub async fn complete_with_retry<'a>(
    provider: &'a dyn LlmProvider,
    request: &'a LlmRequest,
    max_retries: u32,
    on_text: &'a mut (dyn FnMut(&str) + Send + 'a),
) -> Result<LlmResponse, LlmError> {
    let mut attempt: u32 = 0;
    loop {
        match provider.complete(request, &mut *on_text).await {
            Ok(response) => return Ok(response),
            Err(err) => match next_retry(&err, attempt, max_retries) {
                Some(delay) => {
                    tracing::warn!(
                        "llm attempt {} failed with retryable error ({err}); retrying after {delay:?}",
                        attempt + 1
                    );
                    tokio::time::sleep(delay).await;
                    attempt += 1;
                }
                None => return Err(err),
            },
        }
    }
}

/// Bounded sub-loop for the `task` tool: same provider, a child
/// registry (one level deeper), its own budget, depth-capped by the
/// caller (`TaskBudget.depth` is already resolved by `tools::task`).
///
/// The registry is set after construction ([`LoopSubagentRunner::set_registry`]):
/// the top-level registry needs the runner (its `with_subagent`
/// slot) and the runner needs the registry (to build child
/// registries) — the set-once slot breaks that cycle. A runner
/// without a registry refuses `task` calls with a clear error.
pub struct LoopSubagentRunner {
    provider: Arc<dyn LlmProvider>,
    registry: std::sync::Mutex<Option<Arc<ToolRegistry>>>,
    store: Option<Arc<Store>>,
    skill_index: Option<Arc<SkillIndex>>,
    budgets: Budgets,
    project_root: PathBuf,
}

impl LoopSubagentRunner {
    pub fn new(
        provider: Arc<dyn LlmProvider>,
        store: Option<Arc<Store>>,
        skill_index: Option<Arc<SkillIndex>>,
        budgets: Budgets,
        project_root: PathBuf,
    ) -> Self {
        Self {
            provider,
            registry: std::sync::Mutex::new(None),
            store,
            skill_index,
            budgets,
            project_root,
        }
    }

    /// Set the parent registry (called once by the wiring code after
    /// the registry is built with this runner in its subagent slot).
    pub fn set_registry(&self, registry: Arc<ToolRegistry>) {
        if let Ok(mut slot) = self.registry.lock() {
            *slot = Some(registry);
        }
    }

    fn registry(&self) -> anyhow::Result<Arc<ToolRegistry>> {
        self.registry
            .lock()
            .map_err(|_| anyhow::anyhow!("subagent runner lock poisoned"))?
            .clone()
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "subagent runner has no registry wired (set_registry was not called)"
                )
            })
    }
}

impl SubagentRunner for LoopSubagentRunner {
    fn run_task<'a>(
        &'a self,
        prompt: &'a str,
        budget: TaskBudget,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = anyhow::Result<String>> + Send + 'a>>
    {
        Box::pin(async move {
            if budget.depth as usize > self.budgets.max_task_depth as usize {
                return Err(anyhow::anyhow!(
                    "subagent depth cap reached (depth {} > max {})",
                    budget.depth,
                    self.budgets.max_task_depth
                ));
            }
            let mut budgets = self.budgets;
            budgets.max_tool_calls_per_session = budget.max_tool_calls;
            budgets.max_wall_clock = Duration::from_millis(budget.timeout_ms);
            let child_registry = Arc::new(self.registry()?.child_registry());
            let mut child = AgentLoop::new(
                self.provider.clone(),
                child_registry,
                self.store.clone(),
                self.skill_index.clone(),
                AgentConfig {
                    project_root: self.project_root.clone(),
                    budgets,
                    max_retries: 4,
                },
            );
            let outcome = child
                .run_task(prompt, None)
                .await
                .map_err(|e| anyhow::anyhow!("subagent failed: {e}"))?;
            Ok(outcome.text)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::mock::{LlmErrorKind, MockProvider, MockStep};
    use crate::llm::types::UsageSplit;
    use crate::tools::{ToolConfig, ToolRegistry};
    use serde_json::json;
    use std::sync::Arc;

    fn test_registry() -> Arc<ToolRegistry> {
        let mut dir = std::env::temp_dir();
        dir.push(format!("defter-loop-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Arc::new(ToolRegistry::new(ToolConfig {
            project_root: dir,
            ..ToolConfig::default()
        }))
    }

    fn test_request() -> LlmRequest {
        LlmRequest {
            messages: vec![LlmMessage::User("hi".into())],
            tools: vec![],
            system_split: UsageSplit::default(),
        }
    }

    #[tokio::test]
    async fn retry_succeeds_after_two_retryable_failures() {
        let provider = MockProvider::new(vec![
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::UnknownDelivery),
            MockStep::Answer {
                text: "ok".to_string(),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]);
        let resp = complete_with_retry(&provider, &test_request(), 4, &mut |_| {})
            .await
            .expect("third attempt succeeds");
        assert_eq!(resp.text, "ok");
        assert_eq!(provider.calls_made(), 3);
    }

    #[tokio::test]
    async fn retry_stops_after_four_retries() {
        let provider = MockProvider::new(vec![
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Answer {
                text: "never reached".to_string(),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]);
        let err = complete_with_retry(&provider, &test_request(), 4, &mut |_| {})
            .await
            .unwrap_err();
        assert!(err.is_retryable());
        // Initial + 4 retries = 5 calls; the 6th scripted answer is never used.
        assert_eq!(provider.calls_made(), 5);
    }

    #[tokio::test]
    async fn permanent_failure_is_not_retried() {
        let provider = MockProvider::new(vec![
            MockStep::Fail(LlmErrorKind::Permanent),
            MockStep::Answer {
                text: "never reached".to_string(),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]);
        let err = complete_with_retry(&provider, &test_request(), 4, &mut |_| {})
            .await
            .unwrap_err();
        assert!(!err.is_retryable());
        assert_eq!(provider.calls_made(), 1);
    }

    #[tokio::test]
    async fn loop_tool_call_round_trip() {
        let provider = Arc::new(MockProvider::tool_call_then_answer(
            "bash",
            json!({"command": "echo hello-loop"}),
            "the command printed hello-loop",
        ));
        let mut agent_loop = AgentLoop::new(
            provider,
            test_registry(),
            None,
            None,
            AgentConfig::default(),
        );
        let (tx, mut rx) = mpsc::channel::<AgentEvent>(64);
        let outcome = agent_loop
            .run_task("run echo hello-loop", Some(&tx))
            .await
            .expect("mock loop must complete");
        assert_eq!(outcome.text, "the command printed hello-loop");
        assert_eq!(outcome.steps, 2);
        assert_eq!(outcome.tool_calls, 1);
        assert!(outcome.usage.total() > 0);
        drop(tx);
        let mut saw_started = false;
        let mut saw_result = false;
        let mut saw_done = false;
        while let Some(ev) = rx.recv().await {
            match ev {
                AgentEvent::ToolCallStarted(c) => {
                    saw_started = true;
                    assert_eq!(c.name, "bash");
                }
                AgentEvent::ToolResult(r) => {
                    saw_result = true;
                    assert!(r.content.contains("hello-loop"));
                }
                AgentEvent::Done(u) => {
                    saw_done = true;
                    assert!(u.total() > 0);
                }
                _ => {}
            }
        }
        assert!(saw_started && saw_result && saw_done);
    }

    #[tokio::test]
    async fn loop_stops_at_tool_call_budget() {
        let provider = Arc::new(MockProvider::new(vec![
            MockStep::Answer {
                text: String::new(),
                tool_calls: vec![crate::llm::types::ToolCallRequest {
                    id: "c1".into(),
                    name: "bash".into(),
                    arguments: json!({"command": "echo x"}),
                }],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: String::new(),
                tool_calls: vec![crate::llm::types::ToolCallRequest {
                    id: "c2".into(),
                    name: "bash".into(),
                    arguments: json!({"command": "echo y"}),
                }],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: "done".into(),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]));
        let mut config = AgentConfig::default();
        config.budgets.max_tool_calls_per_session = 1;
        let mut agent_loop = AgentLoop::new(provider, test_registry(), None, None, config);
        let err = agent_loop
            .run_task("do two things", None)
            .await
            .unwrap_err();
        assert!(matches!(err, LlmError::Budget(_)), "got {err}");
    }

    #[tokio::test]
    async fn loop_stops_at_step_budget() {
        let mut steps = Vec::new();
        for i in 0..10 {
            steps.push(MockStep::Answer {
                text: String::new(),
                tool_calls: vec![crate::llm::types::ToolCallRequest {
                    id: format!("c{i}"),
                    name: "bash".into(),
                    arguments: json!({"command": "echo x"}),
                }],
                usage: Usage::default(),
            });
        }
        let provider = Arc::new(MockProvider::new(steps));
        let mut config = AgentConfig::default();
        config.budgets.max_steps_per_turn = 3;
        let mut agent_loop = AgentLoop::new(provider, test_registry(), None, None, config);
        let err = agent_loop.run_task("loop forever", None).await.unwrap_err();
        assert!(matches!(err, LlmError::Budget(_)), "got {err}");
    }

    #[tokio::test]
    async fn loop_records_token_accounting_per_turn() {
        let (store, path) = {
            let path =
                std::env::temp_dir().join(format!("defter-loop-acct-{}.db", uuid::Uuid::new_v4()));
            let store = Arc::new(Store::open(&path).expect("store opens"));
            (store, path)
        };
        let provider = Arc::new(MockProvider::answer_only("done"));
        let mut agent_loop = AgentLoop::new(
            provider,
            test_registry(),
            Some(store.clone()),
            None,
            AgentConfig::default(),
        );
        let session = agent_loop.session_id().to_string();
        let outcome = agent_loop
            .run_task("answer me", None)
            .await
            .expect("mock loop must complete");
        assert_eq!(outcome.text, "done");
        let back = crate::llm::accounting::read_turn(&store, &session, 0)
            .expect("read turn")
            .expect("turn 0 recorded");
        assert_eq!(back.prompt_tokens, 50);
        assert_eq!(back.completion_tokens, 10);
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[tokio::test]
    async fn loop_runs_task_subagent_with_depth_cap() {
        let provider = Arc::new(MockProvider::answer_only("sub done"));
        let registry = test_registry();
        let runner = LoopSubagentRunner::new(
            provider,
            None,
            None,
            Budgets::default(),
            std::env::temp_dir(),
        );
        runner.set_registry(registry);
        let budget = TaskBudget {
            max_tool_calls: 5,
            timeout_ms: 60_000,
            depth: 1,
        };
        let out = runner
            .run_task("do the sub thing", budget)
            .await
            .expect("subagent runs");
        assert_eq!(out, "sub done");
        let deep = TaskBudget {
            max_tool_calls: 5,
            timeout_ms: 60_000,
            depth: 4,
        };
        assert!(runner.run_task("too deep", deep).await.is_err());
    }

    #[tokio::test]
    async fn stable_block_cached_byte_identical_in_loop() {
        let provider = Arc::new(MockProvider::answer_only("done"));
        let agent_loop = AgentLoop::new(
            provider,
            test_registry(),
            None,
            None,
            AgentConfig::default(),
        );
        let first = agent_loop.build_prompt_parts("task one");
        let second = agent_loop.build_prompt_parts("task two");
        assert_eq!(first.stable, second.stable);
        assert_ne!(first.volatile, second.volatile);
    }
}
