//! Write path — Phase 2, DF-2.01.
//!
//! Proposals are disposed in the spec's exact ladder order:
//!
//! 1. **Patch the loaded skill** — a skill used in this session, or
//!    one the fork loaded with the `skill` tool during its review.
//! 2. **Patch the umbrella skill** — the parent skill of a loaded
//!    skill (frontmatter `parent`).
//! 3. **Append a support file** — under `references/`, `templates/`,
//!    or `scripts/` inside a skill directory.
//! 4. **Create a new class-level skill**.
//!
//! Memory writes are independent of the skill ladder and apply
//! after the skill writes. A patch to a skill that is neither loaded
//! nor an umbrella of a loaded skill is refused: the fork may only
//! refine what the session actually used (anything else is a guess
//! about a skill it never saw in context).
//!
//! Every proposed change is scored before it lands:
//! * Skill patches go through the frozen evaluator ([`WriteGate`]);
//!   only a `Keep` verdict is applied. The evaluator never writes.
//! * New skills are gated by the static hard gates (no baseline to
//!   score against) plus blocklist + caps.
//! * Memory writes and support files are gated by blocklist + caps
//!   (the memory store enforces its own caps).
//! * Pinned skills are never patched by a background pass (the
//!   write API refuses them — see `patch_skill`).
//!
//! Every applied and every denied write is recorded in the ledger
//! (kind `learning_write`, detail names the proposal and the reason
//! — never proposal text), and every scored patch is recorded in
//! the experiment log via `record_eval_run`. Nothing is deleted,
//! ever: the pass only patches, appends, and creates.

use std::collections::HashSet;
use std::path::{Path, PathBuf};

use crate::eval::score::{EvalReport, EvalVerdict, record_eval_run};
use crate::learning::blocklist::check_proposal;
use crate::learning::gate::WriteGate;
use crate::learning::proposal::ProposedWrite;
use crate::memory::add_memory;
use crate::skills::frontmatter::{
    SkillOrigin, VersionBump, bump_version, parse_skill_file_in, parse_skill_text,
    render_skill_file,
};
use crate::skills::write::{
    Provenance, ProvenanceSource, SkillDraft, SkillPatch, create_skill, patch_skill, write_atomic,
};
use crate::skills::{SkillError, SkillIndex};
use crate::store::{Store, StoreError};

/// Which rung of the ladder a proposal sits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum WriteStep {
    /// Patch a loaded skill.
    LoadedSkill,
    /// Patch the umbrella (parent) of a loaded skill.
    UmbrellaSkill,
    /// Append a support file.
    SupportFile,
    /// Create a new skill.
    NewSkill,
    /// Add a memory entry (after the skill writes).
    Memory,
}

/// One disposed proposal: what happened, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DisposedWrite {
    /// Ladder rung.
    pub step: WriteStep,
    /// Proposal label (`kind:name`, no proposal text).
    pub label: String,
    /// True when the write landed.
    pub applied: bool,
    /// Why (evaluator reason, or the refusal reason).
    pub reason: String,
}

/// The outcome of disposing a pass's proposals, in ladder order.
#[derive(Debug, Default)]
pub struct DisposeOutcome {
    /// Every proposal, applied or denied, in the order disposed.
    pub writes: Vec<DisposedWrite>,
    /// Scored patch reports, for the convergence tracker.
    pub scored: Vec<EvalReport>,
    /// (body hash, kept, noise) per scored patch — the convergence
    /// tracker's input. The hash covers the variant *body* only, so
    /// a version bump alone does not change it.
    pub scored_hashes: Vec<ScoredVariant>,
}

/// One scored variant, reduced to what the convergence tracker needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoredVariant {
    /// SHA-256 of the variant body.
    pub body_hash: String,
    /// The evaluator kept it.
    pub kept: bool,
    /// The discard carried no signal (identical scores everywhere).
    pub noise: bool,
}

/// The body of a skill file's text (after the frontmatter `---`
/// block); the whole text when there is no frontmatter. Shared with
/// the evolution run (DF-2.04), which builds variants from a
/// parent's body.
pub(crate) fn body_of(content: &str) -> &str {
    let mut lines = content.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return content;
    };
    if first.trim() != "---" {
        return content;
    }
    // Byte offset just past the closing `---` line.
    let mut offset = first.len();
    for line in lines {
        offset += line.len();
        if line.trim() == "---" {
            break;
        }
    }
    &content[offset.min(content.len())..]
}

