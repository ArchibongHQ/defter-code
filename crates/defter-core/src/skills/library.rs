//! Bundled starter library, licence gate, and `AGENTS.md` loading.
//!
//! The bundled library is the approved seed (`seed/skills/`, 10 skills,
//! Phase 0 seed v1 APPROVED by Peter 3 Dec 2026). It is the default
//! library when no user library exists at `~/.deftercode/skills/`.
//!
//! Copy-and-revise (plan §2.7): a bundled skill is copied into the user
//! skills dir, revised for this box, and its provenance (`source` +
//! `revised_at`) is recorded in the frontmatter. **Before copying any
//! bundled skill text, the licence gate runs** ([`licence_check`]): the
//! file's frontmatter/provenance must show the text is DefterCode's own
//! words or MIT with attribution kept; a skill whose licence is unknown
//! is never copied.

use std::path::{Path, PathBuf};

use crate::skills::error::SkillError;
use crate::skills::frontmatter::{parse_skill_file, parse_skill_file_in, render_skill_file};
use crate::skills::index::SkillIndex;
use crate::skills::write::{Provenance, utc_today, write_atomic};

/// Environment override for the bundled library location. The compiled-in
/// default is the repo's `seed/skills/` (relative to this crate); an
/// installed binary has no repo next to it, so the packaging slice (1.8)
/// or the operator can point this at the installed copy.
pub const BUNDLED_SKILLS_ENV: &str = "DEFTER_BUNDLED_SKILLS_DIR";

/// Where the bundled starter library lives for this build.
#[must_use]
pub fn bundled_library_dir() -> PathBuf {
    if let Ok(dir) = std::env::var(BUNDLED_SKILLS_ENV)
        && !dir.is_empty()
    {
        return PathBuf::from(dir);
    }
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../seed/skills")
}

/// The user's skill library: `~/.deftercode/skills/` (plan §2.7).
#[must_use]
pub fn user_skills_dir() -> PathBuf {
    match std::env::var("HOME") {
        Ok(home) if !home.is_empty() => PathBuf::from(home).join(".deftercode").join("skills"),
        _ => PathBuf::from(".deftercode").join("skills"),
    }
}

/// Load the bundled starter library.
pub fn load_bundled_library() -> Result<SkillIndex, SkillError> {
    SkillIndex::load(&bundled_library_dir())
}

/// Load the user's library when it holds at least one skill, else fall
/// back to the bundled starter library. A fresh install is never empty.
pub fn load_user_or_bundled() -> Result<SkillIndex, SkillError> {
    let user_dir = user_skills_dir();
    if user_dir.is_dir() {
        match SkillIndex::load(&user_dir) {
            Ok(index) if !index.is_empty() => return Ok(index),
            Ok(_) => {}
            Err(_) => {}
        }
    }
    let bundled_dir = bundled_library_dir();
    if bundled_dir.is_dir() {
        return SkillIndex::load(&bundled_dir);
    }
    Err(SkillError::NoLibrary)
}

/// Outcome of the per-file licence check (plan §2.7, contract §3.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LicenceVerdict {
    /// The text is DefterCode's own words (seed provenance states
    /// "no external text copied"); safe to copy as-is.
    ClearOwnWords,
    /// MIT-licensed text kept with its attribution.
    ClearMit { attribution: String },
    /// The licence is unclear: rewrite in DefterCode's own words
    /// instead of copying; the check names why.
    Unclear(String),
    /// No licence or provenance information at all: never copy.
    Unknown,
}

impl LicenceVerdict {
    /// True when the skill text may be copied.
    #[must_use]
    pub fn may_copy(&self) -> bool {
        matches!(self, Self::ClearOwnWords | Self::ClearMit { .. })
    }
}

/// Check one skill file's licence/frontmatter before copying its text.
///
/// Reads the file's `provenance` (seed v1) or `source` + `revision_note`
/// (frozen v1.0) and classifies it. A file that cannot be parsed, or
/// carries no provenance at all, is `Unknown` — never copied.
pub fn licence_check(path: &Path) -> Result<LicenceVerdict, SkillError> {
    let Some(dir_name) = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|n| n.to_str())
    else {
        return Ok(LicenceVerdict::Unknown);
    };
    let parsed = match parse_skill_file(path, dir_name, None) {
        Ok(parsed) => parsed,
        Err(_) => return Ok(LicenceVerdict::Unknown),
    };
    let mut evidence = String::new();
    if let Some(prov) = &parsed.legacy_provenance {
        evidence.push_str(prov);
        evidence.push('\n');
    }
    if let Some(note) = &parsed.frontmatter.revision_note {
        evidence.push_str(note);
    }
    // Only the provenance / revision-note text speaks to the licence.
    // A bare `source: user` says where the skill came from, not what
    // licence its text carries — that is `Unknown`, not `Unclear`.
    let lower = evidence.to_lowercase();
    if lower.contains("no external text copied") || lower.contains("own words") {
        return Ok(LicenceVerdict::ClearOwnWords);
    }
    if lower.contains("mit") {
        return Ok(LicenceVerdict::ClearMit {
            attribution: evidence.trim().to_string(),
        });
    }
    if let Some(prov) = &parsed.legacy_provenance {
        return Ok(LicenceVerdict::Unclear(format!(
            "provenance does not state the text is DefterCode's own words or MIT: `{prov}`"
        )));
    }
    Ok(LicenceVerdict::Unknown)
}

