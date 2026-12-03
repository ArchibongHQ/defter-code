//! `read` / `write` / `edit` tools (plan §2.5): `tokio::fs` + `ropey`
//! for patches, `similar` for unified diffs.
//!
//! Rules enforced here:
//! * Every path is resolved inside the project root — absolute paths
//!   outside it and `..` escapes are rejected.
//! * `edit` is an exact/fuzzy-match patch, never a whole-file rewrite:
//!   the matched byte range is spliced through a `ropey::Rope`.
//! * Every `write`/`edit` takes a snapshot of the previous content
//!   first (for review/undo — slice 1.7's rollback consumes these) and
//!   returns the unified diff of the change.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result, anyhow};
use ropey::Rope;
use similar::{ChangeTag, TextDiff};

use super::bounding::{DEFAULT_MAX_OUTPUT_BYTES, cap_text};

/// Directory (under the project root) holding pre-write snapshots.
pub const SNAPSHOT_DIR: &str = ".deftercode/snapshots";

/// A pre-write snapshot: the previous content of one path, kept on disk
/// so a write can be reviewed and rolled back.
#[derive(Debug, Clone)]
pub struct Snapshot {
    /// The file that was (or will be) written.
    pub path: PathBuf,
    /// Where the previous content lives (`None` when the file is new).
    pub snapshot_path: Option<PathBuf>,
    /// `true` when the file existed before the write.
    pub existed: bool,
}

