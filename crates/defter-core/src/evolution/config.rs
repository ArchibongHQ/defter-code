//! Evolution configuration — Phase 2, DF-2.04.
//!
//! The values come from `config.toml` `[evolution]` via
//! [`AppConfig`](crate::llm::AppConfig), mirroring how the curator
//! reads `[curator]`. Defaults match the spec: 10 iterations, a
//! population of 5, eval sets of 20 (15–30 per skill), reflection
//! on the strong model, benchmark checks run with parallelism 4.

use crate::llm::AppConfig;

/// Evolution iterations per run: one reflection call each.
pub const DEFAULT_ITERATIONS: u32 = 10;

/// Population cap: candidates kept across iterations (baseline
/// included).
pub const DEFAULT_POPULATION: u32 = 5;

/// Eval-set size: the most train+val examples scored per candidate
/// (first N by id, deterministic). Every holdout example is always
/// kept — holdout is never truncated.
pub const DEFAULT_EVAL_SET_SIZE: usize = 20;

/// Benchmark-runner parallelism: workers running the sampled train
/// machine checks.
pub const DEFAULT_PARALLELISM: usize = 4;

/// Evolution configuration, resolved from the app config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EvolutionConfig {
    /// Iterations per run (1–50).
    pub iterations: u32,
    /// Population cap (2–20).
    pub population: u32,
    /// Eval-set size cap (1–100).
    pub eval_set_size: usize,
    /// Check-runner parallelism (1–16).
    pub parallelism: usize,
    /// Provider row the reflection calls use (`None` = the default
    /// provider — the strong model; scoring needs no model, the
    /// deterministic evaluator does it).
    pub reflection_provider: Option<String>,
}

impl Default for EvolutionConfig {
    fn default() -> Self {
        Self {
            iterations: DEFAULT_ITERATIONS,
            population: DEFAULT_POPULATION,
            eval_set_size: DEFAULT_EVAL_SET_SIZE,
            parallelism: DEFAULT_PARALLELISM,
            reflection_provider: None,
        }
    }
}

impl EvolutionConfig {
    /// Resolve from the app config (which already clamps the raw
    /// values at load time).
    #[must_use]
    pub fn from_app_config(cfg: &AppConfig) -> Self {
        Self {
            iterations: cfg.evolution_iterations,
            population: cfg.evolution_population,
            eval_set_size: cfg.evolution_eval_set_size,
            parallelism: cfg.evolution_parallelism,
            reflection_provider: cfg.evolution_reflection_provider.clone(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let cfg = EvolutionConfig::default();
        assert_eq!(cfg.iterations, 10);
        assert_eq!(cfg.population, 5);
        assert_eq!(cfg.eval_set_size, 20);
        assert_eq!(cfg.parallelism, 4);
        assert!(cfg.reflection_provider.is_none());
    }

    #[test]
    fn from_app_config_picks_up_evolution_values() {
        let mut app = AppConfig::meta_default();
        app.evolution_iterations = 3;
        app.evolution_population = 2;
        app.evolution_eval_set_size = 15;
        app.evolution_parallelism = 2;
        app.evolution_reflection_provider = Some("meta".to_string());
        let cfg = EvolutionConfig::from_app_config(&app);
        assert_eq!(cfg.iterations, 3);
        assert_eq!(cfg.population, 2);
        assert_eq!(cfg.eval_set_size, 15);
        assert_eq!(cfg.parallelism, 2);
        assert_eq!(cfg.reflection_provider.as_deref(), Some("meta"));
    }
}
