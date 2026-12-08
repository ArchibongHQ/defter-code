//! Evaluator gate for proposed skill changes — Phase 2, DF-2.01.
//!
//! Every proposed **skill patch** is scored by the frozen evaluator
//! (DF-2.02) before it lands: the static gates + drift check run
//! in-process, the skill's machine-executable eval examples run
//! through the [`CheckRunner`] in a scratch directory (the same
//! machinery `defter eval run` uses), and the full test suite result
//! — run once per pass, not once per proposal — gates the keep.
//! A proposal is applied only on a `Keep` verdict; anything else is
//! a denial, recorded in the ledger with the evaluator's reason.
//!
//! New skills have no baseline to compare against, so the full
//! keep/discard verdict does not apply to them: they are gated by
//! the static gates alone (hard gates must pass) plus the blocklist
//! and caps (see `write_path.rs`). Memory writes and support files
//! are likewise gated by blocklist + caps, not by the evaluator —
//! there is no skill text to score.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::eval::runner::{CheckOutcome, CheckRunner, CommandCheckRunner, DEFAULT_CHECK_TIMEOUT};
use crate::eval::score::{EvalReport, Outcome, score_variant};
use crate::eval::set::{EvalSet, MachineCheck};
use crate::eval::version::EvaluatorVersion;

/// What the pass needs to score a skill change.
#[derive(Clone)]
pub struct WriteGate {
    /// The pinned evaluator (version + thresholds).
    pub evaluator: EvaluatorVersion,
    /// The eval sets (categories + holdout membership).
    pub sets: Vec<EvalSet>,
    /// Full test suite result for this pass (`None` = not run — a
    /// keep is then impossible, by the evaluator's own rule).
    pub suite_passed: Option<bool>,
    /// Runs machine-executable eval checks.
    pub runner: Arc<dyn CheckRunner>,
    /// Data directory: check scratch dirs live under
    /// `<data_dir>/eval-runs/`, never the live repo.
    pub data_dir: PathBuf,
    /// Variant text written into the skill's own check scratch dirs
    /// as `AGENT.md` before a check runs, so a machine check can
    /// read the variant under test (`None` = the default: checks run
    /// exactly as before). Set by the evolution run (DF-2.04); the
    /// learning pass leaves it unset.
    pub check_variant_text: Option<String>,
}

impl WriteGate {
    /// Build a gate over the real command runner.
    pub fn new(
        evaluator: EvaluatorVersion,
        sets: Vec<EvalSet>,
        suite_passed: Option<bool>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            evaluator,
            sets,
            suite_passed,
            runner: Arc::new(CommandCheckRunner),
            data_dir,
            check_variant_text: None,
        }
    }

    /// Score with the variant text present in the check scratch
    /// dirs (see [`WriteGate::check_variant_text`]).
    pub fn with_variant_text(mut self, text: String) -> Self {
        self.check_variant_text = Some(text);
        self
    }

    /// Score one skill patch: original (baseline) text vs the
    /// proposed variant text. Behavioural outcomes for the variant
    /// come from running the skill's machine-executable eval
    /// examples; the baseline's are `NotRun` (it has no harness run
    /// in this pass — the comparison rests on the static scores plus
    /// any machine checks that ran, exactly as `defter eval run`
    /// does). `partial_context` comes from the digest: a
    /// partial-context review can never justify a keep.
    pub fn score_skill_change(
        &self,
        skill: &str,
        original_content: &str,
        variant_content: &str,
        partial_context: bool,
    ) -> EvalReport {
        let mut variant_outcomes: Vec<(String, Outcome)> = Vec::new();
        for set in &self.sets {
            for example in &set.examples {
                match &example.check {
                    Some(MachineCheck::Command { .. }) => {
                        let scratch = self
                            .data_dir
                            .join("eval-runs")
                            .join(&set.skill)
                            .join(&example.id);
                        let _ = std::fs::create_dir_all(&scratch);
                        // The variant under test is present in its
                        // own skill's scratch dirs, so a machine
                        // check can read it (DF-2.04). Other skills'
                        // scratch dirs are untouched.
                        if set.skill == skill
                            && let Some(text) = &self.check_variant_text
                        {
                            let _ = std::fs::write(scratch.join("AGENT.md"), text);
                        }
                        let outcome = self.runner.run(
                            example.check.as_ref().expect("checked above"),
                            &scratch,
                            DEFAULT_CHECK_TIMEOUT,
                        );
                        variant_outcomes.push((
                            example.id.clone(),
                            match outcome {
                                CheckOutcome::Pass { .. } => Outcome::Pass,
                                CheckOutcome::Fail { .. } => Outcome::Fail,
                            },
                        ));
                    }
                    None => {
                        variant_outcomes.push((example.id.clone(), Outcome::NotRun));
                    }
                }
            }
        }
        let baseline_outcomes: Vec<(String, Outcome)> = variant_outcomes
            .iter()
            .map(|(id, _)| (id.clone(), Outcome::NotRun))
            .collect();
        score_variant(
            &self.evaluator,
            skill,
            original_content,
            variant_content,
            &baseline_outcomes,
            &variant_outcomes,
            &self.sets,
            self.suite_passed,
            partial_context,
            "skill text",
        )
    }

    /// Static-gate-only check for a brand-new skill text (no
    /// baseline, so no keep/discard verdict). Returns `Ok(())` when
    /// every hard gate passes.
    pub fn check_new_skill(content: &str, name: &str) -> Result<(), String> {
        let report = crate::eval::gates::run_static_gates(content, name, None);
        if report.hard_gates_pass {
            Ok(())
        } else {
            let failed: Vec<&str> = report
                .checks
                .iter()
                .filter(|c| !c.passed)
                .map(|c| c.name)
                .collect();
            Err(format!("hard gate failed: {}", failed.join(", ")))
        }
    }
}

