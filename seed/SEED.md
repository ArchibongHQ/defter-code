# Seed artefact v1 — Guard 1 (NOT APPROVED)

> **Status: DRAFT for review. NOT APPROVED until Peter says so explicitly.**
> **This seed is NOT approved. The learning loop must not optimise toward it, and no skill in it is trusted for live use, until Peter approves it (plan decision 3). Every cover page in this seed carries this notice.**

## What this seed is
The versioned, human-approved artefact the loop optimises toward — so it must be right before the loop runs. It contains: the initial bundled skill set (10 skills), the initial eval dataset (3 examples per skill), the rubric, the held-out set definition, and the baseline program. Version **1.0.0**. Date: **3 December 2026**.

## Contents
| File | What it is |
|---|---|
| `skills/<name>/AGENT.md` (10 files) | Starter skills, each ≤15 KB, frontmatter `name`, `description` (≤60 chars), `version: 1.0.0`, `origin: user`, `status: trusted`, provenance record. |
| `evals/<skill>.json` + `evals/README.md` | 30 worked examples (3 per skill: 1 train / 1 val / 1 holdout), every one checkable by a deterministic command or test. |
| `rubric.md` | How a skill is scored: deterministic checks first, pass/fail, per-skill reporting, any-category regression means revert. |
| `holdout.md` | Which examples are holdout (1 per skill, `*-03`), how they are locked and versioned, and the rule that a mined benchmark enters only as a human-approved evaluator bump. |
| `baseline.md` | What "baseline" means: empty-skill behaviour vs seeded behaviour on the same examples, measured the same way. |
| `USER.md` / `MEMORY.md` | Draft capped-memory projections (USER ≤1,375 chars, MEMORY ≤2,200 chars) for Peter to correct. |
| `seed-manifest.json` | Machine-readable provenance record for every piece. |

## Skills (10)
1. `rust-project-layout` — Rust project layout and workspace shape
2. `test-first-change` — Write the failing test before the change
3. `code-review` — Review a change for correctness and risk
4. `debugging` — Find the cause of a failure, then fix it
5. `git-workflow` — Keep version-control history clean and safe
6. `safe-file-editing` — Edit files safely with reviewable diffs
7. `shell-use` — Run shell commands safely and reproducibly
8. `documentation` — Write docs that stay true and useful
9. `build-and-dependency-checks` — Keep builds green and dependencies safe
10. `code-search-and-reading` — Find and read code before changing it

## Provenance — who wrote what, checked against what
- **Author of every piece:** the Phase 0 seed agent (slice 0.4), 3 December 2026. No other author.
- **How the skill text was written:** in the agent's own words, from the plan's descriptions of what DefterCode must do (plan §2 architecture/tools, §3 loop and caps, §5 Phase 0 slice 0.4). **No skill text, prompt, or example was copied from any other project.** No upstream names, strings, or endpoints appear anywhere in this seed.
- **Ground truth checked against:** the plan document (`DEFTERCODE_PLAN.md`) only. For the skill bodies and eval examples, the honest statement is: **checked against the plan's descriptions; no external ground truth was available or used.** For USER.md / MEMORY.md, checked against the facts recorded in the plan only (Peter, DefterCode, Rust, this machine's shape as recorded in the plan). Nothing here was verified against a live system, a live repo, or a run of any model — no baseline runs have been made (see `baseline.md`).
- **What is deliberately incomplete:** evals are 3 per skill, not the full 15–30 per skill (10 train / 5 val / 5–10 holdout) — growing them is a Phase 2 completion item. No baseline numbers exist yet. The `defter seed verify` command is a stub spec only (below), not an implementation.

## `defter seed verify` — stub spec (NOT implemented)
This command does not exist yet. In Phase 2 it will:
1. Read `seed-manifest.json` and confirm every listed file exists, matches its recorded size and checksum, and carries the recorded version.
2. Check every skill file: frontmatter present and complete (`name`, `description` ≤60 chars, `version`, `origin`, `status`), file size ≤15 KB, no forbidden strings, no secret-shaped content.
3. Check every eval file: each example has `task`, `expected_outcome`, and `deterministic_check`; splits are exactly train/val/holdout as recorded; every holdout example is `checkable: true`; counts match the manifest (3 per skill in v1).
4. Check the capped-memory files: USER.md ≤1,375 chars, MEMORY.md ≤2,200 chars.
5. Check the manifest itself: version, author, date, and ground-truth statements present; every file accounted for.
6. Report pass/fail per check and an overall verdict. On any failure, or on any result that looks too good or plateaus, it reports "seed re-verification required" and the loop must not proceed on that seed until a human has reviewed it.
7. It will NOT run the evals, score a skill, or change any file. Verification is a read-only check against ground truth; re-verification against ground truth is a human step the command can prompt, not replace.

## Approval needed (plan decision 3)
Peter's explicit approval of this seed — the skill set, eval dataset, rubric, held-out set, and baseline program — before the loop runs. See the exact approval statement in the delivery report.
