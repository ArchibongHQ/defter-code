# Provider Config Schema — v1.0 FROZEN

**Contract:** `provider-config` · **Version:** 1.0 · **Frozen:** 2026-12-03 (WAT)
**Status:** FROZEN — see `CONTRACTS.md` for what requires a version bump.
**Source in plan:** §2.6 (provider), §2.2 (config row), §4.1 (standalone mode),
§4.2 (driver fail-closed), §2.5/§3.1 (budgets, triggers).
**File:** `config.toml`, located per §2.7 of the plan (XDG config or
`~/.deftercode/` — location decided in Phase 0 by the coordinator; this
contract freezes the *contents*, not the path). File permissions MUST be
`0600` if it ever holds a key reference; in practice it holds NO keys at all
(§4), so `0600` is still recommended.

## 1. Principles (frozen)

1. **No secrets in the schema, in the file, or in the database.** Provider
   keys live ONLY in environment variables. A `config.toml` containing a key
   value (any field whose name suggests a key/token/secret holding a
   non-empty value) is a config error: DefterCode refuses to start
   standalone mode with error `CONFIG_CONTAINS_SECRET`, and refuses to start
   driver mode at all (§6.5 of the driver-protocol contract).
2. **A provider is a row in config, not a code change.** Adding a provider
   means adding a `[providers.<name>]` table. No per-vendor code except the
   two curated surfaces (§2.2).
3. **The surface is recorded, never auto-detected per request.** Each
   provider row declares `surface = "responses"` or `"chat-completions"`.
   A provider that offers both uses `responses` by default where offered
   (plan §2.6); the row may pin the other surface explicitly.
4. **Caps are enforced by the harness at the execution layer, never by
   asking the model to be frugal** (plan §2.4). A cap hit is a hard stop
   with a recorded ledger entry, not a warning the loop can talk its way past.

## 2. Schema

Machine-readable schema: `schemas/provider-config-v1.json` (JSON Schema,
draft 2020-12, applied to the TOML document converted to JSON). The table
below is normative; the schema file is a validation aid.

### 2.1 Top level

| Key | Type | Required | Rule |
|---|---|---|---|
| `config_version` | integer | yes | MUST be `1`. A file with any other value is rejected (`CONFIG_VERSION_UNSUPPORTED`) until migrated. |
| `default_provider` | string | yes | Name of a `[providers.<name>]` table present in this file. |
| `[providers.<name>]` | table (×1..n) | yes (≥1) | One table per provider. `<name>` is `[a-z0-9][a-z0-9_-]{0,63}`. At least one provider is required; an empty `[providers]` table is a config error. |
| `[caps]` | table | no | Defaults in §3 apply when absent. |
| `[triggers]` | table | no | Learning-loop trigger thresholds (§4). Defaults apply when absent. |
| `[paths]` | table | no | Optional overrides for data/config/skill directories (§5). |

### 2.2 `[providers.<name>]` — one provider row

| Key | Type | Required | Rule |
|---|---|---|---|
| `base_url` | string (URL) | yes | HTTPS URL of the provider's OpenAI-compatible base (no trailing path beyond the version prefix the provider documents, e.g. `https://api.example.test/v1`). `http://` is allowed ONLY for loopback hosts (`localhost`, `127.0.0.1`, `::1`) — local model servers. Any other `http://` URL is a config error. No URL may embed credentials (`https://user:pass@…` is rejected). |
| `model` | string | yes | Model ID as the provider names it, e.g. `muse-spark-1.3`. Free-form, ≤128 chars. DefterCode sends it verbatim; it does not validate it against a catalog at runtime (no runtime model catalog — plan §1.3). |
| `surface` | enum | yes | `"responses"` or `"chat-completions"`. Recorded, never auto-detected (§1.3). |
| `api_key_env` | string | yes | Name of the environment variable holding this provider's key, e.g. `DEFTER_API_KEY` or `EXAMPLE_PROVIDER_API_KEY`. MUST match `^[A-Z][A-Z0-9_]*_API_KEY$`. The variable's *value* is never written in this file. If the variable is unset/empty at startup, the provider is **unavailable** (not a startup failure): it is listed as unavailable in logs and any attempt to use it returns `PROVIDER_KEY_MISSING`. The default provider being unavailable IS a startup failure for standalone mode (nothing to call), but NOT for driver mode (driver mode needs no provider at all). |
| `timeout_ms` | integer | no | Per-request HTTP timeout. Default `120000`, min `1000`, max `600000`. |
| `max_retries` | integer | no | Retries for rate-limit / provider-internal / unsent-or-unknown-delivery failures only. Default `4`, min `0`, max `4` (plan §2.4: initial request + at most 4 retries, jittered exponential backoff). |
| `fast_model` | string | no | Optional second model ID on the same provider for cheap/fast calls (e.g. digests). Same `base_url`/`surface`/`api_key_env`. If present, the learning-pass digest MAY use it; the foreground loop MUST NOT silently downgrade to it. |
| `notes` | string | no | Free-form operator note, ≤500 chars. Never logged with secrets. |

