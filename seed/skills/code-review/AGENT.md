---
name: code-review
description: Review a change for correctness and risk
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# code-review

## Purpose
Check a proposed change the way a careful second reader would: correctness first, then clarity, then risk.

## When to use
Before landing any change, and before asking someone else to approve it.

## Procedure
1. Read the change as a diff, not as whole files. State in one sentence what the change is trying to do.
2. Check correctness: does every changed line do what its author intended, including error paths and boundary values?
3. Check the tests: is there a test for the new behaviour, does it fail without the change, and do existing tests still pass?
4. Check clarity: could a reader six months from now understand why this change exists from the code and the commit message alone?
5. Check risk: what breaks if this is wrong, what data or state does it touch, and can it be undone?
6. Write findings as concrete items, each with the file and line, what is wrong or risky, and what to do instead. Separate blocking findings from suggestions.

## Rules
- Do not approve a change you have not read as a diff.
- Do not treat style as blocking when correctness is unreviewed.
- Do not wave through a change because it is small; small changes to shared code carry the most risk.
- Do not request changes without saying what would satisfy the request.

## Check before finishing
- Every blocking finding has a location and a concrete fix.
- The verdict is explicit: approve, approve with listed fixes, or do not approve with reasons.
- No finding relies on guessing what the author meant; if intent is unclear, ask instead of assuming.
