//! Skill write API — the ONLY way skills are created, patched, or
//! deleted (plan §3.1 step 4, contract §3).
//!
//! Rules enforced here, in the functions (not just in a prompt):
//! * **Read-before-write**: every patch/delete/restore reads and
//!   validates the current file first.
//! * **Atomic writes**: temp file in the same directory + rename, so a
//!   file is never half-written.
//! * **Provenance-tagged**: every write carries a `foreground` or
//!   `background_review` tag with the date and a note.
//! * **Patch-first ladder** (plan §3.1): [`create_skill`] refuses when a
//!   skill of that name already exists — patch it with
//!   [`patch_skill`] instead.
//! * **Agent-created skills land as `proposed`**, never trusted
//!   (contract §1). A patch may never promote `proposed` → `trusted`:
//   that needs human approval or the frozen-evaluator gate (Phase 2).
//! * **Version bump on every write** (contract §3.2): patch → PATCH+1,
//!   new rule/section → MINOR+1, behaviour change → MAJOR+1.
//! * **Archive, never delete** (contract §3.3): [`delete_skill`] moves
//!   the skill to `skills/.archive/` with status `archived`.
//! * **Delete guard** (contract §3.6): background deletes are refused
//!   for pinned and bundled skills; pinned skills are exempt from
//!   autonomous patching.
//!
//! The store (slice 1.4) owns the SQLite `skills` row; this API returns
//! the file path of each write so the caller can sync the row. On a
//! file/DB mismatch the DB wins and the file is regenerated (contract
//! §3.2) — that reconciliation lives with the store, not here.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use crate::skills::error::SkillError;
use crate::skills::frontmatter::{
    MAX_DESCRIPTION_CHARS, MAX_REVISION_NOTE_CHARS, MAX_SKILL_BODY_CHARS, MAX_SKILL_FILE_BYTES,
    SkillFrontmatter, SkillOrigin, SkillStatus, VersionBump, bump_version, parse_skill_file,
    parse_skill_file_in, render_skill_file, validate_class_level_name, validate_skill_name,
    validate_source, validate_version,
};
use crate::skills::index::SkillIndex;

/// Which side made a write: the foreground user turn, the
/// background review pass (plan §3.1), or the evolution run
/// (Phase 2, DF-2.04 — staged variants only, never live).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProvenanceSource {
    Foreground,
    BackgroundReview,
    Evolution,
}

impl ProvenanceSource {
    /// The tag value written into `revision_note`.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Foreground => "foreground",
            Self::BackgroundReview => "background_review",
            Self::Evolution => "evolution",
        }
    }
}

/// Provenance for one write: who made it, when, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Provenance {
    pub source: ProvenanceSource,
    /// UTC date `YYYY-MM-DD` of the write.
    pub date: String,
    /// One-line note: what changed and why.
    pub note: String,
}

impl Provenance {
    /// Build provenance stamped with today's UTC date.
    #[must_use]
    pub fn now(source: ProvenanceSource, note: &str) -> Self {
        Self {
            source,
            date: utc_today(),
            note: note.to_string(),
        }
    }

    /// The tag stored in `revision_note`: `[foreground 2026-12-03] note`.
    #[must_use]
    pub fn tag(&self) -> String {
        format!("[{} {}] {}", self.source.as_str(), self.date, self.note)
    }
}

