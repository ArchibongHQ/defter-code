//! Diff review view: render a unified diff for a pending write
//! (plan §2.5 / §5 slice 1.2). Uses the `similar` crate; the diff is
//! computed from the pre-write snapshot (`old`) and the proposed content
//! (`new`). No file is touched here — this is display only; approval
//! and application belong to the caller (safety slice 1.7).

use similar::{ChangeTag, TextDiff};

/// One rendered diff line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiffLine {
    /// '+', '-', or ' '.
    pub tag: char,
    pub text: String,
}

/// Compute a unified diff (no `---`/`+++` headers, no hunk headers — the
/// view shows the file path in its own title line instead).
pub fn unified_diff(old: &str, new: &str) -> Vec<DiffLine> {
    TextDiff::from_lines(old, new)
        .iter_all_changes()
        .map(|change| {
            let tag = match change.tag() {
                ChangeTag::Delete => '-',
                ChangeTag::Insert => '+',
                ChangeTag::Equal => ' ',
            };
            DiffLine {
                tag,
                text: change.value().trim_end_matches('\n').to_string(),
            }
        })
        .collect()
}

/// The same diff as plain text, one `+`/`-`/` ` line per change.
pub fn unified_diff_text(old: &str, new: &str) -> String {
    unified_diff(old, new)
        .iter()
        .map(|l| format!("{} {}", l.tag, l.text))
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn diff_marks_add_delete_and_context() {
        let lines = unified_diff("a\nb\nc\n", "a\nB\nc\nd\n");
        assert!(lines.iter().any(|l| l.tag == '-' && l.text == "b"));
        assert!(lines.iter().any(|l| l.tag == '+' && l.text == "B"));
        assert!(lines.iter().any(|l| l.tag == '+' && l.text == "d"));
        assert!(lines.iter().any(|l| l.tag == ' ' && l.text == "a"));
    }

    #[test]
    fn identical_files_produce_context_only() {
        let lines = unified_diff("x\ny\n", "x\ny\n");
        assert!(!lines.is_empty());
        assert!(lines.iter().all(|l| l.tag == ' '));
    }

    #[test]
    fn empty_old_is_all_insertions() {
        let lines = unified_diff("", "new\n");
        assert!(lines.iter().all(|l| l.tag == '+'));
    }
}
