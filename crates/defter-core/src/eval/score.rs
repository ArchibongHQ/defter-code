//! Scoring — aggregate per-category outcomes into a keep/discard
//! verdict.
//!
//! The rules, in order (the first failure decides):
//! 1. **Hard gates** (frontmatter, body cap, blocklist, secrets) — a
//!    failure rejects the variant outright.
//! 2. **Semantic drift** — a variant too unlike the original is drift,
//!    not a refinement.
//! 3. **Full test suite** — a keep requires the suite to have passed
//!    100%. `None` (not run) is not a pass.
//! 4. **Partial context** — a run on truncated input can never justify
//!    a keep.
//! 5. **No category regression** — any skill whose holdout or val
//!    result regresses rejects the variant, even if the average
//!    improves. Results are per-skill counts, never a blended
//!    percentage.
//! 6. **Measurable improvement** — the variant's static score must
//!    improve, or a holdout outcome must improve (`Fail` → `Pass`).
//!    A variant with identical scores everywhere is a noise-discard
//!    candidate: nothing was learned.
//!
//! The verdict, the per-category table, the mechanism (what changed:
//! skill text, tool, data, or harness), and the evaluator version are
//! recorded in the experiment log (the store's `ledger`, kind
//! `eval_run`) for every run the evaluator scores.

use crate::eval::gates::{DriftCheck, StaticReport, check_drift, run_static_gates};
use crate::eval::set::EvalSet;
use crate::eval::version::EvaluatorVersion;
use crate::store::{Store, StoreError};

/// Outcome of one eval example for one variant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The example's deterministic check passed.
    Pass,
    /// The example's deterministic check failed.
    Fail,
    /// Not run (prose-only check with no harness outcome, or skipped).
    /// Never counted as a pass, never counted as a regression.
    NotRun,
}

/// Per-category (per-skill) result: val and holdout counts for the
/// baseline and the variant, plus the static scores.
#[derive(Debug, Clone, PartialEq)]
pub struct CategoryScore {
    /// Skill (category) name.
    pub skill: String,
    /// Val passes / total, baseline.
    pub val_baseline: (usize, usize),
    /// Val passes / total, variant.
    pub val_variant: (usize, usize),
    /// Holdout passes / total, baseline.
    pub holdout_baseline: (usize, usize),
    /// Holdout passes / total, variant.
    pub holdout_variant: (usize, usize),
    /// Static score (passed / 8), baseline.
    pub static_baseline: (usize, usize),
    /// Static score (passed / 8), variant.
    pub static_variant: (usize, usize),
    /// True when the variant regresses this category (fewer val or
    /// holdout passes than baseline, or a lower static score).
    pub regressed: bool,
    /// True when the variant improves this category (more holdout
    /// passes, or a higher static score with no behavioural loss).
    pub improved: bool,
}

/// Keep or discard, with the reason in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EvalVerdict {
    /// The variant may be kept (staged for the human gate in DF-2.04;
    /// the evaluator never writes a skill itself).
    Keep {
        /// Why, in one line.
        reason: String,
    },
    /// The variant is rejected.
    Discard {
        /// Why, in one line.
        reason: String,
    },
}

/// The full scoring report for one variant.
#[derive(Debug, Clone, PartialEq)]
pub struct EvalReport {
    /// Evaluator version that scored this run.
    pub evaluator_version: String,
    /// Evaluator pin (SHA-256).
    pub evaluator_sha256: String,
    /// Skill the variant belongs to.
    pub skill: String,
    /// The verdict.
    pub verdict: EvalVerdict,
    /// Per-category table (the variant's own category first, then the
    /// others in eval-set order).
    pub categories: Vec<CategoryScore>,
    /// Static-gate report for the variant.
    pub static_report: StaticReport,
    /// Static-gate report for the baseline (original) text.
    pub static_baseline: StaticReport,
    /// Drift check vs the original body.
    pub drift: DriftCheck,
    /// Full test suite result supplied by the caller (`None` = not run).
    pub suite_passed: Option<bool>,
    /// True when the run used partial context (truncated input).
    pub partial_context: bool,
    /// What changed (skill text / tool / data / harness). A score that
    /// moved because the tool or harness changed is flagged, not
    /// auto-kept as a skill improvement.
    pub mechanism: String,
    /// True when this discard carried no signal (every per-category
    /// score identical to baseline) — the convergence tracker's
    /// noise-discard input.
    pub noise: bool,
}

