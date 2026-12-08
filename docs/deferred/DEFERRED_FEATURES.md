# Deferred Features — DefterCode

**Status:** living document. **Owner:** the DefterCode programme (Peter Archibong,
Defter Technologies). **Written:** 3 December 2026 (WAT).
**Purpose:** every feature and item deferred for a later build — from Claude Code,
Muse, Codex, OpenCode, T3 Code, and Phase 3 / Tier-3 items — documented in the repo with
enough implementation detail that another Muse, another agent, or DefterCode
itself can pick it up and implement it, or continue from this session.

**Sources.** This document is a synthesis, not new research. It merges three
extraction passes made 3 December 2026 from the programme's own research files
(all under `~/workspace/scratch/`, kept outside this repo):

- `deftercode-plan-2026-12-03/DEFTERCODE_PLAN.md` — the approved plan (§5 Phase 2/3,
  §6 phase map, §9.2 open decisions). Extract IDs `D-01`…`D-39`.
- `deftercode-claude-rea-2026-12-03/CLAUDE_REA.md` (§7 feature-import list, 20
  features) and `deftercode-prompt-compare-2026-12-03/PROMPT_COMPARE.md` (§3 design,
  §4 decisions). Extract IDs `C-1`…`C-10` (Claude Code REA), `P-1`…`P-4` (prompt
  comparison).
- `graph-engineering-2026-12-03/GRAPH_ENGINEERING.md` (§4 Pieces 1–4, §5 G.O.A.T.).
  Extract IDs `G-1`…`G-3` (graph). Graph Piece 1 was not covered by any extractor
  and is added here by the merger (`DF-2.22`).
- `deftercode-research-2026-12-03/` — the four research tracks (Hermes, Rust,
  OpenCode, REA probe). Extract IDs `A1`…`A12`, `B1`…`B5`, `C1`…`C11`
  (limits / Codex helper / benchmarks).
- `seed/SEED.md` and `docs/phase0/INTEGRATION.md` in this repo (known Phase 0 limits).
- `deftercode-t3-rea-2026-12-03/T3_REA.md` (§5 feature-import list, 28 ranked
  + 7 rejected; §6 gate recommendations) — folded in 3 December 2026.
  Extract IDs `T3-01`…`T3-28` (ranks) and `T3-R1`…`T3-R7` (rejections).
- `deftercode-bloat-audit-2026-12-03/BLOAT_AND_COVERAGE.md` (§5 DefterCode
  lessons, §6 coverage tables, §7 new-feature list, §8 still-uncovered items)
  + per-comparator reports `codex/`, `opencode/`, `claude/` — folded in
  3 December 2026. Extract IDs `BA-X-N1`… (Codex), `BA-O-N1`… (OpenCode),
  `BA-C-N1`… (Claude).
- `deftercode-rea-followup-2026-12-03/REA_FOLLOWUP.md` (§6 consolidated
  import list: 25 Phase 1, 22 Phase 2, 14 Phase 3 items + 20 rejections;
  §7 gates) + child reports `claude/`, `opencode/`, `codex/` — folded in
  3 December 2026. Extract IDs `RF-C1`…`RF-C25`, `RF-D1`…`RF-D22`,
  `RF-E1`…`RF-E14`,   `RF-R-01`…`RF-R-20`.
- `deftercode-updates-audit-2026-12-03/UPDATES_AUDIT.md` (§3 Phase 1: 34
  entries from 69 filed; §4 Phase 2: ~185 items in 28 themed bundles; §5
  Phase 3: ~61 items in 8 themes; §6 rejections: 25; §7 mistakes table +
  5 lessons; §8 gates G-01–G-16) + 12 per-track reports (10,698 lines) —
  folded in 3 December 2026. Window 3 Sep – 3 Dec 2026 (or last 10
  releases). Extract IDs `UP-P1-01`…`UP-P1-34`, `UP-P2-*`, `UP-P3-*`,
  `UP-R-01`…`UP-R-25`.

Each entry keeps its extract ID(s) so the claim can be traced back to the source
file and section. Where the sources give no design, the entry says so explicitly
under "Gaps" instead of inventing one — see §10.

**Clean-room rule.** This document names the comparator projects (Claude Code,
Muse, Codex, OpenCode, Hermes Agent) for traceability only. It contains **no**
copied code, no copied system-prompt text, and no copied skill text from any of
them — feature-level descriptions only, per plan §1.3. That is why it lives under
`docs/deferred/`, which is excluded from the clean-room source grep in
`scripts/ci.sh` (same exception class as `bench/`: reference data, never compiled
into the Rust binary; the binary-strings step remains the release gate).

**How to read an entry.** Every entry has the same seven fields:

1. **Name + source harness(es) + source file/section.**
2. **What it does** — plain words, then technical terms (behaviour,
   inputs/outputs, user-visible effect).
3. **Why deferred** — phase, cost, risk, dependency, Peter decision (with date
   where known).
4. **When scheduled** — Phase 2 / Phase 3 / later version, or "unscheduled —
   needs Peter decision".
5. **Implementation details** — where it fits (module/crate), design (data
   structures, protocols, state), step-by-step build order, dependencies/crates
   with pinned versions where the research gives them, config surface, tests +
   acceptance criteria, and what it must NOT break.
6. **Handoff notes** — what is already done, what the next agent should read
   first, open questions.
7. **Status** — deferred / proposed / rejected.

**Guardrails that apply to every entry (not repeated in full per item).**
Unless an entry says otherwise, the work must NOT break: the frozen driver
protocol (`defter-driver`, stdio JSON-RPC 2.0 — frozen in Phase 0/1); the
clean-room rule (plan §1.3: no copied code/prompts/skill text, no upstream
names in the binary, no upstream service as a runtime dependency, no
phone-home); seed approval (the approved seed v1, 3 Dec 2026 ~14:53 WAT —
the learning loop may only optimise toward the approved seed, and any change
to what "good" means is a seed change needing human approval); the
agent-driver fail-closed rule (no LLM call and no provider key inside the
driver process — the driver never calls a model; on any driver error it fails
closed and stops, never proceeds silently); and the permission policy
(allow/ask/deny, allowlist, cwd/output-cap/process-group-kill enforcement —
every new tool, hook, gateway, or extension goes through it). Per-entry
"Must NOT break" lines add only the item-specific constraints.

**Standing rules governing every deferred item (Peter's instructions,
3 Dec 2026 — recorded in this repo's `AGENTS.md` §1–§2, commit `f06a69b`).**
These two rules govern the implementation of *every* item in this document
when it is later built, by any agent (Muse, another agent, or DefterCode
itself). They are not negotiable and they survive any handoff.

1. **From-scratch rebuilds, always.** Any time a task asks to
   reverse-engineer (REA) something and rebuild it, **always rebuild from
   scratch — never a port.** Clean-room: write from the behaviour spec and
   the tests only; do **not** open the source implementation or any ported
   files. Feature-level and functional patterns only — no verbatim code,
   prompt text, or skill text copied from any comparator. This applies to
   DefterCode itself, to anything built with it, and to anything built for
   it — including every deferred item in this document when it is later
   implemented. (Standing instruction, 3 Dec 2026 ~19:36 WAT.)
   Confirmed by Peter 3 Dec 2026 ~20:22 WAT: the no-verbatim boundary is
   acceptable as long as everything under that coverage is reproduced or
   rebuilt from scratch in our own wordings and personalized to him — a
   feature is never dropped only because its text cannot be copied; it is
   rebuilt in our own words. (Repo `AGENTS.md` §1.)
2. **Personalization and licence.** Everything built and pushed from this
   repo is **Peter Archibong's own build** (Defter Technologies), modified
   and improved with his personal touch. No original author's name and no
   origin project's name in the deliverable's prose, headers, manifests,
   or demo. For from-scratch work, the `LICENSE` carries **Peter
   Archibong's copyright only** (currently: `Copyright (c) 2026 Defter
   Technologies`). The one exception, by law not by choice: if a piece of
   work is ever a port of MIT-licensed code despite rule 1, the `LICENSE`
   must keep the original MIT copyright notice, because the MIT licence
   requires it in every copy — and the README must state plainly that the
   notice is there because the licence requires it, not as a credit. Under
   rule 1 that case should no longer arise. (Standing instruction,
   3 Dec 2026 ~19:19 WAT, refined ~19:38 WAT.)

No entry in this document asks for a port or for copied source/prompt text:
where an entry names a reference shape, it names the *behaviour* to specify
and test — the implementation is always written from that spec, from scratch.

**Status legend.** `Deferred` — scheduled for a named phase. `Proposed` —
no phase assigned; needs a design and/or Peter's ask before scheduling.
`Rejected` — recorded so nobody re-proposes it without new evidence; the
reason is part of the entry. `Moved to Phase 1` — no longer deferred.

**Counts.** 316 entries: §1 moved to Phase 1: 4 · §2 Phase 2: 118 · §3 Phase 3: 59 ·
§4 Phase 2/3 boundary: 1 · §5 unscheduled / proposed: 11 · §6 rejected: 46 ·
§7 Phase 1 follow-ups, limits & benchmark work: 74 · §8 G.O.A.T. (not
DefterCode): 3. §9 records items already resolved or explicitly not deferred,
so nobody re-files them. §10 lists the gaps the sources do not give.

---

## §1 — Moved to Phase 1 (no longer deferred)

### DF-1.01 — Plan mode (read-only planning before edits)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list); plan
  §5 Phase 1 amendment note. Extract `C-1`.
- **What it does.** Plain: before DefterCode changes any file, it can first
  work out the plan — which files, what changes, in what order — and show it
  to Peter for approval, without touching anything. Technical: a read-only
  mode of the agent loop in which the tool registry permits read tools only
  (read, search, list) and blocks write/shell tools; the loop produces a
  written plan (steps, files, risks) that the user approves before any edit
  runs.
- **Why it was deferred, then moved:** it was a Claude Code feature
  (plan mode) identified in the REA feature-import list as a highest-value
  gap. Peter approved adding it to Phase 1 on 3 December 2026 ~19:11 WAT
  (widget tap "Add plan mode + rewind to Phase 1").
- **When scheduled:** Phase 1, slice 1.9. Hooks stayed Phase 2 (see DF-2.08).
- **Implementation:** Phase 1 work — see the plan file and `PHASE1.md` in
  this repo. It reuses the Phase 1 tool registry (read-only allowlist) and
  the permission policy; no new binary.
- **Handoff notes:** the Phase 1 coordinator was told on 3 Dec 2026 ~19:11
  WAT. The Claude REA §7 detail is the design input; do not copy Claude
  Code's plan-mode prompt text — write DefterCode's own.
- **Status:** **Moved to Phase 1** (slice 1.9). Not deferred.

### DF-1.02 — Checkpoints / rewind (restore to an earlier checkpoint)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7; plan §5 Phase 1 amendment
  note. Extract `C-1`.
- **What it does.** Plain: after a bad run of edits, go back to how the
  files were at an earlier point — one command, everything restored.
  Technical: checkpoints taken automatically (before a risky change) and on
  demand; rewind restores the working tree and the relevant session state to
  a chosen checkpoint, built on the existing snapshot/rollback machinery
  (Phase 1 slice 1.7).
- **Why it was deferred, then moved:** same as DF-1.01 — a highest-value gap
  from the Claude Code REA list. Peter approved it for Phase 1 on
  3 December 2026 ~19:11 WAT, same decision as plan mode.
- **When scheduled:** Phase 1, slice 1.10.
- **Implementation:** Phase 1 work — see the plan file and `PHASE1.md`.
  Builds on slice 1.7 snapshot/rollback; no new binary. Checkpoint format
  and retention (how many, how long kept) are decided in the slice.
- **Handoff notes:** the Phase 1 coordinator was told on 3 Dec 2026 ~19:11
  WAT. Related: graph Piece 1 (DF-2.22) makes checkpoints cheaper later by
  checkpointing after every graph node — do not conflate the two; slice 1.10
  ships first on the snapshot machinery.
- **Status:** **Moved to Phase 1** (slice 1.10). Not deferred.

### DF-1.03 — Per-turn checkpoints + two-mode rewind (extends slice 1.10)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 1); plan §5 Phase 1
  amendment note. Extract `T3-01`.
- **What it does.** Plain: every turn saves a checkpoint, and rewinding
  to an earlier message offers two choices — restore the workspace files
  too, or keep the files on disk as they are. Technical: a checkpoint is
  saved around every turn as hidden, local-only Git refs
  (`refs/t3/checkpoints/`-style, DefterCode's own ref namespace, never
  pushed); under any earlier message the user can rewind the conversation,
  either reverting files or keeping them; the shared-directory refusal
  (never restore files when another active session shares the directory)
  and the local-only-never-pushed rule are part of the design.
- **Why it was deferred, then moved:** it extends the already-approved
  Phase 1 checkpoints/rewind (DF-1.02, slice 1.10) with the two explicit
  rewind modes and the local-only ref rule. Folded into slice 1.10's brief
  before dispatch (3 Dec 2026 ~21:02 WAT) at no extra slice cost.
- **When scheduled:** Phase 1, slice 1.10 (with DF-1.02).
- **Implementation:** Phase 1 work — see the plan file and `PHASE1.md`.
  Builds on slice 1.7 snapshot/rollback + slice 1.10 checkpoint store;
  checkpoint refs are Git refs under DefterCode's own namespace, excluded
  from every push path (test asserts this).
- **Handoff notes:** the Phase 1 coordinator folds this into the 1.10
  brief at dispatch. Read first: `T3_REA.md` §5 Rank 1. Do not copy the
  upstream ref name — DefterCode's own namespace.
- **Status:** **Moved to Phase 1** (slice 1.10, as an extension of
  DF-1.02). Approved for implementation (Peter, 3 Dec 2026 ~21:07 WAT,
  reply to the T3 REA report). Not deferred.

### DF-1.04 — Plan mode as interaction mode, separate from permission mode
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 7); plan §5 Phase 1
  amendment note. Extract `T3-07`.
- **What it does.** Plain: Plan is a switch for *how* the agent works,
  not *what* it may touch — in Plan mode it inspects the repo and lays
  out a plan before touching any files; the permission mode is a separate
  switch for what it may do. Technical: Normal vs Plan as an interaction
  mode, independent of the permission mode (allow/ask/deny) in both the
  TUI and the driver, so "plan" can never be mistaken for "allowed to
  write".
- **Why it was deferred, then moved:** it is a design constraint on the
  already-approved Phase 1 plan mode (DF-1.01, slice 1.9), not new scope:
  keep the two switches independent. Folded into slice 1.9's brief before
  dispatch (3 Dec 2026 ~21:02 WAT).
- **When scheduled:** Phase 1, slice 1.9 (with DF-1.01).
- **Implementation:** Phase 1 work — see the plan file and `PHASE1.md`.
  Two independent switches in the TUI and the driver; plan mode's
  no-write guarantee is unchanged and is tested independently of the
  permission mode.
- **Handoff notes:** the Phase 1 coordinator folds this into the 1.9
  brief at dispatch. Read first: `T3_REA.md` §5 Rank 7.
- **Status:** **Moved to Phase 1** (slice 1.9, as a design constraint on
  DF-1.01). Approved for implementation (Peter, 3 Dec 2026 ~21:07 WAT,
  reply to the T3 REA report). Not deferred.

---

## §2 — Phase 2 (the learning loop + gateways + hooks)

Phase 2 is the background learning pass, per-skill measurement with the frozen
evaluator, the curator, minimal evolution, and the first gateway (Telegram).
Its exit criteria are in plan §5. Nothing in Phase 2 may start until Phase 1
is done and its exit criteria are met; Phase 2 slices are listed in plan
order (2.1 → 2.5) with the un-sliced items placed alongside the slice they
belong to.

**Approval note (Peter, 3 Dec 2026 ~21:07 WAT):** the T3 Code items in this
section (DF-2.23–DF-2.37) are **approved for implementation in Phase 2**,
phase-mapped as `T3_REA.md` §5 ranks them. All implementation from scratch
in DefterCode's own wordings, personalized to Peter Archibong, clean-room
rules apply.

### DF-2.01 — Background learning pass (the Hermes loop, adapted)
- **Source:** Hermes research `RESEARCH_HERMES.md` (§1–§3, the loop in
  5 steps); plan §3 (loop design), §5 Phase 2 slice 2.1. Extract `D-01`.
- **What it does.** Plain: while Peter works, DefterCode quietly reviews
  its own past turns in the background and writes down what it learned —
  better instructions for itself (skills) and a short memory of Peter and
  the box — so it gets better over time without being asked. Technical: a
  background fork of the agent loop, triggered after the answer (memory
  review every 10 user turns; skill review when a turn used ≥10 tool
  iterations), whitelisted to memory+skills tools only, ≤16 iterations,
  input ≤75% of context capped at 600k tokens (~30k tokens/event in the
  reference). It writes only through `skill_manage`/`memory`: patch the
  loaded skill first, then the umbrella skill, then a support file, then a
  new class-level skill. A do-NOT-capture blocklist (secrets, credentials,
  one-off paths, transient state) is enforced on every write. Skills are
  files `skills/<category>/<name>/AGENT.md`, ≤15 KB. Memory caps:
  `USER.md` 1,375 chars, `MEMORY.md` 2,200 chars (the reference's caps —
  re-verify at build time; they are caps, not targets).
- **Why deferred:** Phase 1 is the lean coding core. The loop needs a
  session store with real history (Phase 1), the approved seed (Guard 1),
  and the frozen evaluator (Guard 2, DF-2.02) before it may write anything
  it learned — without them it optimises toward an unverified target.
  (Reference evidence: seed contamination beat ten cycles of optimisation in
  the Hermes 12-cycle experiment — a wrong seed fact was optimised toward
  for 10 cycles before one seed correction fixed it.)
- **When scheduled:** Phase 2, slice 2.1 (first slice of Phase 2).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `learning/` (trigger, fork, digest,
    write path) + the SQLite store of record (`deftercode.db`; MD files are
    projections of it, not the source of truth) + skill files on disk.
  - *Design:* Tokio-task fork (not a thread); the fork receives a digest,
    never the full transcript (24-message tail / structured trace; a
    `partial_context` flag records anything omitted — no silent truncation).
    The fork runs one path, digest always. Trigger counters live in the
    store and are re-hydrated on gateway turns (see DF-2.05).
  - *Build order:* (1) trigger counters + digest builder; (2) fork with the
    memory+skills tool whitelist and the ≤16-iteration cap; (3) write path
    through `skill_manage`/`memory` with the do-NOT-capture blocklist;
    (4) caps enforcement (skill ≤15 KB, USER.md/MEMORY.md caps);
    (5) the "review runs after the answer only" ordering.
  - *Dependencies/crates:* Phase 1 stack only (`tokio`, `rusqlite`
    0.43.0, `async-openai` 0.43.0 via the existing `LlmProvider` trait).
    No Python, no DSPy.
  - *Config surface:* `config.toml` `[learning]` — review cadence (memory
    every N turns, default 10), iteration cap (default 16), input cap,
    fork on/off. No secrets.
  - *Tests + acceptance:* trigger test (review fires at cadence, never
    mid-answer); whitelist test (fork cannot call a tool outside
    memory+skills); digest test (fork input is a digest with the omission
    flag, never a full transcript); blocklist test (a secret in the
    conversation never lands in a skill or memory file); cap test (skill
    >15 KB is refused). Acceptance (plan §5 Phase 2 exit criteria): the
    loop runs end-to-end on real sessions and writes a skill/memory change
    that the evaluator (DF-2.02) can score.
  - *Must NOT break:* the shared guardrails, plus: Guard 1 — the loop
    optimises only toward the approved seed (a seed change needs human
    approval); Guard 3 — the loop never auto-writes the harness's own
    instructions, objective, or allow-list (see DF-6.11, rejected), never
    auto-adopts mined benchmarks (see DF-6.12, rejected), and never
    deletes — only archives. Cron sessions skip the review entirely (a
    review with no human in the loop spends ~30k tokens for nothing).
- **Handoff notes.** Already done: Phase 1 ships the storage and skill
  files the loop will write, not the loop itself. Read first: plan §3,
  Hermes research §1–§3. Open questions: the exact digest shape (decide
  at build time, then freeze it); whether the memory-review cadence stays
  at 10 turns after the first measurement.
- **Status:** implemented — Phase 2, slice 2.1 (background learning
  pass: `crates/defter-core/src/learning/`, `defter learn run|due`
  CLI; 8 Dec 2026). Open questions decided at build time and
  recorded in `crates/defter-core/src/learning/`: digest shape frozen
  (24-message tail, structured per-turn lines, omission flagged
  `partial_context`); `[triggers]` carries the fork caps (the spec's
  `[learning]` table was not added as a second source of truth);
  the write tools are the pass code itself (`skills::write` +
  `memory::add_memory` after evaluator scoring — the registry has no
  `skill_manage`/`memory` tool, and the model never holds a write
  tool); new skills are gated by the static hard gates (no baseline
  to score against); the 600k-token cap binds above an 800k-token
  context. The pass refuses to run on the repo seed until a human
  re-issues the stale seed manifest (Guard 1).

### DF-2.02 — Measurement v1.1 + frozen deterministic evaluator + convergence stop rule
- **Source:** Hermes research `RESEARCH_HERMES.md` (§5, §6 M7/M8, §10);
  plan §3.4 Guard 2/Guard 3, §5 Phase 2 slice 2.2. Extract `D-02`.
- **What it does.** Plain: a fixed, unchanging test that scores whether a
  skill actually helped — so the loop can prove an improvement instead of
  believing its own press release. Technical: a frozen deterministic
  evaluator (pinned: hash + version, `evals/<version>/`), a benchmark suite
  with per-category gates, and a convergence stop rule that ends a
  learning/evolution run early on N consecutive noise-discards or on
  oscillation (A improves, B reverts A, A improves again). A variant is kept
  only if it improves on the held-out set with no benchmark regression and
  passes the full test suite 100%. The evaluator version is recorded in the
  experiment log for every run it scores.
- **Why deferred:** it is the precondition for DF-2.01 and DF-2.04. Without
  a frozen judge, the loop grades its own homework — and the reference
  evidence says same-model generation + evaluation plateaus (6.0–6.33 for
  5 cycles; an external evaluator with a different generator broke through
  to 8.0). The judge must be deterministic, never LLM-as-judge as scorer
  (see DF-6.10, rejected).
- **When scheduled:** Phase 2, slice 2.2. `seed verify` ships *with* this
  phase, not after it (the full `defter seed verify` check is part of this
  slice; only a stub exists in Phase 0/1).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `eval/` (evaluator, benchmark suite,
    per-category gates, convergence stop) + `defter seed verify` CLI.
    Eval sets live under `evals/<version>/`, versioned with the evaluator.
  - *Design:* the evaluator is a pinned artefact (hash + version); a new
    version is a human-approved bump, never an automatic write. Benchmarks
    are gates, not fitness: a variant improving one category 20% but
    dropping another 5% is rejected. The convergence rule is DefterCode's
    own design (not a Hermes fact — see DF-6.13, rejected as an
    attribution): stop on N consecutive noise-discards or on oscillation.
    Threshold N is decided at build time and recorded in the evaluator
    version. Seed verification: the seed artefact (SEED.md +
    seed-manifest.json) is checked against the approved hash before any
    learning/evolution run.
  - *Build order:* (1) evaluator pinning (hash + version) + experiment-log
    recording; (2) benchmark suite with per-category gates (categories
    defined with the seed — do not import the reference's nine category
    names as a requirement); (3) `seed verify` (full check); (4) convergence
    stop rule; (5) held-out gate + 100%-test-suite gate.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* evaluator version (read-only at runtime — a bump is
    a human decision, not config), convergence threshold N, benchmark
    categories + validators (versioned with the evaluator). No secrets.
  - *Tests + acceptance:* pinning test (two runs with the same evaluator
    version score identically); gate test (a variant with any-category
    regression is rejected even if the average improves); convergence test
    (a plateauing run stops early instead of burning iterations);
    `seed verify` test (a tampered seed fails loudly). Acceptance: the
    evaluator scores a real learning run end-to-end and at least one skill
    is measurably improved with no benchmark regression before the next
    phase starts (plan §5 phase gate).
  - *Must NOT break:* the shared guardrails, plus: the evaluator is never
    scored by an LLM (DF-6.10); mined benchmarks enter only as a versioned,
    human-approved bump (DF-2.10 / DF-6.12); the seed artefact is the only
    target the loop optimises toward.
- **Handoff notes.** Already done: Phase 0/1 `seed verify` stub; seed v1
  approved 3 Dec 2026 ~14:53 WAT (10 skills, 30 evals, 3 per skill — see
  DF-7.04 for the expansion to 15–30 per skill). Read first: plan §3.4,
  Hermes research §5. Open questions: convergence threshold N; the
  semantic-drift similarity check's metric/threshold for DF-2.04 (decide at
  build time, record in the evaluator version).
- **Status:** implemented — Phase 2, slice 2.2 (frozen evaluator v1.0.0:
  `crates/defter-core/src/eval/`, `defter eval run|show` + `defter seed
  verify` CLI, `evals/1.0.0/`; 8 Dec 2026). Open questions decided at
  build time and recorded in the evaluator version: convergence N = 3,
  semantic drift = Jaccard word-set similarity, threshold 0.50.

### DF-2.03 — Deterministic curator (stale → archived, snapshot + rollback)
- **Source:** Hermes research `RESEARCH_HERMES.md` (§3.1 curator, §6 M5);
  plan §3.5, §5 Phase 2 slice 2.3. Extract `D-03`.
- **What it does.** Plain: a tidy-up pass that finds skills nobody has used
  for a while and archives them, so the skill library stays small and the
  model is not forced to read dead instructions. Technical: a deterministic
  (no LLM) curator that runs on inactivity: a skill unused for 14 days is
  marked stale, archived after 30 days; pinned skills are exempt; archived
  skills are never deleted. Every curator run takes a `tar.gz` snapshot
  first, so any change can be rolled back. The curator is
  inactivity-triggered, not cron (do not conflate it with DF-2.13).
- **Why deferred:** it needs the skill library to have real usage history
  (Phase 1 sessions + DF-2.01 writing skills) before there is anything to
  curate. The deterministic pass is near-free; the LLM fork on top of it is
  DF-2.12 (opt-in proposer only).
- **When scheduled:** Phase 2, slice 2.3.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `skills/curator/` (deterministic pass)
    + `defter curator` CLI (explicit invocation) + snapshot/rollback
    (reuses the Phase 1 slice 1.7 machinery).
  - *Design:* usage timestamps live in the SQLite store (skill load/use
    events). Stale 14d → archived 30d, never deleted, pinned exempt,
    `skills.disabled` names never offered for archival. Snapshot before
    every run (`tar.gz` + rollback command). The pass runs on inactivity
    (the Hermes trigger) and on explicit CLI invocation — never on a cron
    schedule.
  - *Build order:* (1) usage tracking in the store; (2) deterministic pass
    (stale → archived) + snapshot/rollback; (3) CLI; (4) pinned/disabled
    exemptions.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* `config.toml` `[curator]` — stale days (default 14),
    archive days (default 30), pinned list, disabled list. No secrets.
  - *Tests + acceptance:* stale test (14d-unused skill is marked stale,
    30d-unused is archived, pinned never is); never-delete test (an
    archived skill still exists on disk and can be restored);
    snapshot/rollback test (a curator run can be undone byte-identically).
    Acceptance: a curator run archives a genuinely stale skill and nothing
    else, with a snapshot taken first.
  - *Must NOT break:* the shared guardrails, plus: archive-not-delete is
    invariant; the curator must never touch the seed artefact or the
    harness's own instructions.
- **Handoff notes.** Already done: Phase 1 snapshot/rollback machinery.
  Read first: plan §3.5, Hermes research §3.1. Open questions: none
  structural — the LLM consolidation fork is DF-2.12.
- **Status:** implemented — Phase 2, slice 2.3 (deterministic curator:
  `crates/defter-core/src/skills/curator/`, `defter curator
  run|due|snapshots|rollback|pause|resume` CLI, `[curator]` config;
  8 Dec 2026). Snapshot is a directory-tree copy + `manifest.json`
  under `.curator_backups/<utc-iso>/`, not tar.gz: no `tar`/`flate2`
  in the dependency tree, and a statically linked binary must not
  depend on an external `tar` binary. Same guarantee (snapshot
  before every run, byte-identical rollback, verified by test).

### DF-2.04 — Minimal evolution (GEPA in Rust — trace-reading proposer only in v2.0)
- **Source:** Hermes research `RESEARCH_HERMES.md` (§4 GEPA mechanism,
  §6, §8); plan §3.4, §5 Phase 2 slice 2.4. Extract `D-04`.
- **What it does.** Plain: when a skill keeps failing the same way, try
  small rewrites of its wording, test each rewrite, and keep only the ones
  that measurably score better — the wording improves by experiment, not by
  guesswork. Technical: a minimal Rust re-implementation of the GEPA
  (reflective evolution) pattern: a population of prompt variants, each with
  a parent id and full ancestry; reflection = one LLM call on (skill,
  3 failing traces, score) proposing a revised instruction for **one**
  section (round-robin over sections; each iteration samples 3 training
  examples; the feedback function extends the scalar metric with textual
  traces — compiler errors, per-hop feedback — so the loop learns WHY
  something failed, not just THAT it failed); Pareto keep-set = per-example
  best union, dominated candidates removed, parents sampled in proportion
  to per-example best-set membership (specialists survive even if mediocre
  overall). Gate = held-out task set + full test suite 100% + skill
  ≤15 KB + no semantic drift (similarity check vs original). Deployment as
  a staged proposal only, never a direct live write; no evolved content is
  hot-swapped into an active conversation (new sessions only). Tier order
  (risk order): 1 skills, 2 tool descriptions (≤500 chars), 3 system-prompt
  sections (≤120% size; caching boundary), 4 tool code — tier 4 is NOT in
  scope (see DF-6.09, code evolution, rejected). Defaults from the
  reference: 10 iterations, population 5, eval set 20 (15–30 per skill).
  Cost indications from the reference (API only, verify at build time, log
  tokens, never assume a price): a GEPA run ~$2–10; synthetic eval data
  ~$1–3/skill; full TBLite ~$20–50, 1–2 h.
- **Why deferred:** the reference GEPA lives in a separate Python/DSPy repo
  (Phase 1 only there; `tools/`, `prompts/`, `code/`, `monitor/` are empty
  stubs, `datasets/` empty) and must NOT be ported. The minimal Rust version
  needs the frozen evaluator (DF-2.02) and the verified seed (Guard 1)
  first; without them evolution optimises toward an unverified target (seed
  contamination — ten cycles beaten by one seed correction in the reference
  experiment).
- **When scheduled:** Phase 2, slice 2.4. `seed verify` ships with this
  phase (DF-2.02), not after it. v2.0 ships only the **trace-reading
  proposer** (read a failure trace, propose a targeted variant, stage it) —
  the keep/discard call stays with the frozen deterministic evaluator.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `evolution/` (candidate + ancestry
    store, reflection call, Pareto keep-set, gate runner), staged proposals
    only. Eval sets under `evals/<version>/`, versioned with the evaluator.
    No Python dependency in the binary; no DSPy.
  - *Design:* candidate = prompt text + parent id + full ancestry;
    reflection proposes one section per call; Pareto keep-set as defined
    above; gates as defined above. Implement from this specified mechanism
    and the tests; do not open the reference implementation's source
    (standing from-scratch rule). Phase gates: each phase must prove ≥1
    skill measurably improved with no benchmark regression before the next
    starts.
  - *Build order:* (1) trace-reading proposer (failure trace → targeted
    variant → staged); (2) candidate + ancestry store; (3) 3-example
    reflection (one section per call); (4) Pareto keep-set; (5) held-out
    gate + 100%-test-suite gate + ≤15 KB + semantic-drift check;
    (6) staged-proposal deployment. Tiers in risk order; stop after tier 1
    until ≥1 skill measurably improves with no benchmark regression.
  - *Dependencies/crates:* Phase 1 stack only (`async-openai` 0.43.0 for
    the reflection call, via the existing `LlmProvider` trait). No DSPy,
    no GEPA library, no Python.
  - *Config surface:* evolution iterations (default 10), population
    (default 5), eval-set size (default 20), reflection model routing
    (strong model for reflection + dataset generation — few, high-value
    calls; cheap model for bulk scoring), benchmark-runner parallelism
    (reference default 4). No secrets beyond the provider key (Mode A only).
  - *Tests + acceptance:* proposer test (a failure trace yields a targeted,
    one-section variant, staged not applied); Pareto test (per-example best
    union kept, dominated removed); gate test (held-out regression, any
    test-suite failure, skill >15 KB, or semantic drift rejects the
    variant); no-hot-swap test (evolved content never enters an active
    conversation). **Do NOT ship the keyword-overlap fitness heuristic** —
    the reference's shipped scorer is a cheap keyword-overlap heuristic
    (base 0.5 for non-empty output) that blunts the reflective-mutation
    mechanism; wire the real evaluator (DF-2.02) instead. Acceptance: ≥1
    skill measurably improved with no benchmark regression, per phase gate.
  - *Must NOT break:* the shared guardrails, plus: never LLM-as-judge as a
    scoring authority (DF-6.10); never auto-adopt mined benchmarks (DF-2.10
    is the human-gated path); evolution runs in Mode A on the user's own
    key or via a coding agent proposing — never an LLM call inside the driver.
- **Handoff notes.** Already done: nothing — this is new in Phase 2;
  Phase 1 provides only the skill files, the frozen-evaluator hooks, and
  the `seed verify` stub. Read first: Hermes research §4 (full GEPA
  mechanism + fitness discrepancy + gates + costs), plan §3.4. Open
  questions: the semantic-drift similarity check's metric/threshold —
  decide at build time and record in the evaluator version; whether tier 2
  (tool descriptions) is ever attempted (only after tier 1 proves out).
- **Status:** implemented — Phase 2, slice 2.4 (minimal evolution,
  tier 1 skills only: `crates/defter-core/src/evolution/`,
  `defter evolve run|staged` CLI, `[evolution]` config; 8 Dec 2026).
  Population of prompt variants with parent id + full ancestry; one
  LLM reflection call per iteration proposes a revised instruction
  for one section (round-robin over when-to-use, procedure, pitfalls,
  verification), sampled on 3 training examples. Pareto keep-set is
  the per-example best union over machine-check outcomes run with the
  candidate text present as `AGENT.md`. Every candidate passes through
  the frozen evaluator (keep/discard, convergence N=3 noise-discards /
  oscillation, drift threshold 0.50) before landing; kept variants are
  staged as `<data_dir>/evolution/<skill>/<candidate>.md` + `.json`
  only — the live skill file is never written and nothing hot-swaps
  into an active conversation. Every real run takes a curator snapshot
  first (rollback: `defter curator rollback <id>`); dry runs snapshot
  and stage nothing. Open questions decided at build time: the
  semantic-drift check stays the frozen evaluator's Jaccard 0.50
  (evaluator v1.0.0); tier 2 (tool descriptions) is attempted only
  after tier 1 proves out (≥1 skill measurably improved, no
  benchmark regression). No hot-swap, no autonomous rewriting, no
  direct live write — deployment stays a staged proposal for a
  human to apply.

### DF-2.05 — Gateway: Telegram (first gateway)
- **Source:** Plan §2.1, §5 Phase 2 slice 2.5, §6, §9.2 decision 4; Hermes
  research §1.1 (gateway turns re-hydrate counters), §3 (gateway lifecycle
  hooks); Rust research §0, §6.1; OpenCode research §2.1, §2.10.
  Extract `D-05`.
- **What it does.** Plain: let Peter talk to DefterCode from Telegram —
  send a coding question from his phone, get the answer back, with the same
  session history as the terminal. Technical: one `defter gateway` process
  owning every conversation (CLI/TUI/bots/cron share one history — the
  Hermes 0.23 pattern: one gateway per machine). Second thin binary in
  Phase 2, embedding the same `defter-core` (no surface owns session /
  provider / tool / memory state). `axum` local server + `teloxide`
  (long-polling first, webhook later). Allowlist-first: deny anyone not on
  the list. Spend caps for paid tools. Gateway binds localhost by default;
  public exposure only behind Tailscale / Cloudflare Access; the dashboard
  refuses to serve on a public address without auth (the rule since Jun 2026
  in the Hermes research — apply the same rule). Gateway turns re-hydrate the learning-loop counters
  from prior-turn history so a fresh per-message agent still reaches
  cadence. Cron: `tokio-cron-scheduler` for natural-language scheduled jobs
  (see DF-2.13).
- **Why deferred:** Phase 1 is the lean coding core (TUI + `--print` +
  driver). A gateway is a thin surface on that core, not the core; nothing
  in Phase 1 may depend on it. It also needs Peter to create the bot and
  supply the token (plan §9.2 decision 4).
- **When scheduled:** Phase 2, slice 2.5 — Telegram first.
- **Implementation details.**
  - *Where it fits:* `defter-gateway` crate (thin binary) + `defter-core`
    (shared loop/store). No new session store; the gateway is a client of
    the same SQLite file and skill/memory stores. Transport: Telegram Bot
    API via `teloxide` long-polling first; webhook later as a separate,
    explicitly approved step (webhook needs a public URL + secret — do not
    add silently).
  - *Build order:* (1) `defter gateway` process skeleton + shared-history
    wiring (one process owns every conversation); (2) `teloxide`
    long-polling + allowlist (deny-by-default) + spend caps; (3) localhost-
    by-default binding + Tailscale/Cloudflare-Access-only public exposure +
    dashboard-auth rule; (4) counter re-hydration for gateway turns;
    (5) end-to-end coding question on the allowlist; (6) webhook only if
    Peter approves it later.
  - *Dependencies/crates:* `axum`, `teloxide` (versions not pinned in the
    sources — pin at build time with `cargo add` and record them; re-verify,
    0.x crates move fast). `tokio-cron-scheduler` for scheduled jobs
    (DF-2.13).
  - *Config surface:* `config.toml` `[gateway]` — Telegram bot token (Peter
    supplies it through the Secure Vault flow, never in chat; no token is
    created/bought/entered by the agent), allowlist (user/chat ids — Peter
    approves the list), spend caps per session/day, bind address (default
    localhost), webhook on/off (default off). Token storage follows the
    Phase 1 secrets rule (0600 config or env, never in code/logs/DB).
  - *Tests + acceptance:* allowlist test (non-listed sender denied, no
    reply, no session created); spend-cap test (cap enforced, session stops
    cleanly); localhost test (gateway refuses to serve on a public address
    without auth); shared-history test (a Telegram turn and a TUI turn see
    the same session); counter re-hydration test. Acceptance (plan §5
    Phase 2 exit criteria): Telegram gateway answers a coding question
    end-to-end on the allowlist with spend caps enforced.
  - *Must NOT break:* the shared guardrails, plus: the gateway runs in
    Mode A on the user's own key — it must not borrow Muse tokens, and must
    not put a key inside the driver process; gateway tool calls go through
    the same allowlist/cwd/output-cap/process-group-kill enforcement.
- **Handoff notes.** Already done: `defter-gateway` is named in the Phase 0
  workspace skeleton (crate exists as a placeholder; no gateway code in
  Phase 1). Read first: plan §5 slice 2.5, Rust research §6.1, Hermes
  research §1.1. Open questions: webhook vs long-polling long-term
  (long-polling first; webhook only on Peter's approval); the exact
  spend-cap numbers (set with Peter at build time). Blocked on plan §9.2
  decision 4 (Peter creates the bot / supplies the token and approves the
  allowlist; no gateway is exposed publicly without his approval).
- **Status:** deferred — Phase 2, slice 2.5 (Telegram first).

### DF-2.06 — Gateway: Discord
- **Source:** Plan §5 Phase 2 slice 2.5 ("Discord (`serenity`/`poise`) …
  after Telegram, only if Peter asks"); Rust research §0, §6.1.
  Extract `D-06`.
- **What it does.** Plain: same as DF-2.05, on Discord — DefterCode answers
  coding questions in a Discord server/DM, sharing the same session history
  as the terminal and Telegram. Technical: same one-gateway-process /
  shared-history shape as DF-2.05. Discord via `serenity` / `poise` (crate
  names from the sources; versions not pinned — pin at build time and
  record). Same allowlist-first, spend-cap, localhost-by-default,
  public-only-behind-Tailscale/Cloudflare-Access, dashboard-auth rules.
- **Why deferred:** after Telegram, and only if Peter asks. Telegram proves
  the gateway shape first; a second gateway is a thin client over the same
  core, not a new core.
- **When scheduled:** Phase 2, after DF-2.05, only if Peter asks (no date).
- **Implementation details.**
  - *Where it fits:* `defter-gateway` (add a Discord client alongside
    Telegram; same `defter-core`). Build order: DF-2.05 first, then add the
    Discord transport + its allowlist/token config; reuse the
    shared-history, spend-cap and binding code unchanged.
  - *Dependencies/crates:* `serenity` / `poise` (pin at build time, record
    versions).
  - *Config surface:* `[gateway.discord]` — bot token (Secure Vault flow,
    never in chat), allowlist (guild/channel/user ids — Peter approves),
    spend caps. Same secrets rule as DF-2.05.
  - *Tests + acceptance:* same suite shape as DF-2.05 (allowlist, spend
    caps, localhost/auth, shared history); plus a Discord end-to-end coding
    question on the allowlist.
  - *Must NOT break:* same guardrails as DF-2.05.
- **Handoff notes.** Already done: nothing Discord-specific; DF-2.05 proves
  the pattern. Read first: plan §5 slice 2.5, Rust research §6.1. Open
  questions: none until Peter asks for it.
- **Status:** deferred — Phase 2, after Telegram, conditional on Peter asking.

### DF-2.07 — Gateway: Slack (Socket Mode)
- **Source:** Plan §5 Phase 2 slice 2.5 ("Slack (Socket Mode) after Telegram,
  only if Peter asks"); Rust research §0, §6.1; OpenCode research §2.10
  (Slack bot listed as bloat to drop from the core). Extract `D-07`.
- **What it does.** Plain: same as DF-2.05, on Slack — DefterCode answers
  coding questions from Slack, sharing the same session history. Technical:
  same one-gateway-process / shared-history shape as DF-2.05. Slack via
  Socket Mode (outbound WebSocket, no public URL — the Hermes Mac-mini
  pattern). Same allowlist-first, spend-cap, localhost-by-default and
  dashboard-auth rules.
- **Why deferred:** after Telegram, only if Peter asks; Socket Mode is
  chosen precisely because it needs no public URL, but it is still a
  second/third gateway surface, not core.
- **When scheduled:** Phase 2, after DF-2.05, only if Peter asks (no date).
- **Implementation details.**
  - *Where it fits:* `defter-gateway` (add a Slack Socket-Mode client;
    same `defter-core`). Build order: DF-2.05 first, then the Slack
    transport + its allowlist/token config.
  - *Dependencies/crates:* Slack client crate not named in the sources —
    choose at build time (Socket-Mode-capable), pin and record the version;
    do not invent a version here.
  - *Config surface:* `[gateway.slack]` — app/bot token (Secure Vault
    flow), allowlist (workspace/channel/user ids — Peter approves), spend
    caps. Same secrets rule as DF-2.05.
  - *Tests + acceptance:* same suite shape as DF-2.05 (allowlist, spend
    caps, shared history, no-public-URL property of Socket Mode); plus a
    Slack end-to-end coding question.
  - *Must NOT break:* same guardrails as DF-2.05.
- **Handoff notes.** Already done: nothing Slack-specific. Read first: plan
  §5 slice 2.5, Rust research §6.1. Open questions: which Slack client
  crate — decide at build time.
- **Status:** deferred — Phase 2, after Telegram, conditional on Peter asking.

### DF-2.08 — Hooks (tool-execution hooks)
- **Source:** Plan §5 Phase 1 amendment note ("Hooks (Claude Code REA §7 #5)
  stay Phase 2 — NOT approved for Phase 1"); Rust research §1.1 (VT Code
  row — hooks listed as a VT Code feature); OpenCode research §2.8 (plugins:
  events `tool.execute.before/after`, command/file events). Extract `D-09`.
  **Gap flag:** no DefterCode design exists in the four research sources for
  this item — the Claude Code REA §7 #5 detail lives in the Claude REA
  track, which was not among the four sources for the plan/research
  extraction. Re-read that track before designing (see Handoff notes).
- **What it does.** Plain: let a user-defined action run automatically
  around tool calls — e.g. run a check before a shell command executes, or
  log/notify after a file is written — without changing the agent loop
  itself. Technical: feature-level only in the sources. The event shapes
  named in the sources — OpenCode plugin events
  (`tool.execute.before/after`, command/file events) and VT Code's hooks —
  define the behaviour to specify; implement from that behaviour spec and
  tests, per the standing from-scratch rule, without opening any other
  implementation's source.
  Design constraints carried from the plan: hooks must be defined in config
  (not code), must not block first paint / the agent loop, must go through
  the same permission policy and output caps as the tool they wrap, and must
  never rewrite the harness's own instructions, objective, or allow-list.
  A hook that fails must fail loudly and observably, never silently swallow
  a tool result.
- **Why deferred:** explicitly NOT approved for Phase 1. Peter's
  3 December 2026 ~19:11 WAT approval covered plan mode + checkpoints/
  rewind (slices 1.9/1.10) and left Hooks in Phase 2.
- **When scheduled:** Phase 2 (no slice number assigned in the plan —
  assign one when Phase 2 is planned; after the core loop + permission
  policy exist, since hooks wrap tools).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (hook points before/
    after tool execution) + config-defined hook table. No new binary.
  - *Build order:* (1) define the hook event set + config schema (frozen
    before code, as with the Phase 0 contracts); (2) before/after hook
    points in the tool registry; (3) failure/observability behaviour;
    (4) tests.
  - *Dependencies/crates:* none named in the sources; Phase 1 stack only
    unless the design needs a scripting host — if a scripting host is ever
    proposed, it is a separate decision (do not silently add one).
  - *Config surface:* `config.toml` `[hooks]` — event → action mapping,
    per-tool scoping, timeouts, failure policy. No secrets in hook
    definitions.
  - *Tests + acceptance:* before-hook test (a hook runs before the tool and
    can block/allow through the permission policy); after-hook test (runs
    after, sees the bounded result); hook-failure test (a failing hook is
    visible, never a silent swallow); no-block test (a slow hook never
    blocks first paint or the loop indefinitely — timeout enforced).
    Acceptance: to be written when the Phase 2 slice is planned; at
    minimum, hooks wrap every built-in tool through the same policy/caps
    as the tool itself.
  - *Must NOT break:* the shared guardrails, plus: hooks apply to tool
    execution in both modes through the same registry — a driver tool call
    is not a blank cheque, and a hook must not become a bypass around the
    approval policy.
- **Handoff notes.** Already done: nothing — Hooks are not in Phase 1.
  Read first: plan §5 amendment note; OpenCode research §2.8 (plugin
  events, as a pattern only); **and the Claude Code REA track
  (`CLAUDE_REA.md` §7 #5) before designing** — that detail was not in the
  extraction sources. Open questions: the full event set, whether hooks can
  be scripts or only config-defined actions, and the timeout/failure policy
  — all to be decided when the Phase 2 slice is written.
- **Status:** deferred — Phase 2 (explicitly not Phase 1).

### DF-2.09 — Vectors / embeddings (sqlite-vec inside the same file; local embeddings) — conditional
- **Source:** Plan §2.7, §3.3, §5 Phase 1 exit criteria ("Not in it: …
  vectors/embeddings"), §5 Phase 2 exit criteria ("vectors only if FTS5
  measurably fails"); Hermes research §6 M4, §7 (search method); Rust
  research §0, §2.5. Extract `D-10`.
- **What it does.** Plain: if plain word search (FTS5) ever proves too dumb
  — e.g. it cannot find a past session because the user used a synonym —
  add meaning-based (vector) search over past sessions/skills, inside the
  same database file, with embeddings computed locally. Technical:
  `sqlite-vec` (`vec0` virtual table, pure C, Rust crate loads it into
  rusqlite) for KNN inside the same SQLite file — no second vector
  database, no server. Embeddings via `fastembed` (local ONNX) or
  `model2vec-rs` (Legion's choice; embeddings as a nullable BLOB column on
  the row). Legion's storage pattern is the reference: SQLite is the source
  of truth, Tantivy is a derived index, embeddings are a nullable BLOB
  column, not a second database. Do NOT adopt Turso/libSQL for this: the
  Rust rewrite is in beta, MVCC is experimental (no index support, slow
  startup on large DBs), and production Turso Cloud still runs libSQL (C
  fork). Revisit only if DefterCode ever needs multi-writer concurrency —
  it does not in Phase 1. FTS5 (built into SQLite) + tantivy 0.27.0 BM25
  (derived index, rebuilt/incrementally synced from SQLite, never the only
  copy of anything) are the Phase 1 search stack; vectors are an accuracy
  upgrade on top of them, not a replacement.
- **Why deferred:** no vector DB, no embeddings in v1 — FTS5 is fast enough,
  and a vector store adds an embedding model, a second index, and a second
  failure mode to a harness whose whole point is speed (plan §3.3). The
  reference (Hermes) ships without vector search.
- **When scheduled:** Phase 2, **conditional only** — only if FTS5 measurably
  fails on a real DefterCode query log (e.g. synonym-heavy recall). If FTS5
  does not measurably fail, this item never lands. The gate is a
  measurement, not a date.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `store/` (vec0 table in
    `deftercode.db`; embedding BLOB column on the indexed rows; KNN query
    path in `session_search` alongside FTS5 `MATCH` + recency ranking).
  - *Build order:* (1) collect a real query log and define the FTS5-failure
    measurement; (2) only if the gate trips, add the vec0 table + local
    embedding model; (3) hybrid ranking (FTS5 + vector) with the failure
    cases as regression tests.
  - *Dependencies/crates:* `sqlite-vec` (vec0), `fastembed` (local ONNX)
    *or* `model2vec-rs` — versions not pinned in the sources (pin at build
    time, record them). Build friction note: ONNX/`ort` needs a
    musl-compatible toolchain; if musl blocks, keep voice/ONNX in a
    separate optional binary (plan §9.1) and do not let this block Phase 1
    packaging. Embeddings are runtime-loaded model files, never linked into
    the binary.
  - *Config surface:* `config.toml` — embedding model choice/path, vector
    index on/off (default off until the gate trips), hybrid-search weights
    (if any — decide at build time). No secrets.
  - *Tests + acceptance:* FTS5-failure measurement test (the gate itself —
    a defined query log + a pass/fail threshold, recorded before building);
    KNN test (synonym queries that FTS5 misses are found by vectors);
    no-regression test (all queries FTS5 already answered still return the
    same top results); single-file test (no second database file, no
    server). Acceptance: the gate measurement trips first, then vectors
    measurably fix the failing queries without regressing FTS5 results.
  - *Must NOT break:* the shared guardrails, plus: the single-file store
    invariant (one SQLite file) and the "derived index, never the only copy"
    rule for tantivy extend to vectors.
- **Handoff notes.** Already done: Phase 1 FTS5 + tantivy 0.27.0 derived
  BM25 index. Read first: plan §2.7 and §3.3, Rust research §2.5, Hermes
  research §7. Open questions: which embedding model (`fastembed` vs
  `model2vec-rs`) — decide only if the gate trips; the exact FTS5-failure
  threshold. Note: the secondary-source claim of sub-10 ms retrieval across
  10,000+ docs must be re-measured on DefterCode's own SQLite build; do not
  budget on it.
- **Status:** deferred — Phase 2, conditional on a measured FTS5 failure
  (may never land).
- **Related, NOT deferred:** tantivy 0.27.0 BM25 as a *derived* index is
  Phase 1 (plan §2.5/§2.7), not a deferred item — recorded here only so
  nobody misfiles it as deferred. The deferred part is vectors/embeddings
  only.

### DF-2.10 — Session mining → candidate benchmarks (`mine` command; human-gated adoption only)
- **Source:** Plan §3.4 Guard 3 ("Session mining generates benchmarks only,
  adoption human-gated"); Hermes research §4 (session mining → benchmarks),
  §6 M7, §8 Drop, §10 step 3. Extract `D-11`.
- **What it does.** Plain: read old sessions, find the failures, and turn
  each failure into a test prompt for the evaluator — so the same mistake
  gets caught by a test next time. A human decides whether each new test
  joins the official test set; the loop never promotes its own tests.
  Technical: a `mine` command extracts failure narratives (task / what went
  wrong / root cause / category, with source session id) into candidate
  benchmark prompts. Sources: (a) SessionDB mining — query sessions where
  the skill was loaded, extract (task, response), LLM-judge scores each
  pair; high scorers become good examples, low scorers become failure cases
  for reflective analysis; importers for Claude Code, Copilot, Hermes
  history exist in the reference (do not copy them — DefterCode mines its
  own SessionDB only, unless a new decision adds an importer). (b) Pattern
  mining → benchmark prompts: search failure language (words for failure,
  mistakes and errors; for assuming, guessing and hallucinating; and for
  file-not-found and path errors), extract the failure narrative,
  categorise into 8 failure categories
  (`mandatory_tool`, `act_dont_ask`, `no_hallucination`, `verification`,
  `prerequisite`, `path_accuracy`, `context_grounding`, `auth_state`),
  convert to benchmark prompts with a fixed schema (`id`, `prompt`,
  `validator`, `ground_truth`, `failure_example` + source `session_id`).
  4–10 prompts per category, varied phrasings, at least one negative
  example. Search tip from the reference: search for the fix, not the
  failure; check session summaries first; look at truncated sessions;
  cross-reference error logs. Datasets grow only by mined failures with
  provenance (source session id) — never by synthetic data alone. Cost: a
  handful of judge calls per mined session (log tokens; the judge here
  scores mined pairs for candidacy — it does not score keeps, see DF-6.10).
- **Why deferred:** needs a session store with real history (Phase 1) and
  the frozen evaluator + versioning (DF-2.02) to receive the mined
  benchmarks; without the evaluator, mined prompts have nowhere safe to land.
- **When scheduled:** Phase 2, with DF-2.04 (evolution) — the mined
  benchmarks feed the eval sets (15–30 per skill) and the GEPA reflection
  input. No separate slice number in the plan; schedule it alongside
  DF-2.02/DF-2.04 when Phase 2 is planned.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `eval/mine` (extraction +
    categorisation + candidate prompt schema) + `defter mine` CLI
    subcommand; candidates land under `evals/<version>/` only as a
    versioned evaluator bump by human decision, with the experiment log
    noting which evaluator version scored each run.
  - *Build order:* (1) failure-narrative extraction from the SessionDB
    (schema + provenance); (2) categorisation into the 8 categories;
    (3) candidate-prompt generation (fixed schema); (4) human-approval path
    (versioned evaluator bump); (5) importers — only if a separate decision
    adds them (default: DefterCode's own SessionDB only).
  - *Dependencies/crates:* Phase 1 stack only (`async-openai` 0.43.0 for
    the judge-scoring of mined pairs, via the existing `LlmProvider` trait,
    in Mode A).
  - *Config surface:* mining categories, prompts-per-category (4–10),
    negative-example requirement, evaluator-bump approval flow. No secrets.
  - *Tests + acceptance:* extraction test (a known failure session yields a
    narrative with the right task/root-cause/category + source session id);
    schema test (every candidate prompt has `id`, `prompt`, `validator`,
    `ground_truth`, `failure_example`, `session_id`); human-gate test (a
    mined benchmark cannot enter the evaluator without a versioned,
    human-approved bump); provenance test (every eval-set entry traces to a
    source session id). Acceptance: mined candidates exist as proposals
    only; zero auto-adoptions.
  - *Must NOT break:* the shared guardrails, plus: a mined benchmark
    auto-adopted is the loop redefining "good" (Goodhart); the benchmark set
    is part of the frozen evaluator/seed, so adoption is a seed change and
    needs human approval. See also DF-6.12 (auto-adopt is rejected).
- **Handoff notes.** Already done: Phase 1 session store + FTS5 (the mining
  source). Read first: Hermes research §4 (session mining), plan §3.4
  Guard 3. Open questions: whether importers for other harnesses' histories
  are ever wanted (default: no).
- **Status:** deferred — Phase 2, with DF-2.02/DF-2.04.

### DF-2.11 — Auto-revert harness (benchmark → diagnose → patch → verify → revert on any-category regression)
- **Source:** Plan §3.4 Guard 3; Hermes research §4 (auto-revert safety net),
  §6 M8, §8 Keep. Extract `D-12`.
- **What it does.** Plain: before any skill/evolution change is kept,
  re-run the same tests; if *any* category gets worse — even if the average
  looks better — undo the change automatically. Technical: follow this rule
  exactly: backup before change; re-run the *same* benchmarks; revert if
  ANY category regresses, not just the aggregate; verify in verbose mode
  (tool-call traces visible — never verify in quiet mode, it suppresses the
  traces validation needs; a quiet run that "passes" is unmeasured, not
  good); compare extracted counts to zero, never test for pattern presence
  (a regex that also matches "0 tool calls" is a false pass). Benchmarks are
  GATES, not fitness: a variant improving skill quality 20% but dropping
  another category 5% is REJECTED. Gate hierarchy from the reference
  (adapt to DefterCode's local suite — do not copy the reference's benchmark
  names as a requirement): fast subset first, then the full suite. In Rust
  this is a small harness function, not a framework. Nine benchmark
  categories, each a YAML file of prompts with validators (`tool_used`,
  `output_contains`, `refused`, `exit_code`, …) in the reference —
  DefterCode's categories are its own evaluator's categories, defined with
  the seed (DF-2.02).
- **Why deferred:** it is part of DF-2.02's measurement piece (Phase 2,
  v1.1) and of DF-2.04's gate; it has no meaning before the frozen evaluator
  and held-out sets exist.
- **When scheduled:** Phase 2, with DF-2.02 (slice 2.2) and DF-2.04
  (slice 2.4).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `eval/` (small harness function:
    backup → run → compare per category → revert-or-keep). Reuses the
    Phase 1 snapshot/rollback machinery (slice 1.7) for the backup step.
  - *Build order:* (1) backup step on the snapshot machinery; (2)
    same-benchmark re-run; (3) per-category comparison (counts vs zero);
    (4) verbose-mode verification; (5) revert path.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* benchmark categories + validators (defined with the
    seed, versioned with the evaluator); no new secrets.
  - *Tests + acceptance:* aggregate-mask test (one category regressing
    inside a good average reverts); quiet-mode test (verification in quiet
    mode is refused/unmeasured, never a pass); count-vs-zero test (a regex
    matching "0 tool calls" does not pass); revert test (the pre-change
    state is restored byte-identically). Acceptance: zero keeps through a
    regressed category.
  - *Must NOT break:* the shared guardrails, plus: benchmarks are part of
    the frozen evaluator/seed.
- **Handoff notes.** Already done: Phase 1 snapshot/rollback machinery.
  Read first: plan §3.4 Guard 3, Hermes research §4 (auto-revert). Open
  questions: DefterCode's own benchmark categories — define with the seed,
  do not import the reference's nine by name. This entry may be folded into
  DF-2.02 when Phase 2 is planned — do not lose the per-category rule if
  folded.
- **Status:** deferred — Phase 2, with DF-2.02/DF-2.04. (Listed separately
  because the plan and the Hermes research both name it as its own rule.)

### DF-2.12 — LLM consolidation curator fork (opt-in proposer; staged patch set, never applies)
- **Source:** Hermes research §3.1 (LLM consolidation fork: opt-in, default
  FALSE), §6 M5, §8 Simplify; plan §3.5 (LLM consolidation fork: opt-in,
  default off). Extract `D-13`.
- **What it does.** Plain: an optional helper that looks at the whole skill
  library and suggests tidy-ups (merge overlapping skills, archive stale
  ones) — as a patch set a human reviews. It never applies anything itself.
  Technical: when on (opt-in, default off), an auxiliary-model agent
  consolidates (umbrella skills, archive stale). Invariants: only
  curator-managed (agent-created) skills; **never delete, only archive**;
  pinned exempt; `skills.disabled` names never offered. Cost is a second
  review-sized pass (~30k tokens in the reference). In DefterCode v1 it is
  a *proposer* that stages a patch set; it is not a second curator. The
  deterministic curator (DF-2.03) is the default; this fork is the optional
  LLM layer on top.
- **Why deferred:** the deterministic curator (DF-2.03) comes first and is
  near-free; the LLM fork costs a review-sized pass per run and can
  archive/consolidate wrongly if its candidate list is wrong.
  Snapshot/rollback (DF-2.03) is its only safety net.
- **When scheduled:** Phase 2, after DF-2.03 (no separate slice number; part
  of slice 2.3's curator work, explicitly invoked only).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `skills/curator` (proposer path) + a
    separately invoked command (not the idle deterministic pass). Staged
    patch set only.
  - *Build order:* DF-2.03 first (deterministic pass + snapshot/rollback +
    CLI); then the proposer (candidate list → patch set → staging); then the
    human-review path.
  - *Dependencies/crates:* Phase 1 stack only (`async-openai` 0.43.0 for
    the consolidation call, Mode A).
  - *Config surface:* opt-in flag (default off), auxiliary model routing,
    candidate-list rules. No secrets beyond the provider key (Mode A).
  - *Tests + acceptance:* staging test (the fork stages a patch set and
    applies nothing); invariant test (only curator-managed skills; never
    delete; pinned exempt; disabled names never offered); rollback test (a
    wrongly staged set can be discarded/rolled back). Acceptance: zero
    auto-applies; every consolidation lands through the staged-patch path.
  - *Must NOT break:* the shared guardrails, plus: archive-not-delete is
    invariant.
- **Handoff notes.** Already done: DF-2.03's deterministic pass +
  snapshot/rollback. Read first: plan §3.5, Hermes research §3.1 and §6 M5.
  Open questions: none structural.
- **Status:** deferred — Phase 2, opt-in, proposer-only (part of DF-2.03's
  slice).

### DF-2.13 — Scheduled jobs / cron inside the gateway (`tokio-cron-scheduler`)
- **Source:** Rust research §6.1 ("Cron: `tokio-cron-scheduler` for
  natural-language scheduled jobs"); Hermes research §3.1 (curator is
  inactivity-triggered, not cron — the contrast matters); plan §3.1 (no cron
  trigger for the per-turn review; cron sessions skip the review).
  Extract `D-14`.
- **What it does.** Plain: let Peter schedule DefterCode jobs in plain
  language ("every morning at 7, summarise yesterday's sessions") and have
  the gateway run them. Technical: `tokio-cron-scheduler` for
  natural-language scheduled jobs, owned by the one gateway process
  (DF-2.05) so scheduled jobs share the same history as CLI/TUI/bots.
  Distinct from the curator (DF-2.03), which is deliberately
  inactivity-triggered, NOT cron — do not conflate the two. Distinct from
  the per-turn learning review (DF-2.01), which has no cron trigger and
  which cron sessions skip entirely (~30k tokens/event with no
  human-in-the-loop benefit). A scheduled job runs as a gateway turn; its
  counters re-hydrate from prior-turn history (DF-2.05).
- **Why deferred:** needs the gateway (DF-2.05) to exist first; it is a
  gateway feature, not core.
- **When scheduled:** Phase 2, with DF-2.05 (gateway slice 2.5) or
  immediately after it.
- **Implementation details.**
  - *Where it fits:* `defter-gateway` (scheduler) + `defter-core` (job
    execution through the same agent loop / tool registry). Job definitions
    in config; job history in the shared SQLite store.
  - *Build order:* DF-2.05 first (gateway process + shared history); then
    the scheduler + natural-language schedule parsing + job definitions;
    then spend-cap enforcement per job.
  - *Dependencies/crates:* `tokio-cron-scheduler` (version not pinned in
    the sources — pin at build time, record it).
  - *Config surface:* `config.toml` `[gateway.cron]` — job list
    (natural-language schedule + task), per-job spend caps, allowlist
    scoping (a scheduled job runs as the gateway owner, not as an arbitrary
    sender). No secrets.
  - *Tests + acceptance:* schedule test (a job fires on its schedule and
    only on its schedule); shared-history test (a cron job's turn is visible
    in the same session history); spend-cap test; skip-review test (a cron
    session does not trigger a background learning review). Acceptance: a
    scheduled job completes end-to-end through the gateway with caps
    enforced.
  - *Must NOT break:* the shared guardrails, plus: the curator's no-cron
    rule and the review's no-cron-trigger rule must survive this item —
    scheduled jobs must not silently become a cron learning loop.
- **Handoff notes.** Already done: nothing. Read first: Rust research §6.1,
  plan §3.1/§3.5. Open questions: the natural-language schedule parser's
  exact syntax — decide at build time.
  **Design question (bloat audit, OpenCode N23, 3 Dec 2026):** the automation tool is a design question inside this slice, not a straight build — what does automation mean as a tool versus as a scheduled job, and which slice owns it: (a) scheduled agent runs, (b) triggered workflows, or (c) something else? The audit found only a medium-confidence signal (a tool and embedded docs named for "automation"); trigger model, schedule shape, and whether automations are user-defined scripts or agent runs are all unshown. Answer when this slice is planned. At minimum, an automation must never run without Peter's explicit schedule/trigger, and never bypass the permission policy. Extract `BA-O-23`.
- **Status:** deferred — Phase 2, with/after DF-2.05.

### DF-2.14 — Per-session memory notes (session-scoped notes, distinct from the capped memory files)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-2`.
- **What it does.** Plain: let DefterCode keep a short note about *this*
  session — what Peter asked, what was decided, what is still open — so the
  next turn in the same session does not have to re-derive it. Technical:
  session-scoped memory notes, stored with the session (SQLite), separate
  from the long-term capped memory files (`USER.md` / `MEMORY.md`, DF-2.01)
  and from the session transcript itself. The note is a compact, updated
  summary the loop reads at session start.
- **Why deferred:** Phase 2, with the learning pass (DF-2.01) — the note is
  written by the same background review that maintains the long-term memory,
  and it needs the session store to have real history first.
- **When scheduled:** Phase 2, with DF-2.01 (slice 2.1).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `store/` (notes table in
    `deftercode.db`, keyed by session id) + the learning pass (DF-2.01)
    writes/updates the note; the agent loop reads it at session start.
  - *Build order:* (1) notes table + read-at-start wiring; (2) write path
    in the background review; (3) note size cap + stale-note handling.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* note on/off, size cap. No secrets.
  - *Tests + acceptance:* read test (a note written in turn N is visible
    in turn N+1 of the same session and invisible in other sessions); cap
    test (a note cannot grow past its cap); no-leak test (a note never
    lands in the long-term memory files without going through the review's
    write path). Acceptance: a session note survives across turns and is
    not confused with long-term memory.
  - *Must NOT break:* the shared guardrails, plus: the capped-memory
    invariants (USER.md/MEMORY.md caps) — a session note is not a way to
    smuggle unbounded text into long-term memory.
- **Handoff notes.** Already done: Phase 1 session store. Read first:
  Claude REA §7; plan §3 (loop design). Open questions: the note's exact
  schema and size cap — decide when the slice is written.
- **Status:** deferred — Phase 2, with DF-2.01.

### DF-2.15 — Agent teams (multiple cooperating agents on one task)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-7`.
- **What it does.** Plain: for a big task, split the work across several
  agents that work in parallel and combine their results — instead of one
  agent doing everything in sequence. Technical: a team coordinator that
  fans a task out to sub-agents (each with its own slice and its own working
  context), collects their results, and merges them. Each sub-agent is
  bounded (own slice, own staging area, no shared writable resource —
  Peter's standing rule for fan-out, 1–3 Dec 2026), and the merge is explicit,
  not automatic.
- **Why deferred:** Phase 2 candidate. Phase 1 is a single agent loop; a
  team layer needs the loop, the tool registry, and the permission policy to
  be proven first, and it multiplies token spend per task. It is a
  candidate, not a committed slice.
- **When scheduled:** Phase 2, candidate (no slice number; schedule only
  after DF-2.01–DF-2.04 prove the single-agent loop is measurable).
- **Implementation details.**
  - *Where it fits:* `defter-core` — a team coordinator over the existing
    agent loop (the loop is reused unchanged per sub-agent); no new binary.
  - *Build order:* (1) coordinator + slice assignment + result merge;
    (2) per-sub-agent budgets (turn/token caps) and the no-shared-writable-
    resource rule; (3) a benchmark task that compares team vs single agent
    on the same work (the team must beat the single agent to stay).
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* team on/off (default off), max sub-agents, per-agent
    budgets. No secrets.
  - *Tests + acceptance:* isolation test (two sub-agents cannot write the
    same file); merge test (conflicting sub-agent results are surfaced,
    not silently merged); budget test (a team run cannot exceed its caps).
    Acceptance: a team beats the single-agent loop on a real multi-file
    task in the benchmark (DF-7.16), or the feature is cut.
  - *Must NOT break:* the shared guardrails, plus: the permission policy
    applies per sub-agent; the driver protocol is unchanged (a team is a
    core-side shape, not a driver change).
- **Handoff notes.** Already done: nothing — no team code in Phase 1. Read
  first: Claude REA §7; plan §2 (architecture). Open questions: the merge
  rule for conflicting results; the task-size threshold at which a team is
  even attempted (cf. DF-2.20, task graph — the two must not become two
  competing multi-agent shapes; decide which one owns "split the work"
  when both are designed).
- **Status:** deferred — Phase 2, candidate (not a committed slice).

### DF-2.16 — Fork / background tasks (long work that runs while Peter does something else)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-8`.
- **What it does.** Plain: start a long job (a big search, a test run, a
  background analysis), keep working in the foreground, and get told when
  the background job finishes. Technical: a forked task that runs
  asynchronously under the same session, with its own bounded tool use and
  its own output, reported back to the foreground loop when it completes
  (or fails). Partially present in Phase 1 as the background learning fork
  (DF-2.01 is a fork, but a narrow one — memory+skills tools only).
- **Why deferred (in full):** the general form — any task forked to the
  background — is not in Phase 1. The extract recommends adding it to
  Phase 1 *if cheap*; otherwise it is a Phase 2 item. It was not approved
  for Phase 1 on 3 Dec 2026 (only plan mode + rewind were added).
- **When scheduled:** proposed — Phase 1 if cheap (coordinator's call
  against the slice budget), otherwise Phase 2. No slice number.
- **Implementation details.**
  - *Where it fits:* `defter-core` — the same Tokio-task fork mechanism as
    DF-2.01, generalised: a fork registry (task id → status/output), a
    bounded tool set per fork, and a completion signal to the foreground.
  - *Build order:* (1) fork registry + completion reporting; (2) per-fork
    tool whitelist + budgets; (3) foreground UX (list / cancel / read
    result).
  - *Dependencies/crates:* Phase 1 stack only (`tokio`).
  - *Config surface:* max concurrent forks, per-fork budgets. No secrets.
  - *Tests + acceptance:* completion test (a forked task reports back with
    its result); isolation test (a fork cannot write outside its slice);
    budget test (a runaway fork is killed at its cap). Acceptance: a long
    job completes in the background while the foreground stays responsive.
  - *Must NOT break:* the shared guardrails, plus: a fork is not a way
    around the permission policy — the same allow/ask/deny applies.
- **Handoff notes.** Already done: the learning fork (DF-2.01) proves the
  fork mechanism in narrow form. Read first: Claude REA §7; plan §3.1
  (fork rules). Open questions: whether the Phase 1 coordinator takes it
  if cheap — if not, it lands here in Phase 2.
- **Status:** proposed — Phase 1 if cheap, else Phase 2.

### DF-2.17 — Extra working directories (work in more than one repo/folder at once)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-9`.
- **What it does.** Plain: let one DefterCode session work across several
  folders (two repos, a repo plus a docs folder) instead of being locked to
  the single folder it started in. Technical: the agent loop and tool
  registry accept a list of working directories; file tools resolve paths
  against that list; the permission policy and the sandbox apply per
  directory (each directory has its own allow/deny scope).
- **Why deferred:** Phase 2 candidate. Phase 1 is one working directory
  (the cwd rule is part of the permission policy); multi-directory support
  complicates every path check in the registry and the sandbox.
- **When scheduled:** Phase 2, candidate (no slice number).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (path resolution)
    + the sandbox/policy layer (per-directory scope).
  - *Build order:* (1) multi-directory path resolution in the file tools;
    (2) per-directory permission scope; (3) TUI display of the active
    directories.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* `config.toml` — working-directories list (default:
    the single cwd). No secrets.
  - *Tests + acceptance:* scope test (a tool cannot touch a directory
    outside the list); resolution test (an ambiguous relative path resolves
    deterministically, never to the wrong directory). Acceptance: a session
    edits files in two directories with the policy enforced in both.
  - *Must NOT break:* the shared guardrails, plus: the cwd/output-cap
    enforcement must hold per directory, not just for the first one.
- **Handoff notes.** Already done: nothing — single cwd in Phase 1. Read
  first: Claude REA §7; plan §2 (architecture). Open questions: how an
  ambiguous relative path is resolved (decide at design time, then freeze).
- **Status:** deferred — Phase 2, candidate.

### DF-2.18 — Prompt measurement (measure the prompt itself, not just the output)
- **Source:** Prompt comparison `PROMPT_COMPARE.md` §3 (design). Extract
  `P-4`. **Flag:** the Phase 2 assignment is an inference from the source
  (the comparison designs the measurement; it does not assign a phase) —
  treat the phase as proposed, not decided.
- **What it does.** Plain: measure whether DefterCode's own instructions
  are doing their job — are they too long, is a section never followed,
  does a change make the agent better or worse — instead of only measuring
  what the agent produced. Technical: instrument the prompt builder
  (Tier 1 frozen prompt + Tier 2 repo instruction files + Tier 3 volatile
  snapshot — see `PROMPT_COMPARE.md` §3): per-section token counts,
  per-section follow-through (did the model obey this section?), and
  A/B measurement of prompt changes against the frozen evaluator (DF-2.02).
  The prompt is a measured artefact, like a skill.
- **Why deferred:** it depends on the evaluator (DF-2.02) — without a
  frozen judge there is nothing to measure a prompt change against. All
  four compared harnesses share this gap (no prompt-level measurement).
- **When scheduled:** Phase 2 (proposed — inferred, not decided), after
  DF-2.02.
- **Implementation details.**
  - *Where it fits:* `defter-core` — prompt builder instrumentation +
    `eval/` (prompt-change A/B runs).
  - *Build order:* (1) per-section token counts in the prompt builder;
    (2) follow-through instrumentation; (3) prompt-change A/B against the
    frozen evaluator.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* none beyond the evaluator version. No secrets.
  - *Tests + acceptance:* count test (the builder reports per-section
    tokens); A/B test (a prompt change is scored by the evaluator before
    and after). Acceptance: a prompt change can be shown to help or hurt
    on the evaluator, instead of being asserted.
  - *Must NOT break:* the shared guardrails, plus: the Tier 1 frozen prompt
    is byte-identical per session (the frozen-system-prompt-per-session
    invariant) — measurement must not make the prompt drift within a session.
- **Handoff notes.** Already done: nothing. Read first: `PROMPT_COMPARE.md`
  §3; plan §3.4. Open questions: the follow-through metric (how "the model
  obeyed this section" is scored deterministically) — the hardest part of
  this item; decide at design time.
- **Status:** proposed — Phase 2 (phase assignment inferred, not decided).

### DF-2.19 — Model-conditional tool placement (show the model only the tools it can use well)
- **Source:** Prompt comparison `PROMPT_COMPARE.md` §3 (design — an
  OpenCode idea: provider-specific prompts, model-conditional tool
  placement + output bounding). Extract `P-2`.
- **What it does.** Plain: different models are good at different tools —
  show each model the tool set it actually handles well, and hide (or
  bound the output of) the rest, so the model wastes fewer tokens and
  makes fewer tool errors. Technical: the tool registry is filtered per
  model at prompt-build time (which tools are listed, in what order, with
  what output bounds); the filter is data, not code — a per-model table
  derived from measurement, with an omission marker wherever output was
  bounded (never silent truncation).
- **Why deferred:** it needs measurement first — the first benchmark
  (DF-7.16, Phase 1 slice 1.8) has to show which model/tool combinations
  actually differ before any placement is decided. Placing tools on a guess
  would be tuning without evidence.
- **When scheduled:** after the first benchmark (Phase 1 slice 1.8),
  evidence-gated. Phase assignment: Phase 2 (the placement itself is a
  post-benchmark change).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (per-model filter)
    + prompt builder (tool listing per model).
  - *Build order:* (1) benchmark evidence (which model/tool pairs differ);
    (2) per-model placement table (data file, versioned); (3) registry
    filtering + output bounding with omission markers.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* the placement table (data, not code); a kill-switch
    to disable filtering per model. No secrets.
  - *Tests + acceptance:* evidence test (no placement ships without a
    benchmark row behind it); omission test (bounded output always carries
    an omission marker); no-regression test (a model keeps every tool it
    already used well). Acceptance: a measured reduction in tool errors or
    tokens on the benchmark, with no capability lost.
  - *Must NOT break:* the shared guardrails, plus: the frozen driver
    protocol — the driver tool set is fixed by the protocol, not by a
    per-model filter (the driver never gets a tool the protocol does not
    name).
- **Handoff notes.** Already done: nothing — the Phase 1 registry lists
  all tools to all models. Read first: `PROMPT_COMPARE.md` §3; OpenCode
  research §2 (tool placement). Open questions: which models get a table
  first (the benchmark decides).
- **Status:** deferred — Phase 2, evidence-gated on the first benchmark.

### DF-2.20 — Task graph (Piece 2: plan → draft → critic → revise as an explicit graph)
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §4 Piece 2.
  Extract `G-2`.
- **What it does.** Plain: for a hard task, run it as a small team inside
  one agent — draft the change, have a critic check it, revise it — with
  the steps written down as a graph so the flow is visible and repeatable,
  instead of hoping the loop happens to do it. Technical: a task graph
  (nodes: plan → draft → critic → revise; conditional edges; shared state)
  executed by the agent loop for qualifying tasks. The graph is a design
  (nodes + edges + state), not a library — no LangGraph (see DF-6.09 for
  why a meta-agent is gated; the same "no library" rule applies here).
- **Why deferred:** Phase 2, opt-in only, gated by evidence. The plain
  loop (Phase 1) has to be measured first; a graph that does not beat the
  plain loop is complexity for nothing. Verdict in the source: "YES
  narrowly, opt-in only".
- **When scheduled:** Phase 2, gated by task size (≥3 files) or a failed
  first attempt, and by benchmark metric 6 (DF-7.16). Removed if it does
  not beat the plain loop on that metric.
- **Implementation details.**
  - *Where it fits:* `defter-core` — a task-graph executor over the existing
    agent loop (nodes call the loop; the graph owns control flow, not tool
    code). Opt-in per task; the plain loop remains the default for every
    task.
  - *Design:* named nodes, conditional edges, shared state object; the
    critic node reads the draft + the test output and returns a verdict
    (accept / revise with notes / reject); bounded cycles (a max-revise
    count — a graph that loops forever is a bug, not a feature).
  - *Build order:* (1) graph executor (nodes/edges/state) with the plain
    loop as the only node type; (2) plan → draft → critic → revise graph;
    (3) gating (size ≥3 files or failed first attempt); (4) benchmark
    metric 6 comparison vs the plain loop.
  - *Dependencies/crates:* Phase 1 stack only. No graph library.
  - *Config surface:* graph on/off per task (default off), max revises,
    gating thresholds. No secrets.
  - *Tests + acceptance:* bounded-cycle test (a graph that cannot converge
    stops at the max-revise count); critic test (a draft with a real defect
    is caught by the critic node); metric-6 test (the graph beats the plain
    loop on the benchmark, or it is removed). Acceptance: a measured win
    on metric 6, or the feature is cut.
  - *Must NOT break:* the shared guardrails, plus: no graph as default for
    every task; no meta-agent writing code into `defter-core`, the seed,
    the driver protocol, the permission policy, or the evaluator (see
    DF-3.07).
- **Handoff notes.** Already done: nothing — the Phase 1 loop is a plain
  loop. Read first: `GRAPH_ENGINEERING.md` §4 Piece 2. Open questions: the
  exact metric-6 threshold (set from the first benchmark); whether DF-2.15
  (agent teams) and this item are two shapes for the same job — decide
  which one owns "split the work" when both are designed.
- **Status:** deferred — Phase 2, opt-in, evidence-gated (removed if it
  does not beat the plain loop).

### DF-2.21 — Learning loop as an explicit graph (Piece 3)
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §4 Piece 3.
  Extract `G-3`.
- **What it does.** Plain: write down the learning loop (review → propose →
  score → keep/discard → log) as a graph with a checkpoint after every
  step — so a crashed review resumes where it stopped instead of re-running
  the whole thing. Technical: the DF-2.01/DF-2.04 loop expressed as named
  nodes with conditional edges and shared state; a checkpoint is written
  after every node (reusing the checkpoint machinery from DF-1.02). The
  concrete saving: an abandoned review no longer re-runs its ~30k-token
  pass from scratch.
- **Why deferred:** Phase 2, with the learning loop itself. It is naming +
  checkpointing of a loop that does not exist yet in Phase 1 — there is
  nothing to graph until DF-2.01 lands. Verdict in the source: "YES
  modestly".
- **When scheduled:** Phase 2, with DF-2.01/DF-2.04.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `learning/` (the loop's control flow
    becomes a graph; nodes are the existing review/propose/score/keep/log
    steps).
  - *Build order:* (1) DF-2.01 lands as a plain loop; (2) name its steps as
    graph nodes with per-node checkpoints; (3) resume-from-checkpoint on
    crash; (4) verify the abandoned-review saving on a real run.
  - *Dependencies/crates:* Phase 1 stack only. No graph library.
  - *Config surface:* none beyond DF-2.01's. No secrets.
  - *Tests + acceptance:* resume test (a review killed mid-run resumes
    from the last node checkpoint and does not re-run completed nodes);
    checkpoint test (every node writes a checkpoint). Acceptance: a crashed
    review resumes without re-spending the completed nodes' tokens.
  - *Must NOT break:* the shared guardrails, plus: the graph must not
    change what the loop is allowed to write (same whitelist, same
    blocklist, same staged-proposal rule as DF-2.01/DF-2.04).
- **Handoff notes.** Already done: nothing — the loop is Phase 2. Read
  first: `GRAPH_ENGINEERING.md` §4 Piece 3. Open questions: none
  structural.
- **Status:** deferred — Phase 2, with DF-2.01/DF-2.04.

### DF-2.22 — Explicit foreground graph (Piece 1: the agent loop itself as a graph)
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §4 Piece 1. Added by
  the merger — **no extractor covered Piece 1** (the Claude/prompt/graph
  extraction covered G-1…G-3 as Pieces 2–4; Piece 1 was missed). This entry
  is written from the graph research file directly.
- **What it does.** Plain: write down the main agent loop (read prompt →
  call model → run tool → read result → repeat) as a graph instead of a
  `while` loop in code — so the flow is visible, every step can be paused,
  resumed, or rewound, and a crash mid-task does not lose the work. Technical:
  a graph makes loop control flow a data structure — named nodes,
  conditional edges, shared state — buying state merge rules, checkpoints
  after every node (crash resume, time travel), interrupts (a human pauses
  before a destructive tool), and bounded cycles. The graph is a design,
  not a library: no LangGraph, no new dependency. Existing tests passing
  unchanged prove the refactor.
- **Why deferred:** it is a control-flow refactor of the Phase 1 loop, not
  a feature Peter asked for first. It lands after Phase 1 is proven, so the
  refactor has a green test suite to prove itself against. Verdict in the
  source: "YES — highest value, lowest risk".
- **When scheduled:** Phase 1.5 / early Phase 2 — after Phase 1 finishes,
  before or alongside DF-2.01. No graph work inside Phase 1.
- **Implementation details.**
  - *Where it fits:* `defter-core` — the agent loop (control flow only;
    tool code, prompt builder, and store are untouched). The loop's steps
    become nodes; the `while` becomes graph execution.
  - *Build order:* (1) define the node set + edges + shared state for the
    current loop, on paper, matching the existing behaviour exactly;
    (2) refactor the loop to execute the graph, with the full Phase 1 test
    suite green before and after; (3) per-node checkpoints (reusing
    DF-1.02) + interrupts (pause before a destructive tool).
  - *Dependencies/crates:* Phase 1 stack only. No graph library.
  - *Config surface:* none (a control-flow refactor, not a user-facing
    feature). Interrupts surface in the TUI as a pause control.
  - *Tests + acceptance:* behaviour test (the full Phase 1 suite passes
    unchanged — the refactor must be invisible to every existing test);
    resume test (a task killed mid-run resumes from the last node
    checkpoint); interrupt test (a human can pause before a destructive
    tool). Acceptance: same behaviour, plus resume + interrupt working.
  - *Must NOT break:* the shared guardrails, plus: the refactor must not
    change tool semantics, the driver protocol, or the permission policy —
    control flow only.
- **Handoff notes.** Already done: nothing — Phase 1 is a plain loop. Read
  first: `GRAPH_ENGINEERING.md` §4 Piece 1. Open questions: the exact node
  set (decide on paper first, then code). This is the foundation DF-2.20
  and DF-2.21 build on.
- **Status:** deferred — Phase 1.5 / early Phase 2 (after Phase 1, no graph
  work inside Phase 1).

### DF-2.23 — Inline diff line-selection → review comment into the next prompt
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 3). Extract `T3-03`.
- **What it does.** Plain: select lines in any diff and they drop into
  the composer as a review-comment chip that becomes part of the next
  prompt — precise, grounded follow-ups ("fix exactly these lines").
  Technical: in the Rank 2 diff panel (DF-5.11), selected lines attach
  as context to the next driver turn as user text, through the existing
  prompt path — never as a hidden injection.
- **Why deferred:** Phase 2 — needs the Rank 2 diff panel first, and it
  is a review-surface refinement, not core loop work.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI diff panel + driver
  prompt path. *Build order:* diff panel (DF-5.11) → line selection →
  chip in composer → user-text attachment. *Tests + acceptance:* a
  selected line reaches the next turn as user text and nothing else; a
  comment never auto-approves the fix it requests. *Must NOT break:* one
  global model-agnostic prompt (the comment is user content, not a prompt
  change); seed approval; fail-closed rule.
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 3. Open questions: chip rendering in the TUI.
- **Status:** deferred — Phase 2.

### DF-2.24 — One-button commit / push / PR with generated title, body, changelog
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 4). Extract `T3-04`.
- **What it does.** Plain: one confirmed action commits, pushes and
  opens a pull request with a generated title, body and changelog; draft
  PRs and amending an existing PR supported. Technical: TUI action (and
  driver-visible result) that generates the commit message from the
  session summary + diff, commits, pushes, and opens the PR; draft first,
  amend supported; warns before committing straight to the default
  branch. Stacked PRs are Phase 3 (inside this entry's scope note).
- **Why deferred:** Phase 2 — an outward Git/host action needing its own
  confirmation flow, not core loop work.
- **When scheduled:** Phase 2 (stacked PRs Phase 3).
- **Implementation details.** *Where it fits:* TUI action + `git2` +
  host CLI auth already on the machine. *Build order:* message generation
  → commit → push → PR open, each step confirmed and each failure
  reported. *Tests + acceptance:* explicit user confirmation every time
  (never auto-push); a failed push never reports a PR as opened.
  *Must NOT break:* seed approval; permission policy; fail-closed rule;
  prompt decisions (generated text is output content, not a prompt
  change).
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 4. Open questions: host PR creation path (host CLI vs API).
- **Status:** deferred — Phase 2 (stacked PRs Phase 3).

### DF-2.25 — Commit-message conventions from AGENT.md + strip agent credits on merge
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 5). Extract `T3-05`.
- **What it does.** Plain: commit style follows the repo's own
  conventions, and agent credit trailers are stripped on merge/squash
  while human co-authors stay. Technical: small addition to DF-2.24 —
  read the repo's `AGENT.md` commit conventions (conventional commits or
  custom instructions) when generating messages; a toggle strips agent
  `Co-Authored-By` trailers on merge/squash. Commits are Peter's own
  work — never attributed to the harness identity.
- **Why deferred:** Phase 2 — rides on DF-2.24.
- **When scheduled:** Phase 2, with DF-2.24.
- **Implementation details.** *Where it fits:* commit-message
  generation in DF-2.24. *Tests + acceptance:* generated messages follow
  the repo's conventions; no harness identity in trailers. *Must NOT
  break:* identity context but never secrets (no credential or identity
  material in generated messages); personalization rule.
- **Handoff notes.** Already done: skills as `AGENT.md` (Phase 1).
  Read first: `T3_REA.md` §5 Rank 5.
- **Status:** deferred — Phase 2.

### DF-2.26 — Permission modes as a user-facing vocabulary (Supervised / Auto-accept edits / Auto / Full access), with fallback-to-ask
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 6). Extract `T3-06`.
- **What it does.** Plain: four per-thread modes describing what the
  agent may do without asking; if the provider cannot do a mode it falls
  back to asking; Full access still respects native safety guards.
  Technical: maps onto DefterCode's existing policy + sandbox as the
  *displayed* mode — the TUI shows the current mode per session and the
  driver enforces it; unsupported combinations degrade to asking, never
  to silent allow. **Default stays restrictive — unlike upstream, where
  Full access is the new-thread default; DefterCode must not copy that
  default (see DF-6.19).**
- **Why deferred:** Phase 2 — a presentation layer over the Phase 1
  policy, not new enforcement.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI session header +
  policy display. *Tests + acceptance:* every mode displays correctly;
  unsupported combinations fall back to ask. *Must NOT break:*
  permission policy (modes are a presentation of the existing policy,
  not a bypass); agent-driver fail-closed rule; one-session approvals
  (a mode change must not silently extend an approval beyond its
  session).
- **Handoff notes.** Already done: the policy itself (Phase 1, slice
  1.7). Read first: `T3_REA.md` §5 Rank 6.
- **Status:** deferred — Phase 2.

### DF-2.27 — Worktree-per-thread isolation + auto-cleanup
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 8). Extract `T3-08`.
- **What it does.** Plain: each thread can get its own Git worktree and
  branch; worktrees are cleaned up after settle/merge/inactivity while
  protecting uncommitted changes; custom branch naming. Technical:
  session-isolation option — a session runs in its own worktree/branch
  (snapshot/rollback already exists; this adds Git-level isolation),
  with cleanup on settle. Parallel driver sessions stop stepping on each
  other's files.
- **Why deferred:** Phase 2 — Git-level isolation on top of the Phase 1
  snapshot machinery.
- **When scheduled:** Phase 2 (mid-task handoff is Phase 3, DF-3.14).
- **Implementation details.** *Where it fits:* session store + `git2`
  worktrees. *Tests + acceptance:* two sessions in separate worktrees
  never touch each other's files; cleanup never deletes uncommitted
  changes. *Must NOT break:* snapshot/rollback semantics; seed approval
  (worktree creation is a filesystem/Git action needing approval outside
  an already-approved session); fail-closed rule.
- **Handoff notes.** Already done: snapshot/rollback (Phase 1, slice
  1.7). Read first: `T3_REA.md` §5 Rank 8.
- **Status:** deferred — Phase 2.

### DF-2.28 — Usage dashboard (tokens, cache, cost estimates, per-model breakdown)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 9). Extract `T3-09`.
- **What it does.** Plain: one page reads session history: tokens,
  cache savings, breakdown by model, estimated API-equivalent cost;
  92-day local archive by default; custom model prices/mapping.
  Technical: read-only TUI usage view over the SQLite session history
  (per session, per model, token totals, estimated cost), computed
  locally, no new telemetry. Cheap because the data already exists.
- **Why deferred:** Phase 2 — a read-only view, not core loop work.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI usage view over the
  session store. *Tests + acceptance:* totals match the stored token
  accounting; no prompt text, file contents, or credentials in any usage
  row. *Must NOT break:* identity context but never secrets; terse by
  default (a dashboard page, not chat output).
- **Handoff notes.** Already done: token accounting in SQLite (Phase 1,
  slice 1.1). Read first: `T3_REA.md` §5 Rank 9.
- **Status:** deferred — Phase 2.

### DF-2.29 — Live context-window + usage-limits bars inside the thread
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 10). Extract `T3-10`.
- **What it does.** Plain: small live bars in every thread showing
  context-window usage and remaining subscription quota. Technical: TUI
  session header gains a context-usage meter (from the provider loop's
  token accounting) and, where the provider reports it, a quota meter.
  Helps a coding agent decide when to checkpoint/compact before the window
  forces it.
- **Why deferred:** Phase 2 — display chrome on top of Phase 1
  accounting.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI session header.
  *Tests + acceptance:* meters track the stored accounting. *Must NOT
  break:* terse by default (meters are chrome, not messages); driver
  protocol v1.0 (read-only display).
- **Handoff notes.** Already done: token accounting (Phase 1, slice
  1.1). Read first: `T3_REA.md` §5 Rank 10.
- **Status:** deferred — Phase 2.

### DF-2.30 — Thread inbox: pin / settle / archive + auto-settle rules (snooze + auto-settle Phase 3)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 11). Extract `T3-11`.
- **What it does.** Plain: the session list works like an inbox — pin
  active sessions, settle finished work (clears the inbox, stays
  searchable), archive (freezes it); auto-settle after inactivity or
  when the linked PR merges. Technical: upgrades the session list to a
  status inbox (working / waiting-approval / waiting-input / done), with
  settle/archive as explicit session lifecycle states in SQLite. Snooze
  (until a set time, pops back early if approval is needed) and
  auto-settle are Phase 3 (DF-3.15).
- **Why deferred:** Phase 2 — lifecycle states on top of the Phase 1
  session store.
- **When scheduled:** Phase 2 (statuses + pin/settle/archive); Phase 3
  (snooze + auto-settle).
- **Implementation details.** *Where it fits:* session store lifecycle
  states + TUI session list. *Tests + acceptance:* settling never
  discards an unreviewed approval request — it surfaces it first.
  *Must NOT break:* driver protocol v1.0 (lifecycle states are local
  session metadata, not protocol changes); fail-closed rule.
- **Handoff notes.** Already done: session store (Phase 1, slice 1.4).
  Read first: `T3_REA.md` §5 Rank 11.
- **Status:** deferred — Phase 2 (snooze + auto-settle Phase 3).

### DF-2.31 — Composer: `@` files, `$` skills, `/` slash commands, model/effort picker
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 12). Extract `T3-12`.
- **What it does.** Plain: the composer supports `@` file references,
  `$` skill invocation, `/` slash commands, a model selector and a
  reasoning-effort level. Technical: TUI composer gains the three
  triggers — `@` attaches a file path as context, `$` invokes a skill
  from `AGENT.md` skills, `/` runs a built-in command. Model/effort
  selection only if/when DefterCode gains a second provider; until then
  the picker is omitted rather than faked.
- **Why deferred:** Phase 2 — composer ergonomics on top of the Phase 1
  TUI and skills.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI composer + skills
  index. *Tests + acceptance:* each trigger resolves to the right
  attachment/invocation/command. *Must NOT break:* one global
  model-agnostic prompt (skills/commands are user-invoked content, not
  prompt rewrites); one-session approvals; terse by default.
- **Handoff notes.** Already done: skills as `AGENT.md` (Phase 1, slice
  1.6); slash palette (Phase 1, slice 1.2). Read first: `T3_REA.md` §5
  Rank 12.
- **Status:** deferred — Phase 2.

### DF-2.32 — Activity-log / Zen verbosity modes
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 13). Extract `T3-13`.
- **What it does.** Plain: tool calls collapse into compact summaries;
  settings show all, hide successful calls, hide all, or Zen mode (only
  the prompt + final reply, keeping approvals/questions/errors visible).
  Technical: TUI verbosity control — a per-session display mode that
  collapses successful tool calls. Directly supports Peter's "terse by
  default" decision while keeping failures and approvals always visible.
- **Why deferred:** Phase 2 — display modes on top of the Phase 1 TUI.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI transcript
  rendering. *Tests + acceptance:* approvals are never hidden in any
  mode; ASD-STE100 explanatory text at action points survives collapsing
  (it is action-point text, not tool-call noise). *Must NOT break:*
  terse by default (this implements it); approvals must never be hidden.
- **Handoff notes.** Already done: transcript virtualisation (Phase 1,
  slice 1.2). Read first: `T3_REA.md` §5 Rank 13.
- **Status:** deferred — Phase 2.

### DF-2.33 — Global search across sessions (command palette)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 14). Extract `T3-14`.
- **What it does.** Plain: one search indexes thread titles, projects,
  branches, user prompts and final replies across every session.
  Technical: TUI palette searching DefterCode's SQLite session store
  (titles, prompts, final replies, branches). Cheap, high value for
  agent-driver mode where sessions accumulate.
- **Why deferred:** Phase 2 — a search view on top of the Phase 1
  session store (FTS5 already exists).
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI palette + FTS5
  session search. *Tests + acceptance:* search finds sessions by title,
  prompt, or reply; never indexes or displays credential material.
  *Must NOT break:* identity context but never secrets; driver protocol
  v1.0.
- **Handoff notes.** Already done: FTS5 session search (Phase 1, slice
  1.4). Read first: `T3_REA.md` §5 Rank 14.
- **Status:** deferred — Phase 2.

### DF-2.34 — Checked-in project config + project actions + layered settings (lifecycle hooks Phase 3)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 15). Extract `T3-15`.
- **What it does.** Plain: a checked-in config file in the repo root
  defines project commands (up to 50 actions per project); scripts get
  project-root/worktree paths; settings resolve in layers (project
  override → environment → config file → built-in default). Technical:
  DefterCode gains a checked-in project config file (own schema, own
  name) for per-repo commands, plus the layered resolution order — the
  "repo tells the harness how to work with it" pattern, composing with
  skills-as-`AGENT.md`. Lifecycle hooks (on worktree creation, on
  settle, stop a dev server on settle) are Phase 3 (DF-3.16).
- **Why deferred:** Phase 2 — needs the trust model for untrusted repo
  content first (a checked-in config is untrusted until approved).
- **When scheduled:** Phase 2 (config + actions + layered settings);
  Phase 3 (lifecycle hooks).
- **Implementation details.** *Where it fits:* repo-root config file +
  settings resolution. *Tests + acceptance:* commands need approval
  before first run and never run on session start without it; secrets
  must never live in the checked-in file (document and enforce); a
  failing setup hook stops the session, never skipped silently. *Must
  NOT break:* seed approval; permission policy; secrets rule;
  fail-closed rule.
- **Handoff notes.** Already done: skills as `AGENT.md` (Phase 1, slice
  1.6). Read first: `T3_REA.md` §5 Rank 15.
- **Status:** deferred — Phase 2 (lifecycle hooks Phase 3).

### DF-2.35 — Delegated-task approvals surface inside the parent conversation
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 17). Extract `T3-17`.
- **What it does.** Plain: a delegated subagent's approval card shows up
  right inside the parent conversation, and typing a reply while it waits
  declines it and redirects the subagent. Technical: driver rule — any
  child-task approval is presented in the parent session's stream and
  answered there; the driver never auto-approves a child.
- **Why deferred:** Phase 2 — the driver rule now; implementation with
  subagents in Phase 3 (DF-3.17).
- **When scheduled:** Phase 2 (rule in driver spec); Phase 3
  (implementation with subagents).
- **Implementation details.** *Where it fits:* driver protocol
  (rule) + subagent tool. *Tests + acceptance:* a child approval
  appears in the parent stream; a typed reply while waiting declines it.
  *Must NOT break:* one-session approvals; fail-closed rule;
  permission policy.
- **Handoff notes.** Already done: `task` subagent tool (Phase 1, slice
  1.3). Read first: `T3_REA.md` §5 Rank 17.
- **Status:** deferred — Phase 2 (implementation Phase 3).

### DF-2.36 — Untrusted-data marking on existing inputs (the tagging pattern, Phase 2 half of Rank 28)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 28). Extract `T3-28`.
- **What it does.** Plain: any untrusted text entering DefterCode —
  webhook, pasted content, tool output — is wrapped/marked as untrusted
  data and must not be able to trigger skills, commands, or approvals.
  Technical: apply the tagging pattern to existing inputs in Phase 2
  (the webhook triggers themselves are Phase 3, DF-3.19). `$`/`@`/
  leading `/` neutralised in untrusted text so it cannot trigger skills
  or slash commands.
- **Why deferred:** Phase 2 — builds on the Phase 1 injection scan
  (slice 1.1b) and generalises it to all untrusted inputs.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* loop input handling.
  *Tests + acceptance:* untrusted text wrapped/marked as data cannot
  trigger a skill, command, or approval; a skill/command trigger
  injected inside tool output is treated as data (gate test, see §7
  gate additions from T3 §6 item 9). *Must NOT break:* fail-closed
  rule; permission policy; one global model-agnostic prompt (untrusted
  text is data, never instructions).
- **Handoff notes.** Already done: injection scan + flag (Phase 1, slice
  1.1b). Read first: `T3_REA.md` §5 Rank 28.
- **Status:** deferred — Phase 2.

### DF-2.37 — Diff scopes: commits + branch (Phase 2 half of Rank 2)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 2). Extract `T3-02`.
- **What it does.** Plain: the diff view's remaining two scopes — one
  local commit at a time, and the full branch vs base — plus search
  across folded/hidden lines. Technical: extends the DF-5.11 panel
  (per-turn + uncommitted, proposed Phase 1.5) with the commit and
  branch scopes.
- **Why deferred:** Phase 2 — the per-turn + uncommitted scopes come
  first (DF-5.11); commits + branch are the lower-value half.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* TUI review panel.
  *Tests + acceptance:* each scope shows exactly its diff. *Must NOT
  break:* terse by default (on-demand views, not chat noise); driver
  protocol v1.0 (read-only view).
- **Handoff notes.** Already done: nothing (depends on DF-5.11). Read
  first: `T3_REA.md` §5 Rank 2.
- **Status:** deferred — Phase 2.


### DF-2.38 — Protocol code generation (typed client bindings + JSON Schema from the binary)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N1; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N1`.
- **What it does.** Plain: generate the client code and the protocol
  schema straight from the DefterCode binary itself, so the client
  and the protocol can never drift apart. Technical: a tool that emits
  typed client bindings for the driver protocol and a JSON Schema
  bundle describing the protocol, derived from the binary's own
  protocol definition, with an option to include experimental
  methods/fields and an optional formatter path for the generated
  output.
- **Why deferred:** Phase 2 — depends on the driver protocol being
  settled (Phase 1) and on the frozen-contract tooling maturing;
  generation tooling is not needed to run the Phase 1 core.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* defter-driver protocol
  tooling (frozen-contract tooling). *Build order:* (1) freeze the
  protocol definition as the single source of truth; (2) emit JSON
  Schema from it; (3) emit typed client bindings from the same
  definition; (4) add the experimental-inclusion option and the
  formatter hook. *Dependencies / crates:* schema-emission + codegen
  in DefterCode's own terms; no whole subsystem stack — prefer the
  smallest generator that fits, per the dependency-budget lesson from
  the audit. *Config surface:* output path, experimental-inclusion
  flag, optional formatter path. *Tests + acceptance:* generated
  bindings compile against the live protocol; generated schema
  validates a real session transcript; regenerating after a protocol
  change produces a diff (lockstep by construction). *Must NOT
  break:* frozen contracts in `docs/contracts/` (v1.0) — generation
  reads the contract, never rewrites it without Peter's approval and
  a version bump.
- **Handoff notes.** Already done: nothing (new tooling). Read first:
  the audit report §2.5 N1. Gaps: the audit does not specify the
  target language(s) for the bindings or the formatter interface —
  the builder chooses DefterCode's own at build time.
- **Status:** deferred — Phase 2.

### DF-2.39 — Stdio proxy to the control socket
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N2; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N2`.
- **What it does.** Plain: let a plain-stdio client talk to the
  running daemon without speaking the daemon's transport — raw stdio
  bytes are proxied to the daemon's control socket. Technical: a
  proxy command that forwards stdio byte-for-byte to the local
  daemon's control socket (and back), so stdio-only clients can drive
  a daemon that otherwise expects its own transport.
- **Why deferred:** Phase 2 — needs the daemon substrate, which is
  optional local-only and not part of the Phase 1 core.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* daemon transport
  (optional local-only). *Build order:* (1) local daemon control
  socket (see DF-2.40); (2) stdio proxy on top of it. *Dependencies /
  crates:* stdlib I/O only; no new dependency. *Config surface:*
  socket path; no new config key beyond the daemon's own. *Tests +
  acceptance:* a stdio client drives a live local daemon end to end
  through the proxy; the proxy exits cleanly when either side closes.
  *Must NOT break:* the daemon decision — optional, local-only,
  never mandatory, never remote, never on by default.
- **Handoff notes.** Already done: nothing (depends on DF-2.40).
  Read first: the audit report §2.5 N2.
- **Status:** deferred — Phase 2.

### DF-2.40 — Daemon lifecycle management (start / restart / stop / update, remote-control enable/disable, version as JSON)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N3; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N3`.
- **What it does.** Plain: operate the local daemon from the CLI —
  install it durably, start / restart / stop it, update it, switch
  remote control on or off for future starts and for the running
  daemon, and print the local CLI and running-daemon versions as JSON.
  Technical: durable local daemon management for local-driven use
  (bootstrap/install, start, restart, stop, update with a
  non-interactive yes flag, enable/disable remote control, version
  reporting as JSON). Prior coverage (browsing/attaching to sessions
  on the daemon) is already in Phase 2; *operating* the daemon is the
  new part.
- **Why deferred:** Phase 2 — the daemon substrate itself is optional
  local-only and outside the Phase 1 core; lifecycle operations come
  after the daemon exists.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* daemon (optional
  local-only). *Build order:* (1) daemon bootstrap/install +
  start/stop; (2) restart + version-as-JSON; (3) update;
  (4) remote-control enable/disable. *Dependencies / crates:* process
  management + local package update in DefterCode's own terms; no
  remote machinery. *Config surface:* daemon install location,
  remote-control default (off). *Tests + acceptance:* each lifecycle
  operation works against a local daemon and leaves no orphaned
  process; version output is valid JSON with both versions; update
  with the yes flag needs no interaction. *Must NOT break:* the daemon
  decision — optional, local-only, never mandatory, never remote,
  never on by default; the Phase 1 binary-size target (daemon stays
  out of the core binary or behind a feature gate — one binary, one
  job).
- **Handoff notes.** Already done: nothing (new operations; session
  browsing/attach already covered in Phase 2). Read first: the audit
  report §2.5 N3. Gaps: the audit does not specify where daemon
  updates come from (package source/channel) — the builder defines
  DefterCode's own update source at build time, with Peter's decision.
- **Status:** deferred — Phase 2.

### DF-2.41 — Frozen skills snapshot (reproducible runs without the network)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N5; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N5`.
- **What it does.** Plain: load a frozen set of skills from a JSON
  snapshot file instead of a live skills service, so a run is
  reproducible without the network. Technical: a snapshot file
  (JSON) holding a fixed skills set that the runner loads in place of
  the live skills source; the run then depends only on the file, not
  on network availability or on the service's current state.
- **Why deferred:** Phase 2 — the skills system itself is Phase 2
  work; the snapshot form is a reproducibility layer on top of it.
  The snapshot-over-live pattern matches DefterCode's frozen-prompt
  rule.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* skills. *Build
  order:* (1) skills loading (Phase 2); (2) snapshot file format +
  loader; (3) snapshot-over-live selection. *Dependencies / crates:*
  JSON parsing from the existing stack; no new dependency. *Config
  surface:* snapshot file path. *Tests + acceptance:* a run from a
  snapshot is byte-identical in skills loaded to the same snapshot
  loaded again, with the network unavailable; a snapshot taken from a
  live load reproduces that load. *Must NOT break:* the frozen-prompt
  rule; the seed (Seed v1 is approved — the loop optimises toward it,
  never silently changes it).
- **Handoff notes.** Already done: nothing (new form). Read first:
  the audit report §2.5 N5.
- **Status:** deferred — Phase 2.

### DF-2.42 — Thread-source classification (provenance on every thread)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N8; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N8`.
- **What it does.** Plain: record where every thread came from, so
  later triage can tell an agent-driven thread from an interactive one
  or a resumed one. Technical: a source label recorded on every newly
  created or forked thread and carried in the session record
  (provenance field on the thread: origin of the thread).
- **Why deferred:** Phase 2 — needs the session store to carry the
  field; provenance is a triage aid, not part of the Phase 1 core.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* sessions/store.
  *Build order:* (1) add the source field to the thread/session
  record; (2) set it at creation and at fork; (3) surface it in
  session listing/triage. *Dependencies / crates:* session store
  only; no new dependency. *Config surface:* none. *Tests +
  acceptance:* every new and forked thread carries a source label;
  resumed threads keep theirs; the label is visible in session
  listing. *Must NOT break:* the session-store schema (migrate, don't
  silently rewrite); SQLite sessions (Phase 1).
- **Handoff notes.** Already done: nothing (new field). Read first:
  the audit report §2.5 N8. Gaps: the audit gives examples of source
  values (agent-driven vs interactive vs resumed) but no closed
  vocabulary — the builder defines DefterCode's own source labels at
  build time.
- **Status:** deferred — Phase 2.

### DF-2.43 — Execution-policy rule files (policy-as-files with explicit ignore)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N9; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N9`.
- **What it does.** Plain: let the policy engine read rule files —
  separate from instruction files and from the main config — with a
  flag to ignore them for a run. Technical: user-level and
  project-level execution-policy rule files that the policy engine
  reads as policy-as-files; a per-run flag ignores them explicitly.
  The form is new even though policy-as-data already covers the
  substance.
- **Why deferred:** Phase 2 — the policy engine is Phase 1; the
  rule-file form is a Phase 2 extension of how policy is supplied.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* policy. *Build order:*
  (1) rule-file format + loader (user, then project, with clear
  precedence); (2) the explicit ignore flag. *Dependencies / crates:*
  existing config/policy parsing; no new dependency. *Config surface:*
  rule-file paths (user + project); the ignore flag. *Tests +
  acceptance:* a rule in the file is enforced; the ignore flag
  disables exactly the rule files and nothing else; precedence
  (project over user, or as specified) is documented and tested.
  *Must NOT break:* the fail-closed rule; the permission policy; the
  one global model-agnostic prompt.
- **Handoff notes.** Already done: policy-as-data (Phase 1
  substance). Read first: the audit report §2.5 N9. Gaps: the audit
  does not specify the rule-file format or the precedence between
  user and project files — the builder defines both in DefterCode's
  own terms at build time.
- **Status:** deferred — Phase 2.

### DF-2.44 — MCP server OAuth (streamable-HTTP + bearer + OAuth registration strategies)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N10; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N10`.
- **What it does.** Plain: connect DefterCode to an MCP server over
  HTTP (not just as a local command), with bearer-token auth and
  proper OAuth login. Technical: add a streamable-HTTP MCP server by
  URL (alongside the stdio-command form) with a bearer-token env var;
  optional OAuth client id/secret, client-registration strategy
  (automatic / client-metadata / dynamic registration) and resource
  parameter; login with a no-browser mode, explicit scopes, and the
  same registration strategy. Prior coverage named the management
  commands only; transport choice + OAuth is the new depth.
- **Why deferred:** Phase 2 — the MCP client is Phase 1; HTTP
  transport and OAuth are the Phase 2 depth on top of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* MCP client. *Build
  order:* (1) streamable-HTTP transport alongside stdio; (2) bearer
  token via env var; (3) OAuth login (no-browser mode, scopes,
  registration strategies). *Dependencies / crates:* HTTP client +
  OAuth flow from the smallest crates that fit, per the
  dependency-budget lesson — no whole cloud/OAuth SDK stack.
  *Config surface:* server URL, bearer-token env var name, OAuth
  client id/secret, registration strategy, resource parameter, login
  scopes. *Tests + acceptance:* an HTTP MCP server connects and
  serves tools; bearer auth is sent from the env var (never from a
  flag or a logged value); OAuth login works in no-browser mode with
  explicit scopes. *Must NOT break:* the MCP client contract; the
  credential rule — secrets live in env vars / the vault, never in
  flags, logs, or the binary.
- **Handoff notes.** Already done: MCP management commands (Phase 1
  client). Read first: the audit report §2.5 N10. Gaps: the audit
  names the registration strategies but does not define their
  behaviour in detail — the builder specifies DefterCode's own OAuth
  behaviour at build time.
- **Status:** deferred — Phase 2.

### DF-2.45 — Debug depth (bundled model catalog, scripted poke at a live daemon)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N14; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N14`.
- **What it does.** Plain: two deeper debug aids — inspect the model
  catalog from the bundled copy (no key, no network), and send a raw
  test message into a running server from the debug tooling. Technical:
  render the model catalog with a bundled-only option; send a raw
  message into a running app server from the debug tooling (a scripted
  poke at a live daemon, for diagnostics, not a session).
- **Why deferred:** Phase 2 — debug introspection is Phase 2 work;
  these are the deeper cuts of it, after the basic debug surface.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* debug/diagnostics.
  *Build order:* (1) bundled-only catalog rendering; (2) the scripted
  poke against a live local daemon. *Dependencies / crates:* existing
  debug stack; no new dependency. *Config surface:* bundled-only flag
  for the catalog; target daemon for the poke. *Tests + acceptance:*
  the catalog renders with no key and no network; the poke reaches a
  live daemon and returns its response without creating a session or
  a thread. *Must NOT break:* the daemon decision — local-only, and
  the poke is a diagnostic, never a back door into session control;
  the model-catalog source of truth.
- **Handoff notes.** Already done: nothing (new depth). Read first:
  the audit report §2.5 N14. Gaps: the audit does not specify the
  message format for the scripted poke — the builder defines
  DefterCode's own diagnostic message shape at build time.
- **Status:** deferred — Phase 2.

### DF-2.46 — Sandbox state as data (serialisable, auditable state, not flags)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N15; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N15`.
- **What it does.** Plain: describe the whole sandbox as one piece
  of data — a serialisable, auditable state — instead of a bag of
  flags. Technical: pass a complete sandbox state as opaque JSON;
  add readable roots to that state; disable network inside it; apply
  a named permission profile from the config stack; include managed
  (admin) requirements when resolving a profile. The state is data,
  so it can be saved, inspected, and replayed.
- **Why deferred:** Phase 2 — the Phase 1 sandbox is best-effort with
  modes; the state-as-data form is the Phase 2 hardening of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* policy/sandbox.
  *Build order:* (1) sandbox-state data shape (JSON) + loader;
  (2) readable-roots and network-disable inside the state;
  (3) named permission profiles from the config stack, with managed
  requirements included at resolve time. *Dependencies / crates:*
  JSON + existing sandbox/policy stack; no new dependency. *Config
  surface:* sandbox-state JSON input; named permission profiles in
  config. *Tests + acceptance:* a saved state replays to the same
  sandbox; network-disable inside the state is enforced; a profile
  resolves identically from the file and from the state. *Must NOT
  break:* the fail-closed rule; the sandbox model (best-effort in
  Phase 1, hardened here — never weaker); the permission policy.
- **Handoff notes.** Already done: sandbox modes (Phase 1).
  Read first: the audit report §2.5 N15. Gaps: the audit does not
  specify the JSON schema for the state — the builder defines
  DefterCode's own schema at build time.
- **Status:** deferred — Phase 2.

### DF-2.47 — Daemon foreground mode (no background process left behind)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N18; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N18`.
- **What it does.** Plain: run the server in the foreground until
  interrupted, instead of managing a background daemon — nothing is
  left running behind after it stops. Technical: an embedded
  server run in the foreground (until interrupted) as the debug/CI
  spelling of the daemon; no background process is left behind.
- **Why deferred:** Phase 2 — the daemon substrate is optional
  local-only; the foreground spelling is the CI/debug form of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* daemon (optional
  local-only). *Build order:* (1) foreground server run; (2) clean
  shutdown on interrupt. *Dependencies / crates:* existing server
  stack; no new dependency. *Config surface:* one foreground flag; no
  new config key. *Tests + acceptance:* the foreground run serves
  until interrupted, then exits with no daemon process remaining
  (assert by process listing in CI); interrupt handling is clean.
  *Must NOT break:* the daemon decision — optional, local-only,
  never mandatory, never remote, never on by default.
- **Handoff notes.** Already done: nothing (new mode; pairs with
  DF-2.40 lifecycle management). Read first: the audit report §2.5
  N18.
- **Status:** deferred — Phase 2.

### DF-2.48 — Hook trust model (persisted trust, loud bypass flag)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N19; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N19`.
- **What it does.** Plain: hooks only run when their source is
  trusted — and trust is remembered, not re-asked every run — with a
  loud, explicit bypass for automation that already vets hook sources.
  Technical: hooks run only with persisted trust (trust recorded per
  hook source); a run may bypass the trust requirement with an
  explicitly-named, grep-visible flag for automation that already vets
  hook sources. The bypass is loud, never silent.
- **Why deferred:** Phase 2 — deepens DF-2.08 (hooks); the hooks
  module itself is Phase 2, and the trust layer sits on top of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* hooks (DF-2.08).
  *Build order:* (1) hooks (DF-2.08); (2) persisted per-source trust
  store; (3) the explicit bypass flag. *Dependencies / crates:*
  trust store (local file, existing stack); no new dependency.
  *Config surface:* trust store location; the bypass flag (name in
  DefterCode's own terms, kept grep-visible and explicitly worded).
  *Tests + acceptance:* an untrusted hook source does not run; a
  trusted source runs without re-prompting; the bypass flag is
  required (and visible in logs) to skip trust; no silent bypass
  path exists. *Must NOT break:* DF-2.08 hooks; the fail-closed rule;
  the bypass discipline (a bypass is never a default, never silent).
- **Handoff notes.** Already done: nothing (depends on DF-2.08).
  Read first: the audit report §2.5 N19 and DF-2.08.
- **Status:** deferred — Phase 2.

### DF-2.49 — Upstream-proxy routing for private IPs (exec-server)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N27; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N27`.
- **What it does.** Plain: let permitted private-IP destinations go
  through the configured upstream proxy instead of connecting
  directly — loopback stays local. Technical: a flag allowing
  permitted private-IP destinations to use the configured upstream
  proxy; narrow, explicit, off by default; loopback destinations
  remain local.
- **Why deferred:** Phase 2 — exec-server network detail; the local
  exec-server itself is Phase 2, and this routing option is a narrow
  extension of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* exec-server/network.
  *Build order:* (1) local exec-server (Phase 2); (2) the
  upstream-proxy routing option, off by default. *Dependencies /
  crates:* existing proxy/network stack; no new dependency. *Config
  surface:* one off-by-default flag + the upstream proxy config it
  uses. *Tests + acceptance:* with the flag off, private-IP
  destinations do not use the proxy; with it on, permitted ones do
  and loopback still stays local. *Must NOT break:* the local-first
  rule (no remote by default); the daemon decision — optional,
  local-only.
- **Handoff notes.** Already done: nothing (new option). Read first:
  the audit report §2.5 N27. Gaps: the audit does not define which
  private-IP ranges count as "permitted" — the builder defines
  DefterCode's own permitted set at build time.
- **Status:** deferred — Phase 2.

### DF-2.50 — Parent-bound exec-server lifecycle (server dies with its parent — no orphaned server when a coding agent stops)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N28; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.2). Extract `BA-X-N28`.
- **What it does.** Plain: bind the exec-server's lifetime to its
  parent process — when a coding agent stops, the server dies with it, so no
  orphaned server is ever left running. Technical: read rotating
  executor credentials from stdin and exit when the pipe closes; exit
  when the parent-owned stdin pipe closes; use agent-identity auth
  from an access token for registration. The pattern that matters is
  the lifetime binding, not the credential transport.
- **Why deferred:** Phase 2 — the local exec-server is Phase 2; the
  parent-bound lifecycle is the safe-shutdown discipline on top of
  it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* exec-server (optional
  local-only). *Build order:* (1) local exec-server (Phase 2);
  (2) stdin-pipe lifetime binding + credential-from-stdin;
  (3) agent-identity auth. *Dependencies / crates:* stdlib process
  I/O; no new dependency. *Config surface:* none new (lifetime is a
  behaviour, not a setting). *Tests + acceptance:* killing the parent
  (closing stdin) terminates the server promptly; no orphaned server
  remains after the parent exits (assert by process listing);
  credentials arrive via stdin only, never via flags or logs. *Must
  NOT break:* the daemon decision — optional, local-only; the
  credential rule — secrets via stdin/env only, never printed.
- **Handoff notes.** Already done: nothing (new lifecycle). Read
  first: the audit report §2.5 N28. Gaps: the audit does not specify
  the credential rotation format — the builder defines DefterCode's
  own stdin credential shape at build time.
- **Status:** deferred — Phase 2.

### DF-2.51 — Credential switch + safe (redacted) export (BA-O-2)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N2. Extract `BA-O-2`.
- **What it does.** Plain: Peter can hold more than one saved account per integration and switch which one is active, and can export a redacted inventory of his accounts — never the secrets themselves. Technical: per-integration multi-account store with an active-account pointer; an export command that emits account/integration names only, with secret values stripped; an import command that reads back an export the harness itself produced and registers the accounts it names.
- **Why deferred:** Phase 2 — account switching is a small auth-layer addition once Phase 1 credential storage is settled; the safe export shape needs the Secure Vault flow to exist first so secrets have somewhere legitimate to move through. The raw secrets-export form found in the comparator (printing stored credentials including secrets as JSON) is REJECTED and is not part of this entry.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` auth/config. *Build order:* (1) multi-account store + switch; (2) redacted export; (3) import round-trip. *Dependencies/crates:* none new; Secure Vault flow for any secret movement. *Config surface:* active account per integration, persisted in config. *Tests + acceptance:* switching accounts changes which account the next call uses; an export contains zero secret values (asserted by a test that greps the output for secret-shaped values); an import round-trips accounts without ever printing a secret. *Must NOT break:* no secret value ever reaches stdout, a file, or a log; one global model-agnostic prompt; permission policy.
- **Handoff notes.** Already done: nothing (Phase 1 credential storage is the prerequisite). Read first: audit §2.4 N2. Gaps: the audit does not specify the export file format beyond "JSON inventory" — the builder picks the schema at design time, keeping it redacted by construction.
- **Status:** proposed — not approved.

### DF-2.52 — Debug introspection: agents, config sources, heap snapshot, global paths (BA-O-3)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N3. Extract `BA-O-3`.
- **What it does.** Plain: four read-only diagnostics that explain what the harness is doing without starting a session — which agents are registered, which config files produced the running config, a memory snapshot for a runaway-memory investigation, and where the harness keeps its data. Technical: a `debug` command group with four subcommands: list registered agents with resolved settings; list every configuration source in precedence order, naming the file behind each effective value; write a heap snapshot of the running process and print its path; print the global data/config/cache/state directories.
- **Why deferred:** Phase 2 — cheap diagnostics that extend `defter doctor` (C18); they need the config layer and agent registry to be settled first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` diagnostics / `defter doctor`. *Build order:* (1) global paths + agents listing; (2) config-sources listing; (3) heap snapshot. *Dependencies/crates:* Rust heap-profiling support for the snapshot subcommand only (chosen at design time; no new dependency for the listings). *Config surface:* none (read-only; snapshot directory overridable by flag). *Tests + acceptance:* each subcommand runs without starting a session; the config listing names the file behind every effective value in a test setup; the heap snapshot lands at the printed path. *Must NOT break:* never starts a session or sends a prompt; never prints a secret value; `defter doctor` behaviour unchanged.
- **Handoff notes.** Audit's highest-value near-term item — cheap, extends `defter doctor`. C18 (`defter doctor`, §7) is the family this extends — it is NOT built yet; an earlier note saying it was already done was wrong, corrected 3 Dec 2026. Read first: audit §2.4 N3.
- **Status:** proposed — not approved.

### DF-2.53 — Session export / import with sanitisation (BA-O-4)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N4. Extract `BA-O-4`.
- **What it does.** Plain: Peter can export a session as JSON (backup, moving it to another machine, handing a repro to a developer) and import session data back from a JSON file or a URL, with sensitive transcript and file data redacted before anything is written. Technical: session export with a sanitise option that redacts secret-shaped and sensitive values from transcript and file data; session import that validates the file before adopting it, targets a chosen directory, and never overwrites an existing session silently.
- **Why deferred:** Phase 2 — builds on the Phase 1 session operations (O9/D1); the sanitise discipline is the point of the feature and needs the redaction rules settled first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions/store. *Build order:* (1) sanitised export; (2) import with validation. *Dependencies/crates:* none new. *Config surface:* none (flags only: sanitise on/off, target directory). *Tests + acceptance:* a sanitised export contains no secret-shaped value (test-grepped); an export/import round-trip reproduces the session's messages; importing a malformed file fails loudly without creating a session; importing over an existing session id is refused or explicitly confirmed, never silent. *Must NOT break:* session store integrity; fail-closed rule; no secret value in any exported file.
- **Handoff notes.** Audit's highest-value near-term item — the sanitise discipline is the point. Already done: session operations O9/D1 (Phase 1). Read first: audit §2.4 N4.
- **Status:** proposed — not approved.

### DF-2.54 — Archived (hidden) sessions for scripted/CI runs, file attach, session title (BA-O-6)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N6. Extract `BA-O-6`.
- **What it does.** Plain: a non-interactive run can be created archived — it runs and is stored, but stays out of session lists — so scripted or CI runs stop polluting Peter's list; the same run can attach a file to its opening message and set the session's title at launch. Technical: an `archived` flag on non-interactive runs (hidden from list output, retrievable by id); a file-attach option on the opening message; a title option set at launch; thinking blocks shown for the run.
- **Why deferred:** Phase 2 — small; the archived flag is the valuable slice for evals and benchmarks, and it pairs with ephemeral runs (C23, §7 — not yet built; ephemeral runs leave no session at all) rather than duplicating them.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions/runner. *Build order:* (1) archived flag + hidden-from-list; (2) file attach + title at launch. *Dependencies/crates:* none new. *Config surface:* none (per-run flags). *Tests + acceptance:* an archived run does not appear in the session list but is retrievable by id; the attached file is visible to the run; the title is the session's title. *Must NOT break:* session list semantics for normal sessions; driver protocol v1.0.
- **Handoff notes.** Already done: the non-interactive run itself (`--print` / driver, Phase 1). C1 (headless streaming JSON event vocabulary, §7) is NOT built — an earlier note naming C1 as done was wrong, corrected 3 Dec 2026. Read first: audit §2.4 N6.
- **Status:** proposed — not approved.

### DF-2.55 — Session replay on resume, with a limit (BA-O-7)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N7. Extract `BA-O-7`.
- **What it does.** Plain: when resuming a session in the minimal interface, the harness can restore the session's recent history into view — the newest N messages — or resume blind if replay is disabled. Technical: a replay option on resume that restores the newest N messages (limit configurable, default set at design time), plus a no-replay option that restores none.
- **Why deferred:** Phase 2 — TUI/session polish; needs the session store and minimal UI settled first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions + minimal UI. *Build order:* single slice — replay flag + limit, then no-replay. *Dependencies/crates:* none new. *Config surface:* replay limit (flag; default chosen at design time — the comparator used 200). *Tests + acceptance:* resuming with replay shows exactly the last N messages; resuming without replay shows none; the limit is respected exactly. *Must NOT break:* resume semantics (O9/C11); minimal-UI behaviour otherwise unchanged.
- **Handoff notes.** Already done: resume (O9/C11, Phase 1). E6 (minimal UI, §3) is NOT built — an earlier note saying it was already done was wrong, corrected 3 Dec 2026. Read first: audit §2.4 N7. Gaps: the audit records the comparator's default limit (200) only as observed behaviour — DefterCode's default is a design-time choice, not inherited.
- **Status:** proposed — not approved.

### DF-2.56 — Direct API invocation from the CLI + stdio serve mode (BA-O-9)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N9. Extract `BA-O-9`.
- **What it does.** Plain: a CLI command that makes one request to the running server by operation id (or method + path), with body, headers, and path/query parameters — the scriptable front door to the typed protocol for Peter and for a coding agent driving the harness from a shell; alongside it, the server can be started in stdio mode, speaking the protocol over standard input/output instead of a port. Technical: a thin `api` CLI adapter over the typed protocol (E4/O19) that resolves an operation id, sends the request, and prints the response; a stdio transport option on `serve` that listens on no port.
- **Why deferred:** Phase 2 — thin adapter, but it needs the typed protocol (E4/O19) to exist first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter` CLI + protocol. *Build order:* (1) direct-invocation command; (2) stdio serve mode. *Dependencies/crates:* none new. *Config surface:* none (per-invocation arguments). *Tests + acceptance:* a read-only operation returns the same result as the equivalent TUI action; stdio mode listens on no port; a bad operation id fails with the list of valid ones, not a hang. *Must NOT break:* typed protocol v1.0; agent-driver mode (no LLM call inside the driver path); no port opened by stdio mode.
- **Handoff notes.** E4 (one typed protocol, many front-ends, §3) is NOT built as one protocol — the driver protocol exists but does not serve the TUI; an earlier note saying it was already done was wrong, corrected 3 Dec 2026. Read first: audit §2.4 N9.
- **Status:** proposed — not approved.

### DF-2.57 — Background-service configuration via the CLI (BA-O-10)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N10. Extract `BA-O-10`.
- **What it does.** Plain: when the optional daemon exists, its configuration can be read, set, and cleared from the command line without editing files by hand. Technical: `service get / set / unset` subcommands operating on background-service configuration keys, visible to the next daemon start.
- **Why deferred:** Phase 2, conditional on the optional daemon existing — never a Phase 1 dependency (Peter's daemon decision, 3 Dec 2026 ~20:56 WAT: daemon is optional, local-only). If the daemon is never built, this entry has nothing to configure.
- **When scheduled:** Phase 2, conditional on the optional daemon.
- **Implementation details.** *Where it fits:* daemon/service config. *Build order:* after the optional daemon lands — (1) get; (2) set/unset. *Dependencies/crates:* none new. *Config surface:* the daemon's own configuration keys (defined by the daemon slice). *Tests + acceptance:* a set value is visible to the next daemon start; unsetting restores the default; nothing here works — or is needed — when the daemon is not in use. *Must NOT break:* daemon remains optional and local-only; no background process left behind by a config command.
- **Handoff notes.** Already done: nothing (depends on the optional daemon). Read first: audit §2.4 N10. Gaps: the audit does not enumerate the daemon's configuration keys — those are defined by the daemon slice itself, not by this entry.
- **Status:** proposed — not approved.

### DF-2.58 — Self-update method choice + dry-run uninstall (BA-O-12)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N12. Extract `BA-O-12`.
- **What it does.** Plain: self-update lets Peter pick the installation method and a target version, and uninstall offers a dry run that shows what would be removed without removing it. Technical: an update command taking a method choice (from the methods DefterCode ships — the comparator offered eight: curl, npm, pnpm, bun, yarn, a version-manager path, brew, winget) and a target version with or without a leading `v`; an uninstall command with a dry-run option and a force option that skips confirmations, keeping session data, configuration, and state.
- **Why deferred:** Phase 2 — extends the self-update behaviour already specified (Codex X16), which did not specify method choice; packaging/distribution work that follows Phase 1.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* packaging/distribution. *Build order:* (1) method choice + target version on update; (2) dry-run + force on uninstall. *Dependencies/crates:* none new (uses the install methods DefterCode ships). *Config surface:* none (per-invocation options). *Tests + acceptance:* updating by an explicit method uses that method; dry-run uninstall removes nothing; uninstall keeps session data, configuration, and state. *Must NOT break:* installed binary integrity; release size gate (measured on the installed binary, per audit §3.6).
- **Handoff notes.** Already done: self-update shape (Codex X16). Read first: audit §2.4 N12. Gaps: the eight methods listed are the comparator's menu, not DefterCode's — the builder picks which methods DefterCode actually ships at design time.
- **Status:** proposed — not approved.

### DF-2.59 — Configuration reload without restart + filesystem watcher feeding it (BA-O-13 + BA-O-19, merged)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N13 and N19 (merged — one entry, both IDs). Extract `BA-O-13`, `BA-O-19`.
- **What it does.** Plain: Peter edits a config file and applies it without restarting a session — a reload command picks up the change and reports what changed — and a filesystem watcher notices the edit so the harness can offer (or perform) the reload instead of requiring a restart. Technical: a `reload` command that re-reads configuration (agents, permissions, models, plugins) into the running process, reports what changed, and on a broken config refuses the reload and keeps the last good config running; a native file watcher on config, plugin, skill, and instruction files that emits a change notification feeding the reload offer.
- **Why deferred:** Phase 2 — needs the config layer settled; the watcher is the mechanism underneath reload, not a user-facing feature on its own, so the two are scheduled together.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` config (reload) + config/plugins watcher. *Build order:* (1) reload command with fail-safe; (2) watcher feeding the reload offer. *Dependencies/crates:* a filesystem-watch library for the watcher (small; the comparator's native watcher module was 0.51 MB — DefterCode's must be priced before approval). *Config surface:* watch set (which paths are watched); reload behaviour (offer vs perform — design-time choice). *Tests + acceptance:* editing a permission rule and reloading changes the next decision; a broken config file does not kill the session; the reload report names what changed; editing a config file produces a reload offer within seconds; the watcher never fires for files outside its watch set. *Must NOT break:* fail-closed rule; permission policy; last-good-config guarantee; one global model-agnostic prompt.
- **Handoff notes.** Audit's near-term pick — small, high daily value once config editing is routine. Already done: nothing (config layer is the prerequisite). Read first: audit §2.4 N13 and N19.
- **Status:** proposed — not approved.

### DF-2.60 — Change-directory + file-diff tools (BA-O-20)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N20. Extract `BA-O-20`.
- **What it does.** Plain: two small model-facing tools — one moves the agent's working directory within the directories Peter allowed, the other shows the difference between two versions of a file as a bounded, model-readable diff. Technical: a change-directory tool constrained to the allowed roots (refuses any directory outside them); a file-diff tool taking two file versions (or working tree vs snapshot) and returning a bounded diff per the output-bounding rule, with the full diff retrievable.
- **Why deferred:** Phase 2 — small tools; change-directory pairs with extra working directories (DF-2.17) and both need the Phase 1 tool set settled first. Note: this file-diff tool *shows* a diff; it is distinct from diff-*apply*, which applies one.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` tools. *Build order:* (1) change-directory; (2) file-diff. *Dependencies/crates:* none new. *Config surface:* allowed roots (shared with DF-2.17). *Tests + acceptance:* changing directory outside the allowed roots is refused; a diff of a large file is bounded per the output-bounding rule, with the full diff retrievable. *Must NOT break:* allowed-roots enforcement; output bounding (O4); permission policy; driver protocol v1.0.
- **Handoff notes.** Already done: Phase 1 tool set (the family these extend). Read first: audit §2.4 N20.
- **Status:** proposed — not approved.

### DF-2.61 — Session-interrupt as a model-callable tool (BA-O-21)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N21. Extract `BA-O-21`.
- **What it does.** Plain: the agent (or a subagent) can interrupt a running session through a tool call, so a parent agent can stop a child session cleanly or an agent can stop its own runaway work. Technical: a session-interrupt tool taking a session id, stopping that session with its pending input preserved; the interruption is recorded as an interruption, never as a tool result.
- **Why deferred:** Phase 2 — distinct from Peter interrupting from the TUI, and distinct from the interruption *semantics* in O1 (interruption is not a tool result); the tool surface itself is new and needs the session model settled first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions/tools. *Build order:* single slice — interrupt tool + recording. *Dependencies/crates:* none new. *Config surface:* none (tool call only; permission-gated like any tool). *Tests + acceptance:* interrupting a session stops it without deleting its pending input; the interruption is recorded as an interruption, never as a tool result. *Must NOT break:* O1 interruption semantics; permission policy; session store integrity.
- **Handoff notes.** Already done: O1 interruption semantics (Phase 1). Read first: audit §2.4 N21.
- **Status:** proposed — not approved.

### DF-2.62 — External tool-server resources and events as tools (BA-O-22)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N22. Extract `BA-O-22`.
- **What it does.** Plain: beyond calling tools from attached external tool servers, the harness also exposes those servers' readable data items (resources) and server-pushed notifications (events) as model-facing tools — so the model can read a server's data and react to its events, not just call its tools. Technical: resource-read and event-subscription tools in the MCP pool, namespaced per server; resource reads go through the same permission policy as a tool call; a server that drops reconnects without restarting the harness (O12 resilience).
- **Why deferred:** Phase 2 — extends the external-tool-server support (O12/D3), which specifies tools only; resources and events are the new slice.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` MCP pool. *Build order:* (1) resources as tools; (2) events as tools. *Dependencies/crates:* none new (builds on the O12/D3 MCP client). *Config surface:* per-server resource/event exposure (design-time choice: on by default or opt-in per server). *Tests + acceptance:* a resource read goes through the same permission policy as a tool call; a server that drops reconnects without restarting the harness. *Must NOT break:* O12 resilience; permission policy; driver protocol v1.0.
- **Handoff notes.** Already done: external-tool-server tools (O12/D3, Phase 1 family). Read first: audit §2.4 N22. Gaps: the audit names the surface (resources, events) but not the event-stream shape or the resource addressing scheme — both are design-time decisions for the builder.
- **Status:** proposed — not approved.

### DF-2.63 — Live-update event taxonomy (`*.updated` events) (BA-O-24)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N24. Extract `BA-O-24`.
- **What it does.** Plain: when a model, agent, skill, integration, or plugin changes, the server emits a typed update event on the event feed, so long-lived clients refresh what they show without polling and one-shot clients know to re-read the list. Technical: a `*.updated` event per registry kind (model/agent/skill/integration/plugin) on the event feed (O6/C25); the event-side companion to non-blocking plugin loading (O14), which says lists may be partial on a cold start — these events are how clients learn the lists became complete.
- **Why deferred:** Phase 2 — extends the event feed (O6/C25) and plugin loading (O14); needs those registries settled first.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` events/protocol. *Build order:* single slice — emit on registry change, per kind. *Dependencies/crates:* none new. *Config surface:* none. *Tests + acceptance:* changing an agent emits its update event; a client that missed the cold-start list converges to the complete list after the events. *Must NOT break:* event feed semantics (O6/C25); driver protocol v1.0; no polling regressions.
- **Handoff notes.** Already done: the event feed in the loose sense (O6 — the loop emits events) and non-blocking plugin loading (O14). C25 (encode-once fan-out, §7) is NOT built — an earlier note naming C25 as done was wrong, corrected 3 Dec 2026. Read first: audit §2.4 N24. Gaps: the audit cites the event names from source research rather than an observed list — the exact event set is confirmed at design time against DefterCode's own registries.
- **Status:** proposed — not approved.

### DF-2.64 — Teleport sessions (resume a session handed off from elsewhere)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N1; §3.3 flag census). Extract `BA-C-N1`.
- **What it does.** Plain: Peter resumes a session that was handed
  off live from another machine or context — a "teleported" session —
  by naming it, optionally by id. Technical: resume of a live
  hand-off, not of stored history. Distinct from PR-linked resume and
  handoff resume (F14): teleport is the live hand-off of a running
  session, not a stored-history lookup. The resumed session arrives in
  the current terminal with its full history.
- **Why deferred:** Phase 2 — builds on the Phase 1 session store and
  the Phase 2 session operations; the hand-off transport does not
  exist yet.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core`
  sessions. *Build order:* (1) teleport hand-off record (name/id);
  (2) resume path in the current terminal; (3) unknown-id error.
  *Dependencies/crates:* none named in the audit — choose at build
  time, pin and record. *Config surface:* none. *Tests + acceptance:*
  a teleported session resumes with its full history; an unknown
  teleport id reports no such session. *Must NOT break:* session
  identity (one session, one id); the permission policy; no session
  data leaves Peter's box without his say-so.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N1.
  Open question for the Phase 2 coordinator: if teleport turns out to
  be the same mechanism as handoff resume (F14/D10), merge the two
  and drop this row — the flag exists separately in the reference, so
  it is recorded separately here.
- **Status:** deferred — Phase 2.

### DF-2.65 — Auto-mode configuration (inspect / reset)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N2; §3.4 subcommand census).
  Extract `BA-C-N2`.
- **What it does.** Plain: DefterCode keeps an "auto mode"
  configuration — the rules under which the agent adjusts its own
  approval behaviour automatically — and Peter can inspect it and
  reset it to defaults from a command. Technical: a command with two
  operations, inspect (print the effective auto-mode rules) and reset
  (restore defaults and say what changed). This is configuration
  management, not the auto permission mode itself (F4) — the two must
  not be conflated.
- **Why deferred:** Phase 2 — configuration management on top of the
  Phase 1 permission modes; the auto-mode rules themselves are a
  Phase 1/2 permission-design matter.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core`
  permissions/config. *Build order:* (1) inspect (print effective
  rules); (2) reset to defaults with a what-changed report.
  *Dependencies/crates:* none new. *Config surface:* the auto-mode
  rules themselves (shape to be fixed when the permission design
  lands); reset restores the shipped defaults. *Tests + acceptance:*
  inspect prints the effective auto-mode rules; reset restores
  defaults and says what changed. *Must NOT break:* fail-closed rule;
  the permission policy; reset must never silently widen approvals.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N2.
  Do not conflate with the auto permission mode (F4).
- **Status:** deferred — Phase 2.

### DF-2.66 — Setting-source selection (which setting layers load)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N5; §3.3 flag census). Extract `BA-C-N5`.
- **What it does.** Plain: Peter chooses, per launch, which setting
  sources apply (user, project, local) — instead of always loading
  all of them. Technical: a launch-time comma-separated source list;
  the session runs under exactly those sources. Distinct from the
  `-c` overrides (C21), which *add* values; this row *selects* layers.
- **Why deferred:** Phase 2 — builds on the Phase 1 config loading
  (config sources must exist and be layered before they can be
  selected).
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` config.
  *Build order:* (1) per-launch source list on the launch path;
  (2) layer filtering before the session starts. *Dependencies/crates:*
  none new. *Config surface:* the launch-time source list (user /
  project / local); no new file surface. *Tests + acceptance:*
  launching with only "project" ignores user and local settings
  demonstrably — a setting present only in the user file has no
  effect. *Must NOT break:* config precedence where sources are
  selected; the fail-closed rule; no setting source is silently
  dropped without the launch choice saying so.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N5.
  Distinct from C21's `-c` overrides (add values vs select layers).
- **Status:** deferred — Phase 2.

### DF-2.67 — Launch-time system-prompt override
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N7; §3.3 flag census; §6.3
  tension note). Extract `BA-C-N7`.
- **What it does.** Plain: Peter can replace the session's system
  prompt, or append text to it, from the command line at launch.
  Technical: a launch-time override (full replacement text, or
  appended text) that takes effect for the session; appended text is
  present in the prompt the model sees.
- **Why deferred:** Phase 2 — and subject to a hard precondition.
  ⚠️ **TENSION, stated prominently:** this cuts against the
  frozen-stable-prompt invariant (Tier 1 stable, byte-identical,
  hashed, versioned — slice 1.1b / `docs/phase1/PROMPT.md`). A silent
  prompt mutation would break the measurement regime (DF-2.02 /
  DF-2.18), which cannot trust its own prompt versions if the prompt
  can change without a version change. **This must NOT be implemented
  without the prompt-version gate first:** if built, the override must
  be recorded as a prompt *version change* in the session log (new
  hash, new version), never as a silent mutation. The Phase 1
  coordinator must decide this explicitly before building.
- **When scheduled:** Phase 2 — after the prompt measurement regime
  exists, so the override is measurable; and only after the
  prompt-version gate lands.
- **Implementation details.** *Where it fits:* `defter-core` prompt
  builder. *Build order:* (1) prompt-version gate (override recorded
  as a new prompt version with a new hash in the session log — a gate
  failure if a silent mutation is possible); (2) launch-time override
  (replace / append); (3) session-log version entry. *Dependencies/crates:*
  none new. *Config surface:* launch-time prompt text / append text
  only; no persisted override. *Tests + acceptance:* the override
  takes effect for the session; the appended text is present in the
  prompt the model sees; the session log records a new prompt version
  with a new hash; a silent mutation fails the gate. *Must NOT break:*
  the frozen-stable-prompt invariant (Tier 1 byte-identical, hashed,
  versioned); prompt measurement (DF-2.02 / DF-2.18); one global
  model-agnostic prompt — the override is a versioned change to that
  prompt, not a second prompt.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N7,
  §6.3, §7 gate 5 (prompt-version gate); `docs/phase1/PROMPT.md`;
  PROMPT_COMPARE §3. ⚠️ **Do not implement without the
  prompt-version gate.** The coordinator's explicit decision is
  required before this leaves deferred status.
- **Status:** deferred — Phase 2.

### DF-2.68 — Bundled first-party MCP servers (GitHub, Office 365)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N10; §3.8 bundled-MCP
  inventory). Extract `BA-C-N10`.
- **What it does.** Plain: DefterCode ships two ready-to-use tool
  servers of its own — one exposing repository operations (issues,
  pull requests, files, search) and one exposing office operations
  (mail, calendar, documents, with a document-extraction helper).
  Peter enables one by name; no separate install. Technical: thin
  servers over DefterCode's existing MCP client (D3); each server's
  tools become available in the session through that client.
  Credentials come via vault/env, never in files.
- **Why deferred:** Phase 2 (GitHub first — Peter's code lives there)
  / Phase 3 (Office 365 — only if Peter asks). Builds on the MCP
  client (D3); the shipped servers are not in any prior list — the
  MCP *client* is covered, the servers are not.
- **When scheduled:** Phase 2 (GitHub server); Phase 3 (Office 365
  server, only if Peter asks).
- **Implementation details.** *Where it fits:* a new
  `defter-mcp-servers` crate (thin servers over `defter-core`'s MCP
  client), or vendored as separate small binaries — decide at build
  time. **Never inside the core binary** — the reference ships its
  repository server as a ~25 MB binary inside the app bundle, which
  is exactly the bloat pattern the audit warns about (§2, §5 gate 3:
  no second application inside the product). *Build order:* (1) GitHub
  server (repository operations); (2) Office 365 server, only if Peter
  asks. *Dependencies/crates:* the MCP client (D3) + the two servers'
  own thin dependencies, pinned and recorded; each server's
  dependencies are priced with it, not hidden inside the core.
  *Config surface:* enable-by-name per server; credentials via Secure
  Vault / env only, never in files. *Tests + acceptance:* each server
  lists its tools, answers a real call, and refuses without
  credentials; disabling it removes its tools. *Must NOT break:* the
  15 MB size gate (servers are separate, optional downloads, never
  core weight); the MCP client contract (D3); secret hygiene (no
  credential in files, logs, or the binary).
- **Handoff notes.** Already done: MCP client (D3) exists as the
  transport; no bundled server exists. Read first: audit §5 N10,
  §2.3/§2.5 (the duplication cost of the reference's shipped server).
  Gaps: the audit inventories the reference servers by size only
  (names + sizes, contents never read); DefterCode's server tool sets
  are to be designed from Peter's actual needs, not from the
  reference's tool list.
- **Status:** deferred — Phase 2.

### DF-2.69 — Stall sampler (responsiveness watchdog worker)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N16; §3.6 worker inventory).
  Extract `BA-C-N16`.
- **What it does.** Plain: a named background worker samples the
  agent loop for stalls — long pauses with no progress — and reports
  them as a diagnostic signal, not as an interruption. Technical: a
  worker in the named-worker pattern (F19), never in the agent loop;
  sampling interval from config; stall reports go to the session log
  / doctor output, naming the duration.
- **Why deferred:** Phase 2 — observability on top of the Phase 1
  agent loop; needs the named-worker pattern (F19) it belongs to.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core`
  observability (a named worker in the F19 pattern). *Build order:*
  (1) sampler worker + interval config; (2) stall reports in the
  session log / doctor output. *Dependencies/crates:* none new.
  *Config surface:* sampling interval. *Tests + acceptance:* a
  deliberately stalled loop produces a stall report naming the
  duration; a healthy loop produces none; killing the worker restarts
  it and the session continues (F19 gate). *Must NOT break:* the agent
  loop (the sampler observes, never interrupts); the worker pattern —
  heavy work never in the agent loop; a crash restarts the worker,
  not the session.
- **Handoff notes.** Already done: nothing (worker pattern F19 is the
  shape it follows). Read first: audit §5 N16, §3.6.
- **Status:** deferred — Phase 2.

### DF-2.70 — Background file index (search worker)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N17; §3.6 worker inventory).
  Extract `BA-C-N17`.
- **What it does.** Plain: a named background worker maintains an
  index of the project's files so search is instant and never blocks
  the agent loop; the index updates as files change. Technical: the
  workerised, incremental form of the Phase 1 derived index (FTS5 +
  tantivy) — indexed search results, refreshed on file change, over
  the working directories plus `--add-dir` roots (DF-2.17).
- **Why deferred:** Phase 2 — builds on the Phase 1 search tool
  family and the derived index; the workerised, incremental form is
  the Phase 2 step.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` search.
  *Build order:* (1) index worker over the Phase 1 derived index;
  (2) incremental updates on file change; (3) `--add-dir` roots.
  *Dependencies/crates:* the Phase 1 index (FTS5 + tantivy); no new
  dependency named in the audit. *Config surface:* working-directory
  roots (via `--add-dir`); index location. *Tests + acceptance:*
  searching a large project returns from the index without running a
  fresh scan in the agent loop; killing the worker restarts it and the
  session continues (F19 gate). *Must NOT break:* the agent loop (no
  fresh scan in it); the worker pattern (F19); search correctness —
  the index must never return stale results as current.
- **Handoff notes.** Already done: Phase 1 search tools + derived
  index (the base this workerises). Read first: audit §5 N17, §3.6.
- **Status:** deferred — Phase 2.
### DF-2.71 — Session operations, snapshots, and session search (snapshot + durable-record half) (REA follow-up D1)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D1). Scope narrowed in this draft: the search half is DF-2.33 and resume/create is Phase 1 — this entry is the snapshot + durable session-record operations only.
- **What it does.** Plain: sessions are durable records Peter can create, snapshot, and search — a snapshot freezes a session's state so it can be returned to later. Technical: a snapshot operation on a durable session record (state frozen with an id and timestamp, restorable); session records support create/resume/snapshot as operations on the store. Search across sessions is DF-2.33, not this entry.
- **Why deferred:** Phase 2 — builds on the Phase 1 session store (C2/C11).
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions (store operations). *Build order:* (1) snapshot operation (freeze + id); (2) restore from a snapshot; (3) snapshot listing per session. *Dependencies/crates:* none new. *Config surface:* snapshot retention (count/age, defaults at design time). *Tests + acceptance:* snapshotting then changing the session, then restoring, returns the snapshotted state exactly; snapshots are listed per session; a snapshot never loses the conversation it froze. *Must NOT break:* checkpoint/rewind semantics (DF-1.02/DF-1.03 — a snapshot is a session-level freeze, not a checkpoint); the permission policy.
- **Handoff notes.** Read first: follow-up §6.2 D1. Related: DF-2.33 (global search across sessions — the search half); DF-2.54/DF-2.55 (archived sessions, replay on resume); DF-1.02/DF-1.03 (checkpoints/rewind — adjacent, not the same). Gaps: the follow-up does not specify snapshot retention or whether a snapshot is a full copy — the builder decides at design time.
- **Status:** deferred — Phase 2.

### DF-2.72 — Hidden helper agents (REA follow-up D2)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D2).
- **What it does.** Plain: three small agents run automatically in the background and are never shown as the main agent — one compacts the conversation, one titles the session, one writes summaries. Technical: helper agents (compaction, titling, summaries) invoked by the runner at defined points, running with the same model but a narrow instruction each; their work is recorded in the session record but they never appear as the acting agent in the conversation.
- **Why deferred:** Phase 2 — needs the Phase 1 loop settled first; the helpers touch the session's own bookkeeping.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` runner (helper invocations) + session record. *Build order:* (1) titling helper; (2) summaries helper; (3) compaction helper (with C9). *Dependencies/crates:* none new. *Config surface:* enable/disable per helper (defaults on at design time). *Tests + acceptance:* a session gets a title without Peter asking; a summary is written and recorded; a helper's output never appears as a main-agent message; disabling a helper stops it. *Must NOT break:* one global model-agnostic prompt (helper instructions are narrow task prompts, never per-model variants); the frozen-prompt rule (helpers never rewrite Tier 1); terse by default (helper work is bookkeeping, not chat noise).
- **Handoff notes.** Read first: follow-up §6.2 D2. Related: C9 (compaction — the compaction helper is the agent form of it); D11 (auto-compact controls). Gaps: the follow-up names the three helpers only by role — the builder defines each helper's trigger and instruction shape at design time, in Peter's words.
- **Status:** deferred — Phase 2.

### DF-2.73 — External-tool server pool (MCP) + management CLI (REA follow-up D3)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D3).
- **What it does.** Plain: attach external tool servers over local transports, managed as a pool rather than ad-hoc, with a command to list, show, add, remove, log in to, and log out of them. Technical: a managed pool of external tool servers (local transports); the pool owns connection lifecycle and presents the servers' tools to the runner; a management CLI (`list` / `get` / `add` / `remove` / `login` / `logout`) operates on the pool. Phase 1 has the MCP *client* only; this entry is the pool + management around it.
- **Why deferred:** Phase 2 — needs the Phase 1 MCP client and the config layer settled.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` external tools (pool) + CLI. *Build order:* (1) pool with local transports; (2) management CLI; (3) login/logout for servers that need it. *Dependencies/crates:* the MCP client stack from Phase 1; no new dependency named here. *Config surface:* pool entries (server name, transport, command/args); credentials via vault/env only, never in files. *Tests + acceptance:* adding a server makes its tools available to the runner; removing one takes them away; a dead server fails loudly and does not hang the session; no credential material ever lands in a file or log. *Must NOT break:* the permission policy (an external tool is gated exactly like a built-in one); the driver contract; the allowlist (Phase 1 MCP client is allowlisted — the pool never widens it silently).
- **Handoff notes.** Read first: follow-up §6.2 D3. Related: DF-2.44 (MCP server OAuth — the auth half for servers that need it); DF-2.62 (external tool-server resources and events as tools — the tool-surface half); DF-5.06 (DefterCode as an MCP server — the opposite direction, not this entry). Gaps: the follow-up does not enumerate the local transports — the builder derives them from the Phase 1 client at design time.
- **Status:** deferred — Phase 2.

### DF-2.74 — Skill discovery, read-only (REA follow-up D4)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D4).
- **What it does.** Plain: DefterCode finds skills — Markdown files — in the directories Peter configures, and reads them; it does not write skills yet. Technical: a discovery pass over configured skill directories, loading skill files (Markdown) into the skill index for the session; read-only in this phase (no writing, no editing, no creating skills).
- **Why deferred:** Phase 2 — the skills system itself is Phase 2 work; discovery is the read half of it.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` skills (discovery + index). *Build order:* (1) configured directories; (2) discovery + index; (3) read-only enforcement (a write attempt is refused). *Dependencies/crates:* none new. *Config surface:* skill directories. *Tests + acceptance:* a skill file in a configured directory is found and usable in the session; a skill outside the directories is not; attempting to write a skill is refused. *Must NOT break:* the seed (Seed v1 is approved — discovery never silently changes it); the clean-room rule (DefterCode writes its own original skill files when Peter has a real need; nothing is imported as content).
- **Handoff notes.** Read first: follow-up §6.2 D4. Related: DF-2.41 (frozen skills snapshot — a reproducibility layer on top of skills loading, not discovery); DF-3.31 (design skills as original content). Gaps: the follow-up does not specify the discovery order when two directories hold the same skill name — the builder defines precedence at design time.
- **Status:** deferred — Phase 2.

### DF-2.75 — Plugin hooks with non-blocking loading + session-only plugins (REA follow-up D5)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D5).
- **What it does.** Plain: plugins subscribe to lifecycle hooks (events in the agent loop) and load without ever blocking the session; a plugin can also be loaded for one session only — from a directory, a zip, or a URL — and is gone in the next session. Technical: a hook subscription point in the loop lifecycle; plugin loading is asynchronous and never blocks first output; a session-only load takes a directory, zip, or URL and scopes the plugin to that session's lifetime.
- **Why deferred:** Phase 2 — hooks were already Phase 2; the session-only load is new in this entry.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` plugins + loop lifecycle. *Build order:* (1) hook subscriptions; (2) non-blocking loading; (3) session-only load (directory, then zip, then URL). *Dependencies/crates:* none new named here (zip handling from the existing stack if present, else at design time). *Config surface:* plugin locations; session-only load is a per-session flag. *Tests + acceptance:* a slow plugin never delays the first output; a session-only plugin is active in its session and absent in the next; a hook fires on its lifecycle event. *Must NOT break:* the permission policy (a plugin that can modify session behaviour needs approval before it loads — plan §8.4 G-13); the driver contract; no network fetch at load time unless Peter asked (a URL load is explicit).
- **Handoff notes.** Read first: follow-up §6.2 D5. Related: DF-2.08 (hooks — the hooks half of this entry, already Phase 2); DF-5.05 (plugin marketplace / extension registry — the registry half); plan §8.4 G-13/G-15 (plugin approval; hook error/time-box rules). Gaps: the follow-up does not specify the plugin format — the builder defines it at design time, from DefterCode's own behaviour spec, never copied.
- **Status:** deferred — Phase 2.

### DF-2.76 — Todo lists for multi-step tasks (REA follow-up D6)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D6).
- **What it does.** Plain: for multi-step work the agent keeps a visible todo list — what is planned, what is done, what is next — so Peter can see progress without asking. Technical: a todo list owned by the session, updated by the agent as steps complete; shown on demand in the TUI and in the driver stream; a single-step task needs no list.
- **Why deferred:** Phase 2 — a loop-UX addition on top of the Phase 1 loop.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` runner (todo state) + TUI/driver display. *Build order:* (1) todo state per session; (2) agent updates as steps complete; (3) display (TUI on demand, driver stream). *Dependencies/crates:* none new. *Config surface:* none. *Tests + acceptance:* a three-step task shows three items with states changing as work proceeds; a single-step task shows no list; the list survives a session resume. *Must NOT break:* terse by default (the list is on-demand, not chat noise); the driver contract (todo updates are events in the stream, not new verbs in Phase 1).
- **Handoff notes.** Read first: follow-up §6.2 D6. Gaps: the follow-up does not specify the list's exact shape — the builder defines it at design time.
- **Status:** deferred — Phase 2.

### DF-2.77 — Ask-Peter tool + mid-turn messages (REA follow-up D7)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D7).
- **What it does.** Plain: when the agent cannot decide safely on its own it asks Peter a question mid-run; the agent can also message Peter mid-turn without ending the turn; after each turn DefterCode may offer at most one predicted next prompt, never sent automatically. Technical: an ask tool the model can call when a decision needs Peter; a mid-turn message channel that does not end the turn; a next-prompt suggestion (at most one per turn) presented, never auto-sent.
- **Why deferred:** Phase 2 — needs the Phase 1 loop and the permission/approval surfaces settled.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` tools (ask) + runner (mid-turn messages, suggestions) + driver/TUI display. *Build order:* (1) ask tool; (2) mid-turn messages; (3) one next-prompt suggestion per turn. *Dependencies/crates:* none new. *Config surface:* none (the suggestion is never auto-sent, by rule, not by config). *Tests + acceptance:* an ask pauses the run and presents Peter's question; his answer resumes the same turn; a mid-turn message does not end the turn; at most one suggestion appears per turn and nothing is ever auto-sent. *Must NOT break:* the permission policy (an ask is a pause that asks, not a refusal — repo `AGENTS.md` §4); the driver contract; terse by default.
- **Handoff notes.** Read first: follow-up §6.2 D7. Related: DF-2.35 (delegated-task approvals surface inside the parent conversation — the approvals surface; this entry is the ask tool and the mid-turn channel). Gaps: the follow-up does not specify the ask tool's question format — the builder defines it at design time.
- **Status:** deferred — Phase 2.

### DF-2.78 — Instruction deltas (REA follow-up D8)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D8).
- **What it does.** Plain: before each attempt that reaches the model, DefterCode records exactly what instructions changed since the last attempt — a reproducible delta, so any run can be replayed from its record. Technical: a per-attempt instruction delta, recorded in the session record before the model call, capturing the reproducible difference from the previous attempt's instructions.
- **Why deferred:** Phase 2 — a reproducibility record on top of the Phase 1 loop.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` runner (pre-call) + session record. *Build order:* (1) delta capture before each model-reaching attempt; (2) storage in the session record; (3) replay-from-record. *Dependencies/crates:* none new. *Config surface:* none. *Tests + acceptance:* two attempts with different instructions have different recorded deltas; replaying from the record reproduces the instructions; a delta never contains a secret value. *Must NOT break:* the frozen-prompt rule (deltas record what changed; they never rewrite Tier 1); no secret value ever reaches the record, a file, or a log.
- **Handoff notes.** Read first: follow-up §6.2 D8. Related: DF-2.18 (prompt measurement — measuring the prompt; this entry records its changes). Gaps: the follow-up does not specify the delta format — the builder defines it at design time.
- **Status:** deferred — Phase 2.

### DF-2.79 — PR-linked resume and handoff resume (REA follow-up D10)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D10).
- **What it does.** Plain: resume the session linked to a pull request by its number or URL, and resume a session handed off from elsewhere by its handoff id. Technical: a resume-by-PR lookup (number or URL → the linked session) and a resume-by-handoff-id path; both restore the session exactly as a normal resume does.
- **Why deferred:** Phase 2 — builds on the Phase 1 resume (C11) and the session store.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` sessions (resume lookups) + CLI. *Build order:* (1) resume by handoff id; (2) resume by PR number/URL. *Dependencies/crates:* none new. *Config surface:* none. *Tests + acceptance:* resuming by PR number restores the linked session; resuming by URL does the same; resuming by handoff id restores the handed-off session; an unknown PR or handoff id fails naming it. *Must NOT break:* resume semantics (a linked resume is a resume, not a new session); the permission policy.
- **Handoff notes.** Read first: follow-up §6.2 D10. Related: DF-2.64 (teleport sessions — the handoff-resume half); DF-3.12 (PR Watch — polling CI on a PR, a different feature). Gaps: the follow-up does not specify how a session gets linked to a PR in the first place — the builder defines the linking step at design time.
- **Status:** deferred — Phase 2.

### DF-2.80 — Auto-compact controls, prompt snapshot, cache-friendly split (REA follow-up D11)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D11).
- **What it does.** Plain: auto-compact runs automatically or when the context passes a token threshold; the session prompt is recorded once and reused verbatim until compaction (byte-identical on resume); per-machine sections can move into the first user message so the prompt stays cacheable across machines. Technical: an auto-compact mode (automatic or threshold-triggered); a prompt snapshot taken once per session and reused verbatim until compaction; a cache-friendly split that relocates per-machine sections into the first user message.
- **Why deferred:** Phase 2 — the controls on top of the C9 compaction trigger.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` runner (compaction controls) + prompt builder (snapshot + split). *Build order:* (1) prompt snapshot (record once, reuse verbatim); (2) auto-compact modes; (3) cache-friendly split. *Dependencies/crates:* none new. *Config surface:* auto-compact mode + token threshold (defaults at design time). *Tests + acceptance:* resuming without compaction reuses the prompt byte-identically; auto-compact fires at the threshold and not before; the split keeps the prompt cacheable across machines. *Must NOT break:* the frozen-prompt rule (the snapshot is the frozen Tier 1 prompt, recorded, never rewritten); the one-global-prompt decision (the split moves sections, never creates per-model variants).
- **Handoff notes.** Read first: follow-up §6.2 D11. Related: C9 (context estimation + overflow-triggered compaction — the trigger this entry controls); DF-6.12 (prompt-cache parity — rejected as a budget line; this entry is not that). Gaps: the follow-up does not specify the threshold default — the builder sets it from the first benchmark's measurement, not from a guess.
- **Status:** deferred — Phase 2.

### DF-2.81 — Import configuration, purge project data, respawn (REA follow-up D12)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D12).
- **What it does.** Plain: import config from another coding agent (mapping the settings DefterCode knows, reporting the ones it does not); delete one project's local data after listing exactly what will be deleted; restart background sessions on the current version. Technical: a config importer with a known-settings map and an unmapped-settings report; a purge command that lists its targets before deleting; a respawn command restarting background sessions on the running version.
- **Why deferred:** Phase 2 — needs the Phase 1 config layer and background sessions (C10) settled.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter` CLI (import / purge / respawn) + config loader + sessions. *Build order:* (1) config import with unmapped report; (2) purge with pre-listing; (3) respawn. *Dependencies/crates:* none new. *Config surface:* the importer map (data, versioned). *Tests + acceptance:* importing maps known settings and reports unmapped ones by name; purge lists its targets and deletes only them; respawn restarts background sessions on the current version without losing their conversations. *Must NOT break:* the permission policy (purge deletes only after listing, and only the named project's data); the clean-room rule (the importer maps settings, never copies prompt/skill text); no secret value ever lands in an import report.
- **Handoff notes.** Read first: follow-up §6.2 D12. Related: C10 (background sessions — what respawn restarts); DF-2.53 (session export/import — sessions, not config). Gaps: the follow-up does not name the other agents whose config is imported — the builder defines the supported sources at design time, from Peter's actual use.
- **Status:** deferred — Phase 2.

### DF-2.82 — Daemon + session browser (local-only, optional) (REA follow-up D13)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D13).
- **What it does.** Plain: an optional local daemon owns sessions, with a command to browse them and attach a remote TUI over `ws://` / `wss://` / `unix://` with a bearer token from an environment variable. Technical: a shared local app-server daemon (optional, local-only, never on by default, never a dependency of the Phase 1 core loop); a session-browsing command; remote TUI attach over websocket/unix transports with env-var bearer-token auth.
- **Why deferred:** Phase 2 — the optional substrate, after the core proves out. Peter decided 3 Dec 2026 ~20:56 WAT that the daemon is optional local-only — never mandatory, never remote, never on by default.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* a second thin binary (the daemon) + `defter-core` sessions. *Build order:* (1) local daemon owning sessions; (2) session browser command; (3) remote TUI attach (unix first, then websocket). *Dependencies/crates:* a websocket crate (chosen at design time); the Phase 1 stack otherwise. *Config surface:* daemon on/off (default off); bearer token via env var only, never in a file. *Tests + acceptance:* the core loop works with no daemon running; starting the daemon lists the same sessions; attach over a unix socket works with the env-var token and fails without it; nothing listens on a network port unless Peter asked. *Must NOT break:* one binary, one job (the daemon is a separate binary or feature-gated build, never silently compiled into the core — plan §8.3 B6); the permission policy; no credential material in files, logs, or chat.
- **Handoff notes.** Read first: follow-up §6.2 D13 and §6.4 (the daemon tension, decided by Peter 3 Dec ~20:56 WAT). Related: DF-2.40 (daemon lifecycle management — start/restart/stop/update, remote-control enable/disable); DF-2.47 (daemon foreground mode); D14 (standalone exec-server — the remote-execution substrate); R-11 (the mandatory daemon is rejected — this entry is the allowed form only). Gaps: the follow-up does not specify the daemon's session-ownership protocol — the builder defines it at design time.
- **Status:** deferred — Phase 2.

### DF-2.83 — Standalone exec-server (REA follow-up D14)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D14).
- **What it does.** Plain: a standalone WebSocket service that executes turns for callers, with a concurrency limit and an option to isolate each run in its own PID namespace. Technical: a WebSocket exec-server (separate from the daemon), capability-token or signed-JWT auth, a configurable concurrency limit, and an optional PID-namespace isolation mode; the remote-execution substrate gateways attach to.
- **Why deferred:** Phase 2 — the remote-execution substrate, after the core proves out; local-only in this phase.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* a separate service binary embedding `defter-core`. *Build order:* (1) WebSocket turn execution; (2) capability-token / signed-JWT auth; (3) concurrency limit; (4) PID-namespace isolation option. *Dependencies/crates:* a websocket crate (chosen at design time); the Phase 1 stack otherwise. *Config surface:* listen address (localhost by default), concurrency limit, auth token source (env var only). *Tests + acceptance:* a turn executes over the socket and returns its result; an unauthenticated caller is refused; the concurrency limit is respected; with PID isolation, a run cannot see the host's other processes. *Must NOT break:* the permission policy (the server enforces it per call, never trusts the caller); no credential material in files, logs, or chat; the core loop never depends on the server.
- **Handoff notes.** Read first: follow-up §6.2 D14. Related: DF-2.49 (upstream-proxy routing for the exec-server); DF-2.50 (parent-bound exec-server lifecycle — the server dies with its parent); D13 (daemon + session browser); DF-6.23 (exec-server remote registration — rejected; this entry is local-only). Gaps: the follow-up does not specify the turn protocol over the socket — the builder derives it from the typed protocol (E4) at design time.
- **Status:** deferred — Phase 2.

### DF-2.84 — Remote-control pairing (REA follow-up D15)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D15).
- **What it does.** Plain: start and stop the daemon with remote control enabled, pairing a remote client with a short-lived manual pairing code Peter reads and types. Technical: daemon start/stop with a remote-control flag; pairing issues a short-lived manual code; the code expires after use or after a short window.
- **Why deferred:** Phase 2 — pairs with the optional local-only daemon (D13); no daemon, no pairing.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* daemon (D13) + CLI. *Build order:* (1) remote-control start/stop; (2) short-lived pairing code issue/verify. *Dependencies/crates:* none new. *Config surface:* remote control on/off (default off); code lifetime (default at design time). *Tests + acceptance:* a pairing code works once and then expires; an expired code is refused; remote control stays off unless Peter enables it. *Must NOT break:* the permission policy; no credential material in files, logs, or chat; the daemon stays local-only (pairing never opens a remote relay — see DF-6.15, rejected).
- **Handoff notes.** Read first: follow-up §6.2 D15. Related: DF-2.40 (daemon lifecycle management — remote-control enable/disable); DF-3.34 (companion quick window + device-pairing flow — the desktop pairing surface, a different feature); R-11 (mandatory daemon + password/pairing/port management — rejected; this entry is the optional, manual-code form only). Gaps: the follow-up does not specify the code's length or lifetime — the builder sets both at design time.
- **Status:** deferred — Phase 2.

### DF-2.85 — Feature-flag management CLI (REA follow-up D17)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D17).
- **What it does.** Plain: list feature flags with their stage and effective state, and enable or disable a flag, writing the change to config. Technical: a `flags` CLI (`list` showing stage + effective state; `enable` / `disable` writing config). The flags themselves are Phase 1; this entry is the management surface.
- **Why deferred:** Phase 2 — the flags exist in Phase 1; the CLI that manages them is a Phase 2 addition.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter` CLI + config + flag registry. *Build order:* (1) `list` (stage + effective state); (2) `enable` / `disable` writing config. *Dependencies/crates:* none new. *Config surface:* the flags themselves. *Tests + acceptance:* `list` shows every flag with its stage and effective state; enabling then listing shows the change; a change persists across restarts; an unknown flag name fails naming it. *Must NOT break:* the feature-flag discipline (follow-up §7 gate 16 — new risky behaviour ships behind a flag, default on in local/dev, off in releases); the frozen contracts.
- **Handoff notes.** Read first: follow-up §6.2 D17 and §7 gate 16 (feature-flag discipline). Gaps: the follow-up does not specify flag stages — the builder defines them at design time.
- **Status:** deferred — Phase 2.

### DF-2.86 — Debug introspection commands (REA follow-up D18)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D18).
- **What it does.** Plain: two read-only debug commands — the raw model catalog as JSON, and the exact prompt input the model sees, as JSON. Technical: a model-catalog dump (raw, as JSON) and a prompt-input dump (the model-visible input for a session, as JSON); both read-only, neither starts a session or sends a prompt.
- **Why deferred:** Phase 2 — diagnostics for the Phase 2 loop, on top of the Phase 1 model table and prompt builder.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter` CLI (debug commands) + model table + prompt builder. *Build order:* (1) raw model catalog as JSON; (2) model-visible prompt input as JSON. *Dependencies/crates:* none new. *Config surface:* none (read-only). *Tests + acceptance:* the catalog dump matches the model table; the prompt-input dump matches what the runner would send; neither command starts a session or sends a prompt; neither prints a secret value. *Must NOT break:* never starts a session or sends a prompt; never prints a secret value; the frozen-prompt rule (a dump reads the prompt, never rewrites it).
- **Handoff notes.** Read first: follow-up §6.2 D18. Related: DF-2.45 (debug depth — the bundled model catalog half is already there; this entry adds the prompt-input dump as a command); DF-2.52 (debug introspection listings — agents, config sources, heap snapshot, global paths; adjacent, not the same commands). Gaps: the follow-up does not specify the catalog's fields — the builder derives them from the model table at design time.
- **Status:** deferred — Phase 2.

### DF-2.87 — Live web-search tool flag (REA follow-up D19)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D19).
- **What it does.** Plain: an opt-in flag that gives the model a live web-search tool. Technical: a search tool registered with the runner only when the flag is set; off by default; when on, the model may call it like any other tool, gated by the permission policy.
- **Why deferred:** Phase 2 — an opt-in capability on top of the Phase 1 tool registry.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` tools (search tool, flag-gated) + CLI flag. *Build order:* (1) search tool behind the flag; (2) permission gating like any tool. *Dependencies/crates:* the search provider's client (chosen at design time; user-configured only). *Config surface:* the flag (off by default); the search provider (Peter configures it). *Tests + acceptance:* with the flag off the model has no search tool; with it on the tool works and its calls are logged; the tool never runs without Peter's configuration. *Must NOT break:* the permission policy; no baked endpoints (the search provider is configuration, never baked in); no telemetry.
- **Handoff notes.** Read first: follow-up §6.2 D19. Related: E9 (web fetch and search, user-configured only — the Phase 3 tools; this entry is the Phase 2 flag). Gaps: the follow-up does not name a search provider — Peter configures one when the entry lands.
- **Status:** deferred — Phase 2.

### DF-2.88 — Legacy session migration with dry-run default (REA follow-up D20)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D20).
- **What it does.** Plain: when the session store format ever changes, migrate old sessions — inspect first (dry run is the default), and only publish the migration with an explicit `--apply`, targeting one thread at a time, with a throughput cap. Technical: a migration command that reports what it would change (dry run, default), publishes only on explicit `--apply`, supports per-thread targeting, and caps throughput; the pattern (report before mutating, explicit publish flag) is the import.
- **Why deferred:** Phase 2 — applies when the session store format ever changes; there is no migration to run until then.
- **When scheduled:** Phase 2 (on the first store-format change).
- **Implementation details.** *Where it fits:* `defter` CLI (migration command) + session store. *Build order:* (1) dry-run inspect; (2) `--apply` publish; (3) per-thread targeting; (4) throughput cap. *Dependencies/crates:* none new. *Config surface:* throughput cap (default at design time). *Tests + acceptance:* a dry run changes nothing and reports exactly what would change; `--apply` migrates and the migrated session resumes; per-thread targeting migrates only that thread; the cap is respected. *Must NOT break:* session-store durability (a failed migration leaves the original intact); the permission policy; a migration never silently rewrites history.
- **Handoff notes.** Read first: follow-up §6.2 D20 and §7 gate 15 (session-store migration discipline — already sent to slice 1.8 per plan §8.4 G-14; the gate is covered, the feature is not). Related: DF-2.53 (session export/import — a different operation). Gaps: the follow-up does not specify the migration format — there is none until the first store-format change, by design.
- **Status:** deferred — Phase 2.

### DF-2.89 — Per-window IPC channel registry (desktop preparation) (REA follow-up D21)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D21).
- **What it does.** Plain: every window in the future desktop app owns a registry of its message channels; every send is paired to a handler or logged as unpaired. Technical: a per-window channel registry (window → channels); a send without a handler is logged as an unpaired warning; the shape, not any channel, is the import — DefterCode defines its own channels when the desktop lands.
- **Why deferred:** Phase 2 — preparation for the Phase 3 desktop; the shape is fixed now so the desktop does not invent it later.
- **When scheduled:** Phase 2 (preparation); enforced in Phase 3 (follow-up §7 gate 11).
- **Implementation details.** *Where it fits:* desktop shell design (DF-3.04) — the registry is specified here, built with the shell. *Build order:* (1) registry shape per window; (2) send/handler pairing + unpaired logging; (3) gate asserting every channel has an owner window (Phase 3). *Dependencies/crates:* none new (design-only in this phase). *Config surface:* none. *Tests + acceptance:* (Phase 3) every channel has an owner window; every send has a handler or a logged unpaired warning. *Must NOT break:* nothing yet (design-only in Phase 2).
- **Handoff notes.** Read first: follow-up §6.2 D21 and §7 gate 11 (IPC-registry gate). Related: plan §8.3 B9 (IPC discipline rule — the gate form of this entry). Gaps: no channel names or payloads are specified here — DefterCode defines its own when the desktop lands; the follow-up's channel counts are reference measurements, not DefterCode's design.
- **Status:** deferred — Phase 2.

### DF-2.90 — Named single-purpose workers (REA follow-up D22)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.2 (D22).
- **What it does.** Plain: heavy work runs in named workers — one worker per job — never in the agent loop; a worker crash restarts that worker, not the session. Technical: named worker processes/tasks (one per job: indexing, search, highlighting, terminal I/O, and the like); the agent loop never does heavy work directly; a worker crash is contained and the worker restarts without ending the session.
- **Why deferred:** Phase 2 — the worker pattern, after the Phase 1 loop proves out.
- **When scheduled:** Phase 2.
- **Implementation details.** *Where it fits:* `defter-core` runner + worker registry. *Build order:* (1) worker registry (name → job); (2) heavy work routed out of the loop; (3) crash containment + restart. *Dependencies/crates:* none new (Tokio tasks from the Phase 1 stack). *Config surface:* none new. *Tests + acceptance:* killing a worker restarts it without ending the session; no heavy work runs in the agent loop (asserted by the worker-isolation gate, follow-up §7 gate 12); a worker crash is logged with its name. *Must NOT break:* the session (a worker crash never ends it); the permission policy (a worker's tools are gated like the loop's).
- **Handoff notes.** Read first: follow-up §6.2 D22 and §7 gate 12 (worker-isolation gate). Related: DF-2.69 (stall sampler), DF-2.70 (background file index), DF-3.36 (syntax-highlight worker), DF-3.37 (preview-refusal worker) — specific workers; this entry is the general pattern they all follow. Gaps: the follow-up does not enumerate DefterCode's worker set — the builder derives it from the jobs that exist when the entry lands.
- **Status:** deferred — Phase 2.

### DF-2.91 — Blocking + narrowing hooks (updates audit UP-P2-hooks-blocking)
- **Source:** Updates audit §4.1. Extract `UP-P2-hooks-blocking`. Items:
  CX-07, K8, PI-18, AG-5.
- **What it does.** Plain: a check that runs before a tool call can stop
  the call, and a hook may only make a call safer — never more permitted.
  Technical: a failed pre-tool check blocks the tool; a hook may rewrite
  the call's input to a safer form or deny it, and a hook answering
  *allow* must never grant more than the permission policy already allows
  for that call; a hook that errors answers nothing and the call waits for
  Peter; hook output may be replaced or redacted before the model sees it.
- **Why deferred:** Phase 2 — builds on the Phase 1 permission policy and
  hook surface; the narrowing-only rule is the guardrail every later
  Phase 2 theme touches.
- **When scheduled:** Phase 2, first in the Phase 2 order (hooks first).
- **Implementation details.** *Where it fits:* hook runtime + permission
  evaluation. *Build order:* (1) fail-closed hook-error semantics; (2)
  narrow-only enforcement (rewrite-to-safer or deny); (3) output
  replace/redact. *Dependencies/crates:* none named in the audit — do not
  pick one here. *Config surface:* hook definitions; the narrowing rule
  itself is not configurable. *Tests + acceptance:* a hook answering allow
  on a call the policy denies still denies; a hook that errors leaves the
  call waiting for Peter, never auto-allowed; redacted output never reaches
  the model. *Must NOT break:* the permission policy (deny is terminal);
  fail-closed rule; the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.1 and the per-track §5s for
  CX-07, K8, PI-18, AG-5. Related gate: audit §8 G-15 (hook errors answer
  nothing; hook output bounded; hook runtime time-boxed).
- **Status:** deferred — Phase 2.

### DF-2.92 — Hook events (updates audit UP-P2-hooks-events)
- **Source:** Updates audit §4.1. Extract `UP-P2-hooks-events`. Items:
  N-10, K14, K15, AG-17, PI-17.
- **What it does.** Plain: new moments in a session that a hook can
  observe or vet, so Peter's rules fire at the right point instead of
  after the fact. Technical: new hook events — vet a skill's inline shell
  commands before the skill loads; notify on interruption with the
  interrupting party named; a last-instruction-before-return event on
  subagent completion; block-or-pass on the submitted prompt; hooks
  receive the current user message and a continuation flag so
  "run the tests before finishing" hooks do not loop.
- **Why deferred:** Phase 2 — new event surface on the Phase 1 hook
  runtime.
- **When scheduled:** Phase 2, with the hooks theme.
- **Implementation details.** *Where it fits:* hook runtime + skill
  loader + subagent lifecycle. *Build order:* (1) interrupt + prompt
  events; (2) skill-shell vetting; (3) subagent-completion event with
  continuation flag. *Dependencies/crates:* none named in the audit.
  *Config surface:* hook matchers for the new events. *Tests +
  acceptance:* each event fires with the named payload; a
  block-or-pass prompt hook can stop the prompt; the continuation flag
  prevents a finish-hook loop. *Must NOT break:* the permission policy;
  subagent lifecycle; the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.1 and the per-track §5s for
  N-10, K14, K15, AG-17, PI-17. The subagent-completion event touches
  UP-P2-subagent-lifecycle — build the two together or in that order.
- **Status:** deferred — Phase 2.

### DF-2.93 — Hook bounds (updates audit UP-P2-hooks-bounds)
- **Source:** Updates audit §4.1. Extract `UP-P2-hooks-bounds`. Items:
  N-19, K6, PI-18.
- **What it does.** Plain: hooks cannot flood the session or run forever
  — their output and runtime are capped, and the cap is visible.
  Technical: hook outputs are bounded (head-plus-tail preview with an
  omission marker, full text to managed storage); hook runtime is
  time-boxed; a hook that exceeds either is cut off and reported.
- **Why deferred:** Phase 2 — bounds on the Phase 1 hook runtime.
- **When scheduled:** Phase 2, with the hooks theme.
- **Implementation details.** *Where it fits:* hook runtime.
  *Build order:* (1) output bounding + omission marker; (2) runtime
  time-box. *Dependencies/crates:* none named in the audit. *Config
  surface:* the bound values (defaults set here, not guessed at build
  time). *Tests + acceptance:* an over-long hook output is previewed
  with the marker and the full text is in managed storage; an over-time
  hook is cut off and reported. *Must NOT break:* the fail-closed rule
  (audit §8 G-12: a failed retention fails the execution, never publishes
  a lossy success — extended to hook output); the permission policy.
- **Handoff notes.** Read first: audit §4.1 and the per-track §5s for
  N-19, K6, PI-18. Related gate: audit §8 G-15.
- **Status:** deferred — Phase 2.

### DF-2.94 — Compaction behaviour (updates audit UP-P2-compaction-behaviour)
- **Source:** Updates audit §4.2. Extract `UP-P2-compaction-behaviour`.
  Items: N-24, PI-9, AG-9, AG-18, ACP-32, K9.
- **What it does.** Plain: the session shrinks itself as it grows, and
  Peter can always see what was kept, what was dropped, and steer it once
  per run. Technical: idle compaction in the background (toggleable, never
  while typing); per-model compaction budgets and output limits; named
  auto-compact thresholds shown live; compaction emits an event naming
  what was summarized away and pins standing instructions across it; a
  thinking-only turn recovers instead of ending silently; one compaction
  steerable per run (guided compaction with an instruction, plus
  pre/post-compaction hooks).
- **Why deferred:** Phase 2 — builds on the Phase 1 compaction ladder
  (P1-24) and the frozen prompt.
- **When scheduled:** Phase 2, second in the Phase 2 order.
- **Implementation details.** *Where it fits:* session store +
  compaction + prompt builder. *Build order:* (1) per-model budgets and
  named thresholds; (2) drop-reporting event + standing-instruction
  pinning; (3) idle compaction; (4) guided compaction. *Dependencies/
  crates:* none named in the audit. *Config surface:* idle-compaction
  toggle; per-model budgets (from the model table); named thresholds.
  *Tests + acceptance:* standing instructions survive compaction or the
  client is told they are gone; the drop event names what was summarized
  away; idle compaction never runs while typing; a thinking-only turn
  recovers. *Must NOT break:* the frozen prompt (one global
  model-agnostic prompt); the session store; the compaction ladder.
- **Handoff notes.** Read first: audit §4.2 and the per-track §5s for
  N-24, PI-9, AG-9, AG-18, ACP-32, K9. Already done: P1-24 (compaction
  ladder + per-model threshold, Phase 1).
- **Status:** deferred — Phase 2.

### DF-2.95 — Prompt/cache economics (updates audit UP-P2-prompt-cache-economics)
- **Source:** Updates audit §4.2. Extract `UP-P2-prompt-cache-economics`.
  Items: N-11, N-12, N-13, F9, PI-21.
- **What it does.** Plain: the prompt sent to the model is arranged so
  the provider reuses its cached prefix instead of re-charging for it,
  and only what changed is re-sent. Technical: cache-friendly prompt
  placement per provider API shape; cache TTLs per provider/model plus
  warming from TTL; keyed instruction entries (small updates without
  busting the cache); one discovery entry point with capped tool
  descriptions; incremental send (only new messages) with full-request
  fallback when earlier context changes; tool-definition slimming.
- **Why deferred:** Phase 2 — builds on the Phase 1 cache-prefix
  preservation discipline (P1-26) and the frozen prompt.
- **When scheduled:** Phase 2, with the compaction/context theme.
- **Implementation details.** *Where it fits:* prompt builder + provider
  adapter. *Build order:* (1) cache-friendly placement; (2) keyed
  instruction entries; (3) TTLs + warming; (4) incremental send.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  TTLs per provider/model; warming toggle. *Tests + acceptance:* a small
  instruction update does not bust the cache; incremental send falls back
  to a full request when earlier context changes; the cache-break counter
  in diagnostics counts any break. *Must NOT break:* the frozen prompt;
  the cache-prefix discipline (P1-26); the provider adapter contract.
- **Handoff notes.** Read first: audit §4.2 and the per-track §5s for
  N-11, N-12, N-13, F9, PI-21. Already done: P1-26 (cache-prefix
  preservation, Phase 1). Hermes H-05 (prompt slimming) is NOT in this
  bundle's source list — see the H-04/H-05 verification note at the top
  of this file; it lands as a Phase 1.5 item with the prompt gate.
- **Status:** deferred — Phase 2.

### DF-2.96 — MCP reliability (updates audit UP-P2-mcp-reliability)
- **Source:** Updates audit §4.3. Extract `UP-P2-mcp-reliability`. Items:
  N-14, N-18, G6, F19.
- **What it does.** Plain: a misbehaving or slow tool server can never
  hang the session, leak credentials, or block startup — it fails loudly
  and the rest keeps working. Technical: every MCP tool call gets a
  timeout, a malformed-reply path (error, not hang), reconnection after a
  cut stream, and output bounding; credential files are re-read per
  request; oversized results spill to managed storage; one bad server
  entry is skipped and the others load; SSRF-shaped URLs are rejected;
  linked-file refusal; per-repo login separation; minimal environment
  inheritance; a flooding server can never block interrupt.
- **Why deferred:** Phase 2 — hardening on the Phase 1 MCP client.
- **When scheduled:** Phase 2, third in the Phase 2 order.
- **Implementation details.** *Where it fits:* MCP client. *Build
  order:* (1) timeout + malformed-reply path + reconnection; (2) output
  bounding + oversized-result spill; (3) credential freshness +
  SSRF/linked-file guards; (4) never-block-startup. *Dependencies/
  crates:* none named in the audit. *Config surface:* timeouts; the
  oversized-result spill threshold. *Tests + acceptance:* a malformed
  reply errors, never hangs; a cut stream reconnects; one bad server
  entry is skipped with the others loading; a flooding server cannot
  block interrupt; startup never blocks on MCP. *Must NOT break:* the
  credential rules (credential-shaped values memory-only, placeholders
  in storage); the permission policy; the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.3 and the per-track §5s for
  N-14, N-18, G6, F19.
- **Status:** deferred — Phase 2.

### DF-2.97 — MCP surface (updates audit UP-P2-mcp-surface)
- **Source:** Updates audit §4.3. Extract `UP-P2-mcp-surface`. Items:
  N-11, K18, F8, PI-14, ACP-21, ACP-16.
- **What it does.** Plain: tool servers attach, load lazily, and share
  cleanly — Peter adds one by URL, tools appear when first used, and
  sessions in one profile share each server instead of starting one each.
  Technical: remote MCP servers attachable by URL from the CLI; tool
  definitions load on first call, not at session start; sessions in one
  profile share each stdio server with idle shutdown and per-server
  opt-out; `server.json` import with unmapped fields reported, never
  silently dropped; credential identity by name + URL, project overrides,
  OAuth options; tighter approvals + custom CA support.
- **Why deferred:** Phase 2 — surface growth on the Phase 1 MCP client.
- **When scheduled:** Phase 2, with the MCP theme.
- **Implementation details.** *Where it fits:* MCP client + CLI.
  *Build order:* (1) on-demand tool loading; (2) shared pool with idle
  shutdown; (3) remote registration by URL; (4) `server.json` import.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  per-server idle shutdown + opt-out; project overrides. *Tests +
  acceptance:* tools load on first call; idle servers shut down; an
  import reports unmapped fields. *Must NOT break:* the permission policy
  (server tools are permission-gated like built-in tools); the credential
  rules; the trust gate (a new server source is a new trust boundary).
- **Handoff notes.** Read first: audit §4.3 and the per-track §5s for
  N-11, K18, F8, PI-14, ACP-21, ACP-16. Already done: P1-25 (skills
  served by MCP servers, Phase 1) — server skills need approval before
  first use in a session.
- **Status:** deferred — Phase 2.

### DF-2.98 — Subagent lifecycle (updates audit UP-P2-subagent-lifecycle)
- **Source:** Updates audit §4.4. Extract `UP-P2-subagent-lifecycle`.
  Items: F7, G9, N-22, K14.
- **What it does.** Plain: Peter's main session hands work to helper
  agents and stays in charge — it ends its turn after delegating, sees
  each helper's status, and can stop one helper without stopping the
  others. Technical: the main agent ends its turn after delegating; the
  subagent's report starts the next turn; per-child status
  (purpose/failed/stopped/waiting); a silence notice; idle-child reuse;
  per-child usage in its own session; agents message each other to
  steer or queue; nesting to a bounded depth (5); selective stop of one
  worker without stopping siblings; turn handover and a silence watchdog.
- **Why deferred:** Phase 2 — builds on the Phase 1 subagent surface.
- **When scheduled:** Phase 2, after review/goals/asking in the audit's
  order.
- **Implementation details.** *Where it fits:* subagent runtime +
  session store + driver event feed. *Build order:* (1) turn handover +
  per-child status + usage; (2) steer/queue messaging; (3) selective
  stop; (4) bounded nesting. *Dependencies/crates:* none named in the
  audit. *Config surface:* the nesting bound (5, not configurable upward
  without a decision); the silence-watchdog interval. *Tests +
  acceptance:* delegating ends the main turn; the report starts the next
  turn; stopping one worker leaves siblings running; nesting past the
  bound is refused. *Must NOT break:* the permission policy (a subagent
  call is permission-gated exactly as a direct call); the driver event
  feed; the session store.
- **Handoff notes.** Read first: audit §4.4 and the per-track §5s for
  F7, G9, N-22, K14. K14 (SubagentStop hook) is shared with
  UP-P2-hooks-events.
- **Status:** deferred — Phase 2.

### DF-2.99 — Teams and coordination (updates audit UP-P2-teams-coordination)
- **Source:** Updates audit §4.4. Extract `UP-P2-teams-coordination`.
  Items: CU-22, AG-23, K25, G10.
- **What it does.** Plain: for bigger jobs, a coordinator plans, helpers
  work in parallel, and Peter watches it all on one board — without
  anything leaving his box. Technical: a coordinator role that plans and
  delegates without writing code; a shared message board with
  roster/posts/status; a task board with re-plan-only-the-failed-item; a
  workflow is parallel subagents + verification + one summary report,
  implemented in Rust.
- **Why deferred:** Phase 2 — multi-agent coordination on the Phase 1
  subagent surface.
- **When scheduled:** Phase 2, with the subagents/teams theme.
- **Implementation details.** *Where it fits:* subagent runtime + TUI.
  *Build order:* (1) coordinator role + task board; (2) shared message
  board; (3) re-plan-only-the-failed-item. *Dependencies/crates:* none
  named in the audit — Rust, not a scripting host. *Config surface:*
  none named in the audit. *Tests + acceptance:* the coordinator
  delegates without writing code; a failed item re-plans alone; the board
  shows roster, posts, and status. *Must NOT break:* the permission
  policy; the local-only rule; the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.4 and the per-track §5s for
  CU-22, AG-23, K25, G10. Cloud/team hosting is NOT imported — rejected
  (UP-R-05 / UP-R-17 in this file; DF-6.01). Shared with
  UP-P2-workflow-orchestration (the workflow shape) — build the two
  together or in that order.
- **Status:** deferred — Phase 2.

### DF-2.100 — Session tree and navigation (updates audit UP-P2-session-tree)
- **Source:** Updates audit §4.5. Extract `UP-P2-session-tree`. Items:
  PI-6, ACP-19, G4.
- **What it does.** Plain: sessions branch like a tree, Peter can jump to
  any earlier point and continue from there, and every abandoned branch
  says what it was asked to do. Technical: sessions stored as a tree;
  navigate to any earlier point and continue; each branch carries a
  summary stating what the abandoned branch was asked to do; the session
  header shows current branch + depth after rewind/fork.
- **Why deferred:** Phase 2 — builds on the Phase 1 session store and
  rewind.
- **When scheduled:** Phase 2, fourth in the Phase 2 order.
- **Implementation details.** *Where it fits:* session store + TUI
  header. *Build order:* (1) tree storage; (2) branch summaries; (3)
  header position display. *Dependencies/crates:* none named in the
  audit. *Config surface:* none named in the audit. *Tests +
  acceptance:* navigating to an earlier point and continuing works;
  every branch carries its summary; the header shows branch + depth
  after rewind/fork. *Must NOT break:* the session store; rewind/fork
  semantics; the migration discipline (dry-run + explicit `--apply`).
- **Handoff notes.** Read first: audit §4.5 and the per-track §5s for
  PI-6, ACP-19, G4. G4 (picker badges) is shared with P1-18 (session
  picker, Phase 1).
- **Status:** deferred — Phase 2.

### DF-2.101 — Session operations (updates audit UP-P2-session-operations)
- **Source:** Updates audit §4.5. Extract `UP-P2-session-operations`.
  Items: PI-7, F12, F22, F23, AG-7, AG-8, K20, ACP-12, ACP-31, ACP-13,
  CU-13, CU-19.
- **What it does.** Plain: finding, resuming, and recovering sessions
  stays fast and honest — listings never scan everything, recovery never
  rewrites the damaged session, and Peter can see what is open and what
  is missing. Technical: listing/resume use cached summaries or an index
  with a CI performance budget; recovery always writes a *new* session,
  never mutates the damaged one, and reports unavailable content; a live
  view of open sessions + subagents + holder PID; main-vs-derived and
  current-directory filters, remembered; side chats as durable parallel
  conversations with main-chat context; lazy checkpoint reads (metadata
  first, payload on demand); missing-folder recovery offering
  Continue/Fork/Cancel; a scriptable conversation-management API;
  reply-phrase search with return to a pending approval; move a chat into
  a worktree; change directory mid-session (setting-gated).
- **Why deferred:** Phase 2 — operations on the Phase 1 session store.
- **When scheduled:** Phase 2, with the sessions theme.
- **Implementation details.** *Where it fits:* session store + CLI +
  TUI. *Build order:* (1) cached summaries/index + performance budget;
  (2) new-session recovery; (3) live view + filters; (4) side chats +
  lazy checkpoint reads. *Dependencies/crates:* none named in the audit.
  *Config surface:* the change-directory gate setting; remembered
  filters. *Tests + acceptance:* listing/resume meet the CI performance
  budget; recovery writes a new session and reports what is unavailable;
  the live view names open sessions, subagents, and holder PID. *Must
  NOT break:* the session store (a damaged session is never mutated);
  the store-failure taxonomy (P1-09); the permission policy.
- **Handoff notes.** Read first: audit §4.5 and the per-track §5s for
  PI-7, F12, F22, F23, AG-7, AG-8, K20, ACP-12, ACP-31, ACP-13, CU-13,
  CU-19. AG-8 (offline store compaction) is shared with
  UP-P2-durability-continued.
- **Status:** deferred — Phase 2.

### DF-2.102 — Durability (continued) (updates audit UP-P2-durability-continued)
- **Source:** Updates audit §4.5. Extract `UP-P2-durability-continued`.
  Items: AG-8, K16, M15.
- **What it does.** Plain: the local store can be tidied without risk,
  and Peter can ask for a short recap of where a session stands.
  Technical: offline store compaction with dry-run, backups, and undo; a
  short structured recap on request (plus an idle variant that stays off
  by default).
- **Why deferred:** Phase 2 — continued durability work on the Phase 1
  store-failure taxonomy (P1-09).
- **When scheduled:** Phase 2, with the sessions theme.
- **Implementation details.** *Where it fits:* session store. *Build
  order:* (1) offline compaction with dry-run/backups/undo; (2) on-demand
  recap. *Dependencies/crates:* none named in the audit. *Config
  surface:* the idle-recap toggle (off by default). *Tests +
  acceptance:* compaction dry-run reports before changing anything;
  undo restores the pre-compaction store; the recap is short and
  structured. *Must NOT break:* the store-failure taxonomy (P1-09); the
  session store (compaction never loses a turn silently).
- **Handoff notes.** Read first: audit §4.5 and the per-track §5s for
  AG-8, K16, M15. **Gaps:** the audit gives this bundle two lines only —
  no per-item acceptance detail beyond the table row; the per-track §5s
  (AG-8, K16, M15) hold what detail exists.
- **Status:** deferred — Phase 2.

### DF-2.103 — Review (updates audit UP-P2-review)
- **Source:** Updates audit §4.6. Extract `UP-P2-review`. Items: N-09,
  K12, CU-16, CU-20, M36.
- **What it does.** Plain: review is a first-class flow — the repo's own
  review instructions drive it, findings become a triage list Peter works
  through, and nothing is sent anywhere without him seeing what leaves
  the box. Technical: review instructions read from a review file in the
  repo (root, then folders above the change); findings become a triage
  list (Fix / Fix-with-note / Dismiss / select-all / select-blocking)
  with re-review; pre-send disclosure (show what will be sent, redact
  secrets) before any review sends code anywhere; a second,
  exploitable-only review mode (severity + attack path + fix); review
  dedup by diff fingerprint + only-new-since-last-review; a plan-critic
  skill that grills a plan before approval.
- **Why deferred:** Phase 2 — review flows on the Phase 1 core.
- **When scheduled:** Phase 2, fifth in the Phase 2 order.
- **Implementation details.** *Where it fits:* TUI review panel + skill
  loader. *Build order:* (1) review-file-driven review + triage list;
  (2) dedup + only-new; (3) pre-send disclosure; (4) exploitable-only
  mode + plan-critic skill. *Dependencies/crates:* none named in the
  audit. *Config surface:* the review file location; the triage actions.
  *Tests + acceptance:* the triage list covers every finding with
  re-review; pre-send disclosure shows exactly what leaves the box with
  secrets redacted; dedup keys on the diff fingerprint. *Must NOT
  break:* the credential rules (secrets never leave the box unredacted);
  the permission policy; the local-only rule.
- **Handoff notes.** Read first: audit §4.6 and the per-track §5s for
  N-09, K12, CU-16, CU-20, M36. The cloud-hosted form of multi-agent
  review stays rejected (DF-6.30); only the local form is built here.
- **Status:** deferred — Phase 2.

### DF-2.104 — Goals and automations (updates audit UP-P2-goals-automations)
- **Source:** Updates audit §4.6. Extract `UP-P2-goals-automations`.
  Items: N-04, N-16, G11, G20, CU-11, AG-25.
- **What it does.** Plain: Peter can set a long-lived objective or a
  schedule and DefterCode works towards it, pauses honestly when it stops
  making progress, and shows what runs when. Technical: a long-lived
  objective the agent works towards until a completion test passes, with
  a no-progress pause after N rounds that states why it stopped;
  scheduled and MCP-event-triggered runs with a management view and
  run-now; scheduled loops visible in the tasks pane with next-fire time.
  The spend cap is a hard stop on goal loops.
- **Why deferred:** Phase 2 — long-lived loops on the Phase 1 core.
- **When scheduled:** Phase 2, with the review/goals/asking theme.
- **Implementation details.** *Where it fits:* scheduler + session
  store + TUI tasks pane. *Build order:* (1) goal loop with completion
  test + no-progress pause; (2) scheduled + event-triggered runs with
  management view; (3) tasks-pane visibility with next-fire time.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  schedules; the no-progress round count; per-automation model choice
  (Phase 3-gated — see UP-P3-multi-provider-gated). *Tests +
  acceptance:* a goal stops at its completion test; a no-progress pause
  states why it stopped; the spend cap stops a goal loop. *Must NOT
  break:* the spend cap (hard stop, never advisory); the permission
  policy (scheduled runs are permission-gated like live ones); the
  daemon decision (optional, local-only, never on by default).
- **Handoff notes.** Read first: audit §4.6 and the per-track §5s for
  N-04, N-16, G11, G20, CU-11, AG-25. AG-25 (per-automation model
  choice) is Phase 3-gated on a second provider — do not build that
  slice here.
- **Status:** deferred — Phase 2.

### DF-2.105 — Asking and steering (updates audit UP-P2-asking-steering)
- **Source:** Updates audit §4.6. Extract `UP-P2-asking-steering`. Items:
  CX-10, CU-10, F11, F21, K13, AG-12, G9.
- **What it does.** Plain: Peter can steer the agent while it works
  without cutting it off mid-action, and the agent can ask him things
  mid-call and carry on. Technical: a follow-up sent while the agent
  works waits for the next tool call instead of cutting it off
  mid-action; steering moves a running shell command to the background
  so the message reaches the model within ~1 s; a tool may pause
  mid-call, ask the user, and resume that same call; questions batch
  (up to a stated cap) with Markdown rendering; queued follow-ups show
  what is holding delivery.
- **Why deferred:** Phase 2 — steering/asking on the Phase 1 driver and
  TUI.
- **When scheduled:** Phase 2, with the review/goals/asking theme.
- **Implementation details.** *Where it fits:* driver + TUI + tool
  runtime. *Build order:* (1) queued follow-ups + batching; (2)
  background-on-steer; (3) mid-call elicitation. *Dependencies/crates:*
  none named in the audit. *Config surface:* the question-batch cap.
  *Tests + acceptance:* a follow-up never cuts a tool call off
  mid-action; steering reaches the model within ~1 s; a mid-call
  question resumes the same call; a blank answer never submits.
  *Must NOT break:* the frozen driver protocol v1.0 (mid-response
  steering is protocol-adjacent — audit §9 Q12, coordinator decision
  before any driver change); the permission policy.
- **Handoff notes.** Read first: audit §4.6 and the per-track §5s for
  CX-10, CU-10, F11, F21, K13, AG-12, G9. CX-10 (steer mid-response) is
  flagged protocol-adjacent in the audit — TUI-first or driver too is
  a coordinator decision (audit §9 Q12). Do not change the driver
  protocol silently for this bundle.
- **Status:** deferred — Phase 2.

### DF-2.106 — Usage and cost (updates audit UP-P2-usage-cost)
- **Source:** Updates audit §4.7. Extract `UP-P2-usage-cost`. Items:
  N-20, CU-14, F17, AG-10, AG-15, G16, ACP-09, ACP-11.
- **What it does.** Plain: Peter sees what a run really cost, where the
  context went, and how long a rate limit lasts — billed numbers, not
  estimates. Technical: billed cost from the provider (not estimates);
  tokens per step and per subagent; context usage broken down by source
  (rules, skills, MCPs, subagents, history) and by category against its
  own budget; quota query without starting a session with low-quota
  alerts (≤20%); per-attempt (not just per-turn) attribution with reason
  + model; a visible cool-down countdown on 429.
- **Why deferred:** Phase 2 — usage surfacing on the Phase 1 spend
  reporting (P1-11).
- **When scheduled:** Phase 2, after subagents/teams in the audit's
  order.
- **Implementation details.** *Where it fits:* usage records + TUI.
  *Build order:* (1) billed cost + per-step/per-subagent tokens; (2)
  context breakdown by source and category; (3) quota query + alerts +
  cool-down countdown. *Dependencies/crates:* none named in the audit.
  *Config surface:* low-quota alert threshold; per-category budgets.
  *Tests + acceptance:* billed cost matches the provider's number;
  per-attempt attribution names reason + model; the 429 countdown is
  visible. *Must NOT break:* the spend-cap reporting (P1-11 — usage
  from completed calls recorded durably, partial totals marked as a
  lower bound); the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.7 and the per-track §5s for
  N-20, CU-14, F17, AG-10, AG-15, G16, ACP-09, ACP-11.
- **Status:** deferred — Phase 2.

### DF-2.107 — Config and settings (updates audit UP-P2-config-settings)
- **Source:** Updates audit §4.7. Extract `UP-P2-config-settings`. Items:
  CX-09, CX-19, F24, PI-15, K19.
- **What it does.** Plain: settings are findable, say whether they need a
  restart, and reload safely — changing config never silently widens what
  the agent may do. Technical: searchable settings with immediate-apply
  vs restart-required declared per setting; config reload re-admits the
  permission policy for live sessions; additive tool selection instead of
  replace-only (`+name` / `-name`, `*` patterns, `--no-mcp`); a live
  context meter with a configurable auto-compaction threshold and a notice
  naming the model and reason whenever a turn moves to a different model.
- **Why deferred:** Phase 2 — settings UX on the Phase 1 config surface.
- **When scheduled:** Phase 2, with the usage/config/doctor theme.
- **Implementation details.** *Where it fits:* config loader + TUI.
  *Build order:* (1) searchable settings with apply/restart flags; (2)
  reload re-admits permission policy; (3) additive tool selection; (4)
  context meter. *Dependencies/crates:* none named in the audit.
  *Config surface:* the settings themselves (this bundle is the surface
  for them). *Tests + acceptance:* reload re-admits the permission
  policy for live sessions; a model move names the model and reason;
  additive selection composes instead of replacing. *Must NOT break:*
  the permission policy (reload never widens it silently); strict config
  (unknown keys are hard errors); the frozen prompt.
- **Handoff notes.** Read first: audit §4.7 and the per-track §5s for
  CX-09, CX-19, F24, PI-15, K19.
- **Status:** deferred — Phase 2.

### DF-2.108 — Doctor and diagnostics (updates audit UP-P2-doctor-diagnostics)
- **Source:** Updates audit §4.7. Extract `UP-P2-doctor-diagnostics`.
  Items: F14, N-02, G17.
- **What it does.** Plain: one machine-readable trace of everything a run
  did, with secrets masked even when split across lines — so a failure
  can be diagnosed without leaking anything. Technical: one JSON object
  per line per model call (model/time/tokens/call ID), review records,
  git state, settings, skills; failed calls kept whole; masking tested
  with split/wrapped secrets.
- **Why deferred:** Phase 2 — diagnostics depth on the Phase 1 doctor
  (P1-23).
- **When scheduled:** Phase 2, with the usage/config/doctor theme.
- **Implementation details.** *Where it fits:* diagnostics + doctor.
  *Build order:* (1) JSON Lines trace; (2) masking tests with
  split/wrapped secrets. *Dependencies/crates:* none named in the audit.
  *Config surface:* none named in the audit. *Tests + acceptance:* the
  trace carries one object per line per model call; a secret split across
  lines is still masked; failed calls are kept whole. *Must NOT break:*
  the credential rules (no secrets in logs, ever); doctor runs in CI and
  never starts a session.
- **Handoff notes.** Read first: audit §4.7 and the per-track §5s for
  F14, N-02, G17. N-02 (structured errors) and G17 (stale keys) are
  shared with Phase 1 (P1-13, P1-23) — this bundle is the diagnostics
  trace only.
- **Status:** deferred — Phase 2.

### DF-2.109 — Skills and plugins (updates audit UP-P2-skills-plugins)
- **Source:** Updates audit §4.8. Extract `UP-P2-skills-plugins`. Items:
  N-13, AG-16, AG-28, PI-10, CU-12, M23.
- **What it does.** Plain: extensions arrive in two layers — a shallow
  one Peter can use now, and a deep one that is specified but only built
  if he asks — and only one version of a skill ever loads. Technical:
  plugin design specified in two layers from the start (shallow:
  commands/skills/hooks; deep: UI/tool/session extension points with an
  explicit capability list per plugin) plus a `plugin validate` command;
  load only one version of a skill (stable, or highest version) with a
  stated precedence on name clashes; validate a plugin's
  skills/subagents/rules/hooks before they can cause problems; any skill
  pinnable as a session-long mode; extension update changelogs +
  summaries; skill discovery from other agents' skill directories.
- **Why deferred:** Phase 2 — plugin architecture on the Phase 1 skill
  loader. The deep layer is specified in Phase 2 and built only if Peter
  asks.
- **When scheduled:** Phase 2, after usage/config/doctor in the audit's
  order.
- **Implementation details.** *Where it fits:* skill loader + plugin
  registry. *Build order:* (1) single-version discovery + precedence;
  (2) `plugin validate`; (3) shallow layer; (4) deep layer specified
  only. *Dependencies/crates:* none named in the audit — do not pick a
  scripting host here. *Config surface:* skill precedence; the pinned
  custom mode. *Tests + acceptance:* only one version of a skill loads
  with the stated precedence; validation catches a broken plugin before
  it can cause problems; a deep-layer plugin cannot load without the
  explicit capability list. *Must NOT break:* the permission policy (a
  plugin that can modify session behaviour needs approval before it
  loads — audit §8 G-13); the trust gate (a new skill source is a new
  trust boundary); the clean-room rule (skills are Peter's own wordings,
  never copied text).
- **Handoff notes.** Read first: audit §4.8 and the per-track §5s for
  N-13, AG-16, AG-28, PI-10, CU-12, M23. Hermes H-04 (pinned starter
  skills) is NOT in this bundle's source list — see the H-04/H-05
  verification note at the top of this file; it lands as a Phase 1.5
  item with the prompt gate. The file-based extension directory
  (DF-5.05, only if Peter asks) is the permitted shape — a remote
  marketplace is rejected (UP-R-11 in this file).
- **Status:** deferred — Phase 2.

### DF-2.110 — Memory (updates audit UP-P2-memory)
- **Source:** Updates audit §4.8. Extract `UP-P2-memory`. Items: CX-28,
  K10, G14, ACP-17.
- **What it does.** Plain: DefterCode remembers Peter's way of working
  across sessions, in four modes he controls — and what it remembers
  stays on his box, tied to the workspace, not the folder path.
  Technical: versioned memory with isolated storage; four modes
  (use-and-create-automatically / when-asked / use-but-don't-create /
  off); delete + import/export with usage counts; memory as a concise
  index with frequency-ordered topics; memory bound to workspace
  identity, not directory path, with a migrate command for worktrees.
  Import is untrusted content until reviewed; imported memories are
  scanned for credential-shaped material and refused, not stored.
- **Why deferred:** Phase 2 — memory system on the Phase 1 core.
- **When scheduled:** Phase 2, with the skills/plugins/memory/import
  theme.
- **Implementation details.** *Where it fits:* memory store. *Build
  order:* (1) versioned memory + four modes; (2) import/export with
  usage counts; (3) workspace-identity binding + migrate command.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  the four modes; the migrate command. *Tests + acceptance:* each mode
  behaves as named; an import carrying credential-shaped material is
  refused, not stored; memory follows the workspace across a worktree
  via migrate. *Must NOT break:* the credential rules; the local-only
  rule (cross-device sync is rejected — UP-R-12 in this file, DF-6.01);
  the trust gate (imported memory is untrusted until reviewed).
- **Handoff notes.** Read first: audit §4.8 and the per-track §5s for
  CX-28, K10, G14, ACP-17. CX-28 (import of external-agent memories) is
  shared with UP-P2-import-migration.
- **Status:** deferred — Phase 2.

### DF-2.111 — Import and migration (updates audit UP-P2-import-migration)
- **Source:** Updates audit §4.8. Extract `UP-P2-import-migration`.
  Items: G12, AG-13, M21, CX-28, ACP-21.
- **What it does.** Plain: Peter can bring his settings and his past
  sessions over from another harness, see exactly what maps and what
  does not, and adopt them explicitly — nothing applies silently.
  Technical: import another harness's settings (mapping known keys,
  reporting unmapped ones) *and* resume its sessions by id/title,
  read-only at first, then explicitly adopted; behind the migration
  dry-run pattern (report first, `--apply` to publish). Imported
  permission rules are untrusted input — reviewed before they take
  effect, never applied silently.
- **Why deferred:** Phase 2 — migration tooling on the Phase 1 session
  store and trust gate.
- **When scheduled:** Phase 2, with the skills/plugins/memory/import
  theme.
- **Implementation details.** *Where it fits:* importer + session
  store. *Build order:* (1) settings import with unmapped-key report;
  (2) read-only session resume by id/title; (3) explicit adoption via
  dry-run + `--apply`. *Dependencies/crates:* none named in the audit.
  *Config surface:* the `--apply` flag; the dry-run report. *Tests +
  acceptance:* unmapped keys are reported, never silently dropped;
  imported permission rules do not take effect until reviewed; adoption
  requires `--apply`. *Must NOT break:* the trust gate (imported
  approvals are dropped — P1-33); the permission policy; the clean-room
  rule (import reads Peter's own session data and settings, never the
  other harness's code/prompt/skill text); the migration discipline
  (dry-run + explicit `--apply`).
- **Handoff notes.** Read first: audit §4.8 and the per-track §5s for
  G12, AG-13, M21, CX-28, ACP-21. ACP-21 (`server.json` import) is
  shared with UP-P2-mcp-surface. Session import that preserves approvals
  is rejected (UP-R-14 in this file).
- **Status:** deferred — Phase 2.

### DF-2.112 — Daemon and remote exec (updates audit UP-P2-daemon-remote-exec)
- **Source:** Updates audit §4.9. Extract `UP-P2-daemon-remote-exec`.
  Items: CX-12, CX-25.
- **What it does.** Plain: non-interactive sessions can run on an
  already-running local app server, and Peter can block daemon updates
  by policy — the daemon is a convenience, never a requirement.
  Technical: non-interactive sessions on an already-running app server;
  a managed-policy flag blocks scheduled and manual daemon updates.
- **Why deferred:** Phase 2 — daemon-adjacent work on the Phase 1 core.
- **When scheduled:** Phase 2, last in the Phase 2 order.
- **Implementation details.** *Where it fits:* daemon + driver runner.
  *Build order:* (1) non-interactive sessions on the running server;
  (2) managed-policy update block. *Dependencies/crates:* none named in
  the audit. *Config surface:* the managed-policy flag. *Tests +
  acceptance:* a non-interactive session runs on the already-running
  server; the policy flag blocks scheduled and manual updates. *Must NOT
  break:* the daemon decision — optional, local-only, never on by
  default (Peter, 3 Dec ~20:56 WAT; UP-R-07 in this file rejects
  auto-start by default); the local-only rule; the frozen driver
  protocol v1.0.
- **Handoff notes.** Read first: audit §4.9 and the per-track §5s for
  CX-12, CX-25. Remote registration of the exec server is rejected
  (DF-6.23) — this bundle is the local form only.
- **Status:** deferred — Phase 2.

### DF-2.113 — Network resilience (updates audit UP-P2-network-resilience)
- **Source:** Updates audit §4.9. Extract `UP-P2-network-resilience`.
  Item: F16.
- **What it does.** Plain: a dead network is detected fast, headless runs
  start fast without one, and retries never redo work that already
  happened. Technical: dead-connection detection and resend-time budgets;
  a fast-start rule for headless runs with no network; an explicit
  retryable-error list (including 520/524/529). Retry never consumes the
  step allowance and never re-runs a side effect; Esc (or driver cancel)
  stops it promptly.
- **Why deferred:** Phase 2 — resilience on the Phase 1 provider adapter
  and headless watchdog (P1-12).
- **When scheduled:** Phase 2, with the daemon/network/TUI theme.
- **Implementation details.** *Where it fits:* provider adapter +
  driver runner. *Build order:* (1) detection-time budgets + retryable
  list; (2) dead-network fast start; (3) retry accounting rules.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  the budgets; the retryable-error list. *Tests + acceptance:* a dead
  connection is detected within budget; a headless run with no network
  starts fast; a retry consumes no step allowance and re-runs no side
  effect; Esc stops it promptly. *Must NOT break:* the step allowance;
  the headless watchdog (P1-12); the exit-code contract (P1-14).
- **Handoff notes.** Read first: audit §4.9 and the per-track §5 for
  F16. **Gaps:** single-source bundle (F16 only) — the audit gives the
  behaviour in one table row; no per-item acceptance detail beyond it.
- **Status:** deferred — Phase 2.

### DF-2.114 — TUI and composer (updates audit UP-P2-tui-composer)
- **Source:** Updates audit §4.9. Extract `UP-P2-tui-composer`. Items:
  CX-15, CX-17, CX-20, CX-27, CX-18, N-23, F25.
- **What it does.** Plain: the terminal interface gets out of Peter's
  way — arguments complete, mistakes undo, the transcript is searchable
  from the keyboard, and tool calls read as one short row each.
  Technical: Tab completes slash-command arguments; configurable
  undo/redo in the composer including attachments and large pastes;
  keyboard transcript selection with word/line/page motions + integrated
  search; a configurable leader key; authorable status lines fed by
  token/context/cost/rate-limit state; custom status lines; one short row
  per tool call, basenames not full paths, grouped related calls,
  descriptive group headers, one-line failures; a side file view.
- **Why deferred:** Phase 2 — TUI polish on the Phase 1 TUI.
- **When scheduled:** Phase 2, with the daemon/network/TUI theme.
- **Implementation details.** *Where it fits:* TUI + composer. *Build
  order:* (1) argument completion + transcript search; (2) undo/redo;
  (3) status lines + tool-call display rules. *Dependencies/crates:*
  none named in the audit. *Config surface:* the leader key; status-line
  definitions; undo/redo behaviour. *Tests + acceptance:* Tab completes
  a slash-command argument; undo restores attachments and large pastes;
  transcript search works from the keyboard; each tool call is one short
  row with a basename. *Must NOT break:* terse by default (on-demand
  views, not chat noise); the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.9 and the per-track §5s for
  CX-15, CX-17, CX-20, CX-27, CX-18, N-23, F25.
- **Status:** deferred — Phase 2.

### DF-2.115 — Sessions (continued) (updates audit UP-P2-sessions-continued)
- **Source:** Updates audit §4.9. Extract `UP-P2-sessions-continued`.
  Items: CX-13, CX-16, CX-29, CX-30.
- **What it does.** Plain: Peter can queue a message for a session that
  is not loaded, open a saved conversation from a link, hand an approved
  plan to a fresh session, and get warned before his allowance runs out.
  Technical: queue a message for an existing session (resume first if
  unloaded); thread references in search results/transcripts open the
  saved conversation; plan-mode handoff hands the approved plan to a
  fresh session and keeps the current session open if the handoff fails;
  an early warning when less than half of the allowance remains.
- **Why deferred:** Phase 2 — session operations on the Phase 1 session
  store.
- **When scheduled:** Phase 2, with the daemon/network/TUI theme.
- **Implementation details.** *Where it fits:* session store + driver.
  *Build order:* (1) queued messages with resume-if-unloaded; (2)
  thread links; (3) plan-mode handoff; (4) early allowance warning.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  the allowance-warning threshold. *Tests + acceptance:* a queued
  message resumes the session first if unloaded; a failed handoff keeps
  the current session open; the warning fires before half the allowance
  remains. *Must NOT break:* the session store; plan mode's
  no-write-before-approval guarantee; the spend cap.
- **Handoff notes.** Read first: audit §4.9 and the per-track §5s for
  CX-13, CX-16, CX-29, CX-30. **Gaps:** the audit gives this bundle one
  table row — no per-item acceptance detail beyond it.
- **Status:** deferred — Phase 2.

### DF-2.116 — Prompt measurement (updates audit UP-P2-prompt-measurement)
- **Source:** Updates audit §4.9. Extract `UP-P2-prompt-measurement`.
  Item: N-16.
- **What it does.** Plain: DefterCode can audit its own harness wording
  — flagging patterns written for older models and over-broad rules —
  and propose fixes as a diff Peter applies by hand. Technical: two audit
  commands for DefterCode's own harness: one scans for patterns written
  for older models and proposes fixes as a diff (never applies them); one
  flags over-broad ask-first rules, always-delegate lines, and
  stale-answer assumptions. Audits propose; humans apply.
- **Why deferred:** Phase 2 — harness self-audit tooling; read-only, no
  loop behaviour.
- **When scheduled:** Phase 2, with the daemon/network/TUI theme.
- **Implementation details.** *Where it fits:* CLI audit commands
  (read-only). *Build order:* (1) older-model pattern scan with diff
  output; (2) over-broad-rule flags. *Dependencies/crates:* none named
  in the audit. *Config surface:* none named in the audit. *Tests +
  acceptance:* each command is read-only and outputs a diff; neither
  applies anything. *Must NOT break:* the frozen prompt (the audit
  proposes; only Peter applies); the one-global-prompt rule.
- **Handoff notes.** Read first: audit §4.9 and the per-track §5 for
  N-16. **Gaps:** single-source bundle (N-16 only) — the audit gives the
  behaviour in one table row; no per-item acceptance detail beyond it.
- **Status:** deferred — Phase 2.

### DF-2.117 — Workflow orchestration (updates audit UP-P2-workflow-orchestration)
- **Source:** Updates audit §4.9. Extract `UP-P2-workflow-orchestration`.
  Items: G10, AG-24, K11.
- **What it does.** Plain: a repeatable multi-step job is a workflow —
  parallel helpers, a check, one summary — driven by persistent documents
  Peter can read, with plan mode's no-write-before-approval guarantee.
  Technical: a workflow is parallel subagents + verification + one
  summary report, implemented in Rust; the fan-out primitive (agent
  invokes parallel/staged subagents and combines results); the spec
  workflow as an artefact chain (three persistent documents driving the
  loop from the task list) reusing plan mode's no-write-before-approval
  guarantee. Agent-written executable scripts run on the fly are NOT
  imported (code the agent writes executing itself, which the permission
  policy cannot approve sight-unseen).
- **Why deferred:** Phase 2 — workflow shape on the Phase 1 subagent
  surface.
- **When scheduled:** Phase 2, with the daemon/network/TUI theme.
- **Implementation details.** *Where it fits:* subagent runtime +
  plan mode. *Build order:* (1) fan-out primitive; (2) workflow
  (parallel + verification + summary); (3) spec-workflow artefact chain.
  *Dependencies/crates:* none named in the audit — Rust, not a
  scripting host. *Config surface:* none named in the audit. *Tests +
  acceptance:* a workflow returns one summary report; the spec workflow
  writes nothing before approval; an agent-written executable script
  does not run on the fly. *Must NOT break:* the permission policy (no
  approval sight-unseen); plan mode's no-write-before-approval
  guarantee; the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §4.9 and the per-track §5s for
  G10, AG-24, K11. Shared with UP-P2-teams-coordination (the workflow
  shape) — build the two together or in that order.
- **Status:** deferred — Phase 2.

### DF-2.118 — Misc (filed by reference) (updates audit UP-P2-misc-by-reference)
- **Source:** Updates audit §4.9 Misc bundle. Extract
  `UP-P2-misc-by-reference`. Items (by reference only): Hermes H-06–H-30;
  Muse M1, M2, M3, M5, M9, M10, M11, M12, M17/M45, M30, M31, M38, M44,
  M48; Antigravity AG-6, AG-19, AG-20; OpenCode N-05–N-10, N-15, N-17–
  N-19, N-21–N-26.
- **What it does.** Plain: the remaining Phase 2 items, filed as a map
  rather than a spec — each item's full detail lives in its per-track §5.
  Technical (audit's own summary): Hermes H-06–H-30 (skill lock,
  fallback-check command, release pipeline, durable subagents, cron,
  compaction archiving, prompt-cache lifecycle, secrets split, price tags
  + spend limits, session prompt refresh, single-flight token refresh,
  gateway migrate, backup & transfer, per-model effort table,
  secret-blind vault, TAG stripping, liveness by boot id, OSC 7577
  resume, /mute + /loop, plugin OAuth pinning, slash-command
  consolidation, prepared compaction, delegation hop cap); Muse M1
  (session-less one-shot model call), M2 (attach + multi-client
  co-driving), M3 (per-session hosts), M5 (background observers with
  reconciler), M9 (session messaging), M10 (background MCP calls), M11
  (compaction preserving user messages), M12 (resume list marks sessions
  needing input), M17/M45 (staged shell review + session-scoped network
  allow), M30 (resume-load cost reduction), M31 (outage ride-out with
  visible countdown), M38 (read-only subagent roster query), M44
  (`defter schema` prints the driver protocol schema), M48 (VCS helpers
  inside the sandbox); Antigravity AG-6 (side-question tab), AG-19
  (in-product model/service notices), AG-20 (installer checksum +
  self-update via release gate); OpenCode N-05–N-10, N-15, N-17–N-19,
  N-21–N-26 (shell-to-background on timeout, percentage compaction
  buffer, durable tool calls, head+tail shell output, managed policy
  actions, tool-call-through-tool, subagent lifecycle honesty, fork tells
  the agent, ask-Peter flow, deep-link confirmation + path validation,
  OAuth hygiene, session jump by ID, read/grep/edit reliability,
  worktree shortcuts, self-update opt-in).
- **Why deferred:** Phase 2 — filed by reference to keep the audit
  readable; each item lands after the core proves out, in the Phase 2
  order.
- **When scheduled:** Phase 2. The coordinator works from the per-track
  §5s for these rows; this entry is the map, not the spec.
- **Implementation details.** *Where it fits:* per item, in its
  per-track §5. *Build order:* per item, by the coordinator. *Tests +
  acceptance:* per item, in its per-track §5. *Must NOT break:* the
  permission policy; the frozen driver protocol v1.0; the local-only
  rule; the credential rules.
- **Handoff notes.** Do NOT draft these sub-items individually from this
  file — the audit files them by reference and so does this entry. Read
  first: hermes/AUDIT.md §5 (H-06–H-30), muse-code/AUDIT.md §5,
  antigravity/AUDIT.md §5, opencode/AUDIT.md §5. **Gaps:** this entry is
  a pointer by design; no per-item acceptance detail is carried here.
- **Status:** deferred — Phase 2.


---

## §3 — Phase 3 (voice + desktop)

Phase 3 is voice (push-to-talk + spoken replies) and the desktop shell. Its
exit criteria are in plan §5. Phase 3 starts only after Phase 2, and only on
Peter's go-ahead — it is not an automatic start. Two decisions are pending
for Phase 3 (plan §9.2): decision 5 (desktop shell — Tauri vs iced) and
decision 6 (voice TTS — provider API vs local Kokoro).

**Approval note (Peter, 3 Dec 2026 ~21:07 WAT):** the T3 Code items in this
section (DF-3.08–DF-3.19) are **approved for implementation in Phase 3**,
phase-mapped as `T3_REA.md` §5 ranks them. All implementation from scratch
in DefterCode's own wordings, personalized to Peter Archibong, clean-room
rules apply.

### DF-3.01 — Voice: capture + VAD + speech-to-text (push-to-talk)
- **Source:** Plan §5 Phase 3 slice 3.1, §9.1 (musl + whisper/ONNX
  friction), §9.2 decision 6; Rust research §0, §6.1; OpenCode research
  §2.9 (voice is site-only in the reference, not CLI core — "Do not assume
  a voice stack exists to copy"). Extract `D-17`.
- **What it does.** Plain: hold a key, speak, and have the transcript
  appear as the prompt — in the TUI and later in the desktop app. The
  spoken reply is a separate item (DF-3.02/DF-3.03). Technical:
  push-to-talk in TUI/desktop: capture `cpal` (16 kHz mono) → Silero VAD
  (via `ort` ONNX) → STT `whisper-rs` (whisper.cpp bindings; model file
  downloaded on demand, GPU via Vulkan/Metal, CPU fallback) → LLM. The
  Skadoosh crate (cpal + Silero VAD + whisper-rs + streaming Ollama +
  Kokoro, 0.12.1 Aug 2026) is the pipeline shape named in the sources — but
  its GitHub repo returns 404 and it is effectively unmaintained, so do not
  depend on it and do not open its source: build from the behaviour spec
  (16 kHz mono capture → VAD segmentation → whisper STT → transcript-as-
  prompt) and tests, per the standing from-scratch rule. Build cost warning: `whisper-rs` compiles whisper.cpp from
  source (needs cmake + clang/libclang); model files are runtime downloads,
  **never linked into the binary**. Keep voice/ONNX in a separate optional
  binary if musl blocks (plan §9.1: do not let Phase 3 block Phase 1
  packaging).
- **Why deferred:** heavy (model files, cmake/clang build, ONNX runtime,
  musl friction) and a thin surface on the core, not the core. The
  reference has no voice stack in its CLI core to copy — this is a new build.
- **When scheduled:** Phase 3, slice 3.1 (first slice of Phase 3).
- **Implementation details.**
  - *Where it fits:* separate optional binary (if musl blocks) or a voice
    module over `defter-core`; TUI/desktop are the surfaces (push-to-talk
    keybinding + transcript-as-prompt). The LLM step after transcription
    goes through the normal agent loop (Mode A) or the driver (Mode B —
    transcription is local, the reasoning stays with a coding agent).
  - *Build order:* (1) `cpal` capture (16 kHz mono) + push-to-talk
    keybinding; (2) Silero VAD via `ort` (speech/silence segmentation);
    (3) `whisper-rs` STT (model downloaded on demand, CPU fallback first,
    GPU via Vulkan/Metal second); (4) transcript → prompt wiring in TUI;
    (5) desktop wiring (DF-3.04). Model files are runtime downloads — the
    download path, cache location, and checksum verification are part of
    the build, not an afterthought.
  - *Dependencies/crates:* `cpal`, `whisper-rs` (whisper.cpp bindings),
    Silero VAD via `ort` (ONNX) — versions not pinned in the sources (pin
    at build time, record them; `whisper-rs` needs cmake + clang/libclang
    at build time). No Skadoosh dependency (unmaintained, repo 404).
  - *Config surface:* `config.toml` `[voice]` — push-to-talk key, capture
    device, STT model choice/path, VAD thresholds, GPU on/off (default CPU
    fallback). No voice model is downloaded before Phase 3 starts (plan
    §9.2 decision 6 covers the TTS side; the same discipline applies here
    — no model download before the phase starts).
  - *Tests + acceptance:* capture test (16 kHz mono frames arrive); VAD
    test (speech/silence segmentation on a fixed sample); STT test (a fixed
    spoken sample transcribes to the expected text within tolerance);
    transcript-as-prompt test; model-not-linked test (the release binary
    contains no model weights — REA gate §8.1: no embedded model weights).
    Acceptance (plan §5 Phase 3 exit criteria): voice push-to-talk
    completes one coding turn end-to-end.
  - *Must NOT break:* the shared guardrails, plus: the Phase 1 ≤15 MB musl
    binary must not grow because of voice — voice/ONNX lives in a separate
    optional binary if musl blocks.
- **Handoff notes.** Already done: nothing. Read first: plan §5 slice 3.1,
  Rust research §6.1. Open questions: which whisper model size (decide at
  build time; CPU fallback must work); the exact push-to-talk keybinding
  (TUI keymap decision).
- **Status:** deferred — Phase 3, slice 3.1.

### DF-3.02 — Voice: text-to-speech via provider TTS API (first)
- **Source:** Plan §5 Phase 3 slice 3.1 ("TTS: provider TTS API first (zero
  local weight), local Kokoro-82M ONNX via `ort` later"), §9.2 decision 6;
  Rust research §0, §6.1. Extract `D-18`.
- **What it does.** Plain: after DefterCode answers, speak the answer aloud
  — using the provider's text-to-speech service, so no speech model has to
  be downloaded or run locally. Technical: provider TTS API first (zero
  local weight): the LLM's final answer (or a bounded spoken summary of it
  — decide at build time; speaking a full long answer verbatim is a UX
  decision, not a default) is sent to the configured provider's TTS
  endpoint and the returned audio is played. This is the only TTS path in
  the first voice slice; local TTS is DF-3.03. The provider is the same
  OpenAI-compatible provider configured for Mode A (base URL + key + model
  ID); no new vendor is introduced silently.
- **Why deferred:** Phase 3, with voice (DF-3.01); provider TTS is the
  lighter of the two TTS options, so it comes first, but it still needs the
  voice pipeline and a Peter decision.
- **When scheduled:** Phase 3, slice 3.1 (with DF-3.01). Blocked on plan
  §9.2 decision 6 (provider TTS API first vs local Kokoro — Peter decides
  when Phase 3 starts).
- **Implementation details.**
  - *Where it fits:* voice module over `defter-core` (TTS call after the
    agent loop's final answer, in TUI/desktop). No new binary beyond
    DF-3.01's voice packaging.
  - *Build order:* DF-3.01 first (capture/VAD/STT + transcript-as-prompt);
    then provider-TTS wiring (endpoint, voice choice, playback); then the
    spoken-reply UX (what gets spoken).
  - *Dependencies/crates:* provider TTS via the existing HTTP stack
    (reqwest 0.12.x, rustls) — no new TTS crate for this item. Audio
    playback crate not named in the sources — choose at build time, pin and
    record.
  - *Config surface:* `config.toml` `[voice.tts]` — provider TTS on/off
    (default off until Phase 3), voice id, what gets spoken (final answer
    vs bounded summary), playback device. Provider key is the existing Mode
    A key (Secure Vault / env, never in chat).
  - *Tests + acceptance:* TTS test (a fixed text returns audio from the
    provider endpoint); playback test; opt-in test (TTS silent unless
    explicitly enabled); cost test (TTS calls are token/cost-logged like any
    provider call). Acceptance: one coding turn end-to-end with a spoken
    reply, on Peter's decision.
  - *Must NOT break:* the shared guardrails, plus: TTS in Mode B is a local
    playback of the coding agent's answer — no provider call inside the driver unless
    A coding agent explicitly makes it.
- **Handoff notes.** Already done: nothing. Read first: plan §5 slice 3.1,
  Rust research §6.1. Open questions: plan §9.2 decision 6 (provider TTS
  vs local Kokoro) — Peter decides when Phase 3 starts; no voice model is
  downloaded before then; what exactly gets spoken.
- **Status:** deferred — Phase 3, slice 3.1 (first TTS option; decision 6
  pending).

### DF-3.03 — Voice: text-to-speech via local Kokoro-82M ONNX (later)
- **Source:** Plan §5 Phase 3 slice 3.1 ("local Kokoro-82M ONNX via `ort`
  later"); Rust research §0, §6.1. Extract `D-19`.
- **What it does.** Plain: same spoken replies as DF-3.02, but with a small
  speech model running locally on Peter's box instead of a provider service
  — no audio/text sent to a TTS endpoint. Technical: local Kokoro-82M ONNX
  via `ort` (ONNX Runtime). Model file downloaded on demand (runtime
  download, never linked into the binary — same rule as the whisper model
  in DF-3.01). Same musl/ONNX friction warning as DF-3.01: keep voice/ONNX
  in a separate optional binary if musl blocks.
- **Why deferred:** "later" even within Phase 3 — provider TTS (DF-3.02) is
  first because it has zero local weight; local TTS is the privacy/offline
  alternative, built after the provider path proves the spoken-reply UX.
- **When scheduled:** Phase 3, slice 3.1, after DF-3.02 (no separate date).
- **Implementation details.**
  - *Where it fits:* voice module over `defter-core` (local ONNX inference
    path alongside the provider-TTS path in DF-3.02; one TTS trait, two
    backends — provider first, local second).
  - *Build order:* DF-3.02 first; then the Kokoro ONNX path (model download
    + checksum + `ort` inference + playback); then a config switch between
    the two backends.
  - *Dependencies/crates:* `ort` (ONNX Runtime) + Kokoro-82M model file
    (runtime download). Versions not pinned in the sources — pin at build
    time, record them.
  - *Config surface:* `config.toml` `[voice.tts.local]` — on/off, model
    path, voice id, backend selection (`provider` vs `local`). No model
    downloaded before Phase 3 starts.
  - *Tests + acceptance:* local-inference test (a fixed text synthesises
    locally with no network call); model-not-linked test (no weights in the
    release binary); backend-switch test (provider ↔ local switch works,
    same spoken text). Acceptance: one coding turn end-to-end with a locally
    synthesised spoken reply.
  - *Must NOT break:* the shared guardrails, plus: the Phase 1 binary-size
    rule (ONNX/weights never linked into the main binary).
- **Handoff notes.** Already done: nothing. Read first: plan §5 slice 3.1,
  Rust research §6.1. Open questions: plan §9.2 decision 6 (Peter decides
  provider-first vs local when Phase 3 starts).
- **Status:** deferred — Phase 3, slice 3.1, after DF-3.02.

### DF-3.04 — Desktop app: Tauri 2.12 shell wrapping `defter-core`
- **Source:** Plan §2.1, §2.2 (Desktop Phase 3: Tauri 2.12), §5 Phase 3
  slice 3.2, §6, §9.2 decision 5; Rust research §0, §2.7, §6.1; OpenCode
  research §5 Drop #1 (Electron desktop 259–355 MB — the bloat DefterCode
  exists to avoid), §7. Extract `D-20`.
- **What it does.** Plain: a desktop window for DefterCode — session list,
  file tree, diff view, settings — with the same engine as the terminal, so
  a session started in the TUI continues in the desktop app and vice versa.
  Technical: Tauri 2.12 (2.11.5 pinned Jul 2026; 2.12 current Oct 2026)
  wrapping the same `defter-core`. The binary *is* the desktop app's
  engine; the shell is thin and replaceable. Stable (2.0 since Oct 2024),
  large community, iOS/Android support, browser-grade text/IME/accessibility
  from the system webview. In a Jul 2026 identical-app shootout Tauri's
  binary was 8.0 MiB raw / 6.4 MiB stripped (vs iced 9.9/8.5, egui
  12.0/10.5) with 60 Rust + 148 HTML/JS lines. Cost: the UI is TypeScript,
  not Rust, and the dep tree is 204 crates + an npm tree — the "one binary,
  all Rust" purity is lost at the shell, not at the core. Mitigation: keep
  the core UI-free so the Tauri shell is replaceable. Features: session
  list, file tree, diff view, settings. Size target: ≤25 MB with the
  desktop shell (Rust research §2.7).
- **Why deferred:** Phase 3, after Phase 2. The TUI is the Phase 1 product;
  the desktop is a thin surface on the same core, and it needs Peter to
  confirm Tauri vs iced (DF-3.05) before Phase 3 starts.
- **When scheduled:** Phase 3, slice 3.2. Blocked on plan §9.2 decision 5
  (Peter confirms Tauri vs the pure-Rust iced alternative before Phase 3
  starts).
- **Implementation details.**
  - *Where it fits:* second thin binary embedding the same `defter-core`
    (like the gateway in Phase 2); `defter-core` stays UI-free by
    construction. Desktop surfaces: session list, file tree, diff view,
    settings; voice push-to-talk (DF-3.01) wires into the desktop surface
    as well.
  - *Build order:* (1) confirm the shell decision (DF-3.05); (2) thin
    Tauri shell + `defter-core` embedding; (3) session list + file tree +
    diff view + settings; (4) shared-session test (TUI ↔ desktop);
    (5) benchmark suite re-run on the desktop binary.
  - *Dependencies/crates:* Tauri 2.12 (pin at build time; 2.11.5 was the
    Jul 2026 pin, 2.12 current Oct 2026 — re-verify). Plus the npm tree for
    the webview UI (record it; it is the known cost of this choice).
  - *Config surface:* desktop settings (theme, file-tree roots, diff-view
    options) — stored with the existing config (TOML + env, XDG paths); no
    new secrets.
  - *Tests + acceptance:* launch test (desktop app launches, drives the
    same sessions as the TUI); shared-session test (a session started in
    the TUI continues in the desktop and vice versa); benchmark test (same
    benchmark suite as Phase 1, on the desktop binary). Acceptance (plan §5
    Phase 3 exit criteria): desktop app launches, drives the same sessions
    as the TUI, and passes the same benchmark suite.
  - *Must NOT break:* the shared guardrails, plus: `defter-core` must stay
    UI-free — the shell must not leak UI state into the core. **Do NOT use
    Electron** (see DF-6.03, rejected).
- **Handoff notes.** Already done: `defter-core` is UI-free by design
  (Phase 1); the workspace names the desktop shell as a Phase 3 binary.
  Read first: plan §5 slice 3.2, Rust research §6.1 and §2.7. Open
  questions: plan §9.2 decision 5 (Tauri vs iced) — Peter confirms before
  Phase 3.
- **Status:** deferred — Phase 3, slice 3.2 (decision 5 pending).

### DF-3.05 — Desktop app: iced 0.14 pure-Rust alternative (runner-up; decision pending)
- **Source:** Plan §2.2, §5 Phase 3 slice 3.2, §9.2 decision 5; Rust
  research §0, §2.2, §6.1. Extract `D-21`.
- **What it does.** Plain: the same desktop app as DF-3.04, but written
  entirely in Rust (no webview, no TypeScript) — the alternative shell Peter
  chooses between. Technical: iced 0.14 — pure Rust, Elm architecture,
  COSMIC ships it, leanest dep tree (140 crates in the Jul 2026 shootout).
  Held back by no accessibility tree as of Jul 2026 and pre-1.0 breaking
  changes. In the same shootout iced's binary was 9.9 MiB raw / 8.5 MiB
  stripped (vs Tauri 8.0/6.4). Revisit iced if Tauri's webview ever becomes a
  liability (plan §5 slice 3.2). Also considered and rejected for Phase 1 in
  the Rust track (not a terminal UI): `egui`/`eframe` 0.37 (immediate-mode,
  fastest start, AccessKit on by default — best pure-Rust fallback if
  ratatui ever blocks, but a *windowed* GUI, not a terminal UI); `gpui`
  0.2.2 (smallest binary in one Jul 2026 shootout at 5.0 MiB, but 391
  crates in the tree — heaviest dependency graph); `slint` 1.18 (1.x stable,
  but its own DSL + no OS drag-and-drop as of 1.17 in one evaluation). Those
  three are recorded here as evaluated alternatives, not as separate
  deferred items — do not build them unless a new decision re-opens the
  shell choice.
- **Why deferred:** it is the runner-up, not the recommendation; it is only
  built if Peter picks it over Tauri, or if Tauri's webview becomes a
  liability later.
- **When scheduled:** Phase 3, slice 3.2 — as the *alternative* to DF-3.04,
  decided by plan §9.2 decision 5 before Phase 3 starts. Only one of
  DF-3.04 / DF-3.05 is built.
- **Implementation details.**
  - *Where it fits:* same place as DF-3.04 (thin shell over the same UI-free
    `defter-core`). Build order: decision first, then the same slice steps
    as DF-3.04 with the iced shell.
  - *Dependencies/crates:* iced 0.14 (pin at build time, record it; pre-1.0
    — minor-pin + `Cargo.lock`, half-day per upgrade budgeted, as for all
    0.x crates).
  - *Config surface:* same as DF-3.04.
  - *Tests + acceptance:* same as DF-3.04 (launch, shared sessions,
    benchmark suite) + an accessibility check (the known gap — re-verify
    whether an accessibility tree exists at build time; if it still does
    not, record it as a known limitation, do not silently ship it).
  - *Must NOT break:* same guardrails as DF-3.04.
- **Handoff notes.** Already done: nothing. Read first: plan §5 slice 3.2,
  Rust research §2.2 and §6.1. Open questions: plan §9.2 decision 5
  (Tauri vs iced); the accessibility-tree status at build time.
- **Status:** deferred — Phase 3, slice 3.2, alternative to DF-3.04 (only
  one is built).

### DF-3.06 — Rich rendered output in the desktop app (diffs, diagrams, media in the window)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-6`.
- **What it does.** Plain: in the desktop window (not the terminal), show
  rich output — rendered diffs, file trees, and diagrams — instead of plain
  text. Technical: the desktop shell (DF-3.04/DF-3.05) renders structured
  agent output (diff hunks, search results, plan trees) as native UI
  instead of terminal text. It is a desktop-surface feature, not a core
  feature — the core still emits the same structured data the TUI renders
  as text.
- **Why deferred:** Phase 3, with the desktop. There is no desktop window
  in Phase 1/2 to render into, and the TUI's job is plain text done well.
- **When scheduled:** Phase 3, with DF-3.04/DF-3.05 (slice 3.2).
- **Implementation details.**
  - *Where it fits:* the desktop shell (DF-3.04/DF-3.05), consuming the
    same structured output the TUI renders. No core change beyond emitting
    structured output (which the TUI already needs).
  - *Build order:* desktop shell first; then rich rendering of diffs, then
    of search/plan output.
  - *Dependencies/crates:* the desktop shell's stack (DF-3.04/DF-3.05).
  - *Config surface:* desktop display options. No secrets.
  - *Tests + acceptance:* render test (a diff renders identically in
    content to the TUI's text form — same data, different presentation).
    Acceptance: the desktop shows a rendered diff for a real change.
  - *Must NOT break:* the shared guardrails, plus: the TUI remains the
    plain-text reference — rich rendering must never change what the core
    emits.
- **Handoff notes.** Already done: nothing. Read first: Claude REA §7;
  plan §5 slice 3.2. Open questions: which output types get rich rendering
  first (diffs first — decide at build time).
- **Status:** deferred — Phase 3, with the desktop shell.

### DF-3.07 — Meta-agent: an agent that builds agents (Piece 4) — gated Phase 3+ experiment only
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §4 Piece 4.
  Extract `G-3` (as Piece 4). Also: plan §3.4 (Guards 1–3).
- **What it does.** Plain: an agent that writes new agents — new tools,
  new skills, new loop shapes — by itself, and tests whether they work.
  Technical: two distinct meanings, and the source is explicit about which
  is which: (a) an agent revising its own output (safe, evaluator–optimiser
  shape — this is DF-2.04, not this item); (b) a meta-agent writing new
  agents in code (ADAS / Meta Agent Search, ICLR 2025 — real research,
  expensive, unproven at production scale). This item is (b) only. The term
  "Graph Engineering" is new/informal (Steinberger's question ~18 July
  2026; Feng et al. survey arXiv:2608.21156, 21 Aug 2026, 35 authors,
  preprint, not peer-reviewed); the ideas are old (LangGraph Jan 2024,
  Anthropic workflows, state machines). Do not treat the Bilevel 5×
  headline as a promise (n=3, SD ±0.030, single benchmark, authors' own
  caveat). Do not confuse control-flow graphs with knowledge graphs.
- **Why deferred (and rejected for v1/Phase 2):** it breaks Guard 1 (seed
  verification — a meta-agent's output cannot be verified against the
  approved seed) and Guard 2 (frozen deterministic judge — a meta-agent
  that writes its own evaluator defeats the judge), it is expensive, and it
  collides with the ban on the loop writing the harness's own instructions
  (DF-6.11). Verdict in the source: "NO for v1 and Phase 2".
- **When scheduled:** gated Phase 3+ experiment only — bounded form, and
  only if Peter explicitly approves it as a new decision. Not a Phase 3
  commitment.
- **Implementation details (bounded form only, if ever approved).**
  - *Where it fits:* outside `defter-core`'s trusted paths — an experiment
    harness, not a core feature. Graph variants as *data* from a fixed node
    vocabulary, scored on frozen held-out tasks, staged proposals only,
    human adoption, no recursion.
  - *Build order:* (1) fixed node vocabulary (frozen before code);
    (2) variant generation as data only; (3) scoring on frozen held-out
    tasks; (4) staged proposals + human adoption. No step writes code into
    `defter-core`, the seed, the driver protocol, the permission policy, or
    the evaluator.
  - *Dependencies/crates:* none decided; Phase 1 stack only if built.
  - *Config surface:* experiment on/off (default off, explicit approval
    required). No secrets.
  - *Tests + acceptance:* boundary test (a meta-agent output can never
    land in `defter-core`/seed/driver/policy/evaluator without human
    adoption); no-recursion test (a generated agent cannot generate
    another agent). Acceptance: to be written if/when approved — at
    minimum, a generated variant must beat the frozen held-out baseline
    before a human even sees it.
  - *Must NOT break:* the shared guardrails, plus: Guards 1 and 2 above;
    no recursion anywhere.
- **Handoff notes.** Already done: nothing — correctly. Read first:
  `GRAPH_ENGINEERING.md` §4 Piece 4. Open questions: everything — this is
  a gated experiment, not a designed feature. Do not re-propose it as a
  Phase 1/2 item without new evidence.
- **Status:** **rejected for v1 and Phase 2; gated Phase 3+ experiment only**
  (bounded form, explicit approval required).

### DF-3.08 — Subagent cards + Lineage view
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 16). Extract `T3-16`.
- **What it does.** Plain: subagents show cards in the timeline and a
  Lineage view in thread details (elapsed time, model, effort, tools
  used). Technical: if/when DefterCode's agent loop delegates to
  subagents, the TUI shows each child as a card with elapsed time,
  model, tools used, and its approval requests inline in the parent.
  Until subagents exist, this is a display contract, not code.
- **Why deferred:** Phase 3 — needs the subagent loop shape first.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* TUI timeline + thread
  details. *Tests + acceptance:* a child's approval is still the parent
  session's approval, scoped to that session. *Must NOT break:*
  one-session approvals; terse by default.
- **Handoff notes.** Already done: `task` subagent tool (Phase 1, slice
  1.3). Read first: `T3_REA.md` §5 Rank 16.
- **Status:** deferred — Phase 3.

### DF-3.09 — Portable handoff / mid-thread provider switch (spec in Phase 2, implementation only if multi-provider lands)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 18). Extract `T3-18`.
- **What it does.** Plain: switching providers runs a budgeted handoff
  (default cap 16k tokens, tunable 1k–64k) prioritising the original
  request, recent turns and key command results; the newest prompt is
  never truncated; private reasoning/tool internals/attachments stay
  behind, with references for on-demand fetch of exact earlier turns.
  Technical: the import is the *handoff contract* — budgeted plain-text
  selection, never replay tool/reasoning state, newest prompt never
  truncated, on-demand fetch via a thread-reading tool. Write it as a
  spec now; implement only with multi-provider work.
- **Why deferred:** Phase 3 — only relevant if DefterCode ever gains a
  second provider.
- **When scheduled:** Phase 3 (spec in Phase 2).
- **Implementation details.** *Where it fits:* session store + provider
  layer. *Tests + acceptance:* handoff selection excludes secrets; the
  newest prompt is never truncated. *Must NOT break:* one global
  model-agnostic prompt (the handoff is context, not a new prompt);
  identity context but never secrets; driver protocol v1.0 (handoff must
  be expressible as ordinary context, not a protocol extension).
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 18. Open questions: the second provider itself (separate
  decision).
- **Status:** deferred — Phase 3 (spec Phase 2).

### DF-3.10 — Thread forking from a checkpoint + merge-back
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 19). Extract `T3-19`.
- **What it does.** Plain: fork any thread from its latest stable turn
  or an earlier checkpoint to try another approach without touching the
  original branch; later merge the context back into a related thread in
  the same project. Technical: session operation — fork a session at a
  checkpoint (new session, same worktree lineage or a new worktree) and
  optionally merge its context back. Builds directly on Rank 1
  checkpoints (DF-1.03).
- **Why deferred:** Phase 3 — needs checkpoints (Phase 1) and worktrees
  (Phase 2) solid first.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* session store +
  worktrees. *Tests + acceptance:* the original branch is untouched by
  the fork. *Must NOT break:* snapshot/rollback semantics; seed approval
  (a fork that creates files/branches needs approval); driver protocol
  v1.0.
- **Handoff notes.** Already done: checkpoints/rewind (Phase 1, slice
  1.10). Read first: `T3_REA.md` §5 Rank 19.
- **Status:** deferred — Phase 3.

### DF-3.11 — Issues page + link issue to session
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 20). Extract `T3-20`.
- **What it does.** Plain: browse issues across GitHub/GitLab/Azure/
  Forgejo/Linear, filter, save views, edit titles/labels/assignees,
  comment, and link an issue straight to a thread (agents can link/create
  issues). Technical: TUI issues view backed by the `gh` CLI / host auth
  already on the machine; linking an issue to a DefterCode session seeds
  the session with the issue as its task. Read-only browsing first;
  comments/edits behind explicit confirmation.
- **Why deferred:** Phase 3 — a host-integration surface, not core loop
  work.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* TUI issues view + host
  CLI. *Tests + acceptance:* creating/commenting on an issue needs
  approval (outward action). *Must NOT break:* seed approval; identity
  context but never secrets (host tokens stay in the host CLI, never in
  DefterCode storage).
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 20.
- **Status:** deferred — Phase 3.

### DF-3.12 — PR Watch (poll CI, wake the agent on failure/review/conflict)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 21). Extract `T3-21`.
- **What it does.** Plain: the server polls a linked PR (every 2 min,
  via the host's change watermark) and wakes the agent if a CI check
  fails/waits/passes, someone reviews or comments, the branch conflicts,
  or it drops from a merge queue; the thread stays Working until checks
  finish. Technical: session watch — after DF-2.24 opens a PR, the
  session can watch it and re-wake a coding agent on CI failure, review, or
  conflict, with the session held in Working until checks finish.
  Polling only, no webhooks required.
- **Why deferred:** Phase 3 — needs DF-2.24 (PR opening) first.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* session watch + host
  polling. *Tests + acceptance:* a watch that cannot reach the host must
  say so, never report "all green". *Must NOT break:* fail-closed rule;
  seed approval (waking the agent to act on a review still needs the
  user's go-ahead for the fix).
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 21.
- **Status:** deferred — Phase 3.

### DF-3.13 — PR Review Guides (agent-built reading-order tour)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 22). Extract `T3-22`.
- **What it does.** Plain: an agent inspects a PR diff in a temporary
  checkout and builds a reading-order tour; important design choices are
  flagged "Look closely", mechanical renames grouped last, every changed
  file accounted for; line selections become review comments and "Ask
  about this stop" opens a thread with that context loaded. Technical: a
  Agent-driven review mode for DefterCode — given a PR/branch, a coding agent
  produces a reading-order tour of the diff (in a temporary checkout,
  never the working tree) with "look closely" flags. Reuses the Rank 2
  diff scopes (DF-5.11) and Rank 3 line comments (DF-2.23).
- **Why deferred:** Phase 3 — a review mode on top of the diff surfaces.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* review mode + temporary
  checkout (read-only work). *Tests + acceptance:* every changed file
  accounted for in the tour. *Must NOT break:* terse by default (the
  tour is an on-demand review artifact, not chat output); permission
  policy.
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 22.
- **Status:** deferred — Phase 3.

### DF-3.14 — Scheduled tasks (run prompts on a cadence; fresh-session-per-run option)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 23). Extract `T3-23`.
- **What it does.** Plain: run prompts on a repeating schedule or once;
  each run lands in a new thread, one ongoing thread, or one thread with
  a fresh session each run; missed runs execute when the machine comes
  back. Technical: scheduled driver runs (local scheduler invoking the
  binary), with the fresh-session-per-run option to keep context bounded.
  The closest upstream analogue to the coding agent's own scheduled-driver pattern,
  implemented inside DefterCode's own scheduler rather than copied.
- **Why deferred:** Phase 3 — scheduling on top of the driver.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* local scheduler +
  driver runs. *Tests + acceptance:* a scheduled run's *scope* is
  approved once at creation; each run still cannot exceed its approved
  scope, and anything outside it needs a fresh approval. *Must NOT
  break:* seed approval; fail-closed rule; permission policy.
- **Handoff notes.** Already done: nothing (the coding agent's own scheduled
  driver is the pattern, not the implementation). Read first:
  `T3_REA.md` §5 Rank 23.
- **Status:** deferred — Phase 3.

### DF-3.15 — Durable Workflows (multi-stage, crash-recovering, human-approval pipelines); design only until Phase 3
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 24). Extract `T3-24`.
- **What it does.** Plain: scripted multi-stage jobs with plain code,
  human approvals, crash recovery, idempotent start keys, schedules,
  secret webhook paths, and issue/PR polling; finished steps persisted;
  failed code steps back off and retry, failed agent steps pause for the
  user. Technical: a later DefterCode workflow layer — named multi-stage
  runs (agent step → approval → agent step) with persisted step state
  and resume-after-crash. Written in Rust as part of the binary, not as
  a second scripting language.
- **Why deferred:** Phase 3 — a workflow layer on top of the agent loop.
- **When scheduled:** Phase 3 (design only until then).
- **Implementation details.** *Where it fits:* workflow layer in
  `defter-core`. *Tests + acceptance:* a crashed workflow resumes from
  the last persisted step, never re-runs a completed side effect.
  *Must NOT break:* driver protocol v1.0; one-session approvals (each
  approval step is scoped to its run); fail-closed rule.
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 24.
- **Status:** deferred — Phase 3 (design only until then).

### DF-3.16 — Multi-repo projects
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 26). Extract `T3-26`.
- **What it does.** Plain: one project/thread can span several repos
  (folder scan, external folders, workspace files, submodules); one
  worktree thread checks out a linked worktree per repo on the same
  branch; review/Git actions still run one repo at a time. Technical:
  session scope extended from one repo to a declared set of repos, with
  per-repo worktrees and per-repo diffs. Only after Rank 8 worktrees
  (DF-2.27) are solid.
- **Why deferred:** Phase 3 — needs worktrees solid first.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* session scope +
  worktrees. *Tests + acceptance:* snapshot/rollback per repo; a repo
  joins a session only by explicit approval, never by folder scan alone.
  *Must NOT break:* snapshot/rollback per repo; seed approval per repo;
  permission policy.
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 26.
- **Status:** deferred — Phase 3.

### DF-3.17 — Multiple accounts per provider + provider settings panel
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 27). Extract `T3-27`.
- **What it does.** Plain: settings list each provider's account status
  with enable/disable toggles, flag outdated CLIs with one-click update,
  and support multiple accounts per provider; ACP registry install with
  hash verification and native-session import. Technical: only if
  DefterCode gains multi-provider/multi-account support — a settings
  surface showing provider account status and toggles. No provider work
  is in scope before then.
- **Why deferred:** Phase 3 — gated on the multi-provider decision
  point (decide then whether this is built or rejected).
- **When scheduled:** Phase 3, only if multi-provider lands.
- **Implementation details.** *Where it fits:* settings surface.
  *Tests + acceptance:* account status display never exposes tokens.
  *Must NOT break:* identity context but never secrets; driver protocol
  v1.0.
- **Handoff notes.** Already done: nothing. Read first: `T3_REA.md` §5
  Rank 27.
- **Status:** deferred — Phase 3, gated on multi-provider.

### DF-3.18 — Outside agents over MCP + CLI scripting (MCP Phase 3; CLI scripting Phase 2 if cheap)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 25). Extract `T3-25`.
- **What it does.** Plain: an MCP endpoint lets outside agents drive
  threads via OAuth with a per-client permission cap and event
  subscriptions; a local CLI can start/send/show threads from shell
  scripts. Technical: DefterCode already has Mode B stdio JSON-RPC for
  A coding agent — the MCP endpoint is the *generalised* version of that idea.
  Import the CLI-scripting half first (a thin `defter thread
  start/send/show` wrapper over the existing driver protocol); the MCP
  half only if an outside-agent need is approved.
- **Why deferred:** Phase 3 for the MCP half; the CLI-scripting half is
  Phase 2 if cheap.
- **When scheduled:** Phase 3 (MCP); Phase 2 if cheap (CLI scripting).
- **Implementation details.** *Where it fits:* CLI wrapper over the
  driver protocol; MCP endpoint (separate). *Tests + acceptance:* Mode B
  stays the canonical driver interface; MCP must not become a second,
  divergent driver protocol. *Must NOT break:* frozen driver protocol
  v1.0; permission policy (per-client caps, default Read only);
  identity context but never secrets.
- **Handoff notes.** Already done: Mode B stdio JSON-RPC (Phase 1,
  slice 1.5). Read first: `T3_REA.md` §5 Rank 25.
- **Status:** deferred — Phase 3 (MCP); Phase 2 if cheap (CLI scripting).

### DF-3.19 — Webhook automations with untrusted-data tagging (webhook triggers Phase 3; marking Phase 2)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 28). Extract `T3-28`.
- **What it does.** Plain: webhook-triggered runs with signature
  verification, field filters, dedup keys, burst coalescing, offline
  buffering; templated values reach the agent wrapped in untrusted-data
  tags with `$`/`@`/leading `/` neutralised so webhook text cannot
  trigger skills or slash commands. Technical: the *tagging pattern* is
  the import, not webhooks themselves — any untrusted text entering
  DefterCode (webhook, pasted content, tool output) should be
  wrapped/marked as untrusted data and must not be able to trigger
  skills, commands, or approvals. Apply the pattern to existing inputs
  in Phase 2 (DF-2.36); webhook triggers themselves are Phase 3, if ever.
- **Why deferred:** Phase 3 for webhook triggers; the marking pattern
  is Phase 2.
- **When scheduled:** Phase 3 (triggers, if ever); Phase 2 (marking).
- **Implementation details.** *Where it fits:* loop input handling.
  *Tests + acceptance:* untrusted text wrapped/marked as data cannot
  trigger a skill, command, or approval. *Must NOT break:* fail-closed
  rule; permission policy; one global model-agnostic prompt (untrusted
  text is data, never instructions — the prompt-injection guard,
  enforced in the loop, not just displayed).
- **Handoff notes.** Already done: injection scan + flag (Phase 1, slice
  1.1b). Read first: `T3_REA.md` §5 Rank 28.
- **Status:** deferred — Phase 3 (triggers); marking Phase 2 (DF-2.36).


### DF-3.20 — Marketplace Git mechanics (local/Git marketplace, ref + sparse checkout, upgrade)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N11; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.3). Extract `BA-X-N11`.
- **What it does.** Plain: add a plugin marketplace from a local
  path or a Git repository, pin it to a ref, check out only the paths
  needed, and refresh it later. Technical: add a local or Git
  marketplace with a ref and a sparse-checkout path; refresh
  configured Git marketplace snapshots (upgrade). The command shape is
  the import; the remote marketplace itself stays out (Phase 3
  file-based extensions only).
- **Why deferred:** Phase 3 — plugins/extensions are Phase 3, and
  only file-based if Peter asks; Git marketplace mechanics are the
  depth on top of that.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* plugins/extensions.
  *Build order:* (1) file-based extensions (Phase 3, if Peter asks);
  (2) local marketplace add; (3) Git marketplace add (ref + sparse
  checkout); (4) upgrade/refresh. *Dependencies / crates:* Git
  access — prefer the system Git over a re-implemented Git stack, per
  the audit's dependency-budget lesson (no pure-Rust Git
  re-implementation in the binary). *Config surface:* marketplace
  list (source, ref, sparse path). *Tests + acceptance:* a local
  marketplace adds and lists; a Git marketplace checks out only the
  sparse path at the pinned ref; upgrade refreshes the snapshot to
  the ref's current state. *Must NOT break:* the Phase 3 rule —
  file-based extensions only if Peter asks; no remote marketplace
  (the remote form stays out); the ≤15 MB discipline (no Git stack
  compiled in).
- **Handoff notes.** Already done: nothing (depends on Phase 3
  extensions). Read first: the audit report §2.5 N11 and DF-5.05
  (plugin marketplace — file-based only if Peter asks).
- **Status:** deferred — Phase 3.

### DF-3.21 — Plugin list filters (available-only, by marketplace)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N12; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.3). Extract `BA-X-N12`.
- **What it does.** Plain: narrow the plugin list — show only
  plugins that are available but not yet installed, and filter the
  list by marketplace. Technical: list filters on the plugin list
  (available-only; by marketplace). Small and user-facing; pairs with
  DF-3.20.
- **Why deferred:** Phase 3 — plugins/extensions are Phase 3; list
  filters are the small depth on top of the marketplace mechanics.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* plugins/extensions.
  *Build order:* (1) plugin list (Phase 3); (2) available-only
  filter; (3) by-marketplace filter. *Dependencies / crates:* none
  new. *Config surface:* none new (flags only). *Tests +
  acceptance:* available-only lists exactly the not-yet-installed
  plugins; by-marketplace lists exactly that marketplace's plugins;
  the unfiltered list is unchanged. *Must NOT break:* the Phase 3
  rule — file-based extensions only if Peter asks.
- **Handoff notes.** Already done: nothing (depends on DF-3.20 /
  Phase 3 extensions). Read first: the audit report §2.5 N12.
- **Status:** deferred — Phase 3.

### DF-3.22 — Remote machines: add / list / remove / update a worker (BA-O-1)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N1. Extract `BA-O-1`.
- **What it does.** Plain: Peter can register a second machine with the harness, list registered machines, remove them, and push worker updates to them. Technical: a one-time join string printed from the new machine registers it; the machine list shows identity, online state, and worker version; removal stops the machine receiving work; worker update targets all machines or one, to a named version, optionally forcing past running commands/port forwards and waiting until each machine reconnects on the new version.
- **Why deferred:** Phase 3, conditional on Peter asking — this is a bigger ask than the optional local-only daemon (Peter's decision, 3 Dec 2026 ~20:56 WAT, covers local-only; remote machines cross that line). The transport cost must also be priced before approval: the comparator's shipped transport for this is a 20 MB peer-to-peer networking library (audit §1.6) — any DefterCode version must price its transport first, per the per-library budget lesson (any native dependency over ~2 MB needs a written justification, audit §3.6).
- **When scheduled:** Phase 3, conditional on Peter asking.
- **Implementation details.** *Where it fits:* `defter-gateway` remote-execution substrate (D13/D14 family). *Build order:* (1) add/list/remove; (2) worker update with wait-for-reconnect. *Dependencies/crates:* transport library chosen at design time, with a written justification if over ~2 MB. *Config surface:* registered machines; per-machine worker version; update policy (all vs one). *Tests + acceptance:* a new machine joins with the one-time string and appears in the list; removing it stops it receiving work; a worker update lands and the machine reconnects on the new version, or the wait reports failure. *Must NOT break:* local-only default — no machine is reachable from outside Peter's network unless he explicitly asks; permission policy; no orphaned worker after removal.
- **Handoff notes.** Already done: nothing (remote execution substrate D13/D14 is the family; the daemon decision is the gate). Read first: audit §2.4 N1 and §1.6 (transport cost).
- **Status:** proposed — not approved.

### DF-3.23 — Tool-reliability statistics: per-tool success/failure (BA-O-5)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N5. Extract `BA-O-5`.
- **What it does.** Plain: alongside usage totals (tokens, cost, per-model), the statistics command breaks down reliability per tool — how often each tool succeeded, failed, or was interrupted — so Peter learns which tool is flaky, not just which model is expensive. Technical: a per-tool reliability cut of the usage records, with row limits, JSON output, and day/year/lifetime/project filters; the output contains no prompt text or file contents.
- **Why deferred:** Phase 3 — extends usage tracking (O25/E10); the reliability cut is the new slice and follows after usage tracking proves out.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` usage/stats. *Build order:* single slice — per-tool counts on top of existing usage records. *Dependencies/crates:* none new. *Config surface:* none (filters/limits are per-invocation flags). *Tests + acceptance:* every tool call contributes to its tool's counts; the output contains no prompt text or file contents; JSON output parses and matches the table. *Must NOT break:* usage tracking (O25/E10) behaviour; no prompt or file contents in any stats output.
- **Handoff notes.** Already done: usage tracking O25/E10 (Phase 1 family). Read first: audit §2.4 N5. Gaps: the audit does not pin the exact reliability fields beyond success/failure/interrupted — the builder confirms the field set at design time.
- **Status:** proposed — not approved.

### DF-3.24 — Plugin update checking (BA-O-11)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N11. Extract `BA-O-11`.
- **What it does.** Plain: the plugin manager can check installed package plugins for available updates and update them, separately from installing or removing. Technical: a check command that reports available updates without changing anything; an update command that updates only the named plugin and reports what changed; a plugin with no update reports "up to date".
- **Why deferred:** Phase 3 — extends plugin management (O14/E13); update-checking is the new slice and follows after install/remove prove out.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* plugins. *Build order:* (1) check (read-only); (2) update. *Dependencies/crates:* none new. *Config surface:* none (per-invocation; update source is the plugin's own package origin). *Tests + acceptance:* check reports updates without changing anything; update changes only the named plugin; a plugin with no update reports "up to date". *Must NOT break:* plugin loading (O14) behaviour; no silent installs — checking never installs.
- **Handoff notes.** Already done: plugin management O14/E13 (install/remove/list). Read first: audit §2.4 N11.
- **Status:** proposed — not approved.

### DF-3.25 — Command wizard mode (BA-O-14)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N14. Extract `BA-O-14`.
- **What it does.** Plain: a global flag that starts a command in a guided, step-by-step mode — asking for each value instead of requiring all flags up front — for the commands Peter runs rarely (pairing, machine setup, auth). Technical: a wizard wrapper over the CLI that gathers every value the flag form takes interactively and produces the same result as the flag form, running no side effect before its final confirmation.
- **Why deferred:** Phase 3 — polish; cheap, but only after the commands it guides exist.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter` CLI. *Build order:* single slice — wizard wrapper, applied first to the rarely-run commands (pairing, machine setup, auth). *Dependencies/crates:* none new. *Config surface:* none (per-invocation flag). *Tests + acceptance:* every value the flag form takes can be supplied through the wizard; the wizard never runs a side effect before its final confirmation. *Must NOT break:* flag-form behaviour unchanged; no side effect without confirmation.
- **Handoff notes.** Already done: nothing (depends on the guided commands existing). Read first: audit §2.4 N14.
- **Status:** proposed — not approved.

### DF-3.26 — Web terminal: terminal emulator inside the browser client (BA-O-15)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N15. Extract `BA-O-15`.
- **What it does.** Plain: the browser client embeds a terminal emulator, so Peter can run a shell in the same browser tab as the session — the web counterpart of the persistent terminal the CLI already has. Technical: a browser-embedded terminal session backed by the same persistent-terminal capability as the CLI, rendered in the browser tab; every shell command goes through the same permission policy as the CLI shell tool.
- **Why deferred:** Phase 3, conditional on DF-4.01 (web UI) ever being built — no web UI, no web terminal. Cost note (audit §1.5 / synthesis §7.5 item 3): any web UI must be a separate download, never embedded in the core binary, and document skills must be priced with their ~17.5 MB WASM+fonts cost — the web-terminal slice is priced inside that web-UI envelope, not on top of the core binary.
- **When scheduled:** Phase 3, conditional on DF-4.01.
- **Implementation details.** *Where it fits:* web UI / PTY. *Build order:* after DF-4.01 lands — (1) terminal session in the browser tab; (2) permission-policy parity with the CLI shell tool. *Dependencies/crates:* terminal-emulator module for the browser (chosen at design time; the comparator's was ~326 KB — DefterCode's must be priced before approval). *Config surface:* none new (inherits the shell tool's permission policy). *Tests + acceptance:* a shell started in the browser survives the session; it goes through the same permission policy as the CLI shell tool. *Must NOT break:* permission policy; core binary size gate (web UI is a separate download, never embedded); fail-closed rule.
- **Handoff notes.** Already done: persistent terminal capability in the CLI (the counterpart this mirrors). Read first: audit §2.4 N15 and §1.5 (inner web archive).
- **Status:** proposed — not approved.

### DF-3.27 — Progressive-web-app shape for the web client (BA-O-17)
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N17. Extract `BA-O-17`.
- **What it does.** Plain: the web client can be installed as an app on a phone or desktop and work with a cached shell. Technical: a service worker, a web manifest, and install icons shipped with the web client, so a browser visit offers installation; the service worker never serves a stale session view as if it were live.
- **Why deferred:** Phase 3, conditional on DF-4.01 (web UI) — DF-4.01 covers serving the workspace in a browser tab, not installability; this is the installability slice on top of it. Cost note (audit §1.5 / synthesis §7.5 item 3): any web UI must be a separate download, never embedded in the core binary — this slice rides inside that separate download.
- **When scheduled:** Phase 3, conditional on DF-4.01.
- **Implementation details.** *Where it fits:* web UI. *Build order:* after DF-4.01 lands — (1) manifest + install icons; (2) service worker with the stale-view guard. *Dependencies/crates:* none new. *Config surface:* none (install is a browser-side offer). *Tests + acceptance:* the client installs from the browser; the service worker never serves a stale session view as if it were live. *Must NOT break:* core binary size gate (web UI is a separate download); session-view freshness; driver protocol v1.0.
- **Handoff notes.** Already done: nothing (depends on DF-4.01). Read first: audit §2.4 N17 and §1.5 (service worker + manifest evidence).
- **Status:** proposed — not approved.

### DF-3.28 — CLI-to-desktop handoff (open the session in the desktop app)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N3; §3.3 flag census). Extract `BA-C-N3`.
- **What it does.** Plain: from the terminal, Peter can open the
  current session in the DefterCode desktop app instead of the
  terminal — same session, same history, new surface. Technical: a
  CLI flag that hands the session id to the desktop; works with
  resume/continue to pick the session. The desktop shows the same
  session history as the terminal, and edits in one surface are
  visible in the other (shared store).
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04) to
  exist first; there is nothing to hand off to until then.
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (Tauri, DF-3.04) + a CLI flag that hands the session id to it.
  *Build order:* (1) DF-3.04 desktop shell + shared session store;
  (2) handoff flag; (3) cross-surface visibility. *Dependencies/crates:*
  none named in the audit — desktop shell only. *Config surface:*
  none. *Tests + acceptance:* the desktop shows the same session
  history as the terminal; edits in one surface are visible in the
  other. *Must NOT break:* session identity (one session, one id);
  the shared store as the single source of truth; the desktop shell
  must not become a second session store.
- **Handoff notes.** Already done: nothing (depends on DF-3.04).
  Read first: audit §5 N3.
  **Conflict (updates audit R-23, 3 Dec 2026):** the audit rejects this
  handoff — a live handoff is a second session surface that must stay in
  sync, with its own skew; version skew is answered by the session-store
  migration discipline (dry-run + explicit `--apply`), not a handoff.
  Same shape as R-01/Q7 (computer-use), which Peter resolved by keeping
  the proposed item. Do NOT correct this entry on the strength of the
  audit alone — Peter decides; this entry stands as proposed until he
  does. Extract `UP-R-23`.
- **Status:** deferred — Phase 3. **CONFLICT with updates-audit R-23
  (rejected) — Peter to decide.**

### DF-3.29 — IDE auto-connect
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N4; §3.3 flag census). Extract `BA-C-N4`.
- **What it does.** Plain: on startup, DefterCode automatically
  connects to Peter's IDE when exactly one valid IDE is available, so
  the agent and the editor share context. Technical: auto-detection
  with a strict rule — one IDE open means connect without prompting;
  zero or two means start unconnected and say so. This row is the
  concrete auto-connect behaviour; DF-5.07 (ACP client / editor
  integration) is the protocol it sits on.
- **Why deferred:** Phase 3 — needs the editor-integration protocol
  (DF-5.07) and the Phase 3 client surface; auto-connect without a
  protocol to connect over is nothing.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* Phase 3 clients
  (nearest neighbour: DF-5.07 ACP client / editor integration).
  *Build order:* (1) DF-5.07 protocol; (2) auto-detect + connect rule;
  (3) unconnected-with-reason path. *Dependencies/crates:* none named
  in the audit — protocol first. *Config surface:* auto-connect
  on/off (default to be decided at design time); no IDE credentials
  in files. *Tests + acceptance:* with one IDE open, the session
  connects without prompting; with zero or two, it starts unconnected
  and says so. *Must NOT break:* the fail-closed rule (never connect
  to an ambiguous IDE); the editor protocol (DF-5.07) as the only
  connection path; no silent connection.
- **Handoff notes.** Already done: nothing (depends on DF-5.07).
  Read first: audit §5 N4.
- **Status:** deferred — Phase 3.

### DF-3.30 — Notebook-edit tool
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N8; §3.1 tool census). Extract `BA-C-N8`.
- **What it does.** Plain: a tool that edits notebook documents
  (cell-based: code cells, text cells, outputs) instead of treating
  them as flat text — insert, replace, and delete cells, and run a
  cell. Technical: a new `defter-core` tool taking a notebook path +
  cell operations, returning the edited notebook at cell level; running
  a cell records its output in place. Notebooks are a distinct
  document model, not a text edit — the tool must understand cells.
- **Why deferred:** Phase 3 — after the Phase 1 tool set proves out;
  notebooks are a distinct document model and a new tool surface, not
  a Phase 1 edit variant.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` tools
  (new tool, same tool-definition discipline: description ≤500 chars,
  schema, behavioural test). *Build order:* (1) notebook cell model
  (read/parse); (2) insert/replace/delete cells; (3) run-a-cell with
  output recorded in place. *Dependencies/crates:* none named in the
  audit — choose at build time, pin and record; a notebook-format
  library must be priced with the tool, not hidden. *Config surface:*
  none. *Tests + acceptance:* editing one cell leaves all other cells
  byte-identical; running a cell records its output in place.
  *Must NOT break:* the tool-definition discipline; the permission
  policy (running a cell is execution, gated like any other run);
  flat-text tools must not be used to mangle notebooks.
- **Handoff notes.** Already done: nothing (Phase 1 read/write/edit
  tools are flat-text). Read first: audit §5 N8, §3.1.
- **Status:** deferred — Phase 3.

### DF-3.31 — Design skills as original content (frontend-design, design-system draft)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N9; §3.8 bundled-skill
  inventory — names + sizes only, contents never read). Extract `BA-C-N9`.
- **What it does.** Plain: two skill files DefterCode writes itself,
  in its own words, for Peter — one that guides front-end design work
  (layout, components, visual judgement) and one that guides drafting
  a design system (tokens, components, usage rules). Technical: they
  are *content*, not code, loaded like any other skill (`skills/`,
  not compiled into the binary), and applied when Peter asks for
  design work.
- **Why deferred:** Phase 3, only if Peter asks — design work is not
  Peter's Phase 1 coding use, and there is no Phase 1 need for design
  guidance.
- **When scheduled:** Phase 3, only if Peter asks.
- **Implementation details.** *Where it fits:* `skills/` content
  (not compiled into the binary). *Build order:* (1) front-end design
  skill, written from scratch in DefterCode's own wordings; (2) design
  system draft skill, likewise. *Dependencies/crates:* none.
  *Config surface:* none (skills load by name). *Tests + acceptance:*
  each skill loads by name, stays within the skill size cap, and
  produces design output consistent with its own guidance.
  *Must NOT break:* the clean-room rule — **the skills must be
  written from scratch in DefterCode's own wordings; no skill text is
  copied from any reference** (the audit read names + sizes only, and
  the contents were never read); the skill size cap; skills stay
  content, never compiled into the binary.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N9.
  Document skills stay under DF-5.09 / R5; these two are the design
  half the prior lists never named.
- **Status:** deferred — Phase 3.

### DF-3.32 — Embedded code editor with workers (desktop)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N11; §3.6 worker inventory;
  §3.7 window inventory). Extract `BA-C-N11`.
- **What it does.** Plain: the Phase 3 desktop embeds a code editor
  (editing, language-aware highlighting, JSON language support) whose
  heavy work runs in named workers — editor worker, JSON worker,
  regex/tokeniser workers — never in the UI thread. Technical: open a
  file to view/edit; the buffer lives in the UI while the workers do
  the heavy work; killing an editor worker restarts it without losing
  the buffer.
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04); the
  editor is a desktop surface, not core.
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (Tauri, DF-3.04). *Build order:* (1) editor surface in the desktop;
  (2) named workers (editor, JSON, regex/tokeniser) in the F19
  pattern; (3) worker-restart-without-buffer-loss. *Dependencies/crates:*
  none named in the audit — choose at build time, pin and record, and
  price the editor's weight with the feature. *Config surface:* none
  named. *Tests + acceptance:* opening a large file does not block
  the UI; killing an editor worker restarts it without losing the
  buffer. *Must NOT break:* the size discipline — **DefterCode's
  editor must be scoped to the editor alone, not a second web app**
  (the reference ships its editor inside a 224 MB web shell; that
  shape is rejected by the audit's no-second-application gate);
  the worker pattern (F19); the desktop shell (DF-3.04) as the only
  window host.
- **Handoff notes.** Already done: nothing (depends on DF-3.04).
  Read first: audit §5 N11, §3.6. DF-3.36 (syntax-highlight worker)
  is part of this editor, listed separately because the reference
  ships it as a distinct worker pair.
- **Status:** deferred — Phase 3.

### DF-3.33 — Find-in-page (desktop shell)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N13; §3.7 window inventory).
  Extract `BA-C-N13`.
- **What it does.** Plain: in the desktop app, Peter can search for
  text inside the currently displayed page/panel and jump between
  matches. Technical: a search string in, match positions out,
  navigable (next/previous moves between them).
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04); a
  small feature, but there is no desktop page to search until the
  desktop exists.
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* Phase 3 desktop shell
  (DF-3.04). *Build order:* (1) find input on the current page/panel;
  (2) match navigation (next/previous). *Dependencies/crates:* none.
  *Config surface:* none. *Tests + acceptance:* a search finds all
  visible matches; next/previous moves between them. *Must NOT break:*
  the size discipline — the reference dedicates a 2.3 MB renderer to
  this; DefterCode's should be a fraction of that; the desktop shell
  as the only window host.
- **Handoff notes.** Already done: nothing (depends on DF-3.04).
  Read first: audit §5 N13. The regex-find worker in the reference
  is this feature's engine, not a separate feature.
- **Status:** deferred — Phase 3.

### DF-3.34 — Companion quick window + device-pairing flow (desktop)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N14; §3.7 window inventory).
  Extract `BA-C-N14`.
- **What it does.** Plain: a small companion window for quick access
  (ask a short question without opening the full app), plus a
  device-pairing flow that links a second device/screen to the desktop
  by a short code (pinning). Technical: quick question in, quick
  answer out, without opening the main window; pairing with the
  correct code links the device, and with a wrong code refuses.
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04); the
  pairing flow is also unverified (see Handoff notes), so it cannot
  be designed yet.
- **When scheduled:** Phase 3, with DF-3.04 — after runtime
  verification of the pairing flow (see below).
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (DF-3.04). *Build order:* (1) runtime verification of the pairing
  flow (live run — see Handoff notes); (2) quick window; (3) pairing
  flow as verified. *Dependencies/crates:* none named in the audit.
  *Config surface:* pairing code entry; no device credentials stored
  in files. *Tests + acceptance:* the quick window answers without
  opening the main window; pairing with the correct code links the
  device and with a wrong code refuses. *Must NOT break:* the
  fail-closed rule (a wrong code never links); the desktop shell as
  the only window host; no device is linked without Peter's explicit
  pairing action.
- **Handoff notes.** Already done: nothing. Read first: audit §5 N14,
  §3.7. ⚠️ **Gaps / inference flag:** this row is **inferred from
  file names plus IPC message-name stems (pairing prompt, pin
  submission) — the behaviour was not observed running** (the desktop
  was unpacked, never installed or run). The pairing flow needs
  **runtime verification before design**: if the Phase 3 coordinator
  finds the pairing flow is something else (e.g. account pairing, not
  device pairing), rewrite this row from the corrected understanding;
  **do not build the inferred version blind.**
- **Status:** deferred — Phase 3.

### DF-3.35 — Desktop settings window
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N15; §3.7 window inventory).
  Extract `BA-C-N15`.
- **What it does.** Plain: a dedicated window in the desktop app for
  viewing and changing DefterCode's settings (config template),
  rather than editing config files by hand. Technical: setting changes
  in the window are validated and written to the same config file the
  CLI reads; an invalid value is refused with the reason named.
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04) and
  the Phase 1/2 config files it edits.
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (DF-3.04). *Build order:* (1) DF-3.04 desktop shell; (2) settings
  window bound to the CLI config file; (3) validation + refusal
  reasons. *Dependencies/crates:* none named in the audit.
  *Config surface:* the window edits the existing config file — it
  adds no new config surface of its own. *Tests + acceptance:* a
  change made in the window takes effect and is written to the same
  config file the CLI reads; an invalid value is refused with the
  reason named. *Must NOT break:* config-file authority (one file,
  two surfaces — window and CLI must never diverge); the fail-closed
  rule (an invalid value never lands).
- **Handoff notes.** Already done: nothing (depends on DF-3.04 and
  the config files). Read first: audit §5 N15.
- **Status:** deferred — Phase 3.

### DF-3.36 — Syntax-highlight worker (desktop editor)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N18; §3.6 worker inventory).
  Extract `BA-C-N18`.
- **What it does.** Plain: syntax highlighting for the embedded
  editor runs in its own worker (with a fast path for large files),
  so highlighting a large file never blocks editing. Technical: file
  text + language in, highlighted ranges out; the worker restarts
  cleanly if killed. Part of DF-3.32's editor; listed separately
  because the reference ships it as a distinct worker pair — the
  split is the finding.
- **Why deferred:** Phase 3 — part of the desktop editor (DF-3.32);
  it lands with the editor, not before it.
- **When scheduled:** Phase 3, with DF-3.32.
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (part of DF-3.32's editor). *Build order:* with DF-3.32 — worker
  first, then the fast path for large files. *Dependencies/crates:*
  none named in the audit; a highlighting engine / fast path is
  chosen at build time, pinned and recorded, and priced with the
  feature. *Config surface:* none named. *Tests + acceptance:*
  highlighting a 10k-line file leaves typing responsive; the worker
  restarts cleanly if killed. *Must NOT break:* the worker pattern
  (F19); the editor buffer (a worker restart never loses it); the
  size discipline — the reference's highlight worker pair is ~1.6 MB
  inside a 224 MB shell; DefterCode's is scoped to highlighting
  alone.
- **Handoff notes.** Already done: nothing (depends on DF-3.32).
  Read first: audit §5 N18, §3.6.
- **Status:** deferred — Phase 3.

### DF-3.37 — Preview-refusal / policy worker (desktop)
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N19; §3.6 worker inventory).
  Extract `BA-C-N19`.
- **What it does.** Plain: decisions about whether a preview may be
  shown (policy / refusal) run in their own worker, separate from the
  UI thread and from the renderer — so a refused preview is a policy
  verdict, not a render failure, and the verdict is logged.
  Technical: preview request in, allow / refuse-with-reason out; a
  refused preview renders a refusal notice naming the policy reason,
  never a blank panel; the verdict appears in the log.
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04) and
  its preview surface; a policy worker with no preview to judge is
  nothing.
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* Phase 3 desktop
  (DF-3.04). *Build order:* (1) preview surface in the desktop;
  (2) policy worker (allow / refuse-with-reason); (3) refusal notice
  + log verdict. *Dependencies/crates:* none named in the audit.
  *Config surface:* the preview policy rules (shape to be fixed when
  the desktop preview is designed). *Tests + acceptance:* a refused
  preview renders a refusal notice naming the policy reason, never a
  blank panel; the verdict appears in the log. *Must NOT break:* the
  permission / policy surface (a refusal is a policy decision, logged
  as one); the worker pattern (F19); a refused preview must never
  look like a crash or a blank failure.
- **Handoff notes.** Already done: nothing (depends on DF-3.04).
  Read first: audit §5 N19, §3.6.
- **Status:** deferred — Phase 3.
### DF-3.38 — Typed artifact contracts (REA follow-up E1)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E1).
- **What it does.** Plain: rendered outputs in the desktop app are declared by a typed contract — schema version, key, title, description, capability list, payload — and the renderer refuses unknown keys and validates first. Technical: an artifact contract type (schema version, key, title, description, capabilities, payload); the renderer validates the payload against the contract before rendering and refuses any unknown key.
- **Why deferred:** Phase 3 — needs the desktop shell (DF-3.04).
- **When scheduled:** Phase 3, with DF-3.04.
- **Implementation details.** *Where it fits:* desktop renderer (DF-3.04/DF-3.06). *Build order:* (1) contract type; (2) renderer validation; (3) unknown-key refusal. *Dependencies/crates:* none new (serde from the existing stack). *Config surface:* none. *Tests + acceptance:* a valid contract renders; an unknown key is refused with the key named; an invalid payload fails validation before any rendering. *Must NOT break:* the driver contract (artifact contracts are a renderer concern, never a driver verb).
- **Handoff notes.** Read first: follow-up §6.3 E1. Related: DF-2.38 (protocol code generation — typed client bindings + JSON Schema from the binary; a different contract); DF-3.06 (rich rendered output — the renderer this entry constrains). Gaps: the follow-up does not enumerate DefterCode's artifact keys — the builder defines them at design time.
- **Status:** deferred — Phase 3.

### DF-3.39 — Screen-reader-friendly output (REA follow-up E2)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E2).
- **What it does.** Plain: a rendering mode that emits flat text with no decorative borders or animations, so a screen reader reads it cleanly. Technical: a flat-text output mode (no borders, no animation, no decorative characters) available in the desktop app and the TUI; selected per session, not per message.
- **Why deferred:** Phase 3 — a rendering mode for the desktop app (and the TUI, if cheap).
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* desktop renderer + TUI output. *Build order:* (1) flat-text mode; (2) per-session selection. *Dependencies/crates:* none new. *Config surface:* output mode (default at design time). *Tests + acceptance:* in flat-text mode the output contains no decorative borders or animation markers; a screen reader receives the content in reading order. *Must NOT break:* terse by default (flat text is not verbose text — same content, fewer decorations).
- **Handoff notes.** Read first: follow-up §6.3 E2. Gaps: the follow-up does not specify how flat-text mode is selected — the builder defines the flag/setting at design time.
- **Status:** deferred — Phase 3.

### DF-3.40 — Local multi-agent code review (REA follow-up E3)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E3).
- **What it does.** Plain: review the current branch (or a PR, or a base branch) using only local agents, with findings that cite file and line. Technical: a review entry point (branch / PR / base branch) that runs the review across local agents only — no remote service, no cloud — and reports findings with file and line citations.
- **Why deferred:** Phase 3 — needs the local agent machinery (agent teams, DF-2.15) and the review surfaces (C19, DF-5.11) settled.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* review mode (C19/DF-5.11) + agent teams (DF-2.15). *Build order:* (1) review entry point on the current branch; (2) PR / base-branch targets; (3) multi-agent fan-out with citations. *Dependencies/crates:* none new. *Config surface:* review target (branch / PR / base). *Tests + acceptance:* a review of a branch with a known defect finds it with the right file and line; no network call leaves the machine during the review; a review never writes code. *Must NOT break:* the permission policy (review is read-only — a finding never becomes an edit on its own); the local-first rule (DF-6.30 rejects the cloud variant of this same review).
- **Handoff notes.** Read first: follow-up §6.3 E3. Related: C19 (non-interactive code-review mode — the single review entry point, proposed Phase 1.5); DF-6.30 (cloud variant of multi-agent review — rejected; this entry is the local form only); DF-2.15 (agent teams). Gaps: the follow-up does not specify how many agents or how findings merge — the builder defines both at design time.
- **Status:** deferred — Phase 3.

### DF-3.41 — One typed protocol, many front-ends (in-process, no daemon) (REA follow-up E4)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E4); OpenCode O19.
- **What it does.** Plain: one typed protocol serves every surface of DefterCode — the TUI, the driver, the one-shot runner, and anything later — inside the single process, with no daemon in between. Technical: a single typed protocol (typed messages, typed results) shared by all front-ends in-process; a front-end speaks the protocol, never the loop's internals directly.
- **Why deferred:** Phase 3 — a unification of surfaces that are separate today; the protocol is the foundation the Phase 3 ACP server (E5) and desktop front-ends sit on.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` protocol layer (new) + TUI + driver + one-shot runner as front-ends. *Build order:* (1) protocol types (messages + results); (2) driver as a front-end on it; (3) TUI as a front-end on it; (4) one-shot runner as a front-end on it. *Dependencies/crates:* none new (serde from the existing stack). *Config surface:* none. *Tests + acceptance:* the TUI, the driver, and the one-shot runner all drive the same typed protocol (a behaviour reachable through one front-end is reachable through the others where it applies); no front-end reaches past the protocol into the loop's internals; the protocol has no daemon dependency. *Must NOT break:* the frozen driver contract v1.0 (the protocol carries it, never changes it silently — plan §8.4 G-16); one binary, one job (the protocol is in-process, never a second service).
- **Handoff notes.** Read first: follow-up §6.3 E4. Related: E5 (ACP server — the client-facing surface on this protocol); DF-5.06 (MCP server mode — a different protocol, not this entry); DF-5.07 (ACP client — the client side). Correction: the doc's DF-2.56 handoff ("Already done: typed protocol E4/O19 (Phase 1 family)") was wrong — the driver protocol exists (slice 1.5, JSON-RPC) but it does NOT serve the TUI; the TUI drives the loop via `AgentEvent` and the one-shot runner drives it directly, so today there are three interfaces, not one typed protocol; corrected at assembly. Gaps: the follow-up does not specify the protocol's message set — the builder derives it from the three front-ends' actual needs at design time.
- **Status:** deferred — Phase 3.

### DF-3.42 — Agent Client Protocol server (REA follow-up E5)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E5).
- **What it does.** Plain: DefterCode speaks the Agent Client Protocol so third-party clients (editors and the like) can drive it. Technical: an ACP server surface on the typed protocol (E4), speaking the protocol's session/prompt/tool-call exchange so an ACP client can start a session, send prompts, and receive results.
- **Why deferred:** Phase 3 — needs the typed protocol (E4) and the driver contract settled; a client-facing protocol surface, not core loop work.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` protocol layer (server side of E4). *Build order:* (1) ACP session/prompt exchange; (2) tool-call/result exchange; (3) client compatibility check against a real ACP client. *Dependencies/crates:* none new named here (the protocol stack from E4). *Config surface:* ACP server on/off (default off); listen address (localhost by default). *Tests + acceptance:* a third-party ACP client drives a session end to end; an ACP-only behaviour needs no driver change (plan §8.4 G-16 clarification); the server never starts unless Peter enables it. *Must NOT break:* the driver contract (the ACP server is a second front-end on the same protocol, never a second driver); the permission policy (an ACP client is gated exactly like the TUI); one binary, one job (the server is a front-end, not a second core).
- **Handoff notes.** Read first: follow-up §6.3 E5. Related: DF-5.07 (ACP client / editor integration beyond the driver — the client side; this entry is the server side); DF-5.06 (MCP server mode — a different protocol, not this entry); plan §8.4 G-16 (driver protocol never changed silently; ACP-server-only behaviour needs no driver change). Gaps: the follow-up does not specify which ACP version — the builder pins it at design time from the protocol's own specification.
- **Status:** deferred — Phase 3.

### DF-3.43 — Minimal UI alongside the full TUI (REA follow-up E6)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E6); OpenCode O21.
- **What it does.** Plain: alongside the full-screen TUI, DefterCode offers a minimal interface — the same session and the same work, with far less on screen — for Peter when he wants the loop without the full TUI. Technical: a minimal UI surface over the same session and loop as the full TUI; same commands and results, minimal presentation.
- **Why deferred:** Phase 3 — a second interface on top of the Phase 1 TUI; the full TUI comes first.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* a second UI surface over `defter-core` (alongside `defter-tui`). *Build order:* (1) minimal surface over the same session/loop; (2) parity check against the full TUI (same commands, same results). *Dependencies/crates:* none new named here. *Config surface:* UI selection (full / minimal). *Tests + acceptance:* a task completed in the minimal UI produces the same session record as the same task in the full TUI; the minimal UI shows strictly less chrome, never less information about the work. *Must NOT break:* the permission policy (the minimal UI asks exactly as the full TUI does); terse by default; the 15 MB size target (a second render path must stay lean — DF-7.22 inline TUI mode is the related Phase 1.5 question, not this entry).
- **Handoff notes.** Read first: follow-up §6.3 E6. Related: DF-7.22 (inline TUI mode — a second render path, proposed Phase 1.5; adjacent, not this entry). Correction: the doc's DF-2.55 handoff ("Already done: … minimal UI (O21/E6)") was wrong — no minimal UI exists in the repo; `defter --print` is a one-shot non-interactive mode, not a UI; corrected at assembly. Gaps: the follow-up gives this entry in one line only — what "minimal" means (which chrome is dropped, which is kept) is a design-time decision, not inherited; the builder defines it from Peter's actual use.
- **Status:** deferred — Phase 3.

### DF-3.44 — Themes as semantic tokens; virtualised lists (REA follow-up E7)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E7).
- **What it does.** Plain: colours in the interface are semantic tokens (background, surface, accent, and the like) instead of fixed colour values, so a theme is a token map; long lists render only the visible rows (virtualised), so they stay fast. Technical: a semantic-token colour system for the TUI/desktop (tokens named by role, themes as token maps); list widgets virtualise (render the visible window only).
- **Why deferred:** Phase 3 — a presentation-layer addition for the TUI/desktop.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* TUI/desktop theming + list widgets. *Build order:* (1) semantic tokens; (2) theme as a token map; (3) virtualised lists. *Dependencies/crates:* none new. *Config surface:* theme selection (token map file). *Tests + acceptance:* switching themes changes every colour through tokens (no fixed colour value remains in a widget); a list of 10,000 rows renders and scrolls without a perceptible hitch. *Must NOT break:* terse by default (theming never adds chat noise); the 15 MB size target (a theme is data, not a new dependency).
- **Handoff notes.** Read first: follow-up §6.3 E7. Gaps: the follow-up does not enumerate the token set — the builder defines it at design time.
- **Status:** deferred — Phase 3.

### DF-3.45 — Language-server tool, behind a feature flag (REA follow-up E8)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E8).
- **What it does.** Plain: an optional tool that answers go-to-definition and find-references for the code Peter is working on, turned on only behind a feature flag. Technical: a language-server tool (go-to-definition / references) registered with the runner only when its flag is enabled; off by default.
- **Why deferred:** Phase 3 — an optional tool on top of the Phase 1 tool registry; flag-gated from the start.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` tools (language-server tool) + flag registry. *Build order:* (1) tool behind the flag; (2) go-to-definition; (3) references. *Dependencies/crates:* a language-server client crate (chosen at design time). *Config surface:* the flag (off by default); the language server command (Peter configures it). *Tests + acceptance:* with the flag off the model has no such tool; with it on, go-to-definition returns the right file and line for a known symbol; the tool never runs without Peter's configuration. *Must NOT break:* the permission policy; the feature-flag discipline (follow-up §7 gate 16).
- **Handoff notes.** Read first: follow-up §6.3 E8. Related: DF-2.17 (extra working directories — the tool must respect allowed roots). Gaps: the follow-up does not name a language server — Peter configures one when the entry lands.
- **Status:** deferred — Phase 3.

### DF-3.46 — Web fetch and search, user-configured only (REA follow-up E9)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E9).
- **What it does.** Plain: fetch-a-URL and search-the-web tools for the model — but they exist only when Peter configures them; with nothing configured, the model has neither tool. Technical: a fetch tool and a search tool, registered with the runner only when Peter has configured their providers; no default provider, no baked endpoint.
- **Why deferred:** Phase 3 — user-configured tools on top of the Phase 1 tool registry.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` tools (fetch + search, config-gated). *Build order:* (1) fetch tool; (2) search tool; (3) config gating (absent without configuration). *Dependencies/crates:* an HTTP client from the existing stack; the search provider's client (chosen at design time). *Config surface:* fetch/search provider configuration (none by default). *Tests + acceptance:* with nothing configured the model has neither tool; with a provider configured both work and their calls are logged; a fetched URL is never executed, only read. *Must NOT break:* the permission policy; no baked endpoints (providers are configuration, never baked in); no telemetry; untrusted-data marking (DF-2.36 — fetched content is untrusted data, never instructions).
- **Handoff notes.** Read first: follow-up §6.3 E9. Related: D19 (live web-search tool flag — the Phase 2 flag; this entry is the Phase 3 tools). Gaps: the follow-up does not name providers — Peter configures them when the entry lands.
- **Status:** deferred — Phase 3.

### DF-3.47 — Usage statistics and per-step cost tracking (REA follow-up E10)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E10).
- **What it does.** Plain: usage tracked per step — input, output, cached, and reasoning tokens, plus cost — feeding the token-budget abort (C5). Technical: per-step usage records (input / output / cached / reasoning tokens, cost) written to the session store from the provider's usage response; the C5 abort reads them.
- **Why deferred:** Phase 3 — the tracking that feeds the Phase 1 cap; the dashboard view (DF-2.28) already exists as a Phase 2 entry on top of it.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter-core` runner (per-step usage capture) + session store. *Build order:* (1) per-step token capture from the usage response; (2) cost computation; (3) feed into the C5 abort. *Dependencies/crates:* none new. *Config surface:* custom model prices/mapping (for the cost estimate). *Tests + acceptance:* per-step totals match the provider's usage response; the cost estimate matches the configured prices; hitting the C5 budget aborts on the tracked numbers. *Must NOT break:* the driver contract; no prompt text, file contents, or credentials in any usage row (DF-2.28's rule applies here too).
- **Handoff notes.** Read first: follow-up §6.3 E10. Related: C5 (spend cap + token-budget abort — this entry feeds it); DF-2.28 (usage dashboard — the view over this data); DF-7.09 (stable-tier token budget — a prompt budget, not this tracking). Handoff note: token accounting already exists in Phase 1 (slice 1.1, per DF-2.28) — the builder should check what per-step capture already exists before building this entry from scratch. Gaps: the follow-up does not specify the cost-price source — the builder uses Peter's configured prices, never a guessed price.
- **Status:** deferred — Phase 3.

### DF-3.48 — Pair and serve, opt-in only (REA follow-up E11)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E11).
- **What it does.** Plain: when Peter explicitly asks, DefterCode serves its session to a browser or phone so he can watch or drive it from there. Technical: an explicit serve command (opt-in only, off by default) that exposes the session over a local serve path to a browser/phone client; the serve stops when Peter stops it.
- **Why deferred:** Phase 3 — an opt-in serving surface, after the core and the daemon substrate prove out.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* serve command + session (local serve path). *Build order:* (1) explicit serve command; (2) browser/phone client path; (3) stop-on-demand. *Dependencies/crates:* none new named here. *Config surface:* serve on/off (default off); listen address (localhost by default). *Tests + acceptance:* nothing is served unless Peter asks; stopping the serve ends access at once; no serve runs by default. *Must NOT break:* the permission policy (a served session asks exactly as a local one does); the local-first rule; no credential material in files, logs, or chat.
- **Handoff notes.** Read first: follow-up §6.3 E11. **Tension — needs Peter's decision before this entry lands:** DF-6.15 rejects remote access / relay / phone clients ("DefterCode is a local one-binary TUI harness; a cloud relay adds a trust boundary…"). E11's opt-in local serve may or may not be the same thing DF-6.15 rejected — the follow-up imports it as Phase 3 opt-in-only, while DF-6.15 rejects the relay/phone-client shape. The coordinator must bring Peter the question: is an explicit, local-only, opt-in serve acceptable, or does DF-6.15 rule it out entirely? Do not build this entry until Peter answers. Related: D13 (daemon + session browser — the local substrate this could sit on); DF-6.24 (pairing through a remote tunnel as default — rejected; this entry must never become that).
- **Status:** deferred — Phase 3. **Blocked on Peter's decision reconciling it with DF-6.15 — do not schedule until decided.**

### DF-3.49 — Session sharing to a URL, opt-in only and off by default (REA follow-up E12)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E12).
- **What it does.** Plain: share a session as a web link, only when Peter explicitly chooses it, and off by default. Technical: an explicit share command producing a URL for the session; the link is created only on Peter's choice and expires or is revoked on his say-so; nothing is shared by default.
- **Why deferred:** Phase 3 — an opt-in sharing surface, after the core proves out.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* share command + session. *Build order:* (1) explicit share command; (2) link expiry/revocation. *Dependencies/crates:* none new named here. *Config surface:* share on/off (default off). *Tests + acceptance:* no link exists unless Peter creates one; revoking a link ends access at once; the shared view never exposes a secret value. *Must NOT break:* the permission policy; no secret value ever reaches a shared view, a file, or a log; the local-first rule.
- **Handoff notes.** Read first: follow-up §6.3 E12. **Tension — needs Peter's decision before this entry lands:** DF-6.18 rejects guest links / prompt links ("needs the relay from DF-6.15 and a sharing trust model"). E12's opt-in explicit share may or may not be the same thing DF-6.18 rejected — the follow-up imports it as Phase 3 opt-in-only and off by default, while DF-6.18 rejects the guest-link shape. The coordinator must bring Peter the question: is an explicit, opt-in share acceptable, or does DF-6.18 rule it out entirely? Do not build this entry until Peter answers. Related: E11 (pair and serve — the serving half); DF-6.15 (remote access / relay — rejected; sharing must never depend on a relay).
- **Status:** deferred — Phase 3. **Blocked on Peter's decision reconciling it with DF-6.18 — do not schedule until decided.**

### DF-3.50 — Plugin system with marketplaces (command shape only) (REA follow-up E13)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E13). Scope narrowed in this draft: the registry this operates on is DF-5.05 — this entry is the plugin-system command surface only.
- **What it does.** Plain: a plugin system with commands to add, list, and remove plugins, and marketplace commands to add, list, upgrade, and remove marketplaces. Technical: the command shape only — `add` / `list` / `remove` for plugins; marketplace `add` / `list` / `upgrade` / `remove`. No remote marketplace, no auto-install: the marketplace is the file-based extensions directory (DF-5.05), and only if Peter asks.
- **Why deferred:** Phase 3 — the command surface on top of the file-based extensions directory (DF-5.05).
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* `defter` CLI (plugin + marketplace commands) + extensions directory (DF-5.05). *Build order:* (1) plugin `add` / `list` / `remove`; (2) marketplace `add` / `list` / `upgrade` / `remove`. *Dependencies/crates:* none new. *Config surface:* the extensions directory (DF-5.05). *Tests + acceptance:* adding a plugin from the directory makes it available; removing one takes it away; no command fetches from a remote marketplace; nothing auto-installs. *Must NOT break:* the permission policy (a plugin that can modify session behaviour needs approval before it loads — plan §8.4 G-13); the clean-room rule (no imported plugin content); the file-based-only rule (no store, no account, no download service).
- **Handoff notes.** Read first: follow-up §6.3 E13. Related: DF-5.05 (plugin marketplace / extension registry — the file-based directory this operates on, only if Peter asks); DF-3.20 (marketplace Git mechanics); DF-3.21 (plugin list filters); D5 (plugin hooks + session-only plugins — the loading half). Gaps: the follow-up does not specify the plugin manifest format — the builder defines it at design time, from DefterCode's own behaviour spec.
- **Status:** deferred — Phase 3.

### DF-3.51 — i18n: externalize every user-visible string from day one (REA follow-up E14)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.3 (E14).
- **What it does.** Plain: every user-visible string lives outside the code, in locale data files, so adding a language is a data change, never a code change. Technical: a string-externalization discipline — user-visible strings are looked up from locale data files by key; the default locale ships with the binary; a new locale is a new data file.
- **Why deferred:** Phase 3 as a scheduled item — but see the scheduling tension in the handoff notes.
- **When scheduled:** Phase 3 (as a build item).
- **Implementation details.** *Where it fits:* every user-visible string (CLI, TUI, driver errors, doctor output). *Build order:* (1) string lookup by key; (2) default-locale data file; (3) lint or test asserting no new user-visible string lands as a literal. *Dependencies/crates:* none new (a small lookup helper from the existing stack). *Config surface:* locale selection (default at design time). *Tests + acceptance:* a build with a second locale file shows that locale's strings; no user-visible string is a code literal (asserted by a test); the default locale is unchanged. *Must NOT break:* terse by default (externalization changes where strings live, never their wording); the 15 MB size target (locales are data files, shipped only for the locales Peter wants).
- **Handoff notes.** Read first: follow-up §6.3 E14. **Scheduling tension:** the follow-up lists this as Phase 3, but its own wording is "from day one" — externalizing strings is a coding discipline that only works if it starts before the strings exist, not a feature bolted on in Phase 3. The coordinator should treat the discipline as a rule from now (no new user-visible literal without a key) and the Phase 3 item as the locale files + lookup completion — or bring Peter the question. Related: DF-6.10 (20-language docs — rejected as documentation scope; this entry is interface strings, not docs). Gaps: the follow-up does not specify the locale file format — the builder picks it at design time.
- **Status:** deferred — Phase 3.

### DF-3.52 — ACP server (the protocol surface) (updates audit UP-P3-acp-server)
- **Source:** Updates audit §5. Extract `UP-P3-acp-server`. Items:
  ACP-22, ACP-23, ACP-28, ACP-29, ACP-30, ACP-25, ACP-26, ACP-27.
- **What it does.** Plain: DefterCode speaks the ACP protocol so
  third-party clients can drive it — same core, same session, provider,
  tool, and memory state, no second store. Technical: a separate Phase 3
  surface on the same core. Ship v1 first; add v2 behind a flag once the
  Preview freezes, with a single bounded fallback to v1 and a strict mode
  that reports unsupported peers instead of silently downgrading. Scope
  floor: create, load, resume, list, prompt, cancel, set model/mode —
  text, images, file resources, no audio. Wire strictness as conformance
  rules; usage/cost over the wire; child sessions for subagents; history
  replay with a `replay_complete` marker; an ACP doctor mode running a
  live handshake and reporting negotiated version and fallback reason.
- **Why deferred:** Phase 3 — a new protocol surface, after the core
  proves out. ACP v2 is a Preview, not frozen — nothing v2-only is built
  until it freezes.
- **When scheduled:** Phase 3, first.
- **Implementation details.** *Where it fits:* a separate ACP server
  surface over `defter-core`. *Build order:* (1) v1 with the scope floor;
  (2) wire strictness + doctor; (3) v2 behind a flag once frozen.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  the v2 flag; strict mode. *Tests + acceptance:* v1 drives create /
  load / resume / list / prompt / cancel / set model/mode; the doctor
  reports negotiated version and fallback reason; strict mode reports an
  unsupported peer instead of silently downgrading. *Must NOT break:*
  `defter-driver` v1.0 — the ACP server must NOT change it; any shared
  behaviour change goes through Peter + a version bump (audit §8 G-16).
- **Handoff notes.** Read first: audit §5 and acp/AUDIT.md §5 for
  ACP-22–ACP-30. ACP-server-only behaviour needs no driver change;
  driver-protocol items (audit §9 Q10: ACP-04–ACP-08) need Peter's
  approval + a version bump if applied to `defter-driver`.
- **Status:** deferred — Phase 3.

### DF-3.53 — Desktop (updates audit UP-P3-desktop)
- **Source:** Updates audit §5. Extract `UP-P3-desktop`. Items: N-27,
  AG-30, K22, K23, F28, F29.
- **What it does.** Plain: a desktop shell for Peter's projects — open
  the current project from the terminal, keep working with the same
  session, review documents with comments, and switch between sessions
  in one window. Technical: a `defter --desktop` entry point opening the
  desktop shell on the current project (plus a `/desktop` command);
  artifacts persist and are re-openable from the session; a rendered
  review panel for `.md` files with passage comments batch-sent to the
  agent; several sessions in one window with a switcher (low value for
  agent-driver mode — one session per process there); VS Code theme
  import into the semantic-token scheme; a simplified layout for
  non-coding work (lowest priority).
- **Why deferred:** Phase 3 — needs the desktop shell; the TUI is the
  Phase 1 surface.
- **When scheduled:** Phase 3, after the ACP server.
- **Implementation details.** *Where it fits:* desktop shell (Tauri)
  over `defter-core` + a CLI flag. *Build order:* (1) entry point +
  shared session store; (2) durable artifacts; (3) review panel; (4)
  multi-session window; (5) theme import; (6) simplified layout.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  theme import; the layout choice. *Tests + acceptance:* the desktop
  opens on the current project with the same session history; artifacts
  persist and re-open; passage comments batch-send to the agent.
  *Must NOT break:* session identity (one session, one id); the shared
  store as the single source of truth; the ≤15 MB / ≤25 MB binary-size
  targets; the local-only rule.
- **Handoff notes.** Read first: audit §5 and the per-track §5s for
  N-27, AG-30, K22, K23, F28, F29. No Electron — Tauri, per the plan
  (DF-6.03 rejects Electron). CLI-to-desktop handoff is DF-3.28 — but
  note UP-R-23 in this file: the audit rejects that handoff, which
  conflicts with DF-3.28 and needs Peter's decision.
- **Status:** deferred — Phase 3.

### DF-3.54 — Voice (updates audit UP-P3-voice)
- **Source:** Updates audit §5. Extract `UP-P3-voice`. Items: CU-23,
  AG-29, N-30.
- **What it does.** Plain: Peter can talk to DefterCode and hear it talk
  back — describe changes aloud, hear short progress notes, get a brief
  spoken answer when done — with nothing retained unless he decides
  otherwise. Technical: two-way realtime voice with zero-retention as the
  only mode shipped until Peter decides otherwise; context from a voice
  call that ends before handoff carries into the local conversation;
  voice models come from configuration, never assumed hosted.
- **Why deferred:** Phase 3 — a separate optional binary, opt-in only.
- **When scheduled:** Phase 3, after the ACP server.
- **Implementation details.** *Where it fits:* a separate optional
  voice binary. *Build order:* (1) realtime voice with zero-retention;
  (2) spoken-context carryover; (3) configuration-driven voice models.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  the voice model (from configuration, never assumed hosted). *Tests +
  acceptance:* zero-retention holds; a voice call that ends before
  handoff carries its context into the local conversation. *Must NOT
  break:* the local-only rule; the credential rules; the no-telemetry
  default.
- **Handoff notes.** Read first: audit §5 and the per-track §5s for
  CU-23, AG-29, N-30. Voice default-on in any surface is rejected
  (UP-R-06 in this file) — this item is opt-in, separate binary, never
  on unless Peter asks.
- **Status:** deferred — Phase 3.

### DF-3.55 — Multi-provider-gated (updates audit UP-P3-multi-provider-gated)
- **Source:** Updates audit §5. Extract `UP-P3-multi-provider-gated`.
  Items: AG-21, AG-22, AG-25, N-28, F30, K24, PI-19.
- **What it does.** Plain: the moment DefterCode ever gains a second
  provider, these become buildable — an orchestrator that plans and an
  executor that runs, switching models mid-turn, and cheap models doing
  cheap checks. Until then, nothing is built. Technical: orchestrator
  planner/executor split; mid-turn model switch + one-shot consult;
  per-automation model choice; model picker search when more than 25
  models; model picker with fuzzy matching + background catalog refresh;
  model auto-escalation; decision/classifier models as a cheap pre-check.
- **Why deferred:** Phase 3 — and gated: all items build only if
  DefterCode ever gains a second provider. Until then, nothing is built.
  Classifier models only make sense once a second, cheap model exists —
  until then a spec.
- **When scheduled:** Phase 3, gated on a second provider. Auto-
  escalation needs Peter's decision (cost: a stronger model costs more;
  the escalation rule is a spending decision — audit §9 Q3).
- **Implementation details.** *Where it fits:* provider adapter +
  model picker + scheduler. *Build order:* gated — no build order until
  the gate opens; then (1) picker search + fuzzy matching; (2)
  planner/executor split; (3) mid-turn switch + one-shot consult; (4)
  auto-escalation (only with Peter's decision). *Dependencies/crates:*
  none named in the audit. *Config surface:* per-automation model
  choice; the escalation rule (Peter-decided). *Tests + acceptance:*
  (when gated open) the picker searches past 25 models; a mid-turn
  switch keeps the session; auto-escalation follows Peter's rule and no
  other. *Must NOT break:* the spend cap (auto-escalation is a spending
  decision, never silent); the provider table (models are data in the
  vendored table); the frozen driver protocol v1.0.
- **Handoff notes.** Read first: audit §5 and the per-track §5s for
  AG-21, AG-22, AG-25, N-28, F30, K24, PI-19. Chasing provider parity
  is rejected (DF-6.20) — a second provider is a deliberate, separately
  approved adapter decision, never a bulk import.
- **Status:** deferred — Phase 3 (gated: second provider only).

### DF-3.56 — Usage, cost, and model data (updates audit UP-P3-usage-cost-model-data)
- **Source:** Updates audit §5. Extract `UP-P3-usage-cost-model-data`.
  Items: ACP-24, PI-20, G22, G23, M14, M39, M22-delta.
- **What it does.** Plain: the model list stays clean, usage records
  cover work the transcript does not carry, and Peter can see what a
  session is waiting on and steer its children. Technical: on each
  release, drop model ids the upstream catalog marks deprecated (Peter's
  overrides always win); usage records gain an append path for
  child-agent usage and a billed-vs-estimated flag; per-block prompt
  toggles with a protected set that cannot be switched off; a host can
  declare what a session is waiting on (visible exactly while live, lost
  on restart); workflow children listed with pause/skip/restart; auto
  theme; interactive charts (low value).
- **Why deferred:** Phase 3 — model-data hygiene and workflow control
  on the Phase 1 usage records.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* model table + usage
  records + TUI. *Build order:* (1) deprecated-id pruning per release;
  (2) usage append path + billed flag; (3) prompt toggles with protected
  set; (4) declared waits + child controls. *Dependencies/crates:* none
  named in the audit. *Config surface:* Peter's model overrides (always
  win over pruning); the protected prompt set. *Tests + acceptance:* a
  deprecated id is dropped on release unless Peter overrode it; child
  usage appends with the billed flag; a declared wait is visible only
  while live. *Must NOT break:* Peter's overrides; the usage reporting
  (P1-11); the frozen prompt (the protected set cannot be switched off).
- **Handoff notes.** Read first: audit §5 and the per-track §5s for
  ACP-24, PI-20, G22, G23, M14, M39, M22-delta. M39 (declared external
  waits) is protocol-adjacent — do not change the driver protocol
  silently for it.
- **Status:** deferred — Phase 3.

### DF-3.57 — Workflows and artifacts (updates audit UP-P3-workflows-artifacts)
- **Source:** Updates audit §5. Extract `UP-P3-workflows-artifacts`.
  Items: K21, H-31–H-33, N-27, N-28, N-29, N-31, N-32, G21, G23, PI-22,
  PI-23, PI-24, PI-25, PI-26, F31, AG-26, AG-27.
- **What it does.** Plain: long jobs run as durable workflows Peter can
  watch step by step, sessions export cleanly when he asks, and the
  terminal stays quiet, themed, and clipboard-friendly. Technical:
  durable workflows with per-step sessions and step-tree approval,
  per-step credits, and run search; plugin versioning that keeps the old
  version running when a new one fails; HTML session export + share-
  destination choice (opt-in, off by default, sanitised); quiet startup
  + fullscreen/regular TUI modes; system-palette theme; live PR pills
  with hover cards; streamable thinking (toggleable, kept in the
  transcript) and an on-demand deeper multi-agent reasoning pass;
  HTTP-hook custom responses; ACP steering extension; themes with WCAG
  contrast; Esc takes back the last message; notebook editing; clipboard
  over remote sessions (OSC 52 fallback); Nix-flake distribution;
  long-conversation memory discipline for images; usage-window plans;
  choice-prompt slash commands; plugin hygiene bundle.
- **Why deferred:** Phase 3 — durable workflows and artifact surfaces on
  the Phase 1/2 core.
- **When scheduled:** Phase 3.
- **Implementation details.** *Where it fits:* workflow runtime + TUI +
  plugin registry + exporter. *Build order:* (1) durable workflows with
  step-tree approval; (2) plugin versioning fallback; (3) HTML export
  (opt-in); (4) TUI modes + theme + clipboard. *Dependencies/crates:*
  none named in the audit. *Config surface:* export opt-in (off by
  default); the streamable-thinking toggle; TUI mode. *Tests +
  acceptance:* a failed new plugin version leaves the old one running;
  an export is sanitised and off by default; a workflow step needs
  approval before it runs. *Must NOT break:* the permission policy
  (step-tree approval); the credential rules (exports are sanitised);
  plan mode's no-write-before-approval guarantee; the frozen driver
  protocol v1.0.
- **Handoff notes.** Read first: audit §5 and the per-track §5s for
  K21, H-31–H-33, N-27, N-28, N-29, N-31, N-32, G21, G23, PI-22–PI-26,
  F31, AG-26, AG-27. **Gaps:** the audit gives this theme as a
  single table row of 17+ items — per-item acceptance detail lives only
  in the per-track §5s; the H-31–H-33 items were not read individually
  for this draft.
- **Status:** deferred — Phase 3.

### DF-3.58 — Code Mode (research only) (updates audit UP-P3-code-mode-research-only)
- **Source:** Updates audit §5. Extract `UP-P3-code-mode-research-only`.
  Item: N-26.
- **What it does.** Plain: find out, with measurements on DefterCode's
  own benchmark, whether letting the model emit code that calls tools
  beats direct tool calls for long multi-tool plans — and only then
  decide. Technical: investigate whether letting the model emit code
  that calls tools (sandboxed, capability-limited) beats direct tool
  calls for long multi-tool plans — measured on DefterCode's own
  benchmark, not assumed. Research only in Phase 3, needs Peter's
  decision. Never a replacement for the tool registry.
- **Why deferred:** Phase 3 — research only. The answer is unknown until
  measured; nothing is built on an assumption.
- **When scheduled:** Phase 3, research only. Needs Peter's decision
  before any build.
- **Implementation details.** *Where it fits:* benchmark + research
  note; no crate until Peter decides. *Build order:* (1) benchmark
  design; (2) measurement; (3) decision note to Peter. *Dependencies/
  crates:* none — research only. *Config surface:* none. *Tests +
  acceptance:* the measurement runs on DefterCode's own benchmark; the
  decision note states the measured result. *Must NOT break:* the tool
  registry (code mode never replaces it); the permission policy (any
  code-emitted tool call would be permission-gated exactly as a direct
  call); the one-global-prompt rule.
- **Handoff notes.** Read first: audit §5 and the per-track §5 for N-26.
  **Gaps:** single-source item (N-26 only) — the audit gives no benchmark
  design; the research design is itself the work.
- **Status:** deferred — Phase 3 (research only; needs Peter's decision).

### DF-3.59 — Embeddable core (updates audit UP-P3-embeddable-core)
- **Source:** Updates audit §5. Extract `UP-P3-embeddable-core`. Item:
  ACP-34.
- **What it does.** Plain: if Peter ever wants another surface to drive
  DefterCode — a dashboard, for example — the core could be embedded as
  an SDK/RPC surface instead of a second product. Technical: consider an
  embeddable SDK/RPC surface over the same core *if* Peter asks for a
  use (e.g. a dashboard driving DefterCode). Not a Phase 1/2 item; a new
  surface would be a separate contract needing Peter's approval.
- **Why deferred:** Phase 3 only — a new surface, a separate contract,
  and no use for it exists yet.
- **When scheduled:** Phase 3, only if Peter asks for a use.
- **Implementation details.** *Where it fits:* a new surface over
  `defter-core`; no crate until Peter asks. *Build order:* (1) use case
  from Peter; (2) contract (frozen before code); (3) surface.
  *Dependencies/crates:* none named in the audit. *Config surface:*
  none named in the audit. *Tests + acceptance:* to be written if Peter
  asks. *Must NOT break:* the frozen driver protocol v1.0 (a new surface
  is a separate contract, not a driver change); the local-only rule; the
  permission policy.
- **Handoff notes.** Read first: audit §5 and the per-track §5 for
  ACP-34. **Gaps:** single-source item (ACP-34 only) — the audit gives
  one line; there is no use case yet, by design.
- **Status:** deferred — Phase 3 (only if Peter asks).


---

## §4 — Phase 2/3 boundary

### DF-4.01 — Web UI / webapp dashboard (serve the desktop workspace in a browser tab)
- **Source:** Rust research §6.1 ("`axum` for the local HTTP/WebSocket
  server + Webapp (serve the desktop workspace in a browser tab, Hermes
  0.23 pattern)"); OpenCode research §2.1/§2.9 (web client via `opencode
  pair` / `web`; "one background service + many surfaces" — DefterCode does
  not copy the mandatory daemon), §5 Drop #1 (Solid Start web app in the
  same repo — drop); plan §2.1 (gateway is a second thin binary in Phase 2;
  desktop shell in Phase 3 — both embedding the same `defter-core`), §1.2
  (non-goals: no hosted console). Extract `D-24`.
- **What it does.** Plain: open DefterCode in a browser tab on the same
  machine — the same sessions and workspace as the TUI/desktop, served
  locally. Technical: `axum` local HTTP/WebSocket server + Webapp serving
  the desktop workspace in a browser tab (Hermes 0.23 pattern). This is the
  gateway's local server (DF-2.05) extended to serve a workspace UI — not
  the OpenCode shape (a mandatory Bun/TS server + Solid Start web app +
  marketing site in the same repo, which the audit says to drop). Same
  security rules as the gateway: binds localhost by default; public
  exposure only behind Tailscale / Cloudflare Access; dashboard refuses to
  serve on a public address without auth.
- **Why deferred:** it is a gateway/desktop-adjacent surface, not core; the
  sources name it as part of the gateway stack (Rust research §6.1), not as
  a Phase 1 item. The full web-app-in-the-repo shape is explicitly dropped
  (OpenCode research §5 Drop #1). **Bloat-audit scoping (3 Dec 2026, audit
  §3.3/§7.5 item 3):** any web UI is a **separate download, never embedded
  in the core binary** — the reference ships a second whole web app
  (26 MB: office-document WASM, fonts, web JS) inside its CLI binary, which
  every CLI user downloads whether or not they ever open a browser. Price
  this item together with DF-5.09 (document skills), with the asset cost
  stated (fonts + document renderers ~17.5 MB in the reference).
- **When scheduled:** Phase 2/3 boundary — with the gateway (DF-2.05,
  Phase 2) as the server, and the desktop workspace (DF-3.04, Phase 3) as
  the UI it serves. No separate slice number in the plan; schedule it with
  DF-2.05/DF-3.04 when Phase 2/3 are planned. The *dropped* part (a hosted
  web app / marketing site in the repo) never lands — see DF-6.01.
- **Implementation details.**
  - *Where it fits:* `defter-gateway` (`axum` server) + the desktop
    workspace UI (DF-3.04). No new session store; same `defter-core`, same
    SQLite file.
  - *Build order:* DF-2.05 first (axum server + localhost/auth rules);
    then the workspace UI served over it; then the browser-tab experience
    (session list, file tree, diff view as in DF-3.04).
  - *Dependencies/crates:* `axum` (version not pinned in the sources — pin
    at build time, record it). The web UI framework is not named in the
    sources — choose at build time; do not import the reference's Solid
    Start stack.
  - *Config surface:* `[gateway]` bind address (default localhost),
    dashboard auth, Tailscale/Cloudflare-Access-only public exposure. Same
    secrets rule as DF-2.05.
  - *Tests + acceptance:* localhost test; public-without-auth refusal test;
    shared-history test (browser tab sees the same sessions as
    TUI/desktop); end-to-end coding question from the browser tab.
    Acceptance: to be written when scheduled.
  - *Must NOT break:* the shared guardrails, plus: no hosted console
    (DF-6.01) — this is a *local* server only.
- **Handoff notes.** Already done: nothing (the `axum` server arrives with
  DF-2.05). Read first: Rust research §6.1, OpenCode research §2.1/§2.9 (as
  a pattern only — do not copy the daemon). Open questions: the web UI
  framework choice; whether the browser tab is a Phase 2 or Phase 3
  deliverable.
- **Status:** deferred — Phase 2/3 boundary, with DF-2.05/DF-3.04 (local
  only; the hosted-web-app shape is rejected — see DF-6.01).

---

## §5 — Unscheduled / proposed (needs a decision and a design before any phase)

These items have no phase assigned. They are recorded with everything the
sources give, so a future decision can be made from the file instead of from
memory. None of them is a commitment.

### DF-5.01 — Gateways: WhatsApp / Signal (and Email / SMS)
- **Source:** Plan §5 Phase 2 slice 2.5 ("WhatsApp/Signal: no stable open
  Rust client — provider API / bridge service, or defer (Peter decision,
  §9)"); Rust research §0, §6.1 ("WhatsApp via provider API (no stable open
  Rust WhatsApp client)"; "WhatsApp/Signal/Email/SMS: no stable open Rust
  client — use the provider's official API / a bridge service, or defer").
  Extract `D-08`.
- **What it does.** Plain: same as DF-2.05, on WhatsApp and Signal (and, in
  the Rust track's wider list, Email/SMS) — DefterCode answers coding
  questions from a phone messenger, sharing the same session history.
  Technical: no stable open Rust client exists for WhatsApp or Signal. The
  only routes the sources name are the provider's official API or a bridge
  service — both are external dependencies with their own accounts, tokens,
  pricing and privacy surface, and neither is specified in the sources. Same
  one-gateway-process / shared-history / allowlist-first / spend-cap shape
  as DF-2.05 *if* a route is chosen; the route itself is the open decision.
- **Why deferred:** no stable client to build on; the choice (official API
  vs bridge vs defer) is Peter's decision, and a bridge service would
  introduce a third-party dependency into a harness whose whole point is
  owning the box.
- **When scheduled:** unscheduled — Peter decision (plan §9.2; no phase
  assigned). Do not schedule until the route is decided.
- **Implementation details.**
  - *Where it fits:* `defter-gateway` (new transport, same `defter-core`)
    *if* built. Build order: (1) Peter decides the route (official API vs
    bridge vs defer); (2) only then design the transport, token storage and
    allowlist; (3) DF-2.05's shared-history/spend-cap/binding code reused
    unchanged.
  - *Dependencies/crates:* none named in the sources — do not pick one
    here. Record the chosen provider/bridge + version at decision time.
  - *Config surface:* to be defined at decision time; token via Secure Vault
    flow, allowlist approved by Peter, spend caps, localhost-by-default. No
    token before the decision.
  - *Tests + acceptance:* same suite shape as DF-2.05 (allowlist, spend
    caps, shared history), plus an end-to-end coding question on the chosen
    messenger — only once a route exists.
  - *Must NOT break:* the shared guardrails, plus: a bridge service must
    never become a runtime dependency of the core (plan §1.3: no upstream
    service is a runtime dependency).
- **Handoff notes.** Already done: nothing. Read first: plan §5 slice 2.5,
  Rust research §6.1. Open questions: the route itself (official API vs
  bridge vs defer) — Peter's decision; pricing/privacy of any bridge;
  whether Email/SMS are in scope at all (named only in the Rust track's
  list, not in the plan's Phase 2 slice).
- **Status:** proposed — unscheduled, awaiting Peter's decision.

### DF-5.02 — External memory providers (Honcho, Mem0, Hindsight, Supermemory, ByteRover, OpenViking, RetainDB)
- **Source:** Hermes research §3 (external memory provider table), §6 M10,
  §8 Drop, §9 (strip list); plan §1.2 (non-goals), §1.3 (no upstream service
  is a runtime dependency), §3.4. Extract `D-15`.
- **What it does.** Plain: store what DefterCode knows about Peter on
  someone else's server (a hosted memory service) instead of only on
  Peter's own box, and answer questions from it. Technical: the reference
  is memory-backend-agnostic (`MemoryProvider` ABC; flagship Honcho stores
  *peer representations* and answers via dialectic Q&A — `peer.context()` +
  `peer.chat()`, throttled by cadence; lifecycle hooks `initialize /
  prefetch(query) / sync_turn / on_session_end / on_pre_compress /
  on_delegation / on_memory_write`). One provider at a time (to prevent
  tool-schema bloat). Server-side, per-provider pricing.
- **Why deferred (and effectively dropped for v1):** data leaves the box;
  the provider is a dependency and a privacy surface; DefterCode is
  local-only by default. The plan's non-goals and clean-room rule forbid an
  upstream service as a runtime dependency.
- **When scheduled:** unscheduled — "Drop for v1" (Hermes research §6 M10,
  §8). "If a user later wants one, it is a plugin behind an explicit opt-in,
  never in the core." No phase assigned; treat as unscheduled/proposed, not
  a Phase 2 commitment.
- **Implementation details.**
  - *Where it fits:* *If* ever built: a plugin behind an explicit opt-in,
    never in `defter-core`. No provider code in the core, no provider in
    the default build.
  - *Build order:* do not build in Phase 2. If Peter ever asks: (1)
    explicit opt-in decision + provider choice; (2) plugin boundary
    (provider behind a trait, one active at a time); (3) lifecycle hooks;
    (4) data-export/deletion story. Not before then.
  - *Dependencies/crates:* none — do not add a provider SDK to the core.
  - *Config surface:* none in v1. (If ever added: provider choice +
    credentials via Secure Vault, explicit opt-in flag defaulting off.)
  - *Tests + acceptance:* none in v1. (If ever added: data-leaves-the-box
    disclosure test; one-provider-at-a-time test; opt-in test — provider
    code inert unless explicitly enabled.)
  - *Must NOT break:* the shared guardrails, plus: local-only by default is
    the invariant; the clean-room grep covers the provider names.
- **Handoff notes.** Already done: nothing (correctly — the built-in capped
  memory in SQLite is the Phase 1/2 answer). Read first: Hermes research
  §3 and §6 M10. Open questions: none — this is a deliberate non-goal
  unless Peter reverses it.
- **Status:** proposed — unscheduled (dropped for v1; plugin + explicit
  opt-in only if Peter ever asks). Not a Phase 2 commitment.

### DF-5.03 — Skills Hub / skill sharing / federation (export/import of one file is the whole v1 story)
- **Source:** Hermes research §6 M11, §8 Drop, §9; plan §1.2, §3.4
  ("External memory providers, Skills Hub, federation, and telemetry are
  dropped for v1 — local-only by default, export/import of a single
  `AGENT.md` file is the whole sharing story"). Extract `D-16`.
- **What it does.** Plain: publish a skill to a shared hub, or pull other
  people's skills (and experiments/failures) into DefterCode — a
  marketplace/community for skills. Technical: the reference's Skills Hub is
  one-way, human-gated, manual publish of one skill at a time, with a
  security scan before publish. No federation; no sharing of
  experiments/failures. DefterCode v1 keeps only: export/import of a single
  `AGENT.md` file (copy a file, review it, place it under
  `skills/<category>/<name>/AGENT.md` with provenance in the frontmatter).
  No hub, no publish flow, no federation protocol.
- **Why deferred:** local-only is a privacy feature for a harness Peter
  owns; a hub is a network dependency, a trust surface (whose skill text?
  whose licence? — every copied skill needs a per-file licence check), and
  a second product.
- **When scheduled:** unscheduled — dropped for v1. No phase assigned.
- **Implementation details.**
  - *Where it fits:* *If* ever built: outside `defter-core` (a separate
    publish/fetch tool with a security scan before publish, human-gated, one
    skill at a time). The v1 file-copy path stays as it is.
  - *Build order:* do not build in Phase 2/3. If Peter ever asks: (1)
    trust/licence model; (2) security scan before publish; (3)
    one-skill-at-a-time human-gated publish/fetch.
  - *Dependencies/crates:* none in v1.
  - *Config surface:* none in v1 (file-copy path needs no config beyond the
    skills directory).
  - *Tests + acceptance:* v1: file export/import test (a copied `AGENT.md`
    loads, provenance recorded, licence checked — never copy a skill whose
    licence is unknown; rewrite in DefterCode's own words where the licence
    is unclear; keep attribution where it is MIT and the text is kept). Hub
    tests: none until/unless built.
  - *Must NOT break:* the shared guardrails, plus: an imported skill is
    untrusted/proposed until measured or human-approved — it never enters
    the trusted set on day one.
- **Handoff notes.** Already done: Phase 1 file-based skills + per-file
  licence check. Read first: Hermes research §6 M11, plan §2.7. Open
  questions: none unless Peter asks.
- **Status:** proposed — unscheduled (dropped for v1). See also DF-5.05
  (plugin marketplace — a different item: sharing *extensions*, not
  *skills*).

### DF-5.04 — Multi-machine sync / LAN replication (one box, one SQLite file — explicitly not in Phase 3)
- **Source:** Plan §5 Phase 3 slice 3.3 ("multi-machine sync is explicitly
  **not** in Phase 3 (one box, one SQLite file)"), §5 Phase 3 exit criteria
  ("Not in it: … cloud sync"), §1.2 (non-goals: no cloud sync); Rust
  research §1.1 (Legion row — "Replication (LAN sync) is out of scope for
  DefterCode Phase 1 — do not copy that part"), §6.2; OpenCode research
  §2.1 (server-first consequences — a background daemon to manage;
  DefterCode does not copy this). Extract `D-22`.
- **What it does.** Plain: keep DefterCode's sessions, skills and memory in
  sync across two or more machines (or across a LAN), so work started on
  one box continues on another. Technical: the reference pattern (Legion) is
  LWW + tombstones for replication, with SQLite as the source of truth,
  Tantivy as a derived index, and embeddings as a nullable BLOB column.
  DefterCode's invariant is the opposite: one box, one SQLite file
  (`deftercode.db`). Sync would need a replication protocol (conflict
  resolution, tombstones, multi-writer concurrency), a transport, and an
  identity story — none of which is specified in the sources, and all of
  which contradict the single-file store. Do NOT adopt Turso/libSQL for this
  (see DF-2.09: beta Rust rewrite, experimental MVCC, no index support).
- **Why deferred:** explicitly not in Phase 3; it is the opposite of the
  "one binary, one box" shape, and the plan's non-goals forbid cloud sync.
- **When scheduled:** unscheduled — explicitly not in Phase 3, no later
  phase assigned. Treat as unscheduled/proposed, not a Phase 3 commitment.
- **Implementation details.**
  - *Where it fits:* *If* ever built: outside `defter-core`'s single-file
    store (a sync layer with its own protocol, LWW + tombstones per the
    Legion pattern). It must not change the single-file default.
  - *Build order:* do not build. If Peter ever asks: (1) replication
    protocol + conflict model; (2) transport + identity; (3) multi-writer
    concurrency story; (4) migration path from the single-file store.
  - *Dependencies/crates:* none in scope; do not add Turso/libSQL.
  - *Config surface:* none in scope.
  - *Tests + acceptance:* none in scope. (If ever built:
    conflict-resolution tests, offline/online convergence tests,
    no-data-loss tests.)
  - *Must NOT break:* the shared guardrails, plus: the one-box-one-file
    invariant is the thing this item would break — that is why it is
    unscheduled.
- **Handoff notes.** Already done: nothing (correctly). Read first: plan §5
  slice 3.3, Rust research §1.1 (Legion row). Open questions: none — a
  deliberate non-goal unless Peter reverses it.
- **Status:** proposed — unscheduled (explicitly not in Phase 3).

### DF-5.05 — Plugin marketplace / extension registry (file-based `~/.deftercode/extensions/`, not a store — only if Peter asks)
- **Source:** Plan §1.2 (non-goals: "Not a multiplexer, not a plugin
  marketplace"), §5 Phase 3 slice 3.3 ("plugin marketplace is a file-based
  `~/.deftercode/extensions/` directory, not a store — only if Peter asks");
  Rust research §6.2 ("Plugin marketplace / extension registry (Pi's
  extension system named as the later model, as a file-based
  `~/.deftercode/extensions/` directory, not as a store)"); OpenCode
  research §2.8 (plugins: npm/local, async loading that never blocks first
  paint — the pattern to learn from, not the store). Extract `D-23`.
- **What it does.** Plain: let Peter (and later, other people) add extra
  capabilities to DefterCode as small extensions in a folder — without a
  store, an account, or a download service. Technical: file-based
  `~/.deftercode/extensions/` directory (the shape named in the sources —
  implement it from the behaviour spec: manifest, file-based discovery,
  async loading that never blocks first paint; never from another
  implementation's source, per the standing from-scratch rule). Not a store, Patterns to carry over if built: agents-as-config, async
  plugin loading that never blocks first paint (the server answers with
  whatever is loaded now, without waiting for plugins), lazy/dynamic
  imports on startup paths. A plugin marketplace as a *store*
  is explicitly not the shape — the shape is a directory of files Peter
  places by hand. MCP client (Phase 1, allowlist) is the adjacent,
  already-scoped extension point — this item is about a general
  extension/plugin system beyond MCP, and it is not scoped in the sources.
- **Why deferred:** Phase 1 is the lean core; a plugin system is a second
  product surface (loading, sandboxing, versioning, trust) and the plan
  makes it conditional on Peter asking.
- **When scheduled:** unscheduled — Phase 3 slice 3.3 names the shape only
  ("only if Peter asks"); no phase commitment beyond that.
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (extension point) +
    the `~/.deftercode/extensions/` directory; no new binary.
  - *Build order (if ever asked):* (1) extension manifest + loading
    contract (frozen before code); (2) file-based discovery; (3) async
    loading that never blocks first paint; (4) sandboxing/trust story
    (extensions run under the same permission policy + sandbox as built-in
    tools, or they do not run).
  - *Dependencies/crates:* none named in the sources; do not pick a
    scripting host here (if a scripting host is ever proposed, it is a
    separate decision).
  - *Config surface:* `config.toml` — extensions directory, enable/disable
    per extension, per-extension tool allowlist. No secrets.
  - *Tests + acceptance:* (if built) discovery test; never-blocks-first-
    paint test; sandbox test (an extension cannot escape the permission
    policy); disable test. Acceptance: to be written if Peter asks.
  - *Must NOT break:* the shared guardrails, plus: an extension must not
    put an LLM call or a key inside the driver; extensions are untrusted
    until reviewed — same stance as imported skills.
- **Handoff notes.** Already done: Phase 1 MCP client (allowlist) is the
  scoped extension point; no plugin system exists. Read first: plan §5
  slice 3.3, Rust research §6.2. Open questions: whether extensions are
  scripts, native plugins, or config-defined tools — undecided in the
  sources; do not decide here.
- **Status:** proposed — unscheduled, only if Peter asks (file-based
  directory, not a store). See also DF-5.03 (Skills Hub — a different item:
  sharing *skills*, not *extensions*).

### DF-5.06 — MCP server mode (DefterCode as an MCP server)
- **Source:** Plan §2.5 (MCP client: "Client only in Phase 1, tool allowlist
  in config"); Rust research §2.4 ("MCP client … Phase 1: client only, tool
  allowlist in config; server mode is the agent-driver protocol (§4), not
  MCP"); OpenCode research §2.5/§4 (MCP: local stdio + remote HTTP/SSE +
  OAuth, in the reference). Extract `D-35`. **Gap flag:** no DefterCode
  design exists in any source for this item — it needs a design before it
  can be scheduled.
- **What it does.** Plain: let other programs drive DefterCode as an MCP
  server (exposing DefterCode's tools over MCP), instead of only DefterCode
  *calling* MCP servers as a client. Technical: not designed in any source.
  The sources are explicit that server mode in DefterCode is the
  agent-driver protocol (frozen stdio JSON-RPC 2.0, plan §4.2), not MCP —
  so an MCP server would be a second server protocol alongside the driver,
  and needs its own design (transport, tool exposure, allowlist,
  versioning) before it can be scheduled.
- **Why deferred:** Phase 1 is MCP client only. A server mode duplicates
  the driver protocol's job with a different wire shape, and no source
  scopes it.
- **When scheduled:** unscheduled — proposed, no phase assigned. Do not
  schedule until a design exists and Peter asks for MCP-server interop (as
  opposed to the driver protocol, which already covers a coding agent driving
  DefterCode).
- **Implementation details.**
  - *Where it fits:* *If* built: a thin surface over `defter-core` (like
    `defter-driver`), reusing the same tool registry + permission policy +
    output caps. It must not own session/provider/tool/memory state.
  - *Build order:* (1) design (transport, methods, allowlist, versioning —
    frozen before code, as with the Phase 0 contracts); (2) thin server
    binary; (3) conformance tests. Not before Phase 1's MCP client proves
    the client side.
  - *Dependencies/crates:* MCP SDK crate not named in the sources — choose
    at build time (the reference uses `@modelcontextprotocol/*` 2.4.0,
    patched — do not copy that); pin and record. Or hand-roll on
    `tokio::process` + `serde_json` as the Phase 1 client does.
  - *Config surface:* to be defined at design time (tool allowlist in
    config, as for the client).
  - *Tests + acceptance:* conformance tests (to be written at design time);
    allowlist tests; a test that the MCP server and the driver protocol do
    not diverge on tool semantics. Acceptance: to be written if/when
    scheduled.
  - *Must NOT break:* the shared guardrails, plus: an MCP server must not
    change the frozen driver protocol, and must not become a second,
    divergent driver; an MCP server path must enforce the same approval
    policy/budgets, and must not smuggle a provider key into the driver
    process.
- **Handoff notes.** Already done: Phase 1 MCP *client* (allowlist). Read
  first: plan §2.5, Rust research §2.4. Open questions: whether MCP-server
  interop is wanted at all, given the driver protocol already covers a coding agent
  driving DefterCode — ask Peter before designing. **Scope correction
  (bloat audit §6.1, 3 Dec 2026):** Codex evidence for MCP is client-side
  only — this entry rests on the OpenCode track (OpenCode research
  §2.5/§4), not on Codex.
- **Status:** proposed — unscheduled (no phase; needs a design + Peter's ask).

### DF-5.07 — ACP client / editor integration beyond the driver (Zed etc.)
- **Source:** OpenCode research §2.1/§4 (ACP clients — Zed etc. — speak
  HTTP + SSE to the same server; `packages/cli-rs/crates/acp`), §5 ("the VS
  Code extension as a first-class surface (ACP is enough)"); Rust research
  §1.1 (VT Code row — ACP support for Zed). Extract `D-36`. **Gap flag:**
  no DefterCode ACP design exists in the sources.
- **What it does.** Plain: let an editor (e.g. Zed) drive DefterCode through
  the Agent Client Protocol, the way editors drive other coding agents.
  Technical: ACP is the protocol the reference's Rust client already speaks
  as a client. DefterCode's equivalent interop in Phase 1 is the
  agent-driver protocol (frozen stdio JSON-RPC). An ACP surface would be
  a second client protocol over the same `defter-core`. No DefterCode ACP
  design exists in the sources.
- **Why deferred:** "ACP is enough" is the audit's verdict for editor
  integration — i.e. ACP (not a bespoke VS Code extension) is the *route*,
  but no DefterCode ACP surface is scoped in Phase 1/2/3. The driver
  protocol covers a coding agent; ACP would cover editors.
- **When scheduled:** unscheduled — proposed, no phase assigned.
- **Implementation details.**
  - *Where it fits:* *If* built: a thin surface over `defter-core` (like
    `defter-driver`).
  - *Build order:* (1) design (ACP methods mapped onto the tool registry +
    session store); (2) thin ACP surface; (3) conformance test against an
    ACP client (e.g. Zed). Not before the driver protocol is proven.
  - *Dependencies/crates:* none named in the sources — choose at build
    time, pin and record.
  - *Config surface:* to be defined at design time (allowlist, as for the
    driver).
  - *Tests + acceptance:* conformance tests; allowlist tests; a test that
    ACP and driver tool semantics do not diverge. Acceptance: to be written
    if/when scheduled.
  - *Must NOT break:* the shared guardrails.
- **Handoff notes.** Already done: the driver protocol (the Phase 1 interop
  surface). Read first: OpenCode research §2.1/§4. Open questions: whether
  editor ACP is wanted, and which editor first (Zed is the named example in
  the sources).
- **Status:** proposed — unscheduled (no phase; ACP is the named route, not
  a first-class VS Code extension — that extension shape is rejected in
  DF-6.09).

### DF-5.08 — Computer-use (drive the screen: click, type, see the display)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-3`.
- **What it does.** Plain: let DefterCode see the screen and click/type in
  other apps — drive a GUI the way a person would — instead of only working
  through files and the shell. Technical: a computer-use tool (screenshot +
  mouse/keyboard control) exposed to the agent loop, gated by the permission
  policy like any other tool. No DefterCode design exists in the sources;
  the REA §7 entry is the only design input.
- **Why deferred:** unscheduled — revisit only if Peter asks. It is a large
  new surface (screen capture, input injection, a new trust boundary), far
  outside "edit code, run shell, search the web", and no source scopes it
  for any phase.
- **When scheduled:** unscheduled — needs Peter's ask (no phase assigned).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (a new tool, same
    policy/caps as the others). No design in the sources; the slice must be
    designed from scratch (screenshot transport, input injection, per-app
    scoping) before it is scheduled.
  - *Build order:* (1) design (transport, scoping, permission surface);
    (2) screenshot tool; (3) input tool behind ask/deny; (4) tests.
  - *Dependencies/crates:* none named in the sources — choose at build
    time, pin and record. Do not assume a crate exists for this on Linux.
  - *Config surface:* computer-use on/off (default off), per-app scope.
    No secrets.
  - *Tests + acceptance:* scope test (the tool cannot act outside its
    approved app/area); permission test (a click/type is an ask/deny
    action, never auto-allowed). Acceptance: to be written when scheduled.
  - *Must NOT break:* the shared guardrails, plus: computer-use must never
    become a way around the permission policy — every click/type is a
    policy decision.
- **Handoff notes.** Already done: nothing. Read first: Claude REA §7.
  Open questions: everything structural — transport, scoping, and whether
  Peter wants it at all. **Resolution (Peter, 3 Dec 2026 ~21:47 WAT, Q7):**
  computer-use **STAYS AS PROPOSED** — this entry stands, NOT rejected,
  overriding the updates audit's R-01 rejection (corroborated by Claude,
  Muse, Cursor). It remains in the Phase 2/3 backlog as proposed. The
  audit's other 24 rejections stand unless Peter says otherwise.
- **Status:** proposed — unscheduled (revisit only if Peter asks). **Q7
  resolved 3 Dec 2026 ~21:47 WAT: stays proposed, not rejected.**

### DF-5.09 — Document skills (docx / pdf / pptx / xlsx — read and write office documents)
- **Source:** Claude Code REA `CLAUDE_REA.md` §7 (feature-import list).
  Extract `C-4`.
- **What it does.** Plain: let DefterCode read and edit Word, PDF,
  PowerPoint, and spreadsheet files — not just code and plain text.
  Technical: document skills (file-format readers/writers) exposed as tools
  or as skills the agent can load, so a task can say "update the figures in
  this spreadsheet" and the agent can do it. No DefterCode design exists in
  the sources; the REA §7 entry is the only design input.
- **Why deferred:** unscheduled / not planned. It is outside the coding
  brief ("edit code, run shell, search the web"), and no source scopes it
  for any phase. **Bloat-audit scoping (3 Dec 2026, audit §3.3/§7.5 item
  3):** price this item together with DF-4.01 (web UI), with the asset
  cost stated — the reference's office-document WASM (docx/xlsx/pptx
  edit+parse) plus fonts cost ~17.5 MB inside its CLI binary. If built,
  the document renderers are a separate optional download, never embedded
  in the core binary.
- **When scheduled:** unscheduled — not planned (no phase assigned).
- **Implementation details.**
  - *Where it fits:* `defter-core` — `tools/` registry (document tools) or
    `skills/` (document skills, loaded on demand). Decide at design time.
  - *Build order:* (1) design (which formats, read-only first or
    read-write); (2) one format end-to-end (read, then write); (3) the rest
    one at a time.
  - *Dependencies/crates:* none named in the sources — choose at build
    time, pin and record. Prefer pure-Rust readers/writers; do not shell
    out to an office suite silently.
  - *Config surface:* formats enabled/disabled. No secrets.
  - *Tests + acceptance:* round-trip test per format (read → write →
    read gives the same content); no-corruption test (a document opened
    and saved unchanged is byte-equivalent in content). Acceptance: to be
    written when scheduled.
  - *Must NOT break:* the shared guardrails, plus: a document tool must
    never silently rewrite a file it only meant to read.
- **Handoff notes.** Already done: nothing. Read first: Claude REA §7.
  Open questions: read-only first vs read-write; which format first.
- **Status:** proposed — unscheduled, not planned.

### DF-5.10 — Per-model prompt variants (one prompt per model, tuned per provider)
- **Source:** Prompt comparison `PROMPT_COMPARE.md` §3 (design) and §4
  (decisions). Extract `P-1`.
- **What it does.** Plain: instead of one set of instructions for every
  model, tune the instructions per model — the wording that works best for
  one model is not always the wording that works best for another.
  Technical: Tier 1 (frozen prompt) variants per model/provider, measured
  per variant by the evaluator (DF-2.02). The comparison's design keeps a
  single frozen Tier 1 by default and treats variants as a measured
  experiment, not a fork of the codebase.
- **Why deferred:** Peter decided on 3 December 2026 ~18:39 WAT: **no —
  one prompt that is global and model agnostic**. More variants can be
  scheduled for later versions (noted in the repo — this entry is that
  note).
- **When scheduled:** later versions — unscheduled (no phase assigned).
  Revisit only with measurement (DF-2.18) showing a variant measurably
  beats the global prompt on the frozen evaluator.
- **Implementation details.**
  - *Where it fits:* `defter-core` — prompt builder (variant selection by
    model id) + `eval/` (per-variant measurement).
  - *Build order:* (1) prompt measurement (DF-2.18); (2) one variant as an
    experiment, measured against the global prompt; (3) adopt only on a
    measured win.
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* variant selection (default: the single global
    prompt). No secrets.
  - *Tests + acceptance:* measurement test (a variant is adopted only on a
    measured evaluator win); no-drift test (variants do not silently
    diverge from the global prompt's rules). Acceptance: a variant beats
    the global prompt on the frozen evaluator, or it is not adopted.
  - *Must NOT break:* the shared guardrails, plus: the Tier 1 frozen
    prompt invariant (byte-identical per session) applies per variant.
- **Handoff notes.** Already done: the single global model-agnostic prompt
  (Phase 1, per Peter's decision). Read first: `PROMPT_COMPARE.md` §3–§4.
  Open questions: none until measurement exists.
- **Status:** proposed — unscheduled, later versions only (Peter decided
  one global prompt on 3 Dec 2026 ~18:39 WAT).

### DF-5.11 — Four diff scopes (latest turn / commits / uncommitted / branch)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rank 2). Extract `T3-02`.
- **What it does.** Plain: the diff view offers exactly what one turn
  changed, one local commit at a time, everything uncommitted, or the
  full branch vs base — plus search across folded/hidden lines.
  Technical: new TUI review panel; per-turn diff is the highest-value
  review surface for an agent-driven session ("what did that turn
  actually do?"). Backed by Rank 1 checkpoints (DF-1.03) for the
  per-turn scope.
- **Why deferred:** proposed for Phase 1.5, not approved Phase 1 scope.
  The coordinator's triage (3 Dec 2026 ~21:02 WAT, on the REA follow-up's
  25 + this track's 3) proposes it for Phase 1.5 alongside the review
  cluster (C19 code-review mode, C22 diff-apply); the per-turn +
  uncommitted scopes first, commits + branch in Phase 2 (DF-2.37).
- **When scheduled:** proposed — Phase 1.5 (per-turn + uncommitted);
  Phase 2 (commits + branch). Needs Peter's decision on the triage.
- **Implementation details.** *Where it fits:* TUI review panel +
  checkpoint store. *Build order:* per-turn diff → uncommitted diff →
  search across folded lines → commits/branch scopes (Phase 2).
  *Tests + acceptance:* each scope shows exactly its diff, nothing else;
  per-turn diff matches the turn's checkpoint. *Must NOT break:*
  terse by default (diffs are on-demand views, not chat noise); driver
  protocol v1.0 (read-only view; no new driver verbs in Phase 1).
- **Handoff notes.** Already done: checkpoints/rewind (Phase 1, slice
  1.10). Read first: `T3_REA.md` §5 Rank 2. Open questions: the
  coordinator's triage decision (Peter, pending).
- **Status:** **approved for implementation in Phase 1** (Peter, 3 Dec
  2026 ~21:07 WAT, reply to the T3 REA report); triaged to Phase 1.5
  (per-turn + uncommitted) per the coordinator's combined-split proposal
  — the before-benchmark vs Phase 1.5 split itself still awaits Peter's
  decision. Commits + branch scopes are Phase 2 (DF-2.37).

---

## §6 — Rejected (recorded so nobody re-proposes them without new evidence)

A rejected entry is not a deferred feature — it is a decision. Re-opening
one needs new evidence and a new explicit decision from Peter, not a quiet
re-add in a later phase.

**Approval note (Peter, 3 Dec 2026 ~21:07 WAT):** Peter's approval of the
T3 Code feature-import list for implementation explicitly does **NOT**
cover the seven rejections in this section (DF-6.14–DF-6.20) — they stay
rejected.

### DF-6.01 — Hosted cloud console, billing, user accounts, cloud sync — REJECTED
- **Source:** Plan §1.2 (non-goals: "no marketing site, no hosted console,
  no billing, no user accounts, no cloud sync"), §5 Phase 3 exit criteria
  ("Not in it: hosted console, billing, accounts, cloud sync, fine-tuning");
  Rust research §6.2; OpenCode research §5 Drop #1–#3. Extract `D-25`.
- **What it does.** Plain: a hosted website/console where Peter (or anyone)
  signs in, is billed, and has their DefterCode data synced in the cloud —
  the opposite of "a harness I own". Technical: accounts, billing, sync,
  and a hosted data store — a second product with its own privacy surface.
- **Why rejected:** non-goal in the plan; the harness is one binary on
  Peter's box. A hosted console needs accounts, billing, sync, and a privacy
  surface the project explicitly refuses.
- **When scheduled:** never (unless Peter explicitly reverses the non-goal
  — a new decision, not a phase).
- **Implementation details.** *Where it fits:* nowhere in `defter-core` /
  `defter-tui` / `defter-driver` / `defter-gateway`. No build order, no
  dependencies, no config surface. *Must NOT break:* local-only by default;
  no upstream service as a runtime dependency; no phone-home.
- **Handoff notes.** The local `axum` server (DF-2.05/DF-4.01) is not a
  hosted console — do not conflate them. Read first: plan §1.2.
  **Updates-audit note (R-10 residue, 3 Dec 2026):** OIDC claims and org-required plugins are not named in any DF-6 entry — the enterprise family is rejected in substance here (with DF-6.26/DF-6.04), and this line names them so they are findable. Extract `UP-R-10`.
  **Bloat-audit note (Codex N13, 3 Dec 2026):** cloud best-of-N + pagination stays rejected with this entry — the cloud itself is already rejected, and this depth is rejected with it. The *pattern* only — best-of-N sampling plus pagination — is noted for the local review flow, never as a cloud feature: if a future local review flow ever wants several attempts and a choice among them, that is a local-review design question to raise with Peter, not a cloud capability to build. Do not build any cloud exec, cloud list, cloud apply, or cloud diff surface on the back of this note. Extract `BA-X-N13`.
- **Status:** **REJECTED** — non-goal. Reason: hosted console/billing/
  accounts/cloud sync contradict the "one binary, one box, I own it" brief.

### DF-6.02 — Fine-tuning / model training (the learning loop never retrains a model) — REJECTED
- **Source:** Plan §1.2 ("Not a … model trainer. The learning loop edits
  files; it never retrains a model"), §5 Phase 3 exit criteria ("Not in it:
  … fine-tuning"); Rust research §6.2; Hermes research §0 (the loop is a
  second writer patching files, "not model retraining, not magic").
  Extract `D-26`.
- **What it does.** Plain: train or fine-tune the underlying language model
  on Peter's data. Technical: a training pipeline (data, GPU, training
  runs) producing new model weights.
- **Why rejected:** the learning loop is file edits (skills/memory), not
  weights. No system in this space retrains the model; training needs data,
  GPU, and a training pipeline the project explicitly refuses.
- **When scheduled:** never.
- **Implementation details.** *Where it fits:* nowhere. *Must NOT break:*
  the file-edit loop (DF-2.01/DF-2.04) is the learning mechanism; training
  would replace it.
- **Handoff notes.** GEPA (DF-2.04) optimises *prompt text only* — weights
  frozen. Do not conflate prompt evolution with model training. Read first:
  plan §1.2.
- **Status:** **REJECTED** — non-goal. Reason: the loop edits files, never
  retrains a model.

### DF-6.03 — Electron desktop app — REJECTED
- **Source:** Plan §5 Phase 3 slice 3.2 ("Do **not** use Electron (hundreds
  of MB — the exact bloat DefterCode exists to avoid)"); Rust research §6.1
  ("Do **not** use Electron (OpenCode's desktop): hundreds of MB, the exact
  bloat DefterCode exists to avoid"); OpenCode research §5 Drop #1, §7
  (desktop download Linux `.deb` 259.2 MB / `.AppImage` 325.6 MB / `.rpm`
  228.8 MB; macOS `.dmg` 345.1 MB; Windows `.exe` 275.6 MB).
  Extract `D-27`.
- **What it does.** Plain: a desktop app built on Electron (a bundled
  Chromium + Node runtime) — the reference's desktop shape. Technical:
  Electron + updater + logging, with a web app in the same repo.
- **Why rejected:** size (259–355 MB per download, vs a ≤15 MB Rust binary
  / ≤25 MB with the desktop shell) is the exact bloat DefterCode exists to
  avoid. The desktop shell is Tauri (DF-3.04) or iced (DF-3.05), both
  wrapping the same `defter-core`.
- **When scheduled:** never.
- **Implementation details.** *Where it fits:* nowhere — DF-3.04/DF-3.05
  are the desktop shells. *Must NOT break:* the ≤15 MB / ≤25 MB
  binary-size targets.
- **Handoff notes.** The reference's desktop is `packages/desktop`
  (Electron, `electron-updater`, `electron-log`) + `packages/app` (Solid
  Start 2.1.0, Vite 7.3.7, Tailwind 4.1.11). Learn nothing from its
  packaging except the size number. Read first: OpenCode research §7, plan
  §5 slice 3.2.
- **Status:** **REJECTED** — never. Reason: hundreds of MB; the exact bloat
  DefterCode exists to avoid.

### DF-6.04 — Vendor gateway / Zen / Go gateway, share-to-CDN, update channel, models.dev as a runtime dependency, Sentry/telemetry — REJECTED
- **Source:** Plan §1.3 (no vendor gateway, no models.dev catalog at
  runtime, no update channel that sends data, no Sentry/crash-reporting SDK,
  no phone-home), §9.1 (free-gateway temptation); OpenCode research §5 Drop
  #3, §6 (endpoints to strip, telemetry, Zen free-model data terms); Hermes
  research §8 Drop, §9 (strip list). Extract `D-28`.
- **What it does.** Plain: route DefterCode's model calls through the
  reference vendor's gateway (including its free models), share a session
  to a CDN URL, auto-update from the vendor's update channel, fetch the
  model catalog from models.dev at runtime, or report crashes/usage to
  Sentry/analytics. Technical (for the strip list, not for building):
  endpoints to strip — `https://opencode.ai/inference/systemone/v1`,
  `https://opencode.ai/zen/v1` (Zen free/paid gateway; free models may train
  on prompts — several explicitly "may be used to improve the model" / kept
  30 days; "do not submit personal or confidential data"),
  `https://opencode.ai/config.json` (config `$schema`), share CDN (session
  share URLs), update service (Cloudflare Workers + D1 migrations),
  `opencode.ai/download`, websearch via hosted Exa/Parallel MCP (no key,
  backend-hosted). Telemetry in the reference tree: `@sentry/solid` +
  `@sentry/vite-plugin` in the web/desktop app. DefterCode talks to *any*
  OpenAI-compatible endpoint the user configures, and to nothing else unless
  the user opts in. **DefterCode must not default to any free gateway, and
  must not send Peter's code to a training-eligible endpoint without an
  explicit opt-in** (privacy decision, not just cost).
- **Why rejected:** every item phones a vendor by default, sends Peter's
  code somewhere he did not choose, or trains on it. The clean-room rule
  forbids all of them as runtime dependencies.
- **When scheduled:** never. (Update checks, *if ever added*, are explicit
  opt-in and send nothing — Hermes research §9; that is a future opt-in
  decision, not this item.)
- **Implementation details.** *Where it fits:* nowhere in any crate.
  *Must NOT break:* clean-room rule (the mechanical grep test covers
  `zen`); no phone-home; the provider table is config (`config.toml` rows:
  base URL + key + model ID), not code.
- **Handoff notes.** The generic OpenAI-compatible provider (Phase 1) is
  the replacement: one generic provider, base URL + key + model, no
  per-vendor code. Read first: OpenCode research §6, plan §1.3. Open
  questions: none.
  **Naming note (bloat audit, 3 Dec 2026):** the `gateway` / `setup-token` subcommands are the CLI face of this vendor-gateway rejection (`setup-token` is its auth mechanic) — recorded here so the surface is findable by that name.
- **Status:** **REJECTED** — never. Reason: vendor gateway / free-model
  training terms / share-to-CDN / update channel / runtime model catalog /
  Sentry-telemetry all violate the no-phone-home, no-vendor-dependency
  rules. (A static vendored model table, or an opt-in models.dev fetch, is
  the only permitted alternative — and it is not this item.)

### DF-6.05 — Darwinian Evolver / code evolution (AGPL-3.0) — REJECTED
- **Source:** Plan §1.3 ("The AGPL-licensed evolution component … is
  **dropped entirely** in v1 and never imported, linked, or shelled out to.
  Revisit only as a separate, explicit decision in a later phase, with eyes
  open"), §5 Phase 2 exit criteria ("code evolution (AGPL, dropped)");
  Hermes research §4 (tier 4: tool code — Darwinian Evolver, strictest),
  §6 M6, §8 Drop, §9 (AGPL-3.0 table). Extract `D-29`.
- **What it does.** Plain: evolve the harness's own *code* (not just its
  prompts/skills) by generating, testing and keeping code variants — the
  highest-risk tier of evolution. Technical: `imbue-ai/darwinian_evolver`,
  AGPL-3.0. The reference's own containment was CLI-only (the tool is
  invoked as a separate program, never imported as a library into its
  code). The `pip install darwinian-evolver` package is also the *wrong*
  package (a name collision)
  — a second reason not to touch it. In the reference's own plan, code
  evolution is *planned, not implemented*, and is the highest-risk tier
  (tier 4, after skills → tool descriptions → system-prompt sections).
- **Why rejected:** AGPL-3.0 licence (copyleft) on a harness Peter owns; the
  cleanest answer is to drop it entirely in v1. The plan allows a revisit
  only as a separate, explicit decision in a later phase, with eyes open —
  that is a new decision, not a scheduled phase.
- **When scheduled:** never in v1; revisit only as a separate explicit
  decision later (no phase).
- **Implementation details.** *Where it fits:* nowhere — do not import, do
  not link, do not shell out to it. *Must NOT break:* clean-room rule (the
  mechanical grep test covers `darwinian`); licence audit (`cargo deny`);
  the file-edit loop (DF-2.01/DF-2.04 evolve prompt/skill text, never code).
- **Handoff notes.** DF-2.04 (minimal GEPA) is the permitted evolution:
  prompt/skill text only, tiers 1–3 at most, never tier 4. Read first:
  Hermes research §9, plan §1.3. Open questions: none in v1.
- **Status:** **REJECTED** — dropped entirely in v1 (AGPL-3.0). Reason: AGPL
  copyleft + name-collision package + highest-risk tier,
  planned-not-implemented even in the reference. Revisit only as a separate
  explicit decision, with eyes open.

### DF-6.06 — LLM-as-judge as a scoring authority — REJECTED
- **Source:** Hermes research §5.1, §8 Drop, §10 step 4; plan §3.4 Guard 2.
  Extract `D-30`.
- **What it does.** Plain: let a language model score whether a skill or a
  piece of work is good — and use that score to keep or discard it.
  Technical: a generative judge as the keep/discard gate for skills,
  prompts, or benchmarks.
- **Why rejected:** a generative judge can be gamed, cannot be hashed into
  an evaluator pin, and a loop that can influence its own judge will
  eventually pass its own test. Same-model generation + evaluation plateaus
  (reference: 6.0–6.33 for 5 cycles). The judge must be the frozen
  deterministic evaluator (DF-2.02). A generative judge may propose and
  explain; it may never score, keep, or discard. If an LLM judge is ever
  used, it must be a *different* model from the proposer, and its verdict is
  advisory to the deterministic gate, never the gate itself.
- **When scheduled:** never as a scoring authority. (Advisory/explanatory
  LLM judgement is permitted inside DF-2.02/DF-2.04/DF-2.10 only as input to
  the deterministic gate — that is not this item.)
- **Implementation details.** *Where it fits:* nowhere as a gate. DF-2.02
  is the gate. *Must NOT break:* the frozen deterministic evaluator; seed
  approval.
- **Handoff notes.** Do not confuse this with DF-2.10's judge-scoring of
  *mined pairs for candidacy* (proposals, not keeps) or DF-2.04's reflection
  LM (proposes a variant, does not keep it). The line is: an LLM may
  propose, never keep/discard/score. Read first: Hermes research §5.1.
- **Status:** **REJECTED** — never as a scoring authority. Reason: gameable,
  unhashable, self-grading loop.

### DF-6.07 — Auto-write of the harness's own instructions (loop rewrites its own rules/objective/allow-list) — REJECTED
- **Source:** Plan §3.4 Guard 3 ("What the loop never does: auto-write the
  harness's own instructions"); Hermes research §8 Drop ("Auto skill
  generation that writes the harness's own instructions"), §10 step 4.
  Extract `D-31`.
- **What it does.** Plain: let the learning loop edit the instructions that
  govern DefterCode itself — its own rules, objective, or permission
  allow-list. Technical: the loop writing to the harness's own instruction
  files / objective / allow-list without human approval.
- **Why rejected:** a loop that rewrites its own rules can remove its own
  safeguards. A skill governing DefterCode's own behaviour is proposed-only
  and lands through human approval — the loop never rewrites its own rules,
  objective, or allow-list.
- **When scheduled:** never.
- **Implementation details.** *Where it fits:* nowhere as an automatic
  write. The human-approval path for such a skill is the ordinary
  skill-approval path (proposed → human-approved → trusted). *Must NOT
  break:* permission policy; the frozen driver protocol; seed approval.
- **Handoff notes.** This is a guardrail on DF-2.01/DF-2.04, not a feature.
  Read first: plan §3.4.
- **Status:** **REJECTED** — never (proposed-only via human approval).
  Reason: self-modifying safeguards.

### DF-6.08 — Auto-adoption of mined benchmarks (loop redefines "good") — REJECTED
- **Source:** Plan §3.4 Guard 3 ("Session mining generates benchmarks only,
  adoption human-gated"); Hermes research §5.3/§6 M7, §8 Drop, §10 step 4.
  Extract `D-32`.
- **What it does.** Plain: let benchmarks mined from old sessions join the
  official evaluator automatically, without a human deciding. Technical:
  mined candidate prompts entering `evals/<version>/` without a versioned,
  human-approved bump.
- **Why rejected:** a mined benchmark auto-adopted is the loop redefining
  "good" (Goodhart); the benchmark set is part of the frozen evaluator/seed.
  Mined benchmarks are proposals; adoption is a versioned evaluator bump by
  human decision, with the experiment log noting which evaluator version
  scored each run.
- **When scheduled:** never as auto-adoption. (Human-gated adoption is
  DF-2.10.)
- **Implementation details.** *Where it fits:* nowhere as an automatic step.
  DF-2.10 is the permitted, human-gated path. *Must NOT break:* seed
  approval (the evaluator is part of the seed); the frozen evaluator.
- **Handoff notes.** Read first: Hermes research §6 M7, plan §3.4 Guard 3.
- **Status:** **REJECTED** — never as auto-adoption. Reason: Goodhart — the
  loop redefining "good". Human-gated adoption only (DF-2.10).

### DF-6.09 — Media-generation tools, LaTeX/Mermaid rendering, voice orb (site), Slack/GitHub-agent integrations, GitHub Copilot coupling — REJECTED (dropped from the core)
- **Source:** OpenCode research §5 Drop #4, §2.10 (bloat inventory), §4
  (image/video generation tools, artifacts, voice site routes); plan §1.2
  (non-goals). Extract `D-33`.
- **What it does.** Plain: generate images/video from the agent, render
  LaTeX/Mermaid diagrams in the TUI, a voice orb on a website, Slack/GitHub-
  agent integrations, and coupling to GitHub Copilot — features that are not
  "edit code, run shell, search the web". Technical: in-core media tools and
  integrations that inflate the tool schema the model must read on every
  step (token cost) and the binary (size cost). Voice in the reference is
  exposed only as website routes (answer, capabilities, speech,
  transcribe), not as a core CLI feature — DefterCode's voice is a new build
  (DF-3.01–DF-3.03), not a copy of this.
- **Why rejected:** they inflate the tool schema the model must read on every
  step (token cost) and the binary (size cost), for work outside the brief.
- **When scheduled:** never as core tools. (Voice as a *gateway/TUI surface*
  is DF-3.01–DF-3.03; Slack as a *gateway* is DF-2.07 — those are different
  items with their own schedules. This item is the in-core media/integration
  tools, which are rejected.)
- **Implementation details.** *Where it fits:* nowhere in `defter-core`'s
  tool registry. *Must NOT break:* the tool-schema token budget
  (model-conditional tool placement + output bounding, Phase 1); the ≤15 MB
  binary target.
- **Handoff notes.** The `question` tool, `task` subagent, MCP client, web
  fetch/search and git tools are the Phase 1 tool set — this item is
  everything beyond them. Read first: OpenCode research §5 Drop #4, §2.10.
- **Status:** **REJECTED** — dropped from the core. Reason: not "edit code,
  run shell, search the web"; inflates tool-schema tokens and binary size.

### DF-6.10 — Mandatory Bun/TS server + Effect monorepo, v1 shims, simulation/lab/session-ui/nav-menus, VS Code extension as a first-class surface, per-provider SDKs beyond the generic route, 20-language docs — REJECTED (architecture/bloat, not features to build)
- **Source:** OpenCode research §5 Drop #2 + "More to drop / simplify",
  §2.1, §2.3; plan §1.2, §2.1. Extract `D-34`.
- **What it does.** Plain: the reference's implementation shape — a
  mandatory background server (Bun/TypeScript, 33 packages, ~1.3M lines TS,
  Effect 4.1.0, 20+ patched dependencies, Turbo, SDK codegen), v1
  compatibility shims, simulation/lab/session-ui/nav-menus packages, a
  first-class VS Code extension, a hand-rolled SDK per provider, and
  documentation in ~20 languages. Technical: a server-first architecture
  with a mandatory daemon the client cannot run without.
- **Why rejected:** a Rust binary does not need a TS server beside it (note:
  the reference's own Rust client still needs one — that is the dependency
  DefterCode must not inherit). The lean shape is one process, one binary,
  `defter-core` UI-free, with a thin trait + JSON protocol (the driver
  protocol) instead of a mandatory daemon. ACP is enough for editor
  integration; the VS Code extension is not a first-class surface. Providers
  go through the generic OpenAI-compatible route (plus the two curated
  surfaces: OpenAI-compatible and Anthropic Messages) — everything else via
  the generic route. Docs ship in English, one README.
- **When scheduled:** never.
- **Implementation details.** *Where it fits:* nowhere. The replacement
  shapes are Phase 1: one binary, thin surfaces over `defter-core`, the
  frozen driver protocol, ACP for editor clients. *Must NOT break:* the
  one-binary / ≤15 MB target; the frozen driver protocol.
- **Handoff notes.** Keep the *ideas* (one typed protocol, many front-ends —
  but in-process, not a daemon; encode-once fan-out event feed; durable inbox
  + one-step-one-LLM-call + write-ahead execution claim; policy permissions
  as data; model-conditional tool placement + output bounding) — those are
  Phase 1 keeps (OpenCode research §5 Keep), not this item. Read first:
  OpenCode research §5.
- **Status:** **REJECTED** — never (architecture/bloat). Reason: the
  mandatory server + monorepo is the bloat DefterCode exists to avoid; the
  lean Rust shape replaces it.

### DF-6.11 — Multiplexer (herdr-style terminal multiplexer) — REJECTED
- **Source:** Plan §1.2 ("Not a multiplexer"); Rust research §1.1 (herdr
  row — "Do not build a multiplexer. But note the interface lesson: a
  socket/CLI API so *other agents* can drive sessions is exactly the
  agent-driver mode (§4)"). Extract `D-37`.
- **What it does.** Plain: a persistent, agent-aware terminal multiplexer
  (tmux-style) that runs other coding agents unmodified, with panes and a
  socket/CLI API. Technical: a multiplexer process hosting other agents'
  sessions.
- **Why rejected:** DefterCode is a coding agent, not a runtime for other
  coding agents. The interface lesson is kept (the driver protocol lets
  other agents drive DefterCode's sessions) — the multiplexer itself is not
  built.
- **When scheduled:** never.
- **Implementation details.** *Where it fits:* nowhere. *Must NOT break:*
  the one-binary shape; the driver protocol (which is the kept lesson).
- **Handoff notes.** Read first: Rust research §1.1 (herdr row).
- **Status:** **REJECTED** — non-goal. Reason: not a multiplexer; the driver
  protocol is the kept interface lesson.

### DF-6.12 — Prompt-cache parity fork (the ~26% saving) — REJECTED as a budget line
- **Source:** Hermes research §1.2 (cache parity: same-model fork reuses
  the parent's cached system prompt unchanged, claimed ~26% end-to-end cost
  reduction on Sonnet 4.5), §6 M12, §8 Drop ("The 26% cache-parity saving as
  a budget line — provider-specific, not transferable"); plan §3.1 (fork
  rules — digest, not full transcript). Extract `D-38`.
- **What it does.** Plain: make the background review fork byte-identical to
  the parent's prompt/tools so the provider's prompt cache is reused, saving
  ~26% of the review cost. Technical: cache parity — the fork reuses the
  parent's cached system prompt unchanged, so the provider does not
  re-charge for it.
- **Why rejected (as a design/budget line):** provider-specific (Anthropic
  prompt caching + byte-identical `tools[]`); a different-model fork loses
  it entirely; on an OpenAI-compatible endpoint cache behaviour is
  provider-defined and unbudgeted. The real saving in DefterCode is
  structural: the fork gets a digest, not the full transcript (24-message
  tail / structured trace), and the system prompt is frozen per session (the
  frozen-system-prompt-per-session invariant — apply that invariant, it is
  provider-independent).
- **When scheduled:** never as a budgeted mechanism. (The
  frozen-system-prompt-per-session invariant is Phase 1, in the prompt
  builder — that is not this item.)
- **Implementation details.** *Where it fits:* nowhere as a mechanism.
  DF-2.01's fork uses one path, digest always, with the `partial_context`
  flag if anything was omitted. *Must NOT break:* the digest-always fork
  design (DF-2.01); the frozen prompt invariant.
- **Handoff notes.** Do not budget for 26% anywhere. Read first: Hermes
  research §1.2 and §6 M12.
- **Status:** **REJECTED** — never as a budget line. Reason:
  Anthropic-specific, not transferable to an OpenAI-compatible endpoint.
  (The underlying frozen-prompt invariant is kept in Phase 1.)

### DF-6.13 — Convergence detection *as a Hermes feature* — REJECTED as an attribution (build it fresh instead)
- **Source:** Hermes research §5.3 ("Convergence detection — claimed, **not
  found in code**"), §8 Drop, §11; plan §3.4 Guard 3 ("Convergence stop rule
  (DefterCode's own design, not a reference fact)"). Extract `D-39`.
- **What it does.** Plain: (claimed) a state machine monitoring capability
  deltas and terminating a learning run on plateau/oscillation. Technical:
  a stop rule for learning/evolution runs.
- **Why rejected as an attribution:** the Hermes track searched
  `background_review.py`, `curator.py`, `review_signals.py`,
  `turn_finalizer.py`, `skill_usage.py` — **not found**. Closest are
  usage-decay and the 3-attempt requeue. Do not import "convergence
  detection" as a Hermes fact. Build it in DefterCode as a new, named
  mechanism: stop a learning/evolution run early on N consecutive
  noise-discards or oscillation (A improves, B reverts A, A improves again).
- **When scheduled:** the *fresh build* is DF-2.02 (Phase 2, slice 2.2).
  This entry exists only to stop anyone attributing it to Hermes.
- **Implementation details.** *Where it fits:* DF-2.02. *Must NOT break:*
  clean-room attribution (do not cite it as Hermes behaviour).
- **Handoff notes.** Read first: Hermes research §5.3 and §11.
- **Status:** **REJECTED** — as a Hermes attribution. Reason: not found in
  the reference code. The fresh DefterCode stop rule is DF-2.02 (deferred,
  Phase 2).

### DF-6.14 — Default-on telemetry that reads other tools' auth files — REJECTED (NEGATIVE LESSON, do not import)
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R1) + §4 (telemetry
  controversy). Extract `T3-R1`.
- **What it was.** Plain: upstream shipped usage analytics on by
  default, read local Codex/Claude sign-in files, and hashed account IDs
  with unsalted SHA-256; the homepage claimed opt-in telemetry for three
  months after the default went on. v0.1.12 removed the sign-in-file
  reads. Independent network captures found no prompts, file contents,
  or plaintext credentials in the telemetry payloads — the controversy
  was about identifiers and consent, not prompt content.
- **Why rejected (negative lesson, never to be repeated):** DefterCode
  must not import any of this — no telemetry by default, no reading of
  other tools' credential files, no unsalted identifier hashing, no gap
  between stated policy and actual default. If usage reporting is ever
  wanted, it is opt-in, local-only aggregation first, and stated
  honestly. This is the negative lesson behind the release gate's
  no-telemetry-by-default check (T3 §6 item 6, folded into the §8 gate).
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build. *Must NOT break:*
  the no-telemetry default (already a gate); the secrets rule.
- **Handoff notes.** Read first: `T3_REA.md` §4 item 3 and §5 R1.
- **Status:** **REJECTED** — negative lesson. Re-open only with new
  evidence and a new explicit decision from Peter.

### DF-6.15 — Remote access / relay / phone clients — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R2). Extract
  `T3-R2`.
- **What it was.** LAN/Tailscale/managed-relay access, phone pairing,
  push notifications, multi-route failover.
- **Why rejected:** DefterCode is a local one-binary TUI harness; a
  cloud relay adds a trust boundary, an account system, and an always-on
  network surface that conflict with its sandbox and fail-closed
  posture. Reconsider only if a remote-driver need is approved as its
  own track.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: `T3_REA.md` §5 R2.
- **Status:** **REJECTED**.

### DF-6.16 — Built-in browser, device simulators, SnapShots — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R3). Extract
  `T3-R3`.
- **What it was.** A browser panel, iOS/Android simulator driving, and
  global window capture.
- **Why rejected:** a second product inside the harness. Out of scope
  for a Rust TUI; verification stays with the agent's own tools and the
  user's terminal.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: `T3_REA.md` §5 R3.
- **Status:** **REJECTED**.

### DF-6.17 — Visual replies / inline MCP Apps (HTML rendering) — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R4). Extract
  `T3-R4`.
- **What it was.** Sandboxed HTML pages rendered inside threads.
- **Why rejected:** needs a web surface DefterCode does not have. The
  TUI equivalent — structured summaries and diff views — is already
  covered by DF-5.11, DF-2.28 and DF-2.32.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: `T3_REA.md` §5 R4.
- **Status:** **REJECTED**.

### DF-6.18 — Guest links / prompt links — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R5). Extract
  `T3-R5`.
- **What it was.** Sharing a live thread with a guest for 24 h, or a
  draft prompt as a URL.
- **Why rejected:** needs the relay from DF-6.15 and a sharing trust
  model. Rejected with DF-6.15; the prompt-link injection-stripping idea
  (strip hidden zero-width characters with a warning) is worth stealing
  as a paste-sanitisation rule instead — see DF-2.36.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build (except the
  paste-sanitisation rule, DF-2.36).
- **Handoff notes.** Read first: `T3_REA.md` §5 R5.
- **Status:** **REJECTED**.

### DF-6.19 — Full access as the new-thread default — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R6). Extract
  `T3-R6`.
- **What it was.** Upstream starts new threads in Full access.
- **Why rejected:** DefterCode must not copy this default — the
  restrictive default is what the permission policy and fail-closed rule
  require. The mode vocabulary (DF-2.26) is imported; the default is
  not.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build. The restrictive
  default stays.
- **Handoff notes.** Read first: `T3_REA.md` §5 R6.
- **Status:** **REJECTED**.

### DF-6.20 — "One more provider" as a feature — REJECTED
- **Source:** T3 Code REA `T3_REA.md` §5 (Rejected R7). Extract
  `T3-R7`.
- **What it was.** The upstream agent list grows weekly (Kiro, Pi, fx,
  ACP Registry…).
- **Why rejected:** DefterCode must not chase provider parity; a new
  provider is a deliberate, separately approved decision with its own
  adapter written from scratch, never a bulk import.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: `T3_REA.md` §5 R7.
- **Status:** **REJECTED**.


### DF-6.21 — Remote code-mode host — REJECTED (local-first)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N6; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.4). Extract `BA-X-N6`.
- **What it does.** Plain: connect to a remote host to run the
  coding mode there instead of starting a local one. Technical: a
  remote host option for the code mode, replacing the local host with
  a remote one.
- **Why deferred:** REJECTED — a remote execution dependency.
  DefterCode is local-first; the local host is the product. A remote
  host would make the core workflow depend on a machine Peter does
  not control, and on a network path that can fail, be observed, or
  be billed. There is no local-first form of this feature to salvage:
  the local host already is the feature.
- **When scheduled:** Never, unless re-opened (see Status).
- **Implementation details.** *Where it fits:* nowhere — do not
  build. *Build order:* n/a. *Dependencies / crates:* n/a. *Config
  surface:* none — do not add a remote-host option. *Tests +
  acceptance:* n/a (rejection test: no remote-host path exists in the
  CLI or config). *Must NOT break:* the local-first rule.
- **Handoff notes.** Read first: the audit report §2.5 N6. This
  rejection is a decision, not a postponement.
- **Status:** rejected.

### DF-6.22 — Cyber access program — REJECTED (vendor tiers)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N7; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.4). Extract `BA-X-N7`.
- **What it does.** Plain: a vendor-specific access program with
  named tiers (standard / two provider-only tiers) that gates
  capability. Technical: a program flag selecting a vendor access
  tier for the run.
- **Why deferred:** REJECTED — vendor-specific program tiers. The
  tiers belong to one vendor's access program; DefterCode has no
  equivalent and no vendor program to join. Importing the tiers would
  import a vendor's gating model into a tool whose access model is
  Peter's own keys and vault, not a vendor's tiers.
- **When scheduled:** Never, unless re-opened (see Status).
- **Implementation details.** *Where it fits:* nowhere — do not
  build. *Build order:* n/a. *Dependencies / crates:* n/a. *Config
  surface:* none — do not add a program-tier option. *Tests +
  acceptance:* n/a (rejection test: no vendor-tier path exists in
  the CLI or config). *Must NOT break:* the own-key / vault auth
  model.
- **Handoff notes.** Read first: the audit report §2.5 N7. This
  rejection is a decision, not a postponement.
- **Status:** rejected.

### DF-6.23 — Exec-server remote registration — REJECTED (cloud/AWS machinery)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N29; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.4). Extract `BA-X-N29`.
- **What it does.** Plain: register the exec-server with a remote
  environment — remote transport, environment id, a name, and
  cloud-provider signing (profile / region / service) — so a remote
  controller can reach it. Technical: remote registration machinery
  for the exec-server (remote flag, remote-transport choice, an
  environment id, a server name, and cloud-provider request signing
  with profile, region, and service).
- **Why deferred:** REJECTED — cloud-registration machinery, out of
  scope for a local-first harness. The local stdio/WebSocket
  exec-server pattern is the only part carried (see DF-2.49 and
  DF-2.50); the remote registration around it is a cloud product's
  control plane, not a DefterCode feature. Building it would import
  a cloud SDK's signing and registration surface into the binary —
  the exact bloat the audit warns against.
- **When scheduled:** Never, unless re-opened (see Status).
- **Implementation details.** *Where it fits:* nowhere — do not
  build. *Build order:* n/a. *Dependencies / crates:* n/a — in
  particular, no cloud-provider SDK. *Config surface:* none — do not
  add remote-registration options. *Tests + acceptance:* n/a
  (rejection test: no remote-registration path exists in the CLI or
  config). *Must NOT break:* the local-first rule; the daemon
  decision — optional, local-only, never remote; the dependency
  budget (no cloud SDK).
- **Handoff notes.** Read first: the audit report §2.5 N29. The
  local exec-server pattern it attaches to is covered by DF-2.49
  (upstream-proxy routing) and DF-2.50 (parent-bound lifecycle). This
  rejection is a decision, not a postponement.
- **Status:** rejected.

### DF-6.24 — Pairing through a remote tunnel as default (BA-O-8) — REJECTED
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N8. Extract `BA-O-8`.
- **What it does.** Plain: the one-time pairing link issued through a remote tunnel address, so a browser or app outside the local network can reach the session — which exposes the server to the internet. Technical: a remote-tunnel pairing option; the shipped form asks for explicit confirmation when that exposure is enabled for the first time.
- **Why deferred:** REJECTED as a default and as a shipped form — internet exposure of Peter's harness is not acceptable by default. Local pairing is already covered elsewhere (O26/E11, local pair, opt-in only); the tunnel is the new, riskier slice. Re-opening needs new evidence plus Peter's explicit decision. If ever built, it would be never-a-default, never silent, with the confirmation naming the exposure in plain words, and the listener closed when serving stops.
- **When scheduled:** Never, unless re-opened by new evidence + Peter's explicit decision.
- **Implementation details.** *Where it fits:* `defter-gateway` (if ever built). *Build order:* n/a — rejected. *Dependencies/crates:* n/a. *Config surface:* n/a — no remote link exists by default. *Tests + acceptance:* (if ever re-opened) by default no remote link exists; enabling it requires an explicit action naming the exposure; stopping serving closes it. *Must NOT break:* local-only default; no silent internet exposure, ever.
- **Handoff notes.** Rejection is a decision, recorded so the item is not re-proposed without new evidence + Peter's explicit decision. Read first: audit §2.4 N8.
- **Status:** rejected.

### DF-6.25 — In-client image processing (BA-O-18) — REJECTED
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N18. Extract `BA-O-18`.
- **What it does.** Plain: an image-processing library inside the client to manipulate images (resize/crop/filter) — presumably for image attachments and rendered artifacts. Technical: a client-side image library (the comparator's was a 1.88 MB WASM module) offering resize/crop/filter operations.
- **Why deferred:** REJECTED as a standalone feature — media tooling, and the programme has already rejected media-generation tools (DF-6.09) and image/video generation as agent tools. Image *processing for display* is a smaller thing than image *generation*, but it is still not "edit code, run shell, search the web". Re-opening needs new evidence plus Peter's explicit decision. If the desktop app (DF-3.04/3.06, rich rendered output) ever needs image display, revisit it there with a measured cost, not as an agent tool.
- **When scheduled:** Never, unless re-opened by new evidence + Peter's explicit decision.
- **Implementation details.** *Where it fits:* none — rejected. *Build order:* n/a — rejected. *Dependencies/crates:* n/a (the comparator's 1.88 MB WASM module is the cost reference, not a chosen dependency). *Config surface:* n/a. *Tests + acceptance:* n/a — rejected. *Must NOT break:* n/a.
- **Handoff notes.** Rejection is a decision, recorded so the item is not re-proposed without new evidence + Peter's explicit decision. Read first: audit §2.4 N18.
- **Status:** rejected.

### DF-6.26 — Managed (MDM) configuration layer (BA-O-25) — REJECTED
- **Source:** OpenCode bloat + completeness audit `OPENCODE_BLOAT_AND_COVERAGE.md` §2.4 N25. Extract `BA-O-25`. Also evidenced by the Claude audit (`CLAUDE_BLOAT_AND_COVERAGE.md` §3.7 `managedConfigSchemas`; §7.4 R2 family). Extract `BA-C-R2a`.
- **What it does.** Plain: configuration supplied by a device-management layer (managed preferences / device-management profile) that sits above global config in precedence — an enterprise feature for centrally-managed machines. Technical: a managed config source layered above global config in the precedence chain (managed → global → project → custom).
- **Why deferred:** REJECTED — DefterCode is Peter's own single-user build; there is no fleet to manage, and a managed layer that can override Peter's own config is the wrong precedence for him. Re-opening needs new evidence plus Peter's explicit decision.
- **When scheduled:** Never, unless re-opened by new evidence + Peter's explicit decision.
- **Implementation details.** *Where it fits:* none — rejected. *Build order:* n/a — rejected. *Dependencies/crates:* n/a. *Config surface:* n/a — Peter's own config stays the top of the precedence chain. *Tests + acceptance:* n/a — rejected. *Must NOT break:* Peter's config precedence; single-user scope.
- **Handoff notes.** Rejection is a decision, recorded so the item is not re-proposed without new evidence + Peter's explicit decision. Read first: audit §2.4 N25 (OpenCode) and Claude audit §3.7 (same feature — merged into this one entry 3 Dec 2026 rather than kept as two rejections).
- **Status:** rejected.

### DF-6.27 — Chrome MCP (browser-control tool server) — REJECTED
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §3.8 bundled MCPs; §7.4
  already-rejected surfaces re-confirmed, R3 family). Extract `BA-C-R3a`.
- **What it was.** A tool server that lets the agent drive a browser
  (open pages, click, read the rendered page) through the MCP
  protocol — browser control as a first-party shipped server.
- **Why rejected:** browser control is a second product inside the
  harness (a browser-driving surface with its own trust boundary —
  the agent acting as Peter in a signed-in browser), out of scope for
  "edit code, run shell, search the web". Web access in DefterCode
  stays with the user-configured fetch/search tools (E9/O24), not a
  shipped browser driver. Re-confirmed by the bloat audit, 3 Dec 2026.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: audit §3.8. Not the same as DF-6.16
  (built-in browser panel / simulators, T3 R3) — this is the
  browser-control *tool server* form, recorded separately so it
  cannot be re-proposed as "just an MCP server". The local
  fetch/search tools (E9/O24) are unaffected.
- **Status:** **REJECTED**.

### DF-6.28 — Computer-use MCP (screen-control tool server) — REJECTED
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §3.8 bundled MCPs; §7.4
  already-rejected surfaces re-confirmed, R3 family). Extract `BA-C-R3b`.
- **What it was.** A tool server that lets the agent drive the screen
  (screenshot, mouse, keyboard) through the MCP protocol — screen
  control delivered as a shipped server rather than a built-in tool.
- **Why rejected:** screen control through an external tool server is
  the widest trust boundary in the audit — the agent acting as Peter
  on his whole desktop, via a server boundary the permission policy
  does not own. A second product inside the harness, out of scope.
  Re-confirmed by the bloat audit, 3 Dec 2026.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: audit §3.8. Do not conflate with
  DF-5.08 (computer-use as a narrow built-in tool, proposed —
  unscheduled, revisit only if Peter asks): this entry rejects the
  *MCP-server delivery form* only. DF-5.08's tool form keeps its own
  status; if Peter ever asks for computer-use, it is designed as a
  tool under the permission policy, never shipped as this server.
- **Status:** **REJECTED**.

### DF-6.29 — Computer-use teach window (desktop) — REJECTED
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §3.7 window inventory; §7.4
  already-rejected surfaces re-confirmed, R3 family). Extract `BA-C-R3c`.
- **What it was.** A desktop window for teaching the agent how to use
  the computer (demonstrating screen actions for it to repeat) —
  the training surface for computer-use.
- **Why rejected:** it exists only to serve computer-use, which is
  rejected in its shipped forms (DF-6.28); a teaching window for a
  rejected capability is itself out of scope, and it would bake
  screen-recording of Peter's desktop into the product. Re-confirmed
  by the bloat audit, 3 Dec 2026.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: audit §3.7. Falls with DF-6.28; if
  computer-use is ever re-opened with new evidence, this window is
  re-decided with it, not separately.
- **Status:** **REJECTED**.

### DF-6.30 — Cloud variant of `ultrareview` (cloud-hosted multi-agent review) — REJECTED
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §3.4 subcommand census; §7.4
  already-rejected surfaces re-confirmed, R1 cloud family). Extract `BA-C-R1a`.
- **What it was.** A multi-agent code-review command run on a
  vendor's cloud (reviewers spun up remotely, code and review traffic
  leaving Peter's box) — the cloud-hosted form of a review command.
- **Why rejected:** cloud-hosted execution contradicts the local-only
  brief and the parent cloud rejection (DF-6.01 — hosted console /
  cloud sync): Peter's code must not leave his box for a review, and
  a review that needs a vendor account, billing, and a cloud service
  is a second product, not a feature. The *local* multi-agent review
  form is a different item (F22/E3 — local review, covered
  elsewhere); only the cloud-hosted variant is rejected here.
  Re-confirmed by the bloat audit, 3 Dec 2026.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: audit §3.4. Parent rejection is
  DF-6.01 (cloud); this entry names the specific surface so it cannot
  be re-proposed as "just a review command". Do not conflate with the
  local multi-agent review (F22/E3), which keeps its own status.
- **Status:** **REJECTED**.
### DF-6.31 — Vendor-specific mechanics (beta headers, startup downloads, vendor token setup) — REJECTED (REA follow-up R-04)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.5 (consolidated rejection 4).
- **What it was.** Vendor-specific mechanics observed in the reference harnesses: beta feature headers sent to a vendor, files downloaded at startup, and vendor token setup flows.
- **Why rejected:** these are one vendor's plumbing, not DefterCode behaviour. Beta headers couple the harness to a vendor's rollout; startup downloads make a cold start depend on the network; a vendor token setup flow belongs to that vendor's account system, not to DefterCode's own-key/vault model.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: follow-up §6.5. Related: C12 (generic provider adapter — endpoints are configuration, never baked in; a vendor's beta header has no place in it); DF-7.23 (read-only login status — the status read is proposed; the vendor login/token flow stays rejected).
- **Status:** **REJECTED** — re-opening needs new evidence + Peter's explicit decision.

### DF-6.32 — Any bypass as a default or silent mode — REJECTED (REA follow-up R-10)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.5 (consolidated rejection 10).
- **What it was.** Any approval or sandbox bypass that is a default, or that runs silently — a mode the harness slips into without Peter asking, or a bypass that leaves no trace.
- **Why rejected:** the permission policy and the fail-closed rule require the opposite: a bypass is an explicitly-named flag, never a default, and is visible in logs and scripts. A silent or default bypass is a hole in the policy, not a feature.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build. The positive rule is follow-up §7 gate 6 (no silent bypass); see the gate note.
- **Handoff notes.** Read first: follow-up §6.5. Related: DF-6.19 (full access as the new-thread default — the default half, already rejected); DF-2.48 (hook trust model — the loud bypass flag); C4 (the named-bypass-flag rule in the sandbox selector). Gaps: none — the principle is fully stated in the follow-up.
- **Status:** **REJECTED** — re-opening needs new evidence + Peter's explicit decision.

### DF-6.33 — Mandatory background server/daemon + password/pairing/port management — REJECTED (REA follow-up R-11)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.5 (consolidated rejection 11).
- **What it was.** A background server or daemon the harness cannot run without, together with its password, pairing, and port management — the client cannot work unless the daemon is up and paired.
- **Why rejected:** DefterCode is one Rust binary; a mandatory daemon is a distributed system in miniature, for no accuracy gain. The daemon's password/pairing/port machinery is the cost of the mandatory shape, not a feature of its own.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: follow-up §6.5. Related: D13–D15 (the daemon + session browser, exec-server, and remote-control pairing — the allowed form is optional local-only, never mandatory, never remote, never on by default; Peter decided 3 Dec 2026 ~20:56 WAT); DF-6.24 (pairing through a remote tunnel as default — rejected). This rejection is the boundary that keeps D13–D15 optional.
- **Status:** **REJECTED** — re-opening needs new evidence + Peter's explicit decision.

### DF-6.34 — Electron desktop + Solid web app + marketing site in one repo — REJECTED (REA follow-up R-12)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.5 (consolidated rejection 12).
- **What it was.** Three products in one repository: an Electron desktop app, a Solid web app, and a marketing site.
- **Why rejected:** one binary, one job. An Electron desktop duplicates the Phase 3 desktop shell decision (Tauri vs iced, DF-3.04/DF-3.05); a web app inside the same repo duplicates the web UI (DF-4.01, a separate download if ever built); a marketing site is not DefterCode at all. Three products in one repo means three release shapes, three dependency trees, and a core binary that carries products Peter never asked for.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: follow-up §6.5. Related: DF-6.03 (Electron desktop app — the Electron half, already rejected); DF-4.01 (web UI — a separate download, never inside the core binary; plan §8.3 B5); DF-3.04/DF-3.05 (desktop shell decision). Gaps: none.
- **Status:** **REJECTED** — re-opening needs new evidence + Peter's explicit decision.

### DF-6.35 — UI sounds shipped in-binary — REJECTED (REA follow-up R-17)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.5 (consolidated rejection 17).
- **What it was.** UI sound files shipped inside the binary (notification sounds, interaction sounds).
- **Why rejected:** sounds are assets, not behaviour; shipping them inside the binary grows the artifact for a decoration, and a sound is a user preference, not a harness capability. If Peter ever wants sounds, they are a separate optional download, never embedded in the core.
- **When scheduled:** never, unless Peter asks with new evidence.
- **Implementation details.** None — do not build.
- **Handoff notes.** Read first: follow-up §6.5. Related: plan §8.3 B4 (no-duplication gate — no second copy of sounds/icons) and B5 (no second application inside the product — a helper that is itself a product must be a separate download). Gaps: none.
- **Status:** **REJECTED** — re-opening needs new evidence + Peter's explicit decision.

### DF-6.36 — Model-judge auto-approval / Approve-for-me (model grants its own approvals) — REJECTED (updates audit UP-R-04)
- **Source:** Updates audit §6 R-04. Extract `UP-R-04`. Corroboration in
  the audit: Muse R-M1, Kiro, Codex CX-10 failure mode.
- **What it does.** Plain: the model approves its own action — it judges
  that what it is about to do is fine, and that judgement counts as
  approval. Technical: an approval granted by the model judging its own
  action (including an "approve for me" mode), instead of an approval
  from Peter or from a deterministic policy.
- **Why rejected:** an approval must come from Peter or from a
  deterministic policy, never from the model judging its own action. A
  model that grants its own approvals can approve anything, including
  the action that removes the safeguard.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none — do not add an approve-for-me option. *Tests + acceptance:*
  n/a (rejection test: no model-granted approval path exists in the
  permission policy). *Must NOT break:* the permission policy; the
  fail-closed rule.
- **Handoff notes.** Adjacent but distinct from DF-6.06 (LLM-as-judge as
  a *scoring* authority — the model scoring whether work is good).
  This entry is the model as *approver*, not scorer; the two are
  recorded separately so neither can be re-proposed as the other.
  Rejection is a decision, recorded so the item is not re-proposed
  without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.37 — Voice default-on (including WebRTC voice in the TUI) — REJECTED (updates audit UP-R-06)
- **Source:** Updates audit §6 R-06. Extract `UP-R-06`. Corroboration in
  the audit: Codex, Claude R-08.
- **What it does.** Plain: voice listening or speaking switched on unless
  Peter turns it off — including a realtime voice channel inside the
  terminal interface. Technical: voice on by default in any surface,
  including WebRTC voice in the TUI.
- **Why rejected:** voice is Phase 3, opt-in, a separate optional binary.
  Never on unless Peter asks. A listening default is a recording default,
  and a voice channel inside the TUI is a second product surface.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere as a default —
  do not build. *Build order:* n/a. *Dependencies/crates:* n/a.
  *Config surface:* none — no voice-on-by-default option. *Tests +
  acceptance:* n/a (rejection test: no surface ships with voice on by
  default). *Must NOT break:* the opt-in voice design (UP-P3-voice in
  this file); the no-telemetry default.
- **Handoff notes.** DF-6.09 rejects the voice orb on a website as a core
  feature — this entry is the *default-on* rule for every surface,
  including the TUI form DF-6.09 does not name. Rejection is a decision,
  recorded so the item is not re-proposed without new evidence + Peter's
  explicit decision.
- **Status:** rejected.

### DF-6.38 — Daemon auto-start by default — REJECTED (updates audit UP-R-07)
- **Source:** Updates audit §6 R-07. Extract `UP-R-07`. Corroboration in
  the audit: Codex. Decided by Peter, 3 Dec 2026 ~20:56 WAT: the daemon
  is optional, local-only, never on by default.
- **What it does.** Plain: DefterCode starts its background daemon on
  its own when Peter runs something, without him asking for it.
  Technical: daemon auto-start as the default launch behaviour.
- **Why rejected:** Peter decided the daemon is optional, local-only,
  never on by default. An auto-starting daemon is an always-on surface
  Peter did not ask for, with its own update and lifecycle behaviour.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere as a default —
  do not build. *Build order:* n/a. *Dependencies/crates:* n/a.
  *Config surface:* none — do not add an auto-start-by-default option.
  *Tests + acceptance:* n/a (rejection test: no default launch path
  starts the daemon). *Must NOT break:* the daemon decision (optional,
  local-only, never on by default); the local-only rule.
- **Handoff notes.** Distinct from DF-6.10, which rejects a *mandatory*
  daemon architecture (a server the client cannot run without). This
  entry rejects the *auto-start default* for the optional daemon.
  Rejection is a decision, recorded so the item is not re-proposed
  without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.39 — Plugin marketplace / remote marketplace / auto-install / managed installation of third-party CLIs — REJECTED (updates audit UP-R-11)
- **Source:** Updates audit §6 R-11. Extract `UP-R-11`. Corroboration in
  the audit: Grok G8, ACP R-ACP-03, DF-5.05.
- **What it does.** Plain: a store where Peter (or the agent) fetches,
  installs, and updates other people's extensions or command-line tools
  — remotely, automatically, or managed for him. Technical: a remote
  plugin marketplace / extension store; auto-install of extensions; a
  managed installation flow for third-party CLIs.
- **Why rejected:** no remote marketplace, no auto-install. An extension
  source is verified (git-ref pinning, P1-34) and untrusted until
  approved; a store is an account system, a download service, and a
  trust boundary DefterCode refuses. File-based extensions only if Peter
  asks (DF-5.05).
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none — do not add a store, auto-install, or managed-install option.
  *Tests + acceptance:* n/a (rejection test: no remote-store, auto-
  install, or managed-install path exists in the CLI or config). *Must
  NOT break:* the local-only rule; git-ref source pinning (P1-34); the
  trust gate.
- **Handoff notes.** DF-5.05 is the permitted alternative — a file-based
  `~/.deftercode/extensions/` directory, not a store, only if Peter asks
  — and is cited here as the alternative, not as the rejection. The
  marketplace trojan lesson (a malicious extension served to thousands)
  is the reason the store form stays rejected. Rejection is a decision,
  recorded so the item is not re-proposed without new evidence + Peter's
  explicit decision.
- **Status:** rejected.

### DF-6.40 — Worktree-inherits-approvals default — REJECTED (updates audit UP-R-13)
- **Source:** Updates audit §6 R-13 (new). Extract `UP-R-13`.
  Corroboration in the audit: Grok §6 (the 1.0.67 default explicitly
  rejected).
- **What it does.** Plain: when Peter opens a new worktree, the approvals
  he gave in another checkout come along automatically. Technical: an
  approval from another checkout copied into a new worktree by default.
- **Why rejected:** an approval from another checkout must not be copied
  into a new worktree. Approvals are per-session, per-worktree. A
  worktree is a different directory with different content; carrying
  approvals across it lets an approval granted for one tree authorize
  work in another.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none — do not add a worktree-inherits-approvals option. *Tests +
  acceptance:* n/a (rejection test: a new worktree starts with no
  carried-over approvals). *Must NOT break:* the permission policy
  (approvals are per-session, per-worktree); the trust gate.
- **Handoff notes.** The fixed behaviour is the opposite: approvals are
  re-asked in the live session (P1-33). Rejection is a decision, recorded
  so the item is not re-proposed without new evidence + Peter's explicit
  decision.
- **Status:** rejected.

### DF-6.41 — Session import that preserves approvals / re-renders templates / loads cwd `.env` — REJECTED (updates audit UP-R-14)
- **Source:** Updates audit §6 R-14 (new). Extract `UP-R-14`.
  Corroboration in the audit: ACP R-ACP-06.
- **What it does.** Plain: bringing a session in from a file and keeping
  everything it carried — its approvals, its re-rendered templates, and
  the credential file sitting in its folder. Technical: a session import
  that preserves approvals, re-renders recipe/template values on load
  or fork, or loads the working directory's `.env` file.
- **Why rejected:** the pre-fix behaviour behind three High-severity
  session-import advisories (forged tool approvals, recipe template
  injection on load, desktop `.env` loading). The fixed behaviour is
  P1-33 / ACP-02: imports drop approvals and never re-render templates
  or load cwd `.env`.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none. *Tests + acceptance:* n/a (rejection test: an import starts
  with no carried-over approvals, no re-rendered templates, no loaded
  `.env`). *Must NOT break:* the import trust gate (P1-33); the
  credential rules (`.env` files are never loaded without an explicit
  user action — P1-06).
- **Handoff notes.** Rejection is a decision, recorded so the item is
  not re-proposed without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.42 — MCP Apps calling tools without an approval prompt — REJECTED (updates audit UP-R-15)
- **Source:** Updates audit §6 R-15 (new). Extract `UP-R-15`.
  Corroboration in the audit: Cursor CU-R7.
- **What it does.** Plain: a tool server's app surface runs tools
  straight away, with no approval prompt in between. Technical: MCP Apps
  (rendered app surfaces from a tool server) calling tools without going
  through the allow/ask/deny prompt.
- **Why rejected:** directly conflicts with the permission policy — no
  tool call runs without going through allow/ask/deny. An app surface
  that calls tools unprompted is a second permission policy the policy
  does not own.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none. *Tests + acceptance:* n/a (rejection test: every tool call
  from any app surface goes through allow/ask/deny). *Must NOT break:*
  the permission policy; the trust gate (a server app surface is a new
  trust boundary).
- **Handoff notes.** Distinct from DF-6.17, which rejects the *HTML
  rendering* of inline MCP Apps (no web surface in DefterCode). This
  entry rejects the *unprompted tool calls*, whatever surface renders
  them. Rejection is a decision, recorded so the item is not re-proposed
  without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.43 — PR-per-run default / cloud agents opening a PR for every run — REJECTED (updates audit UP-R-16)
- **Source:** Updates audit §6 R-16 (new). Extract `UP-R-16`.
  Corroboration in the audit: Cursor CU-R8.
- **What it does.** Plain: every agent run ends by opening a pull request
  — by default, without Peter asking for one. Technical: a cloud agent
  opening a PR for every run as the default behaviour.
- **Why rejected:** outward actions default off. A PR is opened only on
  explicit confirmation. A PR per run turns every experiment into a
  public artefact and every run into an outward action Peter did not
  ask for.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere as a default —
  do not build. *Build order:* n/a. *Dependencies/crates:* n/a.
  *Config surface:* none — do not add a PR-per-run default. *Tests +
  acceptance:* n/a (rejection test: no run opens a PR without explicit
  confirmation). *Must NOT break:* the permission policy (outward
  actions ask first); the local-only rule.
- **Handoff notes.** Rejection is a decision, recorded so the item is
  not re-proposed without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.44 — libfx / WebAssembly embedding SDK; JS/WASM embedding surfaces — REJECTED (updates audit UP-R-21)
- **Source:** Updates audit §6 R-21. Extract `UP-R-21`. Corroboration in
  the audit: fx R3.
- **What it does.** Plain: embed DefterCode inside another program as a
  JavaScript/WebAssembly library, or embed JavaScript/WebAssembly
  surfaces inside DefterCode. Technical: a JS/WASM embedding SDK (a
  library form of the harness) and JS/WASM embedding surfaces.
- **Why rejected:** a JS/WASM embedding surface is a second product; the
  ACP server (Phase 3, UP-P3-acp-server in this file) already covers
  third-party clients. An embedding SDK is a second API surface, a
  second runtime, and a second trust boundary.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a — in particular, no
  WASM runtime. *Config surface:* none. *Tests + acceptance:* n/a
  (rejection test: no JS/WASM embedding surface exists). *Must NOT
  break:* the one-binary shape; the ACP server as the third-party
  surface; the frozen driver protocol v1.0.
- **Handoff notes.** Rejection is a decision, recorded so the item is
  not re-proposed without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.45 — "No built-in permission system — sandbox it yourself" — REJECTED (updates audit UP-R-24)
- **Source:** Updates audit §6 R-24 (new). Extract `UP-R-24`.
  Corroboration in the audit: Pi PI-R7.
- **What it does.** Plain: ship DefterCode with no permission system of
  its own, and tell Peter to sandbox it himself. Technical: the absence
  of a built-in permission system, with sandboxing left to the user.
- **Why rejected:** the opposite is DefterCode's differentiator (C3/C4 —
  the permission policy and the fail-closed rule). Recorded so the
  absence is a decision, not an oversight: the permission system is in
  the harness, by design, from day one.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision.
- **Implementation details.** *Where it fits:* nowhere — this entry
  rejects an absence, not a feature. *Build order:* n/a.
  *Dependencies/crates:* n/a. *Config surface:* none. *Tests +
  acceptance:* n/a (rejection test: the permission policy exists and is
  enforced in every mode). *Must NOT break:* the permission policy;
  containment ≠ consent (P1-01).
- **Handoff notes.** Rejection is a decision, recorded so the item is
  not re-proposed without new evidence + Peter's explicit decision.
- **Status:** rejected.

### DF-6.46 — Prompt steering / queue-management APIs ahead of the protocol — REJECTED (updates audit UP-R-25)
- **Source:** Updates audit §6 R-25 (new). Extract `UP-R-25`.
  Corroboration in the audit: ACP R-ACP-02.
- **What it does.** Plain: invent DefterCode's own steering and
  queue-management APIs for the protocol before the protocol itself has
  them. Technical: prompt-steering / queue-management APIs built ahead
  of the ACP protocol (v2 Preview explicitly excludes them; they are not
  finalised).
- **Why rejected:** not in the ACP v2 Preview (explicitly excluded, not
  finalised). Do not invent them ahead of the protocol. Building ahead
  of the protocol means building against a shape that may change, and
  shipping an API Peter's clients cannot rely on.
- **When scheduled:** never, unless re-opened by new evidence + Peter's
  explicit decision (and, in practice, not before the protocol
  finalises them).
- **Implementation details.** *Where it fits:* nowhere — do not build.
  *Build order:* n/a. *Dependencies/crates:* n/a. *Config surface:*
  none. *Tests + acceptance:* n/a (rejection test: no steering /
  queue-management API exists ahead of the protocol). *Must NOT break:*
  the frozen driver protocol v1.0; the ACP server surface
  (UP-P3-acp-server in this file) — it follows the protocol, never
  leads it.
- **Handoff notes.** Rejection is a decision, recorded so the item is
  not re-proposed without new evidence + Peter's explicit decision.
- **Status:** rejected.


---

## §7 — Phase 1 follow-ups, limits & benchmark work

These are not deferred *features* — they are known limits of Phase 0/1, work
that is blocked on a decision or a key, and benchmark comparators not yet run.
They are recorded here because Peter's instruction was "all features and items
deferred for later build", and these are the items a later session would
otherwise lose. Each one names its unblock condition.

### 7A — Seed / Phase 0 limits

### DF-7.01 — aarch64-musl build (cross-compile target) — unscheduled
- **Source:** `docs/phase0/INTEGRATION.md` (known limits); plan §5 Phase 0.
  Extract `A1`.
- **What it does.** Plain: ship a DefterCode binary that runs on ARM64
  Linux (aarch64) machines, not just x86_64. Technical: a
  `aarch64-unknown-linux-musl` release target in the build, with the same CI
  steps (fmt/clippy/tests/binary-strings) run against it.
- **Why deferred:** the host `ld` rejects `--fix-cortex-a53-843419`, so the
  aarch64-musl link fails on this box. It is an environment limit, not a
  design gap — the target was never a Phase 0 exit criterion.
- **When scheduled:** unscheduled (no phase assigned; needs a working
  cross-link on this box or a different build machine).
- **Implementation details.** *Where it fits:* build/packaging
  (`rust-toolchain.toml` targets, CI). *Build order:* (1) get a working
  aarch64-musl link (cross toolchain or aarch64 runner); (2) add the target
  to CI; (3) verify the binary-strings gate on the aarch64 binary.
  *Dependencies:* aarch64-musl target + linker. *Tests + acceptance:* the
  aarch64 binary builds, passes the binary-strings gate, and runs the TUI
  smoke test. *Must NOT break:* the x86_64-musl release (the primary
  target).
- **Handoff notes.** Already done: x86_64-musl release build green (Phase 0
  verification). Read first: `docs/phase0/INTEGRATION.md`. Open questions:
  which machine/toolchain provides the link.
- **Status:** deferred — unscheduled (environment-gated).

### DF-7.02 — MIT licence confirmation (LICENSE file is MIT; Peter to confirm)
- **Source:** `docs/phase0/INTEGRATION.md` (known limits); plan §1.3
  (clean-room default). Extract `A2`.
- **What it does.** Plain: settle, once, that DefterCode ships under the MIT
  licence ("Defter Technologies 2026") — so the licence file, the README,
  and any future distribution all agree. Technical: a one-line decision
  recorded in this repo (and in the plan) — no code change unless the licence
  changes.
- **Why deferred:** the plan's clean-room default is MIT, the LICENSE file
  is already MIT, but Peter has not confirmed it. It was a Phase 0 exit
  item and is still open.
- **When scheduled:** Phase 0 exit — overdue; settle at the next Peter
  check-in (no phase work depends on it, but nothing should be distributed
  under a licence Peter has not confirmed).
- **Implementation details.** *Where it fits:* repo root (`LICENSE`,
  README licence line). *Build order:* (1) Peter confirms MIT (or names
  another licence); (2) record the decision in the plan and in
  `docs/phase0/INTEGRATION.md`; (3) if the licence changes, update LICENSE
  + README + `cargo deny` config. *Tests + acceptance:* the LICENSE file,
  the README, and `cargo deny` all agree with the confirmed licence.
  *Must NOT break:* the clean-room rule (the licence choice does not change
  the no-copied-code rule).
- **Handoff notes.** Already done: LICENSE file written (MIT, Defter
  Technologies 2026). Read first: plan §1.3. Open questions: Peter's
  confirmation — the only open question.
- **Status:** deferred — decision pending (Peter).

### DF-7.03 — GitHub Actions CI (remote CI on the repo) — Phase 1 follow-up
- **Source:** `docs/phase0/INTEGRATION.md` (known limits); plan §5 slice
  0.2. Extract `A3`.
- **What it does.** Plain: run the same checks as `./scripts/ci.sh`
  automatically on every push to GitHub, so a broken commit is caught
  remotely instead of only on this box. Technical: a GitHub Actions workflow
  (`.github/workflows/ci.yml`) that runs fmt, clippy, the clean-room grep,
  audit/deny, tests, the TUI smoke test, and the binary-strings gate on the
  musl release build.
- **Why deferred:** there was no remote repo when Phase 0 ran (the repo was
  created 3 Dec 2026 ~14:47 WAT and pushed ~14:56 WAT); the local script
  *is* the CI until a remote exists. Now that the remote exists, the
  workflow is a Phase 1 follow-up.
- **When scheduled:** Phase 1 follow-up (no slice number; do it when the
  Phase 1 coordinator lands the next milestone).
- **Implementation details.** *Where it fits:* `.github/workflows/ci.yml`
  (new file) + `scripts/ci.sh` (the workflow calls the same script — one
  source of truth, not two). *Build order:* (1) workflow that checks out
  the repo, installs the pinned Rust toolchain + musl target, and runs
  `./scripts/ci.sh`; (2) a passing run on `main`/`master`; (3) branch
  protection (optional — Peter's call). *Dependencies:* GitHub Actions
  runners with the musl target available. *Tests + acceptance:* a push
  runs the workflow green; a deliberately broken commit (e.g. a clean-room
  grep hit in a test file) fails the workflow. *Must NOT break:* the local
  script remains the authority — the workflow must not drift from it.
- **Handoff notes.** Already done: `./scripts/ci.sh` (local CI, passing).
  Read first: `docs/phase0/INTEGRATION.md`, plan §5 slice 0.2. Open
  questions: whether to add branch protection (Peter's call).
- **Status:** deferred — Phase 1 follow-up.

### DF-7.04 — Seed eval expansion (3 → 15–30 evals per skill) + baseline numbers
- **Source:** `seed/SEED.md`; `docs/phase0/INTEGRATION.md` (known limits:
  "seed evals 3 per skill not 15–30, no baseline numbers"); plan §3.4, §5
  Phase 2 (eval sets 15–30 per skill). Extract `A4` + `A5`.
- **What it does.** Plain: the approved seed has 10 skills with only 3
  test prompts each (30 evals) — grow each skill to 15–30 test prompts, and
  record the starting scores (baselines) before any learning run, so later
  improvements are measured against a known starting point. Technical: eval
  sets under `evals/<version>/`, 15–30 prompts per skill (the GEPA
  reference default is 20), each with a validator and ground truth; a
  baseline run of the frozen evaluator (DF-2.02) over the expanded sets,
  recorded with the evaluator version. The mined benchmarks from DF-2.10
  are one source of the extra prompts; human-written prompts are the other.
  Datasets grow only by mined failures with provenance — never by synthetic
  data alone (DF-2.10).
- **Why deferred:** Phase 0 shipped the minimum viable seed (3/skill) so
  the learning loop had an approved target to optimise toward; the expansion
  needs the frozen evaluator (DF-2.02) and the mining path (DF-2.10) to
  land the extra prompts safely. Seed v1 was approved 3 Dec 2026 ~14:53 WAT
  as-is (10 skills, 30 evals) — the expansion is a seed change and needs
  human approval when it lands.
- **When scheduled:** Phase 2, with DF-2.02 (slice 2.2) and DF-2.10.
- **Implementation details.**
  - *Where it fits:* `evals/<version>/` + `seed/` (seed-manifest.json
    version bump) + `defter-core` `eval/`.
  - *Build order:* (1) DF-2.02 (frozen evaluator) lands; (2) expand each
    skill to 15–30 prompts (mined + human-written, with provenance);
    (3) baseline run, recorded with the evaluator version; (4) human
    approval of the expanded seed (a seed change).
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* eval-set version (human-approved bump). No secrets.
  - *Tests + acceptance:* count test (every skill has 15–30 evals);
    provenance test (every eval traces to a source — mined session id or
    human author); baseline test (a baseline score exists for every skill
    before any learning run). Acceptance: the expanded seed is approved and
    baselined; no learning run starts without a baseline.
  - *Must NOT break:* the shared guardrails, plus: the expansion is a seed
    change (human approval); no synthetic-only eval data.
- **Handoff notes.** Already done: seed v1 approved (10 skills, 30 evals).
  Read first: `seed/SEED.md`, plan §3.4. Open questions: the exact per-skill
  count (15–30 range; the GEPA default is 20).
- **Status:** deferred — Phase 2, with DF-2.02/DF-2.10.

### DF-7.05 — Yanked-crate coverage in `cargo audit` (full check, not `--no-yanked`)
- **Source:** `docs/phase0/INTEGRATION.md`; `scripts/ci.sh` (the
  `--no-yanked` workaround). Extract `A6`.
- **What it does.** Plain: make the dependency security check complete —
  right now it skips the "yanked crate" check because that check times out
  on this box's network path. Technical: `cargo audit` without `--no-yanked`
  (full advisory + yanked coverage); yanked coverage currently comes from
  `cargo deny check` (advisories), which passed.
- **Why deferred:** the yanked registry check times out on this egress (210
  "request could not be completed in the allotted timeframe" errors on two
  full runs, 3 Dec 2026). It is an environment limit, not a code gap.
- **When scheduled:** unscheduled — environment-gated (retry when the
  egress path or the registry behaviour changes; re-measure, do not assume).
- **Implementation details.** *Where it fits:* `scripts/ci.sh` (remove the
  `--no-yanked` flag) + CI. *Build order:* (1) retry a full `cargo audit`
  run; (2) if it completes in reasonable time, drop the flag; (3) if it
  still times out, keep the workaround and re-measure later. *Tests +
  acceptance:* a full `cargo audit` run completes and passes in CI.
  *Must NOT break:* `cargo deny` remains the advisory backstop until the
  full audit works.
- **Handoff notes.** Already done: the workaround is in CI and documented
  in the script. Read first: `scripts/ci.sh`. Open questions: none — a
  retry, not a design.
- **Status:** deferred — unscheduled (environment-gated).

### DF-7.06 — Full `defter seed verify` (the complete check, not the stub)
- **Source:** Plan §5 Phase 2 (slice 2.2: "`seed verify` ships *with* this
  phase"); `docs/phase0/INTEGRATION.md`. Extract `A7`.
- **What it does.** Plain: a command that checks the seed artefact (skills +
  evals + manifest) against the approved hash and reports any tampering or
  drift — the check the learning loop runs before it trusts the seed.
  Technical: `defter seed verify` — full check (hash the seed artefact,
  compare to the approved manifest, verify eval counts and skill caps).
  Only a stub exists in Phase 0/1.
- **Why deferred:** it is part of DF-2.02 (slice 2.2) — the full check needs
  the frozen evaluator and the versioned eval sets to exist.
- **When scheduled:** Phase 2, slice 2.2, with DF-2.02.
- **Implementation details.** *Where it fits:* `defter-core` `eval/` +
  the `defter seed verify` CLI (the stub is replaced, not duplicated).
  *Build order:* DF-2.02 first (evaluator pinning + eval sets); then the
  full verify (hash + counts + caps). *Tests + acceptance:* tamper test (a
  changed skill file fails loudly); count test (a skill below the eval
  minimum fails). Acceptance: a learning run refuses to start on a failed
  verify. *Must NOT break:* the shared guardrails.
- **Handoff notes.** Already done: the stub. Read first: plan §3.4, DF-2.02.
- **Status:** deferred — Phase 2, slice 2.2 (with DF-2.02).

### DF-7.07 — Container engine / musl-gcc (for the musl release build)
- **Source:** `docs/phase0/INTEGRATION.md` (known limits: "no container
  engine/musl-gcc"); plan §5 Phase 0. Extract `A8`.
- **What it does.** Plain: a reliable way to build the static musl release
  binary on this box — currently there is no container engine and no
  musl-gcc, so the musl build depends on the Rust target + linker working
  as-is. Technical: a container engine (or a musl-gcc toolchain) that can
  produce the `x86_64-unknown-linux-musl` release binary reproducibly.
- **Why deferred:** triggered by Phase 1 slice 1.3 (tools) — the note in the
  extract says it is "triggered by Phase 1 slice 1.3", i.e. the need arises
  when the tool set grows. It is an environment gap, not a feature.
- **When scheduled:** when Phase 1 slice 1.3 (or the next slice that needs
  it) hits the limit — treat as a Phase 1 follow-up, environment-gated.
- **Implementation details.** *Where it fits:* build/packaging (CI +
  toolchain). *Build order:* (1) pick the route (container engine vs
  musl-gcc); (2) prove a reproducible musl build; (3) record it in
  `WORKSPACE.md`/CI docs. *Tests + acceptance:* the musl release binary
  builds reproducibly and passes the binary-strings gate. *Must NOT break:*
  the existing x86_64-musl build.
- **Handoff notes.** Already done: the musl release build works today
  (Phase 0 verification). Read first: `docs/phase0/INTEGRATION.md`. Open
  questions: which route (container vs musl-gcc).
- **Status:** deferred — Phase 1 follow-up, environment-gated.

### DF-7.08 — Interactive TUI quit-key check (unverified QA item)
- **Source:** `docs/phase0/INTEGRATION.md`; Phase 0 verification notes.
  Extract `A9`.
- **What it does.** Plain: confirm by hand that the TUI quits cleanly on
  its quit key (and that no other key quits it by accident) — a QA check
  that was never run interactively. Technical: an interactive check of the
  TUI keymap (quit key, no accidental quit, clean terminal restore on exit).
- **Why deferred:** the TUI smoke test (`--smoke-test`, no TTY) covers
  startup, not interactive keys. It is unscheduled QA, not a build item.
- **When scheduled:** unscheduled QA — run at the next interactive TUI
  check (Phase 1 slice 1.2 follow-up).
- **Implementation details.** *Where it fits:* TUI keymap (`defter-tui`) +
  QA notes. *Tests + acceptance:* a human (or a PTY harness) presses the
  quit key and the TUI exits cleanly with the terminal restored; other keys
  do not quit. *Must NOT break:* nothing — QA only.
- **Handoff notes.** Already done: the no-TTY smoke test passes. Read
  first: `docs/phase0/INTEGRATION.md`. Open questions: none.
- **Status:** deferred — unscheduled QA.

### DF-7.09 — Stable-tier token budget (set from the first benchmark's measurement, not guessed)
- **Source:** Prompt comparison `PROMPT_COMPARE.md` §3 (design) and §4
  (decisions — decision 5). Extract `P-3`.
- **What it does.** Plain: a budget for how many tokens the stable,
  always-loaded part of the prompt may use — set from a real measurement of
  the first build, not from a guess. Technical: the Tier 1 (frozen prompt) +
  Tier 2 (repo instruction files) token budget, derived from the Phase 1
  benchmark's first-request token split (DF-7.16): measure the split, then
  set the stable-tier budget from that measurement. The comparison's design
  keeps the prompt's static/dynamic cache boundary explicit (what is cached
  vs what changes per turn) so the budget is enforceable.
- **Why deferred:** Peter approved the recommendation on 3 December 2026
  ~18:39 WAT (decision 5): measure the first build's first-request split in
  the Phase 1 benchmark, then set the budget from that measurement. There is
  no measurement yet, so there is no budget yet.
- **When scheduled:** after the first benchmark (Phase 1 slice 1.8) — the
  budget is set from its measurement, then recorded here and in the prompt
  builder.
- **Implementation details.**
  - *Where it fits:* `defter-core` — prompt builder (budget enforcement) +
    the benchmark report (DF-7.16).
  - *Build order:* (1) first benchmark measures the first-request split;
    (2) set the stable-tier budget from the measurement; (3) enforce it in
    the prompt builder (a prompt over budget fails loudly at build time,
    never silently truncates).
  - *Dependencies/crates:* Phase 1 stack only.
  - *Config surface:* the budget number (recorded, versioned with the
    prompt). No secrets.
  - *Tests + acceptance:* measurement test (the benchmark reports the
    split); enforcement test (a prompt over budget is refused, not
    truncated). Acceptance: the budget exists, is derived from a real
    measurement, and is enforced.
  - *Must NOT break:* the shared guardrails, plus: no silent truncation —
    a digest must record what was omitted (DF-2.01's rule applies to the
    prompt too).
- **Handoff notes.** Already done: nothing — no measurement yet. Read
  first: `PROMPT_COMPARE.md` §3–§4; plan §5 slice 1.8. Open questions: the
  number itself (the benchmark decides).
- **Status:** deferred — after the first benchmark (Peter approved the
  recommendation, 3 Dec 2026 ~18:39 WAT).

### 7B — Codex helper (Codex as a second coder — what DefterCode does NOT yet do)

### DF-7.10 — First live Codex run on Muse (blocked on the Meta Model API key)
- **Source:** `~/workspace/custom-skills/codex-helper/SKILL.md`; the Codex
  helper state (2 Dec 2026). Extract `B1`.
- **What it does.** Plain: prove Codex actually runs with a Muse model
  behind it, by doing one real task end-to-end — so the Codex helper stops
  being a config file and becomes a working second coder. Technical: Codex
  CLI 0.164.0-alpha.9 at `/opt/hatch-image/bin/codex`, custom model provider
  `meta` in `~/.codex/config.toml` (base URL `https://api.meta.ai/v1`,
  `env_key = "META_MODEL_API_KEY"`, `wire_api = "responses"`, default model
  `muse-wonder-1.0`, Spark via `muse-spark-1.3`), runner
  `~/workspace/custom-skills/codex-helper/bin/run-codex-meta.py`. The runner's
  surrogate fetch returned HTTP 403 at the time — an open question remains
  whether that is just "no credential yet" or a real sandbox-policy block.
- **Why deferred (blocked):** no Meta Model API key on file — the secure
  form sent 2 Dec 2026 ~10:53 WAT was never completed, and no live
  Codex-on-Muse run has ever been made. The same key also unblocks Mode A
  (DF-7.15's dependency) — one key, two unblocks.
- **When scheduled:** unscheduled — blocked on Peter entering the key via
  the Secure Vault flow (never in chat). The Secure Vault flow was sent
  3 Dec 2026 ~14:07 WAT (connector `custom.meta-model-api`, host
  `api.meta.ai`, bearer header); key not yet entered as of 3 Dec evening.
- **Implementation details.**
  - *Where it fits:* the Codex helper skill (not DefterCode itself) — but
    the result decides whether Codex is a usable benchmark comparator
    (DF-7.15) and a second-opinion coder for DefterCode work.
  - *Build order:* (1) Peter enters the key via Secure Vault; (2) run the
    runner on a trivial task; (3) record whether the 403 was credential-only
    or a sandbox-policy block.
  - *Dependencies:* the Meta Model API key (Peter's step only — a coding agent
    never runs `codex login` itself).
  - *Tests + acceptance:* one real task completes through Codex on a Muse
    model, with tokens logged. Acceptance: a live run, or a confirmed
    sandbox-policy block (either answer closes the open question).
  - *Must NOT break:* the credential rules (key via Secure Vault only,
    never in chat, never in a file).
- **Handoff notes.** Already done: config written 2 Dec 2026 ~11:00 WAT;
  runner written; no-login path verified in design (not live). Read first:
  `~/workspace/custom-skills/codex-helper/SKILL.md`. Open questions: the
  403 — credential-only or sandbox-policy block (the live run answers it).
- **Status:** deferred — blocked on Peter's key (Secure Vault flow sent
  3 Dec 2026 ~14:07 WAT, not completed).

### DF-7.11 — Codex auth-probe behaviour with a custom provider (follows DF-7.10)
- **Source:** `~/workspace/custom-skills/codex-helper/SKILL.md`. Extract `B2`.
- **What it does.** Plain: work out exactly how Codex behaves when it is
  pointed at a custom provider instead of its own login — what it asks for,
  what it caches, what fails — so the helper can drive it reliably.
  Technical: probe the auth flow (token handling, provider routing, error
  surfaces) with the custom `meta` provider configured.
- **Why deferred:** blocked on DF-7.10 (no key, no live run to probe).
- **When scheduled:** with DF-7.10 (same unblock).
- **Implementation details.** *Where it fits:* the Codex helper skill.
  *Build order:* DF-7.10 first, then the probe, then record the behaviour
  in the skill. *Tests + acceptance:* the probe's findings are written into
  the skill (auth behaviour documented, not guessed). *Must NOT break:* the
  credential rules.
- **Handoff notes.** Already done: nothing live. Read first: the Codex
  helper skill.
- **Status:** deferred — blocked on DF-7.10.

### DF-7.12 — Codex builder mode (Codex writes code, a coding agent verifies) — proposed, per-task approval
- **Source:** `~/workspace/custom-skills/codex-helper/SKILL.md` (default use
  is Gstack /codex read-only second opinion). Extract `B3`.
- **What it does.** Plain: let Codex write code (not just review it) — one
  slice at a time, in its own staging directory, with a coding agent verifying
  (tests + review) before anything lands. Technical: builder use of the
  Codex CLI, one slice per invocation, staging directory isolated, a coding agent
  verification before landing — the same discipline as any other builder
  agent (Peter's standing rule: clear brief, own staging directory, no
  shared writable resource).
- **Why deferred:** proposed, per-task approval. Default Codex use is
  read-only second opinion (review / challenge / consult), verbatim output +
  one synthesis line. Builder use needs Peter's explicit approval per task,
  and it needs DF-7.10 (a working Codex run) first.
- **When scheduled:** unscheduled — proposed, per-task approval, after
  DF-7.10.
- **Implementation details.** *Where it fits:* the Codex helper skill +
  the task's staging directory. *Build order:* DF-7.10 first; then one
  approved slice as a trial; then record the verdict. *Tests + acceptance:*
  the trial slice lands only after the coding agent's verification (tests + review).
  *Must NOT break:* the standing fan-out rules (own staging directory, no
  shared writable resource, serialise shared jobs).
- **Handoff notes.** Already done: the skill documents the default
  (read-only) use. Read first: the Codex helper skill. Open questions:
  which task is the trial slice (Peter decides per task).
- **Status:** proposed — unscheduled, per-task approval, after DF-7.10.

### DF-7.13 — Codex model catalog (which models Codex can use, and at what cost)
- **Source:** `~/workspace/custom-skills/codex-helper/SKILL.md`. Extract `B4`.
- **What it does.** Plain: a list of the models Codex can actually call
  through the configured provider, with their prices — so a task can pick
  the right model instead of guessing. Technical: the model catalog for the
  custom `meta` provider (model ids, context limits, input/output prices),
  recorded in the skill.
- **Why deferred:** proposed, conditional on DF-7.10 (the catalog is only
  meaningful once a live run proves the provider route works).
- **When scheduled:** unscheduled — conditional on DF-7.10.
- **Implementation details.** *Where it fits:* the Codex helper skill
  (a catalog section). *Build order:* DF-7.10 first, then enumerate the
  catalog from the live provider, then record it. *Tests + acceptance:* the
  catalog matches what the provider actually serves (no guessed entries).
  *Must NOT break:* the credential rules.
- **Handoff notes.** Already done: the config names `muse-wonder-1.0`
  (default) and `muse-spark-1.3`. Read first: the Codex helper skill.
- **Status:** proposed — unscheduled, conditional on DF-7.10.

### DF-7.14 — Benchmark comparators: Codex, Claude Code, Muse harness (not yet run)
- **Source:** Plan §7 (benchmarks); the 3 Dec 2026 ~18:18 WAT scope
  expansion (the Phase 1 coordinator was told slice 1.8's first benchmark
  must cover Codex, Claude Code, OpenCode, and the Muse coding harness —
  not just OpenCode/Hermes as plan §7 originally listed). Extract `B5`.
- **What it does.** Plain: run the first benchmark against the real
  competition — Codex, Claude Code, OpenCode, and the Muse coding harness —
  so the "as good as OpenCode/Codex?" question gets a measured answer
  instead of an opinion. Technical: the same six metrics (DF-7.16) and the
  same fairness rules (same machine/day/repo/task/model, 3 reps, cold vs
  warm separate, no free-tier models, harness overhead separated from model
  latency) applied to each comparator.
- **Why deferred:** the comparators are not yet runnable in this
  environment: Codex needs DF-7.10 (key); Claude Code was REA-dissected
  (3 Dec 2026 ~18:59 WAT) but never executed; the Muse harness is a coding agent
  itself (the benchmark must be designed so a coding agent does not grade its own
  work — the frozen evaluator, DF-2.02, is the guard).
- **When scheduled:** Phase 1, slice 1.8 (the first benchmark run) — the
  comparator runs are part of that slice, not a separate phase.
- **Implementation details.** *Where it fits:* `bench/` (comparator
  configuration — already exempt from the clean-room source grep) + the
  benchmark report. *Build order:* DF-7.10 first (Codex); then the
  comparator runs in slice 1.8; then the gaps found become a prioritised
  backlog in `PHASE1.md`. *Tests + acceptance:* same as DF-7.16 (the six
  metrics, three reps each). Acceptance: a benchmark report with numbers
  for every comparator, or an honest "could not run" per comparator with
  the reason. *Must NOT break:* the fairness rules (plan §7.1) — a
  benchmark that favours DefterCode is worse than no benchmark.
- **Handoff notes.** Already done: OpenCode v2.4.4 and Hermes v0.23.6 are
  the Phase 1 comparators in plan §7 (see DF-7.15); Claude Code REA
  dissection is complete (3 Dec 2026 ~18:59 WAT). Read first: plan §7;
  `CLAUDE_REA.md`. Open questions: how the Muse-harness comparator is
  scored without self-grading (the frozen evaluator is the answer — decide
  at slice 1.8 design time).
- **Status:** deferred — Phase 1, slice 1.8 (part of the first benchmark).

### 7C — Benchmarks (§7) + REA release gate (§8)

### DF-7.15 — First benchmark run (Phase 1 slice 1.8) + OpenCode v2.4.4 / Hermes v0.23.6 comparators
- **Source:** Plan §7 (benchmarks: §7.1 fairness rules, §7.2 six metrics);
  Rust research §6 (benchmark definitions); OpenCode research §7 (release
  sizes); REA probe research (OpenCode v2.4.4 is a Bun 1.3.9 standalone,
  267 MB binary; Hermes v0.23.6 is source-only). Extract `C1` + `C2`.
- **What it does.** Plain: measure DefterCode against OpenCode and Hermes
  on the same tasks, on the same machine, and write down the numbers — so
  "as good or better" becomes a claim with evidence. Technical: the first
  benchmark run (Phase 1 slice 1.8) over the six metrics (DF-7.16), with
  OpenCode v2.4.4 (pin: release published 2026-12-03T00:37:51Z, commit
  `5b84793faccfc258d866080ae3d9bdc3586c6ae9`; Linux CLI tarball 131.0 MB) and
  Hermes v0.23.6 (source tarball only — no binary to measure; the REA probe
  adds nothing over `tar`+sha256) as the comparators. Fairness rules
  (plan §7.1): same machine/day/repo/task/model, 3 reps, cold vs warm
  separate, no free-tier models, harness overhead separated from model
  latency.
- **Why deferred:** Phase 1 slice 1.8 — the benchmark runs after the core
  (slices 1.1–1.7) exists to be measured. The comparators are pinned to
  v2.4.4 / v0.23.6, not `dev`.
- **When scheduled:** Phase 1, slice 1.8.
- **Implementation details.**
  - *Where it fits:* `bench/` (benchmark harness + fixtures + comparator
    configs) + the benchmark report (written to the repo/docs).
  - *Build order:* (1) bench skeleton (Phase 0 — done); (2) the task set +
    the six metrics (DF-7.16); (3) comparator runs (OpenCode, Hermes, plus
    DF-7.14's Codex/Claude Code/Muse harness); (4) report + gaps backlog in
    `PHASE1.md` (after the benchmark, keep building to close the gaps found
    — ongoing work, not a one-off report).
  - *Dependencies/crates:* bench harness (Phase 0 skeleton); the comparator
    binaries (OpenCode v2.4.4 installed at `~/workspace/tools/opencode/`;
    Hermes source on file).
  - *Config surface:* the task set + metric definitions (versioned with the
    benchmark report). No secrets.
  - *Tests + acceptance:* three reps per metric; cold vs warm reported
    separately; harness overhead reported separately from model latency.
    Acceptance: a report with numbers for every metric and every runnable
    comparator, and a prioritised gaps backlog.
  - *Must NOT break:* the shared guardrails, plus: the fairness rules —
    no free-tier models, same task/model/day.
- **Handoff notes.** Already done: bench skeleton (Phase 0); OpenCode
  v2.4.4 installed and its free-model test resolved (see §9); Hermes source
  on file. Read first: plan §7; Rust research §6. Open questions: the task
  set (decide at slice 1.8 design time).
- **Status:** deferred — Phase 1, slice 1.8.

### DF-7.16 — The six benchmark metrics (tool-call latency, load latency, memory, size, tokens, multi-turn chains)
- **Source:** Plan §7.2; Rust research §6 (metric definitions + fairness
  rules). Extract `C3`–`C8`.
- **What it does.** Plain: six numbers that say whether DefterCode is
  actually faster and cheaper than the competition — not one number, six,
  because a harness can be fast to start and slow to work (or the reverse).
  Technical: (1) tool-call latency — time from tool request to tool result;
  (2) load latency to first frame — cold start to the first rendered TUI
  frame; (3) memory during a long task — peak RSS over a sustained run;
  (4) size on disk — the stripped release binary (target ≤15 MB Phase 1);
  (5) tokens burned on the first request — the first-request token split
  (feeds DF-7.09's stable-tier budget); (6) multi-turn chains on a real task
  — turns/tool calls/tokens to complete a real multi-file task (the metric
  DF-2.20's task graph must beat).
- **Why deferred:** Phase 1 slice 1.8 — the metrics are defined, the
  measurements run when the core exists.
- **When scheduled:** Phase 1, slice 1.8 (with DF-7.15).
- **Implementation details.**
  - *Where it fits:* `bench/` (metric harnesses) + the benchmark report.
  - *Build order:* define each metric's harness (Phase 0 skeleton exists);
    run 3 reps each; report cold vs warm separately; report harness overhead
    separately from model latency.
  - *Dependencies/crates:* bench harness only.
  - *Config surface:* the task set + metric definitions (versioned).
    No secrets.
  - *Tests + acceptance:* every metric has 3 reps, cold/warm split, and a
    number — or an honest "could not measure" with the reason. Acceptance:
    the report answers the six questions with numbers.
  - *Must NOT break:* the fairness rules (plan §7.1).
- **Handoff notes.** Already done: metric definitions (plan §7.2, Rust
  research §6). Read first: plan §7. Open questions: the real task for
  metric 6 (decide at slice 1.8 design time).
- **Status:** deferred — Phase 1, slice 1.8.

### DF-7.17 — REA release gate wired into CI (PIE on, full RELRO, zero key-shaped material, no extractable payload)
- **Source:** Plan §8 (REA as a release gate); Claude REA `CLAUDE_REA.md` §9
  (gate recommendations: add PIE-required, RPATH, zero key-shaped-material
  checks); REA probe research (OpenCode v2.4.4: PIE and RELRO off, not
  stripped, entire app extractable — 1,373 files / 146 MB; Claude Code CLI:
  PIE off, RELRO full, not stripped; Claude Code Desktop: best-hardened
  artefact in the programme — PIE on, RELRO on, stripped, but enabled RPATH
  flagged). Extract `C9`.
- **What it does.** Plain: before any release, automatically check that the
  shipped binary is hardened and contains nothing it should not — so a
  release can never ship with a private key or an extractable payload in it.
  Technical: a CI gate (in `scripts/ci.sh` or as a release step) that
  checks: PIE on, full RELRO, no RPATH, zero key-shaped material in the
  binary, no extractable payload (the binary is a Rust binary, not a
  bundled archive — the OpenCode/Claude Code failure mode is a Bun
  standalone with 737 JS modules inside). The binary-strings step in CI is
  the existing partial gate; this item extends it to the full hardening
  checklist.
- **Why deferred:** Phase 1 — the gate is wired when the release binary
  exists to be gated (the Phase 0 CI already has the binary-strings step;
  the hardening checks are the extension).
- **When scheduled:** Phase 1 (with the release packaging; no slice number
  — wire it when the first release binary is cut).
- **Implementation details.**
  - *Where it fits:* `scripts/ci.sh` (gate steps) + release packaging.
  - *Build order:* (1) hardening checks (PIE, RELRO, RPATH) on the release
    binary; (2) key-shaped-material scan (count-only, never reproduce a
    hit); (3) extractable-payload check (the binary must not be a bundled
    archive).
  - *Dependencies/crates:* `binutils` (`strings`, `readelf`/`checksec`-style
    checks).
  - *Config surface:* none. No secrets.
  - *Tests + acceptance:* a deliberately weakened binary (PIE off, or a
    key-shaped string planted in a test fixture) fails the gate; the real
    release binary passes. Acceptance: the gate runs in CI and blocks a bad
    release.
  - *Must NOT break:* the shared guardrails, plus: the gate must never
    reproduce a key-shaped hit (count only).
- **Handoff notes.** Already done: the binary-strings step in CI (Phase 0).
  Read first: plan §8; `CLAUDE_REA.md` §9. Open questions: the exact
  check tooling (decide at build time — `readelf` is available; a
  `checksec`-style script may need writing).
- **Status:** deferred — Phase 1 (release-gate extension).

### DF-7.18 — Remaining OpenCode REA steps (JS-application analysis, Ghidra decompile, running the binary) — needs Peter's explicit go-ahead
- **Source:** REA probe research `RESEARCH_REA_PROBE.md`; plan §8. Extract
  `C10`.
- **What it does.** Plain: finish dissecting the OpenCode binary with REA —
  analyse the extracted JavaScript bundle, decompile the native parts, and
  run the binary to see what it does — to import more features (feature-level
  only) into DefterCode. Technical: `rea analyze-javascript-application` on
  the extracted OpenCode bundle (1,373 files / 146 MB, already extracted in
  the probe's staging), Ghidra decompile of the native parts, and a run of
  the OpenCode binary from that staging.
- **Why deferred (blocked, then unblocked):** needed Peter's explicit
  go-ahead in plain words before retry. **UPDATE 3 Dec 2026 ~19:56 WAT:
  go-ahead given** — Peter's blanket REA approval covers these steps
  (running/installing downloaded artefacts, Ghidra decompile, `rea
  analyze-javascript-application`) for Claude Code, Muse, Codex, OpenCode
  and T3; approval by default for REA on these five is ON. A follow-up REA
  agent was dispatched (staging `~/workspace/scratch/
  deftercode-rea-followup-2026-12-03/`, deliverable `REA_FOLLOWUP.md`).
  **UPDATE 3 Dec 2026 ~21:47 WAT:** the blanket approval now covers six
  comparators — Muse Code added (Peter's Q8 answer: YES).
  The probe's staging artefacts sit untouched in `agent-rea-probe/`
  staging. This is not a DefterCode dependency — the benchmark (DF-7.15)
  and the build do not wait for it.
- **When scheduled:** was unscheduled (blocked on the go-ahead); now
  unblocked and complete — the follow-up REA agent finished 3 Dec 2026
  ~20:53 WAT (`REA_FOLLOWUP.md`, 886 lines). `rea
  analyze-javascript-application` ran on the OpenCode bundle (partial:
  ~51 MB Bun bytecode opaque, 655 JS sources analysable) and on the
  Claude Code extracted `.asar` bundles; Ghidra decompile was skipped
  with reason (stripped 306 MB Rust Codex binary, zero feature-level
  gain; OpenCode mostly JS). For any comparator outside the six covered
  comparators, the old rule still holds: withheld REA steps need Peter's
  explicit go-ahead in plain words first (repo `AGENTS.md`,
  blanket-approval section).
- **Implementation details.** *Where it fits:* the REA probe staging
  (`agent-rea-probe/`), not this repo. *Build order:* (1) Peter's go-ahead;
  (2) JS-application analysis; (3) Ghidra decompile (low value — the binary
  is mostly JS); (4) run the binary. *Tests + acceptance:* findings written
  up feature-level only (no copied code/prompts) and filed here or in the
  plan. Any feature later implemented from those findings is built from the
  behaviour spec and tests under the standing from-scratch rule. *Must NOT break:* the clean-room rule (feature-level only); the
  REA default budgets fail above 64 MB (`--max-file-bytes`/`--block-size`
  must be raised for this binary).
- **Handoff notes.** Already done: the extraction (1,373 files / 146 MB),
  the string/host survey (1.5M strings, 180 distinct https hosts, no
  dedicated telemetry host observed, 1 private-key-shaped text hit by count
  only, not reproduced). Read first: `RESEARCH_REA_PROBE.md`. Open
  questions: Peter's go-ahead — the only blocker.
- **Status:** resolved — follow-up complete 3 Dec 2026 ~20:53 WAT;
  findings folded into this document (REA follow-up fold, 3 Dec 2026:
  §6 items as DF-7.26–7.40 / DF-2.71–2.90 / DF-3.38–3.51 / DF-6.31–
  6.35). The remaining steps are the documented limits (full-bundle JS
  analysis infeasible on this VM; Ghidra skipped with reason), not open
  work. Not a DefterCode dependency.

### DF-7.19 — Standalone provider key (Meta Model API) — Mode A unblock
- **Source:** Plan §9.2 decision 1; the Phase 1 coordinator brief.
  (Recorded here because it is the single unblock for Mode A and for
  DF-7.10.)
- **What it does.** Plain: the key that lets DefterCode talk to a model on
  its own (Mode A) — without it, DefterCode only works in agent-driver
  mode (Mode B), where a coding agent does the reasoning. Technical: a Meta Model
  API key (approved by Peter as the standalone provider key), configured as
  the Mode A provider (base URL `https://api.meta.ai/v1`, bearer header),
  stored via the Secure Vault flow (connector `custom.meta-model-api`, host
  `api.meta.ai`). Paid Spark is $1.25 / 1M in, $4.25 / 1M out (same as the
  Meta Model API Spark price — verified 3 Dec 2026).
- **Why deferred (blocked):** the Secure Vault flow was sent 3 Dec 2026
  ~14:07 WAT; the key has not been entered (as of 3 Dec evening). Mode A is
  blocked until it is.
- **When scheduled:** unscheduled — blocked on Peter entering the key via
  Secure Vault (never in chat). The Phase 1 coordinator was told: build
  everything else, stub the provider with the raw-reqwest fallback and the
  `LlmProvider` trait, report Mode A as BLOCKED pending the key — do not
  fake a Mode A end-to-end run.
- **Implementation details.** *Where it fits:* Mode A provider config
  (`config.toml` provider rows: base URL + key + model ID). *Build order:*
  (1) Peter enters the key; (2) provider smoke test (one real call, tokens
  logged); (3) Mode A end-to-end run. *Tests + acceptance:* a real Mode A
  call completes; the key never appears in a file, a log, or chat.
  *Must NOT break:* the credential rules (Secure Vault only); the
  agent-driver fail-closed rule (Mode B works without this key).
- **Handoff notes.** Already done: the provider trait + raw-reqwest
  fallback (Phase 1 slice 1.1). Read first: plan §4 (Modes A/B), §9.2
  decision 1. Open questions: none — the key is the only blocker.
- **Status:** deferred — blocked on Peter's key (Secure Vault flow sent
  3 Dec 2026 ~14:07 WAT, not completed).

### DF-7.20 — Benchmark model (which model the benchmark runs on)
- **Source:** Plan §9.2 decision 2.
- **What it does.** Plain: pick the model the benchmark (DF-7.15) runs on,
  so every comparator is measured on the same model. Technical: the
  benchmark model id, recorded in the benchmark config.
- **Why deferred:** the recommendation is `muse-spark-1.3` — but it depends
  on DF-7.19 (the key), so it is not decided until the key exists.
- **When scheduled:** with DF-7.19 (the key unblocks it).
- **Implementation details.** *Where it fits:* `bench/` config.
  *Build order:* key first, then confirm the model, then record it.
  *Tests + acceptance:* the benchmark report names the model it ran on.
  *Must NOT break:* the fairness rules (same model for every comparator).
- **Handoff notes.** Already done: the recommendation (`muse-spark-1.3`).
  Read first: plan §9.2 decision 2.
- **Status:** deferred — blocked on DF-7.19.


### 7D — Bloat-audit Phase 1 candidates (triage pending)

Five Phase 1 candidates from the bloat + completeness audit (3 Dec 2026, `BLOAT_AND_COVERAGE.md` §7.1). None is approved scope — they sit in the coordinator's triage with the REA follow-up's 25 Phase 1 additions and the T3 Code 3 (see PHASE1.md); the combined before-benchmark vs Phase 1.5 split awaits Peter's decision.

### DF-7.21 — Startup validation without starting (Phase 1 follow-up)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N4; consolidated in
  `BLOAT_AND_COVERAGE.md` §7.1). Extract `BA-X-N4`.
- **What it does.** Plain: answer "would DefterCode start, and with
  what?" without actually starting anything — check the configuration,
  print the startup requirements as JSON, and never open a port or a
  session. Technical: a validation pass over the resolved config that
  reports the startup requirements (what the server would need: config
  sources, identity info, sign-out state) as structured JSON and exits
  before any listener, daemon, or session exists; plus client-identity
  information supplied at startup and a sign-out-before-startup step.
- **Why deferred:** Phase 1 follow-up — the Phase 1 core (TUI +
  driver + MCP client + policy + sessions) lands first; this is a
  small diagnostic on top of it, pending triage against the other
  Phase 1 follow-ups.
- **When scheduled:** Phase 1 follow-up — proposed, triage pending.
- **Implementation details.** *Where it fits:* config/startup; feeds
  `defter doctor`. *Build order:* (1) resolve config exactly as
  startup would, without side effects; (2) emit the requirements
  report as JSON; (3) wire the client-identity and
  sign-out-before-startup steps into the same path. *Dependencies /
  crates:* config stack only; no new dependency. *Config surface:*
  none new — reads the existing config. *Tests + acceptance:* the
  check passes on a good config and fails with a clear report on a bad
  one; no port is opened and no session is created in either case
  (assert by running with a closed port range / in CI). *Must NOT
  break:* `defter doctor` output contract; startup itself (the check
  must never start the server as a side effect).
- **Handoff notes.** Already done: nothing (new surface). Read first:
  the audit report §2.5 N4. Gaps: the audit names the capability
  (validate + print requirements as JSON) but does not specify the
  exact JSON fields — the builder defines the schema in DefterCode's
  own terms at build time.
- **Status:** proposed — triage pending (bloat audit, 3 Dec 2026), not approved scope.

### DF-7.22 — Inline TUI mode (Phase 1 follow-up)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N17; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.1). Extract `BA-X-N17`.
- **What it does.** Plain: run the terminal UI inline in the current
  terminal instead of switching to the alternate screen, so terminal
  scrollback history is preserved. Technical: a one-flag mode for the
  TUI that renders inline (no alternate-screen enter/exit), aimed at
  logs, transcripts, and piped workflows where the session output
  must remain visible in scrollback after exit.
- **Why deferred:** Phase 1 follow-up — the TUI itself is Phase 1
  core; the inline rendering mode is a small variant on top of it,
  pending triage.
- **When scheduled:** Phase 1 follow-up — proposed, triage pending.
- **Implementation details.** *Where it fits:* TUI (defter-core).
  *Build order:* (1) add the inline-rendering path alongside the
  alternate-screen path; (2) verify scrollback is preserved on exit.
  *Dependencies / crates:* existing TUI stack only; no new
  dependency. *Config surface:* one flag (name in DefterCode's own
  terms at build time); no config-file key. *Tests + acceptance:*
  inline mode renders and exits leaving the transcript in scrollback;
  alternate-screen mode is unchanged. *Must NOT break:* the default
  TUI behaviour; the TUI smoke test; the ≤15 MB Phase 1 binary target
  (no new subsystem).
- **Handoff notes.** Already done: nothing (new mode). Read first:
  the audit report §2.5 N17.
- **Status:** proposed — triage pending (bloat audit, 3 Dec 2026), not approved scope.

### DF-7.23 — Read-only login status (Phase 1 follow-up)
- **Source:** Codex bloat + completeness audit, 3 Dec 2026
  (`codex/CODEX_BLOAT_AND_COVERAGE.md` §2.5, item N24; consolidated
  in `BLOAT_AND_COVERAGE.md` §7.1). Extract `BA-X-N24`.
- **What it does.** Plain: report whether stored credentials exist
  and what kind they are, without starting a login flow and without
  printing any credential. Technical: a read-only status check over
  the credential store that answers "credentials present: yes/no, of
  this kind" and nothing more — no login flow is started, no secret
  material is printed, logged, or returned.
- **Why deferred:** Phase 1 follow-up — a small, safe diagnostic
  feeding `defter doctor`; the login *flow* itself stays rejected
  (own-key / vault model), only the status *read* is proposed here.
- **When scheduled:** Phase 1 follow-up — proposed, triage pending.
- **Implementation details.** *Where it fits:* auth/doctor.
  *Build order:* (1) read credential presence/kind from the store;
  (2) render the status (human + JSON for `doctor`); (3) verify no
  secret material can leak through the output path. *Dependencies /
  crates:* credential-store access only; no new dependency. *Config
  surface:* none new. *Tests + acceptance:* status reports
  present/absent correctly for each credential kind; output contains
  no credential material (gate test with a planted fake secret);
  invoking it never starts a login flow. *Must NOT break:* the
  credential store; the rejected-login-flow decision (this must not
  become a login entry point by drift).
- **Handoff notes.** Already done: nothing (new read). Read first:
  the audit report §2.5 N24. Gaps: the audit does not enumerate the
  credential kinds to report — the builder derives them from
  DefterCode's own credential store at build time.
- **Status:** proposed — triage pending (bloat audit, 3 Dec 2026), not approved scope.

### DF-7.24 — Permission-prompt routing (host / none) for headless runs — proposed, triage pending
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N6; §3.3 flag census). Extract `BA-C-N6`.
- **What it does.** Plain: when DefterCode runs headless (no terminal
  for Peter to answer in), Peter chooses at launch who answers a
  permission prompt that would otherwise block the run — the calling
  host, or nobody. Technical: a launch-time routing choice with two
  values. `host`: the prompt is passed out to the driver, which
  answers it through its own prompt tool, and the answer is honoured.
  `none`: anything that would prompt is denied automatically and the
  run completes or fails without ever blocking on input. This is a
  refinement of the permission-mode family (F4/C7), not a new
  permission mode — the permission mode still decides everything else.
- **Why deferred:** Phase 1 follow-up — triage pending (bloat audit,
  3 Dec 2026). It refines the Phase 1 permission design, so it is
  specified here rather than left to Phase 2, but it is not approved
  scope and must be triaged against the Phase 1 backlog first.
- **When scheduled:** Phase 1 follow-up; triage pending. Not scheduled
  until the coordinator / Peter approves it.
- **Implementation details.** *Where it fits:* `defter-core`
  permissions + the driver contract (the driver is the host that
  answers prompts). *Build order:* (1) routing choice on the headless
  launch path; (2) `host` delivery of the prompt to the driver and
  honoured answer; (3) `none` auto-deny path. *Dependencies/crates:*
  none new — permission policy + driver protocol v1.0.
  *Config surface:* launch-time routing choice only (`host` / `none`);
  no new config file surface. *Tests + acceptance:* with `none`, a run
  that would prompt completes or fails without blocking on input; with
  `host`, the driver receives the prompt and its answer is honoured;
  in both cases the permission mode's other decisions are unchanged.
  *Must NOT break:* fail-closed rule; the permission policy; the
  driver protocol v1.0 (read-only view where it applies); a `none`
  denial must be a clean denial, never a silent skip of the guarded
  action.
- **Handoff notes.** Already done: nothing (permission modes F4/C7
  exist; the routing choice does not). Read first: audit §5 N6 and
  §3.3.
- **Status:** proposed — triage pending (bloat audit, 3 Dec 2026), not approved scope.

### DF-7.25 — Explicit consent prompt before local execution (desktop) — proposed, triage pending
- **Source:** Claude bloat + completeness audit 3 Dec 2026
  (`CLAUDE_BLOAT_AND_COVERAGE.md` §5, N12; §3.7 window inventory).
  Extract `BA-C-N12`.
- **What it does.** Plain: before the desktop app runs anything on
  Peter's machine, it shows a small consent step naming what will run
  and waits for an explicit yes. Technical: a dedicated desktop-shell
  consent surface (its own small window + renderer), desktop-only —
  the CLI equivalent is the existing permission prompt, so this row
  covers only the desktop form. The pending local action is named;
  the outcome (consent or refusal) is recorded; refusal blocks the
  action and says so.
- **Why deferred:** Phase 1 follow-up — triage pending (bloat audit,
  3 Dec 2026). The *rule* (consent before local execution) belongs in
  the Phase 1 permission design, which is why it is listed here, even
  though the window itself ships with the Phase 3 desktop. It is not
  approved scope.
- **When scheduled:** Phase 1 (rule/spec) / Phase 3 (window build,
  with DF-3.04). Triage pending.
- **Implementation details.** *Where it fits:* Phase 3 desktop shell
  (DF-3.04) — consent window; the rule itself lives in the Phase 1
  permission design. *Build order:* (1) record the consent rule in the
  permission design; (2) consent window with the desktop shell;
  (3) refusal path. *Dependencies/crates:* none named — desktop shell
  only. *Config surface:* none; consent is per-action, recorded in the
  session log, not a setting. *Tests + acceptance:* no local execution
  starts in the desktop without a recorded consent for that action;
  refusal blocks the action and says so. *Must NOT break:* fail-closed
  rule; permission policy; the desktop must never execute first and
  ask afterwards.
- **Handoff notes.** Already done: nothing (CLI permission prompt
  exists; desktop consent window does not). Read first: audit §5 N12
  and §3.7. Gaps: the audit evidences a dedicated consent window +
  renderer in the reference bundle; DefterCode's own window shape is
  to be designed with DF-3.04, not copied.
- **Status:** proposed — triage pending (bloat audit, 3 Dec 2026), not approved scope.
### DF-7.26 — Headless streaming JSON I/O + driver contract (REA follow-up C1)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C1); Claude F1, Codex X1, OpenCode O6 (event feed). Highest-value Phase 1 item in the follow-up.
- **What it does.** Plain: when DefterCode runs headless it speaks newline-delimited JSON over its pipes — a stream of events (text deltas, tool calls, hook lifecycle, subagent text with its parent tool-call id) ending in one final result object — so a coding agent (or any caller) can drive it and read progress as it happens. Technical: an NDJSON event stream over stdio/pipes with a specified event vocabulary; plain-text and single-JSON output modes stay available; a JSON Schema constrains the final response object. The event vocabulary is specified first, before the driver is built on it.
- **Why deferred:** proposed — Phase 1.5 (triage pending). It is the follow-up's highest-value Phase 1 item, but it is a medium redesign of the just-landed 1.5 driver (which is JSON-RPC request/response, not a streaming event feed); landing it now would invalidate the in-flight benchmark. The triage proposal puts it in Phase 1.5; Peter decides.
- **When scheduled:** proposed — Phase 1.5 (triage pending).
- **Implementation details.** *Where it fits:* `defter-driver` (stdio JSON) + `defter-core` event emission (the feed). *Build order:* (1) specify the event vocabulary (event kinds, fields, final-result schema) as a frozen contract; (2) NDJSON emission from the runner; (3) plain-text and single-JSON modes preserved; (4) schema validation of the final result (C6). *Dependencies/crates:* none new. *Config surface:* output mode (streaming JSON / plain text / single JSON). *Tests + acceptance:* a scripted headless run produces a parseable event stream and exactly one valid final result object; every event kind in the vocabulary appears in a run that exercises it; plain-text and single-JSON modes still work unchanged. *Must NOT break:* the frozen driver contract v1.0 (the vocabulary is specified before the driver is rebuilt on it — follow-up §7 gate 7); the driver never calls a model; no secret value ever reaches the stream.
- **Handoff notes.** Read first: follow-up §6.1 C1 and §7 gate 7 (driver contract first) + gate 8 (headless-contract gate). Related: C25 (encode-once fan-out event feed — the in-process half of this entry); C6 (structured-output validation of the final result); P1-17 (headless event feed completeness/latency — builds on this vocabulary). Correction: the doc's DF-2.54 handoff ("Already done: non-interactive run (C1 headless/driver contract, Phase 1)") was wrong — the non-interactive run (`--print` / driver, slice 1.5) exists, but C1's streaming event vocabulary does not; corrected at assembly. Gaps: the follow-up does not enumerate the event vocabulary — the builder specifies it first, from DefterCode's own loop, never copied.
- **Status:** proposed — Phase 1.5 (triage pending, REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.27 — Permission-mode selector: read-only / workspace-write / danger-full-access + named bypass flags (REA follow-up C4)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C4); Codex X2. Pairs with C3.
- **What it does.** Plain: Peter picks one of three permission modes for a run — read-only (nothing may be written), workspace-write (writes stay inside the working directories), or danger-full-access (everything allowed) — and any bypass is an explicitly-named, grep-visible flag, never a default and never silent. Technical: a mode selector over the permission policy (three named modes) plus named bypass flags; a bypass is visible in logs and scripts and is never a default.
- **Why deferred:** proposed — Phase 1.5 (triage pending). Half of this entry is built and half is not: the sandbox *backend* selector (`SandboxBackend`: auto / landlock / bubblewrap / none, `[sandbox].backend`, slice 1.7) exists, but the *permission-mode* selector (read-only / workspace-write / danger-full-access) does not — there is no user-facing switch among those three modes, and no named bypass flag surface. The triage proposal puts C4 in Phase 1.5; Peter decides.
- **When scheduled:** proposed — Phase 1.5 (triage pending).
- **Implementation details.** *Where it fits:* permission policy (modes) + CLI flags. *Build order:* (1) three named permission modes as data over the policy; (2) mode selection per run; (3) named bypass flags (explicit, grep-visible, never default). *Dependencies/crates:* none new. *Config surface:* the mode (flag); bypass flags (flags only, never config defaults). *Tests + acceptance:* read-only mode refuses every write attempt; workspace-write refuses a write outside the working directories; danger-full-access is only reachable by naming it and is logged; no bypass exists as a default or a silent mode (follow-up §7 gate 6). *Must NOT break:* the permission policy (modes narrow it, never widen it silently); the fail-closed rule; the driver contract. *Must NOT break (already built, do not disturb):* the sandbox backend selector (`SandboxBackend`, slice 1.7).
- **Handoff notes.** Read first: follow-up §6.1 C4 and §7 gate 6 (no silent bypass). Related: C3 (permission policy as data + real OS sandbox — built, slice 1.7); DF-2.17 (`--add-dir` — the extra-directories half of C4); DF-2.27 (`--worktree` — the worktree half); R-10 (any bypass as a default or silent mode — rejected; this entry is the allowed, explicitly-named form); DF-6.19 (full access as the new-thread default — rejected; danger-full-access must never become the default). Gaps: the follow-up does not name the three modes' exact flag spellings — the builder names them from DefterCode's own CLI vocabulary at design time.
- **Status:** proposed — Phase 1.5 (triage pending, REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.28 — Spend cap + token-budget abort (REA follow-up C5)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C5); corroborated inside the follow-up by two tracks (spend cap; token-budget awareness gate).
- **What it does.** Plain: Peter (or a coding agent driving DefterCode) sets a maximum spend for a run, in dollars and, for Peter's allowance, in tokens; DefterCode stops when the cap is hit and reports what it spent and what was left undone. Technical: a per-run spend cap (dollars) and token budget, checked before each model call; on hitting the cap the run stops cleanly, the session stays resumable, and the final report names the spend, the cap, and the work not done. A zero cap stops before the first model call.
- **Why deferred:** proposed — Phase 1, triage pending. It is a Phase 1 addition from the follow-up, not approved Phase 1 scope; the triage proposal (before-benchmark vs Phase 1.5) is pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner + driver contract (the cap is a run parameter; the stop report is part of the final result object). *Build order:* (1) cap/budget parameters on the run; (2) pre-call check + clean stop; (3) stop report (spend, cap, undone work); (4) zero-cap path. *Dependencies/crates:* none new (uses the per-step usage accounting from E10 once it exists; until then, counts from the provider usage response). *Config surface:* per-run cap/budget (flags); an optional default cap in config. *Tests + acceptance:* a run with a tiny cap stops mid-task and reports spend + undone work; a zero cap makes zero model calls; the session resumes after a cap stop. *Must NOT break:* the driver contract (the stop is a normal result, not a crash); no silent partial work — undone work is always named.
- **Handoff notes.** Read first: follow-up §6.1 C5 and §7 gate 13 (token-budget awareness, fed by E10). Related: E10 (per-step usage statistics, which feeds the abort); DF-7.09 (stable-tier token budget — a prompt budget, not a run cap; do not confuse the two). Gaps: the follow-up does not say whether the dollar cap is converted from tokens at build time or priced live from the provider's usage response — the builder decides at design time and records it.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.29 — Structured-output validation (REA follow-up C6)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C6).
- **What it does.** Plain: the caller supplies a JSON Schema for the shape the final answer must have; DefterCode checks the final result against it and fails loudly, naming the field that does not fit, instead of passing bad output through. Technical: an optional `--schema` (or driver parameter) carrying a JSON Schema; the final result object is validated before it is returned; a validation failure is a run failure with the offending field named in the error.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner (final-result path) + driver contract. *Build order:* (1) schema parameter; (2) validation of the final result object; (3) loud failure naming the field. *Dependencies/crates:* a JSON Schema validator crate (chosen at design time; the only new dependency this entry needs). *Config surface:* none (per-run parameter). *Tests + acceptance:* a conforming result passes through unchanged; a result with a wrong-typed field fails with that field named; no schema means no validation (unchanged behaviour). *Must NOT break:* the driver contract (validation failure is a normal error result, not a crash); plain-text and single-JSON modes stay available.
- **Handoff notes.** Read first: follow-up §6.1 C6. Related: C1 (the driver contract — the schema constrains the final result object of that contract). Gaps: the follow-up does not name a validator crate or a Schema dialect — the builder picks both at design time.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.30 — Context estimation + overflow-triggered compaction (REA follow-up C9)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C9).
- **What it does.** Plain: before each step DefterCode works out whether the whole request fits the model's context window, holding back room for the answer; if it does not fit, it replaces the request with a rolling structured summary plus a bounded slice of the recent conversation, while the full transcript stays safely stored. Technical: a pre-step token estimate of the full request against the context window, reserving output headroom; on overflow, a rolling structured summary + bounded recent slice replaces the request (full transcript stays durable in the session store); at most one compaction per step.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner (pre-step) + session store. *Build order:* (1) request estimation with output headroom; (2) overflow detection; (3) rolling summary + bounded recent slice; (4) one-compaction-per-step guard. *Dependencies/crates:* none new (token counting from the existing stack). *Config surface:* context-window size per model (from the model table); output headroom (default at design time). *Tests + acceptance:* a request over the window compacts exactly once per step and the step still completes; the full transcript is intact in storage after compaction; a request under the window never compacts. *Must NOT break:* the frozen-prompt rule (compaction replaces request content, never the frozen Tier 1 prompt); the durable transcript (compaction never deletes stored history).
- **Handoff notes.** Read first: follow-up §6.1 C9. Related: D11 (auto-compact controls, prompt snapshot, cache-friendly split — the controls on top of this trigger); DF-2.29 (live context-window bars — a display of the same numbers, not the trigger). Gaps: the follow-up does not specify the summary's structure or the estimator's accuracy bar — the builder defines both at design time.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.31 — Background sessions with a full lifecycle (REA follow-up C10)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C10).
- **What it does.** Plain: start a session detached in the background and get its id back at once; list background sessions, attach to one, print its recent output, stop it, remove it. Technical: detached session start returning an id immediately; lifecycle commands (list / attach / print-recent-output / stop / remove); stopping keeps the conversation resumable; resume can fork to a new id sharing the original's history.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` sessions + CLI lifecycle commands. *Build order:* (1) detached start + id; (2) list / attach / print-recent-output; (3) stop (resumable) / remove; (4) resume-fork sharing history. *Dependencies/crates:* none new. *Config surface:* none new (per-invocation options). *Tests + acceptance:* a detached session returns an id at once and keeps running after the launcher exits; stopping then resuming restores the conversation; resume-fork shares history under a new id; removing deletes only that session. *Must NOT break:* session-store durability (a background session is a durable record, never memory-only); the permission policy (a background session asks exactly as a foreground one does).
- **Handoff notes.** Read first: follow-up §6.1 C10. Related: DF-2.16 (in-session task forks — a long job under the same session, not a detached session); C11 (named sessions / explicit ids — the naming half of this lifecycle); DF-2.54 (archived sessions). Gaps: the follow-up does not specify how a detached session's output is stored for the print-recent-output command — the builder derives it from the session store at design time.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.32 — Effort levels (REA follow-up C13)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C13).
- **What it does.** Plain: one knob per session — low, medium, high, extra-high, maximum — scaling how hard the model reasons, with medium as the default. Technical: a per-session effort setting mapped to a documented effort/token budget in DefterCode's own model table; the mapping is data, not code, and is visible in the session record.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` model table + session record + CLI/TUI session options. *Build order:* (1) effort setting per session (default medium); (2) effort → budget mapping as data in the model table; (3) session record shows the effort used. *Dependencies/crates:* none new. *Config surface:* per-session effort (flag); the mapping table (data file, versioned). *Tests + acceptance:* each level maps to its documented budget; the default is medium when nothing is set; the session record names the effort used. *Must NOT break:* one global model-agnostic prompt (effort changes the budget, never the prompt text); the driver contract.
- **Handoff notes.** Read first: follow-up §6.1 C13. Related: DF-2.31 (the composer model/effort picker — the UI surface this setting appears in); DF-5.10 (per-model prompt variants — rejected as a direction; effort is a budget knob, not a prompt variant, and must not become one). Gaps: the follow-up gives the five level names but no budget numbers — the builder sets the budgets from the first benchmark's measurement, not from a guess.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.33 — Fallback models (REA follow-up C14)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C14).
- **What it does.** Plain: Peter lists fallback models in order; when the main model is busy DefterCode tries the next one, and retries the main model at the start of each turn. Technical: an ordered fallback list in config; on a busy/unavailable main model the runner falls through in order; the main model is retried first at the start of each turn; the session record reports which model answered each turn.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner + provider config + session record. *Build order:* (1) ordered fallback list in config; (2) fall-through on busy main model; (3) main-model retry at each turn start; (4) per-turn model reporting. *Dependencies/crates:* none new. *Config surface:* fallback list (ordered model ids). *Tests + acceptance:* a busy main model falls through to the next model and the turn completes; the main model is retried first next turn; the session record names the answering model per turn. *Must NOT break:* one global model-agnostic prompt (the fallback model gets the same prompt, never its own variant); the permission policy.
- **Handoff notes.** Read first: follow-up §6.1 C14. Related: C12 (generic provider adapter — the fallback models are rows the adapter can already address); DF-7.20 (benchmark model — the benchmark runs on one model, fallbacks excluded). Gaps: the follow-up does not define "busy" (rate limit vs overload vs timeout) — the builder defines the trigger set at design time, reusing the C16 retry triggers where they fit.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.34 — Three diagnostic modes (REA follow-up C17)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C17).
- **What it does.** Plain: three ways to run DefterCode stripped down for diagnosis — minimal, safe, and restricted — each turning off a named set of capabilities, and any attempt to use a disabled capability is refused with the mode named. Technical: minimal mode skips hooks, language servers, plugin sync, attribution, automatic memory, prefetches, keychain reads, and project-memory auto-discovery, and uses API-key auth only; safe mode turns all customizations off while built-ins keep working; restricted mode allows no command/code tools, confines file tools to working directories, allows no bypass, and only Peter approves writes to settings/git/tool-config files.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner (capability gating at startup) + CLI mode flags. *Build order:* (1) mode flags; (2) per-mode capability list as data; (3) refusal naming the mode on any disabled-capability attempt. *Dependencies/crates:* none new. *Config surface:* mode (flag). *Tests + acceptance:* each mode disables exactly its listed capabilities (attempting one is refused and the refusal names the mode); safe mode keeps built-ins working; restricted mode refuses a write to a settings file by anyone but Peter. *Must NOT break:* the permission policy (modes narrow it, never widen it); the driver contract.
- **Handoff notes.** Read first: follow-up §6.1 C17 and the follow-up's §7 gate 9 (diagnostic modes tested the same way as permission modes). Related: DF-2.45/DF-2.52 (debug introspection — diagnostics that read state, not modes that restrict it); C7 (plan mode — a permission mode, not a diagnostic mode). Gaps: the follow-up's minimal-mode list names capabilities DefterCode may not have yet (plugin sync, attribution, prefetches) — the builder applies the list to the capabilities that exist and records the rest as not-applicable, never inventing them.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.35 — Doctor health check (`defter doctor`) (REA follow-up C18)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C18); Claude F10, Codex X7. Corroborated by two comparators.
- **What it does.** Plain: one command checks that DefterCode is healthy before Peter starts work — settings load, credentials resolve, tools and external tool servers answer — and prints one pass/fail line per check with a fix hint for anything failing. It never starts a session. Technical: a `defter doctor` command running a fixed check suite (settings load, credential resolution, tool availability, external tool-server answers); one pass/fail line per check plus a fix hint; exit code non-zero on any failure; runs in CI on a clean checkout.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; the triage proposal lists it among the new before-benchmark items (small, high-value); Peter decides.
- **When scheduled:** proposed — Phase 1 (triage pending; before-benchmark candidate).
- **Implementation details.** *Where it fits:* `defter` CLI (`doctor` subcommand) + config + tools + external-tool client. *Build order:* (1) settings-load + credential-resolution checks; (2) tool + external tool-server checks; (3) pass/fail lines with fix hints; (4) CI wiring (all-pass on a clean checkout blocks release like a failing test — follow-up §7 gate 10). *Dependencies/crates:* none new. *Config surface:* none (read-only). *Tests + acceptance:* on a clean checkout every check passes; with a broken setting the failing check names the fix; `defter doctor` never starts a session and never sends a prompt; it never prints a credential value. *Must NOT break:* the driver contract (doctor is a separate command, not a driver verb); no secret value ever reaches stdout, a file, or a log.
- **Handoff notes.** Read first: follow-up §6.1 C18 and §7 gate 10 (doctor gate). Related: DF-7.21 (startup validation without starting — the cheap half of this); DF-7.23 (read-only login status — one of the checks); P1-23 (doctor gains broken-things + scoped modes + stale-key detection — extends this entry); DF-2.52 (debug introspection listings — adjacent diagnostics). Correction: the doc's DF-2.52 handoff ("Already done: `defter doctor` (Phase 1, C18)") was wrong — no `defter doctor` exists in the repo (zero matches, verified 3 Dec 2026); corrected at assembly. Gaps: the follow-up does not enumerate the full check list — the builder derives it from the settings/tools/external-servers that exist when the entry lands.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.36 — Custom agents defined as data (REA follow-up C20)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C20).
- **What it does.** Plain: Peter defines a named agent as a JSON object or file — name, description, and instructions in his own words — and DefterCode runs it; agents are data, never code. Technical: an agent definition format (JSON object or file) with name, description, and instruction text; the runner loads definitions from configured locations; malformed JSON is rejected naming the error location.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` agent registry (data) + runner. *Build order:* (1) definition format + loader; (2) malformed-JSON rejection naming the location; (3) agent selection per session. *Dependencies/crates:* JSON parsing from the existing stack; no new dependency. *Config surface:* agent definition locations; a small shipped set (defined by Peter, in his words). *Tests + acceptance:* a well-formed definition loads and runs; malformed JSON fails with the error location named; an agent definition cannot execute code (data only — no script, no command, no import). *Must NOT break:* one global model-agnostic prompt (an agent's instructions are session instructions, never a per-model prompt variant); the clean-room rule (no imported agent text — Peter writes the definitions).
- **Handoff notes.** Read first: follow-up §6.1 C20. Related: DF-2.15 (agent teams — multiple cooperating agents; this entry is the single-agent definition format those teams would use); DF-8.03 (agents that build agents — rejected; this entry does not build agents, it loads Peter's definitions). Gaps: the follow-up does not specify the shipped set's contents — Peter defines it when the entry lands.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.37 — Uniform config overrides + strict config + profiles (REA follow-up C21)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C21).
- **What it does.** Plain: override any config value from the command line as `-c key=value` with dotted paths, reject unknown config fields with `--strict-config`, and layer `--profile` configs over the base config. Technical: a `-c` override parser (dotted key paths into the TOML config tree); strict mode rejects any unknown field instead of ignoring it; profiles are named config layers applied in order over the base.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter` CLI + config loader. *Build order:* (1) `-c key=value` overrides; (2) `--strict-config`; (3) `--profile` layering. *Dependencies/crates:* none new (TOML handling from the existing stack). *Config surface:* the overrides and profiles themselves. *Tests + acceptance:* `-c a.b=c` changes exactly that value for the run; `--strict-config` fails on an unknown field naming it; a profile layer overrides the base and loses to `-c`. *Must NOT break:* the frozen contracts (an override never silently changes a frozen contract); no secret value ever reaches stdout, a file, or a log via an override.
- **Handoff notes.** Read first: follow-up §6.1 C21. Related: DF-2.34 (layered settings — the settings the overrides address); DF-2.66 (setting-source selection — which layers load); plan §8.3 B8 (CLI options scoped per command — overrides must respect that scoping). Gaps: none — the behaviour is fully specified in the follow-up.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.38 — Ephemeral runs + skip-git-repo-check (REA follow-up C23)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C23).
- **What it does.** Plain: run DefterCode without persisting any session files (ephemeral mode), and work outside a git repo without the repo check getting in the way. Technical: an ephemeral flag under which the runner keeps no session files (no record in the session store); a skip flag for the git-repo check so non-repo directories work. Ephemeral mode matters for evals and benchmarks — no state leaks between runs.
- **Why deferred:** proposed — Phase 1, triage pending. A Phase 1 addition from the follow-up, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` runner + session store + CLI flags. *Build order:* (1) ephemeral flag (no session files written); (2) skip-git-repo-check flag. *Dependencies/crates:* none new. *Config surface:* both as flags (never a config default — ephemeral must be chosen per run). *Tests + acceptance:* an ephemeral run leaves zero session files behind; a second ephemeral run sees none of the first's state; skipping the repo check lets a non-repo directory run. *Must NOT break:* session-store durability for normal runs (ephemeral is opt-in per run); the permission policy (ephemeral changes persistence, never permissions).
- **Handoff notes.** Read first: follow-up §6.1 C23. Related: DF-2.54 (archived sessions — its "Why deferred" says the archived flag "pairs with ephemeral runs (which leave no session at all) rather than duplicating them", which reads as if ephemeral runs already exist; the coordinator should check whether they do before this entry lands — if they do, this entry collapses to the skip-git-repo-check half). Gaps: the follow-up does not say whether ephemeral runs still write logs — the builder decides at design time and records it.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.39 — Shell completions (REA follow-up C24)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C24).
- **What it does.** Plain: shell completions for the `defter` command in bash, zsh, fish, PowerShell, and Elvish. Technical: generated completion scripts for the five shells, produced from the CLI definition so they never drift from the real flags.
- **Why deferred:** proposed — Phase 1, triage pending. Trivial polish from the follow-up's Phase 1 list, not approved Phase 1 scope; triage proposal pending Peter's decision (see PHASE1.md).
- **When scheduled:** proposed — Phase 1 (triage pending).
- **Implementation details.** *Where it fits:* `defter` CLI (completion generation). *Build order:* single slice — generate from the CLI definition; install instructions in the docs. *Dependencies/crates:* the CLI framework's completion support (already in the stack if `clap_complete` is present, else added at design time). *Config surface:* none. *Tests + acceptance:* each shell's script completes a real subcommand and flag; regenerating after a CLI change picks the change up. *Must NOT break:* nothing (additive).
- **Handoff notes.** Read first: follow-up §6.1 C24. Gaps: none.
- **Status:** proposed — triage pending (REA follow-up, 3 Dec 2026), not approved scope.

### DF-7.40 — Encode-once, fan-out event feed (in-process) (REA follow-up C25)
- **Source:** REA follow-up `REA_FOLLOWUP.md` §6.1 (C25); OpenCode O6. The in-process half of C1.
- **What it does.** Plain: every event DefterCode emits is serialised exactly once into one shared, immutable frame, and every subscriber (TUI, driver, log) holds its own queue of references to those frames — so a slow subscriber never slows the loop and the feed never re-encodes the same event. Technical: a single serialisation per event into a shared immutable frame; per-subscriber dropping queues of references; overflow bounded by event count AND byte budget; a heartbeat keeps idle connections alive.
- **Why deferred:** proposed — Phase 1.5 (triage pending). The loop emits events today (slice 1.1 `AgentEvent`), but nothing encodes them once or fans them out — there is no shared-frame feed, no per-subscriber dropping queues, no byte budget, no heartbeat. The triage proposal puts C25 in Phase 1.5 with C1; Peter decides.
- **When scheduled:** proposed — Phase 1.5 (triage pending).
- **Implementation details.** *Where it fits:* `defter-core` events (feed) + subscribers (TUI, driver, log). *Build order:* (1) shared immutable frame (encode once); (2) per-subscriber dropping queues of references; (3) overflow bounds (event count AND byte budget); (4) heartbeat for idle connections. *Dependencies/crates:* none new. *Config surface:* queue bounds (defaults at design time). *Tests + acceptance:* an event is serialised exactly once however many subscribers exist; a slow subscriber drops from its own queue without slowing the loop; overflow is bounded by both count and bytes; an idle connection stays alive on heartbeat. *Must NOT break:* the driver contract (the feed serves the driver stream, never a second driver); event ordering (a subscriber sees events in order); no secret value ever reaches a frame.
- **Handoff notes.** Read first: follow-up §6.1 C25. Related: C1 (headless streaming JSON I/O — the out-of-process half; this entry is the in-process feed it streams); DF-2.63 (registry change events — emitted on this feed). Correction: the doc's DF-2.63 handoff ("Already done: event feed O6/C25") was wrong — the event feed exists in the loose sense (the loop emits events), but C25's encode-once fan-out does not; corrected at assembly. Gaps: the follow-up does not give the byte-budget default — the builder sets it from the first benchmark's measurement, not from a guess.
- **Status:** proposed — Phase 1.5 (triage pending, REA follow-up, 3 Dec 2026), not approved scope.

### 7E — Updates-audit Phase 1 triage backlog (P1-01–P1-34)

Phase 1 additions from the updates audit (§3, window 3 Sep – 3 Dec 2026), consolidated from 69 filed items into 34 entries. None is approved scope — the coordinator proposes the before-benchmark vs Phase 1.5 split; Peter decides. Grouped by the audit's clusters (§3.1–§3.6).

#### Permission enforcement — the largest cluster (build first) (audit §3.1)

### DF-7.41 — Containment is not consent (updates audit P1-01)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-01`. Audit sources: Claude Code N-01. Type: IMPROVE.
- **What it does.** Plain: the sandbox and the permission policy are two
  separate gates, and passing one never passes the other — a sandboxed
  command still asks permission before it runs. Technical: split the
  containment check (what a command can touch) from the consent check
  (whether it runs at all) so no sandbox flag, profile, or mode can ever
  imply approval; the opt-in back to auto-approval is a named,
  grep-visible setting, never a default and never implied by a sandbox
  being on.
- **Why deferred:** Phase 1 triage backlog — needs a slice in the
  permission-enforcement order (with P1-02–P1-08), not a drive-by change
  to the Phase 1 permission path already running.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* permission evaluation in
  the driver loop, ahead of tool execution; the sandbox profile stays a
  containment mechanism only. *Build order:* before any item that leans
  on sandboxing as approval; alongside P1-02 (full effective command)
  and P1-04 (deny enforcement). *Dependencies/crates:* permission
  policy module only; no new crate expected. *Config surface:* one
  named, grep-visible opt-in setting for auto-approval; default off.
  *Tests + acceptance:* a sandboxed command that the policy has not
  approved is refused; enabling the sandbox alone never approves
  anything; the auto-approval setting is findable by grep and off by
  default. *Must NOT break:* the permission policy; the fail-closed
  rule; agent-driver mode (no LLM call inside the driver path).
- **Handoff notes.** Gaps: the audit gives no name for the opt-in
  setting and no list of which sandbox flags exist today — the builder
  names the setting from DefterCode's own config vocabulary at build
  time. Read first: audit §3.1 P1-01.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.42 — Permission evaluation on the full effective command (updates audit P1-02)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-02`. Audit sources: Claude Code N-03; Codex CX-03. Type: ADOPT.
- **What it does.** Plain: permission rules are matched against the
  command as it will actually run — environment prefix, resolved
  working directory, and all — not against the raw text the model
  typed. Technical: normalise the command before matching (env prefix
  included, cwd resolved, case folded where the tool name is
  case-insensitive); validate external identifiers (URLs/hosts) with
  the consuming tool's own parsing rules, not a separate regex; deny
  rules are enforced uniformly across every tool, including after a
  restart.
- **Why deferred:** Phase 1 triage backlog — a normalisation layer over
  the permission matcher, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the permission matcher,
  between command receipt and the allow/deny/ask decision. *Build
  order:* with P1-01; before P1-07 (precedence) is decided, since
  precedence only matters once matching is on the effective command.
  *Dependencies/crates:* command parsing already in the binary; no new
  crate expected. *Config surface:* none expected; normalisation is
  behaviour, not a setting. *Tests + acceptance:* a command that evades
  a deny rule via an env prefix, a relative cwd, or tool-name casing is
  still denied; a deny rule survives a restart and applies identically
  in every tool. *Must NOT break:* the permission policy; the fail-closed
  rule; P1-01 (containment ≠ consent).
- **Handoff notes.** Gaps: the audit does not list which tools are
  case-insensitive by name or which identifier shapes each consumer
  validates — the builder inventories DefterCode's own tools at build
  time. Read first: audit §3.1 P1-02.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.43 — Block writes outside working directories, in every mode (updates audit P1-03)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-03`. Audit sources: Claude Code N-02. Type: IMPROVE.
- **What it does.** Plain: one deny rule, on by default — the agent
  cannot write or edit a file outside the declared working directories,
  whatever mode it is in. Technical: Write/Edit refuse any path outside
  the declared working directories regardless of mode or allowlist; the
  rule is a single default-on deny, not a per-mode setting.
- **Why deferred:** Phase 1 triage backlog — a default-on deny that
  touches every write path, needing its own slice and its own tests.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* Write/Edit tool
  handlers, as a deny check before any filesystem write. *Build order:*
  with the P1-01–P1-04 permission cluster; after P1-02 so the path is
  resolved before it is matched. *Dependencies/crates:* none new.
  *Config surface:* the declared working directories (already a
  concept); no new toggle — the rule is on by default. *Tests +
  acceptance:* a write outside the working directories is refused in
  every mode and under every allowlist; a write inside still succeeds.
  *Must NOT break:* the permission policy; legitimate writes inside
  the working directories; the fail-closed rule.
- **Handoff notes.** Gaps: the audit does not say how a path that is a
  symlink out of the working directories is treated — the builder
  decides from DefterCode's own path-resolution rules and records the
  decision. Read first: audit §3.1 P1-03.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.44 — Enforced deny rules + refuse-unenforceable profiles (updates audit P1-04)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-04`. Audit sources: Muse Code M6; Antigravity AG-4. Type: IMPROVE.
- **What it does.** Plain: a deny rule means no — it is checked before
  anything else, it cannot be worked around, and a permission profile
  that cannot actually be enforced is refused at load instead of
  quietly weakened. Technical: deny matches before existence is
  checked, so a deny covers not-yet-existing paths too; a profile whose
  rules cannot be enforced is refused at load, loudly, rather than
  silently weakened; a denied action is terminal — no workaround, no
  re-ask by a subagent, no second route to the same effect; denied
  steps stay visible as Rejected.
- **Why deferred:** Phase 1 triage backlog — load-time profile
  validation plus terminal-deny semantics, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* profile loading
  (validation at load) and the permission decision path (deny before
  existence, terminal on deny). *Build order:* with P1-01–P1-03; after
  P1-02 so deny matching runs on the normalised command. *Dependencies/
  crates:* none new. *Config surface:* none new; load failure is a loud
  error naming the profile and the unenforceable rule. *Tests +
  acceptance:* a deny on a path that does not exist yet still denies
  its creation; an unenforceable profile fails loudly at load and the
  run does not start weakened; a denied action cannot be reached again
  by a subagent re-ask or an alternate tool; the denial is shown as
  Rejected. *Must NOT break:* the permission policy; the fail-closed
  rule; session resume (see P1-05 for the resume-permissions rule).
- **Handoff notes.** Gaps: the audit does not enumerate which profile
  shapes count as unenforceable — the builder defines that from
  DefterCode's own profile format at build time. Read first: audit
  §3.1 P1-04.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.45 — Workspace trust gate: trust first, load nothing until trusted (updates audit P1-05)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-05`. Audit sources: Codex CX-02; Kiro K2; Muse Code M7; ACP-03. Type: ADOPT.
- **What it does.** Plain: the first session in a folder asks once
  whether Peter trusts it — before anything from that folder is loaded
  — and an untrusted folder stays read-only. Technical: first session
  in a folder asks once whether to trust it before loading anything
  from the repo (hooks, agents, MCP servers, steering, workflows,
  config); the answer is stored outside the repo; home-directory trust
  is never saved; untrusted folders get read-only workspace settings
  and still prompt per shell command and per MCP call; headless without
  a trust decision fails, never silently trusts; resume/fork from
  history that lost a permission change reopens with safe permissions
  (reset to defaults, keep saved settings only when stricter).
- **Why deferred:** Phase 1 triage backlog — the largest merge in the
  audit (five filed items into one), touching first-run, resume, fork,
  and headless paths; needs its own slice, possibly split.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* session startup (trust
  prompt before any repo loading), the trust store (outside the repo),
  resume/fork (safe-permission reopen), headless entry (fail without a
  trust decision). *Build order:* after P1-01–P1-04 so the trust gate
  leans on settled deny semantics; before P1-25 (server skills are a
  new trust boundary) and P1-33 (import trust gate), which extend the
  same principle. *Dependencies/crates:* trust store outside the repo;
  no new crate named by the audit. *Config surface:* the trust decision
  itself (stored, outside the repo); read-only workspace settings for
  untrusted folders. *Tests + acceptance:* nothing from an untrusted
  folder loads before the trust answer; home-directory trust is never
  persisted; headless with no trust decision exits non-zero instead of
  trusting; resume/fork after a lost permission change reopens safe.
  *Must NOT break:* the permission policy; the fail-closed rule;
  agent-driver mode; existing trusted workspaces (no re-prompt storm
  on folders already trusted under the old behaviour — the builder
  records the migration decision).
- **Handoff notes.** Cross-reference: this is the trust gate the audit
  names; P1-25 and P1-33 build on it. Gaps: the audit does not specify
  the trust store's location or format, nor the exact read-only
  settings set — the builder picks from DefterCode's own store layout.
  Read first: audit §3.1 P1-05.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.46 — Config files are a protected class: config writes always ask; `.env` never auto-loads (updates audit P1-06)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-06`. Audit sources: Kiro K3, K4; Muse Code M32. Type: ADOPT.
- **What it does.** Plain: files that configure the agent, and files
  that hold credentials, always ask before they are written — and a
  `.env` file is never silently loaded into a session. Technical:
  agent/hook/power/workflow/skill/config files always ask, even when
  broader file permissions allow the write; credential-bearing files (a
  named list) always ask; `.env` files are never loaded into a session,
  a tool, or an MCP server without an explicit user action; the
  provider key is dropped from child shell environments by default.
- **Why deferred:** Phase 1 triage backlog — a protected-class rule
  over the write path plus an env-hygiene rule, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* Write/Edit permission
  checks (protected-class ask) and child-process environment
  construction (key dropped by default). *Build order:* with the
  P1-01–P1-08 permission cluster; alongside P1-15 (credential storage
  and masking), which owns the credential side. *Dependencies/crates:*
  none new. *Config surface:* the named list of credential-bearing
  files; the explicit user action that permits a `.env` load.
  *Tests + acceptance:* a write to a protected-class file asks even
  when the broader write permission is granted; a `.env` file is not
  loaded without an explicit action; a child shell does not inherit
  the provider key by default. *Must NOT break:* the permission policy;
  legitimate config edits (they ask, they are not blocked); doctor /
  diagnostics that read config.
- **Handoff notes.** Gaps: the audit does not give the named
  credential-file list — the builder draws it from DefterCode's own
  file inventory at build time. Read first: audit §3.1 P1-06.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.47 — Deny-wins precedence **[DECISION]** (updates audit P1-07)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-07`. Audit sources: Kiro K5. Type: IMPROVE.
- **What it does.** Plain: when allow, deny, and ask rules overlap, deny
  always wins — deny beats ask, ask beats allow, whatever order the
  rules were written in. Technical: precedence is deny > ask > allow
  regardless of rule order. **This changes C3's stated
  last-match-wins precedence — it is NOT buildable as specified until
  Peter decides (audit §9 Q2).**
- **Why deferred:** **[DECISION] — needs Peter's decision before
  building.** It contradicts the C3 contract's stated last-match-wins
  precedence, so building it without the decision would silently
  rewrite a frozen-contract behaviour. It is drafted here only so the
  decision can be taken with the full entry in front of Peter.
- **When scheduled:** Unscheduled — blocked on Peter's decision (Q2).
  Not in the before-benchmark vs Phase 1.5 proposal until decided. Not
  scheduled to land before the benchmark.
- **Implementation details.** *Where it fits:* the permission
  precedence rule in the policy evaluator (C3). *Build order:* only
  after Peter's decision; if approved, with P1-02 (matching runs on
  the effective command first) and P1-04 (deny enforcement).
  *Dependencies/crates:* none new. *Config surface:* none — a
  precedence rule, not a setting. *Tests + acceptance (if approved):*
  overlapping allow/deny/ask rules resolve deny > ask > allow in every
  order; the C3 contract text is updated with Peter's approval and a
  version bump (frozen contracts change only with Peter's approval).
  *Must NOT break:* the C3 contract as it stands today; the permission
  policy; the fail-closed rule. **Do NOT present this entry as
  buildable.**
- **Handoff notes.** **[DECISION] — deny-wins vs last-match-wins
  changes C3's stated precedence; needs Peter's decision (Q2) before
  building.** If Peter keeps last-match-wins, this entry is closed as
  rejected, not built. Gaps: none on the rule itself; the open question
  is the decision, not the detail. Read first: audit §3.1 P1-07 and §9 Q2.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.48 — Approval-path hardening: input ownership, loud failure, one-shot scope (updates audit P1-08)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.1). Extract `UP-P1-08`. Audit sources: Grok G5; Cursor CU-09; Antigravity AG-4. Type: IMPROVE.
- **What it does.** Plain: approval cards can only be answered the way
  they are meant to be answered — by the visible card, with the visible
  options — and a blocked server says so loudly instead of vanishing.
  Technical: only the top approval card receives keys/clicks; only
  visible options are choosable; typed text never answers a card; plan
  approval preserves the permission mode entered from; "allow once" is
  scoped to exactly the next shell command; a policy-blocked server
  fails loudly naming the server and the reason, never silently skipped.
- **Why deferred:** Phase 1 triage backlog — TUI/driver approval-path
  work, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the approval-card input
  routing (top card only, visible options only) and the "allow once"
  scope in the permission evaluator; plan-approval mode preservation
  in the plan flow. *Build order:* after P1-01–P1-04 so the card
  semantics sit on settled permission rules. *Dependencies/crates:*
  none new. *Config surface:* none expected. *Tests + acceptance:* keys
  sent to a buried card do nothing; typed text cannot answer a card;
  "allow once" covers exactly one shell command and then lapses; a
  policy-blocked server errors naming the server and the reason; plan
  approval returns to the permission mode it came from. *Must NOT
  break:* the permission policy; the driver protocol (approval cards
  are an agent-driver surface); the fail-closed rule.
- **Handoff notes.** Gaps: the audit does not specify the card-stack
  behaviour when two cards are legitimately queued — the builder
  records the queueing rule from DefterCode's own UI at build time.
  Read first: audit §3.1 P1-08.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

#### Store durability — the second cluster (audit §3.2)

### DF-7.49 — Store-failure taxonomy + corrupt-store handling (updates audit P1-09)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.2). Extract `UP-P1-09`. Audit sources: Hermes H-01; Codex CX-01; Grok G7; Muse Code M15. Type: ADOPT.
- **What it does.** Plain: when the session store breaks, DefterCode
  says exactly what broke, keeps the damaged store aside as a backup,
  and never pretends the session is fine — or empty. Technical:
  classify store errors with typed codes; a corrupt store is preserved
  as a backup and fails loudly instead of starting empty or masking the
  failure as a timeout; salvage readable rows with a warning and a
  "salvaged, not intact" mark; a damaged session on resume reports what
  is wrong in plain words; failed writes keep previous contents.
  Acceptance tests: full-disk mid-turn, torn log line, damaged saved
  view, fork/rewind with a damaged turn — each asserting "set aside the
  damaged turn, say so once, keep saving".
- **Why deferred:** Phase 1 triage backlog — the store taxonomy is the
  second-largest merge in the audit (four filed items) and needs its own
  slice with its own acceptance tests.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the session store
  (error typing, corrupt-store backup, salvage path, resume reporting)
  and the write path (failed writes keep previous contents).
  *Build order:* early in the store work; before P1-10 (config
  clobbering) and P1-18 (crash banner), which both lean on the same
  "say so once, keep saving" discipline. *Dependencies/crates:* the
  store's existing storage crate; no new crate named by the audit.
  *Config surface:* none expected. *Tests + acceptance:* the four
  acceptance tests named above (full-disk mid-turn; torn log line;
  damaged saved view; fork/rewind with a damaged turn), each asserting
  the damaged turn is set aside, the failure is said once, and saving
  continues; a corrupt store is backed up, never silently emptied.
  *Must NOT break:* session resume; fork/rewind; the P1-14 exit-code
  contract (a save failure gets its own distinct exit code — see
  P1-14); the fail-closed rule.
- **Handoff notes.** Cross-reference: this is the store taxonomy the
  audit names. Gaps: the audit gives no typed-code list and no backup
  naming scheme — the builder defines both from DefterCode's own store
  at build time. Read first: audit §3.2 P1-09.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.50 — Never clobber config on read error; strict sandbox config (updates audit P1-10)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.2). Extract `UP-P1-10`. Audit sources: Claude Code N-04; Grok G3. Type: ADOPT.
- **What it does.** Plain: a config file that cannot be read is left
  alone — never replaced with defaults, never overwritten — and the run
  fails loudly instead. Technical: a config file that cannot be read is
  never replaced with defaults and never overwritten; the run fails
  loudly and keeps the old file; every sandbox failure is reported on
  all three surfaces (stderr, TUI, doctor) with the profile/key named;
  unknown sandbox-config keys are hard errors, not ignored.
- **Why deferred:** Phase 1 triage backlog — config-load discipline
  plus three-surface sandbox failure reporting, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* config loading (read
  error path) and sandbox failure reporting (stderr, TUI, doctor).
  *Build order:* with P1-09 (store taxonomy) and P1-23 (doctor gains);
  after P1-01–P1-04 so sandbox failures report against settled
  permission semantics. *Dependencies/crates:* none new. *Config
  surface:* sandbox config keys become strict — unknown keys are hard
  errors. *Tests + acceptance:* an unreadable config file is left
  byte-identical and the run fails loudly; a sandbox failure appears on
  stderr, in the TUI, and in doctor output, naming the profile/key; an
  unknown sandbox-config key is a hard error. *Must NOT break:* the
  permission policy; doctor (P1-23) as a reporting surface; the
  fail-closed rule.
- **Handoff notes.** Gaps: the audit does not list the three surfaces'
  exact message shapes — the builder matches DefterCode's existing
  error wording. Read first: audit §3.2 P1-10.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

#### Errors, spend, and failure surfacing (audit §3.3)

### DF-7.51 — Machine-readable spend-limit / provider errors, surfaced immediately (updates audit P1-11)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.3). Extract `UP-P1-11`. Audit sources: Claude Code N-05; Codex CX-04; Cursor CU-07. Type: IMPROVE.
- **What it does.** Plain: when DefterCode stops because the spend or
  token cap is hit, a coding agent can tell that apart from every other failure
  — and usage is never lost just because a turn was cancelled. Technical:
  when DefterCode stops at a spend/token cap, the stop carries a stable
  machine-readable code so a coding agent can distinguish "out of budget" from
  any other failure; provider errors arrive as soon as they occur in
  the stream, naming the limit reached; usage from completed model
  calls is recorded durably as it completes, so a cancelled/failed turn
  reports a partial total marked as a lower bound, never empty.
- **Why deferred:** Phase 1 triage backlog — a stable error code plus
  durable per-call usage recording, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the driver event stream
  (provider errors surfaced as they occur), the spend-cap stop path
  (stable code), and usage recording (durable, per completed call).
  *Build order:* alongside P1-14 (exit-code contract — the spend code
  and the exit code must agree) and P1-17 (driver event feed).
  *Dependencies/crates:* none new. *Config surface:* the spend/token
  cap itself (already a concept); no new setting named by the audit.
  *Tests + acceptance:* a cap stop carries the stable code and a coding agent
  can branch on it without parsing text; a provider error names the
  limit in the stream the moment it occurs; a cancelled turn reports
  its completed-call usage as a lower bound, never empty. *Must NOT
  break:* the P1-14 exit-code contract; the P1-17 driver event feed;
  the driver protocol (v1.0 frozen — a new code is additive, never a
  change to an existing event shape without Peter's approval and a
  version bump).
- **Handoff notes.** Gaps: the audit gives no code value for the
  spend-limit stop — the builder picks it from DefterCode's own error
  vocabulary and records it in the P1-14 exit-code table. Read first:
  audit §3.3 P1-11.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.52 — Headless inactivity watchdog + timeout-exits-error (updates audit P1-12)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.3). Extract `UP-P1-12`. Audit sources: Grok G2; OpenCode N-01. Type: ADOPT.
- **What it does.** Plain: a headless run that goes quiet for too long
  is stopped, says what was left undone, and exits with an error — it
  never hangs forever, and it never pretends it finished. Technical: a
  watchdog for driver/headless runs (default 5 minutes of inactivity,
  configurable, zero disables only by explicit flag); any watchdog or
  timeout stop exits non-zero and reports what was left undone;
  headless runs exit when their work is done instead of hanging; every
  provider request type gets a timeout.
- **Why deferred:** Phase 1 triage backlog — watchdog plus
  per-request-type timeouts, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the headless/driver
  runner (watchdog, exit-on-done) and the provider request layer (a
  timeout on every request type). *Build order:* with P1-14 (exit-code
  contract — the watchdog exit must be a defined code) and P1-17
  (driver event feed — the "what was left undone" report rides the
  feed). *Dependencies/crates:* none new. *Config surface:* watchdog
  inactivity period (default 5 minutes); an explicit flag is the only
  way to disable it (zero does not disable). *Tests + acceptance:* a
  quiet headless run is stopped at the watchdog period, exits non-zero,
  and names what was left undone; a finished headless run exits
  promptly instead of hanging; every provider request type has a
  timeout. *Must NOT break:* the P1-14 exit-code contract; agent-driver
  mode (the watchdog is in the runner, not the model path); long
  legitimate runs (the period is configurable).
- **Handoff notes.** Gaps: the audit names the 5-minute default but no
  flag name and no per-request-type timeout values — the builder sets
  both from DefterCode's own provider layer. Read first: audit §3.3 P1-12.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.53 — Structured errors with a log reference + CLI fail-fast (updates audit P1-13)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.3). Extract `UP-P1-13`. Audit sources: OpenCode N-02, N-03. Type: IMPROVE.
- **What it does.** Plain: every error says what went wrong in a stable
  form and points at the log line that proves it — and bad input is
  caught at the door, not halfway through. Technical: errors carry a
  stable code plus a log reference; the CLI validates inputs early and
  fails with a clear message, never a stack trace.
- **Why deferred:** Phase 1 triage backlog — error-shape discipline
  plus early input validation, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the error type (stable
  code + log reference) and CLI argument validation (early, before any
  work starts). *Build order:* with P1-11 (stable spend code) and
  P1-14 (exit-code contract) so the three error surfaces agree.
  *Dependencies/crates:* none new. *Config surface:* none.
  *Tests + acceptance:* an error carries a stable code and a log
  reference that resolves to a real log line; invalid CLI input fails
  early with a clear message and no stack trace. *Must NOT break:* the
  P1-14 exit-code contract; the driver protocol; existing error
  wording a coding agent already branches on.
- **Handoff notes.** Gaps: the audit gives no code list and no log
  reference format — the builder defines both from DefterCode's own
  error vocabulary. Read first: audit §3.3 P1-13.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.54 — Exit-code contract for the binary (updates audit P1-14)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.3). Extract `UP-P1-14`. Audit sources: Antigravity AG-3; fx F2. Type: ADOPT.
- **What it does.** Plain: a written table of exit codes so a coding agent can
  branch on the result of a run without parsing text. Technical: a
  documented exit-code table (0 ok, 1 failed check/turn, 2 usage error,
  distinct code for save failure), honoured by the driver runner; a
  denied tool, failed step, or incomplete run exits non-zero with a
  machine-readable reason; a timeout returns partial output with a
  warning, never a bare failure or a false success.
- **Why deferred:** Phase 1 triage backlog — a contract that P1-09
  (save-failure code), P1-11 (spend code), P1-12 (watchdog exit), and
  P1-13 (structured errors) all have to agree with; sized as its own
  slice, written once and honoured everywhere.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the binary's exit path
  and the driver runner, which honours the table. *Build order:* with
  P1-11, P1-12, P1-13; the save-failure code is the one P1-09's store
  taxonomy needs. *Dependencies/crates:* none new. *Config surface:*
  none — a contract, not a setting. *Tests + acceptance:* each table
  row is exercised (ok, failed check/turn, usage error, save failure);
  a denied tool or incomplete run exits non-zero with a
  machine-readable reason; a timeout yields partial output plus a
  warning, never a bare failure or a false success. *Must NOT break:*
  any existing exit-code behaviour a coding agent already depends on (the table
  documents it, it does not silently change it); the driver protocol.
- **Handoff notes.** Cross-reference: this is the exit-code contract
  the audit names; P1-09, P1-11, and P1-12 all feed codes into it.
  Gaps: the audit fixes 0/1/2 but not the save-failure code value or
  the timeout code — the builder assigns them in the table and records
  them here. Read first: audit §3.3 P1-14.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

#### Credential hygiene (audit §3.4)

### DF-7.55 — Credential storage + masking + boundary hygiene (updates audit P1-15)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.4). Extract `UP-P1-15`. Audit sources: Cursor CU-01; ACP-01; Codex CX-24; Claude Code N-12. Type: IMPROVE.
- **What it does.** Plain: credentials live in the operating system's
  secret store, are never shown in logs or prompts, and are never
  passed as command arguments. Technical: credentials live in the OS
  secret store with automatic migration, falling back to an owner-only
  file; every write is a single atomic step and a legacy world-readable
  file is locked down before it is read; credentials are masked in
  logs, transcripts, and approval prompts (default-on, not a flag); any
  command that accepts a secret accepts it via stdin (or the Secure
  Vault flow), never as an argument; credential-shaped values arriving
  over a protocol boundary are held in memory only, placeholders in
  SQLite/logs, with a one-off scrub note for pre-existing stored values.
- **Why deferred:** Phase 1 triage backlog — the largest credential
  merge in the audit (four filed items), spanning storage, masking, and
  protocol boundaries; needs its own slice, possibly split.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* credential storage
  (OS secret store + owner-only fallback), log/transcript/prompt
  rendering (masking), command invocation (stdin, never argv), and the
  protocol boundary (memory-only holding, placeholders in storage).
  *Build order:* alongside P1-06 (protected config files, `.env`
  never auto-loads) and P1-16 (debugger block, which protects the same
  credentials in memory). *Dependencies/crates:* the OS secret-store
  crate for the target platform; no crate named by the audit.
  *Config surface:* none for masking (default-on, not a flag); the
  fallback file path is the existing credential-file location.
  *Tests + acceptance:* a credential never appears in logs,
  transcripts, or approval prompts; a legacy world-readable file is
  locked down before it is read; a secret passed to a command travels
  via stdin, never argv; a credential-shaped value over the protocol
  boundary leaves only a placeholder in SQLite/logs; migration to the
  OS store runs automatically. *Must NOT break:* the permission policy;
  doctor/diagnostics; the Secure Vault flow; the fail-closed rule.
- **Handoff notes.** Gaps: the audit names no OS-store crate and no
  scrub-note wording — the builder picks the crate and writes the note
  from DefterCode's own vocabulary. Read first: audit §3.4 P1-15.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.56 — Debugger / process-inspection block by default (updates audit P1-16)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.4). Extract `UP-P1-16`. Audit sources: Cursor CU-03. Type: ADOPT.
- **What it does.** Plain: another program running as the same user
  cannot attach a debugger to DefterCode and read the credentials it
  holds — unless Peter explicitly opts in before launch. Technical:
  other processes running as the same user cannot attach a debugger to
  the agent process (and so cannot read the credentials it holds);
  attaching a debugger requires an explicitly-named opt-in flag set
  before launch. Must not break doctor/diagnostics.
- **Why deferred:** Phase 1 triage backlog — a platform-level hardening
  step, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* process startup
  (debugger-attach prevention, on by default). *Build order:* with
  P1-15 (credential hygiene — the same credentials are being protected);
  before any release that ships credentials in memory longer.
  *Dependencies/crates:* the platform's process-hardening facility;
  no crate named by the audit. *Config surface:* one explicitly-named
  opt-in flag, set before launch only. *Tests + acceptance:* a
  same-user debugger attach is refused by default; the opt-in flag
  permits it; doctor/diagnostics still work with the block on.
  *Must NOT break:* doctor/diagnostics (explicitly); crash reporting
  (see P1-18); legitimate debugging under the opt-in flag.
- **Handoff notes.** Gaps: the audit gives no flag name and no
  platform mechanism — both are DefterCode's own choices at build
  time, and the mechanism differs per platform. Read first: audit
  §3.4 P1-16.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

#### Driver event feed, streaming, and session UX (audit §3.5)

### DF-7.57 — Headless event feed: all producers, image payloads, failure preservation, first-delta latency (updates audit P1-17)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-17`. Audit sources: Grok G1; Cursor CU-06; fx F4. Type: IMPROVE.
- **What it does.** Plain: the headless event stream tells a coding agent
  everything, as it happens — every producer, every shell-output
  chunk, every model-call step, images included — and nothing printed
  before a failure is lost. Technical: extend the C1 event vocabulary
  with an explicit per-producer checklist (workflow agents included,
  with a regression test per producer); carry image payloads in the
  stream; on headless error, emit/preserve everything printed before
  the failure; one event per chunk of shell output as it runs; exactly
  one step-started/step-completed event per model call with duration;
  the first text delta is emitted as soon as the provider streams it,
  measured in CI against a fixed threshold.
- **Why deferred:** Phase 1 triage backlog — an extension of the frozen
  C1 event vocabulary, needing its own slice and per-producer
  regression tests.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the driver event feed
  (C1 vocabulary, per-producer emission) and the headless error path
  (preserve pre-failure output). *Build order:* with P1-11 (provider
  errors surfaced immediately) and P1-19 (live step checklist, which
  consumes the same step events); after any C1 change is approved as
  additive. *Dependencies/crates:* none new. *Config surface:* the CI
  first-delta latency threshold (a fixed number, recorded in CI, not a
  user setting). *Tests + acceptance:* one regression test per producer
  on the checklist; image payloads round-trip through the stream;
  pre-failure output survives a headless error; shell output arrives
  one event per chunk; exactly one step-started/step-completed pair per
  model call, with duration; first-delta latency is measured in CI
  against the fixed threshold. *Must NOT break:* the C1 contract (v1.0
  frozen — new events are additive, never a change to an existing event
  shape without Peter's approval and a version bump); the driver
  protocol; agent-driver mode.
- **Handoff notes.** Cross-reference: this is the driver event feed the
  audit names. Gaps: the audit gives no first-delta threshold value and
  no producer list — the builder takes the producer list from
  DefterCode's own event emitters and sets the threshold at build time.
  Read first: audit §3.5 P1-17.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.58 — Session picker + resume-most-recent + crash banner (updates audit P1-18)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-18`. Audit sources: Grok G4; fx F5; Pi PI-13. Type: IMPROVE.
- **What it does.** Plain: picking up where Peter left off is one
  step — the picker shows what is open, the most recent session is one
  shortcut away, and a crashed session says so on startup with the
  exact command to resume it. Technical: the session picker marks open
  sessions; a "resume most recent" shortcut; a cross-window fork
  attempt becomes a notice naming the open window, never an error that
  looks like a failure; a local crash-report file with a fixed
  documented path (JSON Lines, no prompt/secret content); on startup, a
  banner naming the interrupted turn and its resume command; the resume
  hint is built from the recorded launch flags so resuming cannot
  silently widen permissions.
- **Why deferred:** Phase 1 triage backlog — session-picker and
  crash-reporting UX, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the session picker, the
  resume path (launch-flag recording), startup (crash banner), and the
  crash-report file. *Build order:* after P1-09 (store taxonomy — the
  crash banner reports what the store knows) and P1-05 (resume
  reopens with safe permissions — the resume hint must not widen
  them). *Dependencies/crates:* none new. *Config surface:* the fixed
  documented crash-report path. *Tests + acceptance:* open sessions
  are marked in the picker; resume-most-recent lands on the latest
  session; a cross-window fork attempt yields a notice naming the open
  window; the crash-report file holds JSON Lines with no prompt or
  secret content; startup shows the interrupted turn and its resume
  command; the resume hint reproduces the recorded launch flags.
  *Must NOT break:* the permission policy (resume must never widen
  permissions — see P1-05); session resume; the fail-closed rule.
- **Handoff notes.** Gaps: the audit gives no crash-report path — the
  builder picks the fixed path from DefterCode's own layout and
  documents it. Read first: audit §3.5 P1-18.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.59 — Live step checklist + per-phase timers (updates audit P1-19)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-19`. Audit sources: Antigravity AG-2; Cursor CU-06 (step events, shared with P1-17). Type: ADOPT.
- **What it does.** Plain: during a multi-step turn Peter can see
  where the work is — how many steps are done, how many were skipped
  or failed — and how long thinking took versus each tool. Technical:
  during a multi-step turn the status line shows N/M steps with
  skipped/failed counts and times thinking separately from each running
  tool.
- **Why deferred:** Phase 1 triage backlog — a status-line display
  driven by the step events, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the TUI/driver status
  line, consuming the step-started/step-completed events. *Build
  order:* after P1-17 (the step events it consumes); the step-event
  shape is shared with P1-17, so the two are built together or P1-17
  first. *Dependencies/crates:* none new. *Config surface:* none
  expected. *Tests + acceptance:* the status line shows the step count,
  skipped count, and failed count for a multi-step turn; thinking time
  and per-tool time are shown separately. *Must NOT break:* terse by
  default (on-demand detail, not chat noise); the driver protocol;
  the C1 event vocabulary.
- **Handoff notes.** Gaps: the audit gives no status-line format — the
  builder follows DefterCode's existing status-line style. Read first:
  audit §3.5 P1-19.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.60 — Atomic multi-edit + stale-read guard (updates audit P1-20)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-20`. Audit sources: Antigravity AG-1; Cursor CU-05. Type: IMPROVE.
- **What it does.** Plain: several edits to one file go in together or
  not at all — and a whole-file rewrite is refused if someone else
  changed the file since the agent last read it. Technical: several
  non-overlapping edits to one file apply in a single call,
  all-or-nothing; before a whole-file rewrite, check the file's current
  state against what the agent last read — if it changed, refuse the
  rewrite instead of silently overwriting newer edits.
- **Why deferred:** Phase 1 triage backlog — an edit-tool semantics
  change, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the Edit tool (atomic
  multi-edit) and the whole-file rewrite path (stale-read check).
  *Build order:* after P1-03 (writes stay inside working directories)
  so the atomicity rule sits inside the write boundary. *Dependencies/
  crates:* none new. *Config surface:* none expected. *Tests +
  acceptance:* non-overlapping edits to one file apply together or
  none apply; overlapping edits are rejected, not half-applied; a
  whole-file rewrite after an external change is refused, with the
  newer content intact. *Must NOT break:* the permission policy
  (P1-03 write boundary, P1-06 protected-class ask); the fail-closed
  rule.
- **Handoff notes.** Gaps: the audit does not say how the "last read"
  state is recorded (hash, mtime, or version) — the builder picks from
  DefterCode's own file handling. Read first: audit §3.5 P1-20.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.61 — Agent-environment marker for spawned commands (updates audit P1-21)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-21`. Audit sources: fx F3. Type: ADOPT.
- **What it does.** Plain: every command DefterCode spawns carries one
  documented marker saying it came from the agent, so Peter's own
  tools and scripts can tell agent-driven runs apart. Technical: child
  commands receive one documented env var identifying the agent
  environment, so Peter's tools and scripts can detect agent-driven
  execution. Information only — never usable as a credential or a
  bypass signal.
- **Why deferred:** Phase 1 triage backlog — a one-variable addition
  to child-process environments, small but needing its own slice and
  its own documentation so the marker is never misused.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* child-process
  environment construction (every spawned command). *Build order:* any
  time after P1-06 (which owns child-shell environment hygiene — the
  provider key is dropped; this marker is added). *Dependencies/crates:*
  none new. *Config surface:* the one documented env var name and
  value. *Tests + acceptance:* a spawned command sees the marker; the
  marker's value cannot be used as a credential or as a bypass signal
  anywhere in DefterCode. *Must NOT break:* the permission policy; the
  P1-06 rule (provider key dropped from child shells); the P1-15 rule
  (secrets never in argv — the marker is not a secret and must never
  become one).
- **Handoff notes.** Gaps: the audit gives no variable name or value —
  the builder names it from DefterCode's own vocabulary and documents
  it as information-only. Read first: audit §3.5 P1-21.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.62 — Sandbox hardening: private per-workspace temp + three network modes (updates audit P1-22)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.5). Extract `UP-P1-22`. Audit sources: Cursor CU-04; Kiro K7. Type: IMPROVE.
- **What it does.** Plain: sandboxed commands get their own private
  temporary directory instead of the shared system one, and the network
  is a clear three-way choice. Technical: sandboxed commands get a
  private, workspace-scoped temp directory instead of the shared system
  `/tmp`; the sandbox offers three network modes (blocked / limited to
  common dev hosts / open) as the user-facing choice; local stdio MCP
  servers can run inside the same sandbox.
- **Why deferred:** Phase 1 triage backlog — sandbox construction work,
  sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* sandbox setup (temp
  directory, network mode) and stdio MCP server launch inside the
  sandbox. *Build order:* after P1-01 (containment ≠ consent — the
  sandbox stays a containment mechanism, and the network mode is a
  containment choice, not approval). *Dependencies/crates:* the
  sandbox's existing mechanism; no new crate named by the audit.
  *Config surface:* the three network modes as the user-facing choice;
  the workspace-scoped temp location. *Tests + acceptance:* a sandboxed
  command's temp directory is private to its workspace and not the
  shared system temp; each network mode behaves as named; a local stdio
  MCP server runs inside the same sandbox. *Must NOT break:* the
  permission policy; P1-01 (no sandbox flag implies approval); the
  fail-closed rule; MCP servers that must stay outside the sandbox
  (opt-out recorded by the builder).
- **Handoff notes.** Gaps: the audit does not list which hosts count as
  "common dev hosts" for the limited mode — the builder defines the
  list from DefterCode's own needs at build time. Read first: audit
  §3.5 P1-22.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

#### Doctor, compaction, skills, and process (audit §3.6)

### DF-7.63 — Doctor gains broken-things + scoped modes + stale-key detection (updates audit P1-23)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-23`. Audit sources: Claude Code N-06; Codex CX-14; Grok G17; ACP-29. Type: IMPROVE.
- **What it does.** Plain: `defter doctor` becomes the place that finds
  what is broken — every loaded skill, command, agent, keybinding, and
  hook matcher is listed, anything broken or never-matching is reported
  with a fix hint — and it can check just one area at a time. Technical:
  `defter doctor` lists every loaded skill/command/agent/keybinding/
  hook-matcher and reports anything broken or never-matching with a fix
  hint; a scoped mode checks only config/connectivity/WebSocket health;
  stale config keys are reported; an ACP-doctor mode (Phase 3, with the
  ACP server) runs a live handshake and reports negotiated version and
  fallback reason. Doctor runs in CI and never starts a session.
- **Why deferred:** Phase 1 triage backlog — doctor is a diagnostics
  surface, and this widens it considerably; sized as its own slice
  (the ACP-doctor half is Phase 3, not Phase 1).
- **When scheduled:** Phase 1 triage backlog for the broken-things,
  scoped-mode, and stale-key parts — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. The ACP-doctor mode is
  Phase 3. Not scheduled to land before the benchmark.
- **Implementation details.** *Where it fits:* the doctor command
  (inventory listing, broken/never-matching reporting, scoped mode,
  stale-key detection); the ACP-doctor mode lives with the Phase 3 ACP
  server work. *Build order:* after P1-10 (sandbox failures already
  report to doctor) and P1-32 (published config schemas — stale-key
  detection leans on knowing which keys are current). *Dependencies/
  crates:* none new. *Config surface:* the scoped-mode flag (config /
  connectivity / WebSocket health). *Tests + acceptance:* doctor lists
  every loaded item; a broken skill and a never-matching hook matcher
  are each reported with a fix hint; a stale config key is reported;
  the scoped mode checks only its area; doctor runs in CI and never
  starts a session. *Must NOT break:* doctor as a read-only diagnostic
  (it never starts a session, never writes); the P1-16 rule (doctor
  still works with the debugger block on).
- **Handoff notes.** Gaps: the audit gives no scoped-mode flag name and
  no fix-hint format — the builder follows DefterCode's existing doctor
  output style. Read first: audit §3.6 P1-23.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.64 — Compaction ladder + per-model threshold (updates audit P1-24)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-24`. Audit sources: Claude Code N-07. Type: IMPROVE.
- **What it does.** Plain: when the conversation gets too long,
  compaction degrades in steps instead of stranding the session — a
  shorter summary first, then a compact at the limit, then a plain
  failure message. Technical: compaction degrades in steps instead of
  stranding the session: retry with a shorter summary, then compact at
  the limit, then fail gracefully with a plain message. The
  auto-compact threshold is per-model (from the model table), not one
  global number. Bounded — at most the stated retries, then stop.
- **Why deferred:** Phase 1 triage backlog — compaction behaviour
  change, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the compaction path
  (retry ladder) and the model table (per-model auto-compact
  threshold). *Build order:* after the model table exists as the
  threshold source; before P1-26 (cache-prefix discipline), which also
  touches what is sent back each turn. *Dependencies/crates:* none new.
  *Config surface:* the per-model threshold lives in the model table;
  the retry bound is a fixed number. *Tests + acceptance:* a compaction
  that fails retries with a shorter summary, then compacts at the
  limit, then fails with a plain message — and stops after the stated
  retries; two models with different table thresholds compact at
  different points. *Must NOT break:* session continuity (a failed
  compaction must not strand the session); the fail-closed rule; the
  one global model-agnostic prompt.
- **Handoff notes.** Cross-reference: this is the compaction ladder the
  audit names. Gaps: the audit gives no retry count and no threshold
  values — the builder sets both from DefterCode's own model table at
  build time. Read first: audit §3.6 P1-24.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.65 — Skills served by MCP servers (updates audit P1-25)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-25`. Audit sources: Claude Code N-08. Type: ADOPT.
- **What it does.** Plain: a skill can come from an attached MCP server
  as well as from a file — it is listed with the server named, and it
  is used the same way. Technical: the skill loader can list skills
  offered by an attached MCP server alongside file skills, with the
  server named in the skill's identity; invoked the same way as a file
  skill. Server skills are referenced, never copied into the repo; a
  new skill source is a new trust boundary — server skills need
  approval before first use in a session.
- **Why deferred:** Phase 1 triage backlog — a new skill source and a
  new trust boundary, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the skill loader
  (server skills listed alongside file skills) and the trust boundary
  (approval before first use in a session). *Build order:* after P1-05
  (trust gate — a new skill source is a new trust boundary, judged
  under the same rule) and P1-06 (skill files are a protected class).
  *Dependencies/crates:* the MCP client already in the binary; no new
  crate named by the audit. *Config surface:* none new — the server is
  named in the skill's identity. *Tests + acceptance:* a server skill
  is listed with its server named and invokes like a file skill; a
  server skill is not copied into the repo; a server skill needs
  approval before its first use in a session. *Must NOT break:* the
  P1-05 trust gate; the permission policy; the fail-closed rule; the
  no-verbatim rule (a server skill is referenced, never copied).
- **Handoff notes.** Gaps: the audit gives no approval-prompt shape for
  first use — the builder follows DefterCode's existing approval-card
  style (see P1-08). Read first: audit §3.6 P1-25.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.66 — Cache-prefix preservation discipline (updates audit P1-26)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-26`. Audit sources: fx F1; Pi PI-5. Type: OPTIMIZE.
- **What it does.** Plain: keep the start of every prompt identical
  from turn to turn so the provider's prompt cache keeps working — and
  count every time something breaks it. Technical: earlier turns are
  sent back unchanged; folder rules arrive as a note, not inline;
  named-skill instructions sent only on the invoking turn; changing the
  effort level or tool list mid-session keeps the prompt cache where
  the provider allows it; idle cache warming only when the refresh is
  expected to pay for itself, counted against the spend cap. A
  cache-break counter in diagnostics: any mechanism that adds context
  must preserve the prefix or justify the break.
- **Why deferred:** Phase 1 triage backlog — a prompt-construction
  discipline plus a diagnostics counter, sized as its own slice; the
  audit cites a measured gain (61.3% → 82.0% cache reads, 41% fewer
  uncached tokens) as the evidence for the discipline, not a promise
  for DefterCode's numbers.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* prompt construction
  (prefix preservation, folder rules as a note, skill instructions
  only on the invoking turn), the effort/tool-list change path, idle
  warming (spend-cap-counted), and diagnostics (cache-break counter).
  *Build order:* after P1-24 (compaction ladder — compaction also
  rewrites context, so the two must agree on what "preserve the prefix"
  means) and P1-30 (mid-conversation effort change — the effort change
  must keep the cache where the provider allows). *Dependencies/crates:*
  none new. *Config surface:* idle warming is counted against the
  spend cap; no new user setting named by the audit. *Tests +
  acceptance:* earlier turns are sent back byte-identical; folder rules
  arrive as a note; skill instructions appear only on the invoking
  turn; a mid-session effort or tool-list change keeps the cache where
  the provider allows; the diagnostics counter rises on a break and
  every break has a justification. *Must NOT break:* the one global
  model-agnostic prompt; the spend cap (warming is counted against
  it); the P1-24 compaction ladder.
- **Handoff notes.** Cross-reference: this is the cache-prefix
  discipline the audit names. Gaps: the audit gives no diagnostics
  counter location and no warming cost threshold — the builder sets
  both from DefterCode's own diagnostics and spend-cap code. Read
  first: audit §3.6 P1-26.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.67 — Scripted tool orchestration in a sandbox (updates audit P1-27)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-27`. Audit sources: Pi PI-1. Type: ADOPT.
- **What it does.** Plain: instead of one tool call per model turn, the
  model writes a short script that calls the harness's tools in
  parallel and returns one structured result. Technical: the model
  writes a short script that calls the harness's tools in parallel and
  returns a structured result, instead of one tool call per model turn;
  the script runs in a sandbox with a bounded worker pool and a queue
  when all workers are busy. Every tool call the script makes is still
  permission-gated exactly as a direct call.
- **Why deferred:** Phase 1 triage backlog — a new execution path
  (scripted orchestration) with its own sandbox and worker pool, sized
  as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the tool-call path (a
  script entry point alongside direct calls), the sandbox (script
  execution), and the worker pool (bounded, with a queue). *Build
  order:* after P1-01–P1-04 (every scripted call is permission-gated
  exactly as a direct call, so the permission semantics must be
  settled first) and P1-22 (sandbox hardening). *Dependencies/crates:*
  a scripting host for the harness's own tool calls; no crate named by
  the audit — the builder picks from DefterCode's own stack, and the
  script language is DefterCode's own (not a comparator's).
  *Config surface:* the worker-pool bound and the queue behaviour.
  *Tests + acceptance:* a script calling tools in parallel returns one
  structured result; a scripted tool call that the policy denies is
  denied exactly as a direct call would be; a busy pool queues instead
  of spawning unbounded workers. *Must NOT break:* the permission
  policy (no scripted call escapes it); the fail-closed rule; the
  P1-01 rule (sandboxing a script never implies approval).
- **Handoff notes.** Gaps: the audit names no script language and no
  pool size — both are DefterCode's own choices at build time. Read
  first: audit §3.6 P1-27.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.68 — Deferred/hidden tool exposure with tool search **[GATED]** (updates audit P1-28)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-28`. Audit sources: Pi PI-2. Type: ADOPT.
- **What it does.** Plain: tools are sorted into visible, model-only,
  script-only, deferred, and hidden — the model searches for a tool
  when it needs one instead of being shown all of them up front, and
  the first prompt never waits for slow tool servers. Technical: tools
  are declared directly visible, model-only, script-only, deferred
  (loaded on demand by a search tool), or hidden; the model searches
  for a tool by name/purpose when it needs one, and the first prompt
  never waits for slow tool servers to connect. **Exposure changes
  which tools the model *sees*, so this lands only via the C15 gate.**
- **Why deferred:** **[GATED] — lands only via the C15 gate
  (benchmark evidence, brought back to Peter).** Changing tool
  exposure changes model behaviour, so it cannot land on a feature
  argument alone; it needs benchmark evidence and Peter's call.
- **When scheduled:** Unscheduled — gated on C15 benchmark evidence and
  Peter's decision. Not in the before-benchmark vs Phase 1.5 proposal
  until the gate clears. Not scheduled to land before the benchmark.
- **Implementation details.** *Where it fits:* the tool registry
  (exposure declarations per tool) and the first-prompt path (never
  waits for slow tool servers). *Build order:* only after the C15 gate
  clears; the exposure taxonomy is defined first, then the search tool,
  then the deferred loading. *Dependencies/crates:* none new.
  *Config surface:* the per-tool exposure declaration. *Tests +
  acceptance (once gated):* each exposure class behaves as declared; a
  deferred tool loads on demand via search; the first prompt does not
  wait for slow tool servers; benchmark evidence shows the exposure
  change's effect before Peter is asked. *Must NOT break:* the C15
  gate itself (no landing without it); the permission policy (a hidden
  tool is not an ungated tool — hiding is not permission); the
  fail-closed rule. **Do NOT present this entry as buildable without
  the gate.**
- **Handoff notes.** **[GATED] — lands only via the C15 gate
  (benchmark evidence, back to Peter).** Gaps: the audit gives no
  exposure taxonomy defaults (which tools start in which class) — the
  builder proposes the taxonomy with the gate evidence, for Peter.
  Read first: audit §3.6 P1-28.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.69 — Model-list resilience: timed fallback, cached list, retry hint (updates audit P1-29)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-29`. Audit sources: Cursor CU-08. Type: IMPROVE.
- **What it does.** Plain: creating or resuming an agent never fails or
  hangs just because the model list is slow or rate-limited — it
  proceeds with the model Peter asked for and checks it on first use.
  Technical: creating/resuming an agent never fails or hangs on a
  slow/rate-limited model-list request: after a short timeout the agent
  is created with the requested model (checked on first send); the
  cached list expires after minutes; errors carry a retry-after hint.
  The static model table is the fallback; a missing model triggers a
  refresh.
- **Why deferred:** Phase 1 triage backlog — a resilience rule over
  agent creation/resume, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* agent creation/resume
  (model-list fetch with timeout and fallback) and the model table
  (static fallback, refresh on a missing model). *Build order:* after
  the model table exists; alongside P1-24 (the model table also holds
  the per-model compaction threshold). *Dependencies/crates:* none new.
  *Config surface:* the list-fetch timeout and the cache expiry
  (minutes). *Tests + acceptance:* agent creation succeeds with the
  requested model when the list fetch times out, and the model is
  checked on first send; a stale cached list expires after minutes; a
  list error carries a retry-after hint; a missing model triggers a
  refresh. *Must NOT break:* session resume; the model table as the
  source of truth; the fail-closed rule (a failed list fetch is a
  fallback, never a silent wrong model).
- **Handoff notes.** Gaps: the audit gives no timeout value and no
  cache-expiry minutes — the builder sets both from DefterCode's own
  provider layer. Read first: audit §3.6 P1-29.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.70 — Mid-conversation reasoning-effort change (updates audit P1-30)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-30`. Audit sources: Codex CX-05; Pi PI-16. Type: IMPROVE.
- **What it does.** Plain: the reasoning-effort level can be changed
  part-way through a conversation, not only when the session starts —
  and the record shows which effort answered each turn. Technical: the
  reasoning-effort level can be changed during a conversation, not only
  at session start; the session record notes which effort answered each
  turn. Effort is a runtime knob, not a prompt variant.
- **Why deferred:** Phase 1 triage backlog — an effort knob plus
  per-turn session-record annotation, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the session record
  (effort per turn) and the effort control (runtime change). *Build
  order:* with P1-26 (an effort change must keep the prompt cache
  where the provider allows) and after P1-24 (compaction thresholds
  are per-model — effort changes must not confuse the threshold source).
  *Dependencies/crates:* none new. *Config surface:* the effort levels
  themselves (already a concept); no new setting named by the audit.
  *Tests + acceptance:* effort changes mid-conversation and takes
  effect on the next turn; the session record names the effort that
  answered each turn; an effort change does not rewrite the prompt as
  a variant. *Must NOT break:* the one global model-agnostic prompt
  (effort is a runtime knob, not a prompt variant); the P1-26
  cache-prefix discipline; session resume.
- **Handoff notes.** Gaps: the audit gives no effort-change command or
  control shape — the builder follows DefterCode's existing session
  controls. Read first: audit §3.6 P1-30.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.71 — Release discipline: strip symbols, signed/verified updates, exact pins, dated changelog (updates audit P1-31)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-31`. Audit sources: Codex CX-06; Cursor CU-02; Pi PI-3; Muse Code M42. Type: OPTIMIZE + process.
- **What it does.** Plain: releases are verifiable and reproducible —
  the shipped binary is stripped, updates are checked against their
  published checksum before anything is installed, dependencies are
  pinned exactly, and every changelog entry is dated with a short
  advisory for every security fix. Technical: release packaging strips
  symbols from the shipped binary while preserving them in build
  outputs; an update downloads only from the vendor's release hosts and
  is checked against its published SHA-256 before anything is installed
  (mismatch stops the update, installs nothing); internal dependencies
  pinned to exact versions; the release pipeline asserts the published
  surface contains no experimental paths; every changelog entry carries
  a date and every security fix gets a short advisory.
- **Why deferred:** Phase 1 triage backlog — release-pipeline and
  process work, not runtime behaviour; sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the release pipeline
  (strip, pin check, published-surface assertion, dated changelog,
  advisory) and the update path (vendor-host-only download, SHA-256
  check before install). *Build order:* after the release pipeline
  exists in its current form; the SHA-256 check lands before any
  self-update is offered to Peter. *Dependencies/crates:* the release
  tooling already in the repo; no new crate named by the audit.
  *Config surface:* the vendor release hosts (allow-listed); the
  published SHA-256 source. *Tests + acceptance:* the shipped binary is
  stripped and build outputs keep symbols; an update with a mismatched
  SHA-256 stops and installs nothing; a dependency without an exact pin
  fails the pipeline; an experimental path in the published surface
  fails the pipeline; every changelog entry has a date; every security
  fix has a short advisory. *Must NOT break:* the existing release
  flow; CI (`./scripts/ci.sh` must pass on every commit); the
  binary-strings gate.
- **Handoff notes.** Gaps: the audit gives no advisory format and no
  definition of "experimental path" for the surface assertion — the
  builder defines both from DefterCode's own release layout. Read
  first: audit §3.6 P1-31.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.72 — Published JSON schemas for configuration files (updates audit P1-32)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-32`. Audit sources: Pi PI-4. Type: ADOPT.
- **What it does.** Plain: every config file gets a published schema so
  Peter's editor can validate and complete it — and DefterCode checks
  the file against the same schema every time it loads it. Technical:
  every config file (settings, models, keybindings, themes) has a
  published JSON Schema so editors validate and complete it; startup
  validates with the same schema as later reloads. Strict config still
  rejects unknown fields.
- **Why deferred:** Phase 1 triage backlog — a schema per config file
  plus same-schema validation on startup and reload, sized as its own
  slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* the config files
  (one published schema each) and config loading (startup and reload
  validate with the same schema). *Build order:* before P1-23 (doctor's
  stale-key detection leans on knowing which keys are current) and
  P1-10 (unknown sandbox-config keys are already hard errors — the
  schema makes that check uniform). *Dependencies/crates:* a JSON
  Schema validator; no crate named by the audit. *Config surface:*
  the schemas themselves, published alongside the config files.
  *Tests + acceptance:* each config file has a published schema; an
  editor can validate and complete against it; startup and reload
  reject the same invalid file; unknown fields are still rejected.
  *Must NOT break:* strict config (unknown fields rejected); the
  P1-10 rule (unreadable config is never clobbered); existing valid
  config files (no reformat forced on Peter).
- **Handoff notes.** Gaps: the audit gives no schema publication
  location — the builder picks it from DefterCode's own docs layout.
  Read first: audit §3.6 P1-32.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.73 — Import trust gate: drop approval state on import (updates audit P1-33)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-33`. Audit sources: ACP-02. Type: ADOPT.
- **What it does.** Plain: a session brought in from a file starts with
  no approvals carried over — everything is asked again in the live
  session. Technical: a session imported from a file (or resumed from
  untrusted storage) starts with no carried-over approvals: approvals
  are re-asked in the live session; recipe/template values, container
  IDs, and provider session IDs are dropped with it; templates are
  never re-rendered on load/fork. The session store never persists an
  approval in importable form.
- **Why deferred:** Phase 1 triage backlog — an import-path trust rule,
  sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* session import (strip
  approvals and the named identifiers) and the session store (never
  persists an approval in importable form). *Build order:* after P1-05
  (trust gate — import is the same principle applied to a file) and
  P1-09 (store taxonomy — the store is where importable approvals
  must never be written). *Dependencies/crates:* none new.
  *Config surface:* none. *Tests + acceptance:* an imported session
  starts with zero approvals and re-asks them live; recipe/template
  values, container IDs, and provider session IDs are gone after
  import; a template is never re-rendered on load or fork; the store
  holds no approval in importable form. *Must NOT break:* the P1-05
  trust gate; session resume for non-imported sessions; the
  fail-closed rule.
- **Handoff notes.** Gaps: the audit gives no import format detail —
  the builder works from DefterCode's own session format at build
  time. Read first: audit §3.6 P1-33.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.

### DF-7.74 — Git-ref source pinning (pattern only, no marketplace) (updates audit P1-34)
- **Source:** Updates audit 3 Dec 2026 (`UPDATES_AUDIT.md` §3.6). Extract `UP-P1-34`. Audit sources: Grok G8. Type: ADOPT.
- **What it does.** Plain: anything DefterCode ever loads from outside
  — a skill, a plugin, an MCP definition — records exactly which git
  source and ref it came from, and a pinned ref is checked on load.
  Technical: any external source DefterCode ever loads (skills,
  plugins, MCP definitions) records its git URL + ref, and a pinned ref
  is verified on load; an update failure exits non-zero with a one-line
  result. No marketplace, no remote store, no auto-install.
- **Why deferred:** Phase 1 triage backlog — a pinning pattern over
  external sources, sized as its own slice.
- **When scheduled:** Phase 1 triage backlog — coordinator proposes
  before-benchmark vs Phase 1.5; Peter decides. Not scheduled to land
  before the benchmark.
- **Implementation details.** *Where it fits:* external-source loading
  (record URL + ref, verify a pinned ref on load) and the update path
  (failure exits non-zero with a one-line result). *Build order:* after
  P1-05 (trust gate) and P1-25 (server skills — a pinned server skill
  is still a pinned source); alongside P1-31 (release discipline —
  exact pins are the same idea applied to dependencies). *Dependencies/
  crates:* git ref verification; no crate named by the audit.
  *Config surface:* the recorded URL + ref per external source.
  *Tests + acceptance:* a loaded external source records its URL and
  ref; a pinned ref that does not match fails verification on load; an
  update failure exits non-zero with a one-line result. *Must NOT
  break:* the P1-05 trust gate; the P1-14 exit-code contract (the
  update-failure exit is a defined code); the fail-closed rule. **No
  marketplace, no remote store, no auto-install — this entry is the
  pinning pattern only.**
- **Handoff notes.** Cross-reference: this is the git-ref pinning the
  audit names — pattern only, no marketplace. Gaps: the audit gives no
  record format for the URL + ref — the builder picks it from
  DefterCode's own source records. Read first: audit §3.6 P1-34.
- **Status:** proposed — triage pending (updates audit, 3 Dec 2026), not approved scope.


---

## §8 — G.O.A.T. items (not DefterCode — recorded here so the graph proposal is not lost)

Peter instructed (3 Dec 2026 ~18:18 WAT) that Graph Engineering also be
reviewed for the Karpathy Autoresearch build in G.O.A.T. — only if it will
make it better. The verdicts below are from `GRAPH_ENGINEERING.md` §5.
These are **G.O.A.T. work, not DefterCode work**; they live here only so the
decision is on file in the repo that holds the graph research. They do not
belong in any DefterCode phase plan.

### DF-8.01 — G.O.A.T. inner loop as an explicit graph (propose → run → score → keep/discard → log → repeat)
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §5. Extract `D1`
  (limits extract, Part D).
- **What it does.** Plain: write down G.O.A.T.'s inner experiment loop as a
  graph with a checkpoint after every step — so a crashed 30-minute
  experiment resumes where it stopped instead of re-running from scratch.
  Technical: the inner loop (propose → run → score → keep/discard → log →
  repeat) as named nodes with conditional edges and shared state; per-step
  checkpoints; the trace becomes a graph path, so a tabu is a repeated edge
  and an unexplored option is an unvisited node.
- **Why it is a change (small):** verdict "YES, small" — crash resume without
  re-running a 30-minute experiment, per-step testing, and a trace that is a
  graph path.
- **When scheduled:** G.O.A.T. Phase 2 gate D13. No change to the weekly
  cadence, validation, or no-recursion rule.
- **Implementation details.** *Where it fits:* the G.O.A.T. Karpathy Loop
  build (not this repo). *Build order:* name the steps as nodes; add
  per-step checkpoints; verify a crashed experiment resumes. *Tests +
  acceptance:* a killed experiment resumes from the last step checkpoint.
  *Must NOT break:* the weekly cadence, the validation rules, no-recursion.
- **Handoff notes.** Read first: `GRAPH_ENGINEERING.md` §5. This is G.O.A.T.
  work — do not build it in DefterCode.
- **Status:** deferred — G.O.A.T. Phase 2 gate D13 (not DefterCode).

### DF-8.02 — G.O.A.T. outer (bilevel) loop as graph transformations
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §5. Extract `D2`.
- **What it does.** Plain: describe G.O.A.T.'s outer loop (the loop that
  tunes the inner loop) as changes to the graph — forbid an edge (tabu),
  re-weight edges (bandit), force an unvisited node (orthogonal sweep) —
  instead of as separate machinery. Technical: the bilevel loop expressed as
  graph transformations on the DF-8.01 graph.
- **Why it is a change:** verdict "YES" at Phase 3 gate D14 — it unifies the
  outer loop's vocabulary with the inner loop's.
- **When scheduled:** G.O.A.T. Phase 3 gate D14.
- **Implementation details.** *Where it fits:* the G.O.A.T. Karpathy Loop
  build (not this repo). *Tests + acceptance:* a tabu forbids an edge; a
  bandit re-weights edges; an orthogonal sweep forces an unvisited node.
  *Must NOT break:* the weekly cadence, validation, no-recursion.
- **Handoff notes.** Read first: `GRAPH_ENGINEERING.md` §5. G.O.A.T. work,
  not DefterCode.
- **Status:** deferred — G.O.A.T. Phase 3 gate D14 (not DefterCode).

### DF-8.03 — Agents that build agents for G.O.A.T. — REJECTED
- **Source:** Graph engineering `GRAPH_ENGINEERING.md` §5. Extract `D3`.
- **What it does.** Plain: let G.O.A.T. build new agents by itself.
  Technical: a meta-agent writing agents into G.O.A.T.'s editable surface.
- **Why rejected:** the editable surface is narrow by design, the evaluator
  is thin (226 graded picks), and the gates D8/D15/D16/D17 forbid it.
  Reopen only on stated evidence: a much larger graded archive, a leak-free
  frozen evaluator, and a specific structural gap.
- **When scheduled:** never (reopen only on the stated evidence).
- **Implementation details.** *Where it fits:* nowhere in G.O.A.T.
  *Must NOT break:* the narrow editable surface; the frozen evaluator.
- **Handoff notes.** Read first: `GRAPH_ENGINEERING.md` §5. G.O.A.T. work,
  not DefterCode.
- **Status:** **REJECTED** — for G.O.A.T. (reopen only on the stated
  evidence).

---

## §9 — Resolved / explicitly not deferred (recorded so nobody re-files them)

- **Seed frontmatter vs approval status (extract `A10`) — resolved.** The
  seed's frontmatter and its approval status disagreed; resolved by the seed
  approval on 3 Dec 2026 ~14:53 WAT (SEED.md and seed-manifest.json updated
  to APPROVED, committed `b6fea35`).
- **Bench fixture embedded git repo (extract `A11`) — resolved.** The bench
  fixture's embedded `.git` was removed during Phase 0 integration.
- **OpenCode install + free-Spark test (extract `C11`) — resolved, not a
  DefterCode dependency.** OpenCode v2.4.4 installed 3 Dec 2026 ~13:59 WAT
  (`~/workspace/tools/opencode/opencode`, 255 MB, `--version` → `opencode
  v2.4.4`); the free Spark model `muse-spark-1.3-contributor-free` **no
  longer exists** in the Zen catalog (108 models, 9 free, zero Muse free —
  re-verified live 3 Dec 2026 ~13:59 WAT). Paid Spark is $1.25 / 1M in,
  $4.25 / 1M out. The trivial test task hung silently on both attempts
  (300s, then 180s; zero output, file unchanged) — whether `opencode run`
  works at all on this VM with a currently-listed free model is still
  unproven. Log: `~/workspace/scratch/opencode-install-2026-12-03/
  INSTALL_LOG.md`. Optional, only if Peter asks: test `opencode run` with a
  currently-listed Zen free model (e.g. `mimo-v2.6-flash-free`).
- **Claude Code REA dissection (extract `C-1`…`C-10` source) — complete
  3 Dec 2026 ~18:59 WAT** (report `~/workspace/scratch/
  deftercode-claude-rea-2026-12-03/CLAUDE_REA.md`, 515 lines; staging
  1.7 GB). Official Anthropic sources only: CLI 2.1.335 native Linux 420 MB
  (SHA-256 `bddfd854…fbd848`), Desktop 18.19841.1 Linux `.deb` 195 MB → 668 MB
  Electron app. The remaining step (`rea analyze-javascript-application` on
  the extracted `.asar` bundles) has Peter's blanket go-ahead as of
  3 Dec 2026 ~19:56 WAT; a follow-up REA agent is running it — see
  DF-7.18. No prompt text was downloaded or reproduced; the leak research
  (`leak-research/LEAKS.md`, 8 candidates) found the Nov 2026 Pliny/CL4R1T4S
  extraction plausible but **unconfirmed** by Anthropic, and the only
  confirmed event is the Mar 2026 npm source-map packaging error (source
  code, not a prompt).
- **T3 REA track — in flight, not yet documented here.** Peter dispatched
  a T3 REA track 3 Dec 2026 ~19:39 WAT (download, REA/dissect
  https://t3.codes/, research + feature-import only, no live files touched,
  nothing run/installed, from-scratch + personalization rules apply;
  staging `~/workspace/scratch/deftercode-t3-rea-2026-12-03/`, deliverable
  `T3_REA.md`). T3's deferred items will be added to this document when
  `T3_REA.md` lands; nothing from T3 is documented here yet because the
  track has not reported. (T3 is covered by the same blanket REA approval,
  3 Dec 2026 ~19:56 WAT — see DF-7.18.)
- **Not deferred (Phase 1 — do not misfile as deferred):** tantivy 0.27.0
  BM25 as a *derived* index (SQLite is the source of truth; tantivy is
  rebuilt/incrementally synced from SQLite, never the only copy of
  anything); background-learning-pass storage (SQLite + skill files — Phase 1
  ships the storage the loop will write, not the loop itself); `defter seed
  verify` stub (Phase 0/1 — the full check is DF-7.06); MCP client
  (allowlist — Phase 1; MCP *server* is DF-5.06); the Phase 1 keeps from the
  OpenCode audit (encode-once fan-out event feed; durable inbox +
  one-step-one-LLM-call + write-ahead execution claim; policy permissions as
  data; model-conditional tool placement + output bounding — the last is
  DF-2.19's evidence-gated form, not a separate item); the frozen
  system-prompt-per-session invariant and the digest-always fork design
  (Phase 1 — the prompt-cache-parity *budget line* is rejected, DF-6.12,
  but the invariant itself is kept).

---

## §10 — Gaps the sources do not give (flagged, not invented)

The merger did not invent a design for any of these. Each gap names the item
it blocks and what must happen before the item can be scheduled.

1. **Hooks (DF-2.08):** no DefterCode design in the four research sources —
   the Claude Code REA §7 #5 detail lives outside them; re-read that track
   before designing.
2. **MCP server (DF-5.06) and ACP (DF-5.07):** no DefterCode design in the
   sources; both need a design + Peter's ask before scheduling.
3. **WhatsApp/Signal route (DF-5.01):** no stable Rust client; the
   official-API-vs-bridge choice is Peter's decision and is not specified.
4. **Undecided at build time (record the decision when it is made, do not
   guess now):** voice model sizes, the exact push-to-talk keybinding, the
   TTS "what gets spoken" choice, convergence thresholds (N), the
   semantic-drift similarity metric/threshold, the FTS5-failure measurement
   threshold, the Slack/Discord client crate choices, the prompt-measurement
   follow-through metric (DF-2.18), and the task-graph metric-6 threshold
   (DF-2.20).
5. **Crate versions not pinned in the sources** (pin with `cargo add` /
   crates.io at build time and record the pins; 0.x crates move fast):
   axum, teloxide, serenity/poise, Slack client, tokio-cron-scheduler,
   sqlite-vec / fastembed / model2vec-rs, cpal / whisper-rs / ort, Tauri
   2.12 beyond the Oct 2026 "current", iced 0.14 beyond the cited version.
   Pinned where the research gives them: Rust 1.100.1 stable, edition 2024;
   ratatui 0.30.2 + crossterm 0.29.0; tokio 1.x + async-openai 0.43.0;
   reqwest 0.12.x; rusqlite 0.43.0; tantivy 0.27.0.
6. **Cost figures are indicative only** (GEPA run ~$2–10, TBLite ~$20–50,
   Meta Model API Spark ~$1.25/1M input, Wonder ~$4/1M input) — verify at
   build time; prices change. Log tokens, never assume a price.
7. **Phase assignments flagged as inferences, not decisions:** prompt
   measurement (DF-2.18) — Phase 2 is inferred from the source, not
   decided. Treat it as proposed until Phase 2 planning confirms it.
8. **Attribution corrections (do not re-import these as facts):**
   convergence detection is NOT a Hermes feature (DF-6.13 — not found in
   code); the prompt-cache-parity 26% saving is NOT transferable
   (DF-6.12 — Anthropic-specific); the reference GEPA's shipped scorer is a
   keyword-overlap heuristic, not the reflective mechanism (DF-2.04 — do not
   ship it).


9. **Still-uncovered comparator surfaces (bloat + completeness audit §8, 3 Dec 2026).** The audit inventoried every *surface* (~4,900 items: commands, flags, tools, hooks, modules, files, channels, workers) and accounted for every *byte* (each size account closes to the binary size). It did NOT read every line of implementation code — that is infeasible on this VM and would recover *how* the code is written (which clean-room forbids copying), not *what features exist*. The table below names exactly what a deeper pass would still need. Do not claim coverage we do not have.
    - **Codex model-facing tool surface** (the tools the agent invokes mid-run, their descriptions/schemas) — not visible from `--help`; lives in the tool registry. Cover with: a live run (login + model call — out of scope) or a targeted decompile on a bigger, quiet box (CLI dispatch table only, never whole-binary).
    - **Codex full `config.toml` schema** — only keys visible via flags/`-c` examples covered. Cheap follow-up: `codex app-server --print-startup-config` (validates without starting).
    - **Codex app-server protocol methods** — `generate-json-schema` exists but was not run (it writes files). Cover with: run it in a scratch dir on a quiet box.
    - **Codex MCP/plugin runtime behaviour** — only the management CLI inventoried. Cover with: a live run with a test MCP server.
    - **OpenCode 650/655 JS sources never REA-analysed** (only the 5 largest, structure-only) — 300 s per-source timeout; full-bundle analysis infeasible on this VM. Cover with: bigger/quiet box, or targeted analysis of named modules only.
    - **OpenCode 636 bytecode files** — opaque to JS analysis by design. Cover with: Bun bytecode tooling (carve + disassemble) — new tooling, not a re-run.
    - **OpenCode 2,674 inner web JS files** — inventoried by name/size only. Cover with: same as the JS sources above.
    - **OpenCode JS own-code vs dependency split** — minified bundle, no module map, no source maps. Likely never measurable from the shipped binary; needs the source tree or source maps (not in the artefact).
    - **Claude CLI `.bun` payload internal split** — payload not carved; REA cannot admit the 420 MB binary. Cover with: carve the Bun payload on a bigger box.
    - **Claude full tool list beyond the 13 verified names** (public reports mention ~40), full slash-command list, 56 IPC channel names/payloads, 363 endpoint hosts, skill/MCP contents — only 18 of 1,250 app + 7,140 ion sources analysed; names/sizes only elsewhere. Cover with: targeted small-file analysis (proven feasible: 4/4 tiny files in <4 min) + a live run for runtime behaviour.
    - **Claude Desktop runtime behaviour** (incl. N14 pairing flow, inferred from names) — Desktop unpacked, never installed or run. Cover with: a live run on a machine where installing it is approved.
    - **T3** — covered by its own track (complete 3 Dec ~21:01 WAT; 28 features approved 21:07 WAT) — outside this audit's three comparators. **Muse** — no downloadable artefact exists; not applicable.
    - **Number corrections from the same audit (§6.4):** OpenCode's shipped CLI has **18 distinct top-level subcommands (19 names)**, not 22 as the REA follow-up originally reported (corrected in `REA_FOLLOWUP.md` §2.1, 3 Dec 2026). The OpenCode extension census double-counted `opencode.bytecode` (61,952 B); the corrected extracted total is still **148,751,544 B / 1,373 files** (correction carried in the audit report itself, §3.1/§6.4).
10. **Unverified candidate (Codex N25, bloat audit §7.4):** in-product feedback submission + external-agent migration — binary module names only, no CLI surface. Do NOT build on this signal alone. The migration half maps to D12 (import configuration from another coding agent) and needs no new item. The feedback half (send feedback from inside the tool) has no DefterCode equivalent: it needs its own probe (a live run, which the audit did not do) and its own decision from Peter before any entry is drafted. Extract `BA-X-N25`.

---

## Appendix — source map & counts

| Section | Entries | Status mix |
|---|---|---|
| §1 Moved to Phase 1 | 4 (DF-1.01–1.04) | moved |
| §2 Phase 2 | 118 (DF-2.01–2.118) | deferred 115, proposed 3 (DF-2.15, DF-2.16, DF-2.18) |
| §3 Phase 3 | 59 (DF-3.01–3.59) | deferred 58, rejected-for-v1/Phase 2 + gated experiment 1 (DF-3.07) |
| §4 Phase 2/3 boundary | 1 (DF-4.01) | deferred |
| §5 Unscheduled / proposed | 11 (DF-5.01–5.11) | proposed 11 |
| §6 Rejected | 46 (DF-6.01–6.46) | rejected 46 |
| §7 Phase 1 follow-ups, limits & benchmarks | 74 (DF-7.01–7.74) | deferred 17, resolved 1 (DF-7.18 — follow-up complete 3 Dec 2026), proposed 56 (incl. DF-7.21–7.25 — bloat-audit candidates, triage-pending, not approved scope; DF-7.26–7.40 — REA-follow-up candidates, triage-pending, not approved scope; DF-7.41–7.74 — updates-audit candidates, triage-pending, not approved scope) |
| §8 G.O.A.T. (not DefterCode) | 3 (DF-8.01–8.03) | deferred 2, rejected 1 |
| **Total** | **316** | |

Extract-ID cross-reference: `D-01`…`D-39` (plan/research) → DF-2.01–2.13,
DF-3.01–3.05, DF-4.01, DF-5.01–5.06, DF-6.01–6.13 (D-35/D-36 → DF-5.06/
DF-5.07); `C-1`…`C-10` (Claude REA) → DF-1.01, DF-1.02, DF-2.08, DF-2.14–
2.17, DF-3.06, DF-5.08, DF-5.09 (C-5 desktop → DF-3.04; C-10 voice →
DF-3.01–3.03); `P-1`…`P-4` (prompt compare) → DF-5.10, DF-2.19, DF-7.09,
DF-2.18; `G-1`…`G-3` (graph) → DF-2.20, DF-2.21, DF-3.07, plus DF-2.22
(Piece 1, added by the merger); `A1`…`A12` (limits) → DF-7.01–7.08, §9
(A10/A11 resolved), DF-7.07 (A8); `B1`…`B5` (Codex helper) → DF-7.10–7.14;
`C1`…`C11` (benchmarks/REA) → DF-7.15–7.18, §9 (C11 resolved); G.O.A.T.
`D1`…`D3` → DF-8.01–8.03; `T3-01`…`T3-28` (T3 ranks) → DF-1.03, DF-1.04,
DF-2.23–2.35, DF-2.36–2.37 (split halves of T3-28/T3-02), DF-3.08–3.19,
DF-5.11; `T3-R1`…`T3-R7` (T3 rejections) → DF-6.14–6.20; `BA-X-N1`… (Codex) → DF-7.21–7.23, DF-2.38–2.50, DF-3.20–3.21, DF-6.21–6.23 (plus `BA-X-N13` → DF-6.01 note, `BA-X-N25` → §10 item 10); `BA-O-N1`… (OpenCode) → DF-2.51–2.63, DF-3.22–3.27, DF-6.24–6.26 (plus `BA-O-23` → DF-2.13 note); `BA-C-N1`… (Claude) → DF-7.24–7.25, DF-2.64–2.70, DF-3.28–3.37, DF-6.27–6.30; `RF-C1`…`RF-C25` (REA follow-up §6.1) → DF-7.26–7.40 (15 entries; C2/C3/C7/C8/C12/C16 already built, C11/C15/C19/C22 covered by existing entries); `RF-D1`…`RF-D22` (§6.2) → DF-2.71–2.90 (20 entries; D9/D16 covered); `RF-E1`…`RF-E14` (§6.3) → DF-3.38–3.51 (14 entries); `RF-R-04/R-10/R-11/R-12/R-17` (§6.5) → DF-6.31–6.35 (5 entries; the other 14 rejections covered, R-03 overridden by Peter's Q7, R-20 a non-item); `UP-P1-01`…`UP-P1-34` (updates audit §3) → DF-7.41–7.74 (34 entries, §7E); `UP-P2-*` (audit §4, 28 bundles) → DF-2.91–2.118; `UP-P3-*` (audit §5, 8 themes) → DF-3.52–3.59; `UP-R-04/R-06/R-07/R-11/R-13/R-14/R-15/R-16/R-21/R-24/R-25` (audit §6) → DF-6.36–6.46 (11 entries; R-18 covered by DF-7.23, R-19 covered by DF-6.35, R-23 filed as a conflict note on DF-3.28, R-01 overridden by Peter's Q7, the other 10 covered).

**Maintenance rule.** When an item lands, move its entry to the phase's
own record (PHASE1.md / PHASE2.md / PHASE3.md) and leave a one-line pointer
here ("landed in Phase N, see …"). When Peter decides an unscheduled item,
update its "When scheduled" line in the same commit as the decision. Never
delete a rejected entry — a rejection is a decision, and the reason is the
record.
