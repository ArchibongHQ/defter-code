//! Review digest — Phase 2, DF-2.01.
//!
//! The fork receives a **digest, never the full transcript**: a
//! 24-message tail rendered as structured per-turn lines (user
//! excerpt, tool calls with outcomes, failures), plus the skills used
//! in the session. Anything omitted is counted, and the digest says
//! so (`partial_context = true`) — no silent truncation. The digest
//! text is also the unit the input budget is measured against
//! (chars / 4 token estimate, the same estimate the provider layer
//! uses).
//!
//! Frozen digest shape (decided at build time — this is the open
//! question the spec left to the build):
//!
//! ```text
//! LEARNING DIGEST — session <id> (review digest, not a transcript)
//! Turns reviewed: <n> (last 24 messages; <omitted> older messages
//! omitted; partial_context=<true|false>)
//! Skills used this session: <names, or none>
//! - Turn <idx|?>: user: "<excerpt, ≤200 chars>"
//!   tools: read -> succeeded; bash -> failed
//!   failures: <failure lines, or omitted when none>
//! Input estimate: <tokens> tokens (chars/4 estimate, budget <budget>)
//! ```
//!
//! Two safety properties of the builder itself:
//! * Secret-shaped content in the conversation is redacted before
//!   the fork sees it (the write path refuses secrets as well —
//!   defence in depth, not a substitute).
//! * When the digest would exceed the input budget, the oldest turns
//!   are dropped until it fits (never the newest), and
//!   `partial_context` is set — a partial-context review can never
//!   justify a keep (the evaluator refuses it).

use crate::eval::gates::secret_shape_present;
use crate::learning::LearningConfig;
use crate::store::{Store, StoreError};

/// Messages in the digest tail: the fork reviews the last 24, never
/// the full transcript.
pub const MAX_DIGEST_MESSAGES: usize = 24;

/// A user turn is quoted up to this many chars in the digest.
pub const MAX_USER_EXCERPT_CHARS: usize = 200;

/// Rough token estimate (chars / 4), the same estimate the provider
/// layer uses. An estimate only — never presented as measured.
pub fn estimate_tokens(text: &str) -> u64 {
    ((text.chars().count() / 4).max(1)) as u64
}

/// One turn in the digest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DigestTurn {
    /// Turn index when the messages carry one, else `None`.
    pub turn_index: Option<i64>,
    /// User text for the turn, excerpted + redacted.
    pub user_excerpt: String,
    /// Tool calls in the turn: (tool name, outcome).
    pub tool_calls: Vec<(String, String)>,
    /// Failure lines (tool failures + assistant error text).
    pub failures: Vec<String>,
    /// Messages this turn contributed to the digest.
    pub message_count: usize,
}

/// The review digest handed to the fork.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Digest {
    /// Owning session id.
    pub session_id: String,
    /// Turns in the digest, oldest first.
    pub turns: Vec<DigestTurn>,
    /// Skills used in the session (first-use order).
    pub skills_used: Vec<String>,
    /// Messages omitted from the digest (older than the tail, or
    /// dropped to fit the input budget).
    pub omitted_messages: usize,
    /// True when anything was omitted. A partial-context review can
    /// never justify a keep.
    pub partial_context: bool,
    /// Estimated input tokens of [`Digest::text`] (chars / 4).
    pub estimated_input_tokens: u64,
    /// The frozen-shape digest text.
    pub text: String,
}

impl Digest {
    /// Render the frozen-shape text for these turns.
    fn render(
        session_id: &str,
        turns: &[DigestTurn],
        skills_used: &[String],
        omitted_messages: usize,
        partial_context: bool,
        budget_tokens: u64,
    ) -> (String, u64) {
        let mut out = String::new();
        out.push_str(&format!(
            "LEARNING DIGEST — session {session_id} (review digest, not a transcript)\n"
        ));
        out.push_str(&format!(
            "Turns reviewed: {} (last {MAX_DIGEST_MESSAGES} messages; {omitted_messages} older messages omitted; partial_context={partial_context})\n",
            turns.len()
        ));
        if skills_used.is_empty() {
            out.push_str("Skills used this session: none\n");
        } else {
            out.push_str(&format!(
                "Skills used this session: {}\n",
                skills_used.join(", ")
            ));
        }
        for turn in turns {
            let label = turn
                .turn_index
                .map(|i| i.to_string())
                .unwrap_or_else(|| "?".to_string());
            out.push_str(&format!(
                "- Turn {label}: user: \"{}\"\n",
                turn.user_excerpt
            ));
            if turn.tool_calls.is_empty() {
                out.push_str("  tools: none\n");
            } else {
                let calls: Vec<String> = turn
                    .tool_calls
                    .iter()
                    .map(|(name, outcome)| format!("{name} -> {outcome}"))
                    .collect();
                out.push_str(&format!("  tools: {}\n", calls.join("; ")));
            }
            for failure in &turn.failures {
                out.push_str(&format!("  failure: {failure}\n"));
            }
        }
        let tokens = estimate_tokens(&out);
        out.push_str(&format!(
            "Input estimate: {tokens} tokens (chars/4 estimate, budget {budget_tokens})\n"
        ));
        // Re-estimate with the estimate line itself included.
        let tokens = estimate_tokens(&out);
        (out, tokens)
    }
}

