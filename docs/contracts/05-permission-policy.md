# Permission Policy Schema — v1.0 FROZEN

**Contract:** `permission-policy` · **Version:** 1.0 · **Frozen:** 2026-12-03 (WAT)
**Status:** FROZEN — see `CONTRACTS.md` for what requires a version bump.
**Source in plan:** §2.5 (permissions — policy *plus* sandbox; language:
allow/ask/deny, last-match-wins, granular patterns, per-agent overrides;
deny-by-default for destructive; `read` allow except secrets files;
`plan` agent denies edits except Markdown plan files), §4.2 (driver
approval flag), §2.5 (bash allowlist + approval gate, cwd pinning, env
scrubbing, process-group kill).
**File:** `permissions.toml` (TOML) under the config dir, or an inline
`[permissions]` section of `config.toml` — the two forms are equivalent
and MUST NOT both be present (if both exist, startup fails with
`PERMISSIONS_AMBIGUOUS`). Default policy name: `"default"`. File
permissions `0600` recommended.

## 1. Principles (frozen)

1. **Policy *plus* sandbox.** The policy language decides *whether* an
   action may run; OS confinement (landlock/bubblewrap on Linux, seatbelt
   on macOS, Phase 1 best-effort with a documented fallback) decides what
   it can touch while running. A policy `allow` never grants a capability
   the sandbox denies.
2. **Deny by default for destructive actions.** Any action not matched by
   a rule, and any destructive action (`write` outside the project,
   `edit` of a non-plan file by the `plan` agent, `bash` running a
   destructive command, any delete) defaults to `deny` unless a rule
   explicitly allows it. `read` is the only default-allow family — and
   even it has the secrets-file exception (§4).
3. **Fail closed.** A malformed or unloaded policy file means every
   `ask`/`deny` decision resolves to `deny` until the policy loads
   (driver-protocol error `-32010`). The agent never proceeds on a policy
   it cannot read.
4. **Last match wins.** Rules are evaluated in file order; the LAST rule
   whose pattern matches the action decides. This is the frozen
   evaluation order — there is no priority number, no specificity ranking.

## 2. Schema

Machine-readable schema: `schemas/permission-policy-v1.json` (applied to
the TOML document converted to JSON). The table below is normative.

### 2.1 Top level

| Key | Type | Required | Rule |
|---|---|---|---|
| `policy_version` | integer | yes | MUST be `1`. Any other value → `PERMISSIONS_VERSION_UNSUPPORTED`. |
| `policy_name` | string | yes | Human name, e.g. `"default"`. Reported in `initialize` capabilities as `approval_policy`. |
| `default_action` | enum | no | Default `deny` for destructive families, `ask` otherwise — see §3. This key, if present, may only be `"ask"` or `"deny"`; `"allow"` here is a config error (a global default-allow is forbidden). |
| `[[rules]]` | array of tables | yes (≥1) | Ordered rule list. Evaluation is in array order; last match wins. |
| `[agents.<name>]` | table (×0..n) | no | Per-agent overrides (§5). `<name>` is an agent id, e.g. `plan`, `foreground`, `learning_pass`, `driver`. |
| `[sandbox]` | table | no | Sandbox settings (§6). |

### 2.2 `[[rules]]` — one rule

| Key | Type | Required | Rule |
|---|---|---|---|
| `id` | string | yes | Unique rule id, `[a-z0-9][a-z0-9_-]{0,63}`. Returned as `policy_rule_id` in `tool_calls` and in denial messages, so a denial is always attributable to a rule. |
| `action` | enum | yes | `"allow"` \| `"ask"` \| `"deny"`. |
| `tool` | string | yes | Tool name (`bash`, `read`, `write`, `edit`, `search`, `fetch`, `websearch`, `git`, `question`, `task`, `skill`, `session_search`) or `"*"` (all tools). |
| `pattern` | string | no | Granular match pattern, tool-specific (§2.3). Omitted = matches all invocations of that tool. |
| `cwd` | string | no | If present, the rule matches only when the call's cwd is at or under this absolute path. |
| `comment` | string | no | Human note, ≤ 200 chars, explaining WHY the rule exists. Recommended for every `allow` of a destructive action. |

**Semantics of the three actions (frozen):**

- `allow` — run without asking. Recorded in the tool-call row.
- `ask` — the driver/agent MUST obtain approval before running. In driver
  mode this is the `approved` flag (§5.3 of the driver protocol):
  `approved: false` → denied (returned as `isError: true` with
  `data.error_code = "PERMISSION_DENIED"`); `approved: true` → runs, for
  THIS call only. In standalone mode `ask` pauses for the operator's
  decision in the TUI. An `ask` rule can never be satisfied by a config
  default — only by a per-call approval.
