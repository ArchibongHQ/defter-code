//! Candidate assessment for the curator — Phase 2, DF-2.03.
//!
//! Pure decision-making: for every live skill, work out its last
//! activity and its verdict from the thresholds. No file is moved
//! here; the pass acts on these assessments.
//!
//! Last activity is the later of the store's last-used timestamp
//! (the newest `skill_usage` event, or the `skills` rollup) and the
//! skill's frontmatter `revised_at` date (midnight UTC). A skill
//! with neither is undatable and is never archived — the curator
//! fails closed on what it cannot date.
//!
//! Verdicts, in the order they are decided:
//! * **Exempt** — pinned, on the config disabled list, or bundled
//!   (the seed library). Exempt skills are never offered for
//!   archival, whatever their age.
//! * **Archive** — unused for at least `archive_days` (default 30).
//! * **Stale** — unused for at least `stale_days` (default 14) but
//!   less than `archive_days`. Stale is reported only: there is no
//!   `stale` status in the frozen schema, so nothing is written to
//!   the skill itself.
//! * **Fresh** — used or revised within the stale window.
//! * **Unknown** — no usable last-activity anchor. Never archived.

use crate::skills::frontmatter::parse_skill_file_in;
use crate::skills::{SkillIndex, SkillStatus};
use crate::store::Store;

use super::config::CuratorConfig;
use super::error::CuratorError;
use super::time::{date_to_midnight_rfc3339, days_between, parse_rfc3339_to_secs};

/// Why a skill is exempt from archival.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExemptReason {
    /// Frontmatter `pinned: true` (the curator lock).
    Pinned,
    /// Named in config `curator.disabled`.
    Disabled,
    /// Shipped with the starter library (`source: bundled:*`); the
    /// seed library is never curated away.
    Bundled,
}

impl ExemptReason {
    /// The reason in plain words, for reports and the ledger.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Pinned => "pinned",
            Self::Disabled => "disabled in config",
            Self::Bundled => "bundled (seed library)",
        }
    }
}

/// The curator's verdict for one skill.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// Used or revised within the stale window.
    Fresh,
    /// Unused for at least `stale_days`, less than `archive_days` —
    /// reported, not moved.
    Stale,
    /// Unused for at least `archive_days` — archive it.
    Archive,
    /// Never offered for archival, whatever its age.
    Exempt(ExemptReason),
    /// No usable last-activity anchor — never archived.
    Unknown,
}

/// One skill's assessment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillAssessment {
    /// Skill name.
    pub name: String,
    /// Last activity as an RFC 3339 timestamp, or `None` when the
    /// skill has no usable anchor.
    pub last_activity: Option<String>,
    /// Whole days between last activity and the run's `now`, or
    /// `None` when there is no anchor.
    pub age_days: Option<i64>,
    /// The verdict.
    pub verdict: Verdict,
    /// Current frontmatter status (`trusted` / `proposed`).
    pub status: SkillStatus,
}

impl SkillAssessment {
    /// The verdict in plain words, for reports and the ledger.
    #[must_use]
    pub fn verdict_str(&self) -> &'static str {
        match self.verdict {
            Verdict::Fresh => "fresh",
            Verdict::Stale => "stale",
            Verdict::Archive => "archive",
            Verdict::Exempt(reason) => reason.as_str(),
            Verdict::Unknown => "unknown (no usable last-activity anchor)",
        }
    }
}