/// Build the review digest for a session.
///
/// Reads the 24-message tail, renders the frozen shape, then drops
/// the oldest turns until the text fits `budget_tokens` (the newest
/// turn is always kept). `partial_context` is set whenever anything
/// was omitted for either reason.
pub fn build_digest(
    store: &Store,
    session_id: &str,
    cfg: &LearningConfig,
) -> Result<Digest, StoreError> {
    let budget_tokens = cfg.input_token_budget();
    let total = store.message_count(session_id)?;
    let tail = store.read_session_messages_tail(session_id, MAX_DIGEST_MESSAGES)?;
    let omitted_from_tail = (total - tail.len() as i64).max(0) as usize;
    let skills_used = store.skills_used_in_session(session_id)?;

    // Group the tail into turns: a user message starts a turn; tool
    // + assistant messages attach to the turn they follow. Messages
    // before the first user message form a turn of their own.
    let mut turns: Vec<DigestTurn> = Vec::new();
    let mut current = DigestTurn {
        turn_index: None,
        user_excerpt: String::new(),
        tool_calls: Vec::new(),
        failures: Vec::new(),
        message_count: 0,
    };
    let mut have_turn = false;
    for msg in &tail {
        match msg.role.as_str() {
            "user" => {
                if have_turn {
                    turns.push(std::mem::replace(
                        &mut current,
                        DigestTurn {
                            turn_index: None,
                            user_excerpt: String::new(),
                            tool_calls: Vec::new(),
                            failures: Vec::new(),
                            message_count: 0,
                        },
                    ));
                }
                have_turn = true;
                current.user_excerpt = excerpt(&msg.content);
                current.message_count += 1;
            }
            "tool" => {
                have_turn = true;
                let name = msg.tool_name.clone().unwrap_or_else(|| "?".to_string());
                let outcome = if msg.content.starts_with("error")
                    || msg.content.to_ascii_lowercase().contains("failed")
                {
                    "failed".to_string()
                } else {
                    "succeeded".to_string()
                };
                if outcome == "failed" {
                    current.failures.push(format!(
                        "{name}: {}",
                        excerpt(&redact_secret_shapes(&msg.content))
                    ));
                }
                current.tool_calls.push((name, outcome));
                current.message_count += 1;
            }
            _ => {
                have_turn = true;
                current.message_count += 1;
            }
        }
    }
    if have_turn {
        turns.push(current);
    }

    // Drop oldest turns until the digest fits the input budget.
    let mut omitted = omitted_from_tail;
    let mut partial_context = omitted > 0;
    loop {
        let (_, tokens) = Digest::render(
            session_id,
            &turns,
            &skills_used,
            omitted,
            partial_context,
            budget_tokens,
        );
        if tokens <= budget_tokens || turns.len() <= 1 {
            break;
        }
        let dropped = turns.remove(0);
        omitted += dropped.message_count;
        partial_context = true;
    }
    // Re-render once with the final omission counts so the header
    // numbers match the text that is actually sent.
    let (text, tokens) = Digest::render(
        session_id,
        &turns,
        &skills_used,
        omitted,
        partial_context,
        budget_tokens,
    );
    Ok(Digest {
        session_id: session_id.to_string(),
        turns,
        skills_used,
        omitted_messages: omitted,
        partial_context,
        estimated_input_tokens: tokens,
        text,
    })
}

/// Excerpt one message for the digest: secret shapes redacted, then
/// cut to [`MAX_USER_EXCERPT_CHARS`] chars with an ellipsis marker.
fn excerpt(content: &str) -> String {
    let redacted = redact_secret_shapes(content);
    let mut text: String = redacted.chars().take(MAX_USER_EXCERPT_CHARS).collect();
    if redacted.chars().count() > MAX_USER_EXCERPT_CHARS {
        text.push('…');
    }
    // Single-line the excerpt: a digest line must stay one line.
    text.replace('\n', " ")
}

