# Eval sets — evaluator v1.0.0

Versioned with the frozen evaluator (DF-2.02). These are the benchmark
sets the evaluator scores variants against. One JSON file per skill
(10 skills, 3 examples each: 1 train / 1 val / 1 holdout — the seed v1
shape, copied verbatim from `seed/evals/`).

## What `check: null` means

Every example in v1.0.0 has `"check": null`: its `deterministic_check`
is prose (a multi-step human/agent verification, as in seed v1) with no
machine-executable form yet. Its outcome must be supplied by a harness
run; until then it is recorded as `NotRun` and never counted as a pass.
No fake results are recorded anywhere in this set.

A machine-executable check arrives only as a new evaluator version
(e.g. `evals/1.1.0/`), by human decision — never auto-adopted, never
written by the loop itself.

## Rules (from `seed/holdout.md` + `seed/rubric.md`)

- Train examples are for learning only, never used to claim an
  improvement. Val tunes. Holdout decides a keep.
- A keep requires: no category regression, holdout not regressed, full
  test suite green, no partial context — and a measurable improvement.
- Results are per-skill counts, never a single blended percentage.
- The evaluator version + pin are recorded in the experiment log for
  every run scored. Change anything here and the pin changes: that is a
  new evaluator version, a human-approved bump.
