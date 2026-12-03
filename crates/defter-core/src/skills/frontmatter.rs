//! Skill frontmatter: parsing, validation, and rendering.
//!
//! Implements the frozen skill-frontmatter contract v1.0
//! (`docs/contracts/04-skill-frontmatter.md`): YAML frontmatter
//! (`---` … `---`) at the top of `AGENT.md`, then the Markdown body.
//!
//! Caps (enforced here, in code — never in a prompt):
//! * whole file ≤ 15,360 bytes; body ≤ 15,360 characters (and bytes);
//! * `description` 1–60 characters, single line;
//! * `revision_note` ≤ 500 characters; `source` ≤ 200 characters.
//!
//! Read leniency (seed v1): the approved seed files predate the frozen
//! schema — they carry a `provenance` key instead of `source` and no
//! `category`. On **read** only, `provenance` is accepted as a legacy
//! alias, `category` defaults to `general`, and `source` is derived from
//! the provenance as `bundled:<name>` when the provenance states the text
//! was written in DefterCode's own words. The **write** API always emits
//! strictly frozen v1.0 frontmatter, so a copied/revised seed skill lands
//! in the frozen shape. Seed files are never edited in place.

use std::path::Path;

use crate::skills::error::SkillError;

/// Maximum skill file size in bytes (15 KB cap, plan §3.2).
pub const MAX_SKILL_FILE_BYTES: usize = 15_360;
/// Maximum skill body size in characters (contract §2).
pub const MAX_SKILL_BODY_CHARS: usize = 15_360;
/// Maximum `description` length in characters (L0 index line).
pub const MAX_DESCRIPTION_CHARS: usize = 60;
/// Maximum `revision_note` length in characters.
pub const MAX_REVISION_NOTE_CHARS: usize = 500;
/// Maximum `source` length in characters.
pub const MAX_SOURCE_CHARS: usize = 200;

/// Where a skill came from (frontmatter `origin`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillOrigin {
    User,
    Agent,
}

impl SkillOrigin {
    /// Parse the frozen `user` | `agent` value.
    pub fn parse(value: &str) -> Result<Self, SkillError> {
        match value {
            "user" => Ok(Self::User),
            "agent" => Ok(Self::Agent),
            other => Err(SkillError::InvalidOrigin {
                value: other.to_string(),
            }),
        }
    }

    /// The frozen wire value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::User => "user",
            Self::Agent => "agent",
        }
    }
}

/// Review state of a skill (frontmatter `status`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SkillStatus {
    Trusted,
    Proposed,
    Archived,
}

impl SkillStatus {
    /// Parse the frozen `trusted` | `proposed` | `archived` value.
    pub fn parse(value: &str) -> Result<Self, SkillError> {
        match value {
            "trusted" => Ok(Self::Trusted),
            "proposed" => Ok(Self::Proposed),
            "archived" => Ok(Self::Archived),
            other => Err(SkillError::InvalidStatus {
                value: other.to_string(),
            }),
        }
    }

    /// The frozen wire value.
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Trusted => "trusted",
            Self::Proposed => "proposed",
            Self::Archived => "archived",
        }
    }
}

/// Parsed, validated skill frontmatter (frozen v1.0 fields only).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SkillFrontmatter {
    pub name: String,
    pub description: String,
    pub version: String,
    pub origin: SkillOrigin,
    pub status: SkillStatus,
    pub category: String,
    pub source: String,
    pub revised_at: Option<String>,
    pub revision_note: Option<String>,
    pub pinned: bool,
    pub parent: Option<String>,
    pub supersedes: Option<String>,
}

/// A parsed skill file: frontmatter + Markdown body.
///
/// `legacy_provenance` holds a seed-v1 `provenance` value when one was
/// present; it is read-only metadata, never re-emitted by the writer.
#[derive(Debug, Clone)]
pub struct SkillFile {
    pub frontmatter: SkillFrontmatter,
    pub body: String,
    pub legacy_provenance: Option<String>,
}