impl Snapshot {
    /// Take a snapshot of `path` (inside `project_root`). The snapshot
    /// file is written under `<project_root>/.deftercode/snapshots/` and
    /// named with a timestamp plus a sanitised form of the relative path.
    pub fn take(project_root: &Path, path: &Path) -> Result<Snapshot> {
        let existed = path.exists();
        if !existed {
            return Ok(Snapshot {
                path: path.to_path_buf(),
                snapshot_path: None,
                existed: false,
            });
        }
        let dir = project_root.join(SNAPSHOT_DIR);
        std::fs::create_dir_all(&dir).context("creating snapshot dir")?;
        let rel = path
            .strip_prefix(project_root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace(['/', '\\'], "__");
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let snapshot_path = dir.join(format!("{nanos}_{rel}.snap"));
        std::fs::copy(path, &snapshot_path).context("copying file for snapshot")?;
        Ok(Snapshot {
            path: path.to_path_buf(),
            snapshot_path: Some(snapshot_path),
            existed: true,
        })
    }

    /// Restore the snapshotted content (or delete the file when it did
    /// not exist before). Used by slice 1.7's rollback.
    pub fn rollback(&self) -> Result<()> {
        match &self.snapshot_path {
            Some(snap) => {
                std::fs::copy(snap, &self.path).context("restoring snapshot")?;
            }
            None => {
                let _ = std::fs::remove_file(&self.path);
            }
        }
        Ok(())
    }
}

/// Resolve a tool-supplied path against the project root. Relative paths
/// are relative to `cwd` (already pinned inside the project); absolute
/// paths must already be inside the root. Rejects escapes.
pub fn resolve_path(project_root: &Path, cwd: &Path, raw: &str) -> Result<PathBuf> {
    if raw.is_empty() {
        return Err(anyhow!("path is required"));
    }
    let candidate = if Path::new(raw).is_absolute() {
        PathBuf::from(raw)
    } else {
        cwd.join(raw)
    };
    let root = std::fs::canonicalize(project_root).unwrap_or_else(|_| project_root.to_path_buf());
    // Canonicalize what exists; for a not-yet-existing file, resolve via
    // the nearest existing ancestor and check the remaining components
    // do not climb out with `..`.
    let mut probe = candidate.as_path();
    let mut suffix: Vec<std::ffi::OsString> = Vec::new();
    let canon_base = loop {
        match std::fs::canonicalize(probe) {
            Ok(c) => break c,
            Err(_) => match probe.parent() {
                Some(parent) if parent != probe => {
                    if let Some(name) = probe.file_name() {
                        suffix.push(name.to_os_string());
                    }
                    probe = parent;
                }
                _ => return Err(anyhow!("path `{raw}` cannot be resolved")),
            },
        }
    };
    // `suffix` was collected leaf-first; replay it in order.
    let mut resolved = canon_base;
    for name in suffix.iter().rev() {
        if name.as_os_str() == ".." {
            if !resolved.pop() {
                return Err(anyhow!("path `{raw}` escapes the project"));
            }
        } else {
            resolved.push(name);
        }
    }
    if !resolved.starts_with(&root) {
        return Err(anyhow!("path `{raw}` is outside the project"));
    }
    Ok(resolved)
}

/// Read a file, optionally restricted to a line window (1-based
/// `line_offset`, `line_limit`). Output is bounded per plan §2.5.
pub async fn read_file(
    path: &Path,
    line_offset: Option<usize>,
    line_limit: Option<usize>,
    max_bytes: usize,
) -> Result<(String, bool, u64, usize)> {
    let bytes = tokio::fs::read(path)
        .await
        .with_context(|| format!("reading {}", path.display()))?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    let total_lines = text.lines().count();
    let windowed = match (line_offset, line_limit) {
        (None, None) => text,
        (offset, limit) => {
            let start = offset.unwrap_or(1).saturating_sub(1);
            let lines: Vec<&str> = text.lines().collect();
            let end = match limit {
                Some(n) => (start + n).min(lines.len()),
                None => lines.len(),
            };
            let start = start.min(lines.len());
            lines[start..end].join("\n")
        }
    };
    let bounded = cap_text(&windowed, max_bytes);
    Ok((
        bounded.text,
        bounded.truncated,
        bounded.truncated_bytes,
        total_lines,
    ))
}

/// Write a whole file (creating parent directories inside the project).
/// Returns the unified diff of the change plus the snapshot taken.
pub async fn write_file(
    project_root: &Path,
    path: &Path,
    content: &str,
) -> Result<(String, Snapshot)> {
    let old = if path.exists() {
        tokio::fs::read_to_string(path).await.unwrap_or_default()
    } else {
        String::new()
    };
    let snapshot = Snapshot::take(project_root, path)?;
    if let Some(parent) = path.parent() {
        tokio::fs::create_dir_all(parent)
            .await
            .with_context(|| format!("creating parent dir for {}", path.display()))?;
    }
    tokio::fs::write(path, content)
        .await
        .with_context(|| format!("writing {}", path.display()))?;
    let diff = unified_diff(path, &old, content);
    Ok((diff, snapshot))
}

/// Where an `edit` match came from (reported in the result for honesty).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchKind {
    Exact,
    /// Case-insensitive exact match.
    CaseInsensitive,
    /// Whitespace-insensitive line match.
    FuzzyLines,
}

/// Apply a patch to a file: find `old_text` (exact, then
/// case-insensitive, then trimmed-line fuzzy) and splice `new_text` in
/// through a rope. Returns the diff, the snapshot, and how it matched.
pub async fn edit_file(
    project_root: &Path,
    path: &Path,
    old_text: &str,
    new_text: &str,
    replace_all: bool,
) -> Result<(String, Snapshot, MatchKind)> {
    if old_text.is_empty() {
        return Err(anyhow!("`old_text` must not be empty"));
    }
    let original = tokio::fs::read_to_string(path)
        .await
        .with_context(|| format!("reading {}", path.display()))?;
    let (ranges, kind) = find_patch_ranges(&original, old_text)?;
    if ranges.is_empty() {
        return Err(anyhow!(
            "no match for `old_text` in {} (tried exact, case-insensitive, and whitespace-insensitive line match)",
            path.display()
        ));
    }
    if ranges.len() > 1 && !replace_all {
        return Err(anyhow!(
            "`old_text` matches {} times in {}; pass `replace_all: true` or make it unique",
            ranges.len(),
            path.display()
        ));
    }
    let snapshot = Snapshot::take(project_root, path)?;
    let mut rope = Rope::from_str(&original);
    // Splice last-first so earlier byte offsets stay valid.
    for (start, end) in ranges.iter().rev() {
        rope.remove(*start..*end);
        rope.insert(*start, new_text);
    }
    let updated = rope.to_string();
    tokio::fs::write(path, updated.as_bytes())
        .await
        .with_context(|| format!("writing {}", path.display()))?;
    let diff = unified_diff(path, &original, &updated);
    Ok((diff, snapshot, kind))
}

