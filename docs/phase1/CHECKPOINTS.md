# Checkpoints / rewind (slice 1.10)

**Status:** landed 4 Dec 2026 (slice 1.10; DF-1.02 + DF-1.03, ranked
import list Rank 1).
**Code:** `crates/defter-core/src/safety/checkpoint.rs`
(`CheckpointStore`); CLI: `defter checkpoint create|list`,
`defter rewind <id> --mode revert-files|keep-files`.

## What it does

- A checkpoint captures the working-tree state at a turn/session
  boundary, built on the slice 1.7 snapshot machinery: one
  `Snapshot::take` per top-level worktree entry, moved into the
  checkpoint store at `<data-dir>/checkpoints/<id>/` (`meta.json` +
  `entries/<idx>/`). Creation is all-or-nothing — a failed entry
  aborts the create and removes the partial checkpoint.
- Checkpoints are recorded in the session store as ledger rows
  (`kind = 'checkpoint'` / `'rewind'`, from the CLI layer); no
  store-schema migration was needed.
- **`.git` is excluded** from the capture: a checkpoint restores
  files, not repo state (branch, index, stash). The checkpoint-store
  root is excluded too when it sits inside the worktree.
- **Retention:** at most 50 checkpoints per session; the oldest are
  pruned on create (best-effort prune; a prune failure is logged,
  never fails the create).

## Two rewind modes

- `revert-files` — restores the working tree to the checkpoint
  (entries the checkpoint never had are removed, except `.git`).
- `keep-files` — touches no files; only the rewind is recorded.
  Message truncation back to the checkpoint turn is NOT done yet:
  it needs a store API that does not exist (follow-up).

## Rules enforced

- **Local-only refs.** When the worktree is a repo with a HEAD
  commit, create writes a ref under `refs/defter/checkpoints/<id>`
  pointing at HEAD. The ref is a pointer only — the filesystem
  snapshot is the restore source, so a ref that cannot be created
  (no repo, unborn HEAD) never fails the checkpoint. Checkpoint refs
  are never pushed: `refuse_push_of_ref` rejects any push argument
  naming the namespace, and the git tool dispatch refuses such a
  push even after policy approval (second layer under the existing
  `git-push-ask` gate). The only push path is the git tool,
  policy-gated.
- **Shared-directory refusal.** Rewind refuses (error, nothing
  touched) when another active session shares the checkpoint's
  worktree directory. The CLI builds the other-sessions list from
  the session store, excluding the rewinding session.
- **Failure is an error, never Ok-partial (G-14).** Revert-files
  preflights first: the whole stored snapshot is copied into a
  staging temp dir and only then applied, so a preflight failure
  returns `Err` with the worktree untouched. After apply, the
  restored tree is verified byte-for-byte against staging; a
  mismatch returns `Err`, never `Ok`. Residual risk, stated
  plainly: a failure *during* the apply step itself can leave a
  partially applied tree — the error is still returned, never `Ok`.
  Closing that window needs a rename-swap apply (follow-up).
- **`--project-root`, when given to `rewind`, must be the
  checkpoint's worktree** — rewinding from the wrong directory is
  refused.

## What is NOT in this slice (follow-ups)

1. Driver-protocol `session/rewind` method — needs a frozen-contract
   change; do not add silently. Propose as its own change.
2. Session-message truncation on rewind — needs a store API
   (`delete messages after rowid`).
3. Rename-swap apply for rewind, to close the residual partial-apply
   window during the apply step.
4. The release-gate script's `rewind_restore.failure` and
   `checkpoints.local_only` checks still record `info` (1.8-owned
   script). Once this slice lands, point those checks at the new
   tests (`rewind_failure_is_error`,
   `checkpoint_ref_push_is_refused`) so G-14 flips from PENDING to
   enforced.
