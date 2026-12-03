//! `search` tool (plan §2.5): in-process code search — `ignore` walker
//! (gitignore-aware) + `grep-searcher` (with `memchr`-powered binary
//! detection underneath). No process is spawned per search.

use std::io;
use std::path::Path;

use anyhow::{Result, anyhow};
use grep_regex::RegexMatcherBuilder;
use grep_searcher::{BinaryDetection, SearcherBuilder, Sink, SinkMatch};
use ignore::WalkBuilder;

use super::bounding::cap_text;
use super::policy::glob_match;

/// One collected match line.
#[derive(Debug, Clone)]
pub struct SearchHit {
    pub path: String,
    pub line_number: u64,
    pub line: String,
}

/// Outcome of a search run.
#[derive(Debug, Default)]
pub struct SearchOutcome {
    pub hits: Vec<SearchHit>,
    pub files_searched: usize,
    pub files_skipped: usize,
    pub total_matches: usize,
}

struct CollectingSink<'a> {
    outcome: &'a mut SearchOutcome,
    rel_path: String,
    max_results: usize,
}

impl Sink for CollectingSink<'_> {
    type Error = io::Error;

    fn matched(
        &mut self,
        _searcher: &grep_searcher::Searcher,
        mat: &SinkMatch<'_>,
    ) -> Result<bool, Self::Error> {
        // Multi-line search is off, so each match is exactly one line:
        // `bytes()` is that line (with terminator) and `line_number()`
        // is its 1-based number.
        if self.outcome.hits.len() >= self.max_results {
            return Ok(false);
        }
        self.outcome.total_matches += 1;
        let text = String::from_utf8_lossy(mat.bytes()).into_owned();
        self.outcome.hits.push(SearchHit {
            path: self.rel_path.clone(),
            line_number: mat.line_number().unwrap_or(0),
            line: text.trim_end_matches(['\n', '\r']).to_string(),
        });
        Ok(true)
    }
}

/// Search `pattern` under `root`.
///
/// * `literal` — treat the pattern as literal text (regex-escaped).
/// * `case_sensitive` — default false.
/// * `include_glob` — optional glob matched against the project-relative
///   path (e.g. `src/**`); files that do not match are skipped.
/// * `max_results` — cap on returned hits (default 100).
/// * Files larger than 2 MB are skipped (binary detection also quits on
///   NUL bytes).
pub fn search_files(
    root: &Path,
    pattern: &str,
    literal: bool,
    case_sensitive: bool,
    include_glob: Option<&str>,
    max_results: usize,
) -> Result<SearchOutcome> {
    if pattern.is_empty() {
        return Err(anyhow!("search pattern is required"));
    }
    let regex_pattern = if literal {
        regex::escape(pattern)
    } else {
        pattern.to_string()
    };
    let matcher = RegexMatcherBuilder::new()
        .case_insensitive(!case_sensitive)
        .build(&regex_pattern)
        .map_err(|e| anyhow!("invalid search pattern `{pattern}`: {e}"))?;
    let mut searcher = SearcherBuilder::new()
        .binary_detection(BinaryDetection::quit(0))
        .line_number(true)
        .build();

    let mut outcome = SearchOutcome::default();
    let walker = WalkBuilder::new(root)
        .standard_filters(true)
        .require_git(false)
        .follow_links(false)
        .build();
    for entry in walker {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => {
                outcome.files_skipped += 1;
                continue;
            }
        };
        let path = entry.path();
        if entry.file_type().map(|t| t.is_dir()).unwrap_or(false) {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .into_owned();
        if include_glob.is_some_and(|glob| !glob_match(glob, &rel)) {
            continue;
        }
        if entry.metadata().is_ok_and(|meta| meta.len() > 2_000_000) {
            outcome.files_skipped += 1;
            continue;
        }
        outcome.files_searched += 1;
        let sink = CollectingSink {
            outcome: &mut outcome,
            rel_path: rel,
            max_results,
        };
        // Per-file errors (unreadable file, etc.) skip that file instead
        // of aborting the whole search.
        if searcher.search_path(&matcher, path, sink).is_err() {
            outcome.files_skipped += 1;
        }
        if outcome.hits.len() >= max_results {
            break;
        }
    }
    Ok(outcome)
}

/// Render a [`SearchOutcome`] into bounded tool-result text.
pub fn render_search(outcome: &SearchOutcome, pattern: &str, max_bytes: usize) -> (String, bool) {
    let mut text = String::new();
    for hit in &outcome.hits {
        text.push_str(&format!("{}:{}: {}\n", hit.path, hit.line_number, hit.line));
    }
    if outcome.hits.is_empty() {
        text.push_str(&format!(
            "No matches for `{pattern}` ({} files searched",
            outcome.files_searched
        ));
    } else {
        text.push_str(&format!(
            "--\n{} match(es) shown ({} total), {} files searched",
            outcome.hits.len(),
            outcome.total_matches,
            outcome.files_searched
        ));
    }
    if outcome.files_skipped > 0 {
        text.push_str(&format!(", {} files skipped", outcome.files_skipped));
    }
    text.push('\n');
    let bounded = cap_text(&text, max_bytes);
    (bounded.text, bounded.truncated)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn fixture_repo() -> TempDir {
        let tmp = tempfile::tempdir().unwrap();
        std::fs::write(
            tmp.path().join("a.rs"),
            "fn main() {\n    let needle = 1;\n}\n",
        )
        .unwrap();
        std::fs::write(tmp.path().join("b.txt"), "nothing here\nneedle in text\n").unwrap();
        std::fs::write(tmp.path().join("ignored.log"), "needle in ignored file\n").unwrap();
        std::fs::write(tmp.path().join(".gitignore"), "ignored.log\n").unwrap();
        tmp
    }

    #[test]
    fn search_finds_matches_and_respects_gitignore() {
        let tmp = fixture_repo();
        let out = search_files(tmp.path(), "needle", false, false, None, 100).unwrap();
        assert_eq!(out.hits.len(), 2);
        assert!(out.hits.iter().all(|h| h.path != "ignored.log"));
        assert_eq!(out.hits[0].line_number, 2);
    }

    #[test]
    fn search_literal_escapes_regex() {
        let tmp = fixture_repo();
        let out = search_files(tmp.path(), "needle.", true, false, None, 100).unwrap();
        assert!(out.hits.is_empty());
    }

    #[test]
    fn search_include_glob_filters() {
        let tmp = fixture_repo();
        let out = search_files(tmp.path(), "needle", false, false, Some("*.rs"), 100).unwrap();
        assert_eq!(out.hits.len(), 1);
        assert_eq!(out.hits[0].path, "a.rs");
    }

    #[test]
    fn search_case_sensitive() {
        let tmp = fixture_repo();
        let out = search_files(tmp.path(), "NEEDLE", false, true, None, 100).unwrap();
        assert!(out.hits.is_empty());
        let out = search_files(tmp.path(), "NEEDLE", false, false, None, 100).unwrap();
        assert_eq!(out.hits.len(), 2);
    }

    #[test]
    fn search_invalid_regex_errors() {
        let tmp = fixture_repo();
        assert!(search_files(tmp.path(), "(", false, false, None, 100).is_err());
    }

    #[test]
    fn search_max_results_caps() {
        let tmp = fixture_repo();
        let out = search_files(tmp.path(), "needle", false, false, None, 1).unwrap();
        assert_eq!(out.hits.len(), 1);
    }
}
