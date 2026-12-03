# SQLite Schema — v1.0 FROZEN

**Contract:** `sqlite-schema` · **Version:** 1.0 (migration `0001_initial`) ·
**Frozen:** 2026-12-03 (WAT)
**Status:** FROZEN — see `CONTRACTS.md` for what requires a version bump.
**Source in plan:** §2.7 (one SQLite file, tables, retention), §3.2 (memories
store of record), §3.3 (FTS5 session search), §3.5 (curator state),
§2.6 (token accounting), §3.4 Guard 3 (learning-pass records).
**File:** `deftercode.db` under the data dir (default
`~/.local/share/deftercode/deftercode.db`).
**Canonical SQL:** `migrations/0001_initial.sql` in this directory. The SQL
file is normative; this document explains it. Where they disagree, the SQL
file wins for structure and this document must be fixed (patch bump).

## 1. Engine settings (frozen)

| Setting | Value | Rule |
|---|---|---|
| Engine | SQLite via `rusqlite` bundled, FTS5 enabled | No other store is the store of record in v1. The derived BM25 index (tantivy) is rebuilt from this file and is never the only copy of anything. |
| Journal mode | `WAL` | `PRAGMA journal_mode=WAL;` on every open. |
| Foreign keys | `ON` | `PRAGMA foreign_keys=ON;` on every connection. Violations are errors, never silent. |
| Sync mode | `NORMAL` in WAL mode | Durability trade-off frozen for v1; `FULL` is a future tuning decision, not a silent change. |
| Page size / encoding | SQLite defaults; `UTF-8` | Do not change without a migration. |
| `user_version` | `1` | Mirrors `schema_version.version = 1` (§2). Both are set by migration `0001_initial` and checked on startup. |

## 2. Migrations

- Migrations live in code (embedded in the binary), are versioned, and are
  applied on startup in order. Migration files in this staging directory
  are the frozen source text; the Phase 1 implementation embeds identical
  text.
- Numbering: `NNNN_name.sql`, zero-padded, sequential from `0001_initial`.
  A migration is applied exactly once, inside a single transaction, and its
  number + SHA-256 + applied timestamp are recorded in `schema_version`.
- `schema_version` table (frozen shape):

```sql
CREATE TABLE schema_version (
  version     INTEGER PRIMARY KEY,  -- the migration number just applied
  name        TEXT NOT NULL,        -- e.g. '0001_initial'
  sha256      TEXT NOT NULL,        -- SHA-256 of the migration SQL text
  applied_at  TEXT NOT NULL         -- RFC 3339 UTC
);
```

- Startup rule: if `user_version` ≠ max(`schema_version.version`), or the
  stored SHA-256 of any applied migration differs from the embedded text,
  startup FAILS with `DB_MIGRATION_MISMATCH` — DefterCode never silently
  runs on a divergent schema and never auto-rewrites history. Downgrades
  are not supported in v1 (a downgrade is a restore-from-backup operation).
- v1 ships exactly one migration: `0001_initial`. Any future schema change
  is a new numbered migration (minor bump for additive changes, major bump
  for breaking changes — see `CONTRACTS.md`).

## 3. Tables

Conventions (frozen): `id` is `TEXT` UUID v4 unless stated; timestamps are
`TEXT` RFC 3339 UTC; booleans are `INTEGER 0/1` with a `CHECK (x IN (0,1))`;
money is integer minor units or `REAL` USD as stated per column — never
floats for token counts; `CHECK` constraints enforce enums at the DB layer
as well as in code. `created_at` defaults to `CURRENT_TIMESTAMP` semantics
via `strftime('%Y-%m-%dT%H:%M:%SZ','now')` — application code supplies the
value; the DB default is a backstop, not the source of truth.

### 3.1 `sessions`

One row per agent session (foreground, driver-mode, or learning-pass fork —
forks get their own `id` and `parent_session_id`).