- `deny` — never runs. No flag, override, or per-call approval can
  overturn a `deny` (the `approved: true` flag overrides `ask` only).
  A denied call is recorded (`status='denied'`, `policy_rule_id` set).

### 2.3 Pattern language (frozen, per tool)

Patterns are matched against a tool-specific match string. The pattern
syntax is a **glob** (`*` any run, `?` one char, `**` across `/` for paths)
plus an optional `!` prefix meaning "NOT this pattern" (negation applies
to that rule's match only). Patterns are NOT regular expressions in v1 —
regex support is a future minor bump, not a silent extension. A pattern
that fails to parse is a config error naming the rule id.

| Tool | Match string | Examples |
|---|---|---|
| `bash` | The command line as invoked (first token + arguments, single-spaced) | `git status*` (allow), `rm -rf *` (deny), `*curl*` (ask) |
| `read` / `write` / `edit` | The target path, project-relative when inside the project, absolute otherwise | `src/**` (allow read), `*.env*` (ask — see §4), `/etc/**` (deny) |
| `search` / `fetch` / `websearch` | The query / URL | `https://docs.*` (allow fetch) |
| `git` | The git subcommand + args | `git status*`, `git diff*` (allow); `git push*` (ask); `git reset --hard*` (deny) |
| `question` / `task` / `skill` / `session_search` | The tool name (pattern usually omitted) | — |

**Destructive-command list (frozen minimum):** the following `bash`
patterns MUST be denied unless a later, explicit, commented `allow` rule
names them (last-match-wins means the operator can still allow a specific
one deliberately — the default below is what ships when the operator writes
no rule): `rm -rf *`, `rm -r *`, `mkfs*`, `dd *of=/dev/*`, `shutdown*`,
`reboot*`, `chmod -R 777 *`, `chown -R *`, `* > /dev/sd*`, `curl * | sh`,
`wget * | sh`, `* | sudo *`, `sudo *`. This list is the shipped default
policy's content, not a code constant — the operator's file is
authoritative, and `defter config check` warns (does not fail) when a
shipped-list pattern has no covering rule.

### 2.4 The secrets-file rule (frozen)

- **Any `read` / `write` / `edit` / `search` targeting a secrets file is
  `ask`, at minimum, regardless of other rules** — unless a rule explicitly
  denies it (deny wins by last-match, so a later deny still denies).
- Secrets-file match: any path whose basename matches `*.env*`
  (covers `.env`, `.env.local`, `foo.env`, `.envrc` is NOT matched —
  only the `*.env*` glob), OR whose basename is in the frozen list
  (`credentials*`, `*secret*`, `*.pem`, `*.key`, `id_rsa*`), OR that lies
  under `~/.ssh/`, `~/.aws/`, `~/.gnupg/`, `~/.netrc`.
- The rule is implemented as a **built-in first rule** (evaluated before
  the operator's rules, but still subject to last-match-wins — an operator
  rule AFTER it can still allow or deny; an operator rule cannot silently
  remove it, because the built-in rule is always present in the evaluated
  list). Its rule id is `"builtin-secrets-file"` and it appears in
  `policy_rule_id` when it fires.
- Rationale (plan §2.5): `read` is allow except secrets files
  (`*.env*` → ask). The extension to `write`/`edit`/`search` is a
  deliberate hardening in this contract: writing a secrets file is at
  least as sensitive as reading one.

### 2.5 Per-agent overrides (`[agents.<name>]`)

```toml
[agents.plan]
# The plan agent denies edits except Markdown plan files (plan §2.5).
[[agents.plan.rules]]
id = "plan-no-edits"
action = "deny"
tool = "edit"
comment = "Plan agent may not edit code."

[[agents.plan.rules]]
id = "plan-md-edits"
action = "allow"
tool = "edit"
pattern = "**/*.md"
comment = "…except Markdown plan files (last-match-wins: this allow follows the deny)."
```

Rules:

- An agent's rules are evaluated AFTER the global `[[rules]]` list, in
  array order, still last-match-wins across the combined list. An agent
  rule can therefore narrow (or, deliberately, widen) a global rule for
  that agent only.
- An agent override can NEVER turn a global `deny` into an `allow` for a
  destructive action — a `deny` in the global list is a floor. (It CAN
  turn a global `allow` into `ask`/`deny` for that agent.) Violation →
  config error naming the agent and rule.
- Agent names are free-form ids; unknown agent names in config are an
  error only if the binary is asked to run as that agent and no such agent
  exists — otherwise they are ignored with a warning.
- The `plan` agent's shipped default (above) is part of the frozen default
  policy file shipped in `examples/permissions.example.toml`.

### 2.6 `[sandbox]`

| Key | Type | Default | Rule |
|---|---|---|---|
| `enabled` | boolean | `true` | When `false`, DefterCode runs policy-only and logs a warning at every startup (`SANDBOX_DISABLED`). Disabling is an operator choice, recorded in the ledger. |
| `backend` | enum | `"auto"` | `"auto"` \| `"landlock"` \| `"bubblewrap"` \| `"seatbelt"` \| `"none"`. `"auto"` picks the best available on the OS. An unavailable requested backend → startup warning + fallback to the next available, logged; `"none"` is the explicit policy-only choice. |
| `network` | enum | `"allow"` | `"allow"` \| `"deny"` for tool-spawned processes' network access (fetch/websearch go through the harness's own client, not the sandbox). Default `allow` in v1; `deny` is the hardened option. |

