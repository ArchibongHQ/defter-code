---
name: rust-project-layout
description: Rust project layout and workspace shape
version: 1.0.0
origin: user
status: trusted
provenance: "Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions in DEFTERCODE_PLAN.md sections 2 and 5; no external text copied; no external ground truth checked beyond the plan."
---

# rust-project-layout

## Purpose
Set up and keep a small Rust workspace tidy so any later change has one obvious home.

## When to use
Starting a new crate or workspace, adding a binary or library crate, or tidying a layout that has grown unclear.

## Procedure
1. Decide the shape first: one library crate for reusable logic, thin binaries on top for each entry point. Keep shared logic out of binaries.
2. Put the workspace root manifest at the top, list members explicitly, and commit the lock file so builds are reproducible.
3. Keep source under `src/` per crate, tests beside the code they cover for unit tests and under `tests/` for integration tests that use only the public interface.
4. Keep configuration in one human-editable file, with secrets only in environment variables, never in code, logs, or the database.
5. Pin the toolchain in a toolchain file and record the edition; do not let the build silently drift to a newer toolchain.
6. Add formatting, linting, and dependency-audit checks from the first commit and keep them green; a red check is a stop, not a warning to ignore later.
7. Prefer small, named modules over one large file. A module should do one thing and its name should say what that is.

## Rules
- Do not add a new crate for a single function; extend an existing module first.
- Do not put generated files, build output, or secrets under version control.
- Do not split a feature across two crates when one crate can own it cleanly.
- Every public item needs a one-line description of what it does and what it returns.

## Check before finishing
- The workspace builds from a clean checkout with the pinned toolchain.
- `cargo fmt --check` and the lint step pass.
- The lock file is committed and no dependency is unpinned where a pin was agreed.
