//! The curator pass — Phase 2, DF-2.03.
//!
//! Deterministic, no LLM calls. One run:
//!
//! 1. Refuses when paused, or when the calling session is a cron
//!    session (the curator is inactivity-triggered or explicit only
//!    — never on a cron schedule, never inside a cron session).
//! 2. Assesses every live skill (see [`assess_library`]).
//! 3. Takes a snapshot of the skill library (see
//!    [`take_snapshot`]) — before any mutation, on every real run.
//! 4. Archives each `Archive` candidate through [`delete_skill`]
//!    (archive, never delete) and syncs the store row when one
//!    exists.
//! 5. Records the run in the ledger (`kind='curator_run'`) and
//!    stamps `curator_state.last_run_at`.
//!
//! A dry run assesses and reports only: no snapshot, no archive, no
//! state change. The inactivity gate ([`curator_due`]) decides
//! whether a run is due at all: paused, first observation (seeds
//! `last_run_at` and defers one interval), interval not elapsed, or
//! the box not idle long enough.

use std::path::Path;

use crate::skills::write::{Provenance, ProvenanceSource, delete_skill};
use crate::store::Store;

use super::assess::{SkillAssessment, Verdict, assess_library};
use super::config::CuratorConfig;
use super::error::CuratorError;
use super::snapshot::{record_archived, take_snapshot};
use super::time::{days_between, parse_rfc3339_to_secs};

/// The outcome status of a curator run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuratorStatus {
    /// The run completed (it may have archived nothing).
    Completed,
    /// The run was refused (paused, cron session). Not an error.
    Refused,
    /// A dry run: assessed and reported only, nothing written.
    DryRun,
}

/// The outcome of one curator run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratorOutcome {
    pub status: CuratorStatus,
    /// Why (refusal reason, or a one-line summary).
    pub reason: String,
    /// Snapshot guarding this run (`None` for a dry run or refusal).
    pub snapshot_id: Option<String>,
    /// Skills archived by this run.
    pub archived: Vec<String>,
    /// Skills marked stale by this run (reported, not moved).
    pub stale: Vec<String>,
    /// Skills exempt from archival, with their reasons.
    pub exempt: Vec<(String, String)>,
    /// Skills with no usable last-activity anchor.
    pub unknown: Vec<String>,
    /// Archive attempts that failed, with their reasons. The
    /// snapshot still guards the run: roll it back and retry.
    pub failed: Vec<(String, String)>,
    /// Non-fatal problems (a store-row sync that failed after the
    /// archive itself succeeded). The skill is still counted in
    /// `archived`; the warning is reported, not hidden.
    pub warnings: Vec<String>,
}

/// Whether a curator run is due, with the reason in plain words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CuratorDue {
    /// True when a run is due now.
    pub due: bool,
    /// Why (counts included, so the decision is auditable).
    pub reason: String,
    /// Skills that would be marked stale.
    pub stale: Vec<String>,
    /// Skills that would be archived.
    pub archive: Vec<String>,
}

