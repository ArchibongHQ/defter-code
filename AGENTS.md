# AGENTS.md — DefterCode (DRAFT for agent landing)

Conventions for any agent working on this repo, now or in a later
session. A coding agent (Muse Spark) is the driver; DefterCode itself is a
local stdio JSON-RPC tool executor with **no LLM call inside it**.
Peter Archibong's standing instructions below are not negotiable and
they survive any handoff. Global agent rules (fan-out, Gstack,
Codex, GBrain) live in `~/AGENTS.md` — see §6.

## 1. From-scratch rebuilds, always

Any time a task asks to reverse-engineer (REA) something and rebuild
it, **always rebuild from scratch — never a port.**

- Clean-room: write from the behaviour spec and the tests only.
- Do **not** open the source implementation or any ported files.
- Feature-level and functional patterns only — no verbatim code, prompt
  text, or skill text copied from any comparator.
- This applies to DefterCode itself, to anything built with it, and to
  anything built for it — including every deferred item in
  `docs/deferred/DEFERRED_FEATURES.md` when it is later implemented.
- Confirmed by Peter 3 Dec 2026 ~20:22 WAT: the no-verbatim boundary
  is acceptable **as long as everything under that coverage is
  reproduced or rebuilt from scratch in our own wordings and
  personalized to him**. The rule therefore stands as: REA findings
  are understood, then everything covered is rebuilt from scratch in
  DefterCode's own wordings, personalized to Peter Archibong. No
  verbatim reproduction anywhere; full from-scratch rebuild of every
  covered feature. A feature is never dropped only because its text
  cannot be copied — it is rebuilt in our own words. Carry this
  through Phase 1 and every later phase.

## 2. Personalization and licence

- Everything built and pushed from this repo is **Peter Archibong's
  own build**, modified and improved with his personal touch.
- No original author's name and no origin project's name in the
  deliverable's prose, headers, manifests, or demo.
- For from-scratch work, the `LICENSE` carries **Peter Archibong's
  copyright only** (currently: `Copyright (c) 2026 Peter Archibong`).
- The one exception, by law not by choice: if a piece of work is ever
  a port of MIT-licensed code despite §1, the `LICENSE` must keep the
  original MIT copyright notice, because the MIT licence requires it
  in every copy. State plainly, in the README, that the notice is
  there because the licence requires it — not as a credit. Under §1
  that case should no longer arise.

## 3. REA blanket approval — approval by default is ON (Peter, 3 Dec 2026)

