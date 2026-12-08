//! Learning-pass configuration — Phase 2, DF-2.01.
//!
//! The values come from `config.toml` `[triggers]` (parsed since
//! Phase 1) via [`AppConfig`](crate::llm::AppConfig); the spec's
//! `[learning]` table was deliberately not added as a second source
//! of truth — see the `AppConfig` field docs. Defaults match the
//! spec: memory review every 10 user turns, skill review at 10 tool
//! iterations in a turn, fork capped at 16 iterations, fork input at
//! 75% of context capped at 600k tokens.

use crate::llm::AppConfig;

/// Memory review cadence: one review per this many user turns.
pub const DEFAULT_MEMORY_REVIEW_EVERY_N_TURNS: u32 = 10;

/// Skill review threshold: a turn that used at least this many tool
/// iterations triggers a skill review.
pub const DEFAULT_SKILL_REVIEW_MIN_ITERATIONS: u32 = 10;

/// Fork iteration cap: the background fork stops after this many
/// provider steps, whether or not it has proposed anything.
pub const DEFAULT_MAX_ITERATIONS: u32 = 16;

/// Fork input budget: this fraction of the context window.
pub const DEFAULT_INPUT_BUDGET_FRACTION: f64 = 0.75;

/// Hard ceiling on fork input tokens, whatever the context window.
pub const MAX_INPUT_TOKENS: u64 = 600_000;

/// How many times a pass may requeue itself after an abandon before
/// it stops trying (a stuck pass must not spin forever).
pub const DEFAULT_REQUEUE_MAX: u32 = 3;

/// Effective context size used for the input budget when the config
/// leaves `max_context_tokens` at 0 (uncapped / unknown). 200k is the
/// working default: the budget is then 150k tokens, well under the
/// 600k ceiling.
pub const DEFAULT_EFFECTIVE_CONTEXT_TOKENS: u64 = 200_000;

/// Learning-pass configuration, resolved from the app config.
#[derive(Debug, Clone, PartialEq)]
pub struct LearningConfig {
    /// One memory review per this many user turns.
    pub memory_every_n_turns: u32,
    /// A turn using at least this many tool iterations triggers a
    /// skill review.
    pub skill_min_iterations: u32,
    /// Fork iteration cap.
    pub max_iterations: u32,
    /// Fork input budget as a fraction of context (0.05–1.0).
    pub input_budget_fraction: f64,
    /// Max requeues after an abandon.
    pub requeue_max: u32,
    /// Fork on/off switch (config `learning_fork_enabled`).
    pub fork_enabled: bool,
    /// Recovered-failure reviews on/off (config
    /// `recovered_failure_review`).
    pub recovered_failure_review: bool,
    /// Context window the input budget is a fraction of (0 = the
    /// working default, see [`DEFAULT_EFFECTIVE_CONTEXT_TOKENS`]).
    pub max_context_tokens: u64,
}

impl Default for LearningConfig {
    fn default() -> Self {
        Self {
            memory_every_n_turns: DEFAULT_MEMORY_REVIEW_EVERY_N_TURNS,
            skill_min_iterations: DEFAULT_SKILL_REVIEW_MIN_ITERATIONS,
            max_iterations: DEFAULT_MAX_ITERATIONS,
            input_budget_fraction: DEFAULT_INPUT_BUDGET_FRACTION,
            requeue_max: DEFAULT_REQUEUE_MAX,
            fork_enabled: true,
            recovered_failure_review: true,
            max_context_tokens: 0,
        }
    }
}

impl LearningConfig {
    /// Resolve from the app config (which already clamps the raw
    /// trigger values at load time).
    pub fn from_app_config(cfg: &AppConfig) -> Self {
        Self {
            memory_every_n_turns: cfg.memory_review_every_n_turns,
            skill_min_iterations: cfg.skill_review_min_iterations,
            max_iterations: cfg.learning_pass_max_iterations,
            input_budget_fraction: cfg.learning_pass_input_budget_fraction,
            requeue_max: cfg.learning_pass_requeue_max,
            fork_enabled: cfg.learning_fork_enabled,
            recovered_failure_review: cfg.recovered_failure_review,
            max_context_tokens: cfg.caps.max_context_tokens,
        }
    }

    /// Fork input-token budget: the configured fraction of context,
    /// capped at [`MAX_INPUT_TOKENS`].
    pub fn input_token_budget(&self) -> u64 {
        let context = if self.max_context_tokens == 0 {
            DEFAULT_EFFECTIVE_CONTEXT_TOKENS
        } else {
            self.max_context_tokens
        };
        ((context as f64 * self.input_budget_fraction) as u64).min(MAX_INPUT_TOKENS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let cfg = LearningConfig::default();
        assert_eq!(cfg.memory_every_n_turns, 10);
        assert_eq!(cfg.skill_min_iterations, 10);
        assert_eq!(cfg.max_iterations, 16);
        assert_eq!(cfg.input_budget_fraction, 0.75);
        assert_eq!(cfg.requeue_max, 3);
        assert!(cfg.fork_enabled);
    }

    #[test]
    fn input_budget_is_fraction_of_context_capped_at_600k() {
        // 75% of 800k would be 600k — the cap binds exactly.
        let cfg = LearningConfig {
            max_context_tokens: 800_000,
            ..LearningConfig::default()
        };
        assert_eq!(cfg.input_token_budget(), 600_000);
        // 75% of 200k = 150k, under the cap.
        let cfg = LearningConfig {
            max_context_tokens: 200_000,
            ..LearningConfig::default()
        };
        assert_eq!(cfg.input_token_budget(), 150_000);
        // Uncapped context falls back to the working default (150k).
        assert_eq!(LearningConfig::default().input_token_budget(), 150_000);
        // A 1M-token window still caps at 600k.
        let cfg = LearningConfig {
            max_context_tokens: 1_000_000,
            ..LearningConfig::default()
        };
        assert_eq!(cfg.input_token_budget(), 600_000);
    }
}
