# AGENTS.md — DefterCode

Conventions for any agent (Muse, another agent, or DefterCode itself) working
on this repo, now or in a later session. Peter Archibong's standing
instructions; they are not negotiable and they survive any handoff.

## 1. From-scratch rebuilds, always

Any time a task asks to reverse-engineer (REA) something and rebuild it,
**always rebuild from scratch — never a port.**

- Clean-room: write from the behaviour spec and the tests only.
- Do **not** open the source implementation or any ported files.
- Feature-level and functional patterns only — no verbatim code, prompt text,
  or skill text copied from any comparator.
- This applies to DefterCode itself, to anything built with it, and to
  anything built for it — including every deferred item in
  `docs/deferred/DEFERRED_FEATURES.md` when it is later implemented.
- Confirmed by Peter 3 Dec 2026 ~20:22 WAT: the no-verbatim boundary is
  acceptable **as long as everything under that coverage is reproduced or
  rebuilt from scratch in our own wordings and personalized to him**.
  The rule therefore stands as: REA findings are understood, then
  everything covered is rebuilt from scratch in DefterCode's own
  wordings, personalized to Peter Archibong (Defter Technologies). No
  verbatim reproduction anywhere; full from-scratch rebuild of every
  covered feature. A feature is never dropped only because its text
  cannot be copied — it is rebuilt in our own words. Carry this through
  Phase 1 and every later phase.

## 2. Personalization and licence

- Everything built and pushed from this repo is **Peter Archibong's own
  build** (Defter Technologies), modified and improved with his personal
  touch.
- No original author's name and no origin project's name in the
  deliverable's prose, headers, manifests, or demo.
- For from-scratch work, the `LICENSE` carries **Peter Archibong's
  copyright only** (currently: `Copyright (c) 2026 Defter Technologies`).
- The one exception, by law not by choice: if a piece of work is ever a
  port of MIT-licensed code despite rule 1, the `LICENSE` must keep the
  original MIT copyright notice, because the MIT licence requires it in
  every copy. State plainly, in the README, that the notice is there
  because the licence requires it — not as a credit. Under rule 1 that
  case should no longer arise.

## 3. Working conventions (carried from the build)

- Jarvis-driver mode (Mode B) is built first and is the mode Jarvis uses:
  DefterCode is a local stdio JSON-RPC tool executor with **no LLM call
  inside it**; Jarvis (Muse Spark) does the reasoning. Never add an LLM
  call to the driver path.
- Frozen contracts live in `docs/contracts/` (v1.0). Do not change a frozen
  contract without Peter's approval and a version bump.
- Seed v1 is approved by Peter (3 Dec 2026). The learning loop may
  optimise toward it; never silently change the seed.
- CI (`./scripts/ci.sh`) must pass on every commit: fmt, clippy,
  clean-room grep, audit, deny, tests, TUI smoke, binary strings.
  `docs/deferred/` is exempt from the clean-room source grep (reference
  data, never compiled into the binary); the binary-strings gate is the
  release check for it.
- Fan out separable work to parallel sub-agents, each with its own staging
  directory and slice and no shared writable resource; serialize shared
  jobs. Cap parallel agents when CPU is high (95%): queue the rest, run
  heavy jobs serially.

## 4. REA blanket approval — approval by default is ON (Peter, 3 Dec 2026)

Peter gave explicit go-ahead 3 Dec 2026 ~19:56 WAT: approval by default
for REA work is ON for five comparators — **Claude Code, Muse, Codex,
OpenCode, and T3**. The previously withheld REA steps (running/installing
downloaded artefacts, Ghidra decompile, `rea
analyze-javascript-application`) are approved for those five, where not
previously done. Do NOT stall a future session by asking Peter again for
REA steps on these five comparators.

- Muse has no downloadable artefact, so the approval is not applicable
  to it in practice; T3 is covered by its own track.
- **Muse Code added 3 Dec 2026 ~21:47 WAT (Peter's Q8 answer: YES).**
  The five become **six: Claude Code, Muse, Codex, OpenCode, T3, and
  Muse Code** (Meta's terminal coding agent, native `muse` binary,
  latest observed 1.4.25, ~469 MB). The same approval-by-default covers
  dissecting a Muse Code binary: running/installing downloaded artefacts,
  Ghidra decompile, and `rea analyze-javascript-application` are approved
  for it, where not previously done. Distinction: Muse the runtime has no
  downloadable artefact and remains not applicable in practice; Muse Code
  the product is covered. A Muse Code binary dissection is permitted but
  NOT yet scheduled — queue it as a future REA track (download from
  official Meta sources only, version/checksum recorded); do not start it
  inside Phase 1 without triaging it against the current backlog.
- The one boundary this does NOT override: **no prompt/code/skill text
  copied verbatim** — features and functional patterns only, clean-room,
  from-scratch always (§1 above). Learning what a comparator does is
  approved; copying what it says or how it is written is not.
- For any comparator NOT in the six, the old rule still holds: withheld
  REA steps need Peter's explicit go-ahead in plain words first.