/// The frozen field names. Anything else in frontmatter is rejected,
/// except the legacy `provenance` key (read-only, see module docs).
const KNOWN_FIELDS: &[&str] = &[
    "name",
    "description",
    "version",
    "origin",
    "status",
    "category",
    "source",
    "revised_at",
    "revision_note",
    "pinned",
    "parent",
    "supersedes",
];

/// Validate a skill name against the frozen pattern
/// `[a-z0-9][a-z0-9_-]{0,63}`.
pub fn validate_skill_name(name: &str) -> Result<(), SkillError> {
    let invalid = |reason: &str| SkillError::InvalidName {
        name: name.to_string(),
        reason: reason.to_string(),
    };
    if name.is_empty() || name.len() > 64 {
        return Err(invalid("must be 1-64 characters"));
    }
    let mut chars = name.chars();
    let first = chars.next().expect("name is non-empty");
    if !first.is_ascii_lowercase() && !first.is_ascii_digit() {
        return Err(invalid("must start with a lower-case letter or digit"));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(invalid(
            "may only contain lower-case letters, digits, `-`, and `_`",
        ));
    }
    Ok(())
}

/// Class-level name rule (plan §3.1, contract §1): a new skill must be a
/// class of task, never a session artefact. Enforced at write time only.
pub fn validate_class_level_name(name: &str) -> Result<(), SkillError> {
    validate_skill_name(name)?;
    for prefix in ["fix-", "debug-", "audit-"] {
        if name.starts_with(prefix) {
            return Err(SkillError::InvalidName {
                name: name.to_string(),
                reason: format!(
                    "names starting with `{prefix}` are session artefacts, not class-level skills"
                ),
            });
        }
    }
    if name.chars().all(|c| c.is_ascii_digit()) {
        return Err(SkillError::InvalidName {
            name: name.to_string(),
            reason: "a bare number is not a class-level skill name".to_string(),
        });
    }
    Ok(())
}

/// Validate a `MAJOR.MINOR.PATCH` version string.
pub fn validate_version(version: &str) -> Result<(), SkillError> {
    let parts: Vec<&str> = version.split('.').collect();
    let ok = parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if ok {
        Ok(())
    } else {
        Err(SkillError::InvalidVersion {
            version: version.to_string(),
        })
    }
}

/// Bump a SemVer string. `Patch` = wording fix, `Minor` = new rule or
/// section, `Major` = behaviour change (contract §3.2).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VersionBump {
    Patch,
    Minor,
    Major,
}

/// Bump `version` per `bump`. Returns the old version unchanged if it
/// does not parse (callers validate first; this is a pure helper).
#[must_use]
pub fn bump_version(version: &str, bump: VersionBump) -> String {
    let parts: Vec<u64> = version
        .split('.')
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect();
    if parts.len() != 3 {
        return version.to_string();
    }
    let (major, minor, patch) = match bump {
        VersionBump::Patch => (parts[0], parts[1], parts[2] + 1),
        VersionBump::Minor => (parts[0], parts[1] + 1, 0),
        VersionBump::Major => (parts[0] + 1, 0, 0),
    };
    format!("{major}.{minor}.{patch}")
}

/// Validate a `YYYY-MM-DD` date (shape + real month/day ranges).
pub fn validate_date(value: &str) -> Result<(), SkillError> {
    let invalid = || SkillError::InvalidDate {
        value: value.to_string(),
    };
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return Err(invalid());
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        value
            .get(range)?
            .chars()
            .try_fold(0u32, |acc, c| c.to_digit(10).map(|d| acc * 10 + d))
    };
    let (Some(year), Some(month), Some(day)) = (digits(0..4), digits(5..7), digits(8..10)) else {
        return Err(invalid());
    };
    if !(1..=12).contains(&month) || day < 1 {
        return Err(invalid());
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if leap {
                29
            } else {
                28
            }
        }
        _ => unreachable!(),
    };
    if day > max_day {
        return Err(invalid());
    }
    Ok(())
}