**Reserved environment variable names (frozen):** `DEFTER_API_KEY` is the
default provider's key variable. Per-provider variables follow
`<PROVIDER>_API_KEY` in upper snake case. No other key-variable naming is
recognised; a provider row pointing at a variable that does not end in
`_API_KEY` is a config error.

**Example rows allowed by the plan:** the Meta Model API base URL
`https://api.meta.ai/v1` with model `muse-spark-1.3` (fast) /
`muse-wonder-1.0` (hard) is the plan's own example and is the only real
provider endpoint named in this contract. Every other provider in the
example file uses placeholder hosts (`api.example.test`) — see
`examples/config.example.toml`.

### 2.3 `[caps]` — spend and execution caps

All caps are per the stated scope; hitting one is a hard stop (§1.4).
`0` means "no cap" ONLY where the table says so; otherwise `0` is invalid.

| Key | Type | Default | Rule |
|---|---|---|---|
| `max_tokens_per_session` | integer | `0` (uncapped) | Input + output tokens, all calls in one session. `0` = uncapped. |
| `max_tokens_per_day` | integer | `0` (uncapped) | Input + output tokens per UTC calendar day, across sessions. `0` = uncapped. |
| `max_tool_calls_per_session` | integer | `1000` | Min `1`. Applies in BOTH modes (driver mode included — the LLM-token caps do not apply there, this one does). |
| `max_wall_clock_ms_per_session` | integer | `3600000` (1 h) | Min `60000`. Applies in both modes. |
| `max_tool_calls_per_day` | integer | `0` (uncapped) | Across sessions per UTC day. |
| `max_cost_usd_per_day` | number | `0` (uncapped) | Estimated USD/day from recorded usage × the provider's price table (price table is operator-supplied in Phase 1; until it exists this cap is unenforceable and MUST be left `0` — setting it without a price table is a config error). |
| `max_output_bytes_per_tool_call` | integer | `204800` (~200 KB) | Min `1024`, max `1048576` (1 MiB). The global tool-output cap (§6.3 of the driver protocol). Per-tool overrides live in the tool registry, not here. |
| `max_context_tokens` | integer | `0` (use provider default) | Context-window ceiling the harness plans against (compaction threshold derives from it). `0` = ask the provider / fall back to the surface default in Phase 1. |

Token accounting: every response's `usage` (prompt/completion,
cached/uncached, reasoning) is recorded per turn in SQLite, split by system
prompt / skill index / tool definitions / user / output (plan §2.6). The
system-prompt + tool-definition subtotal is the harness "tax".

### 2.4 `[triggers]` — learning-loop trigger thresholds

These thresholds belong in config (not code) so the operator can tune the
loop's cost without a rebuild. They are *thresholds only* — the loop itself
ships in Phase 2; Phase 1 code MUST read them but MUST NOT act on them
except to record "review due" state.

| Key | Type | Default | Rule |
|---|---|---|---|
| `memory_review_every_n_turns` | integer | `10` | Memory review due every N user turns. Min `1`. |
| `skill_review_min_iterations` | integer | `10` | Skill review due when one turn used ≥ N tool iterations. Min `1`. |
| `recovered_failure_review` | boolean | `true` | A turn that ended in error → fix → success is review-due regardless of iteration count. |
| `learning_pass_max_iterations` | integer | `16` | Fork iteration cap. Min `1`, max `32`. |
| `learning_pass_input_budget_fraction` | number | `0.75` | Fraction of context window, capped at 600,000 tokens (fallback 120,000). Range `(0, 1]`. |
| `learning_pass_requeue_max` | integer | `3` | Abandoned-review retries, then drop with a log line. Min `0`, max `5`. |
| `curator_interval_days` | integer | `7` | Curator run when idle AND `last_run_at` older than N days AND idle ≥ 2 h. Min `1`. |
| `curator_idle_hours` | integer | `2` | Min `1`. |

