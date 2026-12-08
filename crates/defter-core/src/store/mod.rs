//! Session / message store — Phase 1 slice 1.4 (storage only).
//!
//! The store of record is one SQLite file (`deftercode.db`): `rusqlite`
//! bundled SQLite with FTS5, WAL mode, versioned migrations applied on
//! startup. `MEMORY.md` / `USER.md` are exported projections regenerated
//! from the `memories` table (see [`crate::memory`]); they are never the
//! store of record.
//!
//! What this module owns (coordination contract):
//! `Store::open(path)`, `record_message(session_id, role, content)`,
//! `search_sessions(query)` (FTS5 `MATCH` + recency ranking, exposed as
//! the `session_search` tool), `export_memory_projections()`,
//! compaction at the context limit, and retention (auto-archive idle
//! sessions ≥ 3 days, prune ended sessions after 90 days, max resume
//! 20,000 messages, VACUUM only when freelist > 25% and ≥ 30 days since
//! the last VACUUM and no writer holds the DB).
//!
//! What this module does NOT do: the learning loop, the curator, and any
//! evaluator live in Phase 2. This is storage only — no model calls, no
//! judgement about what a memory or a skill should say.

pub mod migrations;

use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

/// Maximum number of messages a session resume may return (plan §2.7).
pub const MAX_RESUME_MESSAGES: usize = 20_000;
/// Maximum number of `session_search` hits returned per query.
pub const MAX_SEARCH_HITS: usize = 20;
/// Idle time after which an active session is auto-archived (plan §2.7).
pub const ARCHIVE_AFTER_DAYS: i64 = 3;
/// Age after which an ended session is pruned (plan §2.7).
pub const PRUNE_AFTER_DAYS: i64 = 90;
/// VACUUM is considered only when the freelist exceeds this share of pages.
pub const VACUUM_FREELIST_FRACTION: f64 = 0.25;
/// Minimum age of the last VACUUM before another one is considered, days.
pub const VACUUM_MIN_INTERVAL_DAYS: i64 = 30;

/// Errors from the store. No error variant ever carries a secret.
#[derive(Debug, Error)]
pub enum StoreError {
    /// An underlying SQLite error.
    #[error("sqlite error: {0}")]
    Sql(#[from] rusqlite::Error),
    /// A filesystem error opening or creating the database file.
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    /// The recorded migration history diverges from the embedded text, or
    /// `user_version` does not match the newest applied migration.
    /// Startup fails; restore from backup, never auto-rewrite.
    #[error("migration mismatch: {0}")]
    MigrationMismatch(String),
    /// The database failed its startup integrity check.
    #[error("integrity check failed: {0}")]
    Integrity(String),
    /// A referenced session does not exist.
    #[error("session not found: {0}")]
    SessionNotFound(String),
    /// A role outside `user | assistant | tool` was supplied.
    #[error("invalid message role: {0}")]
    InvalidRole(String),
    /// A session kind outside the frozen enum was supplied.
    #[error("invalid session kind: {0}")]
    InvalidKind(String),
    /// A write would exceed a cap enforced in code (memory caps, per-row
    /// caps). The write is rejected, never silently truncated; the error
    /// records what was omitted.
    #[error(
        "cap exceeded for {scope}: current {current} chars, attempted write of {attempted} chars \
         would reach {projected} chars (cap {cap}); omitted: {omitted}"
    )]
    CapExceeded {
        /// Which capped store (`user` / `box` memory scope, or other).
        scope: String,
        /// Current size in chars.
        current: usize,
        /// Size of the attempted write in chars.
        attempted: usize,
        /// Current + attempted (plus separators), in chars.
        projected: usize,
        /// The cap in chars.
        cap: usize,
        /// What was not written (truncated to 200 chars for the message).
        omitted: String,
    },
    /// The approved seed changed after it was loaded. Seeding refuses
    /// rather than silently re-seeding against a different seed.
    #[error("seed changed since it was loaded: {0}")]
    SeedChanged(String),
}

/// Current UTC time as RFC 3339 (`2026-12-03T14:59:57Z`).
///
/// Implemented on `std::time` only, so the store needs no date crate.
/// RFC 3339 UTC strings sort lexicographically in chronological order,
/// which the retention SQL relies on.
pub fn now_rfc3339() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    format_rfc3339(secs)
}

/// Format Unix seconds as RFC 3339 UTC.
pub fn format_rfc3339(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    let (hour, minute, second) = (rem / 3600, (rem % 3600) / 60, rem % 60);
    // Civil-from-days (Howard Hinnant's algorithm), proleptic Gregorian.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { y + 1 } else { y };
    format!("{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}Z")
}

/// One stored message (a row of the FTS5 `messages` table).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Message {
    /// FTS5 `rowid` — the stable message id returned by `session/read`.
    pub id: i64,
    /// Owning session id.
    pub session_id: String,
    /// `user` | `assistant` | `tool`.
    pub role: String,
    /// Full message text (read bounding happens at the API layer, never
    /// by truncating the stored row).
    pub content: String,
    /// Tool name for `role = 'tool'`, else `None`.
    pub tool_name: Option<String>,
    /// Tool call id for `role = 'tool'`, else `None`.
    pub tool_call_id: Option<String>,
    /// RFC 3339 UTC.
    pub created_at: String,
}

/// One FTS5 search hit, for the `session_search` tool.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionHit {
    /// Owning session id.
    pub session_id: String,
    /// FTS5 `rowid` of the matching message.
    pub message_id: i64,
    /// Message role.
    pub role: String,
    /// `snippet()` around the match (`[` … `]` markers, 10 tokens).
    pub snippet: String,
    /// RFC 3339 UTC of the message.
    pub created_at: String,
    /// FTS5 `rank` (lower sorts first, per the frozen v1 ranking).
    pub rank: f64,
}

/// One session row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Session {
    /// UUID v4.
    pub id: String,
    /// Parent session id, for learning-pass forks and subagent sessions.
    pub parent_session_id: Option<String>,
    /// `foreground` | `driver` | `learning_pass` | `subagent` | `cron`.
    pub kind: String,
    /// Short title, ≤ 200 chars, from the first user message.
    pub title: String,
    /// `active` | `archived` | `ended`.
    pub status: String,
    /// Project root for the session.
    pub cwd: String,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC; advances on every message.
    pub updated_at: String,
    /// Denormalised message count.
    pub message_count: i64,
}

/// A compaction record: the digest kept, and the spans it replaced.
///
/// Guard 3 (plan §3.4): truncation is a failure mode, never a detail.
/// The digest builder returns `(digest, omitted)`; a compaction with a
/// non-empty `omitted_spans` carries `partial_context = true` into the
/// record, and the Phase 2 gate refuses to keep a skill whose only
/// evidence came from a partial-context review.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompactionRecord {
    /// Row id in `compactions`.
    pub id: i64,
    /// Compacted session id.
    pub session_id: String,
    /// The digest text kept in place of the compacted messages.
    pub digest: String,
    /// JSON array of omitted spans, e.g.
    /// `[{"first_rowid":1,"last_rowid":42,"count":42}]`.
    pub omitted_spans: String,
    /// Message count before compaction.
    pub messages_before: i64,
    /// Message count after compaction (kept tail + digest record).
    pub messages_after: i64,
    /// True when spans were omitted from the digest's source material.
    pub partial_context: bool,
    /// RFC 3339 UTC.
    pub created_at: String,
}

