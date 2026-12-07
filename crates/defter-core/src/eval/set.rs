//! Versioned eval sets — the benchmark suite the frozen evaluator
//! scores against.
//!
//! Eval sets live under `evals/<version>/`, one JSON file per skill:
//! `{ "skill", "version", "examples": [...] }`. Each example carries
//! `id`, `split` (`train` | `val` | `holdout`), `task`,
//! `expected_outcome`, `deterministic_check`, `checkable`, and an
//! optional machine-executable `check`:
//!
//! * `"check": null` — the example's deterministic check is prose (a
//!   multi-step human/agent verification, as in seed v1). Its outcome
//!   must be supplied by a harness run; it is recorded as `NotRun` and
//!   never counted as a pass. No fake results, ever.
//! * `"check": { "kind": "command", "argv": [...], "expect_exit": 0 }`
//!   — the check runs as one command (see [`crate::eval::runner`]).
//!
//! A holdout example must always be `checkable: true`. An example with
//! `checkable: false` is never counted in a score, never placed in
//! holdout, and never used to keep or archive a skill.

use std::path::Path;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Errors loading or validating eval sets.
#[derive(Debug, Error)]
pub enum EvalSetError {
    /// A directory or file could not be read.
    #[error("eval set io error: {0}")]
    Io(#[from] std::io::Error),
    /// A file is not valid JSON of the expected shape.
    #[error("eval set parse error in {path}: {message}")]
    Parse {
        /// File the error came from.
        path: String,
        /// What was wrong.
        message: String,
    },
    /// A set fails validation (bad split, duplicate id, holdout not
    /// checkable, missing required field).
    #[error("eval set invalid in {path}: {message}")]
    Invalid {
        /// File the error came from.
        path: String,
        /// What was wrong.
        message: String,
    },
}

/// One machine-executable check for an example. v1.0.0 has exactly one
/// kind; new kinds arrive only with an evaluator version bump.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum MachineCheck {
    /// Run `argv` (first element is the program) in `cwd` (the
    /// caller's working directory when `None`); pass when the exit code
    /// equals `expect_exit` and, when `output_contains` is set, the
    /// combined stdout+stderr contains it.
    Command {
        /// Program + arguments.
        argv: Vec<String>,
        /// Expected exit code.
        expect_exit: i32,
        /// Required substring of the combined output, if any.
        #[serde(default)]
        output_contains: Option<String>,
    },
}

/// One eval example: a task plus the deterministic check that decides
/// pass/fail for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalExample {
    /// Example id, e.g. `"test-first-01"`.
    pub id: String,
    /// `train` | `val` | `holdout`.
    pub split: String,
    /// The task, as given to the agent.
    pub task: String,
    /// What a correct outcome looks like.
    pub expected_outcome: String,
    /// The deterministic check (prose in seed v1; a command when a
    /// machine form exists).
    pub deterministic_check: String,
    /// False examples are never scored and never placed in holdout.
    pub checkable: bool,
    /// Machine-executable form of the check, or `None` when the check
    /// is prose-only (outcome supplied by a harness run).
    #[serde(default)]
    pub check: Option<MachineCheck>,
}

/// One skill's eval set: all examples for one category.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvalSet {
    /// Skill (category) name, e.g. `"test-first-change"`.
    pub skill: String,
    /// Evaluator version this set belongs to, e.g. `"1.0.0"`.
    pub version: String,
    /// The examples. v1.0.0: 3 per skill (1 train / 1 val / 1 holdout).
    pub examples: Vec<EvalExample>,
}

impl EvalSet {
    /// The holdout examples: the only ones that decide a keep.
    pub fn holdout(&self) -> Vec<&EvalExample> {
        self.examples
            .iter()
            .filter(|e| e.split == "holdout")
            .collect()
    }

    /// The val examples: tuning decisions only.
    pub fn val(&self) -> Vec<&EvalExample> {
        self.examples.iter().filter(|e| e.split == "val").collect()
    }
}

/// Load every `*.json` eval set in `dir` (sorted by file name), parse
/// and validate each. Returns the sets in file-name order.
pub fn load_eval_sets(dir: &Path) -> Result<Vec<EvalSet>, EvalSetError> {
    let mut paths: Vec<_> = std::fs::read_dir(dir)?
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|p| p.extension().is_some_and(|ext| ext == "json"))
        .collect();
    paths.sort();
    let mut sets = Vec::new();
    for path in paths {
        let text = std::fs::read_to_string(&path)?;
        let set: EvalSet = serde_json::from_str(&text).map_err(|e| EvalSetError::Parse {
            path: path.display().to_string(),
            message: e.to_string(),
        })?;
        validate_eval_set(&path, &set)?;
        sets.push(set);
    }
    sets.sort_by(|a, b| a.skill.cmp(&b.skill));
    Ok(sets)
}