### 2.5 `[paths]` — directory overrides

| Key | Type | Default | Rule |
|---|---|---|---|
| `data_dir` | string (path) | XDG data dir / `~/.local/share/deftercode` | Holds `deftercode.db`, logs. |
| `config_dir` | string (path) | XDG config dir / `~/.deftercode` | Holds `MEMORY.md`, `USER.md`, `skills/`. |
| `skills_dir` | string (path) | `<config_dir>/skills` | Skill library root. |

Paths may use `~` (home) and `$VAR`/`%VAR%` expansion for environment
variables at load time; the expanded path is recorded in the startup log.
Relative paths are resolved against the process cwd and then canonicalised.

### 2.6 `[curator]` — deterministic-curator thresholds (DF-2.03, Phase 2)

The curator pass (stale → archived) reads these thresholds. The run
cadence stays in `[triggers]` (`curator_interval_days`,
`curator_idle_hours`, §2.4); pinning lives in skill frontmatter
(`pinned`, contract 04) — there is no config pinned list.

| Key | Type | Default | Rule |
|---|---|---|---|
| `stale_days` | integer | `14` | A skill unused for this many whole days is marked stale (reported, not moved). Min `1`. |
| `archive_days` | integer | `30` | A skill unused for this many whole days is archived (moved to `.archive/`, never deleted). Min `1`. |
| `disabled` | array of strings | `[]` | Skill names never offered for archival, whatever their age. Each name must be a valid skill name. |

## 3. Validation rules (frozen)

1. Unknown top-level keys or unknown keys inside `[providers.*]`,
   `[caps]`, `[triggers]`, `[paths]` → **error** (`CONFIG_UNKNOWN_KEY`),
   naming the key. Strictness is deliberate: a typo'd cap name must fail
   loudly, not silently run uncapped.
2. Wrong types, out-of-range numbers, malformed URLs, bad `api_key_env`
   names → error naming the key and the constraint.
3. `default_provider` naming a missing table → error.
4. Duplicate provider names (TOML forbids this structurally) → parse error.
5. Any key-like field holding a non-empty value (`api_key`, `apiKey`,
   `token`, `secret`, `password`, `bearer` — case-insensitive substring
   match on the key name, excluding `api_key_env` which holds a *name*,
   not a value) → error `CONFIG_CONTAINS_SECRET`. This check runs before
   any other validation so a secret is never logged as part of a larger
   error dump.
6. Validation happens at startup and on `defter config check` (Phase 1
   CLI). A failed validation prints the first error plus a count of
   remaining errors, and exits non-zero. It MUST NOT print the file
   contents back.

## 4. Secrets handling (frozen)

- Keys are read from the environment at the moment of first use per
  provider, not at startup (so a key rotated mid-session is picked up by
  the next call, and so driver mode never touches a key at all).
- Keys MUST NOT appear in: `config.toml`, SQLite (any table), logs (stdout,
  stderr, JSONL logs, ledger), tool-call arguments as recorded, error
  messages, or crash reports. Redaction is by variable-name match at the
  logging layer plus a value-match pass where the value is known in memory
  (compare-and-mask before writing).
- Key rotation: no in-file mechanism. Rotate by changing the environment
  variable; DefterCode picks it up on next use (§4, first bullet).
- The Secure Vault flow (operator supplies the key) is out of scope for
  this contract — the contract only states where the key is read FROM.

## 5. Example config

`examples/config.example.toml` — commented, placeholder values only, no
real keys. The Meta Model API row is the plan's own example; all other
providers are `api.example.test` placeholders. Copying the example verbatim
is a valid config that starts (standalone mode will report the default
provider unavailable until `DEFTER_API_KEY` is set — by design).

## 6. What is deliberately NOT frozen here

- The price table for `max_cost_usd_per_day` (Phase 1, with the provider
  implementation — until it exists the cap must stay `0`).
- The exact XDG-vs-`~/.deftercode` location decision (Phase 0 coordinator;
  this contract freezes contents, and the `[paths]` overrides that let an
  operator move them).
- Per-model capability flags (e.g. "this model supports native tool
  calling vs code-mode") — Phase 1, slice 1.1, as a provider-row extension
  (minor bump, see `CONTRACTS.md`).
- Gateway/voice/desktop settings (later phases; separate config sections,
  separate minor bumps).