/// Validate a `source` value: one of `bundled:<name>`, `copied:<path>`,
/// `session:<uuid>`, `user`, `curator` (free-form suffix allowed after
/// the prefix), ≤ 200 chars.
pub fn validate_source(source: &str) -> Result<(), SkillError> {
    let invalid = || SkillError::InvalidSource {
        value: source.to_string(),
    };
    if source.is_empty() || source.chars().count() > MAX_SOURCE_CHARS {
        return Err(invalid());
    }
    let ok = source == "user"
        || source == "curator"
        || source.starts_with("user:")
        || source.starts_with("curator:")
        || source.starts_with("bundled:")
        || source.starts_with("copied:")
        || source.starts_with("session:");
    if !ok {
        return Err(invalid());
    }
    if let Some(rest) = source.strip_prefix("bundled:") {
        if rest.is_empty() {
            return Err(invalid());
        }
        validate_skill_name(rest).map_err(|_| invalid())?;
    }
    Ok(())
}

/// Parse one frontmatter value: a double-quoted string (with `\"` and
/// `\\` escapes) or a bare value.
fn parse_value(raw: &str) -> Result<String, ()> {
    let raw = raw.trim();
    if let Some(inner) = raw.strip_prefix('"') {
        let Some(inner) = inner.strip_suffix('"') else {
            return Err(());
        };
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(c) = chars.next() {
            if c == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some(other) => out.push(other),
                    None => return Err(()),
                }
            } else {
                out.push(c);
            }
        }
        Ok(out)
    } else {
        Ok(raw.to_string())
    }
}

/// Quote a frontmatter value only when it needs quoting to round-trip
/// through the parser (empty, surrounding whitespace, a newline, a
/// quote, a `: ` sequence or trailing `:`, a ` #` sequence, or a
/// leading indicator character). A bare `bundled:git-workflow` needs no
/// quotes — the rendered file should read like the contract example.
fn render_value(value: &str) -> String {
    let needs_quotes = value.is_empty()
        || value != value.trim()
        || value.contains('"')
        || value.contains('\n')
        || value.contains(": ")
        || value.ends_with(':')
        || value.contains(" #")
        || value.starts_with('#')
        || value.starts_with(|c: char| {
            matches!(
                c,
                '-' | '?'
                    | '['
                    | ']'
                    | '{'
                    | '}'
                    | ','
                    | '&'
                    | '*'
                    | '!'
                    | '|'
                    | '>'
                    | '\''
                    | '%'
                    | '@'
                    | '`'
            )
        });
    if needs_quotes {
        let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
        format!("\"{escaped}\"")
    } else {
        value.to_string()
    }
}

/// Split a skill file into its frontmatter block and body. Returns
/// `(frontmatter_text, body)`.
fn split_frontmatter(content: &str) -> Option<(&str, &str)> {
    let mut lines = content.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim_end_matches(['\r', '\n']) != "---" {
        return None;
    }
    let mut front_end = first.len();
    let mut body_start = None;
    for line in lines {
        if line.trim_end_matches(['\r', '\n']) == "---" {
            body_start = Some(front_end + line.len());
            break;
        }
        front_end += line.len();
    }
    let body_start = body_start?;
    let front = &content[first.len()..front_end];
    Some((front, &content[body_start..]))
}