fn count_outcomes(outcomes: &[(String, Outcome)], ids: &[String]) -> (usize, usize) {
    let mut passed = 0usize;
    let mut total = 0usize;
    for id in ids {
        if let Some((_, outcome)) = outcomes.iter().find(|(oid, _)| oid == id) {
            match outcome {
                Outcome::Pass => {
                    passed += 1;
                    total += 1;
                }
                Outcome::Fail => {
                    total += 1;
                }
                Outcome::NotRun => {}
            }
        }
    }
    (passed, total)
}

/// Score one skill variant against the eval sets.
///
/// * `evaluator` — the pinned evaluator (version + thresholds).
/// * `skill` — the skill (category) the variant belongs to.
/// * `original_content` / `variant_content` — the full skill file
///   texts (frontmatter + body).
/// * `baseline_outcomes` / `variant_outcomes` — per-example outcomes
///   for the original and the variant, as `(example_id, outcome)`
///   pairs. Outcomes for examples not listed are `NotRun`.
/// * `sets` — the eval sets (categories + holdout membership).
/// * `suite_passed` — full test suite result (`None` = not run).
/// * `partial_context` — true when the run used truncated input.
/// * `mechanism` — what changed (`skill text`, `tool`, `data`,
///   `harness`, …).
#[allow(clippy::too_many_arguments)]
pub fn score_variant(
    evaluator: &EvaluatorVersion,
    skill: &str,
    original_content: &str,
    variant_content: &str,
    baseline_outcomes: &[(String, Outcome)],
    variant_outcomes: &[(String, Outcome)],
    sets: &[EvalSet],
    suite_passed: Option<bool>,
    partial_context: bool,
    mechanism: &str,
) -> EvalReport {
    let static_variant = run_static_gates(variant_content, skill, None);
    let static_baseline = run_static_gates(original_content, skill, None);
    let original_body = original_body_of(original_content);
    let variant_body = original_body_of(variant_content);
    let drift = check_drift(&original_body, &variant_body, evaluator.drift_threshold);

    let mut categories: Vec<CategoryScore> = Vec::new();
    for set in sets {
        let val_ids: Vec<String> = set.val().iter().map(|e| e.id.clone()).collect();
        let holdout_ids: Vec<String> = set.holdout().iter().map(|e| e.id.clone()).collect();
        let val_baseline = count_outcomes(baseline_outcomes, &val_ids);
        let val_variant = count_outcomes(variant_outcomes, &val_ids);
        let holdout_baseline = count_outcomes(baseline_outcomes, &holdout_ids);
        let holdout_variant = count_outcomes(variant_outcomes, &holdout_ids);
        let (static_b, static_v) = if set.skill == skill {
            (static_baseline.score, static_variant.score)
        } else {
            // Other categories are scored behaviourally only; their
            // static text did not change.
            (static_baseline.score, static_baseline.score)
        };
        let regressed = val_variant.0 < val_baseline.0
            || holdout_variant.0 < holdout_baseline.0
            || static_v.0 < static_b.0;
        let improved = holdout_variant.0 > holdout_baseline.0
            || (static_v.0 > static_b.0
                && val_variant.0 >= val_baseline.0
                && holdout_variant.0 >= holdout_baseline.0);
        categories.push(CategoryScore {
            skill: set.skill.clone(),
            val_baseline,
            val_variant,
            holdout_baseline,
            holdout_variant,
            static_baseline: static_b,
            static_variant: static_v,
            regressed,
            improved,
        });
    }
    // The variant's own category first, then the rest in set order.
    categories.sort_by_key(|a| std::cmp::Reverse(a.skill == skill));

    // Noise = every per-category score identical to baseline (no
    // signal anywhere). Computed before the verdict, used by the
    // convergence tracker on discards.
    let noise = categories.iter().all(|c| {
        c.val_variant == c.val_baseline
            && c.holdout_variant == c.holdout_baseline
            && c.static_variant == c.static_baseline
    });

    let verdict = decide_verdict(
        &static_variant,
        &drift,
        suite_passed,
        partial_context,
        &categories,
        mechanism,
    );

    EvalReport {
        evaluator_version: evaluator.version.to_string(),
        evaluator_sha256: evaluator.sha256.clone(),
        skill: skill.to_string(),
        verdict,
        categories,
        static_report: static_variant,
        static_baseline,
        drift,
        suite_passed,
        partial_context,
        mechanism: mechanism.to_string(),
        noise,
    }
}

/// Extract the body (after the frontmatter `---` block) of a skill
/// file's text, for the drift check. When there is no frontmatter the
/// whole text is the body.
fn original_body_of(content: &str) -> String {
    let mut lines = content.lines();
    if lines.next().is_some_and(|l| l.trim() == "---") {
        let mut body = String::new();
        let mut in_frontmatter = true;
        for line in lines {
            if in_frontmatter && line.trim() == "---" {
                in_frontmatter = false;
                continue;
            }
            if !in_frontmatter {
                body.push_str(line);
                body.push('\n');
            }
        }
        body
    } else {
        content.to_string()
    }
}

