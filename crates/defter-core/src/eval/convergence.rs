//! Convergence stop rule — ends a learning/evolution run early
//! instead of burning iterations on a plateau.
//!
//! This is DefterCode's own design, not an imported behaviour: stop on
//! N consecutive noise-discards (a discard whose per-category scores
//! are identical to baseline — no signal) or on oscillation (A improves,
//! B reverts A, A improves again: the same skill-body hash is kept,
//! replaced, then proposed again).
//!
//! N is decided at build time (3) and recorded in the evaluator
//! version; the tracker only counts, it never changes N.

/// What the tracker decided after one more observation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConvergenceDecision {
    /// Keep going.
    Continue,
    /// Stop: N consecutive noise-discards.
    StopNoise {
        /// How many consecutive noise-discards were seen.
        count: u32,
    },
    /// Stop: oscillation detected.
    StopOscillation,
}

/// Tracks one learning/evolution run's keep/discard history and
/// decides when to stop early.
///
/// Feed each scored variant in order with [`ConvergenceTracker::observe`].
/// A kept variant records its body hash; a noise-discard increments the
/// streak; any other outcome resets the streak. Oscillation is detected
/// when a body hash that was previously kept is proposed again after a
/// different body was kept in between.
#[derive(Debug, Default)]
pub struct ConvergenceTracker {
    /// Consecutive noise-discards so far.
    noise_streak: u32,
    /// Noise-discards that stop the run.
    noise_limit: u32,
    /// Body hashes kept so far, in order (most recent last).
    kept_hashes: Vec<String>,
    /// Body hashes seen (kept or discarded), for oscillation detection.
    seen_hashes: Vec<String>,
}

impl ConvergenceTracker {
    /// New tracker with the evaluator's noise limit.
    pub fn new(noise_limit: u32) -> Self {
        Self {
            noise_streak: 0,
            noise_limit: noise_limit.max(1),
            kept_hashes: Vec::new(),
            seen_hashes: Vec::new(),
        }
    }

    /// Observe one scored variant. `body_hash` is the SHA-256 of the
    /// variant's body text; `kept` is the evaluator's verdict;
    /// `noise` is the report's noise flag (true only on discards with
    /// identical scores everywhere).
    pub fn observe(&mut self, body_hash: &str, kept: bool, noise: bool) -> ConvergenceDecision {
        if kept {
            self.noise_streak = 0;
            // Oscillation: this exact body was kept before, then a
            // different body was kept after it, and now it is back.
            if self.kept_hashes.contains(&body_hash.to_string())
                && self
                    .kept_hashes
                    .last()
                    .is_some_and(|last| last != body_hash)
            {
                return ConvergenceDecision::StopOscillation;
            }
            self.kept_hashes.push(body_hash.to_string());
            self.seen_hashes.push(body_hash.to_string());
            ConvergenceDecision::Continue
        } else if noise {
            self.noise_streak += 1;
            self.seen_hashes.push(body_hash.to_string());
            if self.noise_streak >= self.noise_limit {
                ConvergenceDecision::StopNoise {
                    count: self.noise_streak,
                }
            } else {
                ConvergenceDecision::Continue
            }
        } else {
            // A discard with signal (a real regression or a hard-gate
            // failure) resets the streak: the run is still learning.
            self.noise_streak = 0;
            self.seen_hashes.push(body_hash.to_string());
            ConvergenceDecision::Continue
        }
    }

    /// Current consecutive noise-discard streak.
    pub fn noise_streak(&self) -> u32 {
        self.noise_streak
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plateauing_run_stops_early_on_n_noise_discards() {
        let mut tracker = ConvergenceTracker::new(3);
        assert_eq!(
            tracker.observe("a", false, true),
            ConvergenceDecision::Continue
        );
        assert_eq!(
            tracker.observe("b", false, true),
            ConvergenceDecision::Continue
        );
        assert_eq!(tracker.noise_streak(), 2);
        assert_eq!(
            tracker.observe("c", false, true),
            ConvergenceDecision::StopNoise { count: 3 }
        );
    }

    #[test]
    fn a_signal_discard_resets_the_streak() {
        let mut tracker = ConvergenceTracker::new(3);
        tracker.observe("a", false, true);
        tracker.observe("b", false, true);
        // A discard with signal (a regression) is still learning.
        assert_eq!(
            tracker.observe("c", false, false),
            ConvergenceDecision::Continue
        );
        assert_eq!(tracker.noise_streak(), 0);
        tracker.observe("d", false, true);
        assert_eq!(tracker.noise_streak(), 1);
    }

    #[test]
    fn a_keep_resets_the_streak() {
        let mut tracker = ConvergenceTracker::new(3);
        tracker.observe("a", false, true);
        tracker.observe("b", false, true);
        assert_eq!(
            tracker.observe("c", true, false),
            ConvergenceDecision::Continue
        );
        assert_eq!(tracker.noise_streak(), 0);
    }

    #[test]
    fn oscillation_a_b_a_stops_the_run() {
        let mut tracker = ConvergenceTracker::new(3);
        assert_eq!(
            tracker.observe("hash-a", true, false),
            ConvergenceDecision::Continue
        );
        assert_eq!(
            tracker.observe("hash-b", true, false),
            ConvergenceDecision::Continue
        );
        assert_eq!(
            tracker.observe("hash-a", true, false),
            ConvergenceDecision::StopOscillation
        );
    }

    #[test]
    fn keeping_the_same_body_twice_is_not_oscillation() {
        let mut tracker = ConvergenceTracker::new(3);
        tracker.observe("hash-a", true, false);
        assert_eq!(
            tracker.observe("hash-a", true, false),
            ConvergenceDecision::Continue
        );
    }
}
