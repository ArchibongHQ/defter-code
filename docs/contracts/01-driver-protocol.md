# Agent-Driver JSON-RPC Protocol — v1.0.1 FROZEN

**Contract:** `driver-protocol` · **Version:** 1.0.1 · **Frozen:** 2026-12-03 (WAT)
**Status:** FROZEN — see `CONTRACTS.md` for what requires a version bump.
**Source in plan:** DefterCode plan §4.2 (agent-driver mode), §2.5 (tool rules),
§2.7 (sessions/skills/memory stores). Clean-room: defined from the plan's
descriptions only; no text, strings, or endpoints copied from any reference
project.

## 1. Purpose and scope

DefterCode in driver mode is a **local tool executor with no language-model
call inside it**. A driver (a coding agent, running in the Muse runtime) does all
reasoning and sends tool calls; DefterCode executes shell/file/web tools fast
and returns results. The driver burns the language-model tokens; DefterCode
burns zero language-model tokens in this mode. Its observable costs (tool
calls, wall-clock, bytes) are logged so they can be reported.

Out of scope for v1: streaming tool results, bidirectional notifications
from DefterCode to the driver other than responses, multi-client sessions,
remote transport. All of those are v2 proposals, not v1 behaviour.

## 2. Transport

| Item | Rule (frozen) |
|---|---|
| Transport | Standard input / standard output of the `defter --driver` process. No socket, no HTTP, no file transport in v1. |
| Framing | **Newline-delimited JSON (NDJSON): one JSON-RPC 2.0 message per line**, UTF-8, terminated by `\n`. A message larger than 1 MiB on stdin is rejected with `-32700` (see §7) and the connection is NOT torn down. |
| Direction | Driver → DefterCode: requests and notifications. DefterCode → driver: responses only, one per request, in any order (responses carry the request `id`). |
| Logging | DefterCode MUST NOT write anything to stdout except protocol responses. All diagnostics go to stderr (structured JSONL) or to the log file. A stray stdout write is a protocol violation. |
| Encoding | JSON only. Numbers are JSON numbers; durations are integer milliseconds; timestamps are RFC 3339 UTC strings (`2026-12-03T12:00:00Z`). |
| Shutdown | `shutdown` (§5.8) is the only clean exit. On EOF on stdin DefterCode exits 0 after finishing any in-flight tool call up to its timeout, then abandoning it. On SIGTERM/SIGINT it attempts the same graceful path with a 5 s cap, then exits. |

## 3. Version negotiation

- Field: `protocol_version`, a string `"MAJOR.MINOR"` (v1: `"1.0"`).
- The driver sends its version in `initialize.params.protocol_version`.
  DefterCode replies with its own version in `initialize.result.protocol_version`.
- **Tolerance rule (frozen):** the two sides MUST accept each other when the
  major versions are equal and the minor versions differ by **at most 1**
  (`|minor_a − minor_b| ≤ 1`). Major mismatch → DefterCode replies with
  error code `-32001` (`PROTOCOL_VERSION_UNSUPPORTED`) and exits with code 2
  after sending the response. Minor difference of 2 or more → same error.
- Each side MUST implement only the intersection of the two versions' methods:
  a method absent from the older side's version is unavailable, and calling it
  returns `-32601` (method not found). v1.0 has no optional methods, so in
  practice the intersection is the full v1.0 method set when both sides are
  1.0 or 1.1.
- `protocol_version` is also echoed in every error response's `data`
  where the error is version-related, so the driver can log the mismatch.

## 4. Envelope — exact shapes

### 4.1 Request (driver → DefterCode)

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/call",
  "params": { "...": "..." }
}
```

| Field | Type | Required | Rule |
|---|---|---|---|
| `jsonrpc` | string | yes | MUST be exactly `"2.0"`. Anything else → `-32600`. |
| `id` | string or integer | yes for requests | Client-chosen; echoed verbatim in the response. MUST be unique per in-flight request. Notifications (no `id`) are NOT supported in v1 — a message without `id` is rejected with `-32600`, except that a message with `method` and no `id` is never acted on. |
| `method` | string | yes | One of the §5 methods. Unknown → `-32601`. |
| `params` | object | yes | Method-specific object (§5). MUST be an object, never an array or scalar. Missing `params` → treated as `{}` only for methods whose params are all optional (`shutdown`); for all others → `-32602`. |

### 4.2 Success response (DefterCode → driver)

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "result": { "...": "..." }
}
```

