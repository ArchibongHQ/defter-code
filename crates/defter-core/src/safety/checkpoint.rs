//! Per-turn checkpoints + two-mode rewind (Phase 1 slice 1.10;
//! DF-1.02 + DF-1.03, ranked import list Rank 1).
//!
//! A checkpoint captures the working-tree state at a turn/session
//! boundary, built on the slice 1.7 snapshot machinery
//! ([`super::snapshot::Snapshot`]): one snapshot per top-level worktree
//! entry, moved out of the temp dir into the checkpoint store, so the
//! backup survives the process. The store is a plain directory
//! (`<data-dir>/checkpoints/<id>/meta.json` + `entries/<idx>/`); no
//! store-schema migration, and no new binary.
//!
//! Rules, stated plainly:
//! * **Local-only refs.** When the worktree is a repo with a HEAD
//!   commit, create also writes a ref under
//!   [`CHECKPOINT_REF_PREFIX`] pointing at HEAD. The ref is a pointer
//!   only — the filesystem snapshot is the restore source, so a ref
//!   that cannot be created (no repo, unborn HEAD) never fails the
//!   checkpoint. Checkpoint refs are NEVER pushed:
//!   [`is_checkpoint_ref`] / [`refuse_push_of_ref`] enforce it, and the
//!   git tool dispatch refuses a push naming one (second layer under
//!   the existing `git-push-ask` policy gate).
//! * **`.git` is excluded** from the capture: a checkpoint restores
//!   files, not repo state (branch, index, stash). The checkpoint-store
//!   root is excluded too when it sits inside the worktree.
//! * **Two rewind modes.** `revert-files` restores the tree from the
//!   stored snapshot; `keep-files` touches no files and only records
//!   the rewind (the session-state restore is the recorded rewind
//!   marker — see the module docs on [`RewindMode::KeepFiles`]).
//! * **Shared-directory refusal.** Rewind refuses when another active
//!   session shares the checkpoint's worktree directory
//!   ([`CheckpointError::SharedDirectory`]); nothing is touched.
//! * **Failure is an error, never Ok-partial (G-14).** Revert-files
//!   preflights first: the whole stored tree is copied into a staging
//!   temp dir, and only then applied. Any preflight failure returns
//!   `Err` with the worktree untouched. After apply, the restored tree
//!   is verified byte-for-byte against staging; a mismatch returns
//!   `Err`, never `Ok`. Residual risk: a failure *during* the apply
//!   step itself (after staging succeeded) can leave a partially
//!   applied tree — the error is still returned, never `Ok`.
//! * **Retention.** At most [`MAX_CHECKPOINTS_PER_SESSION`] checkpoints
//!   per session; the oldest are pruned on create (best-effort: a
//!   prune failure is logged, never fails the create).

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

use serde::{Deserialize, Serialize};
use thiserror::Error;

use super::snapshot::Snapshot;
use crate::store::format_rfc3339;

/// The hidden, local-only Git ref namespace for checkpoints.
///
/// DefterCode's own namespace (never the upstream name). Refs under it
/// are never pushed — see [`refuse_push_of_ref`].
pub const CHECKPOINT_REF_PREFIX: &str = "refs/defter/checkpoints/";

/// Maximum checkpoints kept per session; older ones are pruned on create.
pub const MAX_CHECKPOINTS_PER_SESSION: usize = 50;

