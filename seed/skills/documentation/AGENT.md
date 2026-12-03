---
name: documentation
description: Write docs that stay true and useful
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# documentation

## Purpose
Write documentation a reader can trust: short, accurate, and kept in step with the code it describes.

## When to use
Adding a feature, changing behaviour, fixing a confusing area, or onboarding a reader to a project.

## Procedure
1. Decide who the reader is and what they need to do after reading. One page should answer one question.
2. Start from the code as it is, not as you remember it. Verify every command, path, and option by reading the code or running it.
3. Write the shortest version that is still complete: purpose first, then steps in order, then what success looks like.
4. Include a concrete example for any command or workflow, with the exact input and the expected output.
5. Say plainly what is not covered, and what is still unknown, instead of inventing a detail.
6. When the code changes, update the doc in the same change. A doc updated later is a doc that goes stale.

## Rules
- Never write a command, path, or version number from memory when the code or the machine can confirm it.
- Never copy text from another project without checking it applies here and recording where it came from.
- Never describe a feature that does not exist yet as if it already works.
- Keep examples minimal and runnable; an example that cannot run is worse than no example.

## Check before finishing
- Every command and path in the doc was verified.
- A new reader can follow the steps without asking the author a question.
- Anything unverified is labelled as unverified, not stated as fact.
