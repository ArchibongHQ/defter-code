//! Token accounting — Phase 1 slice 1.1 (plan §2.6).
//!
//! Every response's `usage` (prompt/completion, cached/uncached,
//! reasoning) is recorded per turn in the store's `turns` table,
//! split by system prompt / skill index / tool definitions / user /
//! output. The split is an estimate (chars / 4) in v1 —
//! `usage_split_known` is 0 and the estimate is labelled as such —
//! because no provider reports a per-part breakdown. The *totals*
//! are always the provider-reported numbers, never estimates.
//!
//! Spend caps (per session / per day) are enforced by the harness
//! from these recorded totals, never by asking the model to be frugal.

use rusqlite::params;

use crate::llm::types::{TurnAccounting, Usage, UsageSplit, helpers};
use crate::store::{Store, StoreError, now_rfc3339};

/// Record one turn's usage in the `turns` table. `turn_index` is
/// 0-based within the session. Idempotent per (session, turn_index):
/// re-recording the same turn replaces the row (a retried step must
/// not double-count).
pub fn record_turn(
    store: &Store,
    session_id: &str,
    turn_index: i64,
    model: &str,
    usage: Usage,
    split: UsageSplit,
) -> Result<(), StoreError> {
    // Split the reported prompt total across parts by estimate.
    let split = helpers::split_prompt_tokens(usage.prompt_tokens, split);
    let accounting = TurnAccounting {
        prompt_tokens: usage.prompt_tokens,
        completion_tokens: usage.completion_tokens,
        cached_tokens: usage.cached_tokens,
        reasoning_tokens: usage.reasoning_tokens,
        split,
        harness_tax_tokens: split.system_prompt + split.tool_definitions,
    };
    let conn = store.lock()?;
    conn.execute(
        "INSERT INTO turns (session_id, turn_index, prompt_tokens, completion_tokens, \
         cached_prompt_tokens, reasoning_tokens, tokens_system_prompt, tokens_skill_index, \
         tokens_tool_definitions, tokens_user, tokens_output, usage_split_known, model, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14) \
         ON CONFLICT(session_id, turn_index) DO UPDATE SET \
         prompt_tokens = excluded.prompt_tokens, completion_tokens = excluded.completion_tokens, \
         cached_prompt_tokens = excluded.cached_prompt_tokens, reasoning_tokens = excluded.reasoning_tokens, \
         tokens_system_prompt = excluded.tokens_system_prompt, tokens_skill_index = excluded.tokens_skill_index, \
         tokens_tool_definitions = excluded.tokens_tool_definitions, tokens_user = excluded.tokens_user, \
         tokens_output = excluded.tokens_output, usage_split_known = excluded.usage_split_known, \
         model = excluded.model, created_at = excluded.created_at",
        params![
            session_id,
            turn_index,
            accounting.prompt_tokens as i64,
            accounting.completion_tokens as i64,
            accounting.cached_tokens as i64,
            accounting.reasoning_tokens as i64,
            accounting.split.system_prompt as i64,
            accounting.split.skill_index as i64,
            accounting.split.tool_definitions as i64,
            accounting.split.user as i64,
            usage.completion_tokens as i64,
            i64::from(accounting.split.known),
            model,
            now_rfc3339(),
        ],
    )?;
    Ok(())
}

/// Read one turn's recorded accounting back (tests + `--print`
/// reporting). Returns `None` when the turn was never recorded.
pub fn read_turn(
    store: &Store,
    session_id: &str,
    turn_index: i64,
) -> Result<Option<TurnAccounting>, StoreError> {
    let row = store.lock()?.query_row(
        "SELECT prompt_tokens, completion_tokens, cached_prompt_tokens, reasoning_tokens, \
         tokens_system_prompt, tokens_skill_index, tokens_tool_definitions, tokens_user, \
         tokens_output, usage_split_known FROM turns WHERE session_id = ?1 AND turn_index = ?2",
        params![session_id, turn_index],
        |row| {
            Ok(TurnAccounting {
                prompt_tokens: row.get::<_, i64>(0)? as u64,
                completion_tokens: row.get::<_, i64>(1)? as u64,
                cached_tokens: row.get::<_, i64>(2)? as u64,
                reasoning_tokens: row.get::<_, i64>(3)? as u64,
                split: UsageSplit {
                    system_prompt: row.get::<_, i64>(4)? as u64,
                    skill_index: row.get::<_, i64>(5)? as u64,
                    tool_definitions: row.get::<_, i64>(6)? as u64,
                    user: row.get::<_, i64>(7)? as u64,
                    output: row.get::<_, i64>(8)? as u64,
                    known: row.get::<_, i64>(9)? != 0,
                },
                harness_tax_tokens: 0,
            })
        },
    );
    match row {
        Ok(mut acc) => {
            acc.harness_tax_tokens = acc.split.system_prompt + acc.split.tool_definitions;
            Ok(Some(acc))
        }
        Err(rusqlite::Error::QueryReturnedNoRows) => Ok(None),
        Err(e) => Err(StoreError::Sql(e)),
    }
}