/// The curator's single-row state (`curator_state` id 1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratorState {
    /// Completion time of the last curator run, or `None` before the
    /// first observation seeds it.
    pub last_run_at: Option<String>,
    /// Paused flag (`defter curator pause/resume`).
    pub paused: bool,
}

/// Outcome of one retention pass.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RetentionReport {
    /// Active sessions idle ≥ 3 days moved to `archived`.
    pub archived: usize,
    /// Ended sessions older than 90 days deleted (messages first,
    /// then the session row; `ledger` rows are never deleted).
    pub pruned: usize,
}

/// The SQLite session/memory store.
///
/// A `Store` owns one `rusqlite::Connection` (WAL mode, foreign keys on).
/// It is `Send` but not `Sync`, like the connection it wraps: one writer
/// at a time, which is also what the single-writer retention and VACUUM
/// rules assume.
pub struct Store {
    /// Behind a mutex so `&self` methods can take the single-writer
    /// transactions the store needs (`Connection::transaction` takes
    /// `&mut self`). One writer at a time is also what the retention
    /// and VACUUM rules assume.
    conn: Mutex<Connection>,
    path: PathBuf,
}

impl Store {
    /// Open (creating parent directories and the file if needed) and
    /// apply pending migrations. Fails on a migration mismatch or a
    /// failed integrity check — never silently runs on a divergent schema.
    ///
    /// On startup, orphan `tool_calls` rows (`status = 'started'`, no
    /// completion, process restarted) are reconciled as `failed` and
    /// NEVER replayed (plan §2.4 / contract §3.3).
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StoreError> {
        let path = path.as_ref().to_path_buf();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let mut conn = Connection::open(&path)?;
        conn.execute_batch(
            "PRAGMA journal_mode=WAL;
             PRAGMA foreign_keys=ON;
             PRAGMA synchronous=NORMAL;
             PRAGMA busy_timeout=5000;",
        )?;
        // Fast-path integrity check on startup (contract §4).
        let integrity: String = conn.query_row("PRAGMA quick_check", [], |row| row.get(0))?;
        if integrity != "ok" {
            return Err(StoreError::Integrity(integrity));
        }
        migrations::apply_migrations(&mut conn)?;
        let store = Self {
            conn: Mutex::new(conn),
            path,
        };
        store.reconcile_orphan_tool_calls()?;
        Ok(store)
    }