/// Find the byte ranges of `old_text` in `text`, trying exact, then
/// case-insensitive, then trimmed-line fuzzy matching.
fn find_patch_ranges(text: &str, old_text: &str) -> Result<(Vec<(usize, usize)>, MatchKind)> {
    let exact = find_all(text, old_text);
    if !exact.is_empty() {
        return Ok((exact, MatchKind::Exact));
    }
    let lowered_text = text.to_lowercase();
    let lowered_old = old_text.to_lowercase();
    let ci = find_all(&lowered_text, &lowered_old);
    if !ci.is_empty() {
        return Ok((ci, MatchKind::CaseInsensitive));
    }
    // Fuzzy: contiguous lines whose trimmed forms equal the trimmed
    // `old_text` lines. Only for multi-line or single-line blocks where
    // the line structure is preserved.
    let old_lines: Vec<&str> = old_text.lines().map(str::trim).collect();
    if old_lines.is_empty() || old_lines.iter().any(|l| l.is_empty()) {
        return Ok((Vec::new(), MatchKind::Exact));
    }
    let lines: Vec<&str> = text.lines().collect();
    let mut ranges = Vec::new();
    // Byte offset of each line start, computed from the raw text so
    // CRLF endings and a missing final newline stay exact.
    let mut offsets: Vec<usize> = Vec::with_capacity(lines.len() + 1);
    let mut pos = 0usize;
    for chunk in text.split_inclusive('\n') {
        offsets.push(pos);
        pos += chunk.len();
    }
    offsets.push(pos);
    for start_line in 0..lines.len() {
        if start_line + old_lines.len() > lines.len() {
            break;
        }
        let matches = (0..old_lines.len()).all(|i| lines[start_line + i].trim() == old_lines[i]);
        if matches {
            let start = offsets[start_line];
            let end_line = start_line + old_lines.len() - 1;
            let mut end = offsets[end_line] + lines[end_line].len();
            // Include the trailing newline of the last line when present.
            if end < text.len() && text.as_bytes().get(end) == Some(&b'\n') {
                end += 1;
            }
            ranges.push((start, end));
        }
    }
    Ok((ranges, MatchKind::FuzzyLines))
}

fn find_all(haystack: &str, needle: &str) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut from = 0;
    while let Some(idx) = haystack[from..].find(needle) {
        let start = from + idx;
        out.push((start, start + needle.len()));
        from = start + needle.len().max(1);
    }
    out
}

/// Unified diff of `old` → `new`, with the file path as the header.
pub fn unified_diff(path: &Path, old: &str, new: &str) -> String {
    let diff = TextDiff::from_lines(old, new);
    let rendered = diff
        .unified_diff()
        .header(
            &format!("a/{}", path.display()),
            &format!("b/{}", path.display()),
        )
        .to_string();
    if rendered.is_empty() {
        return "(no changes)".to_string();
    }
    // Keep the diff itself bounded; a huge diff is summarised, not dumped.
    let bounded = cap_text(&rendered, DEFAULT_MAX_OUTPUT_BYTES);
    bounded.text
}

