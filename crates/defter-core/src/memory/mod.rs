//! Capped memory of Peter and the box — Phase 1 slice 1.4 (storage only).
//!
//! The store of record is SQLite (`memories` table: id, scope
//! `user | box`, text, origin, created / updated). `MEMORY.md` / `USER.md`
//! are **exported projections**, regenerated from the DB, never
//! hand-edited as the store of record (plan §3.2).
//!
//! Caps (plan §3.2, char caps because char counts are
//! model-independent), enforced **in code, never in a prompt**:
//! `USER.md` ≤ **1,375 chars**, `MEMORY.md` ≤ **2,200 chars**. A write
//! that would exceed its cap is **rejected with an explicit error that
//! records what was omitted — never silently truncated**. Consolidation
//! (merging entries into denser versions at 80% full) is a learning-pass
//! job (Phase 2); this module reports when a scope needs it.
//!
//! What this module does NOT do: decide what a memory should say, run a
//! learning pass, or curate. Storage only.

use rusqlite::params;

use crate::store::{Store, StoreError, migrations, now_rfc3339};

/// Cap for the `USER.md` projection (who Peter is), in chars.
pub const USER_MD_CAP_CHARS: usize = 1_375;
/// Cap for the `MEMORY.md` projection (facts about Peter + the box), in chars.
pub const MEMORY_MD_CAP_CHARS: usize = 2_200;
/// Maximum chars in a single `memories` row (enforced by the v1 DB
/// `CHECK` as well as here).
pub const MEMORY_ENTRY_MAX_CHARS: usize = 500;
/// At this fraction of a cap, the scope needs consolidation (plan §3.2).
pub const CONSOLIDATION_THRESHOLD: f64 = 0.80;

/// A memory scope. `User` = who Peter is (cap 1,375); `Box` = facts
/// about the machine (cap 2,200).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryScope {
    /// Who Peter is → the `USER.md` projection.
    User,
    /// Facts about Peter + the box → the `MEMORY.md` projection.
    Box,
}

impl MemoryScope {
    /// The scope string stored in the DB (`user` / `box`).
    pub fn as_str(self) -> &'static str {
        match self {
            MemoryScope::User => "user",
            MemoryScope::Box => "box",
        }
    }

    /// The cap for this scope's projection, in chars.
    pub fn cap_chars(self) -> usize {
        match self {
            MemoryScope::User => USER_MD_CAP_CHARS,
            MemoryScope::Box => MEMORY_MD_CAP_CHARS,
        }
    }

    /// The projection file name for this scope.
    pub fn projection_name(self) -> &'static str {
        match self {
            MemoryScope::User => "USER.md",
            MemoryScope::Box => "MEMORY.md",
        }
    }
}

/// One row of the `memories` table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryEntry {
    /// Row id.
    pub id: i64,
    /// `user` | `box`.
    pub scope: MemoryScope,
    /// One memory entry, ≤ 500 chars.
    pub text: String,
    /// `user` | `agent` | `system`. `agent` rows are learning-pass
    /// writes; `system` rows are seeded facts.
    pub origin: String,
    /// RFC 3339 UTC.
    pub created_at: String,
    /// RFC 3339 UTC.
    pub updated_at: String,
}

/// Origin values for memory writes.
pub mod origin {
    /// Written by the user (or by Peter-approved human input).
    pub const USER: &str = "user";
    /// Written by a learning pass.
    pub const AGENT: &str = "agent";
    /// Seeded fact (approved seed, or a box fact recorded at setup).
    pub const SYSTEM: &str = "system";
}

/// Outcome of loading the approved seed into the store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedReport {
    /// True when the seed was already loaded (same hashes) and nothing
    /// was inserted.
    pub already_seeded: bool,
    /// Entries inserted into scope `user`.
    pub entries_user: usize,
    /// Entries inserted into scope `box`.
    pub entries_box: usize,
}

/// The approved seed files, embedded verbatim at compile time.
/// Read-only: this module never writes to `seed/`.
const SEED_USER_MD: &str = include_str!("../../../../seed/USER.md");
const SEED_MEMORY_MD: &str = include_str!("../../../../seed/MEMORY.md");

