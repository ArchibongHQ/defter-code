//! Per-turn diff review (plan §2.5; Phase 1 DoD §9.3).
//!
//! Every write produces a diff the user can review before it lands:
//! [`FileDiff`] carries the before/after contents of one file, and
//! [`DiffReview::render`] turns it into a human-readable unified diff
//! (3 lines of context, `--- a/<path>` / `+++ b/<path>` headers,
//! `/dev/null` for a created or deleted side) for the TUI/driver to show.
//! The review itself does not decide — the caller (TUI approval prompt or
//! driver `approved` flag) returns a [`ReviewOutcome`]; this module only
//! renders the diff and counts the changed lines, so the decision is
//! always attributable to the human or the calling agent, never to the
//! renderer.

use std::path::PathBuf;

/// The before/after contents of one file, for review before a write lands.
/// `old == None` means the file is being created; `new == None` means it
/// is being deleted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    /// Path shown in the diff header (project-relative when possible).
    pub path: PathBuf,
    /// Contents before the write (`None` = file did not exist).
    pub old: Option<String>,
    /// Contents after the write (`None` = file will be deleted).
    pub new: Option<String>,
}

impl FileDiff {
    /// Build from explicit before/after contents.
    pub fn new(path: impl Into<PathBuf>, old: Option<String>, new: Option<String>) -> Self {
        Self {
            path: path.into(),
            old,
            new,
        }
    }

    /// Both sides exist.
    pub fn from_contents(path: impl Into<PathBuf>, old: &str, new: &str) -> Self {
        Self::new(path, Some(old.to_string()), Some(new.to_string()))
    }

    /// A file being created (`old` is `None`).
    pub fn created(path: impl Into<PathBuf>, new: &str) -> Self {
        Self::new(path, None, Some(new.to_string()))
    }

    /// A file being deleted (`new` is `None`).
    pub fn deleted(path: impl Into<PathBuf>, old: &str) -> Self {
        Self::new(path, Some(old.to_string()), None)
    }

    /// True when the write would change nothing.
    pub fn is_empty(&self) -> bool {
        self.old == self.new
    }
}

/// The outcome of a diff review, decided by the TUI prompt or the driver
/// — never by the renderer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewOutcome {
    /// The write may land.
    Approved,
    /// The write must not land; the string is the reason shown to the user.
    Denied(String),
}

/// Counts of changed lines in a diff.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DiffSummary {
    /// Lines present only in `new`.
    pub added: usize,
    /// Lines present only in `old`.
    pub removed: usize,
}

/// Renders [`FileDiff`]s as unified diffs.
pub struct DiffReview;

impl DiffReview {
    /// Render one file diff as a human-readable unified diff, prefixed by
    /// a one-line `path: +N -M` summary. An unchanged file renders as a
    /// short "no changes" note, never an empty string.
    pub fn render(diff: &FileDiff) -> String {
        if diff.is_empty() {
            return format!("{}: no changes\n", diff.path.display());
        }
        let summary = Self::summarize(diff);
        let old_text = diff.old.as_deref().unwrap_or("");
        let new_text = diff.new.as_deref().unwrap_or("");
        let path = diff.path.display();
        let (old_header, new_header) = match (&diff.old, &diff.new) {
            (None, _) => ("--- /dev/null".to_string(), format!("+++ b/{path}")),
            (_, None) => (format!("--- a/{path}"), "+++ /dev/null".to_string()),
            _ => (format!("--- a/{path}"), format!("+++ b/{path}")),
        };
        let body = similar::TextDiff::from_lines(old_text, new_text)
            .unified_diff()
            .context_radius(3)
            .header(&old_header, &new_header)
            .to_string();
        format!(
            "{}: +{} -{}\n{}",
            diff.path.display(),
            summary.added,
            summary.removed,
            body
        )
    }

    /// Count added/removed lines in a diff.
    pub fn summarize(diff: &FileDiff) -> DiffSummary {
        let old_text = diff.old.as_deref().unwrap_or("");
        let new_text = diff.new.as_deref().unwrap_or("");
        let mut added = 0;
        let mut removed = 0;
        for change in similar::TextDiff::from_lines(old_text, new_text).iter_all_changes() {
            match change.tag() {
                similar::ChangeTag::Insert => added += 1,
                similar::ChangeTag::Delete => removed += 1,
                similar::ChangeTag::Equal => {}
            }
        }
        DiffSummary { added, removed }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn render_shows_added_and_removed_lines_with_headers() {
        let diff = FileDiff::from_contents(
            "src/main.rs",
            "fn main() {\n    println!(\"old\");\n}\n",
            "fn main() {\n    println!(\"new\");\n    println!(\"extra\");\n}\n",
        );
        let rendered = DiffReview::render(&diff);
        assert!(rendered.contains("src/main.rs: +2 -1"), "got:\n{rendered}");
        assert!(rendered.contains("--- a/src/main.rs"), "got:\n{rendered}");
        assert!(rendered.contains("+++ b/src/main.rs"), "got:\n{rendered}");
        assert!(
            rendered.contains("-    println!(\"old\");"),
            "got:\n{rendered}"
        );
        assert!(
            rendered.contains("+    println!(\"new\");"),
            "got:\n{rendered}"
        );
        assert!(
            rendered.contains("+    println!(\"extra\");"),
            "got:\n{rendered}"
        );
        assert!(
            rendered.contains(" fn main() {"),
            "context line missing:\n{rendered}"
        );
        let summary = DiffReview::summarize(&diff);
        assert_eq!(
            summary,
            DiffSummary {
                added: 2,
                removed: 1
            }
        );
    }

    #[test]
    fn render_created_file_uses_dev_null() {
        let diff = FileDiff::created("new.txt", "hello\n");
        let rendered = DiffReview::render(&diff);
        assert!(rendered.contains("--- /dev/null"), "got:\n{rendered}");
        assert!(rendered.contains("+++ b/new.txt"), "got:\n{rendered}");
        assert!(rendered.contains("+hello"), "got:\n{rendered}");
        assert_eq!(
            DiffReview::summarize(&diff),
            DiffSummary {
                added: 1,
                removed: 0
            }
        );
    }

    #[test]
    fn render_deleted_file_uses_dev_null() {
        let diff = FileDiff::deleted("old.txt", "bye\n");
        let rendered = DiffReview::render(&diff);
        assert!(rendered.contains("--- a/old.txt"), "got:\n{rendered}");
        assert!(rendered.contains("+++ /dev/null"), "got:\n{rendered}");
        assert!(rendered.contains("-bye"), "got:\n{rendered}");
        assert_eq!(
            DiffReview::summarize(&diff),
            DiffSummary {
                added: 0,
                removed: 1
            }
        );
    }

    #[test]
    fn render_unchanged_file_is_a_note_not_empty() {
        let diff = FileDiff::from_contents("same.txt", "x\n", "x\n");
        let rendered = DiffReview::render(&diff);
        assert!(rendered.contains("no changes"), "got:\n{rendered}");
        assert!(rendered.contains("same.txt"));
        assert_eq!(
            DiffReview::summarize(&diff),
            DiffSummary {
                added: 0,
                removed: 0
            }
        );
        assert!(diff.is_empty());
    }

    #[test]
    fn render_empty_to_content_and_back() {
        let diff = FileDiff::from_contents("empty.txt", "", "first\n");
        assert!(DiffReview::render(&diff).contains("+first"));
        let diff = FileDiff::from_contents("empty.txt", "first\n", "");
        assert!(DiffReview::render(&diff).contains("-first"));
    }
}
