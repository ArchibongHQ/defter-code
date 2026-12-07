//! Evaluator pinning — the version + SHA-256 that make the evaluator
//! frozen.
//!
//! The pin covers the eval sets (their canonical JSON) and the gate
//! thresholds (convergence N, drift threshold, static-check list
//! version). Any change to a threshold or an eval example changes the
//! pin, so a score is always traceable to the exact evaluator that
//! produced it. A new version is a human-approved bump, never an
//! automatic write.

use crate::store::migrations::sha256_hex;

/// The frozen evaluator version. v1.0.0 is the first evaluator: 10 seed
/// skills as categories, static quality score + behavioural outcomes
/// supplied by the caller, convergence N = 3, drift threshold 0.50.
#[derive(Debug, Clone, PartialEq)]
pub struct EvaluatorVersion {
    /// Semantic version of the evaluator, e.g. `"1.0.0"`.
    pub version: &'static str,
    /// SHA-256 pin over the eval sets + thresholds (hex, lowercase).
    pub sha256: String,
    /// Consecutive noise-discards that stop a run early.
    pub noise_discard_limit: u32,
    /// Minimum Jaccard word-set similarity vs the original body.
    /// A variant below this is semantic drift, not a refinement.
    pub drift_threshold: f64,
    /// Version of the static-check list (bumps when a check is added,
    /// removed, or reworded).
    pub static_checks_version: u32,
}

impl EvaluatorVersion {
    /// The v1.0.0 evaluator, pinned over the given canonical eval-set
    /// text. `eval_sets_canonical` must be the deterministic
    /// serialisation of every eval set the evaluator scores (see
    /// [`crate::eval::set::canonical_eval_sets`]).
    pub fn v1_0_0(eval_sets_canonical: &str) -> Self {
        Self {
            version: "1.0.0",
            sha256: pin_evaluator(eval_sets_canonical, 3, 0.50, 1),
            noise_discard_limit: 3,
            drift_threshold: 0.50,
            static_checks_version: 1,
        }
    }
}

/// Compute the evaluator pin: SHA-256 over a canonical string of the
/// eval sets plus the gate thresholds. The format is fixed and
/// versioned by construction — changing any input changes the pin.
pub fn pin_evaluator(
    eval_sets_canonical: &str,
    noise_discard_limit: u32,
    drift_threshold: f64,
    static_checks_version: u32,
) -> String {
    let canonical = format!(
        "defter-evaluator-pin-v1\nnoise_discard_limit={noise_discard_limit}\n\
         drift_threshold={drift_threshold:.2}\nstatic_checks_version={static_checks_version}\n\
         eval_sets:\n{eval_sets_canonical}"
    );
    sha256_hex(&canonical)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pin_is_deterministic_and_sensitive_to_every_input() {
        let a = pin_evaluator("sets-a", 3, 0.50, 1);
        assert_eq!(a, pin_evaluator("sets-a", 3, 0.50, 1));
        assert_eq!(a.len(), 64);
        assert_ne!(a, pin_evaluator("sets-b", 3, 0.50, 1));
        assert_ne!(a, pin_evaluator("sets-a", 4, 0.50, 1));
        assert_ne!(a, pin_evaluator("sets-a", 3, 0.60, 1));
        assert_ne!(a, pin_evaluator("sets-a", 3, 0.50, 2));
    }

    #[test]
    fn v1_0_0_records_the_decided_thresholds() {
        let v = EvaluatorVersion::v1_0_0("canonical");
        assert_eq!(v.version, "1.0.0");
        assert_eq!(v.noise_discard_limit, 3);
        assert_eq!(v.drift_threshold, 0.50);
        assert_eq!(v.static_checks_version, 1);
        assert_eq!(v.sha256.len(), 64);
    }
}
