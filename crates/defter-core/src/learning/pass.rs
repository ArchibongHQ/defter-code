//! The learning pass itself — Phase 2, DF-2.01.
//!
//! One background pass: after the answer, a Tokio-task fork reviews
//! the session digest and proposes writes. The shape, in order:
//!
//! 1. **Pre-flight.** Cron sessions skip the review entirely; a
//!    disabled fork or an unverified seed abandons the pass before
//!    any provider call. (Guard 1: the loop optimises only toward
//!    the approved seed — the caller verifies the seed and passes
//!    the result in; the pass never proceeds on an unverified one.)
//! 2. **Digest.** The fork receives the review digest (24-message
//!    tail, structured, redacted), never the full transcript.
//! 3. **Fork loop.** At most `max_iterations` provider steps. Each
//!    step's tool calls are checked against the whitelist *before*
//!    dispatch: a denied call is counted, recorded, and fed back as
//!    a denial message. The request estimate is checked against the
//!    input budget before every call; over budget, the loop stops
//!    and the pass is flagged `partial_context`.
//! 4. **Dispose.** The fork's final answer must parse as the frozen
//!    proposal shape; malformed output abandons the pass. Proposals
//!    are disposed in ladder order through the scored write path.
//! 5. **Record.** The pass row, the ledger summary, and the
//!    convergence tracker's decision (3 consecutive noise-discards
//!    or oscillation stops requeueing — the caller decides the
//!    requeue from the returned decision).
//!
//! The pass never runs mid-answer: the caller invokes it after the
//! answer is delivered (the CLI runs it as its own command; the
//! agent loop hands the finished turn to it).

use std::path::PathBuf;
use std::sync::Arc;

use thiserror::Error;

use crate::eval::convergence::{ConvergenceDecision, ConvergenceTracker};
use crate::learning::LearningConfig;
use crate::learning::digest::build_digest;
use crate::learning::gate::WriteGate;
use crate::learning::proposal::parse_proposals;
use crate::learning::trigger::Trigger;
use crate::learning::whitelist::{allowed_tool_definitions, is_allowed};
use crate::learning::write_path::dispose_proposals;
use crate::llm::{LlmMessage, LlmProvider, LlmRequest, UsageSplit};
use crate::skills::SkillError;
use crate::store::{Store, StoreError};
use crate::tools::ToolRegistry;

/// The fork's system prompt (own wording). It states the whitelist,
/// the frozen proposal shape, and the do-NOT-capture rules. The
/// model is never offered a tool outside the whitelist, and the
/// loop refuses one anyway.
pub const FORK_SYSTEM_PROMPT: &str = "You review a digest of a recent coding session and propose small, durable improvements. \
You may only call the `skill` tool (read a skill) and the `session_search` tool (search past sessions). \
Never call any other tool. When done, reply with ONLY a JSON object of this shape: \
{\"writes\": [{\"kind\": \"patch_skill\", \"name\": \"<skill>\", \"append_body\": \"<text>\", \"revision_note\": \"<one line>\"}, \
{\"kind\": \"create_skill\", \"name\": \"<skill>\", \"category\": \"general\", \"description\": \"<one sentence>\", \"body\": \"<text>\"}, \
{\"kind\": \"add_memory\", \"scope\": \"user\" | \"box\", \"text\": \"<one line>\"}, \
{\"kind\": \"append_support_file\", \"skill\": \"<skill>\", \"file\": \"references/<file>\", \"content\": \"<text>\"}]}. \
Rules: never include secrets, credentials, paths specific to one session, or transient errors; \
keep skill bodies within their caps; propose a patch only for a skill the session used or you loaded; \
when nothing was learned, reply with {\"writes\": []}.";

/// Whether the pass completed or was abandoned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassStatus {
    /// The fork ran and its proposals were disposed.
    Completed,
    /// The pass stopped early (pre-flight refusal, provider error,
    /// malformed proposals, budget overrun). Nothing was written.
    Abandoned,
}

/// What one pass did.
#[derive(Debug)]
pub struct PassOutcome {
    /// Learning-pass row id (empty when the pass never started a row).
    pub pass_id: String,
    /// What triggered the pass.
    pub trigger: Trigger,
    /// Completed or abandoned.
    pub status: PassStatus,
    /// Provider steps used (≤ the iteration cap).
    pub iterations: u32,
    /// Input tokens used (largest provider-reported prompt total, or
    /// the estimate when the provider reported none).
    pub input_tokens: u64,
    /// Writes that landed.
    pub writes: usize,
    /// Writes refused (blocklist, evaluator discard, off-ladder,
    /// dry run) plus denied tool calls.
    pub denials: usize,
    /// True when the digest or the fork input was partial.
    pub partial_context: bool,
    /// The convergence tracker's decision after this pass's scored
    /// variants.
    pub convergence: ConvergenceDecision,
    /// Why, in one line.
    pub reason: String,
}

