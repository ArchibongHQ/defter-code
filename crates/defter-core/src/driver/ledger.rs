//! Per-call accounting ledger for driver mode (protocol §6.4).
//!
//! Every `tools/call` is logged to the SQLite `tool_calls` table
//! (tool, arguments hash — never raw secrets — duration, outcome,
//! `approved` flag, truncation, the firing policy rule). The driver
//! also logs the same facts as structured JSONL on stderr, with
//! `llm_tokens: 0` on every line — Mode B burns zero LLM tokens by
//! construction, and the log is the evidence.
//!
//! Why a second connection: `Store` (slice 1.4) has no public
//! `record_tool_call` API and `store/` is outside this slice's
//! ownership, so the ledger opens its own `rusqlite::Connection` to
//! the same database file (WAL mode, `busy_timeout` set — SQLite is
//! safe for multiple connections to one WAL file). The ledger is
//! strictly best-effort: a failed insert is reported on stderr and
//! never fails the tool call it records.

use std::path::PathBuf;

use rusqlite::{Connection, params};
use serde_json::Value;
use sha2::{Digest, Sha256};

use crate::store::now_rfc3339;
use crate::tools::policy::is_secret_env_name;

/// Best-effort writer for the `tool_calls` table.
pub struct ToolCallLedger {
    db_path: PathBuf,
    conn: Option<Connection>,
}

impl ToolCallLedger {
    pub fn new(db_path: PathBuf) -> Self {
        Self {
            db_path,
            conn: None,
        }
    }

    /// Open the connection lazily (first record). Returns `false` when
    /// the connection cannot be opened — callers treat that as
    /// "ledger unavailable" and carry on.
    fn ensure_conn(&mut self) -> bool {
        if self.conn.is_some() {
            return true;
        }
        match Connection::open(&self.db_path) {
            Ok(conn) => {
                let _ = conn.execute_batch("PRAGMA busy_timeout=5000;");
                self.conn = Some(conn);
                true
            }
            Err(e) => {
                eprintln!("driver: tool-call ledger unavailable: {e}");
                false
            }
        }
    }

    /// Record one finished tool call. `status` is one of the
    /// `tool_calls.status` values (`succeeded`, `failed`, `denied`,
    /// `timed_out`). Never fails the caller: errors go to stderr.
    #[allow(clippy::too_many_arguments)]
    pub fn record(
        &mut self,
        session_id: &str,
        tool_call_id: &str,
        tool: &str,
        arguments: &Value,
        approved: bool,
        policy_rule_id: Option<&str>,
        exit_code: Option<i64>,
        duration_ms: u64,
        truncated: bool,
        truncated_bytes: u64,
        status: &str,
        error_code: Option<&str>,
    ) {
        if !self.ensure_conn() {
            return;
        }
        let redacted = redact_args(arguments);
        let hash = hash_args(&redacted);
        let redacted_text = serde_json::to_string(&redacted).unwrap_or_default();
        let redacted_text: String = redacted_text.chars().take(8192).collect();
        let now = now_rfc3339();
        let conn = self.conn.as_ref().expect("connection ensured above");
        let outcome = conn.execute(
            "INSERT INTO tool_calls (id, session_id, tool, arguments_hash, \
             arguments_redacted, status, approved, policy_rule_id, exit_code, \
             duration_ms, truncated, truncated_bytes, error_code, created_at, completed_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?14)",
            params![
                tool_call_id,
                session_id,
                tool,
                hash,
                redacted_text,
                status,
                approved as i64,
                policy_rule_id,
                exit_code,
                duration_ms as i64,
                truncated as i64,
                truncated_bytes as i64,
                error_code,
                now,
            ],
        );
        if let Err(e) = outcome {
            eprintln!("driver: tool-call ledger insert failed: {e}");
        }
    }

