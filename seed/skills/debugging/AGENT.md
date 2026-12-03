---
name: debugging
description: Find the cause of a failure, then fix it
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# debugging

## Purpose
Turn a failing symptom into a located cause, fix the cause (not the symptom), and prove the fix.

## When to use
A test fails, a command exits non-zero, output is wrong, or behaviour differs from what was expected.

## Procedure
1. Reproduce the failure first, in the smallest form possible, and write down the exact command, input, and output.
2. Narrow the scope: change one thing at a time and re-run. Bisect the input, the recent changes, or the code path until the failure moves with one variable.
3. Form one hypothesis at a time and test it. A hypothesis that cannot be tested is a guess, not a diagnosis.
4. Read the error message and the relevant code before changing anything. Check the most recent change to the failing area first.
5. Fix the cause at the place where the wrong value or wrong decision originates, not where it is finally observed.
6. Add or extend a test that reproduces the original failure, confirm it fails without the fix and passes with it, then run the neighbouring tests.

## Rules
- Do not fix by trial and error across many files at once; that hides the cause.
- Do not silence an error, swallow a failure, or add a retry to mask a bug.
- Do not change two things between runs and claim to know which one mattered.
- If the cause is outside this codebase, record the external fact plainly and fix the handling on this side.

## Check before finishing
- The original reproduction now passes.
- The cause is stated in one sentence and matches the fix.
- A regression test exists for the failure.
