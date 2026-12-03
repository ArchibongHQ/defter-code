//! Snapshots / rollback before writes (plan §2.5, §3.5; Phase 1 DoD §9.3).
//!
//! [`Snapshot::take`] copies a file (or a whole directory tree) into a
//! private backup directory under the system temp dir *before* a write
//! lands; [`rollback`] restores it byte-identically, or removes a file that
//! did not exist when the snapshot was taken. [`Snapshot::discard`] drops
//! the backup once the write is accepted.
//!
//! Limitations, stated plainly: symlinks are snapshotted by *content*
//! (rollback restores a regular file, not the link); permissions and
//! ownership are not preserved (content only); the backup lives on the
//! same filesystem as the temp dir, so it protects against a bad write,
//! not against disk loss. Snapshots are per-path and synchronous —
//! concurrent writers to the same path must serialise outside this module.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Process-wide counter that makes backup directories unique.
static SNAPSHOT_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A snapshot of one file or directory tree, taken before a write.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// The path that was snapshotted.
    original: PathBuf,
    /// Where the backup copy lives (inside a unique temp directory).
    backup: PathBuf,
    /// Did the path exist when the snapshot was taken?
    existed: bool,
    /// Was it a directory (rather than a file)?
    is_dir: bool,
}

impl Snapshot {
    /// Copy `path` into a fresh backup directory and return the snapshot.
    /// A path that does not exist snapshots fine (`existed() == false`);
    /// [`Snapshot::rollback`] then removes anything created at that path.
    pub fn take(path: &Path) -> io::Result<Self> {
        let backup_root = std::env::temp_dir().join("deftercode-snapshots");
        let unique = format!(
            "{}-{}",
            std::process::id(),
            SNAPSHOT_COUNTER.fetch_add(1, Ordering::SeqCst)
        );
        let backup_dir = backup_root.join(unique);
        fs::create_dir_all(&backup_dir)?;
        let backup = backup_dir.join(file_backup_name(path));
        match fs::symlink_metadata(path) {
            Ok(meta) => {
                if meta.is_dir() {
                    fs::create_dir_all(&backup)?;
                    copy_dir_recursive(path, &backup)?;
                    Ok(Self {
                        original: path.to_path_buf(),
                        backup,
                        existed: true,
                        is_dir: true,
                    })
                } else {
                    // Regular file (or symlink: copied by content — see the
                    // module docs; a symlink is restored as a regular file).
                    if let Some(parent) = backup.parent() {
                        fs::create_dir_all(parent)?;
                    }
                    fs::copy(path, &backup)?;
                    Ok(Self {
                        original: path.to_path_buf(),
                        backup,
                        existed: true,
                        is_dir: false,
                    })
                }
            }
            Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(Self {
                original: path.to_path_buf(),
                backup,
                existed: false,
                is_dir: false,
            }),
            Err(err) => Err(err),
        }
    }

    /// Restore the snapshotted state: copy the backup back over the
    /// current path (creating parent directories as needed), or — when the
    /// path did not exist at snapshot time — remove whatever is there now.
    /// The backup is kept, so rollback can be retried; call
    /// [`Snapshot::discard`] when the snapshot is no longer needed.
    pub fn rollback(&self) -> io::Result<()> {
        if !self.existed {
            return remove_if_exists(&self.original);
        }
        if self.is_dir {
            remove_if_exists(&self.original)?;
            fs::create_dir_all(&self.original)?;
            copy_dir_recursive(&self.backup, &self.original)
        } else {
            if let Some(parent) = self.original.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent)?;
            }
            fs::copy(&self.backup, &self.original)?;
            Ok(())
        }
    }

    /// Drop the backup copy. Call once the write the snapshot guarded has
    /// been accepted (or after a successful rollback).
    pub fn discard(self) -> io::Result<()> {
        if let Some(backup_dir) = self.backup.parent() {
            remove_if_exists(backup_dir)?;
        }
        Ok(())
    }

    /// The path that was snapshotted.
    pub fn original(&self) -> &Path {
        &self.original
    }

    /// Where the backup copy lives (for diagnostics; not for direct use).
    pub fn backup_path(&self) -> &Path {
        &self.backup
    }

    /// Did the path exist when the snapshot was taken?
    pub fn existed(&self) -> bool {
        self.existed
    }

    /// Was the snapshotted path a directory?
    pub fn is_dir(&self) -> bool {
        self.is_dir
    }
}