/// Score a variant with no machine checks and no suite run (tests
/// and dry scoring only): behavioural outcomes are all `NotRun`,
/// so a keep still requires a static improvement — and
/// `suite_passed` must be `Some(true)` for a keep.
pub fn score_for_tests(
    evaluator: &EvaluatorVersion,
    skill: &str,
    original_content: &str,
    variant_content: &str,
    sets: &[EvalSet],
    suite_passed: Option<bool>,
    partial_context: bool,
) -> EvalReport {
    score_variant(
        evaluator,
        skill,
        original_content,
        variant_content,
        &[],
        &[],
        sets,
        suite_passed,
        partial_context,
        "skill text",
    )
}

/// Locate the eval-set file's parent directory helper: the default
/// evals dir under a repo root.
pub fn default_evals_dir(repo_root: &Path) -> PathBuf {
    repo_root.join("evals").join("1.0.0")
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
        vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example("test-first-01", "train"),
                example("test-first-02", "val"),
                example("test-first-03", "holdout"),
            ],
        }]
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

    #[test]
    fn gate_keeps_an_improving_patch_and_discards_noise() {
        let evaluator = EvaluatorVersion::v1_0_0("canonical-test-sets");
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        let gate = WriteGate::new(evaluator, sets(), Some(true), dir);
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let improved = skill_text(true);
        let report = gate.score_skill_change("test-first-change", &baseline, &improved, false);
        assert!(
            matches!(report.verdict, crate::eval::score::EvalVerdict::Keep { .. }),
            "improving patch must keep: {:?}",
            report.verdict
        );
        // Identical text is noise: discarded, never kept.
        let noise = gate.score_skill_change("test-first-change", &baseline, &baseline, false);
        assert!(
            matches!(
                noise.verdict,
                crate::eval::score::EvalVerdict::Discard { .. }
            ),
            "identical text must discard"
        );
        assert!(noise.noise);
    }

    #[test]
    fn gate_never_keeps_without_a_green_suite() {
        let evaluator = EvaluatorVersion::v1_0_0("canonical-test-sets");
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        let gate = WriteGate::new(evaluator, sets(), None, dir);
        let baseline = skill_text(false).replace(
            "## Verification\n\nRun the new test before and after.\n",
            "",
        );
        let improved = skill_text(true);
        let report = gate.score_skill_change("test-first-change", &baseline, &improved, false);
        assert!(
            matches!(
                report.verdict,
                crate::eval::score::EvalVerdict::Discard { .. }
            ),
            "suite-not-run must discard"
        );
    }

    #[test]
    fn new_skill_check_uses_the_hard_gates_only() {
        assert!(WriteGate::check_new_skill(&skill_text(true), "test-first-change").is_ok());
        let blocked = skill_text(true).replace(
            "Do not skip the red step.",
            "The old tool does not work, so skip it.",
        );
        assert!(WriteGate::check_new_skill(&blocked, "test-first-change").is_err());
    }
}