    /// Look up the recorded outcome of one tool call, for the
    /// `session/read` placeholder when `include_tool_calls` is false.
    /// Returns `None` when the ledger is unavailable or has no row.
    pub fn tool_call_status(&mut self, tool_call_id: &str) -> Option<String> {
        if !self.ensure_conn() {
            return None;
        }
        let conn = self.conn.as_ref().expect("connection ensured above");
        conn.query_row(
            "SELECT status FROM tool_calls WHERE id = ?1",
            params![tool_call_id],
            |row| row.get(0),
        )
        .ok()
    }
}

/// Redact secret-shaped values from tool arguments before they are
/// hashed or stored. Any object key whose name looks like a credential
/// (`*_KEY`, `*TOKEN*`, `*SECRET*`, … — the same test the `bash` tool
/// uses for env scrubbing) has its value replaced with `"[redacted]"`.
/// The redaction is applied recursively, so nested arguments are
/// covered too.
pub fn redact_args(args: &Value) -> Value {
    match args {
        Value::Object(map) => {
            let mut out = serde_json::Map::with_capacity(map.len());
            for (key, value) in map {
                if is_secret_env_name(key) {
                    out.insert(key.clone(), Value::String("[redacted]".to_string()));
                } else {
                    out.insert(key.clone(), redact_args(value));
                }
            }
            Value::Object(out)
        }
        Value::Array(items) => Value::Array(items.iter().map(redact_args).collect()),
        other => other.clone(),
    }
}

/// SHA-256 hex of the redacted arguments JSON (the `arguments_hash`
/// stored in `tool_calls`).
pub fn hash_args(redacted: &Value) -> String {
    let text = serde_json::to_string(redacted).unwrap_or_default();
    let mut hasher = Sha256::new();
    hasher.update(text.as_bytes());
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn redaction_covers_nested_secret_keys() {
        let args = json!({
            "command": "echo hi",
            "api_key": "sk-live",
            "nested": { "GITHUB_TOKEN": "ghp_x", "safe": 1 },
            "list": [{ "PASSWORD": "p" }]
        });
        let redacted = redact_args(&args);
        assert_eq!(redacted["command"], "echo hi");
        assert_eq!(redacted["api_key"], "[redacted]");
        assert_eq!(redacted["nested"]["GITHUB_TOKEN"], "[redacted]");
        assert_eq!(redacted["nested"]["safe"], 1);
        assert_eq!(redacted["list"][0]["PASSWORD"], "[redacted]");
        // The hash is stable and never contains the secret.
        let hash = hash_args(&redacted);
        assert_eq!(hash.len(), 64);
        assert!(!hash.contains("sk-live"));
        assert_eq!(hash, hash_args(&redact_args(&args)));
    }

    #[test]
    fn ledger_records_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let db = dir.path().join("test.db");
        // The table must exist: open a Store (runs migrations), then
        // use a fresh ledger connection against the same file.
        let store = crate::store::Store::open(&db).unwrap();
        let session = store.create_session("driver", "t", "/tmp").unwrap();
        drop(store);
        let mut ledger = ToolCallLedger::new(db.clone());
        ledger.record(
            &session,
            "tc-1",
            "bash",
            &json!({"command": "echo hi", "api_key": "sk-live"}),
            false,
            None,
            Some(0),
            12,
            false,
            0,
            "succeeded",
            None,
        );
        assert_eq!(
            ledger.tool_call_status("tc-1").as_deref(),
            Some("succeeded")
        );
        assert_eq!(ledger.tool_call_status("tc-missing"), None);
        // The stored row holds the hash and the redacted arguments,
        // never the raw secret.
        let conn = Connection::open(&db).unwrap();
        let (hash, redacted): (String, String) = conn
            .query_row(
                "SELECT arguments_hash, arguments_redacted FROM tool_calls WHERE id = 'tc-1'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .unwrap();
        assert_eq!(hash.len(), 64);
        assert!(redacted.contains("[redacted]"));
        assert!(!redacted.contains("sk-live"));
    }
}