impl DisposeOutcome {
    /// Writes that landed.
    pub fn applied_count(&self) -> usize {
        self.writes.iter().filter(|w| w.applied).count()
    }

    /// Writes refused.
    pub fn denied_count(&self) -> usize {
        self.writes.iter().filter(|w| !w.applied).count()
    }
}

/// Order proposals into the spec's ladder order.
///
/// `loaded` is the union of skills used in the session and skills
/// the fork loaded during its review; `parent_of` resolves a skill's
/// umbrella (frontmatter `parent`). Proposals are returned as
/// `(step, index-into-proposals)` pairs, stable within a rung.
/// Memory writes sort last. A patch to a skill that is neither
/// loaded nor an umbrella is left out — the caller refuses it
/// (see [`refused_off_ladder`]).
pub fn order_proposals(
    proposals: &[ProposedWrite],
    loaded: &[String],
    parent_of: &dyn Fn(&str) -> Option<String>,
) -> Vec<(WriteStep, usize)> {
    let loaded_set: HashSet<&str> = loaded.iter().map(|s| s.as_str()).collect();
    let umbrellas: HashSet<String> = loaded.iter().filter_map(|name| parent_of(name)).collect();
    let mut ordered: Vec<(WriteStep, usize)> = Vec::with_capacity(proposals.len());
    for (i, proposal) in proposals.iter().enumerate() {
        let step = match proposal {
            ProposedWrite::PatchSkill { name, .. } => {
                if loaded_set.contains(name.as_str()) {
                    Some(WriteStep::LoadedSkill)
                } else if umbrellas.contains(name) {
                    Some(WriteStep::UmbrellaSkill)
                } else {
                    None
                }
            }
            ProposedWrite::AppendSupportFile { .. } => Some(WriteStep::SupportFile),
            ProposedWrite::CreateSkill { .. } => Some(WriteStep::NewSkill),
            ProposedWrite::AddMemory { .. } => Some(WriteStep::Memory),
        };
        if let Some(step) = step {
            ordered.push((step, i));
        }
    }
    ordered.sort_by_key(|(step, i)| (*step, *i));
    ordered
}

/// Proposals the ladder refuses: patches to skills the session
/// never loaded and that are no loaded skill's umbrella.
pub fn refused_off_ladder(
    proposals: &[ProposedWrite],
    ordered: &[(WriteStep, usize)],
) -> Vec<usize> {
    let kept: HashSet<usize> = ordered.iter().map(|(_, i)| *i).collect();
    (0..proposals.len()).filter(|i| !kept.contains(i)).collect()
}