/// Run one curator pass.
///
/// * `store` — the session store (usage history, curator state,
///   ledger).
/// * `skills_dir` — the skill library on disk.
/// * `cfg` — resolved curator config.
/// * `now` — the run's time as an RFC 3339 timestamp (the caller
///   passes it so runs are deterministic in tests).
/// * `session_kind` — the calling session's kind when the run is
///   tied to a session (`Some("cron")` refuses the run).
/// * `dry_run` — assess and report only; nothing is written.
#[allow(clippy::too_many_arguments)]
pub fn run_curator(
    store: &Store,
    skills_dir: &Path,
    cfg: &CuratorConfig,
    now: &str,
    session_kind: Option<&str>,
    dry_run: bool,
) -> Result<CuratorOutcome, CuratorError> {
    let state = store.curator_state()?;
    if state.paused {
        return Ok(CuratorOutcome {
            status: CuratorStatus::Refused,
            reason: "curator is paused — resume it first (`defter curator resume`)".to_string(),
            snapshot_id: None,
            archived: Vec::new(),
            stale: Vec::new(),
            exempt: Vec::new(),
            unknown: Vec::new(),
            failed: Vec::new(),
            warnings: Vec::new(),
        });
    }
    if session_kind == Some("cron") {
        return Ok(CuratorOutcome {
            status: CuratorStatus::Refused,
            reason:
                "cron sessions never run the curator — it is inactivity-triggered or explicit only"
                    .to_string(),
            snapshot_id: None,
            archived: Vec::new(),
            stale: Vec::new(),
            exempt: Vec::new(),
            unknown: Vec::new(),
            failed: Vec::new(),
            warnings: Vec::new(),
        });
    }

    let assessments = assess_library(store, skills_dir, cfg, now)?;
    let mut archived: Vec<String> = Vec::new();
    let mut stale: Vec<String> = Vec::new();
    let mut exempt: Vec<(String, String)> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut to_archive: Vec<&SkillAssessment> = Vec::new();
    for assessment in &assessments {
        match assessment.verdict {
            Verdict::Archive => to_archive.push(assessment),
            Verdict::Stale => stale.push(assessment.name.clone()),
            Verdict::Exempt(reason) => {
                exempt.push((assessment.name.clone(), reason.as_str().to_string()));
            }
            Verdict::Unknown => unknown.push(assessment.name.clone()),
            Verdict::Fresh => {}
        }
    }

    if dry_run {
        let would_archive: Vec<String> = to_archive.iter().map(|a| a.name.clone()).collect();
        return Ok(CuratorOutcome {
            status: CuratorStatus::DryRun,
            reason: format!(
                "dry run: {} would be archived ({}), {} marked stale",
                would_archive.len(),
                if would_archive.is_empty() {
                    "none".to_string()
                } else {
                    would_archive.join(", ")
                },
                stale.len()
            ),
            snapshot_id: None,
            archived: Vec::new(),
            stale,
            exempt,
            unknown,
            failed: Vec::new(),
            warnings: Vec::new(),
        });
    }

    // Snapshot before any mutation, on every real run — even when
    // nothing is archived.
    let mut snapshot = take_snapshot(skills_dir, "curator run", now)?;
    let mut failed: Vec<(String, String)> = Vec::new();
    let mut warnings: Vec<String> = Vec::new();
    for candidate in &to_archive {
        let age = candidate.age_days.unwrap_or(0);
        let provenance = Provenance::now(
            ProvenanceSource::BackgroundReview,
            &format!("curator: unused {age} days"),
        );
        match delete_skill(skills_dir, &candidate.name, &provenance) {
            Ok(archive_path) => {
                archived.push(candidate.name.clone());
                // Sync the store row when one exists; a failure here
                // does not undo the archive — it is warned, not hidden.
                let rel = archive_path
                    .strip_prefix(skills_dir)
                    .unwrap_or(&archive_path)
                    .to_string_lossy()
                    .into_owned();
                if let Err(e) = store.mark_skill_archived(&candidate.name, &rel) {
                    warnings.push(format!("store sync failed for {}: {e}", candidate.name));
                }
            }
            Err(e) => failed.push((candidate.name.clone(), e.to_string())),
        }
    }
    record_archived(&mut snapshot, &archived)?;
    store.set_curator_last_run_at(now)?;
    let detail = serde_json::json!({
        "snapshot": snapshot.id,
        "archived": archived,
        "stale": stale,
        "failed": failed.iter().map(|(n, r)| format!("{n}: {r}")).collect::<Vec<_>>(),
        "warnings": warnings,
    });
    store.record_ledger(None, "curator_run", &detail.to_string())?;
    Ok(CuratorOutcome {
        status: CuratorStatus::Completed,
        reason: format!(
            "curated: {} archived, {} stale, {} exempt, {} unknown, {} failed, {} warnings",
            archived.len(),
            stale.len(),
            exempt.len(),
            unknown.len(),
            failed.len(),
            warnings.len()
        ),
        snapshot_id: Some(snapshot.id),
        archived,
        stale,
        exempt,
        unknown,
        failed,
        warnings,
    })
}