/// Everything the pass needs that is not the store or the config.
pub struct PassDeps {
    /// Provider for the fork (real provider, or the mock in tests).
    pub provider: Arc<dyn LlmProvider>,
    /// Tool registry the fork dispatches whitelisted calls through.
    pub registry: Arc<ToolRegistry>,
    /// Evaluator gate for skill patches.
    pub gate: WriteGate,
    /// Skill library on disk.
    pub skills_dir: PathBuf,
    /// The caller verified the approved seed before invoking the
    /// pass. `false` abandons the pass (Guard 1).
    pub seed_verified: bool,
    /// Score and report only; nothing is written.
    pub dry_run: bool,
}

/// Pass failures (distinct from an abandoned pass: an abandonment is
/// a recorded outcome, an error means the pass machinery itself
/// broke).
#[derive(Debug, Error)]
pub enum LearningError {
    /// Store failure.
    #[error("store error: {0}")]
    Store(#[from] StoreError),
    /// Skill-library failure.
    #[error("skill error: {0}")]
    Skill(#[from] SkillError),
    /// The provider call failed even after its retry.
    #[error("provider error: {0}")]
    Provider(String),
}

/// Run one learning pass for a session.
///
/// The caller invokes this **after the answer** (never mid-answer).
/// Returns the outcome; an abandoned pass is an outcome, not an
/// error.
pub async fn run_pass(
    store: &Store,
    session_id: &str,
    trigger: Trigger,
    cfg: &LearningConfig,
    deps: PassDeps,
) -> Result<PassOutcome, LearningError> {
    let mut tracker = ConvergenceTracker::new(3);
    // -- Pre-flight ------------------------------------------------
    let session = store.get_session(session_id)?;
    if session.kind == "cron" {
        let reason = "cron sessions skip the review entirely".to_string();
        record_pass_ledger(
            store,
            session_id,
            "",
            &trigger,
            PassStatus::Abandoned,
            &reason,
        );
        return Ok(abandoned_outcome(trigger, reason));
    }
    if !cfg.fork_enabled {
        let reason = "the learning fork is disabled in config".to_string();
        record_pass_ledger(
            store,
            session_id,
            "",
            &trigger,
            PassStatus::Abandoned,
            &reason,
        );
        return Ok(abandoned_outcome(trigger, reason));
    }
    if !deps.seed_verified {
        let reason =
            "the approved seed is not verified — the loop must not proceed on an unverified seed"
                .to_string();
        record_pass_ledger(
            store,
            session_id,
            "",
            &trigger,
            PassStatus::Abandoned,
            &reason,
        );
        return Ok(abandoned_outcome(trigger, reason));
    }

    let pass_id = store.start_learning_pass(session_id, trigger.as_str())?;
    let budget = cfg.input_token_budget();
    let digest = build_digest(store, session_id, cfg)?;
    let mut partial_context = digest.partial_context;
    let mut iterations: u32 = 0;
    let mut input_tokens: u64 = digest.estimated_input_tokens;
    let mut denials: usize = 0;
    let mut loaded: Vec<String> = store.skills_used_in_session(session_id)?;
    // The convergence decision is the last non-Continue decision the
    // tracker reported while observing this pass's scored variants
    // (the tracker only reports a stop at observe time).
    let mut convergence = ConvergenceDecision::Continue;

    // -- Fork loop --------------------------------------------------
    let mut messages = vec![
        LlmMessage::System(FORK_SYSTEM_PROMPT.to_string()),
        LlmMessage::User(digest.text.clone()),
    ];
    let tools = allowed_tool_definitions();
    let mut final_text: Option<String> = None;
    let mut abandoned: Option<String> = None;
    while iterations < cfg.max_iterations {
        let estimate: u64 = messages.iter().map(|m| m.estimated_tokens()).sum();
        input_tokens = input_tokens.max(estimate);
        if estimate > budget {
            partial_context = true;
            abandoned = Some(format!(
                "fork input estimate {estimate} tokens exceeds the budget {budget} — stopped before the call"
            ));
            break;
        }
        let request = LlmRequest {
            messages: messages.clone(),
            tools: tools.clone(),
            system_split: UsageSplit::default(),
        };
        // One retry for a retryable provider error, then abandon.
        let mut response = None;
        let mut provider_error: Option<String> = None;
        for attempt in 0..2 {
            match deps.provider.complete(&request, &mut |_| {}).await {
                Ok(resp) => {
                    response = Some(resp);
                    break;
                }
                Err(e) => {
                    if e.is_retryable() && attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        continue;
                    }
                    provider_error = Some(e.to_string());
                    break;
                }
            }
        }
        iterations += 1;
        let response = match response {
            Some(resp) => resp,
            None => {
                abandoned = Some(format!(
                    "provider error: {}",
                    provider_error.unwrap_or_else(|| "unknown".to_string())
                ));
                break;
            }
        };
        input_tokens = input_tokens.max(response.usage.prompt_tokens);
        if response.tool_calls.is_empty() {
            final_text = Some(response.text);
            break;
        }
        let mut tool_messages: Vec<LlmMessage> = Vec::new();
        for call in &response.tool_calls {
            if !is_allowed(&call.name) {
                denials += 1;
                tool_messages.push(LlmMessage::Tool {
                    tool_call_id: call.id.clone(),
                    name: call.name.clone(),
                    content: format!(
                        "denied: tool `{}` is outside the learning-pass whitelist (memory+skills tools only)",
                        call.name
                    ),
                });
                continue;
            }
            if call.name == "skill"
                && let Some(name) = call.arguments.get("name").and_then(|v| v.as_str())
                && !loaded.contains(&name.to_string())
            {
                loaded.push(name.to_string());
            }
            let result = deps.registry.dispatch(&call.to_tool_call()).await;
            let content = if result.is_error {
                format!("error: {}", result.content)
            } else {
                result.content
            };
            tool_messages.push(LlmMessage::Tool {
                tool_call_id: call.id.clone(),
                name: call.name.clone(),
                content,
            });
        }
        messages.push(LlmMessage::Assistant {
            content: response.text,
            tool_calls: response.tool_calls.clone(),
        });
        messages.extend(tool_messages);
    }
    if final_text.is_none() && abandoned.is_none() {
        abandoned = Some(format!(
            "iteration cap reached ({} steps) without a final answer",
            cfg.max_iterations
        ));
    }

    // -- Dispose -----------------------------------------------------
    let (status, writes, reason) = if let Some(reason) = abandoned {
        (PassStatus::Abandoned, 0, reason)
    } else {
        let text = final_text.unwrap_or_default();
        match parse_proposals(&text) {
            Err(e) => (
                PassStatus::Abandoned,
                0,
                format!("malformed proposal output: {e}"),
            ),
            Ok(proposals) => {
                let outcome = dispose_proposals(
                    store,
                    session_id,
                    &pass_id,
                    &deps.skills_dir,
                    &deps.gate,
                    &proposals,
                    &loaded,
                    partial_context,
                    deps.dry_run,
                )?;
                for scored in &outcome.scored_hashes {
                    convergence = tracker.observe(&scored.body_hash, scored.kept, scored.noise);
                    if !matches!(convergence, ConvergenceDecision::Continue) {
                        // The tracker says stop; the rest of this
                        // pass's proposals were already disposed, so
                        // the decision governs requeueing, not this
                        // pass.
                        break;
                    }
                }
                let writes = outcome.applied_count();
                let denied = outcome.denied_count();
                denials += denied;
                let convergence_note = match &convergence {
                    ConvergenceDecision::Continue => String::new(),
                    ConvergenceDecision::StopNoise { count } => {
                        format!(" — convergence stop: {count} consecutive noise-discards")
                    }
                    ConvergenceDecision::StopOscillation => {
                        " — convergence stop: oscillation".to_string()
                    }
                };
                (
                    PassStatus::Completed,
                    writes,
                    format!(
                        "{writes} write(s) applied, {denied} denied, {iterations} iteration(s){convergence_note}"
                    ),
                )
            }
        }
    };

    store.finish_learning_pass(
        &pass_id,
        match status {
            PassStatus::Completed => "completed",
            PassStatus::Abandoned => "abandoned",
        },
        i64::from(iterations),
        input_tokens as i64,
        i64::try_from(writes).unwrap_or(0),
        i64::try_from(denials).unwrap_or(0),
        partial_context,
    )?;
    record_pass_ledger(store, session_id, &pass_id, &trigger, status, &reason);
    Ok(PassOutcome {
        pass_id,
        trigger,
        status,
        iterations,
        input_tokens,
        writes,
        denials,
        partial_context,
        convergence,
        reason,
    })
}

fn abandoned_outcome(trigger: Trigger, reason: String) -> PassOutcome {
    PassOutcome {
        pass_id: String::new(),
        trigger,
        status: PassStatus::Abandoned,
        iterations: 0,
        input_tokens: 0,
        writes: 0,
        denials: 0,
        partial_context: false,
        convergence: ConvergenceDecision::Continue,
        reason,
    }
}

fn record_pass_ledger(
    store: &Store,
    session_id: &str,
    pass_id: &str,
    trigger: &Trigger,
    status: PassStatus,
    reason: &str,
) {
    let status = match status {
        PassStatus::Completed => "completed",
        PassStatus::Abandoned => "abandoned",
    };
    let detail = format!(
        "{{\"pass_id\":\"{pass_id}\",\"trigger\":\"{}\",\"status\":\"{status}\",\"reason\":\"{}\"}}",
        trigger.as_str(),
        reason.replace('\\', "\\\\").replace('"', "\\\"")
    );
    if let Err(e) = store.record_ledger(Some(session_id), "learning_pass", &detail) {
        eprintln!("warning: learning_pass ledger record failed ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::set::{EvalExample, EvalSet};
    use crate::eval::version::EvaluatorVersion;
    use crate::learning::gate::WriteGate;
    use crate::llm::mock::{MockProvider, MockStep};
    use crate::llm::types::{ToolCallRequest, Usage};
    use crate::tools::{ToolConfig, ToolRegistry};
    use serde_json::json;
    use std::path::Path;

    fn test_store() -> Store {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Store::open(dir.join("test.db")).unwrap()
    }

    fn example(id: &str, split: &str) -> EvalExample {
        EvalExample {
            id: id.to_string(),
            split: split.to_string(),
            task: "Do the thing.".to_string(),
            expected_outcome: "Done.".to_string(),
            deterministic_check: "Check (exit 0).".to_string(),
            checkable: true,
            check: None,
        }
    }

    fn sets() -> Vec<EvalSet> {
        vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example("test-first-01", "train"),
                example("test-first-02", "val"),
                example("test-first-03", "holdout"),
            ],
        }]
    }

