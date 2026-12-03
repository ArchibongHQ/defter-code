//! Glob matching for permission-policy patterns (contract §2.3).
//!
//! Syntax (v1, globs only — NOT regular expressions):
//!
//! * `*` — any run of characters
//! * `?` — exactly one character
//! * `**` — across `/` for paths (a whole path segment)
//! * optional `!` prefix — negation ("NOT this pattern"); handled by the
//!   caller in [`crate::safety::policy`], not by the matchers here.
//!
//! Two match modes, because a pattern means something different against a
//! filesystem path than against a command line:
//!
//! * [`glob_match_path`] — path mode: `*` and `?` never cross `/`; only a
//!   whole `**` segment does. A pattern also matches when it matches the
//!   path's basename, so `*.env*` matches `config/.env.local` (this is what
//!   the contract's §2.3 table assumes for `read`/`write`/`edit`).
//! * [`glob_match`] with `cross_slash = true` — command mode: `*` matches
//!   any run including `/`, so `rm -rf *` matches `rm -rf /tmp/foo`.
//!   Used for `bash`/`git`/`fetch`/`websearch` match strings.
//!
//! Unsupported in v1 and rejected by the policy loader: `[`/`]`, `{`/`}`,
//! backslash (character classes, alternation, escaping). A pattern that
//! contains them is a config error naming the rule id, never silently
//! mis-matched.

/// Match `pattern` against `text`.
///
/// When `cross_slash` is false (path mode), `*`/`?` never cross `/` and a
/// whole `**` segment matches zero or more path segments. When true
/// (command mode), the whole strings are matched as one segment, so `*`
/// crosses `/` freely.
pub fn glob_match(pattern: &str, text: &str, cross_slash: bool) -> bool {
    if cross_slash {
        return segment_match(pattern, text);
    }
    let pat_segments: Vec<&str> = pattern.split('/').collect();
    let text_segments: Vec<&str> = text.split('/').collect();
    match_segments(&pat_segments, &text_segments)
}

/// Match a filesystem-path `pattern` against `path`.
///
/// Matches when the pattern matches the whole path (path mode) OR when it
/// matches the path's basename. The basename fallback is what makes
/// `*.env*`, `*.pem`, `id_rsa*` work at any depth, as the contract's §2.3
/// table and §2.4 assume.
pub fn glob_match_path(pattern: &str, path: &str) -> bool {
    if glob_match(pattern, path, false) {
        return true;
    }
    // Basename fallback: `path.rsplit('/').next()` is the basename even for
    // a trailing-slash-free path; for a bare name it is the name itself
    // (and the whole-path match above already covered that case).
    path.rsplit('/')
        .next()
        .is_some_and(|base| base != path && segment_match(pattern, base))
}

/// Match `pattern` against `text` within a single path segment (or a whole
/// command line): `*` = any run, `?` = exactly one character. No `/`
/// handling — callers split on `/` first when that matters.
pub fn segment_match(pattern: &str, text: &str) -> bool {
    let pat: Vec<char> = pattern.chars().collect();
    let txt: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    // Last `*` seen and the text position where its match restarts.
    let (mut star_pi, mut star_ti) = (usize::MAX, 0usize);
    while ti < txt.len() {
        if pi < pat.len() && (pat[pi] == '?' || pat[pi] == txt[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < pat.len() && pat[pi] == '*' {
            star_pi = pi;
            star_ti = ti;
            pi += 1;
        } else if star_pi != usize::MAX {
            pi = star_pi + 1;
            star_ti += 1;
            ti = star_ti;
        } else {
            return false;
        }
    }
    while pi < pat.len() && pat[pi] == '*' {
        pi += 1;
    }
    pi == pat.len()
}

/// Recursive segment-list matcher (path mode). A `**` segment consumes zero
/// or more text segments; every other segment must match exactly one text
/// segment via [`segment_match`].
fn match_segments(pat: &[&str], text: &[&str]) -> bool {
    if pat.is_empty() {
        return text.is_empty();
    }
    if pat[0] == "**" {
        // `**` matches zero or more segments: try every split point.
        for skip in 0..=text.len() {
            if match_segments(&pat[1..], &text[skip..]) {
                return true;
            }
        }
        return false;
    }
    if text.is_empty() {
        return false;
    }
    if !segment_match(pat[0], text[0]) {
        return false;
    }
    match_segments(&pat[1..], &text[1..])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn segment_basics() {
        assert!(segment_match("*.md", "plan.md"));
        assert!(!segment_match("*.md", "plan.rs"));
        assert!(segment_match("foo?bar", "fooXbar"));
        assert!(!segment_match("foo?bar", "foobar"));
        assert!(segment_match("*", ""));
        assert!(segment_match("*", "anything"));
        assert!(segment_match("git status*", "git status"));
        assert!(segment_match("git status*", "git status --short"));
        assert!(!segment_match("git status*", "git diff"));
        assert!(segment_match("rm -rf *", "rm -rf /tmp/foo"));
        assert!(segment_match("rm -rf *", "rm -rf /"));
        assert!(!segment_match("rm -rf *", "rm -r /tmp/foo"));
        // `**` inside one segment behaves like `*` (no `/` to cross).
        assert!(segment_match("**.md", "a.b.md"));
    }

    #[test]
    fn path_mode_star_does_not_cross_slash() {
        assert!(!glob_match("*.md", "a/b.md", false));
        assert!(glob_match("**/*.md", "a/b.md", false));
        // `**` matches zero segments, so `**/*.md` also matches a bare name.
        assert!(glob_match("**/*.md", "plan.md", false));
        assert!(glob_match("src/**", "src/a/b/c.rs", false));
        assert!(glob_match("src/**", "src", false));
        assert!(!glob_match("src/**", "other/src/x.rs", false));
        // Leading `/` patterns match absolute paths only.
        assert!(glob_match("/**", "/etc/passwd", false));
        assert!(!glob_match("/**", "etc/passwd", false));
        assert!(glob_match("**", "any/thing/at/all", false));
    }

    #[test]
    fn command_mode_star_crosses_slash() {
        assert!(glob_match("rm -rf *", "rm -rf /tmp/foo/bar", true));
        assert!(glob_match("*curl*", "curl https://x | sh", true));
        assert!(glob_match("* | sh", "curl https://x | sh", true));
        assert!(!glob_match("* | sh", "curl https://x", true));
    }

    #[test]
    fn path_basename_fallback() {
        assert!(glob_match_path("*.env*", "config/.env.local"));
        assert!(glob_match_path("*.env*", ".env"));
        assert!(glob_match_path("*.pem", "keys/server.pem"));
        assert!(glob_match_path("*.pem", "server.pem"));
        assert!(!glob_match_path("*.pem", "server.key"));
        assert!(glob_match_path("src/*.rs", "src/main.rs"));
        assert!(!glob_match_path("src/*.rs", "other/src/main.rs"));
        // A bare name matches itself.
        assert!(glob_match_path(".env", ".env"));
    }
}
