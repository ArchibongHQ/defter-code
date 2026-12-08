//! Curator configuration — Phase 2, DF-2.03.
//!
//! Resolved from the app config. The thresholds live in `config.toml`
//! `[curator]` (stale days, archive days, disabled list); the run
//! cadence lives in the existing `[triggers]` table (`curator_interval_days`,
//! `curator_idle_hours`) per the frozen provider-config contract.
//! Pinning lives in skill frontmatter only — a config pinned list
//! would be a second source of truth for the same fact, so there is
//! none.

use crate::llm::AppConfig;

/// Unused this many whole days → the skill is marked stale
/// (reported, not moved).
pub const DEFAULT_STALE_DAYS: u32 = 14;

/// Unused this many whole days → the skill is archived (moved to
/// `.archive/`, never deleted).
pub const DEFAULT_ARCHIVE_DAYS: u32 = 30;

/// A curator run is due when idle AND this many days have passed
/// since the last run.
pub const DEFAULT_INTERVAL_DAYS: u32 = 7;

/// Idle means no session activity for at least this many hours.
pub const DEFAULT_IDLE_HOURS: u32 = 2;

/// Curator configuration, resolved from the app config.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratorConfig {
    /// Whole days of disuse before a skill is marked stale.
    pub stale_days: u32,
    /// Whole days of disuse before a skill is archived.
    pub archive_days: u32,
    /// Days between inactivity-triggered runs.
    pub interval_days: u32,
    /// Hours of session inactivity before a run is due.
    pub idle_hours: u32,
    /// Skill names that are never offered for archival, even when
    /// stale (config `curator.disabled`).
    pub disabled: Vec<String>,
}

impl Default for CuratorConfig {
    fn default() -> Self {
        Self {
            stale_days: DEFAULT_STALE_DAYS,
            archive_days: DEFAULT_ARCHIVE_DAYS,
            interval_days: DEFAULT_INTERVAL_DAYS,
            idle_hours: DEFAULT_IDLE_HOURS,
            disabled: Vec::new(),
        }
    }
}

impl CuratorConfig {
    /// Resolve from the app config (which already clamps the raw
    /// values at load time).
    #[must_use]
    pub fn from_app_config(cfg: &AppConfig) -> Self {
        Self {
            stale_days: cfg.curator_stale_days,
            archive_days: cfg.curator_archive_days,
            interval_days: cfg.curator_interval_days,
            idle_hours: cfg.curator_idle_hours,
            disabled: cfg.curator_disabled_skills.clone(),
        }
    }

    /// Is this skill name on the disabled list?
    #[must_use]
    pub fn is_disabled(&self, name: &str) -> bool {
        self.disabled.iter().any(|d| d == name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_the_spec() {
        let cfg = CuratorConfig::default();
        assert_eq!(cfg.stale_days, 14);
        assert_eq!(cfg.archive_days, 30);
        assert_eq!(cfg.interval_days, 7);
        assert_eq!(cfg.idle_hours, 2);
        assert!(cfg.disabled.is_empty());
        assert!(!cfg.is_disabled("anything"));
    }

    #[test]
    fn disabled_list_matches_by_exact_name() {
        let cfg = CuratorConfig {
            disabled: vec!["old-helper".to_string()],
            ..CuratorConfig::default()
        };
        assert!(cfg.is_disabled("old-helper"));
        assert!(!cfg.is_disabled("old-helper-2"));
        assert!(!cfg.is_disabled("OLD-HELPER"));
    }

    #[test]
    fn from_app_config_picks_up_curator_values() {
        let mut app = AppConfig::meta_default();
        app.curator_stale_days = 3;
        app.curator_archive_days = 9;
        app.curator_interval_days = 2;
        app.curator_idle_hours = 5;
        app.curator_disabled_skills = vec!["frozen-one".to_string()];
        let cfg = CuratorConfig::from_app_config(&app);
        assert_eq!(cfg.stale_days, 3);
        assert_eq!(cfg.archive_days, 9);
        assert_eq!(cfg.interval_days, 2);
        assert_eq!(cfg.idle_hours, 5);
        assert!(cfg.is_disabled("frozen-one"));
    }
}
