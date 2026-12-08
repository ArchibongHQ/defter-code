//! Durable snapshots and rollback for the curator — Phase 2, DF-2.03.
//!
//! A snapshot is a directory-tree copy of the skill library plus a
//! `manifest.json`, under `<skills_dir>/.curator_backups/<utc-iso>/`.
//! It is a tree copy, not a tarball: no `tar`/`flate2` in the
//! dependency tree, and a statically linked binary must not depend
//! on an external `tar` binary. The guarantee is the same —
//! snapshot before every run, byte-identical rollback, verified by
//! test.
//!
//! The index skips dot-directories, so `.curator_backups/` is
//! invisible to the skill library itself. Snapshots include
//! `.archive/` (archived skills are part of the library) and exclude
//! `.curator_backups/` itself. Rollback first snapshots the current
//! tree (so the rollback is itself undoable), then restores.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::skills::SkillIndex;

use super::error::CuratorError;
use super::time::snapshot_id_for;

/// Backup root inside the skill library (invisible to the index).
pub const BACKUPS_DIR: &str = ".curator_backups";
/// The snapshot manifest file name.
pub const MANIFEST_FILE: &str = "manifest.json";
/// The copied tree inside a snapshot directory.
pub const TREE_DIR: &str = "tree";

/// One skill as recorded in a snapshot manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotEntry {
    pub name: String,
    pub status: String,
    pub version: String,
    /// Path relative to the skills dir, e.g. `general/foo/AGENT.md`.
    pub file_path: String,
    /// SHA-256 of the file bytes at snapshot time.
    pub sha256: String,
}

/// A snapshot on disk: its manifest plus where it lives.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CuratorSnapshot {
    pub id: String,
    pub taken_at: String,
    pub reason: String,
    /// Names archived by the run this snapshot guards (empty when
    /// the snapshot was taken for a rollback, or when the run
    /// archived nothing).
    #[serde(default)]
    pub archived: Vec<String>,
    #[serde(default)]
    pub entries: Vec<SnapshotEntry>,
    /// Directory holding `tree/` + `manifest.json` (not serialised:
    /// it is derived from the skills dir + id).
    #[serde(skip)]
    pub dir: PathBuf,
}

/// A snapshot listing row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SnapshotSummary {
    pub id: String,
    pub taken_at: Option<String>,
    pub reason: Option<String>,
    pub archived: Vec<String>,
}

/// The result of a rollback.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RollbackOutcome {
    /// The snapshot that was restored.
    pub restored_from: String,
    /// The safety snapshot of the pre-rollback tree (the rollback
    /// itself can be rolled back with this id).
    pub safety_snapshot_id: String,
}

fn sha256_hex_bytes(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let mut out = String::with_capacity(digest.len() * 2);
    for byte in digest {
        out.push_str(&format!("{byte:02x}"));
    }
    out
}

fn manifest_path(snapshot_dir: &Path) -> PathBuf {
    snapshot_dir.join(MANIFEST_FILE)
}

fn snapshot_dir(skills_dir: &Path, id: &str) -> PathBuf {
    skills_dir.join(BACKUPS_DIR).join(id)
}

/// Validate a snapshot id: a plain directory name, never a path.
fn check_snapshot_id(id: &str) -> Result<(), CuratorError> {
    if id.is_empty()
        || id == "."
        || id == ".."
        || id.contains('/')
        || id.contains('\\')
        || id.contains('\0')
    {
        return Err(CuratorError::Snapshot(format!(
            "snapshot id `{id}` is not a plain directory name"
        )));
    }
    Ok(())
}

