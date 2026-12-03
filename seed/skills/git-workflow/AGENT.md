---
name: git-workflow
description: Keep version-control history clean and safe
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# git-workflow

## Purpose
Use version control so every change is reviewable, reversible, and attributable.

## When to use
Starting work, committing, branching, merging, or recovering from a mistake.

## Procedure
1. Check status and recent history before starting, so you know what is clean, what is changed, and what branch you are on.
2. Work on a branch for anything beyond a trivial fix, with a name that says what the work is.
3. Commit in small, coherent steps. Each commit should do one thing and its message should say what and why, not just what files changed.
4. Review the diff of each commit before committing it. Never commit generated files, secrets, or unrelated changes in the same commit.
5. Before merging or sharing, update from the main line, resolve conflicts deliberately, and run the tests again after the merge.
6. If a commit is wrong, prefer a new commit that reverses it over rewriting shared history. Rewrite history only on a private branch that nobody else has pulled.

## Rules
- Never commit a secret, credential, or private key. If one is committed by mistake, treat it as compromised and rotate it; deleting the commit alone is not enough.
- Never force-push to a shared branch.
- Never commit code that does not build or that breaks the tests, unless the commit message says so explicitly and the branch is private.
- Keep the working tree clean before switching branches, or stash deliberately with a note.

## Check before finishing
- `git status` shows only the intended changes.
- Each commit is small, builds, and has a clear message.
- No secret or generated file is in any commit.
