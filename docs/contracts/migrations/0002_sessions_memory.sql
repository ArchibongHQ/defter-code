-- DefterCode SQLite schema — migration 0002_sessions_memory
-- Contract: sqlite-schema v1.0 + plan §2.7 / §3.2 / §3.3.
-- Additive only: v1 tables (sessions, messages FTS5, memories, skill_usage,
-- ledger, ...) are NOT altered. Never edit 0001_initial.sql; fix forward.
-- This migration adds the tables slice 1.4 needs that v1 does not have:
--   * compactions      — compaction records (digest + omitted spans, Guard 3)
--   * seed_state       — one row: has the approved seed been loaded, and
--                        the hashes of the seed files it was loaded from
--   * maintenance_state — one row: last VACUUM / retention timestamps
-- Apply exactly once, in a single transaction, via the migration runner.

PRAGMA user_version = 2;

CREATE TABLE IF NOT EXISTS compactions (
  id               INTEGER PRIMARY KEY AUTOINCREMENT,
  session_id       TEXT NOT NULL REFERENCES sessions(id),
  digest           TEXT NOT NULL,
  omitted_spans    TEXT NOT NULL DEFAULT '[]',
  messages_before  INTEGER NOT NULL CHECK (messages_before >= 0),
  messages_after   INTEGER NOT NULL CHECK (messages_after >= 0),
  partial_context  INTEGER NOT NULL DEFAULT 0 CHECK (partial_context IN (0,1)),
  created_at       TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_compactions_session
  ON compactions(session_id, created_at);

CREATE TABLE IF NOT EXISTS seed_state (
  id                INTEGER PRIMARY KEY CHECK (id = 1),
  user_md_sha256    TEXT NOT NULL,
  memory_md_sha256  TEXT NOT NULL,
  seeded_at         TEXT NOT NULL,
  entries_user      INTEGER NOT NULL DEFAULT 0 CHECK (entries_user >= 0),
  entries_box       INTEGER NOT NULL DEFAULT 0 CHECK (entries_box >= 0)
);

CREATE TABLE IF NOT EXISTS maintenance_state (
  id                INTEGER PRIMARY KEY CHECK (id = 1),
  last_vacuum_at    TEXT,
  last_retention_at TEXT,
  updated_at        TEXT NOT NULL
);
INSERT OR IGNORE INTO maintenance_state
  (id, last_vacuum_at, last_retention_at, updated_at)
VALUES (1, NULL, NULL, strftime('%Y-%m-%dT%H:%M:%SZ','now'));