Peter gave explicit go-ahead 3 Dec 2026 ~19:56 WAT: approval by
default for REA work is ON for six comparators — **Claude Code,
Muse, Codex, OpenCode, T3, and Muse Code** (Muse Code added 3 Dec
2026 ~21:47 WAT, Peter's Q8 answer: YES). The previously withheld
REA steps (running/installing downloaded artefacts, Ghidra decompile,
`rea analyze-javascript-application`) are approved for those six,
where not previously done. Do NOT stall a future session by asking
Peter again for REA steps on these six comparators.

- Muse the runtime has no downloadable artefact, so the approval is
  not applicable to it in practice; Muse Code the product (Meta's
  terminal coding agent, native `muse` binary, latest observed 1.4.25,
  ~469 MB) is covered. T3 is covered by its own track.
- A Muse Code binary dissection is permitted but NOT yet scheduled —
  queue it as a future REA track (download from official Meta sources
  only, version/checksum recorded); do not start it inside Phase 1
  without triaging it against the current backlog.
- The one boundary this does NOT override: **no prompt/code/skill
  text copied verbatim** — features and functional patterns only,
  clean-room, from-scratch always (§1 above). Learning what a
  comparator does is approved; copying what it says or how it is
  written is not.
- For any comparator NOT in the six, the old rule still holds:
  withheld REA steps need Peter's explicit go-ahead in plain words
  first.

## 4. Repo layout (verified 4 Dec 2026)

Rust workspace, edition 2024, version 0.1.0. Rust **1.100.1** pinned
in `rust-toolchain.toml` (musl targets `x86_64-unknown-linux-musl` +
`aarch64-unknown-linux-musl`, components rustfmt + clippy). Ensure
`~/.cargo/bin` is on `PATH`. `Cargo.lock` is committed; `/target/`
is ignored.

| Path | What it is |
|---|---|
| `crates/defter-core` | UI-free library: driver, llm, memory, safety, skills, store, tools |
| `crates/defter-tui` | Thin binary: full-screen ratatui TUI |
| `crates/defter-driver` | Thin binary: agent-driver stdio JSON-RPC executor |
| `crates/defter-cli` | Thin binary `defter`: `--help` / `--version`, wires the others |
| `docs/contracts/` | Frozen contracts v1.0 (index `CONTRACTS.md`, `01`–`05`, `schemas/`, `migrations/`, `examples/`) |
| `docs/phase0/` | Phase 0 approvals, integration, scope lock, toolchain, workspace docs |
| `docs/phase1/` | Phase 1 prompt (`PROMPT.md`) |
| `docs/deferred/` | `DEFERRED_FEATURES.md`, `DO_NOT_REPEAT.md` (mistakes table + lessons) |
| `seed/` | Approved seed v1 (`SEED.md`, `MEMORY.md`, `USER.md`, `baseline.md`, `evals/`) |
| `skills/` | Repo skill set — untracked in git as of 4 Dec 2026, present on disk (live repo content, not scratch) |
| `bench/` | Benchmark harness config, fixtures, tasks, measurement — comparison-target data, never compiled into the Rust binary |
| `scripts/` | `ci.sh`, `driver-smoke-test.py` |

The old root-level `deftercode-*.md` contract/phase files are gone —
moved into `docs/contracts/`, `docs/phase0/`, and `docs/deferred/`.
Do not cite the old root paths.

## 5. Working conventions

- **Look for existing tools first.** Before building anything new,
  check `crates/`, `skills/`, `docs/contracts/`, and the skill
  library for something that already does the job. Only create new
  code when nothing exists for that task. Deterministic work (build,
  test, grep gates) runs through scripts and cargo, not by hand —
  the agent reasons and orchestrates; the tools execute.
- **Agent-driver mode is the mode a coding agent uses:** DefterCode is a
  local stdio JSON-RPC tool executor; a coding agent (Muse Spark) does the
  reasoning. Never add an LLM call to the driver path.
- **Frozen contracts** live in `docs/contracts/` (v1.0, frozen
  3 Dec 2026). Do not change a frozen contract without Peter's
  approval and a version bump.
- **Seed v1 is approved by Peter** (3 Dec 2026 ~14:53 WAT,
  `seed/SEED.md`). The learning loop may optimise toward it; never
  silently change the seed.
- **Surgical edits only.** Modify only what was asked. No drive-by
  refactoring of adjacent working code. Shortest, cleanest code that
  solves the immediate problem; no speculative future-proofing.
- **Clean-room grep is a release gate, not a suggestion.** Never
  write a comparator project's name into Rust source. `bench/` and
  `docs/deferred/` are exempt from the source grep (comparison-target
  configuration / reference prose, never compiled in) and `AGENTS.md`
  itself is exempt — but the binary-strings gate in CI still applies
  to everything that ships.
- **Verification is mandatory.** `./scripts/ci.sh` must pass on
  every commit: `cargo fmt --check`, `cargo clippy --workspace
  --all-targets -- -D warnings`, clean-room source grep,
  `cargo audit --no-yanked`, `cargo deny check`, tests
  (`cargo-nextest` if installed, else `cargo test --workspace`),
  TUI smoke test, release build + binary-strings scan. There is no
  remote CI yet — this script IS the CI. If a step fails, fix it and
  re-run; never land a red CI. Record recurring failures in
  `docs/deferred/DO_NOT_REPEAT.md`.

### Commands (verified against README.md and scripts/ci.sh)

```sh
export PATH="$HOME/.cargo/bin:$PATH"
cargo build
cargo build --release
cargo build --release --target x86_64-unknown-linux-musl
cargo run -q -p defter-cli -- --help
cargo run -q -p defter-cli -- --version
cargo run -q -p defter-tui -- --smoke-test   # one frame, no TTY, exit 0
cargo run -q -p defter-driver -- --protocol-version
./scripts/ci.sh   # the full gate; run from the repo root
```

Aarch64 musl (`aarch64-unknown-linux-musl`) is installed but NOT
smoke-tested — build it only if it compiles cleanly, otherwise
record as untested.

## Loops

Every coding task runs as a named loop from the shared catalogue,
`~/workspace/templates/loops-catalogue.md` — goal, check command, max
iterations, exit condition. Doctrine: act, run the check, read the
output, repeat until the exit condition passes or the max is reached;
never weaken the check to pass it; if it does not converge, stop and
report the failing output. Global ceiling: 20 iterations.

Loops that apply, with this project's translated checks:

- Test Until Green — `cargo test --workspace` (`cargo-nextest` if installed), exit 0, max 10
- Build Until Green — `cargo build`, exit 0, max 10
- Lint and Typecheck Fix — `cargo clippy --workspace --all-targets -- -D warnings` + `cargo check`, both clean, max 8
- Format Until Clean — `cargo fmt --check`, no diff, max 5
- Independent Verifier Pass — `./scripts/ci.sh`, exit 0, max 8
- PR Self-Review — `git diff main...HEAD`, 3 clean passes, max 3
- Ship PR Until Green / Fix CI Until Green / CI Failure Watcher — GitHub MCP (not `gh` CLI), max 10 / 8 / 12
- Pre-Commit Guard — `./scripts/ci.sh` before each commit
- Post-Edit Test Guard — `cargo test -p <edited crate>` before continuing
- Post-Merge Regression Guard — `./scripts/ci.sh` after every merge/rebase
- Docs Sync After Edits — `git diff main...HEAD --name-only`, max 3
- Changelog Sync After Ship — `git log -5 --oneline`, max 3
- Guardrails Learning Loop — `cargo test --workspace && cargo clippy --workspace --all-targets -- -D warnings`, max 12
- Spec-First Ship — frozen contracts in `docs/contracts/` + phase docs have no unchecked requirements, max 15
- Investigation Script Loop — scratch repro script in Rust, max 8
- Reflexion Debug Loop — `cargo test <failing-test>`, max 8
- Flaky Test Triage — rerun the failing crate suite, classify flaky vs real, max 5
- De-Sloppify Pass — clippy + test, max 4
- Autoloop TDD — `cargo test --workspace`, max 12
- Merge Conflict Resolver — rebase + `cargo test --workspace`, max 8
- npm Audit Fix Loop — `cargo audit --no-yanked` + `cargo deny check`, then tests, max 10
- Dependency Upgrade One-by-One — `cargo update -p <one dep>` + test + build, max 15
- Dependency Audit Weekly / Security Audit Weekly — weekly `cargo audit` summary (global loops audit)

Skipped here (no equivalent — never faked): Knip Until Clean (no Rust
equivalent installed), Coverage Until Threshold (`cargo llvm-cov` not
configured), Migration Until Applied, E2E / Visual / A11y / API
Contract / OpenAPI / Bundle Size / Staging Smoke loops, Ralph Story
Executor (no `.ralph/prd.json` in this repo). The Hermes-style
self-improving loop inside DefterCode is untouched.

Trigger forms: manual loops start in the task brief; event loops run at
commit/merge time (Pre-Commit, Post-Edit, Post-Merge guards); interval
loops run as watchers on the task that owns the PR or CI run.

## 6. What lives in the global file instead

Fan-out and subagent ownership, the CPU cap on parallel agents,
Gstack invocation, Codex as second opinion, and GBrain brain-first
search are global agent rules in `~/AGENTS.md` — follow them here
too, do not restate them here. Phase scope and approvals live in
`docs/phase0/SCOPE_LOCK.md` and `docs/phase0/APPROVALS.md`.