/// Is a curator run due now? The inactivity gate: paused, first
/// observation, interval, idle — in that order. A first observation
/// seeds `last_run_at` and defers one interval: a fresh install
/// never mutates the library on its first tick.
pub fn curator_due(
    store: &Store,
    skills_dir: &Path,
    cfg: &CuratorConfig,
    now: &str,
) -> Result<CuratorDue, CuratorError> {
    let state = store.curator_state()?;
    if state.paused {
        return Ok(CuratorDue {
            due: false,
            reason: "curator is paused".to_string(),
            stale: Vec::new(),
            archive: Vec::new(),
        });
    }
    let last_run_at = match state.last_run_at {
        Some(at) => at,
        None => {
            store.set_curator_last_run_at(now)?;
            return Ok(CuratorDue {
                due: false,
                reason: format!(
                    "first observation — last run seeded at {now}; next run after the {}-day interval",
                    cfg.interval_days
                ),
                stale: Vec::new(),
                archive: Vec::new(),
            });
        }
    };
    let days_since = days_between(&last_run_at, now).unwrap_or(0);
    if days_since < i64::from(cfg.interval_days) {
        return Ok(CuratorDue {
            due: false,
            reason: format!(
                "last run {days_since} day(s) ago; interval is {} day(s)",
                cfg.interval_days
            ),
            stale: Vec::new(),
            archive: Vec::new(),
        });
    }
    match idle_hours_since(store, now)? {
        None => Ok(CuratorDue {
            due: false,
            reason: "last session activity is unreadable — not running blind".to_string(),
            stale: Vec::new(),
            archive: Vec::new(),
        }),
        Some(hours) if hours < i64::from(cfg.idle_hours) => Ok(CuratorDue {
            due: false,
            reason: format!(
                "last session activity {hours} hour(s) ago; idle threshold is {} hour(s)",
                cfg.idle_hours
            ),
            stale: Vec::new(),
            archive: Vec::new(),
        }),
        Some(_) => {
            let assessments = assess_library(store, skills_dir, cfg, now)?;
            let stale = assessments
                .iter()
                .filter(|a| a.verdict == Verdict::Stale)
                .map(|a| a.name.clone())
                .collect::<Vec<_>>();
            let archive = assessments
                .iter()
                .filter(|a| a.verdict == Verdict::Archive)
                .map(|a| a.name.clone())
                .collect::<Vec<_>>();
            Ok(CuratorDue {
                due: true,
                reason: format!(
                    "idle and interval elapsed: {} stale, {} to archive",
                    stale.len(),
                    archive.len()
                ),
                stale,
                archive,
            })
        }
    }
}