| Column | Type | Rule |
|---|---|---|
| `id` | TEXT PK | UUID v4. |
| `parent_session_id` | TEXT NULL FK → `sessions(id)` | NULL for foreground sessions; set for learning-pass forks and subagent (`task`) sessions. |
| `kind` | TEXT NOT NULL | `CHECK IN ('foreground','driver','learning_pass','subagent','cron')`. |
| `title` | TEXT NOT NULL DEFAULT '' | Short title, ≤200 chars, set from the first user message. |
| `status` | TEXT NOT NULL DEFAULT 'active' | `CHECK IN ('active','archived','ended')`. |
| `cwd` | TEXT NOT NULL DEFAULT '' | Project root for the session. |
| `provider` | TEXT NULL | Provider name used (NULL in driver mode — no provider). |
| `model` | TEXT NULL | Model ID used (NULL in driver mode). |
| `created_at` / `updated_at` | TEXT NOT NULL | `updated_at` advances on every message/tool call. |
| `archived_at` | TEXT NULL | Set when status → `archived`. |
| `message_count` | INTEGER NOT NULL DEFAULT 0 | Denormalised count, maintained by code (single writer). |

Indexes: `sessions(status, updated_at)`, `sessions(parent_session_id)`.

Retention (plan §2.7, frozen as policy, enforced by code not SQL):
auto-archive sessions idle ≥ 3 days; prune ended sessions after 90 days;
max resume 20,000 messages. Pruning deletes `messages` rows via the FTS5
table first, then the session row; `ledger` rows are NEVER deleted (§3.8).

### 3.2 `messages` — FTS5 virtual table

Search is `MATCH` + recency ranking, exposed as the `session_search` tool.

```sql
CREATE VIRTUAL TABLE messages USING fts5(
  session_id UNINDEXED,
  role UNINDEXED,            -- 'user' | 'assistant' | 'tool'
  content,                   -- the searchable text
  tool_name UNINDEXED,
  tool_call_id UNINDEXED,
  created_at UNINDEXED,
  tokenize='unicode61'
);
```

Rules (frozen):

- `messages` is the FTS5 table itself (not an external-content table in
  v1) — one row per message. `rowid` is the stable message id returned by
  `session/read` as `id` (integer).
- `content` is the full message text. Per-message read bounding (10 KB
  head+tail) happens at the API layer, never by truncating the stored row.
- Deletion: FTS5 rows are deleted with the session (§3.1). There is no
  separate `messages_content` table in v1.
- Search ranking: `MATCH` + `ORDER BY rank, created_at DESC` is the v1
  ranking. No vector search in v1; `sqlite-vec` inside the same file is a
  Phase 2 accuracy upgrade only if FTS5 measurably fails on a real query
  log (plan §2.7).
- Token counts per message are NOT stored here; per-turn usage lives in
  `tool_calls` / `ledger` (§3.3, §3.8) and in the turn record below.