| Field | Type | Rule |
|---|---|---|
| `jsonrpc` | string | `"2.0"`. |
| `id` | string or integer | The request's `id`, verbatim. |
| `result` | object | Method-specific (§5). Always an object in v1. |

### 4.3 Error response

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "error": {
    "code": -32000,
    "message": "Tool execution failed",
    "data": { "tool": "bash", "detail": "..." }
  }
}
```

| Field | Type | Rule |
|---|---|---|
| `error.code` | integer | From §7. |
| `error.message` | string | Short human-readable sentence. MUST NOT contain secrets, keys, or full file contents. |
| `error.data` | object (optional) | Machine-readable detail. Keys are method/error specific; unknown keys MUST be ignored by the driver. MUST NOT contain secrets. |

A response MUST contain exactly one of `result` / `error`, never both, never
neither.

### 4.4 Tool-result content shape (inside `tools/call` result)

Tool output is NOT raw text. It is a structured content block so the driver
can distinguish success, failure, and truncation without parsing prose:

```json
{
  "content": [
    { "type": "text", "text": "...bounded output..." }
  ],
  "isError": false,
  "duration_ms": 42,
  "truncated": false,
  "truncated_bytes": 0
}
```

| Field | Type | Rule |
|---|---|---|
| `content` | array of `{type, text}` | `type` is `"text"` in v1. `text` is the bounded output (§6.3). Empty output → `[{ "type": "text", "text": "" }]`, never an empty array. |
| `isError` | boolean | `true` when the tool ran and failed (non-zero exit, timeout, tool-level error). Transport/permission errors are JSON-RPC errors (§7), NOT `isError: true` — except a permission *denial* of an otherwise valid call, which is returned as `isError: true` with `content` explaining the denial and `error_code` in `data` (see §5.3), so the driver can retry with approval. |
| `duration_ms` | integer ≥ 0 | Wall-clock execution time, excluding protocol framing. |
| `truncated` | boolean | `true` iff output was cut by the cap (§6.3). |
| `truncated_bytes` | integer ≥ 0 | Bytes omitted. 0 when `truncated` is false. |

## 5. Methods

All methods are request/response in v1 (no streaming, no server push). There are no server
notifications and no subscriptions.

### 5.1 `initialize`

First request on every connection. No other method (except `shutdown`) may be
called before a successful `initialize`; doing so returns `-32002`
(`NOT_INITIALIZED`).

**Request `params`:**

| Field | Type | Required | Rule |
|---|---|---|---|
| `protocol_version` | string `"MAJOR.MINOR"` | yes | Driver's version (§3). |
| `client_name` | string | yes | e.g. `"agent"`. Free-form identifier, ≤128 chars. |
| `client_version` | string | yes | Driver version string, ≤64 chars. |
| `capabilities` | object | no | Driver-declared capabilities. v1 keys: `supports_approval_flag` (boolean, default `false` — whether the driver will ever send `approved: true`); `max_response_bytes` (integer, default 1 MiB — advisory cap the driver asks DefterCode to respect when bounding `tools/call` text). Unknown keys ignored. |
| `cwd` | string | no | Default working directory for tool calls in this session (absolute path). If omitted, DefterCode's process cwd at startup. `tools/call` may override per call (§5.3). |

**Success `result`:**

| Field | Type | Rule |
|---|---|---|
| `protocol_version` | string | DefterCode's version, e.g. `"1.0"`. |
| `server_name` | string | `"deftercode"`. |
| `server_version` | string | DefterCode release version, e.g. `"0.1.0"`. |
| `capabilities` | object | `tools` (array of tool descriptors — same shape as `tools/list` result, §5.2), `session_search` (boolean), `skills` (boolean), `memory` (boolean), `approval_policy` (string: the active policy name, e.g. `"default"`), `max_output_bytes` (integer, §6.3), `default_timeout_ms` (integer, §6.2). |
| `session_id` | string | Driver-session identifier created for this connection (UUID v4). Used in logs and in `session/*` results; it is NOT a persisted session unless a tool call creates one (see §5.4). |

**Errors:** `-32001` version unsupported; `-32602` malformed params.

### 5.2 `tools/list`

**Request `params`:** `{}` (empty object; no fields in v1).

**Success `result`:**

```json
{
  "tools": [
    {
      "name": "bash",
      "description": "Run a shell command in the project directory.",
      "input_schema": { "type": "object", "properties": { "...": "..." }, "required": ["..."] },
      "output_cap_bytes": 204800
    }
  ]
}
```

| Field | Type | Rule |
|---|---|---|
| `tools` | array | Every tool the driver may call in this session, in registry order. Tool names are the frozen v1 set: `bash`, `read`, `write`, `edit`, `search`, `fetch`, `websearch`, `git`, `question`, `task`, `skill`, `session_search`. A build that omits a tool omits it from this list; the driver MUST NOT call a tool absent from this list. |
| `tools[].name` | string | Tool name, as above. |
| `tools[].description` | string | One sentence, ≤200 chars. |
| `tools[].input_schema` | object | JSON Schema (draft 2020-12 subset) for that tool's `arguments` object. The driver MUST validate arguments against it before sending; DefterCode validates again and returns `-32602` on violation. |
| `tools[].output_cap_bytes` | integer | Per-tool output cap (§6.3); defaults to the global cap when absent. |

**Errors:** `-32002` if called before `initialize`.

### 5.3 `tools/call`

**Request `params`:**

| Field | Type | Required | Rule |
|---|---|---|---|
| `name` | string | yes | Tool name from `tools/list`. Unknown → `-32602` with `data.tool` set. |
| `arguments` | object | yes | Tool-specific arguments, validated against the tool's `input_schema`. |
| `timeout_ms` | integer | no | Per-call timeout. Default `120000` (120 s, plan §2.5). Min `1000`, max `600000` (10 min). Out of range → clamped to the nearest bound and the clamp noted in `result.data.timeout_clamped` (boolean) — clamping, not an error, so a driver typo cannot hang a call forever. |
| `cwd` | string | no | Absolute path overriding the session default for this call only. MUST be inside the project root (see §6.1); outside → `-32003` (`CWD_NOT_ALLOWED`). Relative paths are rejected (`-32602`). |
| `approved` | boolean | no | **Approval flag semantics (frozen):** default `false`. `false` means "apply the permission policy as configured" — an action the policy marks `ask` is DENIED (returned as `isError: true`, §4.4) and an action marked `deny` is denied. `true` means "the driver has deliberately approved this specific call" — it overrides an `ask` verdict for THIS call only, never a `deny` verdict, never a policy change, and never a future call. `approved: true` MUST be set deliberately per call by the driver; a driver that sets it on every call is misusing the protocol and DefterCode logs a warning per session when >50% of calls in a session carry it. The flag is recorded in the `tool_calls` ledger row for the call. |

**Success `result`:** the §4.4 content shape, plus:

| Field | Type | Rule |
|---|---|---|
| `tool_call_id` | string | UUID v4 for this execution, recorded in SQLite `tool_calls`. |
| `data` | object (optional) | Tool-specific structured data (e.g. `exit_code` for `bash`, `diff` summary for `write`/`edit`). Keys are tool-specific and additive; the driver MUST ignore unknown keys. |

**Permission-denied shape:** NOT a JSON-RPC error. HTTP-style denial is a
success-envelope response with `isError: true`, `content[0].text` stating
the denial and the policy rule that fired, and `data.error_code =
"PERMISSION_DENIED"`, `data.policy_rule` = the matched rule id. Rationale:
the call was well-formed and executed (the policy check is part of
execution); the driver needs the denial as a tool result it can reason
about, not as a transport failure.

**Errors (JSON-RPC error envelope):** `-32602` unknown tool / bad arguments /
bad cwd shape; `-32003` cwd outside project root; `-32004` tool timeout
(the process group was killed — see §6.2; the response still reports
`duration_ms` and `data.timed_out: true`); `-32005` tool crashed the
executor path (DefterCode-side bug — the tool process itself failing is
`isError`, not this); `-32006` budget exceeded (session/day token or
tool-call cap hit — in driver mode the LLM-token caps do not apply, but the
tool-call and wall-clock caps do; see §6.4).

### 5.4 `session/list`

Lists persisted sessions from SQLite (DefterCode's own sessions, plus any
session created by driver-mode tool calls that wrote to the store).

**Request `params`:**

| Field | Type | Required | Rule |
|---|---|---|---|
| `limit` | integer | no | Default `20`, min `1`, max `100`. Out of range → clamped. |
| `offset` | integer | no | Default `0`, ≥ 0. |
| `status` | string | no | Filter: `"active"`, `"archived"`, `"ended"`, or omitted (all). Other values → `-32602`. |
| `query` | string | no | Optional FTS5 `MATCH` query over session messages. Empty string = no filter. Invalid FTS5 syntax → `-32602` with `data.detail` naming the syntax problem; DefterCode MUST NOT pass raw driver text to SQLite without this validation path. |

**Success `result`:**

```json
{
  "sessions": [
    {
      "id": "uuid",
      "title": "…",
      "status": "active",
      "created_at": "2026-12-03T10:00:00Z",
      "updated_at": "2026-12-03T11:00:00Z",
      "message_count": 42,
      "cwd": "/home/peter/project"
    }
  ],
  "total": 1,
  "limit": 20,
  "offset": 0
}
```

`total` is the count matching the filter, not the page size.

### 5.5 `session/read`

**Request `params`:**

| Field | Type | Required | Rule |
|---|---|---|---|
| `session_id` | string | yes | UUID from `session/list`. Unknown → `-32007` (`SESSION_NOT_FOUND`). |
| `limit` | integer | no | Default `100`, min `1`, max `1000`. Clamped. |
| `offset` | integer | no | Default `0`. Messages are returned oldest-first. |
| `include_tool_calls` | boolean | no | Default `true`. When `false`, tool-call messages are replaced by a one-line placeholder naming the tool and its outcome, so the driver can skim. |

**Success `result`:** `{ "session": { …same fields as §5.4… }, "messages": [ { "id": int, "role": "user|assistant|tool", "content": "…", "created_at": "…", "tool_call_id": "uuid|null", "tool_name": "…|null" } ], "total_messages": int, "limit": int, "offset": int }`.
Message `content` is bounded per message (10 KB head+tail, §6.3); a bounded
message carries `"truncated": true`.

### 5.6 `skills/list`

**Request `params`:** `{ "status": "trusted|proposed|archived" (optional), "limit": int (default 50, max 200), "offset": int (default 0) }`.

**Success `result`:** `{ "skills": [ { "name": str, "description": str, "version": str, "status": str, "category": str, "origin": "user|agent", "updated_at": str } ], "total": int, "limit": int, "offset": int }`. This is the L0
index only (names + descriptions) — bodies are never returned here.

### 5.7 `skills/read` and `memory/read`

**`skills/read` params:** `{ "name": string (required) }`. Unknown skill →
`-32008` (`SKILL_NOT_FOUND`). **Result:** `{ "name": str, "description": str,
"version": str, "status": str, "origin": str, "provenance": { "source": str,
"revised_at": str|null, "revision_note": str|null }, "body": str }`. `body`
is the full skill text, capped at 15 KB by the skill contract (§4 of the
skill-frontmatter contract); a body at the cap is returned whole, never
truncated — the cap is enforced at write time, so a read never truncates.

**`memory/read` params:** `{ "scope": "user|box|all" (default `"all") }`.
**Result:** `{ "user": { "text": str, "char_count": int, "cap_chars": 1375,
"updated_at": str|null }, "box": { "text": str, "char_count": int,
"cap_chars": 2200, "updated_at": str|null } }`. The omitted scope is returned
as `null`. `text` is the exported projection (regenerated from SQLite);
char counts are enforced in code at write time.

### 5.8 `shutdown`

**Request `params`:** `{}` or omitted. **Success `result`:**
`{ "ok": true, "session_id": str }`. After sending the response DefterCode
flushes the SQLite WAL, closes the store, and exits 0 within 5 s. A second
`shutdown` is answered the same way if the process is still alive. Any
request after `shutdown` (other than a repeated `shutdown`) gets `-32009`
(`SHUTTING_DOWN`).

## 6. Safety rules the driver inherits

These are not advisory: the driver enforces them even when the driver asks
otherwise, except where the `approved` flag explicitly permits an override
(§5.3).

### 6.1 Working-directory pinning

- Every tool call executes with a cwd inside the **project root** (the
  directory DefterCode was started in, or the `cwd` from `initialize` if it
  is inside that root). A `cwd` outside the root → `-32003`.
- Symlink escape: the resolved (canonicalised) cwd MUST be inside the
  resolved project root; a symlink pointing outside is rejected the same way.
- Environment scrubbing: secret-shaped environment variables are removed
  from the child process environment before execution (any variable whose
  name matches `*_KEY`, `*_TOKEN`, `*_SECRET*`, `*_PASSWORD*`, `*_AUTH*` is
  dropped unless it is on an explicit per-project allowlist in the
  permission policy). The driver cannot pass secrets through tool arguments
  to recover them — arguments are logged redacted.

### 6.2 Timeouts and process-group kill

- Default tool timeout 120 s; per-call override via `timeout_ms` (§5.3).
- On timeout DefterCode kills the **whole process group** (`kill -9` to the
  group) within 100 ms of the deadline. A `setsid` escape (child starting a
  new session) is documented as out of reach of the group kill and is
  recorded in the tool-call row (`data.kill_escaped: true` if detected).
- `initialize` itself must complete within 10 s or the process exits 2.
- No single `tools/call` may run longer than 600 s under any flag.

### 6.3 Output caps

- Global tool-output cap: **~200 KB** (204,800 bytes) per call, head+tail
  split with an omission marker (`… [N bytes omitted] …`) inserted between
  head and tail. Oversized text is spooled to a backing file under the
  session store and replaced in the response by a bounded preview plus the
  spool path (driver may `read` the spool file through a later `tools/call`
  if it needs the rest — the spool path is inside the project store, never
  outside it).
- `session/read` message cap: 10 KB per message, head+tail.
- `initialize` response cap: the tool list is bounded by the registry; no
  per-response cap beyond the 1 MiB stdin/stdout message limit (§2).
- If spooling/retention fails, the call fails operationally (`-32005`) rather
  than returning a lossy success with no record of the loss.

### 6.4 Budgets (driver mode)

- LLM-token caps do NOT apply in driver mode (there is no LLM call inside
  DefterCode). Tool-call count and wall-clock caps DO apply: defaults
  `max_tool_calls_per_session = 1000`, `max_wall_clock_ms_per_session =
  3_600_000` (1 h), configurable in `config.toml` (§2 of the provider-config
  contract). Hitting a cap returns `-32006`; the session is not destroyed —
  a later call after the operator raises the cap succeeds.
- Every call is logged to SQLite `tool_calls` (tool, arguments hash —
  never raw secrets — duration, outcome, `approved` flag, truncation).

### 6.5 Fail-closed rule (frozen)

**`defter --driver` MUST refuse to start if a provider key is configured
for the driver process.** The check, in order, at startup before any
protocol I/O:

1. Environment: `DEFTER_API_KEY` set and non-empty → refuse. Any
   environment variable matching `*_API_KEY` set and non-empty → refuse.
2. Config file: any `[providers.*]` entry carrying a `api_key` /
   `api_key_env` value that resolves to a non-empty key for this process →
   refuse. (The schema forbids keys in the file at all — §2 of the
   provider-config contract — so any key found here is already a config
   violation; the driver check treats it as a refusal, not a warning.)
3. On refusal: print one line to stderr
   (`driver mode refuses to start: provider key configured (<source>)`),
   exit code 3, and write NOTHING to stdout (no protocol response — the
   driver has not sent `initialize` yet and must not receive a malformed
   handshake).
4. The point of the mode is that there is no language model inside it; a
   configured key means the process is not in the mode it claims. There is
   no override flag for this rule in v1. If a future version adds one, that
   is a MAJOR version bump.

## 7. Error codes (frozen)

JSON-RPC standard codes keep their standard meanings:

| Code | Name | Meaning |
|---|---|---|
| `-32700` | Parse error | Invalid JSON / message > 1 MiB / not UTF-8. |
| `-32600` | Invalid Request | Not a valid JSON-RPC 2.0 request object (bad `jsonrpc`, missing `id`, non-object `params`, notification used). |
| `-32601` | Method not found | Unknown method, or method unavailable at the negotiated version. |
| `-32602` | Invalid params | Bad/missing/invalid parameters, unknown tool, argument schema violation. |
| `-32603` | Internal error | DefterCode-side bug with no more specific code. |

DefterCode-specific codes (range `-32000`…`-32099`, frozen):

| Code | Name | Meaning |
|---|---|---|
| `-32000` | Tool execution failed | Reserved generic tool failure (prefer `isError: true` in the result; use this code only when no result can be formed). |
| `-32001` | `PROTOCOL_VERSION_UNSUPPORTED` | Major mismatch or minor difference > 1 (§3). |
| `-32002` | `NOT_INITIALIZED` | Method called before successful `initialize`. |
| `-32003` | `CWD_NOT_ALLOWED` | `cwd` outside the project root or unresolvable. |
| `-32004` | `TOOL_TIMEOUT` | Tool exceeded its timeout; process group killed. |
| `-32005` | `TOOL_EXECUTOR_ERROR` | DefterCode-side execution failure (incl. spool/retention failure). |
| `-32006` | `BUDGET_EXCEEDED` | Session tool-call or wall-clock cap hit. |
| `-32007` | `SESSION_NOT_FOUND` | Unknown `session_id`. |
| `-32008` | `SKILL_NOT_FOUND` | Unknown skill name. |
| `-32009` | `SHUTTING_DOWN` | Request after `shutdown`. |
| `-32010` | `PERMISSION_POLICY_ERROR` | The permission policy file is malformed or unloaded; all `ask`/`deny` decisions fail closed (deny) until it loads. Returned for `tools/call` only. |

Codes `-32011`…`-32099` are reserved for v1.x additions. A client MUST treat
any unknown code in `-32000`…`-32099` as a DefterCode error and MUST NOT
retry it blindly (retry only `-32004`/`-32006` after a backoff, and only if
the call is idempotent — a retried non-idempotent tool call is the driver's
responsibility, not DefterCode's).

## 8. Conformance checklist (Phase 1, slice 1.5 tests)

1. `initialize` → `tools/list` → `tools/call` → `shutdown` completes.
2. Version tolerance: driver at 1.1 vs server at 1.0 (and vice versa)
   handshakes; driver at 2.0 is refused with `-32001`.
3. Fail-closed: process started with `DEFTER_API_KEY` set exits 3 with
   nothing on stdout.
4. `tools/call` with `approved: false` on an `ask` action is denied as
   `isError: true`; with `approved: true` it runs; with `approved: true`
   on a `deny` action it is still denied.
5. Timeout: a `bash` sleep beyond `timeout_ms` is killed as a group
   within 100 ms of the deadline; no child survives.
6. Output cap: a call producing > 200 KB returns `truncated: true` with a
   spool path and an omission marker.
7. Driver writes never appear in the live session transcript (isolation
   test — the reference's curator-takeover failure mode, tested explicitly).
8. Malformed input: bad JSON, missing `id`, unknown method, pre-`initialize`
   call — each returns the §7 code and the connection survives.

## 9. JSON Schema files

Machine-readable schemas for the envelope and each method live in
`schemas/driver-protocol-v1.json`. The Markdown above is normative; the
schema file is a validation aid. Where they disagree, this document wins
and the schema file must be fixed (a patch bump).

## 10. What is deliberately NOT frozen here

- Streaming / notifications / subscriptions (v2 proposal).
- The per-tool `arguments` schemas (frozen with the tool registry in
  Phase 1, slice 1.3 — `tools/list` returns them at runtime; this contract
  freezes only that they are JSON Schema objects and that the driver must
  validate against them).
- The `question` tool's option payload shape beyond `arguments` (same reason).
- Any method beyond the nine in §5.