/// Assess every live skill in `skills_dir` against the store's usage
/// history at time `now` (RFC 3339). Deterministic: the same library,
/// store, config, and `now` always give the same assessments.
/// Skills whose files fail to parse are assessed `Unknown`, never
/// archived.
pub fn assess_library(
    store: &Store,
    skills_dir: &std::path::Path,
    cfg: &CuratorConfig,
    now: &str,
) -> Result<Vec<SkillAssessment>, CuratorError> {
    if parse_rfc3339_to_secs(now).is_none() {
        return Err(CuratorError::Config(format!(
            "curator run time `{now}` is not an RFC 3339 timestamp"
        )));
    }
    let index = SkillIndex::load(skills_dir)?;
    let mut out: Vec<SkillAssessment> = Vec::new();
    for entry in index.entries() {
        let parsed = parse_skill_file_in(skills_dir, &entry.path);
        let (pinned, source, revised_at) = match &parsed {
            Ok(file) => (
                file.frontmatter.pinned,
                file.frontmatter.source.clone(),
                file.frontmatter.revised_at.clone(),
            ),
            Err(_) => {
                out.push(SkillAssessment {
                    name: entry.name.clone(),
                    last_activity: None,
                    age_days: None,
                    verdict: Verdict::Unknown,
                    status: entry.status,
                });
                continue;
            }
        };
        let last_used = store.skill_last_used_at(&entry.name)?;
        let mut anchors: Vec<String> = Vec::new();
        if let Some(used) = &last_used
            && parse_rfc3339_to_secs(used).is_some()
        {
            anchors.push(used.clone());
        }
        if let Some(date) = &revised_at
            && let Some(midnight) = date_to_midnight_rfc3339(date)
        {
            anchors.push(midnight);
        }
        // Lexicographic order is chronological order for Zulu
        // RFC 3339 timestamps.
        anchors.sort();
        let last_activity = anchors.into_iter().next_back();
        let age_days = last_activity
            .as_deref()
            .and_then(|anchor| days_between(anchor, now));
        let verdict = decide(pinned, &source, cfg, &entry.name, age_days);
        out.push(SkillAssessment {
            name: entry.name.clone(),
            last_activity,
            age_days,
            verdict,
            status: entry.status,
        });
    }
    // Files the index could not load at all: report them as unknown
    // by directory name, never archived.
    for err in index.errors() {
        let name = err
            .path
            .parent()
            .and_then(|p| p.file_name())
            .and_then(|n| n.to_str())
            .unwrap_or("?")
            .to_string();
        if out.iter().any(|a| a.name == name) {
            continue;
        }
        out.push(SkillAssessment {
            name,
            last_activity: None,
            age_days: None,
            verdict: Verdict::Unknown,
            status: SkillStatus::Proposed,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

/// The verdict for one skill, exemptions first.
fn decide(
    pinned: bool,
    source: &str,
    cfg: &CuratorConfig,
    name: &str,
    age_days: Option<i64>,
) -> Verdict {
    if pinned {
        return Verdict::Exempt(ExemptReason::Pinned);
    }
    if cfg.is_disabled(name) {
        return Verdict::Exempt(ExemptReason::Disabled);
    }
    if source.starts_with("bundled:") {
        return Verdict::Exempt(ExemptReason::Bundled);
    }
    match age_days {
        None => Verdict::Unknown,
        Some(age) if age >= i64::from(cfg.archive_days) => Verdict::Archive,
        Some(age) if age >= i64::from(cfg.stale_days) => Verdict::Stale,
        Some(_) => Verdict::Fresh,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::fs;
    use std::path::{Path, PathBuf};

    fn test_store() -> Store {
        let dir =
            std::env::temp_dir().join(format!("defter-curator-test-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Store::open(dir.join("test.db")).unwrap()
    }

    fn skills_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "defter-curator-skills-{tag}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_skill(dir: &Path, name: &str, extra_frontmatter: &str, revised_at: &str) {
        let skill_dir = dir.join("general").join(name);
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("AGENT.md"),
            format!(
                "---\nname: {name}\ndescription: A skill under test\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\nrevised_at: {revised_at}\n{extra_frontmatter}---\n\n# {name}\n\nBody.\n"
            ),
        )
        .unwrap();
    }

    fn seed_usage(store: &Store, name: &str, session: &str, used_at: &str) {
        // skill_usage references skills(name) and sessions(id): both
        // rows must exist first.
        store.record_message(session, "user", "hi").unwrap();
        let conn = store.test_conn();
        conn.execute(
            "INSERT INTO skills (name, category, description, version, origin, status, body, file_path, source, created_at, updated_at) \
             VALUES (?1, 'general', 'A skill under test', '1.0.0', 'user', 'trusted', 'Body.', 'general/x/AGENT.md', 'user', ?2, ?2)",
            rusqlite::params![name, used_at],
        )
        .unwrap();
        conn.execute(
            "INSERT INTO skill_usage (skill_name, session_id, turn_index, outcome, used_at) \
             VALUES (?1, ?2, 0, 'unknown', ?3)",
            rusqlite::params![name, session, used_at],
        )
        .unwrap();
    }

    fn by_name(assessments: &[SkillAssessment], name: &str) -> SkillAssessment {
        assessments
            .iter()
            .find(|a| a.name == name)
            .unwrap_or_else(|| panic!("no assessment for {name}"))
            .clone()
    }

    const NOW: &str = "2026-12-08T01:00:00Z";

    #[test]
    fn fourteen_days_unused_is_stale_thirty_is_archived() {
        let store = test_store();
        let dir = skills_dir("thresholds");
        write_skill(&dir, "fresh-one", "", "2026-12-07");
        write_skill(&dir, "stale-one", "", "2026-11-24");
        write_skill(&dir, "old-one", "", "2026-11-08");
        let cfg = CuratorConfig::default();
        let assessments = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(by_name(&assessments, "fresh-one").verdict, Verdict::Fresh);
        let stale = by_name(&assessments, "stale-one");
        assert_eq!(stale.verdict, Verdict::Stale);
        assert_eq!(stale.age_days, Some(14));
        let old = by_name(&assessments, "old-one");
        assert_eq!(old.verdict, Verdict::Archive);
        assert_eq!(old.age_days, Some(30));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn thirteen_days_is_still_fresh() {
        let store = test_store();
        let dir = skills_dir("thirteen");
        write_skill(&dir, "almost-stale", "", "2026-11-25");
        let cfg = CuratorConfig::default();
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(by_name(&a, "almost-stale").verdict, Verdict::Fresh);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn usage_beats_revision_date_as_the_anchor() {
        let store = test_store();
        let dir = skills_dir("usage-anchor");
        // Revised 40 days ago, but used 5 days ago: fresh.
        write_skill(&dir, "used-recently", "", "2026-10-29");
        seed_usage(&store, "used-recently", "sess-1", "2026-12-03T10:00:00Z");
        let cfg = CuratorConfig::default();
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        let got = by_name(&a, "used-recently");
        assert_eq!(got.verdict, Verdict::Fresh);
        assert_eq!(got.last_activity.as_deref(), Some("2026-12-03T10:00:00Z"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn pinned_is_exempt_at_any_age() {
        let store = test_store();
        let dir = skills_dir("pinned");
        write_skill(&dir, "pinned-old", "pinned: true\n", "2026-01-01");
        let cfg = CuratorConfig::default();
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(
            by_name(&a, "pinned-old").verdict,
            Verdict::Exempt(ExemptReason::Pinned)
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn disabled_names_are_never_offered() {
        let store = test_store();
        let dir = skills_dir("disabled");
        write_skill(&dir, "disabled-old", "", "2026-01-01");
        let cfg = CuratorConfig {
            disabled: vec!["disabled-old".to_string()],
            ..CuratorConfig::default()
        };
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(
            by_name(&a, "disabled-old").verdict,
            Verdict::Exempt(ExemptReason::Disabled)
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bundled_skills_are_exempt() {
        let store = test_store();
        let dir = skills_dir("bundled");
        let skill_dir = dir.join("general").join("bundled-old");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("AGENT.md"),
            "---\nname: bundled-old\ndescription: A bundled skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: bundled:bundled-old\nrevised_at: 2026-01-01\n---\n\n# bundled-old\n\nBody.\n",
        )
        .unwrap();
        let cfg = CuratorConfig::default();
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(
            by_name(&a, "bundled-old").verdict,
            Verdict::Exempt(ExemptReason::Bundled)
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn no_anchor_is_unknown_never_archived() {
        let store = test_store();
        let dir = skills_dir("unknown");
        // No revised_at, no usage rows: undatable.
        let skill_dir = dir.join("general").join("undated");
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("AGENT.md"),
            "---\nname: undated\ndescription: A skill under test\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# undated\n\nBody.\n",
        )
        .unwrap();
        let cfg = CuratorConfig::default();
        let a = assess_library(&store, &dir, &cfg, NOW).unwrap();
        assert_eq!(by_name(&a, "undated").verdict, Verdict::Unknown);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bad_run_time_is_a_config_error() {
        let store = test_store();
        let dir = skills_dir("badtime");
        let cfg = CuratorConfig::default();
        assert!(matches!(
            assess_library(&store, &dir, &cfg, "not-a-time"),
            Err(CuratorError::Config(_))
        ));
        fs::remove_dir_all(&dir).ok();
    }
}
