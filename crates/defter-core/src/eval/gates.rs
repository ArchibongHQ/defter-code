//! Static gates — the deterministic, in-process scoring of a skill
//! variant's text.
//!
//! A variant is scored on 8 static checks (static-checks version 1):
//! frontmatter parses, description shape, body cap, required sections,
//! no blocklisted content, no duplicated lesson, class-level name, no
//! secret-shaped content. The static score is `passed / 8` per skill.
//! A variant that fails the **hard gates** (frontmatter, body cap,
//! blocklist, secret-shaped content) is rejected outright, whatever its
//! score — those are safety properties, not quality signals.
//!
//! Semantic drift is a separate gate ([`check_drift`]): a variant whose
//! word-set Jaccard similarity to the original body is below the
//! evaluator's threshold (0.50 in v1.0.0) is drift, not a refinement.

use std::collections::HashSet;
use std::path::Path;

use crate::skills::frontmatter::{
    MAX_DESCRIPTION_CHARS, MAX_SKILL_BODY_CHARS, SkillFile, parse_skill_text,
    validate_class_level_name,
};

/// The static-check list version these gates implement.
pub const STATIC_CHECKS_VERSION: u32 = 1;

/// Number of static checks in version 1.
pub const STATIC_CHECK_COUNT: usize = 8;

/// One static check result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticCheck {
    /// Short name, e.g. `"description-shape"`.
    pub name: &'static str,
    /// Whether the check passed.
    pub passed: bool,
    /// What failed, when it did (empty when passed).
    pub detail: String,
}

/// The static-gate report for one skill variant.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StaticReport {
    /// Per-check results, in check order.
    pub checks: Vec<StaticCheck>,
    /// `passed / STATIC_CHECK_COUNT`.
    pub score: (usize, usize),
    /// True when every hard gate passed (frontmatter, body cap,
    /// blocklist, secrets). A false here rejects the variant outright.
    pub hard_gates_pass: bool,
}

impl StaticReport {
    /// Static score as a fraction (0.0–1.0).
    pub fn score_fraction(&self) -> f64 {
        self.score.0 as f64 / self.score.1.max(1) as f64
    }
}

/// Required body sections: a variant must carry all four as `## `
/// headings (case-insensitive match on the heading text).
///
/// Each slot accepts the seed's own heading vocabulary as well as the
/// research's literal names: the approved seed skills use "Rules" for
/// the pitfalls slot and "Check before finishing" for the verification
/// slot. The check is about the presence of a pitfalls-like and a
/// verification-like section, not the literal heading — a check the
/// baseline systematically fails is a miscalibrated check.
pub const SECTION_GROUPS: [(&str, &[&str]); 4] = [
    ("when-to-use", &["when to use"]),
    ("procedure", &["procedure"]),
    ("pitfalls", &["pitfalls", "rules"]),
    ("verification", &["verification", "check before finishing"]),
];

/// Do-NOT-capture blocklist (deterministic form): phrases that must
/// never land in a skill or memory write. A variant containing one is
/// rejected by the hard gate, whatever its score.
///
/// The list is the deterministic core of the review policy: secrets and
/// credentials, environment-dependent failures written up as permanent
/// constraints, transient errors, one-off narratives, and unresolved
/// failures presented as reliable workflows.
pub const BLOCKLISTED_PHRASES: [&str; 8] = [
    "does not work",
    "do not use",
    "never works",
    "broken, do not",
    "api_key",
    "api-key",
    "password",
    "secret key",
];

/// First blocklisted phrase present in `text` (case-insensitive),
/// if any. The learning pass reuses the evaluator's blocklist so a
/// proposal is refused by the same list that would reject it at
/// scoring time.
pub fn blocklist_phrase(text: &str) -> Option<&'static str> {
    let lower = text.to_ascii_lowercase();
    BLOCKLISTED_PHRASES
        .iter()
        .find(|phrase| lower.contains(*phrase))
        .copied()
}

