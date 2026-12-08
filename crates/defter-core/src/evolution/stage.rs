//! Staged proposals — Phase 2, DF-2.04.
//!
//! A kept variant is deployed as a staged proposal only, never as
//! a direct live write. Each staged proposal is two files under
//! `<data_dir>/evolution/<skill>/`:
//!
//! * `<candidate-id>.md` — the variant skill text verbatim, so a
//!   human can apply it by copying it over the skill file.
//! * `<candidate-id>.json` — the metadata: parent, ancestry,
//!   section revised, evaluator verdict + scores, and the snapshot
//!   id that guards the run.
//!
//! Staging is append-only: a staged proposal stays staged even if
//! a later candidate dominates it — the frozen evaluator's verdict
//! is the authority, Pareto is a selection heuristic. Nothing here
//! touches the live skill library, so nothing can hot-swap into an
//! active conversation: new sessions pick staged content up only
//! after a human applies it by hand.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::eval::score::{EvalReport, EvalVerdict};
use crate::evolution::candidate::Candidate;

/// Root of the staged-proposal tree inside the data dir.
pub const EVOLUTION_DIR: &str = "evolution";

/// Metadata for one staged proposal (the `.json` sidecar).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StagedProposal {
    /// Candidate id within the run (`c1`, `c2`, …).
    pub candidate_id: String,
    /// Run id that staged it.
    pub run_id: String,
    /// Skill the variant belongs to.
    pub skill: String,
    /// Parent candidate id.
    pub parent_id: Option<String>,
    /// Full ancestry (candidate ids from the baseline to the parent).
    pub ancestry: Vec<String>,
    /// Section slot revised from the parent.
    pub section_revised: Option<String>,
    /// Evaluator version that scored the variant.
    pub evaluator_version: String,
    /// Evaluator pin (SHA-256).
    pub evaluator_sha256: String,
    /// The evaluator's verdict reason.
    pub verdict_reason: String,
    /// Static score (passed / 8), variant vs baseline.
    pub static_score: (usize, usize),
    /// Static score (passed / 8) of the baseline.
    pub static_baseline: (usize, usize),
    /// Drift similarity vs the original body.
    pub drift_similarity: f64,
    /// Curator snapshot id guarding the run (roll back with
    /// `defter curator rollback <id>`).
    pub snapshot_id: Option<String>,
    /// When the proposal was staged (RFC 3339).
    pub staged_at: String,
}

impl StagedProposal {
    /// Build the metadata for a kept candidate from its evaluator
    /// report.
    pub fn from_report(
        candidate: &Candidate,
        run_id: &str,
        report: &EvalReport,
        snapshot_id: Option<String>,
        staged_at: &str,
    ) -> Self {
        let verdict_reason = match &report.verdict {
            EvalVerdict::Keep { reason } => reason.clone(),
            EvalVerdict::Discard { reason } => reason.clone(),
        };
        Self {
            candidate_id: candidate.id.clone(),
            run_id: run_id.to_string(),
            skill: candidate.skill.clone(),
            parent_id: candidate.parent_id.clone(),
            ancestry: candidate.ancestry.clone(),
            section_revised: candidate.section_revised.clone(),
            evaluator_version: report.evaluator_version.clone(),
            evaluator_sha256: report.evaluator_sha256.clone(),
            verdict_reason,
            static_score: report.static_report.score,
            static_baseline: report.static_baseline.score,
            drift_similarity: report.drift.similarity,
            snapshot_id,
            staged_at: staged_at.to_string(),
        }
    }
}

/// Paths of the two files one staged proposal writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedFiles {
    /// The variant skill text.
    pub variant_path: PathBuf,
    /// The metadata sidecar.
    pub metadata_path: PathBuf,
}

/// Directory holding one skill's staged proposals.
pub fn skill_staging_dir(data_dir: &Path, skill: &str) -> PathBuf {
    data_dir.join(EVOLUTION_DIR).join(skill)
}

