//! Skill index (L0) and progressive-disclosure loaders (L1/L2).
//!
//! Layout: `skills/<category>/<name>/AGENT.md` (contract §1). The
//! approved seed library is flat — `seed/skills/<name>/AGENT.md` — and
//! is accepted on read with category `general` (see `frontmatter`).
//!
//! Progressive disclosure (plan §2.7):
//! * **L0** — names + descriptions only, in every prompt. Rendered by
//!   [`SkillIndex::render_l0`]; the budget is enforced by
//!   [`SkillIndex::load_with_budget`] and [`SkillIndex::top_n_by_scores`].
//!   If the index would exceed its budget, only the top-N skills (by
//!   usage/outcome rank) are loaded — a description is never truncated
//!   silently. Omitted skills are listed in [`SkillIndex::omitted_names`]
//!   (Guard 3: no silent truncation anywhere in the learning path).
//! * **L1** — the full skill body, loaded on demand
//!   ([`SkillIndex::load_body`]).
//! * **L2** — reference/support files under a skill's `references/`,
//!   `templates/`, or `scripts/` directory, loaded on demand
//!   ([`SkillIndex::load_reference`]).
//!
//! A bad skill file never kills a load: it is recorded in
//! [`SkillIndex::errors`] and the rest of the library still loads.
//! [`SkillIndex::load_strict`] is the fail-fast variant.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::skills::error::SkillError;
use crate::skills::frontmatter::{
    MAX_SKILL_FILE_BYTES, SkillFrontmatter, SkillStatus, parse_skill_file, parse_skill_file_in,
};

/// Default L0 index budget in characters: ~3,000 tokens for the full
/// catalog at ~4 chars/token (plan §2.7).
pub const DEFAULT_L0_BUDGET_CHARS: usize = 12_000;

/// One L0 index entry: name + description, plus the metadata the
/// driver protocol's `skills/list` returns (contract 01 §5.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillEntry {
    pub name: String,
    pub description: String,
    pub version: String,
    pub status: SkillStatus,
    pub origin: String,
    pub category: String,
    pub revised_at: Option<String>,
    /// Absolute path of the skill's `AGENT.md`.
    pub path: PathBuf,
}

impl SkillEntry {
    /// One L0 line, exactly as pasted into a prompt.
    #[must_use]
    pub fn l0_line(&self) -> String {
        format!("- {}: {}\n", self.name, self.description)
    }

    /// Build an entry from parsed frontmatter and its file path.
    fn from_frontmatter(fm: &SkillFrontmatter, path: PathBuf) -> Self {
        Self {
            name: fm.name.clone(),
            description: fm.description.clone(),
            version: fm.version.clone(),
            status: fm.status,
            origin: fm.origin.as_str().to_string(),
            category: fm.category.clone(),
            revised_at: fm.revised_at.clone(),
            path,
        }
    }
}

/// A skill file that failed to load, with the reason. The load carries
/// on without it — this list is how the failure stays visible.
#[derive(Debug, Clone)]
pub struct SkillLoadError {
    pub path: PathBuf,
    pub error: SkillError,
}

/// The loaded L0 skill index for one skills directory.
#[derive(Debug, Clone)]
pub struct SkillIndex {
    dir: PathBuf,
    /// Live skills (`trusted` + `proposed`), sorted by name.
    entries: Vec<SkillEntry>,
    /// Names found under `.archive/` (excluded from L0, restorable).
    archived: Vec<String>,
    /// Names left out by the L0 budget, in rank order (never silent).
    omitted: Vec<String>,
    /// Files that failed to load, with reasons.
    errors: Vec<SkillLoadError>,
}

/// The contract name for the loaded index.
pub type Index = SkillIndex;

impl SkillIndex {
    /// Load every skill in `dir` (no L0 budget applied).
    pub fn load(dir: &Path) -> Result<Self, SkillError> {
        Self::load_inner(dir, None)
    }