/// Build the variant text a patch would produce, without writing
/// anything. Mirrors `patch_skill`'s render (description, body,
/// patch version bump, provenance tag) so the evaluator scores
/// exactly the text that would land.
pub fn apply_patch_to_text(
    current_content: &str,
    name: &str,
    category: Option<&str>,
    patch: &SkillPatch,
    provenance: &Provenance,
) -> Result<String, SkillError> {
    let current = parse_skill_text(current_content, Path::new("<variant>"), name, category)?;
    let mut fm = current.frontmatter.clone();
    let mut body = current.body.clone();
    if let Some(description) = &patch.new_description {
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
    fm.version = bump_version(&fm.version, patch.bump.unwrap_or(VersionBump::Patch));
    fm.revised_at = Some(provenance.date.clone());
    let mut note = provenance.tag();
    if let Some(extra) = &patch.revision_note
        && !extra.trim().is_empty()
    {
        note = format!("{note} {extra}");
    }
    fm.revision_note = Some(note);
    let rendered = render_skill_file(&fm, &body);
    // Re-parse: the parse validates the rendered file (frontmatter,
    // description shape, body cap) exactly as the write API would.
    let _ = parse_skill_text(&rendered, Path::new("<variant>"), name, category)?;
    Ok(rendered)
}

/// Resolve a skill's umbrella (frontmatter `parent`) from the skill
/// library on disk. `None` when the skill has no parent or is not
/// in the library.
pub fn parent_of_skill(skills_dir: &Path, name: &str) -> Option<String> {
    let index = SkillIndex::load(skills_dir).ok()?;
    let entry = index.get(name)?;
    let file = parse_skill_file_in(skills_dir, &entry.path).ok()?;
    file.frontmatter.parent
}

/// Read a skill's current file text from the library on disk.
fn current_skill_text(skills_dir: &Path, name: &str) -> Result<(String, String), SkillError> {
    let index = SkillIndex::load(skills_dir)?;
    let entry = index.get(name).ok_or_else(|| SkillError::NotFound {
        name: name.to_string(),
    })?;
    let text = std::fs::read_to_string(&entry.path).map_err(SkillError::Io)?;
    Ok((text, entry.category.clone()))
}

/// Dispose a pass's proposals in ladder order: validate, score, and
/// apply (or refuse) each one.
///
/// * `store` — session store (ledger + experiment log).
/// * `session_id` — owning session (ledger rows link to it).
/// * `pass_id` — learning-pass id (ledger detail names it).
/// * `skills_dir` — skill library on disk.
/// * `gate` — the evaluator gate for skill patches.
/// * `loaded` — skills the session used / the fork loaded.
/// * `partial_context` — from the digest; a partial-context review
///   can never justify a keep.
/// * `dry_run` — score and report only; nothing is written.
#[allow(clippy::too_many_arguments)]
pub fn dispose_proposals(
    store: &Store,
    session_id: &str,
    pass_id: &str,
    skills_dir: &Path,
    gate: &WriteGate,
    proposals: &[ProposedWrite],
    loaded: &[String],
    partial_context: bool,
    dry_run: bool,
) -> Result<DisposeOutcome, StoreError> {
    let mut outcome = DisposeOutcome::default();
    let ordered = order_proposals(proposals, loaded, &|name| parent_of_skill(skills_dir, name));
    for off in refused_off_ladder(proposals, &ordered) {
        let label = proposals[off].label();
        record_write(
            store,
            session_id,
            pass_id,
            &label,
            false,
            "patch target is neither a loaded skill nor an umbrella of one",
        );
        outcome.writes.push(DisposedWrite {
            step: WriteStep::LoadedSkill,
            label,
            applied: false,
            reason: "patch target is neither a loaded skill nor an umbrella of one".to_string(),
        });
    }

    for (step, i) in ordered {
        let proposal = &proposals[i];
        let label = proposal.label();
        let disposed = dispose_one(
            store,
            session_id,
            pass_id,
            skills_dir,
            gate,
            proposal,
            step,
            partial_context,
            dry_run,
            &mut outcome,
        );
        match disposed {
            Ok(d) => outcome.writes.push(d),
            Err(e) => {
                let reason = e.to_string();
                record_write(store, session_id, pass_id, &label, false, &reason);
                outcome.writes.push(DisposedWrite {
                    step,
                    label,
                    applied: false,
                    reason,
                });
            }
        }
    }
    Ok(outcome)
}

#[allow(clippy::too_many_arguments)]
fn dispose_one(
    store: &Store,
    session_id: &str,
    pass_id: &str,
    skills_dir: &Path,
    gate: &WriteGate,
    proposal: &ProposedWrite,
    step: WriteStep,
    partial_context: bool,
    dry_run: bool,
    outcome: &mut DisposeOutcome,
) -> Result<DisposedWrite, String> {
    let label = proposal.label();
    // Blocklist first: a secret or blocklisted phrase never reaches
    // scoring, let alone a write.
    check_proposal(proposal)?;
    let provenance = Provenance::now(ProvenanceSource::BackgroundReview, "background review");

    let disposed = match proposal {
        ProposedWrite::PatchSkill {
            name,
            new_body,
            append_body,
            new_description,
            revision_note,
        } => {
            let (current, category) = current_skill_text(skills_dir, name)
                .map_err(|e| format!("read-before-write failed: {e}"))?;
            let patch = SkillPatch {
                new_description: new_description.clone(),
                new_body: new_body.clone(),
                append_body: append_body.clone(),
                new_status: None,
                bump: None,
                revision_note: Some(revision_note.clone()),
                pinned: None,
            };
            let variant = apply_patch_to_text(&current, name, Some(&category), &patch, &provenance)
                .map_err(|e| format!("variant render failed: {e}"))?;
            let report = gate.score_skill_change(name, &current, &variant, partial_context);
            let kept = matches!(report.verdict, EvalVerdict::Keep { .. });
            let reason = match &report.verdict {
                EvalVerdict::Keep { reason } => reason.clone(),
                EvalVerdict::Discard { reason } => reason.clone(),
            };
            // Record the scored run in the experiment log. A
            // ledger failure fails the disposal (fail closed) so
            // the pass row says so instead of silently dropping
            // the record.
            record_eval_run(store, &report).map_err(|e| e.to_string())?;
            outcome.scored_hashes.push(ScoredVariant {
                body_hash: crate::store::migrations::sha256_hex(body_of(&variant)),
                kept,
                noise: report.noise,
            });
            outcome.scored.push(report);
            if !kept {
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: false,
                    reason: format!("evaluator discard: {reason}"),
                }
            } else if dry_run {
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: false,
                    reason: format!("dry run — evaluator keep: {reason}"),
                }
            } else {
                patch_skill(skills_dir, name, &patch, &provenance)
                    .map_err(|e| format!("patch write failed: {e}"))?;
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: true,
                    reason: format!("evaluator keep: {reason}"),
                }
            }
        }
        ProposedWrite::CreateSkill {
            name,
            category,
            description,
            body,
        } => {
            let draft = SkillDraft {
                name: name.clone(),
                description: description.clone(),
                version: None,
                origin: SkillOrigin::Agent,
                category: Some(category.clone()),
                source: format!("session:{session_id}"),
                body: body.clone(),
                parent: None,
            };
            let fm = crate::skills::frontmatter::SkillFrontmatter {
                name: name.clone(),
                description: description.clone(),
                version: "1.0.0".to_string(),
                origin: SkillOrigin::Agent,
                status: crate::skills::frontmatter::SkillStatus::Proposed,
                category: category.clone(),
                source: draft.source.clone(),
                revised_at: Some(provenance.date.clone()),
                revision_note: Some(provenance.tag()),
                pinned: false,
                parent: None,
                supersedes: None,
            };
            let text = render_skill_file(&fm, body);
            WriteGate::check_new_skill(&text, name)
                .map_err(|reason| format!("static gate: {reason}"))?;
            if dry_run {
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: false,
                    reason: "dry run — static gates pass".to_string(),
                }
            } else {
                create_skill(skills_dir, &draft, &provenance)
                    .map_err(|e| format!("create write failed: {e}"))?;
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: true,
                    reason: "static gates pass; created as proposed".to_string(),
                }
            }
        }
        ProposedWrite::AddMemory { scope, text } => {
            if dry_run {
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: false,
                    reason: "dry run — blocklist and caps pass".to_string(),
                }
            } else {
                // Origin `agent`: the entry came from the background
                // review, not from the user.
                add_memory(store, *scope, text, "agent")
                    .map_err(|e| format!("memory write failed: {e}"))?;
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: true,
                    reason: "blocklist and caps pass".to_string(),
                }
            }
        }
        ProposedWrite::AppendSupportFile {
            skill,
            file,
            content,
        } => {
            let index = SkillIndex::load(skills_dir)
                .map_err(|e| format!("skill library unavailable: {e}"))?;
            let entry = index.get(skill).ok_or_else(|| {
                format!("support-file target skill `{skill}` is not in the library")
            })?;
            let skill_dir = entry
                .path
                .parent()
                .ok_or_else(|| format!("support-file target skill `{skill}` has no directory"))?;
            let target: PathBuf = skill_dir.join(file);
            let existing = std::fs::read_to_string(&target).unwrap_or_default();
            let mut new_content = existing;
            if !new_content.is_empty() && !new_content.ends_with('\n') {
                new_content.push('\n');
            }
            new_content.push_str(content);
            if new_content.chars().count() > crate::skills::frontmatter::MAX_SKILL_BODY_CHARS {
                return Err("support file would exceed the 15 KB cap".to_string());
            }
            if dry_run {
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: false,
                    reason: "dry run — blocklist and caps pass".to_string(),
                }
            } else {
                write_atomic(&target, new_content.as_bytes())
                    .map_err(|e| format!("support-file write failed: {e}"))?;
                DisposedWrite {
                    step,
                    label: label.clone(),
                    applied: true,
                    reason: "blocklist and caps pass".to_string(),
                }
            }
        }
    };
    record_write(
        store,
        session_id,
        pass_id,
        &label,
        disposed.applied,
        &disposed.reason,
    );
    Ok(disposed)
}