/// One-line summary of a `similar` diff (added/removed line counts).
pub fn diff_summary(old: &str, new: &str) -> (usize, usize) {
    let diff = TextDiff::from_lines(old, new);
    let mut added = 0;
    let mut removed = 0;
    for change in diff.iter_all_changes() {
        match change.tag() {
            ChangeTag::Insert => added += 1,
            ChangeTag::Delete => removed += 1,
            ChangeTag::Equal => {}
        }
    }
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn root() -> TempDir {
        tempfile::tempdir().unwrap()
    }

    #[test]
    fn resolve_rejects_escape() {
        let tmp = root();
        let root_path = tmp.path();
        let cwd = root_path.join("sub");
        std::fs::create_dir_all(&cwd).unwrap();
        // `..` from a subdirectory stays inside the project — that is
        // allowed; only escaping the project root is rejected.
        assert!(resolve_path(root_path, &cwd, "../secret.txt").is_ok());
        assert!(resolve_path(root_path, &cwd, "../../secret.txt").is_err());
        assert!(resolve_path(root_path, &cwd, "/etc/passwd").is_err());
        let ok = resolve_path(root_path, &cwd, "file.txt").unwrap();
        assert!(ok.starts_with(root_path));
    }

    #[tokio::test]
    async fn write_then_read_round_trips_with_diff() {
        let tmp = root();
        let path = tmp.path().join("a.txt");
        let (diff, snap) = write_file(tmp.path(), &path, "hello\n").await.unwrap();
        assert!(!snap.existed);
        assert!(diff.contains("+hello"));
        let (text, truncated, _, lines) = read_file(&path, None, None, 200_000).await.unwrap();
        assert_eq!(text, "hello\n");
        assert!(!truncated);
        assert_eq!(lines, 1);
    }

    #[tokio::test]
    async fn edit_exact_patch_and_snapshot_rollback() {
        let tmp = root();
        let path = tmp.path().join("a.txt");
        write_file(tmp.path(), &path, "one\ntwo\nthree\n")
            .await
            .unwrap();
        let (diff, snap, kind) = edit_file(tmp.path(), &path, "two", "TWO", false)
            .await
            .unwrap();
        assert_eq!(kind, MatchKind::Exact);
        assert!(diff.contains("-two"));
        assert!(diff.contains("+TWO"));
        let after = std::fs::read_to_string(&path).unwrap();
        assert_eq!(after, "one\nTWO\nthree\n");
        snap.rollback().unwrap();
        let restored = std::fs::read_to_string(&path).unwrap();
        assert_eq!(restored, "one\ntwo\nthree\n");
    }

    #[tokio::test]
    async fn edit_fuzzy_line_match() {
        let tmp = root();
        let path = tmp.path().join("a.txt");
        write_file(tmp.path(), &path, "fn main() {\n    println!(\"x\");\n}\n")
            .await
            .unwrap();
        // Tab indent: no exact or case-insensitive match (file uses
        // spaces), so the whitespace-insensitive line match must fire.
        let (_, _, kind) = edit_file(
            tmp.path(),
            &path,
            "\tprintln!(\"x\");",
            "println!(\"y\");",
            false,
        )
        .await
        .unwrap();
        assert_eq!(kind, MatchKind::FuzzyLines);
        let after = std::fs::read_to_string(&path).unwrap();
        assert!(after.contains("println!(\"y\");"));
    }

    #[tokio::test]
    async fn edit_ambiguous_without_replace_all_errors() {
        let tmp = root();
        let path = tmp.path().join("a.txt");
        write_file(tmp.path(), &path, "x\nx\n").await.unwrap();
        let err = edit_file(tmp.path(), &path, "x", "y", false)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("matches 2 times"));
    }

    #[tokio::test]
    async fn edit_missing_text_errors() {
        let tmp = root();
        let path = tmp.path().join("a.txt");
        write_file(tmp.path(), &path, "hello\n").await.unwrap();
        let err = edit_file(tmp.path(), &path, "goodbye", "x", false)
            .await
            .unwrap_err();
        assert!(err.to_string().contains("no match"));
    }

    #[test]
    fn diff_summary_counts() {
        let (added, removed) = diff_summary("a\nb\n", "a\nc\nd\n");
        assert_eq!((added, removed), (2, 1));
    }
}