/// Copy one bundled skill into the user library and record provenance
/// (source + revision date) in its frontmatter — the copy-and-revise
/// step (plan §2.7). The copy keeps the bundled skill's body and its
/// `trusted` status (it is human-reviewed bundled content); its
/// `source` becomes `copied:seed/skills/<name>` with today's
/// `revised_at`, and `revision_note` carries the caller's note.
/// `category` defaults to `general`.
///
/// The licence gate runs first: a skill whose licence is unclear or
/// unknown is refused, never copied.
pub fn copy_bundled_to_user(
    name: &str,
    category: Option<&str>,
    user_dir: &Path,
    revision_note: &str,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    copy_bundled_to_user_from(
        &bundled_library_dir(),
        name,
        category,
        user_dir,
        revision_note,
        provenance,
    )
}

/// [`copy_bundled_to_user`] with an explicit bundled-library directory
/// (used by tests to point at a synthetic library without touching the
/// process environment).
pub fn copy_bundled_to_user_from(
    bundled_dir: &Path,
    name: &str,
    category: Option<&str>,
    user_dir: &Path,
    revision_note: &str,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    let bundled = SkillIndex::load(bundled_dir)?;
    let entry = bundled.get(name).ok_or_else(|| SkillError::NotFound {
        name: name.to_string(),
    })?;
    let verdict = licence_check(&entry.path)?;
    if !verdict.may_copy() {
        return Err(SkillError::LicenceRefused {
            path: entry.path.clone(),
            reason: match verdict {
                LicenceVerdict::Unclear(reason) => reason,
                LicenceVerdict::Unknown => {
                    "no licence or provenance information in the file".to_string()
                }
                _ => unreachable!(),
            },
        });
    }
    let parsed = parse_skill_file_in(bundled_dir, &entry.path)?;
    let category = category.unwrap_or("general");
    let target = user_dir.join(category).join(name).join("AGENT.md");
    if target.exists() {
        return Err(SkillError::AlreadyExists {
            name: name.to_string(),
        });
    }
    let mut fm = parsed.frontmatter.clone();
    fm.category = category.to_string();
    fm.source = format!("copied:seed/skills/{name}");
    fm.revised_at = Some(utc_today());
    let note = format!("{} — {revision_note}", provenance.tag());
    if note.chars().count() > 500 {
        return Err(SkillError::InvalidRevisionNote {
            chars: note.chars().count(),
        });
    }
    fm.revision_note = Some(note);
    // A copy keeps the bundled skill's status (human-reviewed bundled
    // content stays trusted; a proposed bundled skill stays proposed).
    let rendered = render_skill_file(&fm, &parsed.body);
    write_atomic(&target, rendered.as_bytes())?;
    Ok(target)
}

/// Copy every bundled skill into the user library (each licence-checked
/// first). Returns `(copied, skipped)`: skills already present in the
/// user library are skipped, never overwritten.
pub fn install_bundled_library(
    user_dir: &Path,
    provenance: &Provenance,
) -> Result<(Vec<PathBuf>, Vec<String>), SkillError> {
    let bundled = load_bundled_library()?;
    let mut copied = Vec::new();
    let mut skipped = Vec::new();
    for entry in bundled.entries() {
        match copy_bundled_to_user(
            &entry.name,
            Some(&entry.category),
            user_dir,
            "Initial bundled version, copied for this box.",
            provenance,
        ) {
            Ok(path) => copied.push(path),
            Err(SkillError::AlreadyExists { name }) => skipped.push(name),
            Err(e) => return Err(e),
        }
    }
    Ok((copied, skipped))
}