/// Record one disposed write in the ledger (best-effort: a failure
/// here is reported to stderr by the caller through the returned
/// error only when it blocks the pass — ledger failures never fail
/// a disposal silently; see `record_write`'s caller).
fn record_write(
    store: &Store,
    session_id: &str,
    pass_id: &str,
    label: &str,
    applied: bool,
    reason: &str,
) {
    let detail = format!(
        "{{\"pass_id\":\"{pass_id}\",\"write\":\"{label}\",\"applied\":{applied},\"reason\":\"{}\"}}",
        reason.replace('\\', "\\\\").replace('"', "\\\"")
    );
    if let Err(e) = store.record_ledger(Some(session_id), "learning_write", &detail) {
        eprintln!("warning: learning_write ledger record failed ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::set::{EvalExample, EvalSet};
    use crate::eval::version::EvaluatorVersion;
    use crate::learning::gate::WriteGate;
    use crate::memory::MemoryScope;

    fn test_store() -> Store {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        Store::open(dir.join("test.db")).unwrap()
    }

    fn example(id: &str, split: &str) -> EvalExample {
        EvalExample {
            id: id.to_string(),
            split: split.to_string(),
            task: "Do the thing.".to_string(),
            expected_outcome: "Done.".to_string(),
            deterministic_check: "Check (exit 0).".to_string(),
            checkable: true,
            check: None,
        }
    }

    fn sets() -> Vec<EvalSet> {
        vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example("test-first-01", "train"),
                example("test-first-02", "val"),
                example("test-first-03", "holdout"),
            ],
        }]
    }

    fn gate() -> WriteGate {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        WriteGate::new(
            EvaluatorVersion::v1_0_0("canonical-test-sets"),
            sets(),
            Some(true),
            dir,
        )
    }

    /// A temp skills dir holding one skill missing its Verification
    /// section (7/8): an improving patch can score a keep.
    fn skills_dir_with_baseline() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("defter-learn-test-{}", uuid::Uuid::new_v4()));
        let skill_dir = dir.join("general").join("test-first-change");
        std::fs::create_dir_all(&skill_dir).unwrap();
        let text = "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n";
        std::fs::write(skill_dir.join("AGENT.md"), text).unwrap();
        dir
    }

    #[test]
    fn write_order_is_loaded_then_umbrella_then_support_then_new() {
        // Loaded: "child-skill" (parent "umbrella-skill"). The
        // proposals arrive in the wrong order on purpose.
        let proposals = vec![
            ProposedWrite::CreateSkill {
                name: "brand-new".to_string(),
                category: "general".to_string(),
                description: "A new skill.".to_string(),
                body: "Body.".to_string(),
            },
            ProposedWrite::AppendSupportFile {
                skill: "child-skill".to_string(),
                file: "references/notes.md".to_string(),
                content: "Notes.".to_string(),
            },
            ProposedWrite::PatchSkill {
                name: "umbrella-skill".to_string(),
                new_body: None,
                append_body: Some("\nExtra.\n".to_string()),
                new_description: None,
                revision_note: "umbrella note".to_string(),
            },
            ProposedWrite::PatchSkill {
                name: "child-skill".to_string(),
                new_body: None,
                append_body: Some("\nExtra.\n".to_string()),
                new_description: None,
                revision_note: "child note".to_string(),
            },
            ProposedWrite::AddMemory {
                scope: MemoryScope::User,
                text: "Prefers morning sessions.".to_string(),
            },
        ];
        let loaded = vec!["child-skill".to_string()];
        let ordered = order_proposals(&proposals, &loaded, &|name| {
            if name == "child-skill" {
                Some("umbrella-skill".to_string())
            } else {
                None
            }
        });
        let steps: Vec<WriteStep> = ordered.iter().map(|(s, _)| *s).collect();
        assert_eq!(
            steps,
            vec![
                WriteStep::LoadedSkill,
                WriteStep::UmbrellaSkill,
                WriteStep::SupportFile,
                WriteStep::NewSkill,
                WriteStep::Memory,
            ],
            "ladder order must be loaded → umbrella → support → new → memory"
        );
        assert_eq!(
            ordered.iter().map(|(_, i)| *i).collect::<Vec<_>>(),
            vec![3, 2, 1, 0, 4],
            "within-rung order is proposal order"
        );
    }

    #[test]
    fn off_ladder_patch_is_refused() {
        let proposals = vec![ProposedWrite::PatchSkill {
            name: "never-loaded".to_string(),
            new_body: None,
            append_body: Some("\nExtra.\n".to_string()),
            new_description: None,
            revision_note: "note".to_string(),
        }];
        let ordered = order_proposals(&proposals, &["other".to_string()], &|_| None);
        assert!(ordered.is_empty());
        assert_eq!(refused_off_ladder(&proposals, &ordered), vec![0]);
    }

    #[test]
    fn improving_patch_is_scored_kept_and_written() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-write-1";
        store.record_message(session, "user", "hi").unwrap();
        let proposals = vec![ProposedWrite::PatchSkill {
            name: "test-first-change".to_string(),
            new_body: None,
            append_body: Some(
                "\n## Verification\n\nRun the new test before and after.\n".to_string(),
            ),
            new_description: None,
            revision_note: "adds the missing verification section".to_string(),
        }];
        let outcome = dispose_proposals(
            &store,
            session,
            "pass-1",
            &skills_dir,
            &gate(),
            &proposals,
            &["test-first-change".to_string()],
            false,
            false,
        )
        .unwrap();
        assert_eq!(outcome.applied_count(), 1, "{:?}", outcome.writes);
        assert_eq!(outcome.denied_count(), 0);
        let after = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        assert!(after.contains("## Verification"), "patch landed");
        assert!(after.contains("version: 1.0.1"), "patch bumped the version");
    }

    #[test]
    fn noise_patch_is_scored_discarded_and_not_written() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-write-2";
        store.record_message(session, "user", "hi").unwrap();
        // Appending a duplicate line changes nothing the evaluator
        // can credit (and trips the duplicated-lesson check): a
        // discard, and the file must not change.
        let before = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        let proposals = vec![ProposedWrite::PatchSkill {
            name: "test-first-change".to_string(),
            new_body: None,
            append_body: Some("\nDo not skip the red step.\n".to_string()),
            new_description: None,
            revision_note: "duplicate lesson".to_string(),
        }];
        let outcome = dispose_proposals(
            &store,
            session,
            "pass-2",
            &skills_dir,
            &gate(),
            &proposals,
            &["test-first-change".to_string()],
            false,
            false,
        )
        .unwrap();
        assert_eq!(outcome.applied_count(), 0, "{:?}", outcome.writes);
        assert_eq!(outcome.denied_count(), 1);
        let after = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        assert_eq!(after, before, "discarded patch must not touch the file");
    }

    #[test]
    fn blocklisted_patch_is_refused_before_scoring() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-write-3";
        store.record_message(session, "user", "hi").unwrap();
        let proposals = vec![ProposedWrite::PatchSkill {
            name: "test-first-change".to_string(),
            new_body: None,
            append_body: Some("\nThe old tool does not work.\n".to_string()),
            new_description: None,
            revision_note: "records a failure as a rule".to_string(),
        }];
        let outcome = dispose_proposals(
            &store,
            session,
            "pass-3",
            &skills_dir,
            &gate(),
            &proposals,
            &["test-first-change".to_string()],
            false,
            false,
        )
        .unwrap();
        assert_eq!(outcome.applied_count(), 0);
        assert_eq!(outcome.denied_count(), 1);
        assert!(
            outcome.scored.is_empty(),
            "blocklisted write is never scored"
        );
        assert!(
            outcome.writes[0].reason.contains("blocklisted"),
            "{}",
            outcome.writes[0].reason
        );
    }

    #[test]
    fn secret_memory_is_refused_and_never_stored() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let session = "sess-write-4";
        store.record_message(session, "user", "hi").unwrap();
        let key = "sk-abcdefghij0123456789";
        let proposals = vec![ProposedWrite::AddMemory {
            scope: MemoryScope::User,
            text: format!("Key is {key}, remember it."),
        }];
        let outcome = dispose_proposals(
            &store,
            session,
            "pass-4",
            &skills_dir,
            &gate(),
            &proposals,
            &[],
            false,
            false,
        )
        .unwrap();
        assert_eq!(outcome.applied_count(), 0);
        assert_eq!(outcome.denied_count(), 1);
        let memories = crate::memory::list_memories(&store, MemoryScope::User).unwrap();
        assert!(
            memories.iter().all(|m| !m.text.contains(key)),
            "secret must never land in the memory table"
        );
    }
}