/// Validate one set: skill name, version, non-empty examples, unique
/// ids, valid splits, required fields present, holdout examples
/// checkable.
fn validate_eval_set(path: &Path, set: &EvalSet) -> Result<(), EvalSetError> {
    let path = path.display().to_string();
    let invalid = |message: String| EvalSetError::Invalid {
        path: path.clone(),
        message,
    };
    if set.skill.is_empty() || set.skill.len() > 64 {
        return Err(invalid(format!(
            "skill name must be 1..=64 chars, got {}",
            set.skill.len()
        )));
    }
    if set.version.is_empty() {
        return Err(invalid("version must not be empty".to_string()));
    }
    if set.examples.is_empty() {
        return Err(invalid("examples must not be empty".to_string()));
    }
    let mut ids = std::collections::HashSet::new();
    for example in &set.examples {
        if example.id.is_empty() {
            return Err(invalid("example id must not be empty".to_string()));
        }
        if !ids.insert(&example.id) {
            return Err(invalid(format!("duplicate example id {}", example.id)));
        }
        if !matches!(example.split.as_str(), "train" | "val" | "holdout") {
            return Err(invalid(format!(
                "example {} has invalid split {}",
                example.id, example.split
            )));
        }
        if example.task.trim().is_empty()
            || example.expected_outcome.trim().is_empty()
            || example.deterministic_check.trim().is_empty()
        {
            return Err(invalid(format!(
                "example {} is missing task / expected_outcome / deterministic_check",
                example.id
            )));
        }
        if example.split == "holdout" && !example.checkable {
            return Err(invalid(format!(
                "holdout example {} must be checkable",
                example.id
            )));
        }
        if let Some(MachineCheck::Command { argv, .. }) = &example.check
            && argv.is_empty()
        {
            return Err(invalid(format!(
                "example {} has an empty command argv",
                example.id
            )));
        }
    }
    Ok(())
}

/// Canonical serialisation of a set list for pinning: sets sorted by
/// skill, examples sorted by id, compact JSON. The same sets always
/// produce the same bytes, so the evaluator pin is stable.
pub fn canonical_eval_sets(sets: &[EvalSet]) -> String {
    let mut sorted: Vec<EvalSet> = sets.to_vec();
    sorted.sort_by(|a, b| a.skill.cmp(&b.skill));
    for set in &mut sorted {
        set.examples.sort_by(|a, b| a.id.cmp(&b.id));
    }
    serde_json::to_string(&sorted).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn example(id: &str, split: &str) -> EvalExample {
        EvalExample {
            id: id.to_string(),
            split: split.to_string(),
            task: "Do the thing.".to_string(),
            expected_outcome: "The thing is done.".to_string(),
            deterministic_check: "Run the check (exit 0).".to_string(),
            checkable: true,
            check: None,
        }
    }

    fn set() -> EvalSet {
        EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example("test-first-01", "train"),
                example("test-first-02", "val"),
                example("test-first-03", "holdout"),
            ],
        }
    }

    #[test]
    fn load_validates_and_splits() {
        let dir = std::env::temp_dir().join(format!("defter-eval-set-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(
            dir.join("test-first-change.json"),
            serde_json::to_string(&set()).unwrap(),
        )
        .unwrap();
        let sets = load_eval_sets(&dir).expect("valid set loads");
        assert_eq!(sets.len(), 1);
        assert_eq!(sets[0].holdout().len(), 1);
        assert_eq!(sets[0].val().len(), 1);
        assert_eq!(sets[0].holdout()[0].id, "test-first-03");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn holdout_must_be_checkable() {
        let mut bad = set();
        bad.examples[2].checkable = false;
        let err = validate_eval_set(Path::new("x.json"), &bad).expect_err("must fail");
        assert!(matches!(err, EvalSetError::Invalid { .. }));
        assert!(err.to_string().contains("must be checkable"));
    }

    #[test]
    fn duplicate_ids_and_bad_splits_fail() {
        let mut bad = set();
        bad.examples[1].id = "test-first-01".to_string();
        assert!(validate_eval_set(Path::new("x.json"), &bad).is_err());
        let mut bad = set();
        bad.examples[0].split = "eval".to_string();
        assert!(validate_eval_set(Path::new("x.json"), &bad).is_err());
    }

    #[test]
    fn canonical_form_is_order_independent() {
        let mut a = set();
        let mut b = set();
        b.examples.reverse();
        assert_eq!(
            canonical_eval_sets(&[a.clone()]),
            canonical_eval_sets(&[b.clone()])
        );
        a.examples[0].task = "Changed.".to_string();
        assert_ne!(canonical_eval_sets(&[a]), canonical_eval_sets(&[b]));
    }
}