/// Parse and validate a whole skill file's text.
///
/// `dir_name` is the containing directory's name: the frontmatter `name`
/// must match it (contract §1). `dir_category` is the parent category
/// directory name when the skill lives at `<category>/<name>/AGENT.md`,
/// or `None` for the flat seed layout (`<name>/AGENT.md`).
pub fn parse_skill_text(
    content: &str,
    path: &Path,
    dir_name: &str,
    dir_category: Option<&str>,
) -> Result<SkillFile, SkillError> {
    if content.len() > MAX_SKILL_FILE_BYTES {
        return Err(SkillError::OversizeFile {
            path: path.to_path_buf(),
            bytes: content.len(),
        });
    }
    let Some((front_text, body_raw)) = split_frontmatter(content) else {
        return Err(SkillError::MissingFrontmatter {
            path: path.to_path_buf(),
        });
    };
    let body = body_raw.strip_prefix('\n').unwrap_or(body_raw);
    let body = body.strip_prefix("\r\n").unwrap_or(body);
    let body = body.to_string();
    if body.trim().is_empty() {
        return Err(SkillError::EmptyBody);
    }
    let body_chars = body.chars().count();
    if body_chars > MAX_SKILL_BODY_CHARS || body.len() > MAX_SKILL_BODY_CHARS {
        return Err(SkillError::OversizeBody { chars: body_chars });
    }

    let mut fields: Vec<(String, String)> = Vec::new();
    for (line_no, line) in front_text.lines().enumerate() {
        let line = line.trim_end_matches('\r');
        if line.trim().is_empty() {
            continue;
        }
        let Some((key, raw_value)) = line.split_once(':') else {
            return Err(SkillError::UnknownField {
                field: format!("line {}: `{line}`", line_no + 1),
            });
        };
        let key = key.trim().to_string();
        if !KNOWN_FIELDS.contains(&key.as_str()) && key != "provenance" {
            return Err(SkillError::UnknownField { field: key });
        }
        let value = parse_value(raw_value).map_err(|()| SkillError::UnknownField {
            field: format!("line {}: unparseable value for `{key}`", line_no + 1),
        })?;
        fields.push((key, value));
    }

    let get = |key: &str| -> Option<String> {
        fields
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.clone())
    };
    let required = |key: &'static str| -> Result<String, SkillError> {
        get(key).ok_or(SkillError::MissingField { field: key })
    };

    let legacy_provenance = get("provenance");
    let name = required("name")?;
    validate_skill_name(&name)?;
    if name != dir_name {
        return Err(SkillError::NameMismatch {
            frontmatter: name,
            directory: dir_name.to_string(),
        });
    }
    let description = required("description")?;
    let desc_chars = description.chars().count();
    if description.is_empty()
        || desc_chars > MAX_DESCRIPTION_CHARS
        || description != description.trim()
        || description.contains('\n')
    {
        return Err(SkillError::InvalidDescription { chars: desc_chars });
    }
    let version = required("version")?;
    validate_version(&version)?;
    let origin = SkillOrigin::parse(&required("origin")?)?;
    let status = SkillStatus::parse(&required("status")?)?;

    // Category: frozen-required, default `general` (contract §1).
    // A declared category must match the directory it lives in.
    let category = match get("category") {
        Some(c) => {
            validate_skill_name(&c).map_err(|_| SkillError::InvalidName {
                name: c.clone(),
                reason: "category must match the skill-name pattern".to_string(),
            })?;
            c
        }
        None => dir_category.unwrap_or("general").to_string(),
    };
    if let Some(dir_cat) = dir_category
        && category != dir_cat
    {
        return Err(SkillError::CategoryMismatch {
            frontmatter: category,
            directory: dir_cat.to_string(),
        });
    }
    // In the flat layout (`dir_category` is `None`) the frontmatter
    // category is trusted as-is: the layout does not encode it, so a
    // copied or archived skill keeps the category it declares.

    // Source: frozen-required. Seed v1 files carry `provenance` instead;
    // derive `bundled:<name>` from an own-words provenance on read only.
    let source = match get("source") {
        Some(s) => {
            validate_source(&s)?;
            s
        }
        None => match &legacy_provenance {
            Some(prov) => {
                let lower = prov.to_lowercase();
                if lower.contains("own words") || lower.contains("bundled") {
                    format!("bundled:{name}")
                } else {
                    return Err(SkillError::MissingField { field: "source" });
                }
            }
            None => return Err(SkillError::MissingField { field: "source" }),
        },
    };

    let revised_at = match get("revised_at") {
        Some(d) => {
            validate_date(&d)?;
            Some(d)
        }
        None => None,
    };
    if source.starts_with("copied:") && revised_at.is_none() {
        return Err(SkillError::RevisedAtRequired);
    }
    let revision_note = match get("revision_note") {
        Some(n) => {
            let chars = n.chars().count();
            if chars > MAX_REVISION_NOTE_CHARS {
                return Err(SkillError::InvalidRevisionNote { chars });
            }
            Some(n)
        }
        None => None,
    };
    let pinned = match get("pinned") {
        Some(v) => match v.as_str() {
            "true" => true,
            "false" => false,
            _ => {
                return Err(SkillError::InvalidPinned { value: v });
            }
        },
        None => false,
    };
    for (field, value) in [("parent", get("parent")), ("supersedes", get("supersedes"))] {
        if let Some(v) = &value {
            validate_skill_name(v).map_err(|_| SkillError::InvalidNameRef {
                field,
                value: v.clone(),
            })?;
        }
    }

    Ok(SkillFile {
        frontmatter: SkillFrontmatter {
            name,
            description,
            version,
            origin,
            status,
            category,
            source,
            revised_at,
            revision_note,
            pinned,
            parent: get("parent"),
            supersedes: get("supersedes"),
        },
        body,
        legacy_provenance,
    })
}