/// Errors from checkpoint creation / rewind. No variant carries file
/// contents or secrets — only ids and paths.
#[derive(Debug, Error)]
pub enum CheckpointError {
    /// An underlying filesystem error.
    #[error("io error: {0}")]
    Io(#[from] io::Error),
    /// A checkpoint metadata file could not be parsed.
    #[error("checkpoint metadata error: {0}")]
    Metadata(#[from] serde_json::Error),
    /// No checkpoint with this id exists in the store.
    #[error("checkpoint not found: {0}")]
    NotFound(String),
    /// The worktree is not a usable directory.
    #[error("invalid worktree: {0}")]
    InvalidWorktree(String),
    /// Another active session shares the checkpoint's worktree
    /// directory, so a file-restoring rewind is refused. The path is
    /// the shared directory; nothing was changed.
    #[error("shared directory refused: another active session shares {0}")]
    SharedDirectory(PathBuf),
    /// The stored snapshot is incomplete (a backup entry is missing)
    /// or the checkpoint metadata is inconsistent. The rewind was not
    /// started; the worktree is untouched.
    #[error("checkpoint incomplete: {0}")]
    Incomplete(String),
    /// A push naming a checkpoint ref was refused. Checkpoint refs are
    /// local-only and are never pushed.
    #[error("refusing to push checkpoint ref: {0}")]
    RefusedPush(String),
    /// The restored tree did not verify byte-identical against the
    /// staged snapshot after apply. Reported as an error, never as
    /// partial success.
    #[error("rewind verification failed: {0}")]
    VerificationFailed(String),
}

/// Which half of a rewind runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RewindMode {
    /// Restore the working tree to the checkpoint, then record the
    /// rewind.
    RevertFiles,
    /// Restore session/state only; keep the files on disk exactly as
    /// they are. The caller records the rewind (ledger row) so the
    /// session knows it was rewound to this checkpoint; message
    /// truncation back to the checkpoint turn needs a store API that
    /// does not yet exist and is a follow-up, not silent behaviour.
    KeepFiles,
}

impl RewindMode {
    /// The CLI spelling of the mode.
    pub fn as_str(self) -> &'static str {
        match self {
            RewindMode::RevertFiles => "revert-files",
            RewindMode::KeepFiles => "keep-files",
        }
    }

    /// Parse a CLI spelling; anything else is an error, never a
    /// silent default.
    pub fn parse(value: &str) -> Result<Self, CheckpointError> {
        match value {
            "revert-files" => Ok(RewindMode::RevertFiles),
            "keep-files" => Ok(RewindMode::KeepFiles),
            other => Err(CheckpointError::Incomplete(format!(
                "unknown rewind mode `{other}` (expected `revert-files` or `keep-files`)"
            ))),
        }
    }
}

/// One checkpoint's metadata (the `meta.json` in its store directory).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Checkpoint {
    /// UUID v4, also the store directory name and the ref leaf.
    pub id: String,
    /// Owning session id.
    pub session_id: String,
    /// Turn index within the session (0-based, as supplied by the caller).
    pub turn_index: u64,
    /// Session message count at checkpoint time (as supplied by the caller).
    pub message_count: i64,
    /// Canonical worktree path at checkpoint time.
    pub worktree: PathBuf,
    /// RFC 3339 UTC creation time.
    pub created_at: String,
    /// Local-only ref written for this checkpoint, if the worktree was
    /// a repo with a HEAD commit (`None` otherwise — never a failure).
    pub git_ref: Option<String>,
    /// Top-level worktree entries captured, in capture order
    /// (`.git` and the store root excluded).
    pub entries: Vec<String>,
}

/// Outcome of a successful rewind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RewindOutcome {
    /// The checkpoint rewound to.
    pub checkpoint_id: String,
    /// The mode that ran.
    pub mode: RewindMode,
    /// Entries restored from the snapshot (`revert-files` only).
    pub files_restored: usize,
    /// Current entries removed because they did not exist at
    /// checkpoint time (`revert-files` only).
    pub files_removed: usize,
    /// The worktree the rewind targeted.
    pub worktree: PathBuf,
}

/// The checkpoint store: a directory of per-checkpoint subdirectories.
#[derive(Debug, Clone)]
pub struct CheckpointStore {
    root: PathBuf,
}

static REWIND_COUNTER: AtomicU64 = AtomicU64::new(0);

