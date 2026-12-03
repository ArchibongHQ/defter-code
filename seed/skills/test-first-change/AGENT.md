---
name: test-first-change
description: Write the failing test before the change
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# test-first-change

## Purpose
Make every behaviour change provable: a test that fails before the change and passes after it.

## When to use
Fixing a bug, adding a feature, or changing any behaviour a user or another part of the code can observe.

## Procedure
1. Read the surrounding code and state the expected behaviour in one sentence before writing anything.
2. Write the smallest test that shows the current behaviour is wrong or missing. Run it and confirm it fails for the right reason, not because of a typo in the test.
3. Make the smallest change that makes the test pass. Do not refactor in the same step.
4. Run the test again, then run the neighbouring tests. A passing new test with a newly failing old test is not progress.
5. Add an edge case only after the main case passes: empty input, boundary value, error path, and one realistic input.
6. If the fix needs a larger change, keep the failing test as the anchor and land the work in small, separately tested steps.

## Rules
- Never change a test to match a broken implementation; change the implementation, or record explicitly why the old expectation was wrong.
- Never claim a fix is verified without running the test.
- Keep tests independent: no test may depend on another test having run first, and no test may depend on the clock, the network, or a real external service unless that is the thing under test.
- Name tests after the behaviour they check, not after the function they call.

## Check before finishing
- The new test failed before the change and passes after it.
- The full related test group passes.
- No test was weakened to make the suite green.