/// Redact secret-shaped spans in `text`, replacing the secret value
/// with `[redacted]`. Patterns mirror the evaluator's secret-shape
/// gate (provider-key shapes, credential assignments); the function
/// reports nothing about what matched, only the redacted text.
pub fn redact_secret_shapes(text: &str) -> String {
    if !secret_shape_present(text) {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let rest: String = chars[i..].iter().collect();
        let lower = rest.to_ascii_lowercase();
        if rest.starts_with("sk-") {
            let run: usize = chars[i + 3..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric())
                .count();
            if run >= 20 {
                out.push_str("[redacted]");
                i += 3 + run;
                continue;
            }
        }
        if rest.starts_with("AKIA") {
            let run: usize = chars[i + 4..]
                .iter()
                .take_while(|c| c.is_ascii_alphanumeric())
                .count();
            if run >= 16 {
                out.push_str("[redacted]");
                i += 4 + run;
                continue;
            }
        }
        let mut matched_assignment = false;
        for needle in ["password =", "password:", "token =", "token:"] {
            if lower.starts_with(needle) {
                // Skip the whitespace after the needle, then an
                // opening quote, then the value itself (up to
                // whitespace or a closing quote).
                let mut j = i + needle.len();
                while j < chars.len() && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < chars.len() && (chars[j] == '"' || chars[j] == '\'') {
                    j += 1;
                }
                let value_len: usize = chars[j..]
                    .iter()
                    .take_while(|c| !c.is_whitespace() && **c != '"' && **c != '\'')
                    .count();
                out.push_str(needle);
                out.push_str(" [redacted]");
                i = j + value_len;
                if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                    i += 1;
                }
                matched_assignment = true;
                break;
            }
        }
        if matched_assignment {
            continue;
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;

    fn test_store() -> Store {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Store::open(dir.join("test.db")).unwrap()
    }

    fn user_turns(store: &Store, session: &str, n: i64) {
        for i in 0..n {
            store
                .record_message(session, "user", &format!("turn {i} about the build"))
                .unwrap();
        }
    }

    #[test]
    fn digest_is_a_tail_not_a_transcript() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-digest-1";
        user_turns(&store, session, 30);
        let digest = build_digest(&store, session, &cfg).unwrap();
        assert_eq!(digest.turns.len(), 24, "tail is 24 turns");
        assert_eq!(digest.omitted_messages, 6, "6 older messages omitted");
        assert!(digest.partial_context, "omission is flagged");
        assert!(
            digest.text.contains("partial_context=true"),
            "header says so: {}",
            digest.text.lines().nth(1).unwrap_or("")
        );
        assert!(
            digest.text.contains("review digest, not a transcript"),
            "shape header present"
        );
        assert!(
            digest.estimated_input_tokens <= cfg.input_token_budget(),
            "digest fits the budget"
        );
    }

    #[test]
    fn digest_with_no_omission_is_not_partial() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-digest-2";
        user_turns(&store, session, 3);
        let digest = build_digest(&store, session, &cfg).unwrap();
        assert_eq!(digest.omitted_messages, 0);
        assert!(!digest.partial_context);
        assert!(digest.text.contains("partial_context=false"));
    }

    #[test]
    fn digest_redacts_secret_shaped_content() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-digest-3";
        store
            .record_message(
                session,
                "user",
                "my key is sk-abcdefghij0123456789 and password = hunter2 please help",
            )
            .unwrap();
        let digest = build_digest(&store, session, &cfg).unwrap();
        assert!(
            !digest.text.contains("sk-abcdefghij0123456789"),
            "key material must not reach the fork: {}",
            digest.text
        );
        assert!(
            !digest.text.contains("hunter2"),
            "password value must not reach the fork: {}",
            digest.text
        );
        assert!(digest.text.contains("[redacted]"));
    }

    #[test]
    fn tiny_budget_drops_oldest_turns_and_flags_partial() {
        let store = test_store();
        let cfg = LearningConfig {
            max_context_tokens: 200,
            input_budget_fraction: 0.5,
            ..LearningConfig::default()
        };
        // Budget is 100 tokens: a 5-turn digest (~14 tokens/turn
        // plus a ~65-token header) cannot fit whole, so old turns
        // drop.
        assert_eq!(cfg.input_token_budget(), 100);
        let session = "sess-digest-4";
        user_turns(&store, session, 5);
        let digest = build_digest(&store, session, &cfg).unwrap();
        assert!(digest.partial_context, "over-budget digest is partial");
        assert!(digest.omitted_messages > 0, "turns were dropped");
        assert!(
            digest.estimated_input_tokens <= 100,
            "final digest fits the budget: {}",
            digest.estimated_input_tokens
        );
        // The newest turn survives.
        assert!(
            digest.text.contains("turn 4 about the build"),
            "newest turn kept: {}",
            digest.text
        );
    }
}