/// Whole hours since the last session activity, or `None` when there
/// has never been a session (treated as idle: nothing has ever
/// happened). Returns `Ok(None)`-as-error only when the stored
/// timestamp does not parse — the caller reports that as not-due.
fn idle_hours_since(store: &Store, now: &str) -> Result<Option<i64>, CuratorError> {
    let now_secs = parse_rfc3339_to_secs(now).ok_or_else(|| {
        CuratorError::Config(format!(
            "curator check time `{now}` is not an RFC 3339 timestamp"
        ))
    })?;
    match store.last_session_activity()? {
        None => Ok(Some(i64::MAX)),
        Some(at) => match parse_rfc3339_to_secs(&at) {
            Some(secs) => Ok(Some((now_secs - secs).div_euclid(3_600))),
            None => Ok(None),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::Store;
    use std::fs;
    use std::path::PathBuf;

    fn test_store() -> Store {
        let dir =
            std::env::temp_dir().join(format!("defter-curator-pass-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        Store::open(dir.join("test.db")).unwrap()
    }

    fn skills_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "defter-curator-pass-skills-{tag}-{}-{}",
            std::process::id(),
            uuid::Uuid::new_v4()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn write_skill(dir: &Path, name: &str, revised_at: &str) {
        let skill_dir = dir.join("general").join(name);
        fs::create_dir_all(&skill_dir).unwrap();
        fs::write(
            skill_dir.join("AGENT.md"),
            format!(
                "---\nname: {name}\ndescription: A skill under test\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\nrevised_at: {revised_at}\n---\n\n# {name}\n\nBody.\n"
            ),
        )
        .unwrap();
    }

    fn ledger_curator_runs(store: &Store) -> i64 {
        store
            .test_conn()
            .query_row(
                "SELECT COUNT(*) FROM ledger WHERE kind = 'curator_run'",
                [],
                |row| row.get(0),
            )
            .unwrap()
    }

    const NOW: &str = "2026-12-08T01:00:00Z";

    #[test]
    fn run_archives_only_the_thirty_day_skill_and_nothing_else() {
        let store = test_store();
        let dir = skills_dir("run");
        write_skill(&dir, "fresh-one", "2026-12-07");
        write_skill(&dir, "stale-one", "2026-11-24");
        write_skill(&dir, "old-one", "2026-11-08");
        let cfg = CuratorConfig::default();
        let outcome = run_curator(&store, &dir, &cfg, NOW, None, false).unwrap();
        assert_eq!(outcome.status, CuratorStatus::Completed);
        assert_eq!(outcome.archived, vec!["old-one"]);
        assert_eq!(outcome.stale, vec!["stale-one"]);
        assert!(outcome.failed.is_empty(), "{:?}", outcome.failed);
        // Archived, never deleted: the file still exists, under
        // .archive, with status archived.
        assert!(
            !dir.join("general")
                .join("old-one")
                .join("AGENT.md")
                .exists()
        );
        let archived = dir.join(".archive").join("old-one").join("AGENT.md");
        assert!(archived.exists(), "archived skill must still exist on disk");
        let text = fs::read_to_string(&archived).unwrap();
        assert!(text.contains("status: archived"));
        // The others are untouched.
        assert!(
            dir.join("general")
                .join("fresh-one")
                .join("AGENT.md")
                .exists()
        );
        assert!(
            dir.join("general")
                .join("stale-one")
                .join("AGENT.md")
                .exists()
        );
        // A snapshot was taken before the run, and the run is on the
        // ledger with the last-run stamp updated.
        let snapshot_id = outcome.snapshot_id.expect("snapshot taken");
        assert!(
            dir.join(".curator_backups")
                .join(&snapshot_id)
                .join("manifest.json")
                .exists()
        );
        assert_eq!(ledger_curator_runs(&store), 1);
        assert_eq!(
            store.curator_state().unwrap().last_run_at.as_deref(),
            Some(NOW)
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn run_with_nothing_to_archive_still_snapshots_and_records() {
        let store = test_store();
        let dir = skills_dir("noop");
        write_skill(&dir, "fresh-one", "2026-12-07");
        let cfg = CuratorConfig::default();
        let outcome = run_curator(&store, &dir, &cfg, NOW, None, false).unwrap();
        assert_eq!(outcome.status, CuratorStatus::Completed);
        assert!(outcome.archived.is_empty());
        assert!(
            outcome.snapshot_id.is_some(),
            "every real run snapshots first"
        );
        assert_eq!(ledger_curator_runs(&store), 1);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn dry_run_writes_nothing() {
        let store = test_store();
        let dir = skills_dir("dry");
        write_skill(&dir, "old-one", "2026-11-08");
        let cfg = CuratorConfig::default();
        let outcome = run_curator(&store, &dir, &cfg, NOW, None, true).unwrap();
        assert_eq!(outcome.status, CuratorStatus::DryRun);
        assert!(outcome.snapshot_id.is_none());
        assert!(
            dir.join("general")
                .join("old-one")
                .join("AGENT.md")
                .exists()
        );
        assert!(
            !dir.join(".curator_backups").exists(),
            "dry run takes no snapshot"
        );
        assert_eq!(ledger_curator_runs(&store), 0);
        assert_eq!(store.curator_state().unwrap().last_run_at, None);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn paused_curator_refuses_and_writes_nothing() {
        let store = test_store();
        let dir = skills_dir("paused");
        write_skill(&dir, "old-one", "2026-11-08");
        store.set_curator_paused(true).unwrap();
        let cfg = CuratorConfig::default();
        let outcome = run_curator(&store, &dir, &cfg, NOW, None, false).unwrap();
        assert_eq!(outcome.status, CuratorStatus::Refused);
        assert!(outcome.reason.contains("paused"));
        assert!(
            dir.join("general")
                .join("old-one")
                .join("AGENT.md")
                .exists()
        );
        assert!(!dir.join(".curator_backups").exists());
        assert_eq!(ledger_curator_runs(&store), 0);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn cron_session_refuses_the_run() {
        let store = test_store();
        let dir = skills_dir("cron");
        write_skill(&dir, "old-one", "2026-11-08");
        let cfg = CuratorConfig::default();
        let outcome = run_curator(&store, &dir, &cfg, NOW, Some("cron"), false).unwrap();
        assert_eq!(outcome.status, CuratorStatus::Refused);
        assert!(outcome.reason.contains("cron"));
        assert!(
            dir.join("general")
                .join("old-one")
                .join("AGENT.md")
                .exists()
        );
        let outcome = run_curator(&store, &dir, &cfg, NOW, Some("foreground"), false).unwrap();
        assert_eq!(outcome.status, CuratorStatus::Completed);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn due_defers_the_first_observation_and_seeds_the_stamp() {
        let store = test_store();
        let dir = skills_dir("first");
        write_skill(&dir, "old-one", "2026-11-08");
        let cfg = CuratorConfig::default();
        let due = curator_due(&store, &dir, &cfg, NOW).unwrap();
        assert!(!due.due);
        assert!(due.reason.contains("first observation"));
        assert_eq!(
            store.curator_state().unwrap().last_run_at.as_deref(),
            Some(NOW)
        );
        // Seeded: the next check inside the interval is not due.
        let due = curator_due(&store, &dir, &cfg, NOW).unwrap();
        assert!(!due.due);
        assert!(due.reason.contains("interval"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn due_requires_interval_and_idle() {
        let store = test_store();
        let dir = skills_dir("due");
        write_skill(&dir, "old-one", "2026-11-08");
        // Last run 8 days ago (interval 7 elapsed), no sessions at
        // all (idle by definition): due.
        store
            .set_curator_last_run_at("2026-11-30T01:00:00Z")
            .unwrap();
        let cfg = CuratorConfig::default();
        let due = curator_due(&store, &dir, &cfg, NOW).unwrap();
        assert!(due.due, "{}", due.reason);
        assert_eq!(due.archive, vec!["old-one"]);
        // Recent activity (30 minutes ago) blocks the run.
        store.record_message("sess-1", "user", "hi").unwrap();
        store
            .set_session_updated_at("sess-1", "2026-12-08T00:30:00Z")
            .unwrap();
        let due = curator_due(&store, &dir, &cfg, NOW).unwrap();
        assert!(!due.due);
        assert!(due.reason.contains("idle"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn due_within_interval_is_not_due_even_when_idle() {
        let store = test_store();
        let dir = skills_dir("interval");
        let cfg = CuratorConfig::default();
        store
            .set_curator_last_run_at("2026-12-05T01:00:00Z")
            .unwrap();
        let due = curator_due(&store, &dir, &cfg, NOW).unwrap();
        assert!(!due.due);
        assert!(due.reason.contains("3 day"));
        fs::remove_dir_all(&dir).ok();
    }
}