A companion non-FTS table `turns` records per-turn token accounting
(plan §2.6 — every response's `usage`, split by part):

| Column | Type | Rule |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | |
| `session_id` | TEXT NOT NULL FK → `sessions(id)` | |
| `turn_index` | INTEGER NOT NULL | 0-based within the session. `UNIQUE(session_id, turn_index)`. |
| `prompt_tokens` / `completion_tokens` | INTEGER NOT NULL DEFAULT 0 | From the provider `usage` object. |
| `cached_prompt_tokens` / `reasoning_tokens` | INTEGER NOT NULL DEFAULT 0 | 0 when the provider does not report them. |
| `tokens_system_prompt` / `tokens_skill_index` / `tokens_tool_definitions` / `tokens_user` / `tokens_output` | INTEGER NOT NULL DEFAULT 0 | The §2.6 split. `tokens_system_prompt + tokens_skill_index + tokens_tool_definitions` is the harness "tax". Columns may be 0/unknown for providers that do not expose a split — unknown is recorded as 0 with `usage_split_known = 0`. |
| `usage_split_known` | INTEGER NOT NULL DEFAULT 0 | `CHECK IN (0,1)`. |
| `model` | TEXT NULL | Model that served this turn. |
| `created_at` | TEXT NOT NULL | |

Index: `turns(session_id, turn_index)`.

### 3.3 `tool_calls`

Durable record of every tool execution, written BEFORE side effects begin
(plan §2.4 — the write-ahead execution claim) and updated on completion.
Orphan rows (`status = 'started'`, no completion, process restarted) are
reconciled on startup as `failed` and NEVER replayed.

| Column | Type | Rule |
|---|---|---|
| `id` | TEXT PK | UUID v4 — the `tool_call_id` returned by `tools/call`. |
| `session_id` | TEXT NOT NULL FK → `sessions(id)` | |
| `turn_index` | INTEGER NULL | Turn that issued the call, when known. |
| `tool` | TEXT NOT NULL | Tool name from the registry. |
| `arguments_hash` | TEXT NOT NULL | SHA-256 of the canonical JSON of `arguments`. Raw arguments are NOT stored (they may contain file contents / secrets). |
| `arguments_redacted` | TEXT NULL | Arguments with secret-shaped values replaced by `"[REDACTED]"`, JSON, capped at 10 KB. NULL if redaction fails — then only the hash is kept. |
| `status` | TEXT NOT NULL DEFAULT 'started' | `CHECK IN ('started','succeeded','failed','denied','timed_out','abandoned')`. |
| `approved` | INTEGER NOT NULL DEFAULT 0 | The driver `approved` flag (§5.3 of the driver protocol), `CHECK IN (0,1)`. |
| `policy_rule_id` | TEXT NULL | Permission rule that decided the call, when applicable. |
| `exit_code` | INTEGER NULL | For `bash` etc.; NULL for tools without an exit code. |
| `duration_ms` | INTEGER NULL | Set on completion. |
| `truncated` | INTEGER NOT NULL DEFAULT 0 | Output cap hit. |
| `truncated_bytes` | INTEGER NOT NULL DEFAULT 0 | |
| `output_spool_path` | TEXT NULL | Backing-file path for oversized output, when spooled. |
| `kill_escaped` | INTEGER NOT NULL DEFAULT 0 | `setsid` escape detected on kill. |
| `error_code` | TEXT NULL | Protocol/tool error code string, when failed/denied. |
| `created_at` / `completed_at` | TEXT NOT NULL / TEXT NULL | |

Indexes: `tool_calls(session_id, created_at)`, `tool_calls(tool, status)`,
`tool_calls(status)` (orphan reconciliation scans `status='started'`).

### 3.4 `skills`

Store of record for the skill library. Files under `skills/` are the
human-readable projection; the DB row is authoritative for status,
provenance, and usage counters (the file frontmatter mirrors it — see the
skill-frontmatter contract; on a mismatch the DB wins and the file is
regenerated).

| Column | Type | Rule |
|---|---|---|
| `name` | TEXT PK | Skill name, `[a-z0-9][a-z0-9_-]{0,63}`. |
| `category` | TEXT NOT NULL DEFAULT 'general' | Directory category, same charset as name. |
| `description` | TEXT NOT NULL | ≤ 60 chars (enforced in code AND `CHECK (length(description) <= 60)`). |
| `version` | TEXT NOT NULL DEFAULT '1.0.0' | SemVer `MAJOR.MINOR.PATCH`. |
| `origin` | TEXT NOT NULL | `CHECK IN ('user','agent')`. |
| `status` | TEXT NOT NULL DEFAULT 'proposed' | `CHECK IN ('trusted','proposed','archived')`. Agent-created skills land as `proposed`, never trusted on day one. |
| `body` | TEXT NOT NULL | Full skill text, ≤ 15 KB (`CHECK (length(body) <= 15360)` — length in characters; byte cap enforced in code for multibyte text). |
| `file_path` | TEXT NOT NULL | Path relative to the skills dir, e.g. `general/git-workflow/AGENT.md`. |
| `source` | TEXT NOT NULL DEFAULT '' | Provenance: where the skill came from (bundled name, copied-from path, session id, …). |
| `revision_note` | TEXT NULL | What changed in the last revision, ≤ 500 chars. |
| `pinned` | INTEGER NOT NULL DEFAULT 0 | Pinned skills are exempt from curator archive/delete. |
| `use_count` | INTEGER NOT NULL DEFAULT 0 | Incremented on each load (see `skill_usage`). |
| `last_used_at` | TEXT NULL | NULL until first use. Bundled skills' staleness clock is anchored on first sight (`created_at`), not on `last_used_at`. |
| `created_at` / `updated_at` | TEXT NOT NULL | |
| `archived_at` | TEXT NULL | Set when status → `archived`. |

Indexes: `skills(status, last_used_at)`, `skills(category)`.

### 3.5 `skill_usage`

One row per skill load (the per-skill outcome record's raw material).

| Column | Type | Rule |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | |
| `skill_name` | TEXT NOT NULL FK → `skills(name)` | `ON DELETE CASCADE` is NOT used — a skill is archived, never deleted, so the FK must survive. If a skill row is ever removed (operator action only), its usage rows are kept with the name. |
| `session_id` | TEXT NOT NULL FK → `sessions(id)` | |
| `turn_index` | INTEGER NULL | |
| `outcome` | TEXT NULL | `CHECK IN ('succeeded','failed','unknown')` — task outcome as measured by the harness verifier, filled in after the turn/session ends; NULL/`unknown` until measured. This is the "capture cheap, grade it" record (plan §3.4 Guard 2); Phase 1 writes `unknown`, Phase 2 fills it. |
| `used_at` | TEXT NOT NULL | |

Index: `skill_usage(skill_name, used_at)`, `skill_usage(session_id)`.

### 3.6 `memories`

Store of record for capped memory. `MEMORY.md` / `USER.md` are exported
projections, regenerated from this table, never hand-edited as the store
of record.

| Column | Type | Rule |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | |
| `scope` | TEXT NOT NULL | `CHECK IN ('user','box')`. `user` = who Peter is (cap 1,375 chars total across rows in this scope); `box` = facts about the machine (cap 2,200 chars total). |
| `text` | TEXT NOT NULL | One memory entry, ≤ 500 chars per row. |
| `origin` | TEXT NOT NULL DEFAULT 'user' | `CHECK IN ('user','agent','system')`. `agent` rows are learning-pass writes; `system` rows are seeded facts. |
| `created_at` / `updated_at` | TEXT NOT NULL | |

Caps are enforced in code as a SUM over the scope (consolidation at 80%
full merges entries into denser versions, in the learning pass, not live).
Index: `memories(scope, updated_at)`.

### 3.7 `learning_passes`

One row per background learning pass (fork). A pass is ephemeral; its
record is permanent.

| Column | Type | Rule |
|---|---|---|
| `id` | TEXT PK | UUID v4 — also the fork's session id (`sessions.id`, `kind='learning_pass'`). |
| `session_id` | TEXT NOT NULL FK → `sessions(id)` | The foreground session that triggered the pass. |
| `trigger` | TEXT NOT NULL | `CHECK IN ('memory_review','skill_review','recovered_failure','foreground_nudge','manual','curator')`. |
| `status` | TEXT NOT NULL DEFAULT 'started' | `CHECK IN ('started','completed','abandoned')`. `review_started` / `review_completed` are recorded here so abandoned reviews are visible, not invisible. |
| `iterations` | INTEGER NOT NULL DEFAULT 0 | Fork iterations used (cap 16). |
| `input_tokens` | INTEGER NOT NULL DEFAULT 0 | Input tokens consumed by the pass (~30k/event is the planning figure; the recorded number is authoritative). |
| `writes` | INTEGER NOT NULL DEFAULT 0 | Skill/memory writes made. |
| `denials` | INTEGER NOT NULL DEFAULT 0 | Tool denials in the fork. A pass ending with 0 writes AND ≥ 1 denial MUST be surfaced, not silently recorded as "nothing learned". |
| `partial_context` | INTEGER NOT NULL DEFAULT 0 | `CHECK IN (0,1)`. Set when the digest builder omitted spans (Guard 3): the gate refuses to keep a skill whose only evidence came from a partial-context review. |
| `retries` | INTEGER NOT NULL DEFAULT 0 | Requeues after abandonment (max 3, then dropped with a log line). |
| `started_at` / `completed_at` | TEXT NOT NULL / TEXT NULL | |

Index: `learning_passes(session_id, started_at)`, `learning_passes(status)`.

### 3.8 `ledger`

Append-only audit log. The one unbounded store — never re-read whole; the
learning pass reads a digest + the last N entries. **Rows are never deleted;
old rows are archived to a compressed file per month** (operator action,
recorded as a ledger entry in the new month's file header, not in the DB).

| Column | Type | Rule |
|---|---|---|
| `id` | INTEGER PK AUTOINCREMENT | |
| `session_id` | TEXT NULL FK → `sessions(id)` | NULL for system-level entries (startup, curator, migration). |
| `kind` | TEXT NOT NULL | Free-form event kind, e.g. `session_started`, `tool_call`, `budget_hit`, `skill_created`, `skill_patched`, `memory_written`, `curator_run`, `seed_verified`, `config_reloaded`. New kinds are additive. |
| `detail` | TEXT NOT NULL DEFAULT '' | JSON object (string), capped at 10 KB. MUST NOT contain secrets (same redaction as §3.3). |
| `created_at` | TEXT NOT NULL | |

Index: `ledger(session_id, created_at)`, `ledger(kind, created_at)`.

### 3.9 `eval_sets` and `eval_examples`

Held-out sets, versioned with the evaluator (plan §3.4 Guard 1 — the frozen
evaluator, held-out set, and baseline ARE the seed).

| Column (`eval_sets`) | Type | Rule |
|---|---|---|
| `id` | TEXT PK | UUID v4, or a stable slug `evaluator-<semver>` for the frozen set. |
| `version` | TEXT NOT NULL | Evaluator version this set belongs to, SemVer. A mined benchmark enters only as a human-approved evaluator bump (new `version`). |
| `name` | TEXT NOT NULL | Human name, ≤ 200 chars. |
| `split` | TEXT NOT NULL | `CHECK IN ('train','val','holdout')`. 15–30 examples per skill: 10 train / 5 val / 5–10 holdout (plan §3.2). |
| `skill_name` | TEXT NULL FK → `skills(name)` | NULL for whole-harness sets. |
| `frozen` | INTEGER NOT NULL DEFAULT 0 | `1` = frozen held-out set; frozen rows are immutable (enforced in code; no UPDATE path in the CLI). |
| `created_at` | TEXT NOT NULL | |

| Column (`eval_examples`) | Type | Rule |
|---|---|---|
| `id` | TEXT PK | UUID v4. |
| `set_id` | TEXT NOT NULL FK → `eval_sets(id)` | |
| `prompt` | TEXT NOT NULL | The benchmark prompt / task. |
| `expected` | TEXT NOT NULL | Expected outcome or verifier reference (test command, assertion, or rubric pointer). |
| `source_session_id` | TEXT NULL FK → `sessions(id)` | Provenance for mined failures (session mining generates benchmarks only; adoption is human-gated). NULL for hand-written examples. |
| `category` | TEXT NOT NULL DEFAULT '' | Failure/task category (used by per-category auto-revert). |
| `created_at` | TEXT NOT NULL | |

Indexes: `eval_sets(version, split)`, `eval_examples(set_id)`.

### 3.10 `curator_state` (single-row state table)

| Column | Type | Rule |
|---|---|---|
| `id` | INTEGER PK CHECK (id = 1) | Exactly one row. |
| `last_run_at` | TEXT NULL | NULL until the first observation seeds it (first observation defers one interval — a fresh install never mutates the library on its first tick). |
| `paused` | INTEGER NOT NULL DEFAULT 0 | Curator paused flag (`defter curator pause/resume`). |
| `updated_at` | TEXT NOT NULL | |

## 4. Operational rules (frozen)

- **VACUUM:** only when freelist > 25% AND ≥ 30 days since the last VACUUM
  AND no writer holds the DB. Recorded in `ledger` (`kind='vacuum'`).
- **Backup:** the operator backs up by copying the SQLite file + WAL
  (or `.backup`); the curator additionally snapshots the skills tree as
  tar.gz + `manifest.json` under `.curator_backups/<utc-iso>/` before every
  pass. Rollback first snapshots the CURRENT tree (itself undoable), then
  extracts.
- **No secrets in the DB:** no table holds a provider key, token, or
  password. `tool_calls.arguments_redacted` and `ledger.detail` are
  redacted at write time; a redaction failure means the field is omitted
  (NULL / `''`), never stored raw.
- **Integrity check:** `PRAGMA integrity_check` runs on startup in Phase 1
  (fast path) and `defter db check` runs the full check on demand.

## 5. What is deliberately NOT frozen here

- The tantivy derived BM25 index (rebuilt from this file; its own schema
  is a Phase 1 implementation detail, not a contract).
- `sqlite-vec` vectors (Phase 2, only if FTS5 measurably fails).
- The price table behind `max_cost_usd_per_day` (provider-config contract §6).
- Any table beyond the ten in §3 (new tables are additive migrations —
  minor bump; changing a frozen column is a major bump).