/// Read and parse a skill file from disk.
pub fn parse_skill_file(
    path: &Path,
    dir_name: &str,
    dir_category: Option<&str>,
) -> Result<SkillFile, SkillError> {
    let content = std::fs::read_to_string(path)?;
    parse_skill_text(&content, path, dir_name, dir_category)
}

/// Read and parse a skill file that lives under `library_dir`,
/// deriving its directory name and category from the path:
/// `<library>/<category>/<name>/AGENT.md` (category = the middle
/// directory) or `<library>/<name>/AGENT.md` (flat layout, no
/// directory category).
pub fn parse_skill_file_in(library_dir: &Path, path: &Path) -> Result<SkillFile, SkillError> {
    let Some(skill_dir) = path.parent() else {
        return Err(SkillError::MissingFrontmatter {
            path: path.to_path_buf(),
        });
    };
    let Some(dir_name) = skill_dir.file_name().and_then(|n| n.to_str()) else {
        return Err(SkillError::MissingFrontmatter {
            path: path.to_path_buf(),
        });
    };
    let dir_category = skill_dir.parent().and_then(|parent| {
        if parent == library_dir {
            None
        } else {
            parent.file_name().and_then(|n| n.to_str())
        }
    });
    parse_skill_file(path, dir_name, dir_category)
}