/// Load the repo-level instruction file (`AGENTS.md`) at a repo root —
/// the middle prompt tier (plan §2.7). `None` when the file is absent
/// or unreadable; the content is returned whole, never truncated.
#[must_use]
pub fn load_repo_agents_md(repo_root: &Path) -> Option<String> {
    let path = repo_root.join("AGENTS.md");
    std::fs::read_to_string(path).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "defter-skills-lib-test-{tag}-{n}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn provenance() -> Provenance {
        Provenance::now(
            crate::skills::write::ProvenanceSource::Foreground,
            "test copy",
        )
    }

    #[test]
    fn every_seed_skill_passes_the_licence_check() {
        // Per-file licence checks for the approved seed (recorded in
        // SLICE.md): each file's frontmatter provenance states it was
        // written in DefterCode's own words with no external text
        // copied, and SEED.md confirms the same; the repo is MIT.
        let index = load_bundled_library().expect("bundled library loads");
        assert_eq!(index.len(), 10);
        for entry in index.entries() {
            let verdict = licence_check(&entry.path).expect("licence check runs");
            assert_eq!(
                verdict,
                LicenceVerdict::ClearOwnWords,
                "{} must be clear own-words",
                entry.name
            );
        }
    }

    #[test]
    fn licence_check_without_provenance_is_unknown() {
        let dir = temp_dir("nolicence");
        let skill_dir = dir.join("plain-skill");
        fs::create_dir_all(&skill_dir).expect("create skill dir");
        // Frozen-shape file with no provenance anywhere: source `user`
        // carries no licence statement about the text.
        fs::write(
            skill_dir.join("AGENT.md"),
            "---\nname: plain-skill\ndescription: A plain skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# plain-skill\n\nBody.\n",
        )
        .expect("write skill");
        let verdict = licence_check(&skill_dir.join("AGENT.md")).expect("licence check runs");
        assert_eq!(verdict, LicenceVerdict::Unknown);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn copy_bundled_skill_records_provenance() {
        let user_dir = temp_dir("copyuser");
        let path = copy_bundled_to_user(
            "git-workflow",
            None,
            &user_dir,
            "Revised for this box.",
            &provenance(),
        )
        .expect("copy succeeds");
        assert_eq!(
            path,
            user_dir
                .join("general")
                .join("git-workflow")
                .join("AGENT.md")
        );
        let text = fs::read_to_string(&path).expect("copied file reads");
        assert!(text.contains("source: copied:seed/skills/git-workflow"));
        assert!(
            text.contains(&format!("revised_at: {}", utc_today())),
            "revision date recorded"
        );
        assert!(text.contains("Revised for this box."));
        assert!(text.contains("status: trusted"), "bundled trust is kept");
        assert!(!text.contains("provenance"), "legacy key is not re-emitted");
        // The copy loads as a frozen-shape skill.
        let index = SkillIndex::load(&user_dir).expect("user library loads");
        assert_eq!(index.names(), vec!["git-workflow".to_string()]);
        fs::remove_dir_all(&user_dir).ok();
    }

    #[test]
    fn copy_refuses_an_unlicensed_skill() {
        // A synthetic "bundled" dir holding a skill with no provenance:
        // the gate must refuse the copy.
        let bundled_dir = temp_dir("badbundled");
        let skill_dir = bundled_dir.join("shady-skill");
        fs::create_dir_all(&skill_dir).expect("create skill dir");
        fs::write(
            skill_dir.join("AGENT.md"),
            "---\nname: shady-skill\ndescription: A shady skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# shady-skill\n\nBody of unknown origin.\n",
        )
        .expect("write skill");
        // Point the copy at the synthetic bundled dir directly
        // (no process-environment mutation: tests run in parallel).
        let user_dir = temp_dir("copyuser2");
        let result = copy_bundled_to_user_from(
            &bundled_dir,
            "shady-skill",
            None,
            &user_dir,
            "Attempted copy.",
            &provenance(),
        );
        assert!(
            matches!(result, Err(SkillError::LicenceRefused { .. })),
            "unlicensed skill must be refused, got {result:?}"
        );
        fs::remove_dir_all(&bundled_dir).ok();
        fs::remove_dir_all(&user_dir).ok();
    }

    #[test]
    fn repo_agents_md_loads_and_reports_absence() {
        let dir = temp_dir("agentsmd");
        assert_eq!(load_repo_agents_md(&dir), None);
        fs::write(
            dir.join("AGENTS.md"),
            "# Repo instructions\n\nBe careful.\n",
        )
        .expect("write AGENTS.md");
        assert_eq!(
            load_repo_agents_md(&dir).as_deref(),
            Some("# Repo instructions\n\nBe careful.\n")
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn load_user_or_bundled_falls_back_to_seed() {
        // Deterministic form of the fallback: the bundled library is
        // the seed, and the user-or-bundled loader returns a non-empty
        // library (the seed when no user library exists on this box).
        let bundled = load_bundled_library().expect("bundled loads");
        assert_eq!(bundled.len(), 10);
        let either = load_user_or_bundled().expect("user-or-bundled loads");
        assert!(!either.is_empty());
    }
}
