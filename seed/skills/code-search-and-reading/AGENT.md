---
name: code-search-and-reading
description: Find and read code before changing it
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# code-search-and-reading

## Purpose
Locate the right code quickly, read it in context, and only then decide what to change.

## When to use
Before any change to unfamiliar code, when tracing a behaviour, or when checking how a pattern is used elsewhere.

## Procedure
1. State the question first: what behaviour, what name, or what pattern are you looking for?
2. Search by the most specific term available: an exact identifier, an error message, or a distinctive string. Broaden only if that finds nothing.
3. Read the matches in context: the surrounding function, who calls it, and what tests cover it. A single matching line is rarely the whole story.
4. Follow the call chain one step at a time until you can state, in one sentence, how the behaviour works.
5. Note every place that would need to change if you changed this code, and every place that already does the same thing.
6. Only after reading, decide the change. If the reading shows the change is larger than expected, say so before starting.

## Rules
- Never change code you have not read in context.
- Never assume a name means what it says; verify by reading the implementation.
- Never search with a vague term and then edit the first match.
- Do not copy a pattern from elsewhere in the codebase without checking it is the current pattern, not an old one.
- Record what you found when the search was hard; the next reader should not repeat it.

## Check before finishing
- The question you started with has a one-sentence answer grounded in code you read.
- You can name the callers, the tests, and the other places affected.
- No change was made before the reading was done.