fn decide_verdict(
    static_variant: &StaticReport,
    drift: &DriftCheck,
    suite_passed: Option<bool>,
    partial_context: bool,
    categories: &[CategoryScore],
    mechanism: &str,
) -> EvalVerdict {
    if !static_variant.hard_gates_pass {
        let failed: Vec<&str> = static_variant
            .checks
            .iter()
            .filter(|c| !c.passed)
            .map(|c| c.name)
            .collect();
        return EvalVerdict::Discard {
            reason: format!("hard gate failed: {}", failed.join(", ")),
        };
    }
    if !drift.passed {
        return EvalVerdict::Discard {
            reason: format!(
                "semantic drift: similarity {:.2} below threshold {:.2}",
                drift.similarity, drift.threshold
            ),
        };
    }
    if suite_passed != Some(true) {
        return EvalVerdict::Discard {
            reason: if suite_passed == Some(false) {
                "full test suite did not pass 100%".to_string()
            } else {
                "full test suite was not run — a keep requires a passing suite".to_string()
            },
        };
    }
    if partial_context {
        return EvalVerdict::Discard {
            reason: "partial context — the result cannot justify a keep".to_string(),
        };
    }
    if let Some(regressed) = categories.iter().find(|c| c.regressed) {
        return EvalVerdict::Discard {
            reason: format!(
                "category {} regressed (holdout {}/{} vs baseline {}/{}, val {}/{} vs {}/{})",
                regressed.skill,
                regressed.holdout_variant.0,
                regressed.holdout_variant.1,
                regressed.holdout_baseline.0,
                regressed.holdout_baseline.1,
                regressed.val_variant.0,
                regressed.val_variant.1,
                regressed.val_baseline.0,
                regressed.val_baseline.1,
            ),
        };
    }
    let any_improved = categories.iter().any(|c| c.improved);
    if !any_improved {
        return EvalVerdict::Discard {
            reason: "no measurable improvement (noise-discard candidate)".to_string(),
        };
    }
    if mechanism != "skill text" {
        return EvalVerdict::Keep {
            reason: format!(
                "improved with no regression, but mechanism is `{mechanism}` — flagged, not auto-kept as a skill improvement; human review required"
            ),
        };
    }
    EvalVerdict::Keep {
        reason: "improved with no category regression, suite green".to_string(),
    }
}