/// Render a skill file (frontmatter + body) in the frozen v1.0 shape.
/// Only frozen fields are emitted; a legacy `provenance` is never
/// written back.
#[must_use]
pub fn render_skill_file(frontmatter: &SkillFrontmatter, body: &str) -> String {
    let mut out = String::from("---\n");
    out.push_str(&format!("name: {}\n", frontmatter.name));
    out.push_str(&format!(
        "description: {}\n",
        render_value(&frontmatter.description)
    ));
    out.push_str(&format!("version: {}\n", frontmatter.version));
    out.push_str(&format!("origin: {}\n", frontmatter.origin.as_str()));
    out.push_str(&format!("status: {}\n", frontmatter.status.as_str()));
    out.push_str(&format!("category: {}\n", frontmatter.category));
    out.push_str(&format!("source: {}\n", render_value(&frontmatter.source)));
    if let Some(revised_at) = &frontmatter.revised_at {
        out.push_str(&format!("revised_at: {revised_at}\n"));
    }
    if let Some(note) = &frontmatter.revision_note {
        out.push_str(&format!("revision_note: {}\n", render_value(note)));
    }
    if frontmatter.pinned {
        out.push_str("pinned: true\n");
    }
    if let Some(parent) = &frontmatter.parent {
        out.push_str(&format!("parent: {parent}\n"));
    }
    if let Some(supersedes) = &frontmatter.supersedes {
        out.push_str(&format!("supersedes: {supersedes}\n"));
    }
    out.push_str("---\n\n");
    out.push_str(body);
    if !body.ends_with('\n') {
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid_text() -> String {
        "---\nname: git-workflow\ndescription: Branch, commit, and review changes on this box.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: bundled:git-workflow\nrevised_at: 2026-12-03\nrevision_note: Initial bundled version, reviewed for this box.\n---\n\n# Git workflow\n\nDo the work.\n"
            .to_string()
    }

    fn parse(text: &str) -> Result<SkillFile, SkillError> {
        parse_skill_text(
            text,
            Path::new("git-workflow/AGENT.md"),
            "git-workflow",
            Some("general"),
        )
    }

    #[test]
    fn parses_valid_frozen_frontmatter() {
        let file = parse(&valid_text()).expect("valid skill parses");
        let fm = &file.frontmatter;
        assert_eq!(fm.name, "git-workflow");
        assert_eq!(
            fm.description,
            "Branch, commit, and review changes on this box."
        );
        assert_eq!(fm.version, "1.0.0");
        assert_eq!(fm.origin, SkillOrigin::User);
        assert_eq!(fm.status, SkillStatus::Trusted);
        assert_eq!(fm.category, "general");
        assert_eq!(fm.source, "bundled:git-workflow");
        assert_eq!(fm.revised_at.as_deref(), Some("2026-12-03"));
        assert!(file.body.starts_with("# Git workflow"));
    }

    #[test]
    fn description_over_60_chars_is_rejected() {
        let long = "x".repeat(61);
        let text = valid_text().replace("Branch, commit, and review changes on this box.", &long);
        let err = parse(&text).expect_err("61-char description must fail");
        assert!(matches!(err, SkillError::InvalidDescription { chars: 61 }));
    }

    #[test]
    fn description_of_exactly_60_chars_is_accepted() {
        let exact = "x".repeat(60);
        let text = valid_text().replace("Branch, commit, and review changes on this box.", &exact);
        assert!(parse(&text).is_ok());
    }

    #[test]
    fn bad_status_is_rejected() {
        let text = valid_text().replace("status: trusted", "status: draft");
        assert!(matches!(
            parse(&text).expect_err("bad status must fail"),
            SkillError::InvalidStatus { .. }
        ));
    }

    #[test]
    fn bad_origin_is_rejected() {
        let text = valid_text().replace("origin: user", "origin: model");
        assert!(matches!(
            parse(&text).expect_err("bad origin must fail"),
            SkillError::InvalidOrigin { .. }
        ));
    }

    #[test]
    fn missing_required_field_is_rejected() {
        let text = valid_text().replace("version: 1.0.0\n", "");
        assert!(matches!(
            parse(&text).expect_err("missing version must fail"),
            SkillError::MissingField { field: "version" }
        ));
    }

    #[test]
    fn unknown_field_is_rejected() {
        let text = valid_text().replace(
            "revision_note: Initial bundled version, reviewed for this box.\n",
            "revision_note: Initial bundled version, reviewed for this box.\ntypo_field: oops\n",
        );
        assert!(matches!(
            parse(&text).expect_err("unknown field must fail"),
            SkillError::UnknownField { .. }
        ));
    }

    #[test]
    fn missing_frontmatter_is_rejected() {
        let err = parse("# No frontmatter\n").expect_err("no frontmatter must fail");
        assert!(matches!(err, SkillError::MissingFrontmatter { .. }));
    }

    #[test]
    fn oversize_file_is_rejected() {
        let big_body = "x".repeat(MAX_SKILL_FILE_BYTES);
        let text = format!(
            "---\nname: git-workflow\ndescription: Short\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n{big_body}\n"
        );
        assert!(matches!(
            parse(&text).expect_err("oversize file must fail"),
            SkillError::OversizeFile { .. }
        ));
    }

    #[test]
    fn bad_version_is_rejected() {
        let text = valid_text().replace("version: 1.0.0", "version: 1.0");
        assert!(matches!(
            parse(&text).expect_err("bad version must fail"),
            SkillError::InvalidVersion { .. }
        ));
    }

    #[test]
    fn copied_source_requires_revised_at() {
        let text = valid_text()
            .replace(
                "source: bundled:git-workflow",
                "source: copied:seed/skills/git-workflow",
            )
            .replace("revised_at: 2026-12-03\n", "");
        assert!(matches!(
            parse(&text).expect_err("copied without revised_at must fail"),
            SkillError::RevisedAtRequired
        ));
    }

    #[test]
    fn invalid_date_is_rejected() {
        assert!(validate_date("2026-02-30").is_err());
        assert!(validate_date("2026-13-01").is_err());
        assert!(validate_date("2026-12-3").is_err());
        assert!(validate_date("2024-02-29").is_ok());
        assert!(validate_date("2026-12-03").is_ok());
    }

    #[test]
    fn version_bumps_follow_the_contract() {
        assert_eq!(bump_version("1.0.0", VersionBump::Patch), "1.0.1");
        assert_eq!(bump_version("1.0.9", VersionBump::Minor), "1.1.0");
        assert_eq!(bump_version("1.2.3", VersionBump::Major), "2.0.0");
    }

    #[test]
    fn class_level_names_reject_session_artefacts() {
        for bad in [
            "fix-login-bug",
            "debug-flaky-test",
            "audit-z-today",
            "12345",
        ] {
            assert!(
                validate_class_level_name(bad).is_err(),
                "{bad} must be rejected"
            );
        }
        assert!(validate_class_level_name("git-workflow").is_ok());
        assert!(validate_class_level_name("rust-project-layout").is_ok());
    }

    #[test]
    fn render_then_parse_round_trips() {
        let file = parse(&valid_text()).expect("valid skill parses");
        let rendered = render_skill_file(&file.frontmatter, &file.body);
        let reparsed = parse(&rendered).expect("rendered skill re-parses");
        assert_eq!(reparsed.frontmatter, file.frontmatter);
        assert_eq!(reparsed.body, file.body);
        // No legacy provenance is ever written back.
        assert!(!rendered.contains("provenance"));
    }

    #[test]
    fn values_needing_quotes_round_trip() {
        // A description containing ": " is quoted on render and must
        // parse back to the same value.
        let text = valid_text().replace(
            "Branch, commit, and review changes on this box.",
            "Branch: commit, and review changes on this box.",
        );
        let file = parse(&text).expect("colon description parses");
        let rendered = render_skill_file(&file.frontmatter, &file.body);
        assert!(
            rendered.contains("description: \"Branch: commit, and review changes on this box.\"")
        );
        let reparsed = parse(&rendered).expect("quoted value re-parses");
        assert_eq!(
            reparsed.frontmatter.description,
            "Branch: commit, and review changes on this box."
        );
        // Plain values stay unquoted, like the contract example.
        let plain = render_skill_file(&parse(&valid_text()).unwrap().frontmatter, "# x\n");
        assert!(plain.contains("source: bundled:git-workflow\n"));
    }

    #[test]
    fn seed_style_provenance_is_accepted_on_read() {
        // Seed v1 shape: `provenance` instead of `source`, no `category`.
        let text = "---\nname: test-first-change\ndescription: Write the failing test before the change\nversion: 1.0.0\norigin: user\nstatus: trusted\nprovenance: \"Written in own words by the Phase 0 seed agent (3 Dec 2026) from the plan descriptions; no external text copied.\"\n---\n\n# test-first-change\n\nDo the work.\n";
        let file = parse_skill_text(
            text,
            Path::new("test-first-change/AGENT.md"),
            "test-first-change",
            None,
        )
        .expect("seed-style file parses on read");
        assert_eq!(file.frontmatter.category, "general");
        assert_eq!(file.frontmatter.source, "bundled:test-first-change");
        assert!(file.legacy_provenance.is_some());
        // And the writer emits the frozen shape, not the legacy one.
        let rendered = render_skill_file(&file.frontmatter, &file.body);
        assert!(rendered.contains("source: bundled:test-first-change"));
        assert!(!rendered.contains("provenance"));
    }
}
