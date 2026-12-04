# DefterCode — Frozen Contracts Index

**Phase 0, slice 0.3 — freeze the contracts.**
**Frozen date:** 2026-12-03 (WAT) · **All contracts:** v1.0 FROZEN.
**Plan:** `~/workspace/scratch/deftercode-plan-2026-12-03/DEFTERCODE_PLAN.md`
(§4.2 driver protocol, §2.6 provider, §2.7 sessions/memory/skills,
§3 loop, §5 Phase 0 slice 0.3).
**Clean-room:** contracts are defined from the plan's descriptions only.
No text, code, prompts, names, strings, or endpoints were copied from any
reference project. The only real provider endpoint named anywhere in this
directory is the plan's own example, Meta Model API
`https://api.meta.ai/v1`; every other endpoint is a placeholder
(`api.example.test`, `127.0.0.1`).

## Contracts frozen

| # | Contract | Version | Frozen | File | Machine-readable |
|---|---|---|---|---|---|
| 1 | agent-driver JSON-RPC protocol | **1.0.1** | 2026-12-03 | `01-driver-protocol.md` | `schemas/driver-protocol-v1.json` |
| 2 | Provider config schema (`config.toml`) | **1.0** | 2026-12-03 | `02-provider-config.md` | `schemas/provider-config-v1.json` |
| 3 | SQLite schema + migrations | **1.0** (`0001_initial`) | 2026-12-03 | `03-sqlite-schema.md` | `migrations/0001_initial.sql` |
| 4 | Skill frontmatter schema | **1.0** | 2026-12-03 | `04-skill-frontmatter.md` | `schemas/skill-frontmatter-v1.json` |
| 5 | Permission policy schema | **1.0** | 2026-12-03 | `05-permission-policy.md` | `schemas/permission-policy-v1.json` |

