//! Durable inbox + write-ahead execution claim — Phase 1 slice 1.1
//! (plan §2.4).
//!
//! Every tool call is written to the store's `tool_calls` table with
//! status `started` **before** any side effect begins. Only after the
//! claim row exists does the loop dispatch the call; on completion the
//! row is updated to `succeeded` / `failed` / `denied` / `timed_out`.
//!
//! Crash recovery: `Store::open` already reconciles orphan rows
//! (`status = 'started'` with no completion) as `failed` on startup
//! (slice 1.4) — ambiguous side effects are **never replayed**. This
//! module is the write side of that contract, plus the read side the
//! loop uses to check for orphans before dispatching.

use rusqlite::params;
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::store::{Store, StoreError, now_rfc3339};

/// Status values for a tool-call claim (frozen schema §3.3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimStatus {
    Started,
    Succeeded,
    Failed,
    Denied,
    TimedOut,
    Abandoned,
}

impl ClaimStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            ClaimStatus::Started => "started",
            ClaimStatus::Succeeded => "succeeded",
            ClaimStatus::Failed => "failed",
            ClaimStatus::Denied => "denied",
            ClaimStatus::TimedOut => "timed_out",
            ClaimStatus::Abandoned => "abandoned",
        }
    }
}

/// Redact secret-shaped values from tool arguments before they are
/// stored: a value whose key contains KEY / TOKEN / SECRET / PASSWORD
/// / AUTH is replaced with `[redacted]`. The hash is computed over
/// the *original* arguments (so identical calls still deduplicate),
/// the stored text over the redacted copy.
pub fn redact_arguments(args: &Value) -> Value {
    match args {
        Value::Object(map) => {
            let mut out = serde_json::Map::new();
            for (key, value) in map {
                let upper = key.to_ascii_uppercase();
                if ["KEY", "TOKEN", "SECRET", "PASSWORD", "AUTH"]
                    .iter()
                    .any(|needle| upper.contains(needle))
                {
                    out.insert(key.clone(), Value::String("[redacted]".to_string()));
                } else {
                    out.insert(key.clone(), redact_arguments(value));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_arguments).collect()),
        other => other.clone(),
    }
}

fn arguments_hash(args: &Value) -> String {
    let mut hasher = Sha256::new();
    hasher.update(args.to_string().as_bytes());
    format!("{:x}", hasher.finalize())
}

/// Write-ahead claim: insert the `started` row and return its id
/// (UUID v4). Must be called before dispatching the tool.
pub fn claim_tool_call(
    store: &Store,
    session_id: &str,
    turn_index: Option<i64>,
    tool: &str,
    arguments: &Value,
    approved: bool,
) -> Result<String, StoreError> {
    let id = uuid::Uuid::new_v4().to_string();
    let hash = arguments_hash(arguments);
    let redacted = redact_arguments(arguments).to_string();
    store.lock()?.execute(
        "INSERT INTO tool_calls (id, session_id, turn_index, tool, arguments_hash, \
         arguments_redacted, status, approved, created_at) \
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, 'started', ?7, ?8)",
        params![
            id,
            session_id,
            turn_index,
            tool,
            hash,
            redacted,
            i64::from(approved),
            now_rfc3339(),
        ],
    )?;
    Ok(id)
}

/// Complete a claim: set its final status, duration, truncation and
/// error code. The row must already exist (created by
/// [`claim_tool_call`]); completing an unknown id is an error, so a
/// missing claim is never silently invented.
pub fn complete_tool_call(
    store: &Store,
    claim_id: &str,
    status: ClaimStatus,
    duration_ms: u64,
    truncated: bool,
    truncated_bytes: u64,
    error_code: Option<&str>,
) -> Result<(), StoreError> {
    let changed = store.lock()?.execute(
        "UPDATE tool_calls SET status = ?1, completed_at = ?2, duration_ms = ?3, \
         truncated = ?4, truncated_bytes = ?5, error_code = ?6 WHERE id = ?7",
        params![
            status.as_str(),
            now_rfc3339(),
            duration_ms as i64,
            i64::from(truncated),
            truncated_bytes as i64,
            error_code,
            claim_id,
        ],
    )?;
    if changed == 0 {
        return Err(StoreError::SessionNotFound(format!(
            "tool-call claim not found: {claim_id}"
        )));
    }
    Ok(())
}

/// Orphan claims in this session: rows still `started` (a previous
/// process died mid-call). The store reconciles these on open, so in
/// a live session this should be empty; the loop checks it before
/// dispatching and refuses to dispatch a call whose claim already
/// exists as `started` — a second dispatch would be a replay.
pub fn list_orphan_claims(store: &Store, session_id: &str) -> Result<Vec<String>, StoreError> {
    let conn = store.lock()?;
    let mut stmt = conn.prepare(
        "SELECT id FROM tool_calls WHERE session_id = ?1 AND status = 'started' ORDER BY created_at",
    )?;
    let rows = stmt.query_map(params![session_id], |row| row.get::<_, String>(0))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> (Store, PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("defter-llm-inbox-{}-{n}.db", std::process::id()));
        let store = Store::open(&path).expect("temp store opens");
        (store, path)
    }

    fn drop_db(path: &Path) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[test]
    fn claim_then_complete_round_trips() {
        let (store, path) = temp_store();
        let session = store
            .create_session("foreground", "t", "/tmp")
            .expect("session");
        let args = json!({"path": "src/main.rs", "api_key": "sk-should-not-be-stored"});
        let claim =
            claim_tool_call(&store, &session, Some(0), "read", &args, false).expect("claim");
        assert!(
            !list_orphan_claims(&store, &session).unwrap().is_empty(),
            "claim is an open orphan until completed"
        );
        complete_tool_call(&store, &claim, ClaimStatus::Succeeded, 12, false, 0, None)
            .expect("complete");
        assert!(list_orphan_claims(&store, &session).unwrap().is_empty());
        // The stored arguments must not contain the secret value.
        let stored: String = store
            .lock()
            .unwrap()
            .query_row(
                "SELECT arguments_redacted FROM tool_calls WHERE id = ?1",
                params![claim],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!stored.contains("sk-should-not-be-stored"));
        assert!(stored.contains("[redacted]"));
        drop_db(&path);
    }

    #[test]
    fn crash_recovery_reconciles_orphans_never_replays() {
        let (store, path) = temp_store();
        let session = store
            .create_session("foreground", "t", "/tmp")
            .expect("session");
        // Simulate a crash: claim written, process dies before completion.
        let _claim = claim_tool_call(
            &store,
            &session,
            Some(0),
            "write",
            &json!({"path": "x"}),
            false,
        )
        .expect("claim");
        drop(store);
        // Reopen: Store::open reconciles orphans as failed.
        let reopened = Store::open(&path).expect("reopen");
        assert!(list_orphan_claims(&reopened, &session).unwrap().is_empty());
        let status: String = reopened
            .lock()
            .unwrap()
            .query_row(
                "SELECT status FROM tool_calls WHERE session_id = ?1",
                params![session],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "failed");
        drop_db(&path);
    }

    #[test]
    fn completing_unknown_claim_errors() {
        let (store, path) = temp_store();
        let err = complete_tool_call(
            &store,
            "no-such-claim",
            ClaimStatus::Succeeded,
            0,
            false,
            0,
            None,
        )
        .unwrap_err();
        assert!(err.to_string().contains("not found"));
        drop_db(&path);
    }
}