Sandbox failure modes: if the sandbox cannot be entered for a call, the
call is DENIED (fail closed) unless `sandbox.enabled = false`.

## 3. Default resolution (frozen)

For an action with NO matching rule (after built-ins, global rules, and
agent rules):

| Action family | Default |
|---|---|
| `read`, `search` (non-secrets paths) | `allow` |
| `session_search`, `question`, `skill` (read side) | `allow` |
| Everything else (`write`, `edit`, `bash`, `git` mutating, `fetch`, `websearch`, `task`, `skill` write side) | `deny` |
| Any action touching a secrets file (§2.4) | `ask` (built-in rule fires, so this row is reached only if the built-in is somehow absent — it never is) |

`default_action` in the file may tighten (not loosen) these defaults:
setting it to `"ask"` makes unmatched non-read actions `ask` instead of
`deny` — that is a LOOSENING of the destructive default and is therefore
a config error. Setting it to `"deny"` is allowed (it is already the
default for destructive actions; it additionally makes unmatched `read`
actions `deny`, which is a valid hardened posture). In short: the only
permitted value with any effect is `"deny"`.

## 4. Validation rules (frozen)

1. Unknown keys anywhere → error `PERMISSIONS_UNKNOWN_KEY`, naming the key.
2. Duplicate rule `id`s → error. Unknown `tool` names → error (except `"*"`).
3. Bad glob syntax → error naming the rule id.
4. Agent override widening a global `deny` on a destructive action → error.
5. `default_action = "allow"` → error.
6. Both `permissions.toml` and inline `[permissions]` present → error
   `PERMISSIONS_AMBIGUOUS`.
7. Validation runs at startup and on `defter config check`. On failure the
   policy is treated as unloaded (fail closed, `-32010` in driver mode).

## 5. Example policy

`examples/permissions.example.toml` — the shipped default: `read`/`search`
allow (secrets → ask via the built-in rule), `write`/`edit` ask inside the
project and deny outside it, destructive `bash` patterns denied (§2.3),
`git push` ask, `plan` agent overrides as in §2.5.

## 6. What is deliberately NOT frozen here

- Regex patterns (glob only in v1).
- The sandbox backend implementations (Phase 1, slice 1.7 — this contract
  freezes only the config surface and the fail-closed posture).
- Network sandboxing for tool processes beyond the `network` flag.
- Approval UX in the TUI for standalone `ask` (Phase 1, slice 1.2).

## 7. Phase 1 implementation notes (slice 1.7 — NOT frozen)

How the frozen contract above is implemented in `defter-core`
(`crates/defter-core/src/safety/`). This section records readings and
fixes made while implementing; it does not change any frozen rule, and a
future contract bump may supersede any item here.

### 7.1 Rust API mapping

| Contract concept | Rust API |
|---|---|
| Policy file (`permissions.toml`) | `safety::Policy::from_toml_str` / `from_file`; shipped default is `safety::DEFAULT_POLICY_TOML` (embedded `docs/contracts/examples/permissions.example.toml`, byte-identical by unit test) |
| `decide` | `Policy::decide(tool_name, args: &serde_json::Value, cwd: &Path) -> Decision::{Allow, Ask(String), Deny(String)}`; `decide_as(agent, …)` adds per-agent overrides. `args` is the tool call's arguments object; the match string is extracted per §2.3 (`command`/`cmd` for `bash`, `path`/`file` for `read`/`write`/`edit`, `query` for `search`, `url` for `fetch`/`websearch`, `args` array joined for `bash`/`git`). A `DecisionRecord` (`decide_as` return) additionally carries the firing `rule_id` for the `tool_calls` row. |
| Fail-closed (§1.3) | `Policy::fail_closed()`: every decision is `Deny` until a valid policy loads. |
| Secrets file (§2.4) | `safety::is_secrets_path(path)`. |
| Sandbox (§2.6) | `safety::Sandbox::try_enter(write_dirs) -> SandboxOutcome::{Entered, Fallback, Disabled}`; `Sandbox::wrap_command(...)` for `bwrap` child processes. |
| Snapshot/rollback | `safety::Snapshot::take(path) -> Snapshot`, `safety::rollback(&snapshot)` (plan §2.5, §3.5). |
| Diff review | `safety::DiffReview::render(&FileDiff) -> String` (unified diff, 3 lines context); the approve/deny outcome is `safety::ReviewOutcome`, decided by the TUI/driver, never by the renderer. |