    fn gate() -> WriteGate {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        WriteGate::new(
            EvaluatorVersion::v1_0_0("canonical-test-sets"),
            sets(),
            Some(true),
            dir,
        )
    }

    /// Temp skills dir with the baseline skill (missing Verification,
    /// 7/8) so an improving patch can keep.
    fn skills_dir_with_baseline() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        let skill_dir = dir.join("general").join("test-first-change");
        std::fs::create_dir_all(&skill_dir).unwrap();
        let text = "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n";
        std::fs::write(skill_dir.join("AGENT.md"), text).unwrap();
        dir
    }

    fn registry(skills_dir: &Path) -> Arc<ToolRegistry> {
        let reg = ToolRegistry::new(ToolConfig {
            project_root: skills_dir.to_path_buf(),
            ..ToolConfig::default()
        });
        Arc::new(reg)
    }

    fn deps(provider: Arc<dyn LlmProvider>, skills_dir: &Path) -> PassDeps {
        PassDeps {
            provider,
            registry: registry(skills_dir),
            gate: gate(),
            skills_dir: skills_dir.to_path_buf(),
            seed_verified: true,
            dry_run: false,
        }
    }

    fn session_with_turns(store: &Store, session: &str, n: i64) {
        for i in 0..n {
            store
                .record_message(session, "user", &format!("turn {i} about the build"))
                .unwrap();
        }
    }

    /// Insert the skill row `record_skill_usage` needs (the
    /// `skill_usage` table references `skills(name)`).
    fn insert_skill_row(store: &Store, name: &str, file_path: &str) {
        let conn = store.test_conn();
        conn.execute(
            "INSERT INTO skills (name, category, description, version, origin, status, body, file_path, source, created_at, updated_at) \
             VALUES (?1, 'general', 'Write the failing test before the change.', '1.0.0', 'user', 'trusted', 'Body.', ?2, 'user', ?3, ?3)",
            rusqlite::params![name, file_path, crate::store::now_rfc3339()],
        )
        .unwrap();
    }

    #[tokio::test]
    async fn pass_writes_an_improving_patch_end_to_end() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-pass-1";
        session_with_turns(&store, session, 10);
        // The session used the skill: it is on the ladder.
        insert_skill_row(
            &store,
            "test-first-change",
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md")
                .to_str()
                .unwrap(),
        );
        store
            .record_skill_usage("test-first-change", session, Some(0))
            .unwrap();
        let proposal = r#"{"writes": [{"kind": "patch_skill", "name": "test-first-change",
            "append_body": "\n## Verification\n\nRun the new test before and after.\n",
            "revision_note": "adds the missing verification section"}]}"#;
        let provider = Arc::new(MockProvider::answer_only(proposal));
        let outcome = run_pass(
            &store,
            session,
            Trigger::MemoryReview,
            &LearningConfig::default(),
            deps(provider, &skills_dir),
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Completed, "{}", outcome.reason);
        assert_eq!(outcome.writes, 1, "{}", outcome.reason);
        let after = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        assert!(after.contains("## Verification"), "patch landed");
    }

    #[tokio::test]
    async fn pass_denies_a_forbidden_tool_and_continues() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-pass-2";
        session_with_turns(&store, session, 10);
        let provider = Arc::new(MockProvider::new(vec![
            MockStep::Answer {
                text: String::new(),
                tool_calls: vec![ToolCallRequest {
                    id: "call_1".to_string(),
                    name: "write".to_string(),
                    arguments: json!({"path": "x", "content": "y"}),
                }],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: "{\"writes\": []}".to_string(),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]));
        let outcome = run_pass(
            &store,
            session,
            Trigger::MemoryReview,
            &LearningConfig::default(),
            deps(provider, &skills_dir),
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Completed, "{}", outcome.reason);
        assert_eq!(outcome.writes, 0);
        assert_eq!(outcome.denials, 1, "the denied `write` call is counted");
    }

    #[tokio::test]
    async fn pass_stops_at_the_iteration_cap() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-pass-3";
        session_with_turns(&store, session, 10);
        // The mock keeps calling a whitelisted tool forever; the
        // fork must stop at 16 steps without a final answer.
        let steps: Vec<MockStep> = (0..30)
            .map(|_| MockStep::Answer {
                text: String::new(),
                tool_calls: vec![ToolCallRequest {
                    id: "call_1".to_string(),
                    name: "session_search".to_string(),
                    arguments: json!({"query": "build"}),
                }],
                usage: Usage::default(),
            })
            .collect();
        let provider = Arc::new(MockProvider::new(steps));
        let outcome = run_pass(
            &store,
            session,
            Trigger::SkillReview,
            &LearningConfig::default(),
            deps(provider, &skills_dir),
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Abandoned, "{}", outcome.reason);
        assert_eq!(outcome.iterations, 16, "iteration cap binds");
        assert!(
            outcome.reason.contains("iteration cap"),
            "{}",
            outcome.reason
        );
    }

    #[tokio::test]
    async fn malformed_proposals_abandon_the_pass() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-pass-4";
        session_with_turns(&store, session, 10);
        let provider = Arc::new(MockProvider::answer_only(
            "I learned that tests are good, no JSON here.",
        ));
        let outcome = run_pass(
            &store,
            session,
            Trigger::MemoryReview,
            &LearningConfig::default(),
            deps(provider, &skills_dir),
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Abandoned);
        assert_eq!(outcome.writes, 0);
        assert!(outcome.reason.contains("malformed"), "{}", outcome.reason);
    }

    #[tokio::test]
    async fn cron_sessions_skip_the_review() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        // A cron-kind session: create it as cron via the store's
        // session creation (kind is a create_session argument).
        let session = store.create_session("cron", "nightly", "").unwrap();
        session_with_turns(&store, &session, 10);
        let provider = Arc::new(MockProvider::answer_only("{\"writes\": []}"));
        let outcome = run_pass(
            &store,
            &session,
            Trigger::MemoryReview,
            &LearningConfig::default(),
            deps(provider.clone(), &skills_dir),
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Abandoned);
        assert!(outcome.reason.contains("cron"), "{}", outcome.reason);
        assert_eq!(provider.calls_made(), 0, "no provider call for cron");
    }

    #[tokio::test]
    async fn unverified_seed_abandons_before_any_provider_call() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-pass-6";
        session_with_turns(&store, session, 10);
        let provider = Arc::new(MockProvider::answer_only("{\"writes\": []}"));
        let mut d = deps(provider.clone(), &skills_dir);
        d.seed_verified = false;
        let outcome = run_pass(
            &store,
            session,
            Trigger::Manual,
            &LearningConfig::default(),
            d,
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, PassStatus::Abandoned);
        assert!(outcome.reason.contains("seed"), "{}", outcome.reason);
        assert_eq!(
            provider.calls_made(),
            0,
            "no provider call on unverified seed"
        );
    }
}