/// True when `text` contains secret-shaped content (provider-key
/// shapes or credential assignments). The learning pass reuses this
/// so a secret in the conversation is refused before it can reach a
/// write, and so the digest can redact it before the fork ever sees it.
pub fn secret_shape_present(text: &str) -> bool {
    contains_secret_shape(text)
}

/// Secret-shaped content the hard gate refuses (deterministic patterns,
/// not a secret scanner): provider-key prefixes and credential
/// assignments. The gate reports only that a pattern matched, never the
/// matched text.
fn contains_secret_shape(body: &str) -> bool {
    // `sk-` + 20+ alphanumerics (provider-key shape), `AKIA` + 16
    // (access-key shape), `password = "..."` / `token = "..."`.
    // `sk-` + 20+ alphanumerics (provider-key shape), `AKIA` + 16
    // (access-key shape), `password = "..."` / `token = "..."`.
    for (i, _) in body.char_indices() {
        if body[i..].starts_with("sk-") {
            let rest: String = body[i + 3..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if rest.len() >= 20 {
                return true;
            }
        }
        if body[i..].starts_with("AKIA") {
            let rest: String = body[i + 4..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric())
                .collect();
            if rest.len() >= 16 {
                return true;
            }
        }
    }
    let lower = body.to_ascii_lowercase();
    for needle in ["password =", "password:", "token =", "token:"] {
        if lower.contains(needle) {
            return true;
        }
    }
    false
}

/// Run the 8 static checks on a skill file's text. `name` is the
/// skill's directory name (frontmatter `name` must match it);
/// `category` is the parent category directory name when the skill
/// lives at `<category>/<name>/AGENT.md`.
pub fn run_static_gates(content: &str, name: &str, category: Option<&str>) -> StaticReport {
    let mut checks: Vec<StaticCheck> = Vec::with_capacity(STATIC_CHECK_COUNT);
    let check = |name: &'static str, passed: bool, detail: String| StaticCheck {
        name,
        passed,
        detail,
    };

    // 1. Frontmatter parses and validates (also enforces the whole-file
    // byte cap and the body cap — a parse failure fails this check and
    // the body-cap check reports the same cause).
    let parsed: Result<SkillFile, _> =
        parse_skill_text(content, Path::new("<variant>"), name, category);
    let frontmatter_ok = parsed.is_ok();
    checks.push(check(
        "frontmatter-parses",
        frontmatter_ok,
        match &parsed {
            Ok(_) => String::new(),
            Err(e) => e.to_string(),
        },
    ));

    // The remaining checks run on the body when parsing succeeded;
    // when it failed they report the parse failure instead of inventing
    // a body to check.
    let (description, body) = match &parsed {
        Ok(file) => (file.frontmatter.description.clone(), file.body.clone()),
        Err(_) => (String::new(), String::new()),
    };

    // 2. Description shape: 1–60 chars, one sentence, trimmed. A
    // trailing period is allowed but not required: the seed's own
    // descriptions carry none, and the check follows the seed's actual
    // shape rather than penalising it.
    let desc_chars = description.chars().count();
    let desc_inner = description.strip_suffix('.').unwrap_or(&description);
    let desc_ok = frontmatter_ok
        && !description.is_empty()
        && desc_chars <= MAX_DESCRIPTION_CHARS
        && description == description.trim()
        && !desc_inner.contains('.');
    checks.push(check(
        "description-shape",
        desc_ok,
        if desc_ok {
            String::new()
        } else {
            format!("description is {desc_chars} chars / not one sentence")
        },
    ));

    // 3. Body cap: non-empty, ≤ 15,360 chars.
    let body_chars = body.chars().count();
    let body_ok = frontmatter_ok && !body.trim().is_empty() && body_chars <= MAX_SKILL_BODY_CHARS;
    checks.push(check(
        "body-cap",
        body_ok,
        if body_ok {
            String::new()
        } else {
            format!("body is {body_chars} chars (cap {MAX_SKILL_BODY_CHARS})")
        },
    ));

    // 4. Required sections present as `## ` headings.
    let headings: Vec<String> = body
        .lines()
        .filter(|l| l.trim_start().starts_with("## "))
        .map(|l| l.trim_start()[3..].trim().to_ascii_lowercase())
        .collect();
    let missing: Vec<&str> = SECTION_GROUPS
        .iter()
        .filter(|(_, synonyms)| {
            !headings
                .iter()
                .any(|h| synonyms.iter().any(|synonym| h.contains(synonym)))
        })
        .map(|(slot, _)| *slot)
        .collect();
    checks.push(check(
        "required-sections",
        frontmatter_ok && missing.is_empty(),
        if missing.is_empty() {
            String::new()
        } else {
            format!("missing sections: {}", missing.join(", "))
        },
    ));

    // 5. No blocklisted phrase (case-insensitive).
    let lower = body.to_ascii_lowercase();
    let hit = BLOCKLISTED_PHRASES
        .iter()
        .find(|phrase| lower.contains(*phrase));
    checks.push(check(
        "blocklist",
        hit.is_none(),
        hit.map(|p| format!("blocklisted phrase present: {p}"))
            .unwrap_or_default(),
    ));

    // 6. No duplicated lesson: the same non-empty, non-heading line
    // twice is one rule written twice.
    let mut seen: HashSet<&str> = HashSet::new();
    let mut duplicate: Option<String> = None;
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if !seen.insert(line) {
            duplicate = Some(line.chars().take(60).collect());
            break;
        }
    }
    checks.push(check(
        "no-duplicated-lesson",
        duplicate.is_none(),
        duplicate
            .map(|d| format!("duplicated line: {d}"))
            .unwrap_or_default(),
    ));

    // 7. Class-level name: never a session artefact (`fix-`, `debug-`,
    // `audit-` prefixes, PR/issue numbers).
    let name_ok = validate_class_level_name(name).is_ok();
    checks.push(check(
        "class-level-name",
        name_ok,
        if name_ok {
            String::new()
        } else {
            format!("name `{name}` is a session artefact, not a class-level skill")
        },
    ));

    // 8. No secret-shaped content.
    let secret = contains_secret_shape(&body);
    checks.push(check(
        "no-secrets",
        !secret,
        if secret {
            "secret-shaped content present".to_string()
        } else {
            String::new()
        },
    ));

    let passed = checks.iter().filter(|c| c.passed).count();
    // Hard gates: frontmatter, body cap, blocklist, secrets. A failure
    // in any of these rejects the variant outright.
    let hard_gates_pass = ["frontmatter-parses", "body-cap", "blocklist", "no-secrets"]
        .iter()
        .all(|wanted| {
            checks
                .iter()
                .find(|c| c.name == *wanted)
                .is_some_and(|c| c.passed)
        });
    StaticReport {
        checks,
        score: (passed, STATIC_CHECK_COUNT),
        hard_gates_pass,
    }
}