/// Render a scope's entries as its projection text.
///
/// Canonical format: entries in `id` order, joined with a blank line,
/// trailing newline when non-empty; empty scope renders as `""`.
/// Deterministic — the same DB always produces the same bytes.
pub fn render_projection(entries: &[MemoryEntry]) -> String {
    if entries.is_empty() {
        return String::new();
    }
    let mut out = String::new();
    for (i, entry) in entries.iter().enumerate() {
        if i > 0 {
            out.push_str("\n\n");
        }
        out.push_str(&entry.text);
    }
    out.push('\n');
    out
}

/// Projected char count of an entry list in the canonical format
/// (entries joined with blank lines, trailing newline when non-empty).
fn projected_chars(entries: &[String]) -> usize {
    if entries.is_empty() {
        0
    } else {
        entries.iter().map(|e| e.chars().count()).sum::<usize>() + 2 * (entries.len() - 1) + 1
    }
}

/// List a scope's entries, oldest first.
pub fn list_memories(store: &Store, scope: MemoryScope) -> Result<Vec<MemoryEntry>, StoreError> {
    let conn = store.lock()?;
    let mut stmt = conn.prepare(
        "SELECT id, scope, text, origin, created_at, updated_at FROM memories \
         WHERE scope = ?1 ORDER BY id ASC",
    )?;
    let rows = stmt.query_map(params![scope.as_str()], |row| {
        let scope_str: String = row.get(1)?;
        Ok(MemoryEntry {
            id: row.get(0)?,
            scope: if scope_str == "box" {
                MemoryScope::Box
            } else {
                MemoryScope::User
            },
            text: row.get(2)?,
            origin: row.get(3)?,
            created_at: row.get(4)?,
            updated_at: row.get(5)?,
        })
    })?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

/// Current projected size of a scope, in chars (the exact length the
/// projection would have, separators included).
pub fn projected_size_chars(store: &Store, scope: MemoryScope) -> Result<usize, StoreError> {
    let entries = list_memories(store, scope)?;
    Ok(render_projection(&entries).chars().count())
}

/// True when a scope is at or past 80% of its cap and needs
/// consolidation (a learning-pass job, not a live rewrite).
pub fn needs_consolidation(store: &Store, scope: MemoryScope) -> Result<bool, StoreError> {
    let size = projected_size_chars(store, scope)?;
    Ok(size as f64 >= CONSOLIDATION_THRESHOLD * scope.cap_chars() as f64)
}

/// Add one memory entry.
///
/// Enforced in code, never in a prompt:
/// * a single entry over 500 chars is rejected;
/// * a write that would push the scope's projection over its cap is
///   rejected with `StoreError::CapExceeded`, which records the omitted
///   text — the write is never silently truncated, and the existing
///   entries are left untouched.
pub fn add_memory(
    store: &Store,
    scope: MemoryScope,
    text: &str,
    origin: &str,
) -> Result<MemoryEntry, StoreError> {
    let text_chars = text.chars().count();
    if text_chars > MEMORY_ENTRY_MAX_CHARS {
        return Err(StoreError::CapExceeded {
            scope: format!("{} entry", scope.projection_name()),
            current: 0,
            attempted: text_chars,
            projected: text_chars,
            cap: MEMORY_ENTRY_MAX_CHARS,
            omitted: text.chars().take(200).collect(),
        });
    }
    if text.trim().is_empty() {
        return Err(StoreError::CapExceeded {
            scope: scope.projection_name().to_string(),
            current: projected_size_chars(store, scope).unwrap_or(0),
            attempted: 0,
            projected: projected_size_chars(store, scope).unwrap_or(0),
            cap: scope.cap_chars(),
            omitted: "(empty memory entry)".to_string(),
        });
    }
    let current = projected_size_chars(store, scope)?;
    // Projected size after adding this entry, in the canonical format:
    // existing entries + separator ("\n\n", only when non-empty) + text
    // + trailing newline (only when the projection was empty before).
    let projected = if current == 0 {
        text_chars + 1
    } else {
        current + 2 + text_chars
    };
    if projected > scope.cap_chars() {
        return Err(StoreError::CapExceeded {
            scope: scope.projection_name().to_string(),
            current,
            attempted: text_chars,
            projected,
            cap: scope.cap_chars(),
            omitted: text.chars().take(200).collect(),
        });
    }
    let now = now_rfc3339();
    let conn = store.lock()?;
    conn.execute(
        "INSERT INTO memories (scope, text, origin, created_at, updated_at) \
         VALUES (?1, ?2, ?3, ?4, ?4)",
        params![scope.as_str(), text, origin, now],
    )?;
    let id = conn.last_insert_rowid();
    Ok(MemoryEntry {
        id,
        scope,
        text: text.to_string(),
        origin: origin.to_string(),
        created_at: now.clone(),
        updated_at: now,
    })
}

/// Delete one memory entry by id. Returns `true` when a row was deleted.
pub fn delete_memory(store: &Store, id: i64) -> Result<bool, StoreError> {
    let conn = store.lock()?;
    let changed = conn.execute("DELETE FROM memories WHERE id = ?1", params![id])?;
    Ok(changed > 0)
}

/// Regenerate both projections from the DB: `(USER.md, MEMORY.md)`.
/// Used by `Store::export_memory_projections`.
pub fn export_projections(store: &Store) -> Result<(String, String), StoreError> {
    let user = render_projection(&list_memories(store, MemoryScope::User)?);
    let memory = render_projection(&list_memories(store, MemoryScope::Box)?);
    Ok((user, memory))
}

/// Load the APPROVED seed (`seed/USER.md`, `seed/MEMORY.md`) into the
/// `memories` table on first open. Idempotent: a `seed_state` row records
/// the hashes of the seed files loaded; a second call with the same seed
/// inserts nothing. If the seed files changed since they were loaded,
/// seeding refuses (`StoreError::SeedChanged`) — a changed seed is a
/// human decision, not something to silently re-apply.
///
/// Seed paragraphs are split into ≤ 500-char entries at sentence
/// boundaries (see [`split_into_entries`]). The projection regenerated
/// from the DB is therefore a re-flowed rendering of the seed files,
/// not a byte-identical copy: entries are joined with blank lines.
/// The DB is the store of record; the file text is the source the seed
/// was loaded from.
///
/// The `MEMORY.md` seed file opens with a draft note ("Facts about
/// Peter and this box (draft projections …)"); that note is metadata
/// about the seed, not a fact, and is skipped on load.
pub fn seed_memories(store: &Store) -> Result<SeedReport, StoreError> {
    seed_memories_from_text(store, SEED_USER_MD, SEED_MEMORY_MD)
}

/// `seed_memories` with explicit file contents (the embedded seed is
/// used by [`seed_memories`]; tests use this form with synthetic text).
pub fn seed_memories_from_text(
    store: &Store,
    user_md: &str,
    memory_md: &str,
) -> Result<SeedReport, StoreError> {
    let user_sha = migrations::sha256_hex(user_md);
    let memory_sha = migrations::sha256_hex(memory_md);
    let conn = store.lock()?;
    let existing: Option<(String, String)> = conn
        .query_row(
            "SELECT user_md_sha256, memory_md_sha256 FROM seed_state WHERE id = 1",
            [],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .ok();
    if let Some((old_user, old_memory)) = existing {
        if old_user == user_sha && old_memory == memory_sha {
            let (entries_user, entries_box) = count_seed_entries(&conn)?;
            return Ok(SeedReport {
                already_seeded: true,
                entries_user,
                entries_box,
            });
        }
        return Err(StoreError::SeedChanged(format!(
            "seed_state records user sha {old_user} / memory sha {old_memory}, \
             but the supplied seed hashes to {user_sha} / {memory_sha}"
        )));
    }
    let user_entries = split_into_entries(user_md);
    let box_entries = split_into_entries(memory_md);
    // The seed itself must fit the caps: refuse a seed that would load
    // an over-cap projection rather than storing it and breaking the
    // invariant every other write upholds.
    for (scope, entries) in [
        (MemoryScope::User, &user_entries),
        (MemoryScope::Box, &box_entries),
    ] {
        let projected = projected_chars(entries);
        if projected > scope.cap_chars() {
            return Err(StoreError::CapExceeded {
                scope: scope.projection_name().to_string(),
                current: 0,
                attempted: projected,
                projected,
                cap: scope.cap_chars(),
                omitted: format!("seed would load {} entries", entries.len()),
            });
        }
    }
    let now = now_rfc3339();
    // All-or-nothing: entries + seed_state in one transaction, so a
    // failure mid-seed leaves "not seeded" instead of a half-loaded seed.
    let mut conn = conn;
    let tx = conn.transaction()?;
    for text in &user_entries {
        tx.execute(
            "INSERT INTO memories (scope, text, origin, created_at, updated_at) \
             VALUES ('user', ?1, 'system', ?2, ?2)",
            params![text, now],
        )?;
    }
    for text in &box_entries {
        tx.execute(
            "INSERT INTO memories (scope, text, origin, created_at, updated_at) \
             VALUES ('box', ?1, 'system', ?2, ?2)",
            params![text, now],
        )?;
    }
    tx.execute(
        "INSERT INTO seed_state (id, user_md_sha256, memory_md_sha256, seeded_at, \
         entries_user, entries_box) VALUES (1, ?1, ?2, ?3, ?4, ?5)",
        params![
            user_sha,
            memory_sha,
            now,
            user_entries.len() as i64,
            box_entries.len() as i64
        ],
    )?;
    tx.commit()?;
    Ok(SeedReport {
        already_seeded: false,
        entries_user: user_entries.len(),
        entries_box: box_entries.len(),
    })
}

/// Count the seed-loaded entries recorded in `seed_state`.
fn count_seed_entries(conn: &rusqlite::Connection) -> Result<(usize, usize), StoreError> {
    let (user, boxed): (i64, i64) = conn.query_row(
        "SELECT entries_user, entries_box FROM seed_state WHERE id = 1",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    Ok((user as usize, boxed as usize))
}

/// Split projection text into ≤ 500-char memory entries.
///
/// Paragraphs (blank-line separated) are split at sentence boundaries
/// and accumulated into entries of at most 500 chars; a single sentence
/// longer than 500 chars is hard-split at word boundaries. Empty
/// paragraphs are dropped. The seed file's draft-note paragraph
/// (containing "draft projections") is skipped: it is metadata about
/// the seed, not a memory.
pub fn split_into_entries(text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    for paragraph in text.split("\n\n") {
        let paragraph = paragraph.trim();
        if paragraph.is_empty() || paragraph.contains("draft projections") {
            continue;
        }
        // Normalise intra-paragraph line breaks to spaces.
        let paragraph = paragraph.replace('\n', " ");
        // Entries never span paragraphs: only merge into entries created
        // inside this paragraph (`paragraph_start..`).
        let paragraph_start = entries.len();
        for sentence in split_sentences(&paragraph) {
            let sentence = sentence.trim();
            if sentence.is_empty() {
                continue;
            }
            if sentence.chars().count() > MEMORY_ENTRY_MAX_CHARS {
                entries.extend(split_long_sentence(sentence));
                continue;
            }
            let fits = entries.len() > paragraph_start
                && entries.last().is_some_and(|last| {
                    last.chars().count() + 1 + sentence.chars().count() <= MEMORY_ENTRY_MAX_CHARS
                });
            if fits {
                entries.last_mut().expect("checked above").push(' ');
                entries
                    .last_mut()
                    .expect("checked above")
                    .push_str(sentence);
            } else {
                entries.push(sentence.to_string());
            }
        }
    }
    entries
}

/// Split text into sentences, keeping the trailing `.` / `?` / `!`.
fn split_sentences(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        current.push(c);
        if matches!(c, '.' | '?' | '!') {
            // A sentence ends at punctuation followed by whitespace or
            // end of text; "v1.0" style abbreviations keep going.
            match chars.peek() {
                None => {
                    out.push(std::mem::take(&mut current));
                }
                Some(next) if next.is_whitespace() => {
                    out.push(std::mem::take(&mut current));
                }
                _ => {}
            }
        }
    }
    if !current.trim().is_empty() {
        out.push(current);
    }
    out
}

/// Hard-split one over-long sentence at word boundaries into ≤ 500-char
/// pieces. A single word longer than the cap is cut mid-word (never
/// dropped, never silently truncated — the pieces rejoin exactly).
fn split_long_sentence(sentence: &str) -> Vec<String> {
    let mut pieces = Vec::new();
    let mut current = String::new();
    for word in sentence.split_whitespace() {
        if !current.is_empty()
            && current.chars().count() + 1 + word.chars().count() > MEMORY_ENTRY_MAX_CHARS
        {
            pieces.push(std::mem::take(&mut current));
        }
        if word.chars().count() > MEMORY_ENTRY_MAX_CHARS {
            // Cut the word itself into cap-sized chunks.
            let mut rest = word;
            while rest.chars().count() > MEMORY_ENTRY_MAX_CHARS {
                let (head, tail) = split_at_char(rest, MEMORY_ENTRY_MAX_CHARS);
                if !current.is_empty() {
                    pieces.push(std::mem::take(&mut current));
                }
                pieces.push(head.to_string());
                rest = tail;
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(rest);
        } else {
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

/// Split `s` after `n` chars, returning (head, tail).
fn split_at_char(s: &str, n: usize) -> (&str, &str) {
    let idx = s.char_indices().nth(n).map(|(i, _)| i).unwrap_or(s.len());
    s.split_at(idx)
}

/// Stub status string for the skeleton wiring test (kept so `lib.rs`
/// still compiles; the Phase 0 assertion on it is updated at integration).
pub fn status() -> &'static str {
    "memory ready (Phase 1.4: capped USER.md / MEMORY.md projections)"
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_store() -> (Store, std::path::PathBuf) {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let path =
            std::env::temp_dir().join(format!("deftercode-1-4-mem-{n}-{}.db", std::process::id()));
        let store = Store::open(&path).expect("open test store");
        (store, path)
    }

    fn drop_db(path: &std::path::Path) {
        for suffix in ["", "-wal", "-shm", "-journal"] {
            let _ = std::fs::remove_file(format!("{}{suffix}", path.display()));
        }
    }

    #[test]
    fn caps_are_enforced_and_over_cap_write_is_rejected_not_truncated() {
        let (store, path) = temp_store();
        // Fill the user scope to just under the cap with 500-char entries.
        let entry = "x".repeat(500);
        add_memory(&store, MemoryScope::User, &entry, origin::USER).unwrap();
        add_memory(&store, MemoryScope::User, &entry, origin::USER).unwrap();
        let size = projected_size_chars(&store, MemoryScope::User).unwrap();
        assert_eq!(size, 500 + 2 + 500 + 1); // entries + separator + newline
        assert!(size < USER_MD_CAP_CHARS);
        // A third 500-char entry would reach 1505 chars: rejected.
        let err = add_memory(&store, MemoryScope::User, &entry, origin::USER)
            .expect_err("over-cap write must be rejected");
        match &err {
            StoreError::CapExceeded {
                scope,
                current,
                projected,
                cap,
                omitted,
                ..
            } => {
                assert_eq!(scope, "USER.md");
                assert_eq!(*current, size);
                assert_eq!(*projected, 500 + 2 + 500 + 2 + 500 + 1);
                assert_eq!(*cap, USER_MD_CAP_CHARS);
                assert_eq!(omitted.chars().count(), 200);
            }
            other => panic!("wrong error: {other}"),
        }
        // Nothing was written: the scope still has exactly 2 entries.
        assert_eq!(list_memories(&store, MemoryScope::User).unwrap().len(), 2);
        // A small entry that fits is still accepted afterwards.
        add_memory(&store, MemoryScope::User, "small fact", origin::USER).unwrap();
        assert_eq!(list_memories(&store, MemoryScope::User).unwrap().len(), 3);
        drop_db(&path);
    }

    #[test]
    fn single_entry_over_500_chars_is_rejected() {
        let (store, path) = temp_store();
        let err = add_memory(&store, MemoryScope::Box, &"y".repeat(501), origin::USER)
            .expect_err("over-long entry must be rejected");
        assert!(matches!(err, StoreError::CapExceeded { .. }));
        assert_eq!(list_memories(&store, MemoryScope::Box).unwrap().len(), 0);
        drop_db(&path);
    }

    #[test]
    fn projections_regenerate_byte_identical_from_db() {
        let (store, path) = temp_store();
        add_memory(
            &store,
            MemoryScope::User,
            "Peter builds DefterCode.",
            origin::USER,
        )
        .unwrap();
        add_memory(
            &store,
            MemoryScope::Box,
            "The box runs Linux.",
            origin::SYSTEM,
        )
        .unwrap();
        let first = store.export_memory_projections().unwrap();
        let second = store.export_memory_projections().unwrap();
        assert_eq!(first, second);
        assert_eq!(first.0, "Peter builds DefterCode.\n");
        assert_eq!(first.1, "The box runs Linux.\n");
        // Reopening the same DB regenerates the identical projections.
        drop(store);
        let reopened = Store::open(&path).expect("reopen");
        assert_eq!(reopened.export_memory_projections().unwrap(), first);
        drop(reopened);
        drop_db(&path);
    }

    #[test]
    fn empty_scopes_export_empty() {
        let (store, path) = temp_store();
        assert_eq!(
            store.export_memory_projections().unwrap(),
            (String::new(), String::new())
        );
        drop_db(&path);
    }

    #[test]
    fn consolidation_threshold_flags_at_eighty_percent() {
        let (store, path) = temp_store();
        assert!(!needs_consolidation(&store, MemoryScope::User).unwrap());
        // 1,100 chars of user memory = 80% of 1,375.
        let entry = "z".repeat(500);
        add_memory(&store, MemoryScope::User, &entry, origin::USER).unwrap();
        add_memory(&store, MemoryScope::User, &entry, origin::USER).unwrap();
        add_memory(&store, MemoryScope::User, &"z".repeat(96), origin::USER).unwrap();
        assert!(needs_consolidation(&store, MemoryScope::User).unwrap());
        drop_db(&path);
    }

    #[test]
    fn seed_loads_approved_seed_within_caps_and_is_idempotent() {
        let (store, path) = temp_store();
        let report = seed_memories(&store).unwrap();
        assert!(!report.already_seeded);
        assert!(report.entries_user > 0);
        assert!(report.entries_box > 0);
        let (user, memory) = store.export_memory_projections().unwrap();
        // Seed content is within the caps (the seed files are 793 / 1,229
        // chars; chunking + blank-line joins stay under the caps).
        assert!(user.chars().count() <= USER_MD_CAP_CHARS);
        assert!(memory.chars().count() <= MEMORY_MD_CAP_CHARS);
        // Every seed sentence survives (re-flowed, not dropped).
        assert!(user.contains("Peter Archibong"));
        assert!(user.contains("Nigerian time"));
        assert!(memory.contains("DefterCode"));
        assert!(memory.contains("Africa/Lagos"));
        // The draft-note line is metadata, not a memory.
        assert!(!memory.contains("draft projections"));
        assert!(!memory.contains("correct any error before use"));
        // Second load inserts nothing.
        let second = seed_memories(&store).unwrap();
        assert!(second.already_seeded);
        assert_eq!(second.entries_user, report.entries_user);
        assert_eq!(second.entries_box, report.entries_box);
        assert_eq!(
            list_memories(&store, MemoryScope::User).unwrap().len(),
            report.entries_user
        );
        drop_db(&path);
    }

    #[test]
    fn seed_with_changed_text_is_refused() {
        let (store, path) = temp_store();
        seed_memories(&store).unwrap();
        let err = seed_memories_from_text(&store, "different user text", SEED_MEMORY_MD)
            .expect_err("changed seed must be refused");
        assert!(matches!(err, StoreError::SeedChanged(_)));
        drop_db(&path);
    }

    #[test]
    fn split_into_entries_never_exceeds_500_chars_or_drops_text() {
        let text =
            "First sentence here. ".repeat(40) + "\n\n" + &"A very long sentence ".repeat(60);
        let entries = split_into_entries(&text);
        assert!(entries.iter().all(|e| e.chars().count() <= 500));
        let joined = entries.join(" ");
        assert!(joined.contains("First sentence here."));
        assert!(joined.contains("A very long sentence"));
    }

    #[test]
    fn split_sentences_keeps_abbreviations_together() {
        let sentences = split_sentences("Rust 1.100.1 is pinned. So is v1.0.0.");
        assert_eq!(sentences.len(), 2);
        assert_eq!(sentences[0], "Rust 1.100.1 is pinned.");
    }
}