/// Record one scored run in the experiment log (the store's `ledger`,
/// kind `eval_run`). The evaluator version is recorded for every run
/// it scores. Returns the ledger row id.
pub fn record_eval_run(store: &Store, report: &EvalReport) -> Result<i64, StoreError> {
    let categories: Vec<String> = report
        .categories
        .iter()
        .map(|c| {
            format!(
                "{{\"skill\":\"{}\",\"val\":[{}/{}->{}/{}],\"holdout\":[{}/{}->{}/{}],\"static\":[{}/{}->{}/{}],\"regressed\":{},\"improved\":{}}}",
                c.skill,
                c.val_baseline.0,
                c.val_baseline.1,
                c.val_variant.0,
                c.val_variant.1,
                c.holdout_baseline.0,
                c.holdout_baseline.1,
                c.holdout_variant.0,
                c.holdout_variant.1,
                c.static_baseline.0,
                c.static_baseline.1,
                c.static_variant.0,
                c.static_variant.1,
                c.regressed,
                c.improved
            )
        })
        .collect();
    let verdict = match &report.verdict {
        EvalVerdict::Keep { reason } => format!("keep: {reason}"),
        EvalVerdict::Discard { reason } => format!("discard: {reason}"),
    };
    // Escape quotes in free-text fields so the detail stays valid JSON.
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let detail = format!(
        "{{\"evaluator_version\":\"{}\",\"evaluator_sha256\":\"{}\",\"skill\":\"{}\",\
         \"verdict\":\"{}\",\"mechanism\":\"{}\",\"suite_passed\":{},\"partial_context\":{},\
         \"noise\":{},\"drift_similarity\":{:.3},\"categories\":[{}]}}",
        report.evaluator_version,
        report.evaluator_sha256,
        escape(&report.skill),
        escape(&verdict),
        escape(&report.mechanism),
        report
            .suite_passed
            .map(|b| b.to_string())
            .unwrap_or_else(|| "null".to_string()),
        report.partial_context,
        report.noise,
        report.drift.similarity,
        categories.join(","),
    );
    store.record_ledger(None, "eval_run", &detail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::set::{EvalExample, EvalSet};

    fn example(id: &str, split: &str) -> EvalExample {
        EvalExample {
            id: id.to_string(),
            split: split.to_string(),
            task: "Do the thing.".to_string(),
            expected_outcome: "Done.".to_string(),
            deterministic_check: "Check (exit 0).".to_string(),
            checkable: true,
            check: None,
        }
    }

    fn sets() -> Vec<EvalSet> {
        vec![
            EvalSet {
                skill: "test-first-change".to_string(),
                version: "1.0.0".to_string(),
                examples: vec![
                    example("test-first-01", "train"),
                    example("test-first-02", "val"),
                    example("test-first-03", "holdout"),
                ],
            },
            EvalSet {
                skill: "debugging".to_string(),
                version: "1.0.0".to_string(),
                examples: vec![
                    example("debugging-01", "train"),
                    example("debugging-02", "val"),
                    example("debugging-03", "holdout"),
                ],
            },
        ]
    }

    fn skill_text(extra_section: bool) -> String {
        let mut s = "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n\n## Verification\n\nRun the new test before and after.\n"
            .to_string();
        if extra_section {
            s.push_str(
                "\n## Verification detail\n\nCheck the test output names the failing case.\n",
            );
        }
        s
    }

    fn evaluator() -> EvaluatorVersion {
        EvaluatorVersion::v1_0_0("canonical-test-sets")
    }

    #[test]
    fn keep_requires_improvement_no_regression_and_a_green_suite() {
        // Baseline skill is missing the Verification section (7/8);
        // the variant adds it (8/8) — a measurable static improvement
        // with no behavioural regression.
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let variant = skill_text(true);
        let report = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[],
            &[],
            &sets(),
            Some(true),
            false,
            "skill text",
        );
        assert_eq!(
            report.verdict,
            EvalVerdict::Keep {
                reason: "improved with no category regression, suite green".to_string()
            }
        );
        assert!(!report.noise);
    }

    #[test]
    fn any_category_regression_rejects_even_when_the_average_improves() {
        // Variant improves its own static score but regresses the other
        // skill's holdout: rejected.
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let variant = skill_text(true);
        let report = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[("debugging-03".to_string(), Outcome::Pass)],
            &[("debugging-03".to_string(), Outcome::Fail)],
            &sets(),
            Some(true),
            false,
            "skill text",
        );
        assert!(matches!(report.verdict, EvalVerdict::Discard { .. }));
        assert!(report.verdict.to_string().contains("debugging"));
    }

    #[test]
    fn identical_scores_are_a_noise_discard() {
        let text = skill_text(true);
        let report = score_variant(
            &evaluator(),
            "test-first-change",
            &text,
            &text,
            &[],
            &[],
            &sets(),
            Some(true),
            false,
            "skill text",
        );
        assert!(matches!(
            report.verdict,
            EvalVerdict::Discard { reason } if reason.contains("no measurable improvement")
        ));
        assert!(report.noise);
    }

    #[test]
    fn suite_not_run_or_failed_never_keeps() {
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let variant = skill_text(true);
        for suite in [None, Some(false)] {
            let report = score_variant(
                &evaluator(),
                "test-first-change",
                &baseline,
                &variant,
                &[],
                &[],
                &sets(),
                suite,
                false,
                "skill text",
            );
            assert!(matches!(report.verdict, EvalVerdict::Discard { .. }));
        }
    }

    #[test]
    fn partial_context_never_keeps() {
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let variant = skill_text(true);
        let report = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[],
            &[],
            &sets(),
            Some(true),
            true,
            "skill text",
        );
        assert!(matches!(
            report.verdict,
            EvalVerdict::Discard { reason } if reason.contains("partial context")
        ));
    }

    #[test]
    fn non_skill_mechanism_is_flagged_not_auto_kept() {
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let variant = skill_text(true);
        let report = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[],
            &[],
            &sets(),
            Some(true),
            false,
            "tool",
        );
        assert!(matches!(
            report.verdict,
            EvalVerdict::Keep { reason } if reason.contains("flagged")
        ));
    }

    #[test]
    fn two_runs_with_the_same_evaluator_score_identically() {
        let baseline = skill_text(false);
        let variant = skill_text(true);
        let first = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[],
            &[],
            &sets(),
            Some(true),
            false,
            "skill text",
        );
        let second = score_variant(
            &evaluator(),
            "test-first-change",
            &baseline,
            &variant,
            &[],
            &[],
            &sets(),
            Some(true),
            false,
            "skill text",
        );
        assert_eq!(first, second);
    }

    impl std::fmt::Display for EvalVerdict {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            match self {
                EvalVerdict::Keep { reason } => write!(f, "keep: {reason}"),
                EvalVerdict::Discard { reason } => write!(f, "discard: {reason}"),
            }
        }
    }
}