impl CheckpointStore {
    /// Open (creating) the store at `root`.
    pub fn new(root: impl AsRef<Path>) -> Result<Self, CheckpointError> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        Ok(Self { root })
    }

    /// The store root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Capture a checkpoint of `worktree` for `session_id` at
    /// `turn_index` (message count `message_count` at capture time).
    ///
    /// The capture is all-or-nothing: any entry that cannot be
    /// snapshotted aborts the create and removes the partial
    /// checkpoint directory, so no half checkpoint is ever listed.
    pub fn create(
        &self,
        session_id: &str,
        turn_index: u64,
        message_count: i64,
        worktree: &Path,
    ) -> Result<Checkpoint, CheckpointError> {
        if session_id.trim().is_empty() {
            return Err(CheckpointError::Incomplete(
                "checkpoint needs a non-empty session id".to_string(),
            ));
        }
        let worktree = fs::canonicalize(worktree).map_err(|_| {
            CheckpointError::InvalidWorktree(format!(
                "worktree does not exist or is not a directory: {}",
                worktree.display()
            ))
        })?;
        if !worktree.is_dir() {
            return Err(CheckpointError::InvalidWorktree(format!(
                "worktree is not a directory: {}",
                worktree.display()
            )));
        }
        let root_canonical = fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
        // The store root's top-level entry inside the worktree, if any,
        // is excluded from the capture (a checkpoint must never contain
        // itself).
        let excluded_entry: Option<String> =
            root_canonical.strip_prefix(&worktree).ok().and_then(|rel| {
                rel.components()
                    .next()
                    .map(|c| c.as_os_str().to_string_lossy().into_owned())
            });

        let id = uuid::Uuid::new_v4().to_string();
        let dir = self.root.join(&id);
        let entries_dir = dir.join("entries");
        fs::create_dir_all(&entries_dir)?;

        // Capture one snapshot per top-level entry (`.git` excluded).
        // Any failure aborts: the partial directory is removed and the
        // snapshots taken so far are discarded.
        let create_result: Result<Vec<String>, CheckpointError> = (|| {
            let mut names: Vec<String> = Vec::new();
            let read = fs::read_dir(&worktree)?;
            let mut paths: Vec<PathBuf> = Vec::new();
            for entry in read {
                paths.push(entry?.path());
            }
            paths.sort();
            for path in paths {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if name.is_empty() || name == ".git" {
                    continue;
                }
                if Some(&name) == excluded_entry.as_ref() {
                    continue;
                }
                let snapshot = Snapshot::take(&path)?;
                let dest = entries_dir.join(names.len().to_string());
                move_snapshot_backup(&snapshot, &dest)?;
                names.push(name);
            }
            Ok(names)
        })();
        let entries = match create_result {
            Ok(entries) => entries,
            Err(err) => {
                let _ = fs::remove_dir_all(&dir);
                return Err(err);
            }
        };

        let created_at = format_rfc3339(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0),
        );
        let mut checkpoint = Checkpoint {
            id: id.clone(),
            session_id: session_id.to_string(),
            turn_index,
            message_count,
            worktree: worktree.clone(),
            created_at,
            git_ref: None,
            entries,
        };
        // Local-only ref (best-effort pointer, never a failure).
        checkpoint.git_ref = try_write_checkpoint_ref(&worktree, &id);
        self.write_meta(&checkpoint)?;
        self.prune(session_id, MAX_CHECKPOINTS_PER_SESSION);
        Ok(checkpoint)
    }

    /// Fetch one checkpoint's metadata, or `NotFound`.
    pub fn get(&self, id: &str) -> Result<Checkpoint, CheckpointError> {
        let meta_path = self.root.join(id).join("meta.json");
        let text = fs::read_to_string(&meta_path).map_err(|err| {
            if err.kind() == io::ErrorKind::NotFound {
                CheckpointError::NotFound(id.to_string())
            } else {
                CheckpointError::Io(err)
            }
        })?;
        let checkpoint: Checkpoint = serde_json::from_str(&text)?;
        if checkpoint.id != id {
            return Err(CheckpointError::Incomplete(format!(
                "checkpoint {id} metadata id mismatch (found {})",
                checkpoint.id
            )));
        }
        Ok(checkpoint)
    }

    /// Checkpoints for one session, oldest first.
    pub fn list(&self, session_id: &str) -> Result<Vec<Checkpoint>, CheckpointError> {
        let mut out: Vec<Checkpoint> = self
            .list_all()?
            .into_iter()
            .filter(|c| c.session_id == session_id)
            .collect();
        out.sort_by(|a, b| {
            a.created_at
                .cmp(&b.created_at)
                .then(a.turn_index.cmp(&b.turn_index))
        });
        Ok(out)
    }

    /// All checkpoints in the store, oldest first. A directory whose
    /// metadata cannot be read is skipped (a corrupt entry never fails
    /// a listing); [`CheckpointStore::get`] reports it instead.
    pub fn list_all(&self) -> Result<Vec<Checkpoint>, CheckpointError> {
        let mut out = Vec::new();
        let read = match fs::read_dir(&self.root) {
            Ok(read) => read,
            Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(out),
            Err(err) => return Err(CheckpointError::Io(err)),
        };
        for entry in read {
            let entry = entry?;
            if !entry.file_type()?.is_dir() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().into_owned();
            if let Ok(checkpoint) = self.get(&name) {
                out.push(checkpoint);
            }
        }
        out.sort_by(|a, b| a.created_at.cmp(&b.created_at));
        Ok(out)
    }

    /// Delete one checkpoint (its snapshots and metadata). Missing is
    /// `NotFound`; the ref, if one was written, is deleted too
    /// (best-effort — a missing ref never fails the delete).
    pub fn delete(&self, id: &str) -> Result<(), CheckpointError> {
        let checkpoint = self.get(id)?;
        if let Some(git_ref) = &checkpoint.git_ref
            && let Ok(repo) = git2::Repository::discover(&checkpoint.worktree)
            && let Ok(mut reference) = repo.find_reference(git_ref)
        {
            let _ = reference.delete();
        }
        fs::remove_dir_all(self.root.join(id))?;
        Ok(())
    }

    /// Keep at most `keep` checkpoints for a session, pruning the
    /// oldest. Best-effort: failures are logged, never returned.
    pub fn prune(&self, session_id: &str, keep: usize) {
        let Ok(list) = self.list(session_id) else {
            return;
        };
        if list.len() <= keep {
            return;
        }
        for checkpoint in list.iter().take(list.len() - keep) {
            if let Err(err) = self.delete(&checkpoint.id) {
                tracing::warn!("checkpoint prune failed for {}: {err}", checkpoint.id);
            }
        }
    }

    /// Rewind to checkpoint `id` in `mode`.
    ///
    /// `other_active_cwds` is the list of working directories of the
    /// *other* active sessions (the caller builds it from the session
    /// store, excluding the rewinding session). If any of them is the
    /// checkpoint's worktree, the rewind is refused before anything is
    /// touched ([`CheckpointError::SharedDirectory`]).
    ///
    /// `keep-files` touches no files. `revert-files` preflights into a
    /// staging directory first: any failure before apply returns `Err`
    /// with the worktree untouched, and the restored tree is verified
    /// byte-for-byte after apply — a mismatch returns `Err`, never `Ok`.
    pub fn rewind(
        &self,
        id: &str,
        mode: RewindMode,
        other_active_cwds: &[PathBuf],
    ) -> Result<RewindOutcome, CheckpointError> {
        let checkpoint = self.get(id)?;
        let worktree = checkpoint.worktree.clone();
        if !worktree.is_dir() {
            return Err(CheckpointError::InvalidWorktree(format!(
                "checkpoint worktree no longer exists: {}",
                worktree.display()
            )));
        }
        for cwd in other_active_cwds {
            if let Ok(canon) = fs::canonicalize(cwd)
                && canon == worktree
            {
                return Err(CheckpointError::SharedDirectory(worktree.clone()));
            }
        }
        if mode == RewindMode::KeepFiles {
            return Ok(RewindOutcome {
                checkpoint_id: checkpoint.id,
                mode,
                files_restored: 0,
                files_removed: 0,
                worktree,
            });
        }

        // Preflight: copy the whole stored snapshot into a staging
        // directory. Any failure here leaves the worktree untouched.
        let staging = std::env::temp_dir().join(format!(
            "deftercode-rewind-{}-{}",
            std::process::id(),
            REWIND_COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let _staged = match self.stage_for_rewind(&checkpoint, &staging) {
            Ok(staged) => staged,
            Err(err) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(err);
            }
        };

        // Apply: remove current entries the checkpoint never had
        // (except `.git` and the store root), then restore each staged
        // entry over whatever is there now.
        let apply_result: Result<(usize, usize), CheckpointError> = (|| {
            let mut removed = 0usize;
            let root_canonical = fs::canonicalize(&self.root).unwrap_or_else(|_| self.root.clone());
            let excluded_entry: Option<String> =
                root_canonical.strip_prefix(&worktree).ok().and_then(|rel| {
                    rel.components()
                        .next()
                        .map(|c| c.as_os_str().to_string_lossy().into_owned())
                });
            let mut current: Vec<String> = Vec::new();
            for entry in fs::read_dir(&worktree)? {
                let entry = entry?;
                let name = entry.file_name().to_string_lossy().into_owned();
                current.push(name);
            }
            for name in &current {
                if name == ".git" || Some(name) == excluded_entry.as_ref() {
                    continue;
                }
                if !checkpoint.entries.contains(name) {
                    remove_if_exists(&worktree.join(name))?;
                    removed += 1;
                }
            }
            let mut restored = 0usize;
            for name in &checkpoint.entries {
                let staged_path = staging.join(name);
                let target = worktree.join(name);
                remove_if_exists(&target)?;
                copy_path(&staged_path, &target)?;
                restored += 1;
            }
            Ok((restored, removed))
        })();
        let (restored, removed) = match apply_result {
            Ok(values) => values,
            Err(err) => {
                let _ = fs::remove_dir_all(&staging);
                return Err(err);
            }
        };

        // Post-verify: the restored tree must match staging byte for
        // byte. A mismatch is an error, never partial success.
        let verify = (|| -> Result<(), CheckpointError> {
            for name in &checkpoint.entries {
                if !trees_equal(&staging.join(name), &worktree.join(name))? {
                    return Err(CheckpointError::VerificationFailed(format!(
                        "restored entry `{name}` differs from the checkpoint snapshot"
                    )));
                }
            }
            Ok(())
        })();
        let _ = fs::remove_dir_all(&staging);
        verify?;
        Ok(RewindOutcome {
            checkpoint_id: checkpoint.id,
            mode,
            files_restored: restored,
            files_removed: removed,
            worktree,
        })
    }

    /// Copy a checkpoint's stored entries into `staging/<name>`.
    /// Returns the staged entry names. Any missing backup aborts with
    /// [`CheckpointError::Incomplete`] before the caller touches the
    /// worktree.
    fn stage_for_rewind(
        &self,
        checkpoint: &Checkpoint,
        staging: &Path,
    ) -> Result<Vec<String>, CheckpointError> {
        fs::create_dir_all(staging)?;
        let entries_dir = self.root.join(&checkpoint.id).join("entries");
        for (index, name) in checkpoint.entries.iter().enumerate() {
            let stored_dir = entries_dir.join(index.to_string());
            let mut children: Vec<PathBuf> = Vec::new();
            for entry in fs::read_dir(&stored_dir).map_err(|_| {
                CheckpointError::Incomplete(format!(
                    "checkpoint {} is missing its stored entry for `{name}`",
                    checkpoint.id
                ))
            })? {
                children.push(entry?.path());
            }
            if children.len() != 1 {
                return Err(CheckpointError::Incomplete(format!(
                    "checkpoint {} stored entry for `{name}` is corrupt ({} items, expected 1)",
                    checkpoint.id,
                    children.len()
                )));
            }
            let stored = &children[0];
            let staged_path = staging.join(name);
            if stored.is_dir() {
                // Directory entries were snapshotted as `<backup>/tree`.
                copy_dir_recursive(stored, &staged_path)?;
            } else {
                if let Some(parent) = staged_path.parent() {
                    fs::create_dir_all(parent)?;
                }
                fs::copy(stored, &staged_path)?;
            }
        }
        Ok(checkpoint.entries.clone())
    }

    fn write_meta(&self, checkpoint: &Checkpoint) -> Result<(), CheckpointError> {
        let text = serde_json::to_string_pretty(checkpoint)?;
        fs::write(self.root.join(&checkpoint.id).join("meta.json"), text)?;
        Ok(())
    }
}