    /// Load every skill in `dir`, failing on the first bad file.
    pub fn load_strict(dir: &Path) -> Result<Self, SkillError> {
        let index = Self::load_inner(dir, None)?;
        if let Some(first) = index.errors.first() {
            return Err(SkillError::Io(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                format!(
                    "skill file {} failed to load: {}",
                    first.path.display(),
                    first.error
                ),
            )));
        }
        Ok(index)
    }

    /// Load skills in `dir`, keeping only the top-ranked entries that
    /// fit `max_chars` of L0 rendering. Rank is deterministic until the
    /// store supplies usage/outcome scores (Phase 2): `trusted` before
    /// `proposed`, then name order. Skills that do not fit are listed
    /// in [`SkillIndex::omitted_names`]; archived skills are excluded
    /// before budgeting.
    pub fn load_with_budget(dir: &Path, max_chars: usize) -> Result<Self, SkillError> {
        Self::load_inner(dir, Some(max_chars))
    }

    fn load_inner(dir: &Path, budget: Option<usize>) -> Result<Self, SkillError> {
        if !dir.is_dir() {
            return Err(SkillError::SkillsDirNotFound {
                path: dir.to_path_buf(),
            });
        }
        let mut entries: Vec<SkillEntry> = Vec::new();
        let mut archived: Vec<String> = Vec::new();
        let mut errors: Vec<SkillLoadError> = Vec::new();

        let scan_skill = |skill_dir: &Path,
                          category: Option<&str>,
                          entries: &mut Vec<SkillEntry>,
                          errors: &mut Vec<SkillLoadError>| {
            let Some(dir_name) = skill_dir.file_name().and_then(|n| n.to_str()) else {
                return;
            };
            let file = skill_dir.join("AGENT.md");
            if !file.is_file() {
                return;
            }
            match parse_skill_file(&file, dir_name, category) {
                Ok(parsed) => {
                    entries.push(SkillEntry::from_frontmatter(&parsed.frontmatter, file));
                }
                Err(e) => errors.push(SkillLoadError {
                    path: file,
                    error: e,
                }),
            }
        };

        let mut top: Vec<PathBuf> = Vec::new();
        for entry in std::fs::read_dir(dir)? {
            let entry = entry?;
            let path = entry.path();
            if !path.is_dir() {
                continue;
            }
            let name = entry.file_name();
            let Some(name) = name.to_str() else { continue };
            if name == ".archive" {
                for archived_entry in std::fs::read_dir(&path)? {
                    let archived_entry = archived_entry?;
                    let archived_path = archived_entry.path();
                    if archived_path.is_dir()
                        && archived_path.join("AGENT.md").is_file()
                        && let Some(n) = archived_path.file_name().and_then(|n| n.to_str())
                    {
                        archived.push(n.to_string());
                    }
                }
                continue;
            }
            if name.starts_with('.') {
                continue;
            }
            top.push(path);
        }
        top.sort();

        for path in &top {
            // Flat layout (`<name>/AGENT.md`, the seed shape) …
            if path.join("AGENT.md").is_file() {
                scan_skill(path, None, &mut entries, &mut errors);
                continue;
            }
            // … or categorised layout (`<category>/<name>/AGENT.md`).
            let Some(category) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            let mut subs: Vec<PathBuf> = Vec::new();
            for entry in std::fs::read_dir(path)? {
                let entry = entry?;
                if entry.path().is_dir() {
                    subs.push(entry.path());
                }
            }
            subs.sort();
            for sub in &subs {
                scan_skill(sub, Some(category), &mut entries, &mut errors);
            }
        }

        // Duplicate names (same skill in two places): keep the first,
        // record the rest as errors — never silently shadow one.
        let mut seen: Vec<String> = Vec::new();
        entries.retain(|e| {
            if seen.contains(&e.name) {
                errors.push(SkillLoadError {
                    path: e.path.clone(),
                    error: SkillError::InvalidName {
                        name: e.name.clone(),
                        reason: "duplicate skill name in this library".to_string(),
                    },
                });
                false
            } else {
                seen.push(e.name.clone());
                true
            }
        });

        // Archived skills never enter L0.
        let mut live: Vec<SkillEntry> = entries
            .into_iter()
            .filter(|e| e.status != SkillStatus::Archived)
            .collect();
        live.sort_by(|a, b| a.name.cmp(&b.name));

        let mut omitted: Vec<String> = Vec::new();
        if let Some(max_chars) = budget {
            // Rank: trusted first, then proposed; name order within.
            let mut ranked: Vec<SkillEntry> = live.clone();
            ranked.sort_by(|a, b| a.status.cmp(&b.status).then_with(|| a.name.cmp(&b.name)));
            let mut kept: Vec<SkillEntry> = Vec::new();
            let mut used = 0usize;
            // Top-N in rank order: stop at the first entry that does
            // not fit; never skip ahead to a shorter one, and never
            // truncate a description to make it fit.
            let mut stop_at: Option<usize> = None;
            for (i, entry) in ranked.iter().enumerate() {
                let line_len = entry.l0_line().chars().count();
                if used + line_len > max_chars {
                    stop_at = Some(i);
                    break;
                }
                used += line_len;
                kept.push(entry.clone());
            }
            if let Some(i) = stop_at {
                omitted = ranked[i..].iter().map(|e| e.name.clone()).collect();
            }
            // Kept entries go back to name order for stable output.
            kept.sort_by(|a, b| a.name.cmp(&b.name));
            live = kept;
        }

        archived.sort();
        Ok(Self {
            dir: dir.to_path_buf(),
            entries: live,
            archived,
            omitted,
            errors,
        })
    }

    /// The directory this index was loaded from.
    #[must_use]
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// Live L0 entries (`trusted` + `proposed`), sorted by name.
    #[must_use]
    pub fn entries(&self) -> &[SkillEntry] {
        &self.entries
    }

    /// Names of the live entries.
    #[must_use]
    pub fn names(&self) -> Vec<String> {
        self.entries.iter().map(|e| e.name.clone()).collect()
    }

    /// Look up one entry by name.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<&SkillEntry> {
        self.entries.iter().find(|e| e.name == name)
    }

    /// Number of live entries.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// True when the index holds no live entries.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Names found under `.archive/` (excluded from L0, restorable).
    #[must_use]
    pub fn archived_names(&self) -> &[String] {
        &self.archived
    }

    /// Names left out by the L0 budget, in rank order.
    /// Empty when no budget was applied or everything fit.
    #[must_use]
    pub fn omitted_names(&self) -> &[String] {
        &self.omitted
    }

    /// Files that failed to load, with reasons.
    #[must_use]
    pub fn errors(&self) -> &[SkillLoadError] {
        &self.errors
    }

    /// Render the L0 index: one `- name: description` line per entry.
    /// This is what goes into every prompt.
    #[must_use]
    pub fn render_l0(&self) -> String {
        let mut out = String::new();
        for entry in &self.entries {
            out.push_str(&entry.l0_line());
        }
        out
    }

    /// Character count of the L0 rendering (the budget unit).
    #[must_use]
    pub fn l0_chars(&self) -> usize {
        self.render_l0().chars().count()
    }

    /// True when the L0 rendering fits `max_chars`.
    #[must_use]
    pub fn l0_within_budget(&self, max_chars: usize) -> bool {
        self.l0_chars() <= max_chars
    }

    /// Re-rank this index by caller-supplied usage/outcome scores
    /// (Phase 2: the store's `skill_usage` table supplies these) and
    /// keep only the top entries fitting `max_chars` of L0 rendering.
    /// Unscored skills rank below scored ones (score 0.0), ties break
    /// by name. The remainder lands in `omitted_names` — never dropped
    /// silently. Until the store exists, [`SkillIndex::load_with_budget`]
    /// is the deterministic (trusted-first, name-order) equivalent.
    #[must_use]
    pub fn top_n_by_scores(&self, scores: &HashMap<String, f64>, max_chars: usize) -> Self {
        let mut ranked: Vec<SkillEntry> = self.entries.clone();
        ranked.sort_by(|a, b| {
            let sa = scores.get(&a.name).copied().unwrap_or(0.0);
            let sb = scores.get(&b.name).copied().unwrap_or(0.0);
            sb.partial_cmp(&sa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.name.cmp(&b.name))
        });
        let mut kept: Vec<SkillEntry> = Vec::new();
        let mut omitted: Vec<String> = Vec::new();
        let mut used = 0usize;
        let mut stop_at: Option<usize> = None;
        for (i, entry) in ranked.iter().enumerate() {
            let line_len = entry.l0_line().chars().count();
            if used + line_len > max_chars {
                stop_at = Some(i);
                break;
            }
            used += line_len;
            kept.push(entry.clone());
        }
        if let Some(i) = stop_at {
            omitted = ranked[i..].iter().map(|e| e.name.clone()).collect();
        }
        kept.sort_by(|a, b| a.name.cmp(&b.name));
        Self {
            dir: self.dir.clone(),
            entries: kept,
            archived: self.archived.clone(),
            omitted,
            errors: self.errors.clone(),
        }
    }

    /// L1: load the full body of skill `name` on demand.
    /// Returns the Markdown body (after the frontmatter), re-read and
    /// re-validated from disk — the file may have changed since the
    /// index was loaded.
    pub fn load_body(&self, name: &str) -> Result<String, SkillError> {
        let entry = self.get(name).ok_or_else(|| SkillError::NotFound {
            name: name.to_string(),
        })?;
        load_body_from_file(&self.dir, &entry.path)
    }

    /// L2: load a reference/support file for skill `name` on demand.
    /// `rel_path` is relative to the skill directory and must live
    /// under `references/`, `templates/`, or `scripts/`. Paths that
    /// escape the skill directory are refused.
    pub fn load_reference(&self, name: &str, rel_path: &str) -> Result<String, SkillError> {
        let entry = self.get(name).ok_or_else(|| SkillError::NotFound {
            name: name.to_string(),
        })?;
        let Some(skill_dir) = entry.path.parent() else {
            return Err(SkillError::InvalidReferencePath {
                path: rel_path.to_string(),
            });
        };
        load_reference_from_dir(skill_dir, rel_path)
    }
}

