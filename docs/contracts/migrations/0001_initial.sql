-- DefterCode SQLite schema v1 — migration 0001_initial
-- Contract: sqlite-schema v1.0 FROZEN, 2026-12-03.
-- Apply exactly once, in a single transaction, via the migration runner.
-- NEVER edit this file after it is frozen: fix forward with a new migration.
-- Pragmas (journal_mode=WAL, foreign_keys=ON, sync mode NORMAL) are set
-- by the application on every connection, not by this migration.

PRAGMA user_version = 1;

CREATE TABLE schema_version (
  version     INTEGER PRIMARY KEY,
  name        TEXT NOT NULL,
  sha256      TEXT NOT NULL,
  applied_at  TEXT NOT NULL
);

CREATE TABLE sessions (
  id                TEXT PRIMARY KEY,
  parent_session_id TEXT REFERENCES sessions(id),
  kind              TEXT NOT NULL CHECK (kind IN ('foreground','driver','learning_pass','subagent','cron')),
  title             TEXT NOT NULL DEFAULT '',
  status            TEXT NOT NULL DEFAULT 'active' CHECK (status IN ('active','archived','ended')),
  cwd               TEXT NOT NULL DEFAULT '',
  provider          TEXT,
  model             TEXT,
  created_at        TEXT NOT NULL,
  updated_at        TEXT NOT NULL,
  archived_at       TEXT,
  message_count     INTEGER NOT NULL DEFAULT 0 CHECK (message_count >= 0)
);
CREATE INDEX idx_sessions_status_updated ON sessions(status, updated_at);
CREATE INDEX idx_sessions_parent ON sessions(parent_session_id);

CREATE VIRTUAL TABLE messages USING fts5(
  session_id UNINDEXED,
  role UNINDEXED,
  content,
  tool_name UNINDEXED,
  tool_call_id UNINDEXED,
  created_at UNINDEXED,
  tokenize='unicode61'
);

CREATE TABLE turns (
  id                        INTEGER PRIMARY KEY AUTOINCREMENT,
  session_id                TEXT NOT NULL REFERENCES sessions(id),
  turn_index                INTEGER NOT NULL,
  prompt_tokens             INTEGER NOT NULL DEFAULT 0 CHECK (prompt_tokens >= 0),
  completion_tokens         INTEGER NOT NULL DEFAULT 0 CHECK (completion_tokens >= 0),
  cached_prompt_tokens      INTEGER NOT NULL DEFAULT 0 CHECK (cached_prompt_tokens >= 0),
  reasoning_tokens          INTEGER NOT NULL DEFAULT 0 CHECK (reasoning_tokens >= 0),
  tokens_system_prompt      INTEGER NOT NULL DEFAULT 0 CHECK (tokens_system_prompt >= 0),
  tokens_skill_index        INTEGER NOT NULL DEFAULT 0 CHECK (tokens_skill_index >= 0),
  tokens_tool_definitions   INTEGER NOT NULL DEFAULT 0 CHECK (tokens_tool_definitions >= 0),
  tokens_user               INTEGER NOT NULL DEFAULT 0 CHECK (tokens_user >= 0),
  tokens_output             INTEGER NOT NULL DEFAULT 0 CHECK (tokens_output >= 0),
  usage_split_known         INTEGER NOT NULL DEFAULT 0 CHECK (usage_split_known IN (0,1)),
  model                     TEXT,
  created_at                TEXT NOT NULL,
  UNIQUE (session_id, turn_index)
);
CREATE INDEX idx_turns_session ON turns(session_id, turn_index);

CREATE TABLE tool_calls (
  id                  TEXT PRIMARY KEY,
  session_id          TEXT NOT NULL REFERENCES sessions(id),
  turn_index          INTEGER,
  tool                TEXT NOT NULL,
  arguments_hash      TEXT NOT NULL,
  arguments_redacted  TEXT,
  status              TEXT NOT NULL DEFAULT 'started'
                      CHECK (status IN ('started','succeeded','failed','denied','timed_out','abandoned')),
  approved            INTEGER NOT NULL DEFAULT 0 CHECK (approved IN (0,1)),
  policy_rule_id      TEXT,
  exit_code           INTEGER,
  duration_ms         INTEGER CHECK (duration_ms IS NULL OR duration_ms >= 0),
  truncated           INTEGER NOT NULL DEFAULT 0 CHECK (truncated IN (0,1)),
  truncated_bytes     INTEGER NOT NULL DEFAULT 0 CHECK (truncated_bytes >= 0),
  output_spool_path   TEXT,
  kill_escaped        INTEGER NOT NULL DEFAULT 0 CHECK (kill_escaped IN (0,1)),
  error_code          TEXT,
  created_at          TEXT NOT NULL,
  completed_at        TEXT
);
CREATE INDEX idx_tool_calls_session ON tool_calls(session_id, created_at);
CREATE INDEX idx_tool_calls_tool_status ON tool_calls(tool, status);
CREATE INDEX idx_tool_calls_status ON tool_calls(status);

