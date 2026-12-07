# Plan mode (slice 1.9, DF-1.01 + DF-1.04)

Plan mode is read-only planning before edits: the agent explores
and writes a plan, and touches nothing until the plan is approved.
The enforcement core landed in Phase 1 slice 1.9 (7 Dec 2026):
the mode gate in the tool registry, the two switches, and the
loop's enter/approve/abandon flow. The CLI, TUI, and driver
surfaces below are follow-ups — they are NOT built yet, and this
doc says so plainly rather than describing them as landed.

## The two switches (DF-1.04, T3 Rank 7)

"Plan" is a switch for *how* the agent works; "permission" is a
switch for *what* it may do. The two are independent: toggling one
never moves the other, and each is tested independently of the
other. (When the TUI surface lands, its status bar will show both,
separately, at all times — that is part of the TUI follow-up, not
of the landed core.)

| Switch | Values | Meaning |
|---|---|---|
| Interaction mode | `normal`, `plan` | How the agent works. `plan` = read-only planning. |
| Permission mode | `allow`, `ask`, `deny` | What the agent may do. Hardening-only (below). |

### Permission mode is hardening-only

- `allow` (default) — defer to the permission policy. It does NOT
  mean "allow everything": the contract forbids a global
  default-allow, so no mode loosens a policy `Deny`.
- `ask` — every mutating tool call needs approval, even one the
  policy would allow. Read-only tools are unaffected.
- `deny` — every mutating tool call is denied outright. Read-only
  tools are unaffected.

## What counts as mutating

A tool that can change local state: `write`, `edit`, `bash`
(denied whole — the registry cannot prove a shell command has no
side effect), `task` (a subagent can mutate), `mcp` (an external
tool can mutate), and `git` with a mutating subcommand (anything
outside `git::READ_ONLY_SUBCOMMANDS`: `status`, `diff`, `log`,
`branch`, `show` stay allowed). An unknown git subcommand fails
closed (treated as mutating).

Read-only: `read`, `search`, `session_search`, `question`,
`skill`, `fetch`, `websearch`. The guarantee is **no local state
change**, not no network: `fetch` / `websearch` read the network
and touch no user file, so they stay allowed in plan mode.

## Enforcement

The mode gate runs in `ToolRegistry::dispatch`, BEFORE the policy
gate. A mode `Deny` ignores the per-call `approved` flag (a Deny
is never overturned, same as a policy `Deny`); a mode `Ask` is
satisfied by `approved` for that call only, exactly like a policy
`Ask`. A denial carries `policy_rule` `"plan-mode"` or
`"permission-mode"` so the driver reports it under the existing
`PERMISSION_DENIED` mapping. The policy gate still runs
afterwards: a mode `Allow` / `Ask`-satisfied call can still be
denied by the policy.

The state lives in `safety::PlanModeState`, held by the registry
in an `Arc<Mutex<…>>` shared with `child_registry()`, so a `task`
sub-loop sees the same switches — a subagent cannot escape plan
mode by nesting.

No frozen contract changes: the mode switches are registry state,
not protocol. The permission policy contract
(`05-permission-policy.md`) is untouched.

## Approval (per-plan, one session)

Approving a plan exits plan mode and unblocks writes — for that
plan only. Entering plan mode again with a new plan needs a fresh
approval. Approvals live one session (settled decision 2).

- Loop: `AgentLoop::enter_plan_mode(goal)` drafts the plan and
  saves it as `Draft`; a turn run in plan mode ends with the plan
  `AwaitingApproval` and `TurnOutcome.plan_awaiting_approval`
  true; `approve_plan()` marks it `Active`; `abandon_plan()`
  marks it `Abandoned`. All three save the plan to the session
  store (the 1.1b durable artefact).
- CLI: FOLLOW-UP, not built. Planned surface: `defter print
  --plan-mode <task>` runs a turn read-only and prints the plan
  awaiting approval; `defter plan show --session <id>` prints the
  latest saved plan; `defter plan approve --session <id>` marks it
  `Active` (refuses when there is no plan, or it is already `Done` /
  `Abandoned`). None of these flags or subcommands exists yet.
- TUI: FOLLOW-UP, not built. Planned surface: `/plan` opens the plan
  review (`a` approve, `x` abandon, `Esc` back), with the view,
  state, keys, and `Action::PlanApproved` / `Action::PlanAbandoned`
  wired to a live loop (calling `AgentLoop::approve_plan()`). No
  live loop is wired to the TUI in Phase 1, and no plan view exists
  yet — the status bar showing both switches separately is part of
  this follow-up, not of the landed core.
- Driver: FOLLOW-UP, not built. Planned surface: `defter-driver
  --plan-mode` starts the registry in plan mode (enforcement only,
  no draft plan). Frozen protocol v1.0 unchanged — no new method.
  Plan approval in driver mode needs a protocol v1.1 method and is
  a follow-up.

## Limits (stated plainly)

- Plan mode guarantees no *local* state change. Network reads
  (`fetch`, `websearch`) are allowed.
- `bash` is denied whole in plan mode, including read-only
  commands (`ls`, `cargo test`): verification checks therefore do
  not run in plan mode — they run after approval.
- The TUI plan view and the CLI / driver flags are not built in
  this slice (follow-ups above); plan mode is entered and approved
  through the `AgentLoop` / `ToolRegistry` API only.
- Plan approval in driver mode has no protocol method in v1.0.