    /// Lock the connection. A poisoned lock means a previous holder
    /// panicked mid-write; the store refuses to continue on it.
    /// `pub(crate)` so `crate::memory` (same store, same connection)
    /// can run its queries through the same lock.
    pub(crate) fn lock(&self) -> Result<MutexGuard<'_, Connection>, StoreError> {
        self.conn
            .lock()
            .map_err(|_| StoreError::Integrity("store lock poisoned".to_string()))
    }

    /// Path of the database file.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Newest applied migration version (from `schema_version`).
    pub fn schema_version(&self) -> Result<i64, StoreError> {
        let version = self.lock()?.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_version",
            [],
            |row| row.get(0),
        )?;
        Ok(version)
    }

    /// Mark `started` tool calls with no completion as `failed`.
    /// Ambiguous side effects are never re-executed.
    fn reconcile_orphan_tool_calls(&self) -> Result<usize, StoreError> {
        let now = now_rfc3339();
        let changed = self.lock()?.execute(
            "UPDATE tool_calls SET status = 'failed', completed_at = ?1, \
             error_code = 'orphan_reconciled' WHERE status = 'started'",
            params![now],
        )?;
        Ok(changed)
    }

    // -- sessions -------------------------------------------------------

    /// Create a session row and return its UUID v4 id.
    pub fn create_session(&self, kind: &str, title: &str, cwd: &str) -> Result<String, StoreError> {
        const KINDS: [&str; 5] = ["foreground", "driver", "learning_pass", "subagent", "cron"];
        if !KINDS.contains(&kind) {
            return Err(StoreError::InvalidKind(kind.to_string()));
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_rfc3339();
        let title: String = title.chars().take(200).collect();
        self.lock()?.execute(
            "INSERT INTO sessions (id, parent_session_id, kind, title, status, cwd, \
             provider, model, created_at, updated_at, archived_at, message_count) \
             VALUES (?1, NULL, ?2, ?3, 'active', ?4, NULL, NULL, ?5, ?5, NULL, 0)",
            params![id, kind, title, cwd, now],
        )?;
        Ok(id)
    }

    /// Fetch one session row, or `SessionNotFound`.
    pub fn get_session(&self, session_id: &str) -> Result<Session, StoreError> {
        self.lock()?
            .query_row(
                "SELECT id, parent_session_id, kind, title, status, cwd, \
                 created_at, updated_at, message_count FROM sessions WHERE id = ?1",
                params![session_id],
                |row| {
                    Ok(Session {
                        id: row.get(0)?,
                        parent_session_id: row.get(1)?,
                        kind: row.get(2)?,
                        title: row.get(3)?,
                        status: row.get(4)?,
                        cwd: row.get(5)?,
                        created_at: row.get(6)?,
                        updated_at: row.get(7)?,
                        message_count: row.get(8)?,
                    })
                },
            )
            .map_err(|err| match err {
                rusqlite::Error::QueryReturnedNoRows => {
                    StoreError::SessionNotFound(session_id.to_string())
                }
                other => StoreError::Sql(other),
            })
    }

    /// List sessions, newest first. `status` filters (`active` /
    /// `archived` / `ended`); `None` lists all.
    pub fn list_sessions(&self, status: Option<&str>) -> Result<Vec<Session>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, parent_session_id, kind, title, status, cwd, \
             created_at, updated_at, message_count FROM sessions \
             WHERE (?1 IS NULL OR status = ?1) ORDER BY updated_at DESC",
        )?;
        let rows = stmt.query_map(params![status], |row| {
            Ok(Session {
                id: row.get(0)?,
                parent_session_id: row.get(1)?,
                kind: row.get(2)?,
                title: row.get(3)?,
                status: row.get(4)?,
                cwd: row.get(5)?,
                created_at: row.get(6)?,
                updated_at: row.get(7)?,
                message_count: row.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Mark a session `ended`. Ended sessions become prunable after
    /// 90 days; active sessions are archived by retention instead.
    pub fn end_session(&self, session_id: &str) -> Result<(), StoreError> {
        let changed = self.lock()?.execute(
            "UPDATE sessions SET status = 'ended', updated_at = ?1 WHERE id = ?2",
            params![now_rfc3339(), session_id],
        )?;
        if changed == 0 {
            return Err(StoreError::SessionNotFound(session_id.to_string()));
        }
        Ok(())
    }

    // -- messages -------------------------------------------------------

    /// Record one message in the FTS5 `messages` table and advance the
    /// session's `message_count` / `updated_at`.
    ///
    /// If the session does not exist yet it is created implicitly as a
    /// `foreground` session (title from the first user message), so the
    /// store API can be used without a prior `create_session` call.
    /// Returns the FTS5 `rowid` of the new message.
    pub fn record_message(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
    ) -> Result<i64, StoreError> {
        self.record_message_full(session_id, role, content, None, None)
    }

    /// `record_message` with the `tool` role's `tool_name` /
    /// `tool_call_id` attached. `tool_name` / `tool_call_id` must be
    /// `None` for non-`tool` roles.
    pub fn record_message_full(
        &self,
        session_id: &str,
        role: &str,
        content: &str,
        tool_name: Option<&str>,
        tool_call_id: Option<&str>,
    ) -> Result<i64, StoreError> {
        if !matches!(role, "user" | "assistant" | "tool") {
            return Err(StoreError::InvalidRole(role.to_string()));
        }
        let now = now_rfc3339();
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        // Implicit session creation (idempotent).
        tx.execute(
            "INSERT OR IGNORE INTO sessions \
             (id, parent_session_id, kind, title, status, cwd, provider, model, \
              created_at, updated_at, archived_at, message_count) \
             VALUES (?1, NULL, 'foreground', '', 'active', '', NULL, NULL, ?2, ?2, NULL, 0)",
            params![session_id, now],
        )?;
        if role == "user" {
            let title: String = content.chars().take(200).collect();
            tx.execute(
                "UPDATE sessions SET title = ?1 WHERE id = ?2 AND title = ''",
                params![title, session_id],
            )?;
        }
        tx.execute(
            "INSERT INTO messages (session_id, role, content, tool_name, tool_call_id, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![session_id, role, content, tool_name, tool_call_id, now],
        )?;
        let rowid = tx.last_insert_rowid();
        tx.execute(
            "UPDATE sessions SET message_count = message_count + 1, updated_at = ?1 \
             WHERE id = ?2",
            params![now, session_id],
        )?;
        tx.commit()?;
        Ok(rowid)
    }

    /// Read a session's messages in order, oldest first.
    ///
    /// `limit` is capped at [`MAX_RESUME_MESSAGES`] (20,000) — a resume
    /// never returns more. Pass `None` for the full resume window.
    pub fn read_session_messages(
        &self,
        session_id: &str,
        limit: Option<usize>,
    ) -> Result<Vec<Message>, StoreError> {
        let limit = limit
            .unwrap_or(MAX_RESUME_MESSAGES)
            .min(MAX_RESUME_MESSAGES) as i64;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT rowid, session_id, role, content, tool_name, tool_call_id, created_at \
             FROM messages WHERE session_id = ?1 ORDER BY rowid ASC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![session_id, limit], |row| {
            Ok(Message {
                id: row.get(0)?,
                session_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                tool_name: row.get(4)?,
                tool_call_id: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// Count messages in a session.
    pub fn message_count(&self, session_id: &str) -> Result<i64, StoreError> {
        let count = self.lock()?.query_row(
            "SELECT COUNT(*) FROM messages WHERE session_id = ?1",
            params![session_id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    // -- FTS5 search ----------------------------------------------------

    /// Search past sessions: FTS5 `MATCH` + the frozen v1 ranking
    /// (`ORDER BY rank, created_at DESC`), exposed as the
    /// `session_search` tool. Returns at most [`MAX_SEARCH_HITS`] hits.
    ///
    /// The query is sanitised before it reaches `MATCH`: FTS5 syntax
    /// characters are stripped and every term is double-quoted, so a
    /// user-supplied query can never inject FTS5 operators or break the
    /// query. An empty (or fully sanitised-away) query returns no hits.
    pub fn search_sessions(&self, query: &str) -> Result<Vec<SessionHit>, StoreError> {
        let Some(match_expr) = sanitise_fts5_query(query) else {
            return Ok(Vec::new());
        };
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT rowid, session_id, role, \
             snippet(messages, 2, '[', ']', '…', 10), created_at, rank \
             FROM messages WHERE messages MATCH ?1 \
             ORDER BY rank, created_at DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![match_expr, MAX_SEARCH_HITS as i64], |row| {
            Ok(SessionHit {
                message_id: row.get(0)?,
                session_id: row.get(1)?,
                role: row.get(2)?,
                snippet: row.get(3)?,
                created_at: row.get(4)?,
                rank: row.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // -- compaction -----------------------------------------------------

    /// Compact a session at the context limit: keep the newest
    /// `keep_last` messages, replace the older ones with a digest record.
    ///
    /// The digest text is supplied by the caller (summarising is a
    /// Phase 2 loop job, not storage); storage records the digest plus
    /// the omitted spans, so a later reader knows exactly what was
    /// replaced and whether the digest's source material was complete.
    /// `partial_context` must be true when the digest was built from
    /// anything less than the full compacted span (Guard 3).
    ///
    /// The digest is stored in the `compactions` table (read it back
    /// with [`Store::list_compactions`]) — NOT as a synthetic message:
    /// a digest message would take the newest `rowid` and sort after
    /// the kept tail it summarises, while `rowid` is the stable message
    /// id returned by `session/read` and must never move.
    pub fn compact_session(
        &self,
        session_id: &str,
        digest: &str,
        keep_last: usize,
        partial_context: bool,
    ) -> Result<CompactionRecord, StoreError> {
        let _session = self.get_session(session_id)?;
        let messages_before = self.message_count(session_id)?;
        let keep_last = keep_last as i64;
        let now = now_rfc3339();
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        // Rowids of the messages that will be replaced.
        let omitted: Vec<i64> = {
            let mut stmt = tx.prepare(
                "SELECT rowid FROM messages WHERE session_id = ?1 \
                 ORDER BY rowid ASC LIMIT MAX(0, (SELECT COUNT(*) FROM messages \
                 WHERE session_id = ?1) - ?2)",
            )?;
            let rows = stmt.query_map(params![session_id, keep_last], |row| row.get(0))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            out
        };
        let omitted_spans = if omitted.is_empty() {
            "[]".to_string()
        } else {
            let first = omitted.first().copied().unwrap_or(0);
            let last = omitted.last().copied().unwrap_or(0);
            format!(
                "[{{\"first_rowid\":{first},\"last_rowid\":{last},\"count\":{}}}]",
                omitted.len()
            )
        };
        if !omitted.is_empty() {
            tx.execute(
                "DELETE FROM messages WHERE session_id = ?1 AND rowid <= ?2",
                params![session_id, omitted.last().copied().unwrap_or(0)],
            )?;
        }
        tx.execute(
            "INSERT INTO compactions \
             (session_id, digest, omitted_spans, messages_before, messages_after, \
              partial_context, created_at) \
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                session_id,
                digest,
                omitted_spans,
                messages_before,
                messages_before - omitted.len() as i64,
                i64::from(partial_context),
                now
            ],
        )?;
        let compaction_id = tx.last_insert_rowid();
        tx.execute(
            "UPDATE sessions SET message_count = (SELECT COUNT(*) FROM messages \
             WHERE session_id = ?1), updated_at = ?2 WHERE id = ?1",
            params![session_id, now],
        )?;
        tx.commit()?;
        // The transaction borrowed the locked connection; the guard
        // must be released before any further store call below, or
        // this thread deadlocks re-locking the non-reentrant mutex.
        drop(conn);
        let messages_after = self.message_count(session_id)?;
        Ok(CompactionRecord {
            id: compaction_id,
            session_id: session_id.to_string(),
            digest: digest.to_string(),
            omitted_spans,
            messages_before,
            messages_after,
            partial_context,
            created_at: now,
        })
    }

    /// Compaction records for a session, newest first.
    pub fn list_compactions(&self, session_id: &str) -> Result<Vec<CompactionRecord>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT id, session_id, digest, omitted_spans, messages_before, \
             messages_after, partial_context, created_at FROM compactions \
             WHERE session_id = ?1 ORDER BY created_at DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![session_id], |row| {
            Ok(CompactionRecord {
                id: row.get(0)?,
                session_id: row.get(1)?,
                digest: row.get(2)?,
                omitted_spans: row.get(3)?,
                messages_before: row.get(4)?,
                messages_after: row.get(5)?,
                partial_context: row.get::<_, i64>(6)? != 0,
                created_at: row.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // -- retention + vacuum ---------------------------------------------

    /// Run the retention pass at `now` (RFC 3339 UTC; pass
    /// [`now_rfc3339()`] in production, a synthetic time in tests):
    /// archive active sessions idle ≥ 3 days, prune ended sessions
    /// older than 90 days.
    ///
    /// Pruning deletes dependent rows first (`messages`, `turns`,
    /// `tool_calls`, `skill_usage`, `learning_passes`, `compactions`),
    /// nulls the session link on `ledger` and `eval_examples` rows
    /// (those rows are NEVER deleted — contract §3.8 — so the link is
    /// nulled and the audit row survives), then deletes the session row.
    pub fn apply_retention(&self, now: &str) -> Result<RetentionReport, StoreError> {
        let mut conn = self.lock()?;
        let tx = conn.transaction()?;
        let archived = tx.execute(
            "UPDATE sessions SET status = 'archived', archived_at = ?1 \
             WHERE status = 'active' AND updated_at < datetime(?1, '-3 days')",
            params![now],
        )?;
        let prunable: Vec<String> = {
            let mut stmt = tx.prepare(
                "SELECT id FROM sessions WHERE status = 'ended' \
                 AND updated_at < datetime(?1, '-90 days')",
            )?;
            let rows = stmt.query_map(params![now], |row| row.get(0))?;
            let mut out = Vec::new();
            for row in rows {
                out.push(row?);
            }
            out
        };
        let mut pruned = 0usize;
        for session_id in &prunable {
            tx.execute(
                "DELETE FROM messages WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "DELETE FROM turns WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "DELETE FROM tool_calls WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "DELETE FROM skill_usage WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "DELETE FROM learning_passes WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "DELETE FROM compactions WHERE session_id = ?1",
                params![session_id],
            )?;
            // Audit rows survive: only the session link is nulled.
            tx.execute(
                "UPDATE ledger SET session_id = NULL WHERE session_id = ?1",
                params![session_id],
            )?;
            tx.execute(
                "UPDATE eval_examples SET source_session_id = NULL WHERE source_session_id = ?1",
                params![session_id],
            )?;
            tx.execute("DELETE FROM sessions WHERE id = ?1", params![session_id])?;
            pruned += 1;
        }
        tx.execute(
            "UPDATE maintenance_state SET last_retention_at = ?1, updated_at = ?1 WHERE id = 1",
            params![now],
        )?;
        tx.commit()?;
        Ok(RetentionReport { archived, pruned })
    }

    /// Consider a VACUUM, per the frozen rule (contract §4): only when
    /// freelist > 25% of pages AND ≥ 30 days since the last VACUUM AND
    /// no writer holds the DB.
    ///
    /// Returns `true` if a VACUUM ran, `false` if the conditions were
    /// not met (or a writer held the DB — a busy VACUUM fails loudly
    /// and is reported as "not run", never retried in a loop). A VACUUM
    /// that runs is recorded in `ledger` (`kind = 'vacuum'`).
    pub fn maybe_vacuum(&self) -> Result<bool, StoreError> {
        let conn = self.lock()?;
        let page_count: i64 = conn.query_row("PRAGMA page_count", [], |row| row.get(0))?;
        let freelist: i64 = conn.query_row("PRAGMA freelist_count", [], |row| row.get(0))?;
        if page_count <= 0 || freelist <= 0 {
            return Ok(false);
        }
        if (freelist as f64 / page_count as f64) <= VACUUM_FREELIST_FRACTION {
            return Ok(false);
        }
        let last_vacuum: Option<String> = conn
            .query_row(
                "SELECT last_vacuum_at FROM maintenance_state WHERE id = 1",
                [],
                |row| row.get(0),
            )
            .unwrap_or(None);
        let now = now_rfc3339();
        if let Some(last) = &last_vacuum
            && last.as_str() > add_days_rfc3339(&now, -VACUUM_MIN_INTERVAL_DAYS).as_str()
        {
            return Ok(false);
        }
        // No open transaction is held here; if another writer holds the
        // DB, VACUUM returns SQLITE_BUSY and we report "not run".
        match conn.execute_batch("VACUUM") {
            Ok(()) => {}
            Err(rusqlite::Error::SqliteFailure(err, _))
                if err.code == rusqlite::ErrorCode::DatabaseBusy =>
            {
                return Ok(false);
            }
            Err(err) => return Err(StoreError::Sql(err)),
        }
        conn.execute(
            "UPDATE maintenance_state SET last_vacuum_at = ?1, updated_at = ?1 WHERE id = 1",
            params![now],
        )?;
        drop(conn);
        self.record_ledger(None, "vacuum", &format!("{{\"freelist\":{freelist}}}"))?;
        Ok(true)
    }

    // -- ledger + skill usage -------------------------------------------

    /// Append one audit row. `detail` is a JSON object string, capped at
    /// 10 KB at write time (contract §3.8); anything longer is rejected
    /// rather than stored truncated. Must not contain secrets — callers
    /// redact before calling.
    pub fn record_ledger(
        &self,
        session_id: Option<&str>,
        kind: &str,
        detail: &str,
    ) -> Result<i64, StoreError> {
        if detail.len() > 10_240 {
            return Err(StoreError::CapExceeded {
                scope: "ledger.detail".to_string(),
                current: 0,
                attempted: detail.len(),
                projected: detail.len(),
                cap: 10_240,
                omitted: detail.chars().take(200).collect(),
            });
        }
        self.lock()?.execute(
            "INSERT INTO ledger (session_id, kind, detail, created_at) \
             VALUES (?1, ?2, ?3, ?4)",
            params![session_id, kind, detail, now_rfc3339()],
        )?;
        Ok(self.lock()?.last_insert_rowid())
    }

    /// Record one skill load (the per-skill outcome record's raw
    /// material). `outcome` is `unknown` in Phase 1; Phase 2 fills it
    /// from the harness verifier. The skill row must exist.
    pub fn record_skill_usage(
        &self,
        skill_name: &str,
        session_id: &str,
        turn_index: Option<i64>,
    ) -> Result<i64, StoreError> {
        self.lock()?.execute(
            "INSERT INTO skill_usage (skill_name, session_id, turn_index, outcome, used_at) \
             VALUES (?1, ?2, ?3, 'unknown', ?4)",
            params![skill_name, session_id, turn_index, now_rfc3339()],
        )?;
        self.lock()?.execute(
            "UPDATE skills SET use_count = use_count + 1, last_used_at = ?1 WHERE name = ?2",
            params![now_rfc3339(), skill_name],
        )?;
        Ok(self.lock()?.last_insert_rowid())
    }

    // -- learning passes (Phase 2, DF-2.01) ---------------------------
    //
    // Trigger counters derive from these rows plus `messages` /
    // `tool_calls` (no separate counters table): a memory review is
    // due every N user turns per completed memory-review pass, a skill
    // review is due when one turn used at least N tool calls since the
    // last completed skill-review pass.

    /// Start one learning pass: insert the `learning_passes` row in
    /// `started` status and return its id (UUID v4).
    pub fn start_learning_pass(
        &self,
        session_id: &str,
        trigger: &str,
    ) -> Result<String, StoreError> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = now_rfc3339();
        self.lock()?.execute(
            "INSERT INTO learning_passes (id, session_id, trigger, status, started_at) \
             VALUES (?1, ?2, ?3, 'started', ?4)",
            params![id, session_id, trigger, now],
        )?;
        Ok(id)
    }

    /// Finish a learning pass: set its outcome counters and status
    /// (`completed` | `abandoned`) plus the completion timestamp.
    #[allow(clippy::too_many_arguments)]
    pub fn finish_learning_pass(
        &self,
        id: &str,
        status: &str,
        iterations: i64,
        input_tokens: i64,
        writes: i64,
        denials: i64,
        partial_context: bool,
    ) -> Result<(), StoreError> {
        let now = now_rfc3339();
        self.lock()?.execute(
            "UPDATE learning_passes SET status = ?1, iterations = ?2, input_tokens = ?3, \
             writes = ?4, denials = ?5, partial_context = ?6, completed_at = ?7 WHERE id = ?8",
            params![
                status,
                iterations,
                input_tokens,
                writes,
                denials,
                i64::from(partial_context),
                now,
                id
            ],
        )?;
        Ok(())
    }

    /// How many passes of this trigger + status exist for a session.
    pub fn learning_pass_count(
        &self,
        session_id: &str,
        trigger: &str,
        status: &str,
    ) -> Result<i64, StoreError> {
        let count = self.lock()?.query_row(
            "SELECT COUNT(*) FROM learning_passes \
             WHERE session_id = ?1 AND trigger = ?2 AND status = ?3",
            params![session_id, trigger, status],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    /// Count `user`-role messages in a session (the memory-review
    /// cadence counts user turns, not all messages).
    pub fn user_message_count(&self, session_id: &str) -> Result<i64, StoreError> {
        let count = self.lock()?.query_row(
            "SELECT COUNT(*) FROM messages WHERE session_id = ?1 AND role = 'user'",
            params![session_id],
            |row| row.get(0),
        )?;
        Ok(count)
    }

    /// Completion timestamp of the most recent completed pass of this
    /// trigger for a session, or `None` when none completed yet.
    pub fn last_learning_pass_completed_at(
        &self,
        session_id: &str,
        trigger: &str,
    ) -> Result<Option<String>, StoreError> {
        let at: Option<String> = self
            .lock()?
            .query_row(
                "SELECT completed_at FROM learning_passes \
             WHERE session_id = ?1 AND trigger = ?2 AND status = 'completed' \
             ORDER BY completed_at DESC LIMIT 1",
                params![session_id, trigger],
                |row| row.get(0),
            )
            .optional()?;
        Ok(at)
    }

    /// Most tool calls in any single turn of a session (optionally
    /// only turns since `since`, an RFC 3339 timestamp). Turns are
    /// `tool_calls` rows grouped by `turn_index`; rows with no turn
    /// index are unattributed and ignored.
    pub fn max_tool_calls_in_turn_since(
        &self,
        session_id: &str,
        since: Option<&str>,
    ) -> Result<i64, StoreError> {
        let sql = match since {
            Some(_) => {
                "SELECT COALESCE(MAX(c), 0) FROM \
                 (SELECT COUNT(*) AS c FROM tool_calls \
                  WHERE session_id = ?1 AND turn_index IS NOT NULL AND created_at > ?2 \
                  GROUP BY turn_index)"
            }
            None => {
                "SELECT COALESCE(MAX(c), 0) FROM \
                 (SELECT COUNT(*) AS c FROM tool_calls \
                  WHERE session_id = ?1 AND turn_index IS NOT NULL GROUP BY turn_index)"
            }
        };
        let max: i64 = match since {
            Some(since) => self
                .lock()?
                .query_row(sql, params![session_id, since], |row| row.get(0))?,
            None => self
                .lock()?
                .query_row(sql, params![session_id], |row| row.get(0))?,
        };
        Ok(max)
    }

    /// Skill names used in a session (distinct, in first-use order),
    /// from `skill_usage`.
    pub fn skills_used_in_session(&self, session_id: &str) -> Result<Vec<String>, StoreError> {
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT skill_name FROM skill_usage \
             WHERE session_id = ?1 GROUP BY skill_name ORDER BY MIN(id)",
        )?;
        let rows = stmt.query_map(params![session_id], |row| row.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// How many failed tool calls a session has (optionally only
    /// since `since`, an RFC 3339 timestamp).
    pub fn failed_tool_calls_since(
        &self,
        session_id: &str,
        since: Option<&str>,
    ) -> Result<i64, StoreError> {
        let count: i64 = match since {
            Some(since) => self.lock()?.query_row(
                "SELECT COUNT(*) FROM tool_calls \
                 WHERE session_id = ?1 AND status = 'failed' AND created_at > ?2",
                params![session_id, since],
                |row| row.get(0),
            )?,
            None => self.lock()?.query_row(
                "SELECT COUNT(*) FROM tool_calls \
                 WHERE session_id = ?1 AND status = 'failed'",
                params![session_id],
                |row| row.get(0),
            )?,
        };
        Ok(count)
    }

    /// Read a session's most recent messages, newest first in storage
    /// order reversed to oldest-first on return. `limit` is capped at
    /// [`MAX_RESUME_MESSAGES`]. Used by the learning-pass digest,
    /// which reviews a tail, never the full transcript.
    pub fn read_session_messages_tail(
        &self,
        session_id: &str,
        limit: usize,
    ) -> Result<Vec<Message>, StoreError> {
        let limit = limit.min(MAX_RESUME_MESSAGES) as i64;
        let conn = self.lock()?;
        let mut stmt = conn.prepare(
            "SELECT rowid, session_id, role, content, tool_name, tool_call_id, created_at \
             FROM messages WHERE session_id = ?1 ORDER BY rowid DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![session_id, limit], |row| {
            Ok(Message {
                id: row.get(0)?,
                session_id: row.get(1)?,
                role: row.get(2)?,
                content: row.get(3)?,
                tool_name: row.get(4)?,
                tool_call_id: row.get(5)?,
                created_at: row.get(6)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        out.reverse();
        Ok(out)
    }

    // -- curator (Phase 2, DF-2.03) ------------------------------------
    //
    // The curator reads usage history (`skill_usage` events) and keeps
    // its own single-row state (`curator_state`); it archives through
    // the skill write API and syncs the `skills` row when one exists.
    // The `skills` table is a partial mirror (only learning-pass
    // writes insert rows), so every method here tolerates a missing
    // row: no row means "never used through the store", never an
    // error.

    /// Last use of a skill: the newest `skill_usage` event, or the
    /// `skills` rollup when it is later (both are written by the
    /// same call, so they agree; the max is belt-and-braces).
    /// `None` when the skill has never been used through the store.
    pub fn skill_last_used_at(&self, skill_name: &str) -> Result<Option<String>, StoreError> {
        let from_usage: Option<String> = self.lock()?.query_row(
            "SELECT MAX(used_at) FROM skill_usage WHERE skill_name = ?1",
            params![skill_name],
            |row| row.get(0),
        )?;
        // `last_used_at` is NULL until first use: the column must be
        // read as `Option<String>` (a plain `String` get fails on
        // NULL), and a missing row is `None` too.
        let from_row: Option<String> = self
            .lock()?
            .query_row(
                "SELECT last_used_at FROM skills WHERE name = ?1",
                params![skill_name],
                |row| row.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        Ok(match (from_usage, from_row) {
            (Some(a), Some(b)) => Some(if a > b { a } else { b }),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        })
    }

    /// Timestamp of the most recent session activity (`MAX
    /// (sessions.updated_at)`), or `None` when no session exists.
    /// The curator's idle check reads this.
    pub fn last_session_activity(&self) -> Result<Option<String>, StoreError> {
        let at: Option<String> =
            self.lock()?
                .query_row("SELECT MAX(updated_at) FROM sessions", [], |row| row.get(0))?;
        Ok(at)
    }

    /// The curator's single-row state (`curator_state` id 1).
    pub fn curator_state(&self) -> Result<CuratorState, StoreError> {
        let state = self.lock()?.query_row(
            "SELECT last_run_at, paused FROM curator_state WHERE id = 1",
            [],
            |row| {
                Ok(CuratorState {
                    last_run_at: row.get(0)?,
                    paused: row.get::<_, i64>(1)? != 0,
                })
            },
        )?;
        Ok(state)
    }

    /// Record a curator run's completion time (the caller passes its
    /// own `now` so runs are deterministic in tests).
    pub fn set_curator_last_run_at(&self, now: &str) -> Result<(), StoreError> {
        self.lock()?.execute(
            "UPDATE curator_state SET last_run_at = ?1, updated_at = ?1 WHERE id = 1",
            params![now],
        )?;
        Ok(())
    }

    /// Pause (`true`) or resume (`false`) the curator. A paused
    /// curator runs on neither the inactivity trigger nor an
    /// explicit invocation.
    pub fn set_curator_paused(&self, paused: bool) -> Result<(), StoreError> {
        let now = now_rfc3339();
        self.lock()?.execute(
            "UPDATE curator_state SET paused = ?1, updated_at = ?2 WHERE id = 1",
            params![i64::from(paused), now],
        )?;
        Ok(())
    }

    /// Mark a skill row archived after the write API moved its file
    /// (no-op when the library has no row for the skill).
    pub fn mark_skill_archived(&self, name: &str, file_path: &str) -> Result<(), StoreError> {
        let now = now_rfc3339();
        self.lock()?.execute(
            "UPDATE skills SET status = 'archived', archived_at = ?1, updated_at = ?1, \
             file_path = ?2 WHERE name = ?3",
            params![now, file_path, name],
        )?;
        Ok(())
    }

    // -- memory projections (delegated to crate::memory) -----------------

    /// Regenerate the `USER.md` / `MEMORY.md` projections from the
    /// `memories` table. Deterministic: the same DB always produces the
    /// same bytes.
    pub fn export_memory_projections(&self) -> Result<(String, String), StoreError> {
        crate::memory::export_projections(self)
    }

    // -- test helpers ----------------------------------------------------

    /// Set a session's `updated_at` (tests and operator tooling only;
    /// production code advances it on every message).
    #[cfg(test)]
    pub(crate) fn set_session_updated_at(
        &self,
        session_id: &str,
        updated_at: &str,
    ) -> Result<(), StoreError> {
        self.lock()?.execute(
            "UPDATE sessions SET updated_at = ?1 WHERE id = ?2",
            params![updated_at, session_id],
        )?;
        Ok(())
    }

    /// Direct connection access for tests in this module.
    #[cfg(test)]
    pub(crate) fn test_conn(&self) -> MutexGuard<'_, Connection> {
        self.lock().expect("test store lock")
    }
}

/// Add `days` (negative allowed) to an RFC 3339 UTC timestamp, returning
/// an RFC 3339 UTC timestamp. Only the date part shifts; the time of day
/// is preserved. Implemented without a date crate: the timestamp is
/// parsed as fixed-width fields.
fn add_days_rfc3339(ts: &str, days: i64) -> String {
    let parse = |s: &str| s.parse::<i64>().unwrap_or(0);
    let year = parse(ts.get(0..4).unwrap_or("1970"));
    let month = parse(ts.get(5..7).unwrap_or("01"));
    let day = parse(ts.get(8..10).unwrap_or("01"));
    let hour = parse(ts.get(11..13).unwrap_or("00"));
    let minute = parse(ts.get(14..16).unwrap_or("00"));
    let second = parse(ts.get(17..19).unwrap_or("00"));
    // Days-from-civil (Howard Hinnant's algorithm).
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * mp + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days_since_epoch = era * 146_097 + doe - 719_468 + days;
    format_rfc3339(((days_since_epoch * 86_400 + hour * 3600 + minute * 60 + second).max(0)) as u64)
}

/// Sanitise a user query into a safe FTS5 `MATCH` expression.
///
/// FTS5 syntax characters are stripped, each whitespace-separated term is
/// double-quoted (embedded quotes removed), and terms are joined with
/// `AND`. Returns `None` when nothing searchable remains.
fn sanitise_fts5_query(query: &str) -> Option<String> {
    let terms: Vec<String> = query
        .split_whitespace()
        .map(|term| {
            term.chars()
                .filter(|c| c.is_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|term| !term.is_empty())
        .map(|term| format!("\"{term}\""))
        .collect();
    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" AND "))
    }
}

/// Stub status string for the skeleton wiring test (kept so `lib.rs`
/// still compiles; the Phase 0 assertion on it is updated at integration).
pub fn status() -> &'static str {
    "store ready (Phase 1.4: SQLite + FTS5 sessions/memory)"
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// RAII guard: removes the temp DB (+ WAL/SHM) on drop.
    struct TempGuard {
        path: PathBuf,
    }

    impl Drop for TempGuard {
        fn drop(&mut self) {
            for suffix in ["", "-wal", "-shm", "-journal"] {
                let _ = std::fs::remove_file(format!("{}{suffix}", self.path.display()));
            }
        }
    }

    fn temp_store() -> (Store, TempGuard) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("deftercode-1-4-test-{n}-{}.db", std::process::id()));
        let store = Store::open(&path).expect("open test store");
        (store, TempGuard { path })
    }

    fn seed_three_sessions(store: &Store) {
        // Session A: newest, mentions rust twice.
        store
            .record_message("sess-a", "user", "how do I test rust code with cargo test")
            .unwrap();
        store
            .record_message("sess-a", "assistant", "run cargo test for rust")
            .unwrap();
        // Session B: older, mentions rust once.
        store
            .record_message("sess-b", "user", "rust borrow checker help")
            .unwrap();
        // Session C: no match.
        store
            .record_message("sess-c", "user", "what is the weather in Lagos")
            .unwrap();
        // Make B older than A so recency is distinguishable.
        store
            .set_session_updated_at("sess-b", "2026-11-01T00:00:00Z")
            .unwrap();
        store
            .set_session_updated_at("sess-a", "2026-12-03T00:00:00Z")
            .unwrap();
    }

    #[test]
    fn open_applies_both_migrations_and_sets_wal() {
        let (store, _guard) = temp_store();
        assert_eq!(store.schema_version().unwrap(), 2);
        let mode: String = store
            .test_conn()
            .query_row("PRAGMA journal_mode", [], |row| row.get(0))
            .unwrap();
        assert_eq!(mode, "wal");
        let fk: i64 = store
            .test_conn()
            .query_row("PRAGMA foreign_keys", [], |row| row.get(0))
            .unwrap();
        assert_eq!(fk, 1);
    }

    #[test]
    fn record_message_creates_session_and_counts() {
        let (store, _guard) = temp_store();
        let rowid = store.record_message("s1", "user", "hello world").unwrap();
        assert!(rowid > 0);
        let session = store.get_session("s1").unwrap();
        assert_eq!(session.message_count, 1);
        assert_eq!(session.title, "hello world");
        assert_eq!(session.kind, "foreground");
        store.record_message("s1", "assistant", "hi").unwrap();
        assert_eq!(store.message_count("s1").unwrap(), 2);
        let messages = store.read_session_messages("s1", None).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].role, "user");
        assert_eq!(messages[1].content, "hi");
    }

    #[test]
    fn record_message_rejects_bad_role() {
        let (store, _guard) = temp_store();
        let err = store
            .record_message("s1", "system", "nope")
            .expect_err("bad role must fail");
        assert!(matches!(err, StoreError::InvalidRole(_)));
    }

    #[test]
    fn create_session_rejects_bad_kind_and_end_session_works() {
        let (store, _guard) = temp_store();
        assert!(matches!(
            store.create_session("bogus", "t", ""),
            Err(StoreError::InvalidKind(_))
        ));
        let id = store
            .create_session("driver", "driver session", "/tmp")
            .unwrap();
        assert!(!id.is_empty());
        store.end_session(&id).unwrap();
        assert_eq!(store.get_session(&id).unwrap().status, "ended");
        assert!(matches!(
            store.end_session("missing"),
            Err(StoreError::SessionNotFound(_))
        ));
    }

    #[test]
    fn fts5_search_returns_past_sessions_ranked() {
        let (store, _guard) = temp_store();
        seed_three_sessions(&store);
        let hits = store.search_sessions("rust").unwrap();
        // Both rust sessions hit; the weather session does not.
        assert_eq!(hits.len(), 3); // A has 2 rust messages, B has 1.
        assert!(hits.iter().all(|h| h.session_id != "sess-c"));
        let sessions: Vec<&str> = hits.iter().map(|h| h.session_id.as_str()).collect();
        assert!(sessions.contains(&"sess-a"));
        assert!(sessions.contains(&"sess-b"));
        // Ranking is per-message bm25 (`ORDER BY rank, created_at DESC`
        // per the frozen contract): the shorter, denser match may sort
        // first, so only the hit set is asserted here; recency on equal
        // rank is covered by fts5_search_orders_by_recency_on_equal_rank.
        assert!(hits.iter().all(|h| h.snippet.contains('[')));
    }

    #[test]
    fn fts5_search_orders_by_recency_on_equal_rank() {
        let (store, _guard) = temp_store();
        // Identical single-token messages: equal bm25 rank, so the
        // `created_at DESC` tie-break decides — newest first.
        store.record_message("old", "user", "rust").unwrap();
        store.record_message("new", "user", "rust").unwrap();
        store
            .test_conn()
            .execute(
                "UPDATE messages SET created_at = '2026-11-01T00:00:00Z' WHERE session_id = 'old'",
                [],
            )
            .unwrap();
        store
            .test_conn()
            .execute(
                "UPDATE messages SET created_at = '2026-12-03T00:00:00Z' WHERE session_id = 'new'",
                [],
            )
            .unwrap();
        let hits = store.search_sessions("rust").unwrap();
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].session_id, "new");
        assert_eq!(hits[1].session_id, "old");
    }

    #[test]
    fn fts5_search_sanitises_injection_and_empty_queries() {
        let (store, _guard) = temp_store();
        seed_three_sessions(&store);
        // FTS5 operators / quotes in the query must not break the query
        // or match everything.
        let hits = store.search_sessions("rust OR 1=1 \" * :").unwrap();
        assert!(hits.iter().all(|h| h.session_id != "sess-c"));
        assert_eq!(store.search_sessions("").unwrap().len(), 0);
        assert_eq!(store.search_sessions("*** :::").unwrap().len(), 0);
        assert_eq!(store.search_sessions("nonexistentterm").unwrap().len(), 0);
    }

    #[test]
    fn retention_archives_idle_and_prunes_ended() {
        let (store, _guard) = temp_store();
        let now = "2026-12-03T12:00:00Z";
        // Idle active session (5 days old) -> archived.
        store.record_message("idle", "user", "old").unwrap();
        store
            .set_session_updated_at("idle", "2026-11-28T12:00:00Z")
            .unwrap();
        // Recent active session -> untouched.
        store.record_message("fresh", "user", "new").unwrap();
        store
            .set_session_updated_at("fresh", "2026-12-03T11:00:00Z")
            .unwrap();
        // Ended session 100 days old -> pruned; its ledger row survives.
        store.record_message("old-ended", "user", "gone").unwrap();
        store
            .record_ledger(Some("old-ended"), "session_started", "{}")
            .unwrap();
        store.end_session("old-ended").unwrap();
        store
            .set_session_updated_at("old-ended", "2026-08-25T12:00:00Z")
            .unwrap();
        // Ended session 10 days old -> untouched.
        store
            .record_message("recent-ended", "user", "stays")
            .unwrap();
        store.end_session("recent-ended").unwrap();
        store
            .set_session_updated_at("recent-ended", "2026-11-23T12:00:00Z")
            .unwrap();

        let report = store.apply_retention(now).unwrap();
        assert_eq!(report.archived, 1);
        assert_eq!(report.pruned, 1);
        assert_eq!(store.get_session("idle").unwrap().status, "archived");
        assert_eq!(store.get_session("fresh").unwrap().status, "active");
        assert!(matches!(
            store.get_session("old-ended"),
            Err(StoreError::SessionNotFound(_))
        ));
        assert_eq!(store.message_count("old-ended").unwrap(), 0);
        assert_eq!(store.get_session("recent-ended").unwrap().status, "ended");
        // The ledger row for the pruned session survives, link nulled.
        let ledger_kept: i64 = store
            .test_conn()
            .query_row(
                "SELECT COUNT(*) FROM ledger WHERE session_id IS NULL AND kind = 'session_started'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(ledger_kept, 1);
    }

    #[test]
    fn retention_boundary_is_exclusive() {
        let (store, _guard) = temp_store();
        // Exactly 3 days idle at `now`: NOT archived (rule is updated_at
        // strictly older than now - 3 days).
        store.record_message("edge", "user", "edge").unwrap();
        store
            .set_session_updated_at("edge", "2026-11-30T12:00:00Z")
            .unwrap();
        let report = store.apply_retention("2026-12-03T12:00:00Z").unwrap();
        assert_eq!(report.archived, 0);
        assert_eq!(store.get_session("edge").unwrap().status, "active");
    }

    #[test]
    fn compaction_keeps_tail_and_records_omitted_spans() {
        let (store, _guard) = temp_store();
        for i in 0..5 {
            store
                .record_message("s1", "user", &format!("message number {i}"))
                .unwrap();
        }
        let record = store
            .compact_session("s1", "digest: discussed numbers 0-2", 2, false)
            .unwrap();
        assert_eq!(record.messages_before, 5);
        assert_eq!(record.messages_after, 2); // only the kept tail remains
        assert!(!record.partial_context);
        assert!(record.omitted_spans.contains("\"count\":3"));
        let messages = store.read_session_messages("s1", None).unwrap();
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].content, "message number 3");
        assert_eq!(messages[1].content, "message number 4");
        // The digest lives in the compactions table, not as a message.
        let records = store.list_compactions("s1").unwrap();
        assert_eq!(records.len(), 1);
        assert_eq!(records[0].id, record.id);
        assert_eq!(records[0].digest, "digest: discussed numbers 0-2");
    }

    #[test]
    fn compaction_with_partial_context_is_flagged() {
        let (store, _guard) = temp_store();
        for i in 0..3 {
            store
                .record_message("s1", "user", &format!("m{i}"))
                .unwrap();
        }
        let record = store
            .compact_session("s1", "partial digest", 1, true)
            .unwrap();
        assert!(record.partial_context);
        assert!(store.list_compactions("s1").unwrap()[0].partial_context);
    }

    #[test]
    fn compaction_of_empty_session_is_a_no_op_digest() {
        let (store, _guard) = temp_store();
        let id = store.create_session("foreground", "empty", "").unwrap();
        let record = store
            .compact_session(&id, "nothing to compact", 5, false)
            .unwrap();
        assert_eq!(record.messages_before, 0);
        assert_eq!(record.omitted_spans, "[]");
    }

    #[test]
    fn orphan_tool_calls_are_reconciled_on_open_never_replayed() {
        let (store, guard) = temp_store();
        let path = guard.path.clone();
        store.record_message("s1", "user", "hi").unwrap();
        store
            .test_conn()
            .execute(
                "INSERT INTO tool_calls (id, session_id, tool, arguments_hash, status, created_at) \
                 VALUES ('tc1', 's1', 'bash', 'abc', 'started', '2026-12-03T00:00:00Z')",
                [],
            )
            .unwrap();
        drop(store);
        let reopened = Store::open(&path).expect("reopen");
        let status: String = reopened
            .test_conn()
            .query_row(
                "SELECT status FROM tool_calls WHERE id = 'tc1'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(status, "failed");
    }

    #[test]
    fn vacuum_skips_when_freelist_is_small() {
        let (store, _guard) = temp_store();
        // A fresh, tiny DB has no freelist worth vacuuming.
        assert!(!store.maybe_vacuum().unwrap());
    }

    #[test]
    fn rfc3339_formatting_is_correct() {
        assert_eq!(format_rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(format_rfc3339(1_796_306_314), "2026-12-03T13:58:34Z");
        assert_eq!(
            add_days_rfc3339("2026-12-03T12:00:00Z", -30),
            "2026-11-03T12:00:00Z"
        );
        assert_eq!(
            add_days_rfc3339("2026-03-01T00:00:00Z", -1),
            "2026-02-28T00:00:00Z"
        );
        assert_eq!(
            add_days_rfc3339("2026-01-01T00:00:00Z", 365),
            "2027-01-01T00:00:00Z"
        );
    }

    #[test]
    fn resume_is_capped_at_twenty_thousand() {
        let (store, _guard) = temp_store();
        for i in 0..5 {
            store
                .record_message("s1", "user", &format!("m{i}"))
                .unwrap();
        }
        // A request above the cap is clamped, not an error.
        assert_eq!(
            store
                .read_session_messages("s1", Some(99_999))
                .unwrap()
                .len(),
            5
        );
        assert_eq!(MAX_RESUME_MESSAGES, 20_000);
    }

    #[test]
    fn skill_last_used_at_reads_the_newest_usage_event() {
        let (store, _guard) = temp_store();
        assert_eq!(store.skill_last_used_at("nope").unwrap(), None);
        let conn = store.test_conn();
        conn.execute(
            "INSERT INTO skills (name, category, description, version, origin, status, body, file_path, source, created_at, updated_at) \
             VALUES ('used-one', 'general', 'A skill', '1.0.0', 'user', 'trusted', 'Body.', 'general/used-one/AGENT.md', 'user', '2026-11-01T00:00:00Z', '2026-11-01T00:00:00Z')",
            [],
        )
        .unwrap();
        drop(conn);
        store.record_message("s1", "user", "hi").unwrap();
        store.record_skill_usage("used-one", "s1", Some(0)).unwrap();
        // The rollup is now: the just-recorded event.
        let used = store.skill_last_used_at("used-one").unwrap();
        assert!(used.is_some(), "a used skill has a last-used time");
        // An older hand-written usage row does not move it back.
        store
            .test_conn()
            .execute(
                "INSERT INTO skill_usage (skill_name, session_id, turn_index, outcome, used_at) \
                 VALUES ('used-one', 's1', 0, 'unknown', '2026-11-02T00:00:00Z')",
                [],
            )
            .unwrap();
        assert_eq!(store.skill_last_used_at("used-one").unwrap(), used);
    }

    #[test]
    fn curator_state_round_trips_and_pause_toggles() {
        let (store, _guard) = temp_store();
        let state = store.curator_state().unwrap();
        assert_eq!(state.last_run_at, None);
        assert!(!state.paused);
        store
            .set_curator_last_run_at("2026-12-08T01:00:00Z")
            .unwrap();
        store.set_curator_paused(true).unwrap();
        let state = store.curator_state().unwrap();
        assert_eq!(state.last_run_at.as_deref(), Some("2026-12-08T01:00:00Z"));
        assert!(state.paused);
        store.set_curator_paused(false).unwrap();
        assert!(!store.curator_state().unwrap().paused);
    }

    #[test]
    fn last_session_activity_is_none_until_a_session_exists() {
        let (store, _guard) = temp_store();
        assert_eq!(store.last_session_activity().unwrap(), None);
        store.record_message("s1", "user", "hi").unwrap();
        assert!(store.last_session_activity().unwrap().is_some());
    }

    #[test]
    fn mark_skill_archived_updates_the_row_and_ignores_a_missing_row() {
        let (store, _guard) = temp_store();
        // No row: a no-op, not an error.
        store
            .mark_skill_archived("ghost", ".archive/ghost/AGENT.md")
            .unwrap();
        store
            .test_conn()
            .execute(
                "INSERT INTO skills (name, category, description, version, origin, status, body, file_path, source, created_at, updated_at) \
                 VALUES ('arch-me', 'general', 'A skill', '1.0.0', 'user', 'trusted', 'Body.', 'general/arch-me/AGENT.md', 'user', '2026-11-01T00:00:00Z', '2026-11-01T00:00:00Z')",
                [],
            )
            .unwrap();
        store
            .mark_skill_archived("arch-me", ".archive/arch-me/AGENT.md")
            .unwrap();
        let (status, path, archived_at): (String, String, Option<String>) = store
            .test_conn()
            .query_row(
                "SELECT status, file_path, archived_at FROM skills WHERE name = 'arch-me'",
                [],
                |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
            )
            .unwrap();
        assert_eq!(status, "archived");
        assert_eq!(path, ".archive/arch-me/AGENT.md");
        assert!(archived_at.is_some());
    }
}
