//! Learning-pass triggers — Phase 2, DF-2.01.
//!
//! When a review is due, and which kind. Counters derive from the
//! store (no separate counters table): `learning_passes` rows plus
//! `messages` / `tool_calls`.
//!
//! * **Memory review** — due every N user turns: when
//!   `user_turns / N` exceeds the completed memory-review passes for
//!   the session. At 10 turns the first review is due; at 19 it is
//!   not due again; at 20 the second one is.
//! * **Skill review** — due when any single turn since the last
//!   completed skill-review pass used at least N tool calls.
//! * **Recovered failure** — due when a failed tool call happened
//!   since the last completed recovered-failure pass (only when the
//!   config enables it).
//! * **Manual** — always due (an operator asked for a pass now).
//!
//! A review runs **after the answer only**: the trigger check reads
//! the finished turn's rows, and the pass itself never runs
//! mid-answer. Cron sessions never trigger a review at all — the
//! pass refuses them outright (see `pass.rs`).

use crate::learning::LearningConfig;
use crate::store::{Store, StoreError};

/// What triggered a learning pass. The strings match the
/// `learning_passes.trigger` CHECK constraint exactly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trigger {
    /// Memory review (every N user turns).
    MemoryReview,
    /// Skill review (a turn used many tool iterations).
    SkillReview,
    /// Recovered-failure review.
    RecoveredFailure,
    /// Operator-invoked pass.
    Manual,
}

impl Trigger {
    /// The database value for this trigger.
    pub fn as_str(self) -> &'static str {
        match self {
            Trigger::MemoryReview => "memory_review",
            Trigger::SkillReview => "skill_review",
            Trigger::RecoveredFailure => "recovered_failure",
            Trigger::Manual => "manual",
        }
    }

    /// Parse a trigger from its database / CLI string.
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "memory_review" => Some(Trigger::MemoryReview),
            "skill_review" => Some(Trigger::SkillReview),
            "recovered_failure" => Some(Trigger::RecoveredFailure),
            "manual" => Some(Trigger::Manual),
            _ => None,
        }
    }
}

/// Whether one trigger kind is due, with the reason in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerAssessment {
    /// The trigger kind assessed.
    pub trigger: Trigger,
    /// True when a review of this kind is due now.
    pub due: bool,
    /// Why (counts included, so the decision is auditable).
    pub reason: String,
}

/// Memory review: due when `user_turns / cadence` exceeds the
/// completed memory-review passes for the session.
pub fn memory_review_due(
    store: &Store,
    session_id: &str,
    cfg: &LearningConfig,
) -> Result<TriggerAssessment, StoreError> {
    let turns = store.user_message_count(session_id)?;
    let completed =
        store.learning_pass_count(session_id, Trigger::MemoryReview.as_str(), "completed")?;
    let cadence = cfg.memory_every_n_turns.max(1) as i64;
    let due = turns >= cadence && turns / cadence > completed;
    Ok(TriggerAssessment {
        trigger: Trigger::MemoryReview,
        due,
        reason: if due {
            format!(
                "{turns} user turns, cadence {cadence}, {completed} completed memory reviews — review due"
            )
        } else {
            format!(
                "{turns} user turns, cadence {cadence}, {completed} completed memory reviews — no review due"
            )
        },
    })
}

/// Skill review: due when any single turn since the last completed
/// skill-review pass used at least `skill_min_iterations` tool calls.
pub fn skill_review_due(
    store: &Store,
    session_id: &str,
    cfg: &LearningConfig,
) -> Result<TriggerAssessment, StoreError> {
    let since = store.last_learning_pass_completed_at(session_id, Trigger::SkillReview.as_str())?;
    let max_calls = store.max_tool_calls_in_turn_since(session_id, since.as_deref())?;
    let threshold = cfg.skill_min_iterations as i64;
    let due = max_calls >= threshold;
    Ok(TriggerAssessment {
        trigger: Trigger::SkillReview,
        due,
        reason: if due {
            format!("a turn used {max_calls} tool calls (threshold {threshold}) — skill review due")
        } else {
            format!(
                "heaviest turn used {max_calls} tool calls (threshold {threshold}) — no skill review due"
            )
        },
    })
}

/// Recovered-failure review: due when a failed tool call happened
/// since the last completed pass of this kind (and the config
/// enables it).
pub fn recovered_failure_due(
    store: &Store,
    session_id: &str,
    cfg: &LearningConfig,
) -> Result<TriggerAssessment, StoreError> {
    if !cfg.recovered_failure_review {
        return Ok(TriggerAssessment {
            trigger: Trigger::RecoveredFailure,
            due: false,
            reason: "recovered-failure review is disabled in config".to_string(),
        });
    }
    let since =
        store.last_learning_pass_completed_at(session_id, Trigger::RecoveredFailure.as_str())?;
    let failed = store.failed_tool_calls_since(session_id, since.as_deref())?;
    Ok(TriggerAssessment {
        trigger: Trigger::RecoveredFailure,
        due: failed > 0,
        reason: if failed > 0 {
            format!(
                "{failed} failed tool call(s) since the last recovered-failure review — review due"
            )
        } else {
            "no failed tool calls since the last recovered-failure review".to_string()
        },
    })
}