/// Total input+output tokens recorded for one session.
pub fn session_token_total(store: &Store, session_id: &str) -> Result<u64, StoreError> {
    let total: i64 = store.lock()?.query_row(
        "SELECT COALESCE(SUM(prompt_tokens + completion_tokens), 0) FROM turns WHERE session_id = ?1",
        params![session_id],
        |row| row.get(0),
    )?;
    Ok(total.max(0) as u64)
}

/// Total input+output tokens recorded across sessions today (UTC).
pub fn day_token_total(store: &Store) -> Result<u64, StoreError> {
    let total: i64 = store.lock()?.query_row(
        "SELECT COALESCE(SUM(prompt_tokens + completion_tokens), 0) FROM turns \
         WHERE date(created_at) = date('now')",
        [],
        |row| row.get(0),
    )?;
    Ok(total.max(0) as u64)
}

/// Check the spend caps before a new LLM call. Returns an error
/// message when a cap is already hit (the loop stops; the cap hit is
/// recorded in the ledger by the caller).
pub fn check_spend_caps(
    store: &Store,
    session_id: &str,
    max_tokens_per_session: u64,
    max_tokens_per_day: u64,
) -> Result<Option<String>, StoreError> {
    if max_tokens_per_session > 0 {
        let used = session_token_total(store, session_id)?;
        if used >= max_tokens_per_session {
            return Ok(Some(format!(
                "session token cap hit: {used} >= {max_tokens_per_session} tokens"
            )));
        }
    }
    if max_tokens_per_day > 0 {
        let used = day_token_total(store)?;
        if used >= max_tokens_per_day {
            return Ok(Some(format!(
                "day token cap hit: {used} >= {max_tokens_per_day} tokens"
            )));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::llm::types::UsageSplit;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> (Store, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("defter-llm-acct-{}-{n}.db", std::process::id()));
        let store = Store::open(&path).expect("temp store opens");
        (store, path)
    }

    fn drop_db(path: &Path) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[test]
    fn record_and_read_turn_round_trips() {
        let (store, path) = temp_store();
        let session = store
            .create_session("foreground", "t", "/tmp")
            .expect("session");
        let usage = Usage {
            prompt_tokens: 1000,
            completion_tokens: 200,
            cached_tokens: 800,
            reasoning_tokens: 50,
        };
        let split = UsageSplit {
            system_prompt: 400,
            skill_index: 100,
            tool_definitions: 300,
            user: 200,
            output: 0,
            known: false,
        };
        record_turn(&store, &session, 0, "muse-spark-1.3", usage, split).expect("record");
        let back = read_turn(&store, &session, 0)
            .expect("read")
            .expect("turn recorded");
        assert_eq!(back.prompt_tokens, 1000);
        assert_eq!(back.completion_tokens, 200);
        assert_eq!(back.cached_tokens, 800);
        assert_eq!(back.reasoning_tokens, 50);
        // Split parts sum to the reported prompt total.
        let parts = back.split.system_prompt
            + back.split.skill_index
            + back.split.tool_definitions
            + back.split.user;
        assert_eq!(parts, 1000);
        assert!(!back.split.known, "v1 split is an estimate");
        assert_eq!(
            back.harness_tax_tokens,
            back.split.system_prompt + back.split.tool_definitions
        );
        // Re-recording the same turn replaces, not double-counts.
        record_turn(&store, &session, 0, "muse-spark-1.3", usage, split).expect("re-record");
        assert_eq!(session_token_total(&store, &session).unwrap(), 1200);
        drop_db(&path);
    }

    #[test]
    fn spend_caps_enforced_from_recorded_totals() {
        let (store, path) = temp_store();
        let session = store
            .create_session("foreground", "t", "/tmp")
            .expect("session");
        let usage = Usage {
            prompt_tokens: 600,
            completion_tokens: 100,
            cached_tokens: 0,
            reasoning_tokens: 0,
        };
        record_turn(&store, &session, 0, "m", usage, UsageSplit::default()).expect("record");
        assert!(
            check_spend_caps(&store, &session, 700, 0)
                .unwrap()
                .is_some(),
            "700 used >= 700 cap"
        );
        assert!(
            check_spend_caps(&store, &session, 701, 0)
                .unwrap()
                .is_none()
        );
        assert!(
            check_spend_caps(&store, &session, 0, 700)
                .unwrap()
                .is_some(),
            "day cap from the same turn"
        );
        drop_db(&path);
    }
}