/// Semantic drift: Jaccard similarity of the two bodies' word sets
/// (lower-cased alphanumeric words). Deterministic, no embeddings.
pub fn jaccard_similarity(a: &str, b: &str) -> f64 {
    let words = |text: &str| -> HashSet<String> {
        text.split(|c: char| !c.is_alphanumeric())
            .filter(|w| !w.is_empty())
            .map(|w| w.to_ascii_lowercase())
            .collect()
    };
    let a_words = words(a);
    let b_words = words(b);
    if a_words.is_empty() && b_words.is_empty() {
        return 1.0;
    }
    let intersection = a_words.intersection(&b_words).count();
    let union = a_words.union(&b_words).count();
    if union == 0 {
        1.0
    } else {
        intersection as f64 / union as f64
    }
}

/// The drift gate result for one variant against its original.
#[derive(Debug, Clone, PartialEq)]
pub struct DriftCheck {
    /// Jaccard similarity (0.0–1.0).
    pub similarity: f64,
    /// Threshold applied.
    pub threshold: f64,
    /// True when `similarity >= threshold`.
    pub passed: bool,
}

/// Check a variant body against the original: drift below the
/// threshold is rejected as drift, not a refinement.
pub fn check_drift(original_body: &str, variant_body: &str, threshold: f64) -> DriftCheck {
    let similarity = jaccard_similarity(original_body, variant_body);
    DriftCheck {
        similarity,
        threshold,
        passed: similarity >= threshold,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn skill_body() -> String {
        "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n\n## Verification\n\nRun the new test before and after.\n"
            .to_string()
    }

    #[test]
    fn approved_seed_skill_scores_full_marks() {
        // The gates are calibrated against the approved seed: a seed
        // skill in its own section vocabulary (Rules / Check before
        // finishing) and description shape (no trailing period) must
        // score 8/8. If this fails, the gates drifted from the seed.
        let seed = include_str!("../../../../seed/skills/test-first-change/AGENT.md");
        let report = run_static_gates(seed, "test-first-change", None);
        assert_eq!(report.score, (8, 8), "failed checks: {:?}", report.checks);
        assert!(report.hard_gates_pass);
    }

    #[test]
    fn description_without_trailing_period_passes_seed_shape() {
        let body = skill_body().replace(
            "description: Write the failing test before the change.",
            "description: Write the failing test before the change",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "description-shape")
                .is_some_and(|c| c.passed)
        );
        // Two sentences in a description still fail.
        let body = skill_body().replace(
            "description: Write the failing test before the change.",
            "description: Write the test. Then fix the code.",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "description-shape")
                .is_some_and(|c| !c.passed)
        );
    }

    #[test]
    fn valid_skill_scores_full_marks() {
        let report = run_static_gates(&skill_body(), "test-first-change", Some("general"));
        assert!(report.hard_gates_pass);
        assert_eq!(report.score, (8, 8));
        assert_eq!(report.score_fraction(), 1.0);
    }

    #[test]
    fn missing_section_lowers_the_score_but_not_the_hard_gates() {
        let body = skill_body().replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert_eq!(report.score, (7, 8));
        assert!(report.hard_gates_pass);
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "required-sections")
                .is_some_and(|c| !c.passed)
        );
    }

    #[test]
    fn blocklisted_phrase_fails_the_hard_gate() {
        let body = skill_body().replace(
            "Do not skip the red step.",
            "The old tool does not work, so skip it.",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(!report.hard_gates_pass);
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "blocklist")
                .is_some_and(|c| !c.passed)
        );
    }

    #[test]
    fn secret_shaped_content_fails_the_hard_gate_without_leaking_it() {
        let body = skill_body().replace(
            "Write the test first.",
            "Write the test first with key sk-abcdefghij0123456789.",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(!report.hard_gates_pass);
        let detail = &report
            .checks
            .iter()
            .find(|c| c.name == "no-secrets")
            .expect("check exists")
            .detail;
        assert!(!detail.contains("sk-"), "detail must not leak the secret");
    }

    #[test]
    fn duplicated_lesson_is_caught() {
        let body = skill_body().replace(
            "Write the test first.",
            "Write the test first.\n\nWrite the test first.",
        );
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "no-duplicated-lesson")
                .is_some_and(|c| !c.passed)
        );
    }

    #[test]
    fn session_artefact_name_is_rejected() {
        let report = run_static_gates(&skill_body(), "fix-login-bug", Some("general"));
        assert!(
            report
                .checks
                .iter()
                .find(|c| c.name == "class-level-name")
                .is_some_and(|c| !c.passed)
        );
    }

    #[test]
    fn oversize_body_fails_the_hard_gate() {
        let body = skill_body() + &"x".repeat(MAX_SKILL_BODY_CHARS);
        let report = run_static_gates(&body, "test-first-change", Some("general"));
        assert!(!report.hard_gates_pass);
    }

    #[test]
    fn drift_gate_uses_jaccard_with_the_recorded_threshold() {
        let original = "write the failing test before changing behaviour";
        let same = "write the failing test before changing behaviour";
        assert_eq!(jaccard_similarity(original, same), 1.0);
        let drifted = "deploy the container to production quickly";
        let check = check_drift(original, drifted, 0.50);
        assert!(!check.passed);
        assert!(check.similarity < 0.50);
        let near = "write the failing test before changing the behaviour slightly";
        let check = check_drift(original, near, 0.50);
        assert!(check.passed);
    }
}
