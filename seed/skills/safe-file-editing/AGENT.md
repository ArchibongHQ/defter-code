---
name: safe-file-editing
description: Edit files safely with reviewable diffs
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# safe-file-editing

## Purpose
Change files in a way that is precise, reversible, and easy to review.

## When to use
Any write or edit to a file in a project, especially a file you did not write.

## Procedure
1. Read the file (or the relevant part of it) before editing. Do not edit a file you have not read.
2. Decide the smallest change that achieves the goal. Prefer a targeted patch over rewriting the whole file.
3. Make the edit with an exact match on the surrounding text so the change lands in the right place and nowhere else.
4. Show the resulting diff and read it back. Confirm every changed line is intended and nothing else moved.
5. Keep a way back: for a risky edit, note how to undo it before you make it. For a large edit, work in small steps with a check after each one.
6. Run the relevant check after editing — build, format, or tests, whichever the file affects.

## Rules
- Never rewrite a large file wholesale when a small patch will do.
- Never edit generated files, vendored files, or files owned by another tool by hand unless the plan says to.
- Never use a broad search-and-replace without reviewing every match.
- Never leave a file half-edited: finish the edit, check the diff, and run the check, or revert it.
- Do not change line endings, indentation, or trailing whitespace in lines you did not otherwise touch.

## Check before finishing
- The diff contains only the intended changes.
- The file still parses, builds, or formats as expected.
- The change can be undone from version control.
