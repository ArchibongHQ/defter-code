# Baseline program (seed v1, NOT APPROVED)

> **Status: DRAFT for review. NOT APPROVED until Peter says so explicitly (plan decision 3).**

## What "baseline" means for v1
Two behaviours are measured on the same examples, under the same conditions, and compared:
1. **Empty-skill behaviour** — the agent attempts each eval example with no skill loaded (no skill text in the prompt beyond the skill index names, if any). This is the "without the skill" result.
2. **Seeded behaviour** — the agent attempts the same example with the relevant seed skill loaded in full. This is the "with the skill" result.

A skill earns its place only if seeded behaviour is **not worse** than empty-skill behaviour on that skill's holdout example, measured by the rubric in `rubric.md`. "Not worse" is the v1 bar; a higher bar (a required margin of improvement) is a Phase 2 decision, not assumed here.

## How it is measured
- Same example, same starting state (fresh scratch copy of the same repo or directory), same model and provider settings, same timeouts, same deterministic check.
- Run each condition once per example for v1 (the seed is small; repeated runs and medians are a Phase 2 measurement decision).
- Record for every run: example id, seed version (1.0.0), evaluator version, condition (empty-skill / seeded), the deterministic check's observed result (exit codes, counts, outputs), and pass/fail. Record the mechanism if anything other than the skill changed between runs.
- No result is recorded without running the check. A claimed result with no observed check output is not a result.

## What the baseline is not yet
- There are **no baseline numbers in v1**. No runs have been made, no model has attempted these examples, and no pass/fail has been recorded. The program above is the definition of how the numbers will be produced, in Phase 2, once the seed is approved and the evaluator exists.
- The baseline does not compare different models, different harnesses, or different prompts. It compares the same agent with and without the seed skill, on the same task.
- If a seeded run scores worse than the empty-skill run on holdout, the skill is a candidate for archiving on that evidence — the loop grades what it captures, and a skill that measures worse than not having it does not stay.