/// Today's UTC date as `YYYY-MM-DD`, from the system clock (std only).
/// Uses Howard Hinnant's civil-from-days algorithm.
#[must_use]
pub fn utc_today() -> String {
    let secs = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// Write `bytes` to `path` atomically: temp file in the same directory,
/// flush + fsync, then rename over the target. A reader never sees a
/// half-written skill.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), SkillError> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("AGENT.md");
    let temp = path.with_file_name(format!(".{file_name}.tmp-{}", std::process::id()));
    let result = (|| -> Result<(), SkillError> {
        {
            let mut f = fs::File::create(&temp)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(&temp, path)?;
        // Best-effort directory fsync so the rename itself is durable.
        if let Some(parent) = path.parent()
            && let Ok(dir) = fs::File::open(parent)
        {
            let _ = dir.sync_all();
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}

/// Resolve a live skill's `AGENT.md` path by name, searching the flat
/// and categorised layouts. Returns the path and its category dir.
fn resolve_skill_path(dir: &Path, name: &str) -> Result<PathBuf, SkillError> {
    let index = SkillIndex::load(dir)?;
    index
        .get(name)
        .map(|e| e.path.clone())
        .ok_or_else(|| SkillError::NotFound {
            name: name.to_string(),
        })
}

/// A new skill, as handed to [`create_skill`]. Status is NOT in the
/// draft: it is derived from `origin` (contract §1) — agent-created
/// skills land as `proposed`, user-created as `trusted`.
#[derive(Debug, Clone)]
pub struct SkillDraft {
    pub name: String,
    pub description: String,
    /// Defaults to `1.0.0` when `None`.
    pub version: Option<String>,
    pub origin: SkillOrigin,
    /// Defaults to `general` when `None`.
    pub category: Option<String>,
    /// Provenance, e.g. `user`, `bundled:<name>`, `session:<uuid>`.
    pub source: String,
    pub body: String,
    /// Optional parent skill (splitting/refining an umbrella skill).
    pub parent: Option<String>,
}

/// Create a new skill through the write API.
///
/// Fails with [`SkillError::AlreadyExists`] when a skill of that name
/// already exists — patch it instead (patch-first ladder). The file is
/// written atomically and lands in the frozen v1.0 shape.
pub fn create_skill(
    dir: &Path,
    draft: &SkillDraft,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    validate_class_level_name(&draft.name)?;
    let desc_chars = draft.description.chars().count();
    if draft.description.is_empty()
        || desc_chars > MAX_DESCRIPTION_CHARS
        || draft.description != draft.description.trim()
    {
        return Err(SkillError::InvalidDescription { chars: desc_chars });
    }
    let version = draft.version.clone().unwrap_or_else(|| "1.0.0".to_string());
    validate_version(&version)?;
    validate_source(&draft.source)?;
    let category = draft
        .category
        .clone()
        .unwrap_or_else(|| "general".to_string());
    validate_skill_name(&category).map_err(|_| SkillError::InvalidName {
        name: category.clone(),
        reason: "category must match the skill-name pattern".to_string(),
    })?;
    if let Some(parent) = &draft.parent {
        validate_skill_name(parent).map_err(|_| SkillError::InvalidNameRef {
            field: "parent",
            value: parent.clone(),
        })?;
        if SkillIndex::load(dir)?.get(parent).is_none() {
            return Err(SkillError::ParentNotFound {
                name: parent.clone(),
            });
        }
    }
    validate_body(&draft.body)?;
    let target = dir.join(&category).join(&draft.name).join("AGENT.md");
    if target.exists() {
        return Err(SkillError::AlreadyExists {
            name: draft.name.clone(),
        });
    }
    // Agent-created skills land as proposed, never trusted on day one.
    let status = match draft.origin {
        SkillOrigin::Agent => SkillStatus::Proposed,
        SkillOrigin::User => SkillStatus::Trusted,
    };
    let note = provenance.tag();
    if note.chars().count() > MAX_REVISION_NOTE_CHARS {
        return Err(SkillError::InvalidRevisionNote {
            chars: note.chars().count(),
        });
    }
    let fm = SkillFrontmatter {
        name: draft.name.clone(),
        description: draft.description.clone(),
        version,
        origin: draft.origin,
        status,
        category,
        source: draft.source.clone(),
        revised_at: Some(provenance.date.clone()),
        revision_note: Some(note),
        pinned: false,
        parent: draft.parent.clone(),
        supersedes: None,
    };
    let rendered = render_skill_file(&fm, &draft.body);
    check_file_cap(&rendered)?;
    write_atomic(&target, rendered.as_bytes())?;
    Ok(target)
}

/// What a patch changes. All fields are optional except the version
/// bump kind; unset fields keep their current values.
#[derive(Debug, Clone, Default)]
pub struct SkillPatch {
    pub new_description: Option<String>,
    /// Full replacement body (mutually exclusive with `append_body`).
    pub new_body: Option<String>,
    /// Text appended to the end of the current body.
    pub append_body: Option<String>,
    /// Status change. `proposed` → `trusted` is refused here (human
    /// approval or the Phase 2 evaluator gate only); `archived` is
    /// refused here (use [`delete_skill`]).
    pub new_status: Option<SkillStatus>,
    /// How to bump the version (contract §3.2). Defaults to `Patch`.
    pub bump: Option<VersionBump>,
    /// Required on every agent (background) patch: what changed and
    /// why, in one line. Stored alongside the provenance tag.
    pub revision_note: Option<String>,
    /// Pin or unpin the skill (`curator lock`).
    pub pinned: Option<bool>,
}

/// Patch a loaded skill through the write API.
///
/// Read-before-write is enforced: the current file is read and
/// validated first, the patch is applied to that content, the result
/// is re-validated (description ≤ 60 chars, body ≤ 15,360 chars), and
/// the new version is written atomically with a provenance tag and a
/// version bump.
pub fn patch_skill(
    dir: &Path,
    name: &str,
    patch: &SkillPatch,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    if patch.new_body.is_some() && patch.append_body.is_some() {
        return Err(SkillError::InvalidName {
            name: name.to_string(),
            reason: "new_body and append_body are mutually exclusive".to_string(),
        });
    }
    // Read-before-write: load and validate the current file.
    let path = resolve_skill_path(dir, name)?;
    let current = parse_skill_file_in(dir, &path)?;
    let mut fm = current.frontmatter.clone();
    let mut body = current.body.clone();

    if fm.pinned && provenance.source == ProvenanceSource::BackgroundReview {
        return Err(SkillError::PinnedPatchRefused {
            name: name.to_string(),
        });
    }
    if provenance.source == ProvenanceSource::BackgroundReview
        && patch
            .revision_note
            .as_deref()
            .unwrap_or("")
            .trim()
            .is_empty()
    {
        return Err(SkillError::RevisionNoteRequired);
    }
    if let Some(new_status) = patch.new_status {
        match (fm.status, new_status) {
            (SkillStatus::Proposed, SkillStatus::Trusted) => {
                return Err(SkillError::StatusTransitionRefused {
                    from: "proposed".to_string(),
                    to: "trusted".to_string(),
                    reason: "only human approval or the frozen-evaluator gate promotes a skill to trusted"
                        .to_string(),
                });
            }
            (_, SkillStatus::Archived) => {
                return Err(SkillError::StatusTransitionRefused {
                    from: fm.status.as_str().to_string(),
                    to: "archived".to_string(),
                    reason: "archive through delete_skill, not patch".to_string(),
                });
            }
            _ => fm.status = new_status,
        }
    }
    if let Some(description) = &patch.new_description {
        let chars = description.chars().count();
        if description.is_empty()
            || chars > MAX_DESCRIPTION_CHARS
            || description != description.trim()
        {
            return Err(SkillError::InvalidDescription { chars });
        }
        fm.description = description.clone();
    }
    if let Some(new_body) = &patch.new_body {
        body = new_body.clone();
    } else if let Some(appended) = &patch.append_body {
        if !body.ends_with('\n') {
            body.push('\n');
        }
        body.push_str(appended);
        if !body.ends_with('\n') {
            body.push('\n');
        }
    }
    validate_body(&body)?;
    if let Some(pinned) = patch.pinned {
        fm.pinned = pinned;
    }
    fm.version = bump_version(&fm.version, patch.bump.unwrap_or(VersionBump::Patch));
    fm.revised_at = Some(provenance.date.clone());
    let mut note = provenance.tag();
    if let Some(extra) = &patch.revision_note
        && !extra.trim().is_empty()
    {
        note = format!("{note} {extra}");
    }
    if note.chars().count() > MAX_REVISION_NOTE_CHARS {
        return Err(SkillError::InvalidRevisionNote {
            chars: note.chars().count(),
        });
    }
    fm.revision_note = Some(note);
    let rendered = render_skill_file(&fm, &body);
    check_file_cap(&rendered)?;
    write_atomic(&path, rendered.as_bytes())?;
    Ok(path)
}

/// Delete a skill through the write API — implemented as archive, never
/// delete (contract §3.3): the skill is re-written with status
/// `archived` under `skills/.archive/<name>/AGENT.md` (restorable via
/// [`restore_skill`]) and the live file is removed.
///
/// Refused for pinned skills, and for bundled skills when the delete
/// comes from the background (contract §3.6).
pub fn delete_skill(
    dir: &Path,
    name: &str,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    let path = resolve_skill_path(dir, name)?;
    let current = parse_skill_file_in(dir, &path)?;
    let fm = &current.frontmatter;
    if fm.pinned {
        return Err(SkillError::DeleteRefused {
            name: name.to_string(),
            reason: "skill is pinned (curator lock)".to_string(),
        });
    }
    if provenance.source == ProvenanceSource::BackgroundReview && fm.source.starts_with("bundled:")
    {
        return Err(SkillError::DeleteRefused {
            name: name.to_string(),
            reason: "background deletes are refused for bundled skills".to_string(),
        });
    }
    let mut archived_fm = fm.clone();
    archived_fm.status = SkillStatus::Archived;
    archived_fm.revised_at = Some(provenance.date.clone());
    let note = provenance.tag();
    if note.chars().count() > MAX_REVISION_NOTE_CHARS {
        return Err(SkillError::InvalidRevisionNote {
            chars: note.chars().count(),
        });
    }
    archived_fm.revision_note = Some(note);
    let rendered = render_skill_file(&archived_fm, &current.body);
    check_file_cap(&rendered)?;
    let archive_path = dir.join(".archive").join(name).join("AGENT.md");
    if archive_path.exists() {
        return Err(SkillError::AlreadyExists {
            name: format!(".archive/{name}"),
        });
    }
    // Archive first (atomic), then remove the live file: the safe order.
    write_atomic(&archive_path, rendered.as_bytes())?;
    fs::remove_file(&path)?;
    Ok(archive_path)
}

/// Restore an archived skill to the live library. It returns as
/// `proposed` — re-trust needs human approval or the evaluator gate.
/// The archived copy is removed once the live file is written.
pub fn restore_skill(
    dir: &Path,
    name: &str,
    provenance: &Provenance,
) -> Result<PathBuf, SkillError> {
    let archive_path = dir.join(".archive").join(name).join("AGENT.md");
    if !archive_path.is_file() {
        return Err(SkillError::NotFound {
            name: format!(".archive/{name}"),
        });
    }
    let current = parse_skill_file(&archive_path, name, None)?;
    let mut fm = current.frontmatter.clone();
    if fm.status != SkillStatus::Archived {
        return Err(SkillError::StatusTransitionRefused {
            from: fm.status.as_str().to_string(),
            to: "proposed".to_string(),
            reason: "only an archived skill can be restored".to_string(),
        });
    }
    fm.status = SkillStatus::Proposed;
    fm.revised_at = Some(provenance.date.clone());
    let note = provenance.tag();
    if note.chars().count() > MAX_REVISION_NOTE_CHARS {
        return Err(SkillError::InvalidRevisionNote {
            chars: note.chars().count(),
        });
    }
    fm.revision_note = Some(note);
    let rendered = render_skill_file(&fm, &current.body);
    check_file_cap(&rendered)?;
    let target = dir.join(&fm.category).join(name).join("AGENT.md");
    if target.exists() {
        return Err(SkillError::AlreadyExists {
            name: name.to_string(),
        });
    }
    write_atomic(&target, rendered.as_bytes())?;
    fs::remove_file(&archive_path)?;
    Ok(target)
}

/// Validate a skill body: non-empty, ≤ 15,360 characters and bytes.
fn validate_body(body: &str) -> Result<(), SkillError> {
    if body.trim().is_empty() {
        return Err(SkillError::EmptyBody);
    }
    let chars = body.chars().count();
    if chars > MAX_SKILL_BODY_CHARS || body.len() > MAX_SKILL_BODY_CHARS {
        return Err(SkillError::OversizeBody { chars });
    }
    Ok(())
}

/// Validate a rendered file against the whole-file byte cap.
fn check_file_cap(rendered: &str) -> Result<(), SkillError> {
    if rendered.len() > MAX_SKILL_FILE_BYTES {
        return Err(SkillError::OversizeFile {
            path: PathBuf::from("<new skill file>"),
            bytes: rendered.len(),
        });
    }
    Ok(())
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
            "defter-skills-write-test-{tag}-{n}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn fg(note: &str) -> Provenance {
        Provenance::now(ProvenanceSource::Foreground, note)
    }

    fn bg(note: &str) -> Provenance {
        Provenance::now(ProvenanceSource::BackgroundReview, note)
    }

    fn draft(name: &str, origin: SkillOrigin) -> SkillDraft {
        SkillDraft {
            name: name.to_string(),
            description: "A test skill for the write API".to_string(),
            version: None,
            origin,
            category: Some("general".to_string()),
            source: "user".to_string(),
            body: "# Test skill\n\nDo the thing.\n".to_string(),
            parent: None,
        }
    }

    fn seed_skill(dir: &Path, name: &str) {
        let skill_dir = dir.join("general").join(name);
        fs::create_dir_all(&skill_dir).expect("create skill dir");
        fs::write(
            skill_dir.join("AGENT.md"),
            format!(
                "---\nname: {name}\ndescription: A seeded skill\nversion: 1.2.3\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# {name}\n\nOriginal body.\n"
            ),
        )
        .expect("write skill");
    }

    #[test]
    fn agent_created_skill_lands_as_proposed() {
        let dir = temp_dir("proposed");
        let path = create_skill(
            &dir,
            &draft("agent-skill", SkillOrigin::Agent),
            &fg("created"),
        )
        .expect("create succeeds");
        let text = fs::read_to_string(&path).expect("read created skill");
        assert!(text.contains("status: proposed"));
        assert!(text.contains("origin: agent"));
        assert!(text.contains("version: 1.0.0"));
        assert!(text.contains("[foreground "));
        let index = SkillIndex::load(&dir).expect("library loads");
        assert_eq!(
            index.get("agent-skill").expect("entry").status,
            SkillStatus::Proposed
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn user_created_skill_lands_as_trusted() {
        let dir = temp_dir("trusted");
        create_skill(
            &dir,
            &draft("user-skill", SkillOrigin::User),
            &fg("created"),
        )
        .expect("create succeeds");
        let index = SkillIndex::load(&dir).expect("library loads");
        assert_eq!(
            index.get("user-skill").expect("entry").status,
            SkillStatus::Trusted
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_refuses_an_existing_name_patch_first() {
        let dir = temp_dir("exists");
        create_skill(&dir, &draft("dup-skill", SkillOrigin::User), &fg("created"))
            .expect("first create succeeds");
        let err = create_skill(&dir, &draft("dup-skill", SkillOrigin::User), &fg("again"))
            .expect_err("second create must fail");
        assert!(matches!(err, SkillError::AlreadyExists { .. }));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_rejects_session_artefact_names() {
        let dir = temp_dir("artefact");
        let mut bad = draft("fix-login-bug", SkillOrigin::User);
        bad.source = "user".to_string();
        assert!(
            create_skill(&dir, &bad, &fg("created")).is_err(),
            "fix- names are rejected at write time"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn create_rejects_oversize_body() {
        let dir = temp_dir("oversize");
        let mut big = draft("big-skill", SkillOrigin::User);
        big.body = "x".repeat(MAX_SKILL_BODY_CHARS + 1);
        assert!(matches!(
            create_skill(&dir, &big, &fg("created")),
            Err(SkillError::OversizeBody { .. })
        ));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn atomic_patch_applies_and_tags_provenance() {
        let dir = temp_dir("patch");
        seed_skill(&dir, "patchable");
        let path = patch_skill(
            &dir,
            "patchable",
            &SkillPatch {
                append_body: Some("Added rule: check twice.\n".to_string()),
                bump: Some(VersionBump::Minor),
                revision_note: Some("Added the double-check rule.".to_string()),
                ..Default::default()
            },
            &bg("background review"),
        )
        .expect("patch succeeds");
        // Read back: the file is whole, valid, and never half-written.
        let text = fs::read_to_string(&path).expect("patched file reads");
        assert!(text.contains("version: 1.3.0"), "minor bump from 1.2.3");
        assert!(text.contains("Added rule: check twice."));
        assert!(text.contains("Original body."));
        assert!(text.contains("[background_review "));
        assert!(text.contains("Added the double-check rule."));
        assert!(text.starts_with("---\nname: patchable\n"));
        let index = SkillIndex::load(&dir).expect("library still loads after patch");
        assert_eq!(index.get("patchable").expect("entry").version, "1.3.0");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn patch_rejects_overlong_description_and_leaves_file_unchanged() {
        let dir = temp_dir("patchbad");
        seed_skill(&dir, "guarded");
        let before = fs::read_to_string(dir.join("general").join("guarded").join("AGENT.md"))
            .expect("read before");
        let err = patch_skill(
            &dir,
            "guarded",
            &SkillPatch {
                new_description: Some("x".repeat(61)),
                ..Default::default()
            },
            &fg("bad patch"),
        )
        .expect_err("overlong description must fail");
        assert!(matches!(err, SkillError::InvalidDescription { .. }));
        let after = fs::read_to_string(dir.join("general").join("guarded").join("AGENT.md"))
            .expect("read after");
        assert_eq!(before, after, "failed patch leaves the file untouched");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn agent_patch_requires_a_revision_note() {
        let dir = temp_dir("patchnote");
        seed_skill(&dir, "noted");
        let err = patch_skill(
            &dir,
            "noted",
            &SkillPatch {
                append_body: Some("More text.\n".to_string()),
                ..Default::default()
            },
            &bg("background review"),
        )
        .expect_err("agent patch without a note must fail");
        assert!(matches!(err, SkillError::RevisionNoteRequired));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn patch_cannot_promote_proposed_to_trusted() {
        let dir = temp_dir("promote");
        create_skill(
            &dir,
            &draft("fresh-skill", SkillOrigin::Agent),
            &fg("created"),
        )
        .expect("create succeeds");
        let err = patch_skill(
            &dir,
            "fresh-skill",
            &SkillPatch {
                new_status: Some(SkillStatus::Trusted),
                revision_note: Some("Looks good.".to_string()),
                ..Default::default()
            },
            &fg("human? no — patch path"),
        )
        .expect_err("promotion via patch must fail");
        assert!(matches!(err, SkillError::StatusTransitionRefused { .. }));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn delete_archives_and_restore_brings_it_back_proposed() {
        let dir = temp_dir("delete");
        seed_skill(&dir, "doomed");
        let archived = delete_skill(&dir, "doomed", &fg("curator archive"))
            .expect("delete (archive) succeeds");
        assert_eq!(
            archived,
            dir.join(".archive").join("doomed").join("AGENT.md")
        );
        assert!(!dir.join("general").join("doomed").join("AGENT.md").exists());
        let text = fs::read_to_string(&archived).expect("archived file reads");
        assert!(text.contains("status: archived"));
        assert!(text.contains("[foreground "));
        let index = SkillIndex::load(&dir).expect("library loads");
        assert!(index.get("doomed").is_none(), "archived skill leaves L0");
        assert_eq!(index.archived_names(), &["doomed"]);

        let restored = restore_skill(&dir, "doomed", &fg("restore")).expect("restore succeeds");
        assert_eq!(
            restored,
            dir.join("general").join("doomed").join("AGENT.md")
        );
        let text = fs::read_to_string(&restored).expect("restored file reads");
        assert!(
            text.contains("status: proposed"),
            "restore returns as proposed"
        );
        assert!(!archived.exists());
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn background_delete_of_bundled_skill_is_refused() {
        let dir = temp_dir("bgdelete");
        let skill_dir = dir.join("general").join("bundled-one");
        fs::create_dir_all(&skill_dir).expect("create skill dir");
        fs::write(
            skill_dir.join("AGENT.md"),
            "---\nname: bundled-one\ndescription: A bundled skill\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: bundled:bundled-one\n---\n\n# bundled-one\n\nBody.\n",
        )
        .expect("write skill");
        let err = delete_skill(&dir, "bundled-one", &bg("background review"))
            .expect_err("background delete of bundled must fail");
        assert!(matches!(err, SkillError::DeleteRefused { .. }));
        assert!(skill_dir.join("AGENT.md").exists(), "file untouched");
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn utc_today_has_the_right_shape() {
        let today = utc_today();
        assert_eq!(today.len(), 10);
        assert_eq!(today.as_bytes()[4], b'-');
        assert_eq!(today.as_bytes()[7], b'-');
        assert!(crate::skills::frontmatter::validate_date(&today).is_ok());
    }
}