CREATE TABLE skills (
  name          TEXT PRIMARY KEY CHECK (name GLOB '[a-z0-9][a-z0-9_-]*' AND length(name) <= 64),
  category      TEXT NOT NULL DEFAULT 'general',
  description   TEXT NOT NULL CHECK (length(description) <= 60 AND length(description) >= 1),
  version       TEXT NOT NULL DEFAULT '1.0.0',
  origin        TEXT NOT NULL CHECK (origin IN ('user','agent')),
  status        TEXT NOT NULL DEFAULT 'proposed' CHECK (status IN ('trusted','proposed','archived')),
  body          TEXT NOT NULL CHECK (length(body) <= 15360),
  file_path     TEXT NOT NULL,
  source        TEXT NOT NULL DEFAULT '',
  revision_note TEXT,
  pinned        INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0,1)),
  use_count     INTEGER NOT NULL DEFAULT 0 CHECK (use_count >= 0),
  last_used_at  TEXT,
  created_at    TEXT NOT NULL,
  updated_at    TEXT NOT NULL,
  archived_at   TEXT
);
CREATE INDEX idx_skills_status_used ON skills(status, last_used_at);
CREATE INDEX idx_skills_category ON skills(category);

CREATE TABLE skill_usage (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  skill_name  TEXT NOT NULL REFERENCES skills(name),
  session_id  TEXT NOT NULL REFERENCES sessions(id),
  turn_index  INTEGER,
  outcome     TEXT CHECK (outcome IS NULL OR outcome IN ('succeeded','failed','unknown')),
  used_at     TEXT NOT NULL
);
CREATE INDEX idx_skill_usage_skill ON skill_usage(skill_name, used_at);
CREATE INDEX idx_skill_usage_session ON skill_usage(session_id);

CREATE TABLE memories (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  scope       TEXT NOT NULL CHECK (scope IN ('user','box')),
  text        TEXT NOT NULL CHECK (length(text) >= 1 AND length(text) <= 500),
  origin      TEXT NOT NULL DEFAULT 'user' CHECK (origin IN ('user','agent','system')),
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);
CREATE INDEX idx_memories_scope ON memories(scope, updated_at);

CREATE TABLE learning_passes (
  id              TEXT PRIMARY KEY,
  session_id      TEXT NOT NULL REFERENCES sessions(id),
  trigger         TEXT NOT NULL
                  CHECK (trigger IN ('memory_review','skill_review','recovered_failure','foreground_nudge','manual','curator')),
  status          TEXT NOT NULL DEFAULT 'started' CHECK (status IN ('started','completed','abandoned')),
  iterations      INTEGER NOT NULL DEFAULT 0 CHECK (iterations >= 0),
  input_tokens    INTEGER NOT NULL DEFAULT 0 CHECK (input_tokens >= 0),
  writes          INTEGER NOT NULL DEFAULT 0 CHECK (writes >= 0),
  denials         INTEGER NOT NULL DEFAULT 0 CHECK (denials >= 0),
  partial_context INTEGER NOT NULL DEFAULT 0 CHECK (partial_context IN (0,1)),
  retries         INTEGER NOT NULL DEFAULT 0 CHECK (retries >= 0),
  started_at      TEXT NOT NULL,
  completed_at    TEXT
);
CREATE INDEX idx_learning_passes_session ON learning_passes(session_id, started_at);
CREATE INDEX idx_learning_passes_status ON learning_passes(status);

CREATE TABLE ledger (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  session_id  TEXT REFERENCES sessions(id),
  kind        TEXT NOT NULL,
  detail      TEXT NOT NULL DEFAULT '',
  created_at  TEXT NOT NULL
);
CREATE INDEX idx_ledger_session ON ledger(session_id, created_at);
CREATE INDEX idx_ledger_kind ON ledger(kind, created_at);

CREATE TABLE eval_sets (
  id          TEXT PRIMARY KEY,
  version     TEXT NOT NULL,
  name        TEXT NOT NULL,
  split       TEXT NOT NULL CHECK (split IN ('train','val','holdout')),
  skill_name  TEXT REFERENCES skills(name),
  frozen      INTEGER NOT NULL DEFAULT 0 CHECK (frozen IN (0,1)),
  created_at  TEXT NOT NULL
);
CREATE INDEX idx_eval_sets_version ON eval_sets(version, split);

CREATE TABLE eval_examples (
  id                TEXT PRIMARY KEY,
  set_id            TEXT NOT NULL REFERENCES eval_sets(id),
  prompt            TEXT NOT NULL,
  expected          TEXT NOT NULL,
  source_session_id TEXT REFERENCES sessions(id),
  category          TEXT NOT NULL DEFAULT '',
  created_at        TEXT NOT NULL
);
CREATE INDEX idx_eval_examples_set ON eval_examples(set_id);

CREATE TABLE curator_state (
  id          INTEGER PRIMARY KEY CHECK (id = 1),
  last_run_at TEXT,
  paused      INTEGER NOT NULL DEFAULT 0 CHECK (paused IN (0,1)),
  updated_at  TEXT NOT NULL
);
INSERT INTO curator_state (id, last_run_at, paused, updated_at)
VALUES (1, NULL, 0, strftime('%Y-%m-%dT%H:%M:%SZ','now'));