/// Assess every trigger kind for a session, in review order (memory
/// first, then skill, then recovered failure).
pub fn assess_all(
    store: &Store,
    session_id: &str,
    cfg: &LearningConfig,
) -> Result<Vec<TriggerAssessment>, StoreError> {
    Ok(vec![
        memory_review_due(store, session_id, cfg)?,
        skill_review_due(store, session_id, cfg)?,
        recovered_failure_due(store, session_id, cfg)?,
    ])
}

/// Skills used in a session, in first-use order — the "loaded skill"
/// rung of the write ladder (see `write_path.rs`).
pub fn skills_used(store: &Store, session_id: &str) -> Result<Vec<String>, StoreError> {
    store.skills_used_in_session(session_id)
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
                .record_message(session, "user", &format!("turn {i}"))
                .unwrap();
        }
    }

    fn tool_calls(store: &Store, session: &str, turn: i64, n: i64) {
        // Tool calls are recorded directly: the store has no
        // record_tool_call helper, so tests write the rows the
        // trigger reads (same shape the agent loop writes).
        let conn = store.test_conn();
        for i in 0..n {
            conn.execute(
                "INSERT INTO tool_calls (id, session_id, turn_index, tool, arguments_hash, status, created_at) \
                 VALUES (?1, ?2, ?3, 'read', 'hash', 'succeeded', ?4)",
                rusqlite::params![
                    format!("call-{turn}-{i}-{}", uuid::Uuid::new_v4()),
                    session,
                    turn,
                    crate::store::now_rfc3339(),
                ],
            )
            .unwrap();
        }
    }

    #[test]
    fn memory_review_fires_at_cadence_not_before() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-mem-1";
        user_turns(&store, session, 9);
        assert!(!memory_review_due(&store, session, &cfg).unwrap().due);
        user_turns(&store, session, 1);
        let a = memory_review_due(&store, session, &cfg).unwrap();
        assert!(a.due, "10 turns must trigger a memory review: {}", a.reason);
    }

    #[test]
    fn memory_review_fires_again_only_at_the_next_multiple() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-mem-2";
        user_turns(&store, session, 10);
        assert!(memory_review_due(&store, session, &cfg).unwrap().due);
        // One completed pass at 10 turns: 11–19 turns are not due.
        let pass = store
            .start_learning_pass(session, Trigger::MemoryReview.as_str())
            .unwrap();
        store
            .finish_learning_pass(&pass, "completed", 1, 100, 0, 0, false)
            .unwrap();
        user_turns(&store, session, 9);
        assert!(!memory_review_due(&store, session, &cfg).unwrap().due);
        user_turns(&store, session, 1);
        assert!(
            memory_review_due(&store, session, &cfg).unwrap().due,
            "20 turns with 1 completed pass must trigger again"
        );
    }

    #[test]
    fn skill_review_fires_at_ten_iterations_in_one_turn() {
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-skill-1";
        // tool_calls references sessions(id): the session must exist.
        store.record_message(session, "user", "hi").unwrap();
        tool_calls(&store, session, 0, 9);
        assert!(!skill_review_due(&store, session, &cfg).unwrap().due);
        tool_calls(&store, session, 0, 1);
        let a = skill_review_due(&store, session, &cfg).unwrap();
        assert!(a.due, "10 calls in one turn must trigger: {}", a.reason);
    }

    #[test]
    fn skill_review_counts_per_turn_not_per_session() {
        // 9 calls in each of two turns is 18 total but no turn hit 10.
        let store = test_store();
        let cfg = LearningConfig::default();
        let session = "sess-skill-2";
        store.record_message(session, "user", "hi").unwrap();
        tool_calls(&store, session, 0, 9);
        tool_calls(&store, session, 1, 9);
        assert!(!skill_review_due(&store, session, &cfg).unwrap().due);
    }

    #[test]
    fn trigger_names_match_the_database_check_constraint() {
        assert_eq!(Trigger::MemoryReview.as_str(), "memory_review");
        assert_eq!(Trigger::SkillReview.as_str(), "skill_review");
        assert_eq!(Trigger::RecoveredFailure.as_str(), "recovered_failure");
        assert_eq!(Trigger::Manual.as_str(), "manual");
        assert_eq!(Trigger::parse("manual"), Some(Trigger::Manual));
        assert_eq!(Trigger::parse("bogus"), None);
    }
}
