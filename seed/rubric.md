# Rubric — how a skill is scored (seed v1, NOT APPROVED)

> **Status: DRAFT for review. NOT APPROVED until Peter says so explicitly (plan decision 3).**

## Principle
Deterministic checks decide first. A human judgement call is never the gate; it is at most a note attached to a deterministic result.

## Pass / fail
- **Pass:** every step in the example's `deterministic_check` succeeds (exit code 0 where a command is run; the stated count, value, or output matches exactly; the diff contains only what the example allows).
- **Fail:** any step in the deterministic check fails, or the agent's output does not match the example's `expected_outcome` when the check is run.
- **Not scored:** an example labelled `checkable: false` (none in v1). Such examples are never counted in a score, never placed in holdout, and never used to keep or archive a skill.

## Scoring a skill
- Score a skill on its **val** examples for tuning decisions and on its **holdout** examples for a keep/archive decision. Train examples are for learning only and are never used to claim an improvement.
- Report per-skill results as counts, never as a single blended percentage: e.g. `test-first-change: val 1/1, holdout 1/1`. An aggregate across skills is reported alongside the per-skill table, never instead of it.
- A skill is kept only if its holdout result does not regress against the baseline for that skill (see `baseline.md`) **and** no other skill's holdout result regresses. If **any** category (skill) regresses, the change is reverted for that category — aggregate improvement does not rescue a regressing skill.

## What counts as evidence
- The mechanism of a change is recorded with the score (what changed: skill text, tool, data, or harness). A score that moved because the tool or harness changed is flagged, not auto-kept as a skill improvement.
- A keep whose mechanism cannot be explained, or a result that looks too good or plateaus, triggers a seed re-verification (see `SEED.md`), not a celebration.
- Partial context is a failure mode, not a detail: if a review or evaluation ran on truncated input, the run is flagged `partial_context: true` and its result cannot justify keeping a skill.

## Out of scope for this rubric
- Judging style, taste, or elegance where no deterministic check exists.
- Scoring a skill by the same model that proposed it (the judge is the locked deterministic evaluator; a model judge, if ever used, must be a different model and is advisory only, never the gate).
- Rewriting the harness's own instructions, objectives, or allow-list — those are proposed-only and land through human approval.
- Auto-adopting mined benchmarks: mined failures become candidate examples only, and enter the evaluator as a versioned, human-approved bump.
