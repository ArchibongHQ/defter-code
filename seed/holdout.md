# Held-out set definition (seed v1, NOT APPROVED)

> **Status: DRAFT for review. NOT APPROVED until Peter says so explicitly (plan decision 3).**

## What is holdout in v1
- Exactly **1 holdout example per skill** (10 total), named `*-03` in each `evals/<skill>.json` file, with `"split": "holdout"`.
- Train examples (`*-01`) are for learning; val examples (`*-02`) are for tuning; holdout examples are for the keep/archive decision only. Holdout examples are never used to write or tune a skill, and never shown to the learning pass as training material.

## Freezing and versioning
- The holdout set is locked at seed version 1.0.0. Its contents are the 10 `holdout` examples in `evals/*.json` as listed in `seed-manifest.json`.
- Any change to a holdout example — wording, expected outcome, or check — creates a **new seed version** (e.g. 1.1.0), is recorded in the manifest with who made it and why, and requires Peter's explicit approval before the new version is used for scoring.
- Each scoring run records the seed version and the evaluator version that scored it, so a score is always traceable to the exact locked set that produced it.
- Holdout files are read-only in normal use. The learning pass and the curator never write to them.

## How the set grows (Phase 2)
- The set grows only from mined failures: a failure narrative (task / what went wrong / root cause / category, with the source session id) becomes a **candidate** benchmark prompt.
- A candidate enters the evaluator **only as a versioned evaluator bump by human decision**. It is never auto-adopted. Auto-adopting a mined benchmark would let the loop redefine what counts as good.
- New examples follow the same rule as v1: checkable by a command or test, or labelled `checkable: false` and excluded from holdout.
- The full target is 5–10 holdout examples per skill (within 15–30 total per skill). Seed v1's 1-per-skill is the starting point, not the target.

## What the holdout set is not
- It is not a training set, not a tuning set, and not a place to add examples to make a score look better.
- A skill that scores well on train/val but regresses on holdout is regressing. The holdout result governs.