/// L1 for callers holding a directory instead of a loaded index:
/// load the index, then the named skill's body.
pub fn load_body(dir: &Path, name: &str) -> Result<String, SkillError> {
    SkillIndex::load(dir)?.load_body(name)
}

/// L2 for callers holding a directory instead of a loaded index.
pub fn load_reference(dir: &Path, name: &str, rel_path: &str) -> Result<String, SkillError> {
    SkillIndex::load(dir)?.load_reference(name, rel_path)
}

/// Read + validate a skill file and return its body.
fn load_body_from_file(library_dir: &Path, path: &Path) -> Result<String, SkillError> {
    let parsed = parse_skill_file_in(library_dir, path)?;
    Ok(parsed.body)
}

/// Resolve and read an L2 reference file under `skill_dir`.
fn load_reference_from_dir(skill_dir: &Path, rel_path: &str) -> Result<String, SkillError> {
    let rel = Path::new(rel_path);
    if rel.is_absolute() {
        return Err(SkillError::InvalidReferencePath {
            path: rel_path.to_string(),
        });
    }
    let mut components = rel.components();
    let first = components.next();
    let allowed = matches!(
        first,
        Some(std::path::Component::Normal(n))
            if n == "references" || n == "templates" || n == "scripts"
    );
    if !allowed {
        return Err(SkillError::InvalidReferencePath {
            path: rel_path.to_string(),
        });
    }
    if rel
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(SkillError::InvalidReferencePath {
            path: rel_path.to_string(),
        });
    }
    let candidate = skill_dir.join(rel);
    let canonical_skill = skill_dir.canonicalize().map_err(SkillError::from)?;
    let canonical = candidate.canonicalize().map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => SkillError::InvalidReferencePath {
            path: rel_path.to_string(),
        },
        _ => SkillError::Io(e),
    })?;
    if !canonical.starts_with(&canonical_skill) {
        return Err(SkillError::InvalidReferencePath {
            path: rel_path.to_string(),
        });
    }
    let bytes = std::fs::read(&canonical)?;
    if bytes.len() > MAX_SKILL_FILE_BYTES {
        return Err(SkillError::OversizeReference {
            path: canonical,
            bytes: bytes.len(),
        });
    }
    String::from_utf8(bytes).map_err(|_| SkillError::InvalidReferencePath {
        path: format!("{rel_path} is not valid UTF-8"),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    /// A fresh temp dir per test (no shared writable resource).
    fn temp_dir(tag: &str) -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "defter-skills-test-{tag}-{n}-{}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).expect("create temp dir");
        dir
    }

    fn write_skill(dir: &Path, category: &str, name: &str, description: &str) {
        let skill_dir = dir.join(category).join(name);
        fs::create_dir_all(&skill_dir).expect("create skill dir");
        let text = format!(
            "---\nname: {name}\ndescription: {description}\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: {category}\nsource: user\n---\n\n# {name}\n\nBody of {name}.\n"
        );
        fs::write(skill_dir.join("AGENT.md"), text).expect("write skill");
    }

    /// Path of the approved seed library, relative to this crate.
    fn seed_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../seed/skills")
    }

    #[test]
    fn seed_library_loads_all_ten_skills() {
        let index = SkillIndex::load(&seed_dir()).expect("seed library loads");
        let expected = [
            "build-and-dependency-checks",
            "code-review",
            "code-search-and-reading",
            "debugging",
            "documentation",
            "git-workflow",
            "rust-project-layout",
            "safe-file-editing",
            "shell-use",
            "test-first-change",
        ];
        assert_eq!(index.len(), 10, "seed holds exactly 10 skills");
        assert_eq!(index.names(), expected);
        assert!(index.errors().is_empty(), "no seed file fails to load");
        assert!(index.omitted_names().is_empty());
        for entry in index.entries() {
            assert!(
                entry.description.chars().count() <= 60,
                "{} description over 60 chars",
                entry.name
            );
            assert!(!entry.description.is_empty());
            assert_eq!(entry.status, SkillStatus::Trusted);
        }
    }

    #[test]
    fn seed_l0_contains_only_names_and_descriptions() {
        let index = SkillIndex::load(&seed_dir()).expect("seed library loads");
        let l0 = index.render_l0();
        assert!(l0.contains("- test-first-change: Write the failing test before the change"));
        assert!(l0.contains("- git-workflow: Keep version-control history clean and safe"));
        // No body text leaks into L0.
        assert!(!l0.contains("Procedure"));
        assert!(!l0.contains("smallest test"));
        assert!(index.l0_within_budget(DEFAULT_L0_BUDGET_CHARS));
    }

    #[test]
    fn seed_l1_body_loads_on_demand() {
        let index = SkillIndex::load(&seed_dir()).expect("seed library loads");
        let body = index.load_body("test-first-change").expect("L1 body loads");
        assert!(body.starts_with("# test-first-change"));
        assert!(body.contains("Write the smallest test"));
        // Frontmatter is not part of the L1 body.
        assert!(!body.contains("description:"));
        assert!(matches!(
            index.load_body("no-such-skill"),
            Err(SkillError::NotFound { .. })
        ));
    }

    #[test]
    fn budget_keeps_top_n_and_names_the_omitted() {
        let dir = temp_dir("budget");
        write_skill(&dir, "general", "aaa-first", "First skill");
        write_skill(&dir, "general", "bbb-second", "Second skill");
        write_skill(&dir, "general", "ccc-third", "Third skill");
        // One L0 line is ~20 chars; a 25-char budget fits exactly one.
        let index = SkillIndex::load_with_budget(&dir, 25).expect("budget load");
        assert_eq!(index.len(), 1);
        assert_eq!(index.names(), vec!["aaa-first".to_string()]);
        assert_eq!(index.omitted_names(), &["bbb-second", "ccc-third"]);
        // Nothing was truncated: the kept description is whole.
        assert!(index.render_l0().contains("- aaa-first: First skill"));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn top_n_by_scores_uses_caller_ranking() {
        let dir = temp_dir("scores");
        write_skill(&dir, "general", "aaa-first", "First skill");
        write_skill(&dir, "general", "bbb-second", "Second skill");
        write_skill(&dir, "general", "ccc-third", "Third skill");
        let index = SkillIndex::load(&dir).expect("load");
        let mut scores = HashMap::new();
        scores.insert("ccc-third".to_string(), 9.0);
        scores.insert("aaa-first".to_string(), 1.0);
        let ranked = index.top_n_by_scores(&scores, 25);
        assert_eq!(ranked.names(), vec!["ccc-third".to_string()]);
        assert_eq!(ranked.omitted_names(), &["aaa-first", "bbb-second"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn bad_file_is_recorded_not_fatal() {
        let dir = temp_dir("badfile");
        write_skill(&dir, "general", "good-skill", "A good skill");
        let bad_dir = dir.join("general").join("bad-skill");
        fs::create_dir_all(&bad_dir).expect("create bad skill dir");
        fs::write(
            bad_dir.join("AGENT.md"),
            "---\nname: bad-skill\ndescription: This description is far too long to be an L0 index line, it runs past sixty characters\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# bad-skill\n\nBody.\n",
        )
        .expect("write bad skill");
        let index = SkillIndex::load(&dir).expect("load survives a bad file");
        assert_eq!(index.names(), vec!["good-skill".to_string()]);
        assert_eq!(index.errors().len(), 1);
        assert!(
            matches!(
                index.errors()[0].error,
                SkillError::InvalidDescription { .. }
            ),
            "bad file recorded as a description error"
        );
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn l2_reference_loads_and_traversal_is_refused() {
        let dir = temp_dir("l2");
        write_skill(&dir, "general", "doc-skill", "A skill with refs");
        let refs = dir.join("general").join("doc-skill").join("references");
        fs::create_dir_all(&refs).expect("create references dir");
        fs::write(refs.join("guide.md"), "# Guide\n\nReference text.\n").expect("write ref");
        let index = SkillIndex::load(&dir).expect("load");
        let text = index
            .load_reference("doc-skill", "references/guide.md")
            .expect("L2 loads");
        assert!(text.contains("Reference text."));
        for bad in [
            "../AGENT.md",
            "references/../../AGENT.md",
            "/etc/passwd",
            "AGENT.md",
            "other/guide.md",
        ] {
            assert!(
                index.load_reference("doc-skill", bad).is_err(),
                "{bad} must be refused"
            );
        }
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn archived_skills_are_excluded_from_l0() {
        let dir = temp_dir("archived");
        write_skill(&dir, "general", "live-skill", "A live skill");
        let arch = dir.join(".archive").join("old-skill");
        fs::create_dir_all(&arch).expect("create archive dir");
        fs::write(
            arch.join("AGENT.md"),
            "---\nname: old-skill\ndescription: An old skill\nversion: 1.0.0\norigin: user\nstatus: archived\ncategory: general\nsource: user\n---\n\n# old-skill\n\nBody.\n",
        )
        .expect("write archived skill");
        let index = SkillIndex::load(&dir).expect("load");
        assert_eq!(index.names(), vec!["live-skill".to_string()]);
        assert_eq!(index.archived_names(), &["old-skill"]);
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_directory_is_an_error() {
        let missing = temp_dir("missing").join("no-such-dir");
        assert!(matches!(
            SkillIndex::load(&missing),
            Err(SkillError::SkillsDirNotFound { .. })
        ));
    }
}