/// Restore `snapshot` (free-function form of [`Snapshot::rollback`]).
pub fn rollback(snapshot: &Snapshot) -> io::Result<()> {
    snapshot.rollback()
}

/// The leaf name used for the backup copy. Directories back up as `tree`;
/// files keep their own file name (falling back to `file` for odd paths).
fn file_backup_name(path: &Path) -> String {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => "tree".to_string(),
        _ => path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "file".to_string()),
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
            // Regular files and symlinks (followed) are copied by content.
            fs::copy(&src_path, &dst_path)?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write as _;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "deftercode-safety-snapshot-{}-{}",
            std::process::id(),
            name
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create test dir");
        dir
    }

    fn write(path: &Path, contents: &str) {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).expect("create parent");
        }
        let mut file = std::fs::File::create(path).expect("create file");
        file.write_all(contents.as_bytes()).expect("write file");
    }

    fn tree_contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut out = Vec::new();
        let mut stack = vec![dir.to_path_buf()];
        while let Some(current) = stack.pop() {
            for entry in std::fs::read_dir(&current).expect("read dir") {
                let entry = entry.expect("dir entry");
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else {
                    out.push((
                        path.strip_prefix(dir).expect("strip prefix").to_path_buf(),
                        std::fs::read(&path).expect("read file"),
                    ));
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn file_write_snapshot_corrupt_rollback_restores_byte_identical() {
        let dir = test_dir("file");
        let path = dir.join("notes.txt");
        write(&path, "original bytes\nline two\n");
        let snapshot = Snapshot::take(&path).expect("take snapshot");
        assert!(snapshot.existed());
        assert!(!snapshot.is_dir());

        write(&path, "CORRUPTED — this must not survive rollback\n");
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "CORRUPTED — this must not survive rollback\n"
        );

        rollback(&snapshot).expect("rollback");
        assert_eq!(
            std::fs::read(&path).expect("read after rollback"),
            b"original bytes\nline two\n"
        );
        snapshot.discard().expect("discard backup");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_snapshot_rollback_removes_created_file() {
        let dir = test_dir("missing");
        let path = dir.join("new.txt");
        let snapshot = Snapshot::take(&path).expect("take snapshot");
        assert!(!snapshot.existed());

        write(&path, "created after the snapshot\n");
        assert!(path.exists());

        snapshot.rollback().expect("rollback");
        assert!(
            !path.exists(),
            "rollback must remove a file that did not exist"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn directory_snapshot_rollback_restores_tree() {
        let dir = test_dir("dir");
        let tree = dir.join("tree");
        write(&tree.join("a.txt"), "aaa");
        write(&tree.join("sub/b.txt"), "bbb");
        let before = tree_contents(&tree);
        assert_eq!(before.len(), 2);

        let snapshot = Snapshot::take(&tree).expect("take snapshot");
        assert!(snapshot.is_dir());

        // Mutate: corrupt one file, delete another, add a third.
        write(&tree.join("a.txt"), "corrupted");
        std::fs::remove_file(tree.join("sub/b.txt")).expect("delete b");
        write(&tree.join("c.txt"), "added");

        snapshot.rollback().expect("rollback");
        assert_eq!(tree_contents(&tree), before);
        snapshot.discard().expect("discard backup");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn discard_removes_the_backup() {
        let dir = test_dir("discard");
        let path = dir.join("f.txt");
        write(&path, "data");
        let snapshot = Snapshot::take(&path).expect("take snapshot");
        let backup = snapshot.backup_path().to_path_buf();
        assert!(backup.exists());
        snapshot.discard().expect("discard");
        assert!(!backup.exists(), "backup must be gone after discard");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