/// Is `name` a checkpoint ref (under [`CHECKPOINT_REF_PREFIX`])?
pub fn is_checkpoint_ref(name: &str) -> bool {
    name.starts_with(CHECKPOINT_REF_PREFIX)
}

/// Refuse a push of a checkpoint ref. Checkpoint refs are local-only
/// and are never pushed; any push argument naming one is an error.
/// Returns `Ok` when no argument names a checkpoint ref.
pub fn refuse_push_of_ref(args: &[String]) -> Result<(), CheckpointError> {
    for arg in args {
        // Push args may carry a refspec (`src:dst`) or a bare ref; any
        // argument containing the namespace is a checkpoint push.
        if arg.contains(CHECKPOINT_REF_PREFIX) {
            return Err(CheckpointError::RefusedPush(arg.clone()));
        }
    }
    Ok(())
}

/// Best-effort write of the local-only checkpoint ref. Returns the ref
/// name on success, `None` when the worktree is not a repo with a HEAD
/// commit (or the ref cannot be written) — never an error.
fn try_write_checkpoint_ref(worktree: &Path, id: &str) -> Option<String> {
    let repo = git2::Repository::discover(worktree).ok()?;
    let head = repo.head().ok()?;
    let oid = head.target()?;
    let refname = format!("{CHECKPOINT_REF_PREFIX}{id}");
    repo.reference(&refname, oid, false, "defter checkpoint")
        .ok()?;
    Some(refname)
}