/// Take a snapshot of the skill library now. The tree copy happens
/// first; the manifest is written after (it documents the snapshot,
/// the tree copy IS the snapshot). `archived` is filled in by the
/// caller after the run, via [`record_archived`].
pub fn take_snapshot(
    skills_dir: &Path,
    reason: &str,
    now: &str,
) -> Result<CuratorSnapshot, CuratorError> {
    let index = SkillIndex::load(skills_dir)?;
    let mut id = snapshot_id_for(now);
    let mut n = 2;
    while snapshot_dir(skills_dir, &id).exists() {
        id = format!("{}-{n}", snapshot_id_for(now));
        n += 1;
    }
    let dir = snapshot_dir(skills_dir, &id);
    let tree = dir.join(TREE_DIR);
    fs::create_dir_all(&tree)?;
    copy_tree_excluding(skills_dir, &tree, BACKUPS_DIR)?;

    let mut entries: Vec<SnapshotEntry> = Vec::new();
    for entry in index.entries() {
        let bytes = fs::read(&entry.path)?;
        entries.push(SnapshotEntry {
            name: entry.name.clone(),
            status: entry.status.as_str().to_string(),
            version: entry.version.clone(),
            file_path: entry
                .path
                .strip_prefix(skills_dir)
                .unwrap_or(&entry.path)
                .to_string_lossy()
                .into_owned(),
            sha256: sha256_hex_bytes(&bytes),
        });
    }
    for name in index.archived_names() {
        let path = skills_dir.join(".archive").join(name).join("AGENT.md");
        let bytes = fs::read(&path).unwrap_or_default();
        entries.push(SnapshotEntry {
            name: name.clone(),
            status: "archived".to_string(),
            version: String::new(),
            file_path: format!(".archive/{name}/AGENT.md"),
            sha256: sha256_hex_bytes(&bytes),
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));

    let snapshot = CuratorSnapshot {
        id: id.clone(),
        taken_at: now.to_string(),
        reason: reason.to_string(),
        archived: Vec::new(),
        entries,
        dir: dir.clone(),
    };
    write_manifest(&snapshot)?;
    Ok(snapshot)
}

/// Record the names a run archived in a snapshot's manifest.
pub fn record_archived(
    snapshot: &mut CuratorSnapshot,
    archived: &[String],
) -> Result<(), CuratorError> {
    snapshot.archived = archived.to_vec();
    write_manifest(snapshot)
}

fn write_manifest(snapshot: &CuratorSnapshot) -> Result<(), CuratorError> {
    let text = serde_json::to_string_pretty(snapshot).map_err(|e| {
        CuratorError::Snapshot(format!("serialising manifest for {}: {e}", snapshot.id))
    })?;
    fs::write(manifest_path(&snapshot.dir), text)?;
    Ok(())
}

/// List the snapshots under `<skills_dir>/.curator_backups/`, oldest
/// first. A snapshot whose manifest is missing or unreadable is
/// still listed, with `None` details.
pub fn list_snapshots(skills_dir: &Path) -> Result<Vec<SnapshotSummary>, CuratorError> {
    let root = skills_dir.join(BACKUPS_DIR);
    let mut out = Vec::new();
    if !root.is_dir() {
        return Ok(out);
    }
    let mut ids: Vec<String> = Vec::new();
    for entry in fs::read_dir(&root)? {
        let entry = entry?;
        if entry.file_type()?.is_dir()
            && let Some(name) = entry.file_name().to_str()
        {
            ids.push(name.to_string());
        }
    }
    ids.sort();
    for id in ids {
        match load_manifest(skills_dir, &id) {
            Ok(snapshot) => out.push(SnapshotSummary {
                id,
                taken_at: Some(snapshot.taken_at),
                reason: Some(snapshot.reason),
                archived: snapshot.archived,
            }),
            Err(_) => out.push(SnapshotSummary {
                id,
                taken_at: None,
                reason: None,
                archived: Vec::new(),
            }),
        }
    }
    Ok(out)
}

/// Load a snapshot's manifest. The id must name a directory under
/// `.curator_backups/`; anything else is refused.
pub fn load_manifest(skills_dir: &Path, id: &str) -> Result<CuratorSnapshot, CuratorError> {
    check_snapshot_id(id)?;
    let dir = snapshot_dir(skills_dir, id);
    let path = manifest_path(&dir);
    let text = fs::read_to_string(&path).map_err(|e| {
        CuratorError::Snapshot(format!("reading manifest for snapshot `{id}`: {e}"))
    })?;
    let mut snapshot: CuratorSnapshot = serde_json::from_str(&text).map_err(|e| {
        CuratorError::Snapshot(format!("parsing manifest for snapshot `{id}`: {e}"))
    })?;
    snapshot.dir = dir;
    Ok(snapshot)
}

/// Roll a snapshot back: snapshot the current tree first (so this
/// rollback can itself be rolled back), then restore the target
/// snapshot's tree byte-identically.
pub fn rollback(skills_dir: &Path, id: &str, now: &str) -> Result<RollbackOutcome, CuratorError> {
    let target = load_manifest(skills_dir, id)?;
    let tree = target.dir.join(TREE_DIR);
    if !tree.is_dir() {
        return Err(CuratorError::Snapshot(format!(
            "snapshot `{id}` has no tree to restore"
        )));
    }
    let safety = take_snapshot(skills_dir, &format!("rollback-of:{id}"), now)?;
    clear_tree_except(skills_dir, BACKUPS_DIR)?;
    copy_tree_excluding(&tree, skills_dir, BACKUPS_DIR)?;
    Ok(RollbackOutcome {
        restored_from: id.to_string(),
        safety_snapshot_id: safety.id,
    })
}

/// Copy `src` into `dst`, skipping the top-level entry named
/// `exclude` (used for `.curator_backups` itself).
fn copy_tree_excluding(src: &Path, dst: &Path, exclude: &str) -> Result<(), CuratorError> {
    fs::create_dir_all(dst)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let name = entry.file_name();
        if name.to_str() == Some(exclude) {
            continue;
        }
        let src_path = entry.path();
        let dst_path = dst.join(&name);
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_tree_excluding(&src_path, &dst_path, exclude)?;
        } else {
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

/// Remove everything under `dir` except the entry named `keep`.
fn clear_tree_except(dir: &Path, keep: &str) -> Result<(), CuratorError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        if entry.file_name().to_str() == Some(keep) {
            continue;
        }
        let path = entry.path();
        if entry.file_type()?.is_dir() {
            fs::remove_dir_all(&path)?;
        } else {
            fs::remove_file(&path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::Write as _;

    fn skills_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "defter-curator-snap-{tag}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).unwrap();
        }
        let mut file = fs::File::create(path).unwrap();
        file.write_all(contents.as_bytes()).unwrap();
    }

    fn tree_contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            for entry in fs::read_dir(&current).unwrap() {
                let entry = entry.unwrap();
                let path = entry.path();
                if path.is_dir() {
                    // Skip the backups dir itself when comparing trees.
                    if path.file_name().and_then(|n| n.to_str()) == Some(BACKUPS_DIR) {
                        continue;
                    }
                    stack.push(path);
                } else {
                    out.push((
                        path.strip_prefix(dir).unwrap().to_path_buf(),
                        fs::read(&path).unwrap(),
                    ));
                }
            }
        }
        out.sort();
        out
    }

    fn seed_library(dir: &Path) {
        write(
            &dir.join("general").join("alpha").join("AGENT.md"),
            "---\nname: alpha\ndescription: First skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# alpha\n\nBody one.\n",
        );
        write(
            &dir.join("general").join("beta").join("AGENT.md"),
            "---\nname: beta\ndescription: Second skill\nversion: 2.1.0\norigin: user\nstatus: proposed\ncategory: general\nsource: user\n---\n\n# beta\n\nBody two.\n",
        );
        write(
            &dir.join(".archive").join("old").join("AGENT.md"),
            "---\nname: old\ndescription: Archived skill\nversion: 1.0.0\norigin: user\nstatus: archived\ncategory: general\nsource: user\n---\n\n# old\n\nArchived body.\n",
        );
    }

    #[test]
    fn snapshot_captures_live_and_archived_skills() {
        let dir = skills_dir("capture");
        seed_library(&dir);
        let snap = take_snapshot(&dir, "test run", "2026-12-08T01:00:00Z").unwrap();
        assert_eq!(snap.id, "2026-12-08T01-00-00Z");
        assert!(
            snap.dir
                .join(TREE_DIR)
                .join("general/alpha/AGENT.md")
                .exists()
        );
        assert!(
            snap.dir
                .join(TREE_DIR)
                .join(".archive/old/AGENT.md")
                .exists()
        );
        assert!(
            !snap.dir.join(TREE_DIR).join(BACKUPS_DIR).exists(),
            "snapshots never nest"
        );
        let names: Vec<&str> = snap.entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, vec!["alpha", "beta", "old"]);
        assert_eq!(snap.entries[0].sha256.len(), 64);
        // The manifest round-trips.
        let loaded = load_manifest(&dir, &snap.id).unwrap();
        assert_eq!(loaded.taken_at, "2026-12-08T01:00:00Z");
        assert_eq!(loaded.reason, "test run");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rollback_restores_the_tree_byte_identically() {
        let dir = skills_dir("rollback");
        seed_library(&dir);
        let before = tree_contents(&dir);
        let snap = take_snapshot(&dir, "before", "2026-12-08T01:00:00Z").unwrap();

        // Mutate: corrupt one file, delete another, add a third.
        write(
            &dir.join("general").join("alpha").join("AGENT.md"),
            "CORRUPTED",
        );
        fs::remove_file(dir.join("general").join("beta").join("AGENT.md")).unwrap();
        write(
            &dir.join("general").join("gamma").join("AGENT.md"),
            "---\nname: gamma\ndescription: New skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# gamma\n\nNew.\n",
        );

        let outcome = rollback(&dir, &snap.id, "2026-12-08T02:00:00Z").unwrap();
        assert_eq!(outcome.restored_from, snap.id);
        assert_ne!(outcome.safety_snapshot_id, snap.id);
        assert_eq!(
            tree_contents(&dir),
            before,
            "rollback must restore byte-identically"
        );
        // The rollback itself left a safety snapshot behind.
        let snaps = list_snapshots(&dir).unwrap();
        assert_eq!(snaps.len(), 2);
        assert!(
            snaps.iter().any(|s| s.id == outcome.safety_snapshot_id),
            "safety snapshot must be listed"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rollback_refuses_unknown_and_path_ids() {
        let dir = skills_dir("refuse");
        seed_library(&dir);
        assert!(matches!(
            rollback(&dir, "no-such-snapshot", "2026-12-08T01:00:00Z"),
            Err(CuratorError::Snapshot(_))
        ));
        assert!(matches!(
            rollback(&dir, "../escape", "2026-12-08T01:00:00Z"),
            Err(CuratorError::Snapshot(_))
        ));
        assert!(matches!(
            rollback(&dir, "", "2026-12-08T01:00:00Z"),
            Err(CuratorError::Snapshot(_))
        ));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn same_second_snapshots_get_unique_ids() {
        let dir = skills_dir("unique");
        seed_library(&dir);
        let first = take_snapshot(&dir, "one", "2026-12-08T01:00:00Z").unwrap();
        let second = take_snapshot(&dir, "two", "2026-12-08T01:00:00Z").unwrap();
        assert_ne!(first.id, second.id);
        assert_eq!(second.id, "2026-12-08T01-00-00Z-2");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn empty_library_lists_no_snapshots() {
        let dir = skills_dir("empty");
        assert!(list_snapshots(&dir).unwrap().is_empty());
        fs::remove_dir_all(&dir).ok();
    }
}