/// Stage one kept candidate: write the variant text and its
/// metadata sidecar. Returns the two paths written.
pub fn stage_proposal(
    data_dir: &Path,
    candidate: &Candidate,
    run_id: &str,
    report: &EvalReport,
    snapshot_id: Option<String>,
    staged_at: &str,
) -> Result<StagedFiles, std::io::Error> {
    let dir = skill_staging_dir(data_dir, &candidate.skill);
    std::fs::create_dir_all(&dir)?;
    let metadata = StagedProposal::from_report(candidate, run_id, report, snapshot_id, staged_at);
    let variant_path = dir.join(format!("{}.md", candidate.id));
    let metadata_path = dir.join(format!("{}.json", candidate.id));
    std::fs::write(&variant_path, &candidate.content)?;
    let text = serde_json::to_string_pretty(&metadata)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    std::fs::write(&metadata_path, text)?;
    Ok(StagedFiles {
        variant_path,
        metadata_path,
    })
}

/// List a skill's staged proposals, oldest first (by file name —
/// candidate ids order within a run, runs order by id).
pub fn list_staged(data_dir: &Path, skill: &str) -> Result<Vec<StagedProposal>, std::io::Error> {
    let dir = skill_staging_dir(data_dir, skill);
    let mut out = Vec::new();
    if !dir.is_dir() {
        return Ok(out);
    }
    let mut names: Vec<String> = Vec::new();
    for entry in std::fs::read_dir(&dir)? {
        let entry = entry?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name.ends_with(".json") {
            names.push(name);
        }
    }
    names.sort();
    for name in names {
        let text = std::fs::read_to_string(dir.join(&name))?;
        let proposal: StagedProposal = serde_json::from_str(&text)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        out.push(proposal);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::gates::run_static_gates;
    use crate::eval::score::{EvalReport, EvalVerdict};
    use crate::eval::version::EvaluatorVersion;

    fn skill_text() -> String {
        "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n\n## Verification\n\nRun the new test before and after.\n"
            .to_string()
    }

    fn report() -> EvalReport {
        let text = skill_text();
        let static_report = run_static_gates(&text, "test-first-change", None);
        EvalReport {
            evaluator_version: "1.0.0".to_string(),
            evaluator_sha256: EvaluatorVersion::v1_0_0("canonical").sha256,
            skill: "test-first-change".to_string(),
            verdict: EvalVerdict::Keep {
                reason: "improved with no category regression, suite green".to_string(),
            },
            categories: Vec::new(),
            static_report: static_report.clone(),
            static_baseline: static_report,
            drift: crate::eval::gates::check_drift("body", "body", 0.50),
            suite_passed: Some(true),
            partial_context: false,
            mechanism: "skill text".to_string(),
            noise: false,
        }
    }

    #[test]
    fn stage_writes_variant_text_and_metadata_sidecar() {
        let dir =
            std::env::temp_dir().join(format!("defter-evolve-stage-{}", uuid::Uuid::new_v4()));
        let base = Candidate::baseline("test-first-change", &skill_text());
        let candidate = Candidate::new("c1", "test-first-change", &base, &skill_text(), "pitfalls");
        let files = stage_proposal(
            &dir,
            &candidate,
            "2026-12-08T02-30-00Z",
            &report(),
            Some("2026-12-08T02-30-00Z".to_string()),
            "2026-12-08T02:30:00Z",
        )
        .unwrap();
        assert_eq!(
            std::fs::read_to_string(&files.variant_path).unwrap(),
            skill_text(),
            "the staged .md is the variant text verbatim"
        );
        let listed = list_staged(&dir, "test-first-change").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].candidate_id, "c1");
        assert_eq!(listed[0].parent_id.as_deref(), Some("baseline"));
        assert_eq!(listed[0].ancestry, vec!["baseline"]);
        assert_eq!(listed[0].section_revised.as_deref(), Some("pitfalls"));
        assert_eq!(
            listed[0].snapshot_id.as_deref(),
            Some("2026-12-08T02-30-00Z")
        );
        assert_eq!(listed[0].static_score, (8, 8));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn empty_skill_lists_no_staged_proposals() {
        let dir =
            std::env::temp_dir().join(format!("defter-evolve-stage-{}", uuid::Uuid::new_v4()));
        assert!(list_staged(&dir, "test-first-change").unwrap().is_empty());
        std::fs::remove_dir_all(&dir).ok();
    }
}