/// Move a snapshot's backup directory into `dest` (the checkpoint
/// entry directory). `rename` first; on cross-device failure, copy
/// recursively and discard the snapshot.
fn move_snapshot_backup(snapshot: &Snapshot, dest: &Path) -> Result<(), CheckpointError> {
    let backup_dir = snapshot
        .backup_path()
        .parent()
        .ok_or_else(|| {
            CheckpointError::Incomplete("snapshot backup has no parent directory".to_string())
        })?
        .to_path_buf();
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    match fs::rename(&backup_dir, dest) {
        Ok(()) => Ok(()),
        Err(_) => {
            copy_dir_recursive(&backup_dir, dest)?;
            snapshot.clone().discard()?;
            Ok(())
        }
    }
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) => {
            if meta.is_dir() {
                fs::remove_dir_all(path)
            } else {
                fs::remove_file(path)
            }
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(err),
    }
}

fn copy_path(src: &Path, dst: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(src)?;
    if meta.is_dir() {
        copy_dir_recursive(src, dst)
    } else {
        if let Some(parent) = dst.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)?;
        }
        fs::copy(src, dst)?;
        Ok(())
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> io::Result<()> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let src_path = entry.path();
        let dst_path = dst.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir_recursive(&src_path, &dst_path)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Byte-for-byte equality of two paths (file vs file, or directory
/// trees compared entry by entry). A missing path is never equal.
fn trees_equal(a: &Path, b: &Path) -> io::Result<bool> {
    let meta_a = match fs::symlink_metadata(a) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    let meta_b = match fs::symlink_metadata(b) {
        Ok(meta) => meta,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(err) => return Err(err),
    };
    if meta_a.is_dir() != meta_b.is_dir() {
        return Ok(false);
    }
    if !meta_a.is_dir() {
        return Ok(fs::read(a)? == fs::read(b)?);
    }
    let mut names_a: Vec<String> = Vec::new();
    for entry in fs::read_dir(a)? {
        names_a.push(entry?.file_name().to_string_lossy().into_owned());
    }
    let mut names_b: Vec<String> = Vec::new();
    for entry in fs::read_dir(b)? {
        names_b.push(entry?.file_name().to_string_lossy().into_owned());
    }
    names_a.sort();
    names_b.sort();
    if names_a != names_b {
        return Ok(false);
    }
    for name in names_a {
        if !trees_equal(&a.join(&name), &b.join(&name))? {
            return Ok(false);
        }
    }
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deftercode-checkpoint-{}-{name}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("create parent");
        }
        let mut file = fs::File::create(path).expect("create file");
        file.write_all(contents.as_bytes()).expect("write file");
    }

    fn tree_contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            for entry in fs::read_dir(&current).expect("read dir") {
                let entry = entry.expect("dir entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.push((
                        path.strip_prefix(dir).expect("strip prefix").to_path_buf(),
                        fs::read(&path).expect("read file"),
                    ));
                }
            }
        }
        out.sort();
        out
    }

    fn store_in(dir: &Path) -> CheckpointStore {
        CheckpointStore::new(dir.join("checkpoints")).expect("open store")
    }

    #[test]
    fn checkpoint_create_lists_and_gets() {
        let base = test_dir("create");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "aaa");
        let store = store_in(&base);
        let checkpoint = store
            .create("sess-1", 0, 2, &tree)
            .expect("create checkpoint");
        assert_eq!(checkpoint.session_id, "sess-1");
        assert_eq!(checkpoint.turn_index, 0);
        assert_eq!(checkpoint.entries, vec!["a.txt".to_string()]);
        assert!(checkpoint.git_ref.is_none(), "no repo, so no ref");
        let listed = store.list("sess-1").expect("list");
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].id, checkpoint.id);
        assert_eq!(store.get(&checkpoint.id).expect("get").id, checkpoint.id);
        assert!(matches!(
            store.get("missing-id"),
            Err(CheckpointError::NotFound(_))
        ));
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rewind_revert_files_restores_byte_identical() {
        let base = test_dir("revert");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "original bytes\nline two\n");
        write(&tree.join("sub/b.txt"), "bbb");
        let before = tree_contents(&tree);
        let store = store_in(&base);
        let checkpoint = store.create("sess-1", 3, 5, &tree).expect("create");

        // Mutate: corrupt one file, delete another, add a third.
        write(&tree.join("a.txt"), "CORRUPTED\n");
        fs::remove_file(tree.join("sub/b.txt")).expect("delete b");
        write(&tree.join("c.txt"), "added");

        let outcome = store
            .rewind(&checkpoint.id, RewindMode::RevertFiles, &[])
            .expect("rewind");
        assert_eq!(outcome.mode, RewindMode::RevertFiles);
        assert_eq!(outcome.files_restored, 2);
        assert_eq!(outcome.files_removed, 1);
        assert_eq!(tree_contents(&tree), before);
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rewind_keep_files_leaves_files_alone() {
        let base = test_dir("keep");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "one");
        let store = store_in(&base);
        let checkpoint = store.create("sess-1", 0, 1, &tree).expect("create");
        write(&tree.join("a.txt"), "two — kept");
        write(&tree.join("new.txt"), "new — kept");

        let outcome = store
            .rewind(&checkpoint.id, RewindMode::KeepFiles, &[])
            .expect("rewind");
        assert_eq!(outcome.files_restored, 0);
        assert_eq!(outcome.files_removed, 0);
        assert_eq!(
            fs::read_to_string(tree.join("a.txt")).unwrap(),
            "two — kept"
        );
        assert!(tree.join("new.txt").exists());
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rewind_refuses_shared_directory() {
        let base = test_dir("shared");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "one");
        let store = store_in(&base);
        let checkpoint = store.create("sess-1", 0, 1, &tree).expect("create");
        write(&tree.join("a.txt"), "two");

        let err = store
            .rewind(
                &checkpoint.id,
                RewindMode::RevertFiles,
                std::slice::from_ref(&tree),
            )
            .expect_err("shared directory must refuse");
        assert!(matches!(err, CheckpointError::SharedDirectory(_)));
        // Nothing was touched.
        assert_eq!(fs::read_to_string(tree.join("a.txt")).unwrap(), "two");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn rewind_failure_is_error_and_leaves_tree_untouched() {
        let base = test_dir("failure");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "original");
        let store = store_in(&base);
        let checkpoint = store.create("sess-1", 0, 1, &tree).expect("create");
        // Corrupt the stored snapshot: delete one entry's backup.
        let entries_dir = store.root().join(&checkpoint.id).join("entries");
        fs::remove_dir_all(entries_dir.join("0")).expect("remove stored entry");
        write(&tree.join("a.txt"), "mutated");

        let err = store
            .rewind(&checkpoint.id, RewindMode::RevertFiles, &[])
            .expect_err("incomplete checkpoint must fail, never Ok-partial");
        assert!(matches!(err, CheckpointError::Incomplete(_)));
        assert_eq!(
            fs::read_to_string(tree.join("a.txt")).unwrap(),
            "mutated",
            "a failed rewind must leave the worktree untouched"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn checkpoint_ref_is_local_only_and_push_is_refused() {
        assert!(is_checkpoint_ref("refs/defter/checkpoints/abc-123"));
        assert!(!is_checkpoint_ref("refs/heads/main"));
        assert!(!is_checkpoint_ref("refs/defter/other"));
        assert!(refuse_push_of_ref(&["origin".to_string(), "main".to_string()]).is_ok());
        let err = refuse_push_of_ref(&[
            "origin".to_string(),
            "refs/defter/checkpoints/abc-123".to_string(),
        ])
        .expect_err("pushing a checkpoint ref must be refused");
        assert!(matches!(err, CheckpointError::RefusedPush(_)));
        // A refspec naming the namespace is refused too.
        assert!(
            refuse_push_of_ref(&[
                "refs/defter/checkpoints/abc-123:refs/defter/checkpoints/abc-123".to_string(),
            ])
            .is_err()
        );
    }

    #[test]
    fn checkpoint_in_git_repo_writes_local_only_ref() {
        let base = test_dir("gitref");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "one");
        let repo = git2::Repository::init(&tree).expect("init repo");
        let mut config = repo.config().expect("config");
        config.set_str("user.name", "Test").expect("name");
        config
            .set_str("user.email", "test@example.com")
            .expect("email");
        let mut index = repo.index().expect("index");
        index.add_path(Path::new("a.txt")).expect("add");
        index.write().expect("write index");
        let tree_oid = index.write_tree().expect("write tree");
        let tree_obj = repo.find_tree(tree_oid).expect("find tree");
        let sig = repo.signature().expect("signature");
        repo.commit(Some("HEAD"), &sig, &sig, "first", &tree_obj, &[])
            .expect("commit");

        let store = store_in(&base);
        let checkpoint = store.create("sess-1", 0, 1, &tree).expect("create");
        let git_ref = checkpoint
            .git_ref
            .clone()
            .expect("a repo with HEAD gets a ref");
        assert!(is_checkpoint_ref(&git_ref));
        assert_eq!(
            repo.find_reference(&git_ref)
                .expect("ref exists")
                .target()
                .expect("ref target"),
            repo.head().expect("head").target().expect("head target")
        );
        // The ref is local-only: it is not a branch and not under
        // refs/heads or refs/remotes.
        assert!(!git_ref.starts_with("refs/heads/"));
        assert!(!git_ref.starts_with("refs/remotes/"));
        store.delete(&checkpoint.id).expect("delete");
        assert!(
            repo.find_reference(&git_ref).is_err(),
            "delete removes the ref"
        );
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn retention_prunes_oldest_beyond_fifty() {
        let base = test_dir("prune");
        let tree = base.join("tree");
        write(&tree.join("a.txt"), "one");
        let store = store_in(&base);
        for turn in 0..(MAX_CHECKPOINTS_PER_SESSION as u64 + 2) {
            store
                .create("sess-1", turn, 1, &tree)
                .expect("create checkpoint");
        }
        assert_eq!(
            store.list("sess-1").expect("list").len(),
            MAX_CHECKPOINTS_PER_SESSION
        );
        let _ = fs::remove_dir_all(&base);
    }
}
