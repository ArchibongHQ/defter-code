# Eval dataset — seed v1 (NOT APPROVED)

> **Status: DRAFT for review. NOT APPROVED until Peter says so explicitly (plan decision 3).**

## Shape
- One JSON file per skill in this folder: `evals/<skill>.json`.
- Each file holds exactly 3 worked examples for seed v1: 1 train, 1 val, 1 holdout (30 examples total across 10 skills).
- Every example has: `id`, `split`, `task`, `expected_outcome`, `deterministic_check`, `checkable`.
- Every seed-v1 example is marked `checkable: true` and has a deterministic check (a command, a test run, a diff count, or a search result). No example in v1 claims a pass/fail result that was not produced by running its check — no fake results are recorded anywhere in this seed.
- Any future example that cannot be checked by a command or test must be labelled `checkable: false` and excluded from the holdout set (see `holdout.md`).

## What is deliberately incomplete
The full target in the plan is **15–30 examples per skill (10 train / 5 val / 5–10 holdout)**. Seed v1 has **3 per skill**. Growing each skill to the full target is a **Phase 2 completion item**, fed only by mined failures with provenance (source session id) and human approval (see `holdout.md`). Do not treat 3-per-skill as the finished dataset, and do not score the loop on v1 as if it were the full set.

## How to run an example
Follow its `deterministic_check` literally, on a scratch copy of a repo, and record the observed exit code / output alongside the example id. The check, not a judgement call, decides pass/fail (see `rubric.md`).