Every decision is logged via `tracing::info!` with `tool`, `args`
(truncated to 512 chars — never file contents), `decision`, `reason`,
`rule_id`. Nothing in this module writes to stdout.

### 7.2 Readings taken where the frozen text is ambiguous

- **`default_action = "ask"` is a config error.** §2.1 permits `"ask"`
  or `"deny"`; §3 says `"ask"` would loosen the destructive default and
  is therefore a config error. The loader follows §3: only `"deny"` is
  accepted (it hardens unmatched reads to deny); `"allow"` and `"ask"`
  both fail validation.
- **`.envrc` is NOT a secrets file.** §2.4 says the `*.env*` glob covers
  `.env`, `.env.local`, `foo.env`, and explicitly that `.envrc` is NOT
  matched — but a literal `*.env*` glob WOULD match `.envrc`. The
  implementation follows the explicit statement: the env check is a
  literal test (`.env`, `.env.*`, `*.env`, `*.env.*`), not the bare glob.
  If a future bump wants the literal glob, this note is the place to
  record the change.
- **`mcp` is a known tool name.** The §2.2 tool table omits `mcp`, but
  the cross-slice tool list names it, so the loader accepts it; a rule
  naming any other unknown tool is a config error.
- **Path patterns also match the basename.** §2.3's examples (`*.env*`
  for `read`) only work at any depth if a pattern may match the
  basename as well as the whole (project-relative) path. The matcher
  tries the whole path first, then the basename.
- **Glob mode depends on the tool.** For `read`/`write`/`edit`, `*`
  never crosses `/` (only `**` does); for `bash`/`git`/`fetch`/
  `websearch`/`search` the match string is a command line or query, so
  `*` crosses `/` — otherwise `rm -rf *` would not match `rm -rf /`.

### 7.3 Shipped-default fix: blanket allows vs the built-in secrets rule

The example file as frozen had `read-project` allow `read` with pattern
`**` and `search-project` allow `search` with no pattern. Under
last-match-wins the built-in secrets rule (evaluated FIRST, §2.4) is
overridden by those later allows, so a `.env` read was ALLOWED — the
opposite of what §5 promises ("secrets → ask via the built-in rule").
Slice 1.7 fixed the shipped default only (the frozen contract text is
unchanged): both rules now use pattern `!*.env*`, so everything except
secrets files is allowed and the built-in ask stands for `.env*` files.
Unit tests assert `read .env` → `Ask` under the default policy.

Residual gap, recorded honestly: the `!*.env*` guard covers only the
`*.env*` secrets pattern. The other §2.4 patterns (`credentials*`,
`*secret*`, `*.pem`, `*.key`, `id_rsa*`, `~/.ssh/*`, …) are still
overridden by a blanket `read` allow in the shipped default, because one
glob cannot express "everything except all of these". A v1.1 contract
bump should close this — e.g. an explicit per-rule
`secrets_override: true` flag, or evaluating the built-in rule last for
rules that do not explicitly name a secrets pattern.

### 7.4 Sandbox fallback, as implemented and observed

- `Sandbox::try_enter` attempts landlock (current process, Linux) for
  `backend = "auto"` / `"landlock"`. On this box (kernel
  7.0.0-44-generic, 3 Dec 2026) landlock IS available and `try_enter`
  enters it: `/` read-only, the given write dirs read-write. Quirk:
  `landlock_create_ruleset` with an EMPTY handled mask returns `ENOSYS`
  on this kernel while a non-empty mask succeeds, so the availability
  probe uses a non-empty mask.
- When landlock is unavailable, `try_enter` returns
  `SandboxOutcome::Fallback` with a reason naming what was tried and
  what to use instead, and logs it via `tracing::warn`. It never fails
  hard and never claims a sandbox is active. `backend = "bubblewrap"`
  always falls back from `try_enter` (bwrap confines children, not the
  current process); `backend = "seatbelt"` falls back on non-macOS
  (seatbelt is not implemented in Phase 1).
- `Sandbox::wrap_command` runs a tool child under `bwrap` when installed
  (`/` read-only, write dirs bound read-write, fresh `/tmp`,
  `--die-with-parent`, `--unshare-net` when `network = deny`); when
  `bwrap` is unavailable it returns the plain command and logs a
  warning. Callers that must deny rather than run unsandboxed check
  `Sandbox::child_sandbox_available()` first — the fail-closed posture
  of §2.6 is enforced by the caller, not by this module's reporting.
- `try_enter` is process-wide and irreversible: call it once, early, in
  a process whose only job is the sandboxed work — never in the test
  runner or another long-lived process.