Examples (placeholder values only, no real keys/endpoints beyond the
plan's own): `examples/config.example.toml`,
`examples/permissions.example.toml`.

In each contract the Markdown document is normative; the JSON Schema / SQL
file is a validation aid (for the SQL file: normative for structure — see
contract 3). Where Markdown and schema disagree, the Markdown wins and the
schema file must be fixed (patch bump), except contract 3 where the SQL
file wins for structure.

## What "frozen" means

- Phase 1 implements exactly these contracts. Code that contradicts a
  frozen contract is a bug in the code, not a reason to edit the contract.
- A contract changes only by a version bump, recorded below in the change
  log, with the reason and the approver. No silent edits.

## Version-bump rules (frozen, apply to all five contracts)

| Change | Bump | Example |
|---|---|---|
| Editorial fix that changes no behaviour (typo, clarification that narrows no rule, example fix) | **Patch** (1.0 → 1.0.1) | Fixing a wrong default in an example; clarifying that `truncated_bytes` is 0 when `truncated` is false. |
| Additive, backwards-compatible change (new optional field, new optional method, new error code in the reserved range, new table, new migration, new trigger key) | **Minor** (1.0 → 1.1) | Adding a `question`-tool option payload; adding regex patterns to the permission policy; adding a `fast_model` capability flag; a new `0002_*` migration that only adds a table/column. |
| Breaking change (renaming/removing a field, method, table, or column; changing a default, a cap, an error code, the version-tolerance rule, the fail-closed rule, or evaluation order; changing `config_version` / `policy_version` / `user_version` semantics) | **Major** (1.0 → 2.0) | Removing a driver method; changing last-match-wins to priority order; allowing keys in `config.toml`; changing the secrets-file glob. |

Rules:

- A minor bump MUST keep the previous minor working: the driver protocol's
  ±1-minor tolerance (§3 of contract 1) applies to protocol versions; for
  the other contracts, a v1.1 reader MUST accept a v1.0 document, and a
  v1.0 reader MUST reject a v1.1 document that uses new fields (strict
  unknown-key validation) rather than misreading it.
- A major bump requires Peter's explicit approval and a migration note in
  the change log below.
- The frozen evaluator / held-out set / seed (slice 0.4) are versioned
  separately; a contract bump never silently redefines them.

## Cross-contract invariants (frozen)

1. **No secrets anywhere:** no contract permits a key/token/secret value in
   `config.toml`, SQLite, logs, ledger, tool-call records, or protocol
   messages. Keys live only in env vars (`DEFTER_API_KEY` /
   `<PROVIDER>_API_KEY`).
2. **Fail-closed driver:** `defter --driver` refuses to start (exit 3,
   nothing on stdout) if any provider key is configured for the process.
3. **Caps enforced in code, not in prompts:** token/tool-call/wall-clock
   caps, memory char caps (USER 1,375 / MEMORY 2,200), skill caps
   (15 KB body, 60-char description), output caps (~200 KB) are harness
   rules; a prompt sentence never substitutes for them.
4. **Archive, never delete:** skills and ledger rows are archived, never
   deleted; sessions are pruned only under the frozen retention rules.
5. **DB is the store of record** for sessions, skills, memories, and
   learning passes; `MEMORY.md` / `USER.md` / `AGENT.md` files are
   exported projections. On a mismatch the DB wins.

## Change log

| Date | Contract | Version | Change | Approver |
|---|---|---|---|---|
| 2026-12-03 | All five | 1.0 | Initial freeze (Phase 0, slice 0.3). | — (coordinator integration; Peter approves the Phase 0 exit) |
| 2026-12-04 | 1 | 1.0.1 | Editorial (Patch): the driver mode renamed to "agent-driver" throughout (contract title, §5 example, mode references). No behaviour change; protocol version stays 1.0. | Peter Archibong |

## Verification performed in this slice (throwaway only)

- `migrations/0001_initial.sql` applied to a throwaway SQLite DB inside
  this staging directory (deleted after the check — no live DB was
  touched): all tables, indexes, and the FTS5 table create; `PRAGMA
  integrity_check` ok; `CHECK` constraints reject an over-long skill
  description and an invalid session status.
- All four `schemas/*.json` files parse as JSON; the two example TOML
  files parse as TOML.
- Clean-room grep over this directory for reference-project names and
  upstream endpoints returns nothing except this index's statement that
  none are present (and the plan's own Meta Model API example row).
- No file in this directory contains a real key, token, or secret value.

## Deliberately left unfrozen for Phase 1 (not omissions — deferred decisions)

See also the "What is deliberately NOT frozen here" section at the end of
each contract document. Summary:

1. **Per-tool `arguments` JSON Schemas** (contract 1, §10) — frozen with
   the tool registry in Phase 1, slice 1.3; `tools/list` returns them at
   runtime. This contract freezes only that they are JSON Schema objects.
2. **Config file location** (XDG vs `~/.deftercode/`) — Phase 0
   coordinator decision; the `[paths]` overrides already let an operator
   move them.
3. **Price table** behind `max_cost_usd_per_day` — Phase 1, slice 1.1;
   until it exists the cap must stay `0`.
4. **Per-model capability flags** (native tool-calling vs code-mode) —
   Phase 1, slice 1.1, as a provider-row extension (minor bump).
5. **Sandbox backends** (landlock/bubblewrap/seatbelt implementations) —
   Phase 1, slice 1.7; this slice freezes only the config surface and the
   fail-closed posture.
6. **TUI `ask` UX** (standalone-mode approval flow) — Phase 1, slice 1.2.
7. **Streaming / notifications / subscriptions** in the driver protocol —
   v2 proposal, not v1 behaviour.
8. **The bundled starter skill library's contents** — slice 0.4 (seed
   artefact v1, human-approved); this slice freezes only the shape each
   skill must have.
9. **Frozen-evaluator gate** promoting `proposed` → `trusted` on measured
   outcome, and `sqlite-vec` vectors — Phase 2, only as specified in the
   plan; the schema already carries the fields they need
   (`skill_usage.outcome`, `eval_sets`/`eval_examples`).
10. **Gateway / voice / desktop settings** — later phases, separate
    config sections, separate minor bumps.
