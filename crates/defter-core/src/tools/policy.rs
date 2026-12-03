//! Small policy helpers still needed by the tools themselves.
//!
//! Slice 1.5 performed the swap deferred by slice 1.3 (see
//! `docs/contracts/05-permission-policy.md` §7.5): the approval gate in
//! `ToolRegistry::dispatch` is now `crate::safety::Policy::decide` over
//! the reconciled shipped default policy, and this module no longer
//! carries a decision stub. What remains here is what `bash` and
//! `search` still need directly:
//!
//! * [`is_secret_env_name`] — env scrubbing for child processes
//!   (plan §2.5): secret-shaped variable names never reach a tool child.
//! * [`glob_match`] — the minimal glob (`*` any run, `?` one char) the
//!   in-process code search uses for its `glob` file filter.
//!
//! The frozen destructive-command list, the secrets-file test, the
//! `Decision` enum, and the match-string extraction all live in
//! `crate::safety` now (contract `05-permission-policy.md`); do not
//! reintroduce a second decision implementation here.

/// Environment variable names that must never reach a child process
/// (plan §2.5: env scrubbed of secrets). A name is scrubbed when it
/// contains one of these substrings (case-insensitive).
pub const SECRET_ENV_SUBSTRINGS: &[&str] = &[
    "API_KEY",
    "TOKEN",
    "SECRET",
    "PASSWORD",
    "PASSWD",
    "AUTH",
    "CREDENTIAL",
    "PRIVATE_KEY",
];

/// True iff the env var name looks like it carries a secret.
///
/// A name is scrubbed when it contains one of the substrings above
/// (case-insensitive) or ends in `_KEY` — a bare `_KEY` suffix is
/// near-always a credential, while a bare `KEY` substring would also
/// catch innocent names.
pub fn is_secret_env_name(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    if upper.ends_with("_KEY") {
        return true;
    }
    SECRET_ENV_SUBSTRINGS.iter().any(|sub| upper.contains(sub))
}

/// Minimal glob matcher: `*` matches any run, `?` matches one character.
/// Used by the in-process code search for its `glob` file filter
/// (contract §2.3: patterns are globs, NOT regexes, in v1).
pub fn glob_match(pattern: &str, text: &str) -> bool {
    fn inner(p: &[u8], t: &[u8]) -> bool {
        if p.is_empty() {
            return t.is_empty();
        }
        match p[0] {
            b'*' => {
                // Collapse consecutive `*`, then try every split.
                let mut p = p;
                while !p.is_empty() && p[0] == b'*' {
                    p = &p[1..];
                }
                if p.is_empty() {
                    return true;
                }
                for i in 0..=t.len() {
                    if inner(p, &t[i..]) {
                        return true;
                    }
                }
                false
            }
            b'?' => !t.is_empty() && inner(&p[1..], &t[1..]),
            c => !t.is_empty() && t[0] == c && inner(&p[1..], &t[1..]),
        }
    }
    inner(pattern.as_bytes(), text.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glob_basics() {
        assert!(glob_match("*.env*", ".env"));
        assert!(glob_match("*.env*", ".env.local"));
        assert!(glob_match("rm -rf *", "rm -rf /tmp/x"));
        assert!(!glob_match("rm -rf *", "rm -r /tmp/x"));
        assert!(glob_match("git status*", "git status --short"));
        assert!(glob_match("src/**", "src/a/b.rs"));
        assert!(!glob_match("src/**", "other/a.rs"));
    }

    #[test]
    fn secret_env_names() {
        assert!(is_secret_env_name("DEFTER_API_KEY"));
        assert!(is_secret_env_name("GITHUB_TOKEN"));
        assert!(is_secret_env_name("MY_SECRET"));
        assert!(is_secret_env_name("DEFTER_TOOLS_TEST_SCRUB_KEY"));
        assert!(!is_secret_env_name("PATH"));
        assert!(!is_secret_env_name("HOME"));
        assert!(!is_secret_env_name("MONKEY_BUSINESS"));
    }
}
