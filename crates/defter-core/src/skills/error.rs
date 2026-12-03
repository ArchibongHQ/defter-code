//! Error type for the skills module.
//!
//! Every failure in skill loading, validation, and the write API is a
//! [`SkillError`]. Errors carry the skill name or file path they came from
//! so a caller (and the driver protocol's `SKILL_NOT_FOUND` mapping) can
//! report them precisely. Nothing here is truncated or swallowed: a bad
//! skill file is reported, never silently dropped (see [`crate::skills::SkillIndex`]).

use std::fmt;
use std::io;
use std::path::PathBuf;

/// Errors from skill parsing, loading, licence checks, and the write API.
#[derive(Debug)]
pub enum SkillError {
    /// An underlying I/O failure (read, write, rename, directory scan).
    Io(io::Error),
    /// No skill with this name exists in the loaded library.
    NotFound { name: String },
    /// The skills directory itself does not exist.
    SkillsDirNotFound { path: PathBuf },
    /// Neither a user library nor the bundled library could be found.
    NoLibrary,
    /// The whole skill file exceeds the 15,360-byte file cap.
    OversizeFile { path: PathBuf, bytes: usize },
    /// The skill body exceeds the 15,360-character body cap.
    OversizeBody { chars: usize },
    /// No `---` frontmatter block at the top of the file.
    MissingFrontmatter { path: PathBuf },
    /// A required frontmatter field is absent.
    MissingField { field: &'static str },
    /// A frontmatter field is not in the frozen schema (contract §1).
    /// The legacy `provenance` key is the one exception: it is accepted
    /// on read (seed v1 uses it) and never written.
    UnknownField { field: String },
    /// The skill body is empty or whitespace-only.
    EmptyBody,
    /// The `name` fails the frozen pattern or the class-level rule.
    InvalidName { name: String, reason: String },
    /// The frontmatter `name` does not match the directory name.
    NameMismatch {
        frontmatter: String,
        directory: String,
    },
    /// The frontmatter `category` does not match the directory category.
    CategoryMismatch {
        frontmatter: String,
        directory: String,
    },
    /// The `description` is empty, over 60 chars, or has surrounding whitespace.
    InvalidDescription { chars: usize },
    /// The `version` is not `MAJOR.MINOR.PATCH`.
    InvalidVersion { version: String },
    /// The `origin` is not `user` or `agent`.
    InvalidOrigin { value: String },
    /// The `status` is not `trusted`, `proposed`, or `archived`.
    InvalidStatus { value: String },
    /// The `source` is empty, over 200 chars, or has an unknown prefix.
    InvalidSource { value: String },
    /// `revised_at` is not a valid `YYYY-MM-DD` date.
    InvalidDate { value: String },
    /// `revised_at` is required when `source` starts with `copied:`.
    RevisedAtRequired,
    /// The `revision_note` exceeds 500 chars.
    InvalidRevisionNote { chars: usize },
    /// An agent (background) patch without a `revision_note`.
    RevisionNoteRequired,
    /// `pinned` is not `true` or `false`.
    InvalidPinned { value: String },
    /// `parent` / `supersedes` fails the skill-name pattern.
    InvalidNameRef { field: &'static str, value: String },
    /// A skill with this name already exists; patch it instead
    /// (patch-first ladder, plan §3.1).
    AlreadyExists { name: String },
    /// A reference/support path escapes the skill directory or is
    /// outside `references/` / `templates/` / `scripts/`.
    InvalidReferencePath { path: String },
    /// A reference/support file exceeds the 15,360-byte cap.
    OversizeReference { path: PathBuf, bytes: usize },
    /// The licence gate refused a copy (plan §2.7, contract §3.5).
    LicenceRefused { path: PathBuf, reason: String },
    /// A delete was refused (pinned skill, or a background delete of a
    /// bundled skill — contract §3.6).
    DeleteRefused { name: String, reason: String },
    /// A status transition the write API may not perform (e.g.
    /// `proposed` → `trusted` without human approval or the frozen
    /// evaluator gate — contract §3.3).
    StatusTransitionRefused {
        from: String,
        to: String,
        reason: String,
    },
    /// A patch was attempted on a pinned skill from the background.
    PinnedPatchRefused { name: String },
    /// `parent` names a skill that does not exist in the library.
    ParentNotFound { name: String },
}

impl Clone for SkillError {
    // Manual impl: `io::Error` is not `Clone`, so an I/O error clones
    // as a new error with the same kind and message.
    fn clone(&self) -> Self {
        match self {
            Self::Io(e) => Self::Io(io::Error::new(e.kind(), e.to_string())),
            Self::NotFound { name } => Self::NotFound { name: name.clone() },
            Self::SkillsDirNotFound { path } => Self::SkillsDirNotFound { path: path.clone() },
            Self::NoLibrary => Self::NoLibrary,
            Self::OversizeFile { path, bytes } => Self::OversizeFile {
                path: path.clone(),
                bytes: *bytes,
            },
            Self::OversizeBody { chars } => Self::OversizeBody { chars: *chars },
            Self::MissingFrontmatter { path } => Self::MissingFrontmatter { path: path.clone() },
            Self::MissingField { field } => Self::MissingField { field },
            Self::UnknownField { field } => Self::UnknownField {
                field: field.clone(),
            },
            Self::EmptyBody => Self::EmptyBody,
            Self::InvalidName { name, reason } => Self::InvalidName {
                name: name.clone(),
                reason: reason.clone(),
            },
            Self::NameMismatch {
                frontmatter,
                directory,
            } => Self::NameMismatch {
                frontmatter: frontmatter.clone(),
                directory: directory.clone(),
            },
            Self::CategoryMismatch {
                frontmatter,
                directory,
            } => Self::CategoryMismatch {
                frontmatter: frontmatter.clone(),
                directory: directory.clone(),
            },
            Self::InvalidDescription { chars } => Self::InvalidDescription { chars: *chars },
            Self::InvalidVersion { version } => Self::InvalidVersion {
                version: version.clone(),
            },
            Self::InvalidOrigin { value } => Self::InvalidOrigin {
                value: value.clone(),
            },
            Self::InvalidStatus { value } => Self::InvalidStatus {
                value: value.clone(),
            },
            Self::InvalidSource { value } => Self::InvalidSource {
                value: value.clone(),
            },
            Self::InvalidDate { value } => Self::InvalidDate {
                value: value.clone(),
            },
            Self::RevisedAtRequired => Self::RevisedAtRequired,
            Self::InvalidRevisionNote { chars } => Self::InvalidRevisionNote { chars: *chars },
            Self::RevisionNoteRequired => Self::RevisionNoteRequired,
            Self::InvalidPinned { value } => Self::InvalidPinned {
                value: value.clone(),
            },
            Self::InvalidNameRef { field, value } => Self::InvalidNameRef {
                field,
                value: value.clone(),
            },
            Self::AlreadyExists { name } => Self::AlreadyExists { name: name.clone() },
            Self::InvalidReferencePath { path } => {
                Self::InvalidReferencePath { path: path.clone() }
            }
            Self::OversizeReference { path, bytes } => Self::OversizeReference {
                path: path.clone(),
                bytes: *bytes,
            },
            Self::LicenceRefused { path, reason } => Self::LicenceRefused {
                path: path.clone(),
                reason: reason.clone(),
            },
            Self::DeleteRefused { name, reason } => Self::DeleteRefused {
                name: name.clone(),
                reason: reason.clone(),
            },
            Self::StatusTransitionRefused { from, to, reason } => Self::StatusTransitionRefused {
                from: from.clone(),
                to: to.clone(),
                reason: reason.clone(),
            },
            Self::PinnedPatchRefused { name } => Self::PinnedPatchRefused { name: name.clone() },
            Self::ParentNotFound { name } => Self::ParentNotFound { name: name.clone() },
        }
    }
}

impl fmt::Display for SkillError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::NotFound { name } => write!(f, "skill not found: {name}"),
            Self::SkillsDirNotFound { path } => {
                write!(f, "skills directory not found: {}", path.display())
            }
            Self::NoLibrary => write!(
                f,
                "no skill library found (neither a user library nor the bundled library exists)"
            ),
            Self::OversizeFile { path, bytes } => write!(
                f,
                "skill file {} is {bytes} bytes, over the 15,360-byte cap",
                path.display()
            ),
            Self::OversizeBody { chars } => write!(
                f,
                "skill body is {chars} characters, over the 15,360-character cap"
            ),
            Self::MissingFrontmatter { path } => write!(
                f,
                "skill file {} has no YAML frontmatter block",
                path.display()
            ),
            Self::MissingField { field } => {
                write!(f, "skill frontmatter is missing required field `{field}`")
            }
            Self::UnknownField { field } => write!(
                f,
                "skill frontmatter has unknown field `{field}` (frozen schema §1)"
            ),
            Self::EmptyBody => write!(f, "skill body is empty"),
            Self::InvalidName { name, reason } => {
                write!(f, "invalid skill name `{name}`: {reason}")
            }
            Self::NameMismatch {
                frontmatter,
                directory,
            } => write!(
                f,
                "skill name `{frontmatter}` does not match its directory `{directory}`"
            ),
            Self::CategoryMismatch {
                frontmatter,
                directory,
            } => write!(
                f,
                "skill category `{frontmatter}` does not match its directory `{directory}`"
            ),
            Self::InvalidDescription { chars } => write!(
                f,
                "skill description is {chars} characters (must be 1-60, single line)"
            ),
            Self::InvalidVersion { version } => {
                write!(f, "skill version `{version}` is not MAJOR.MINOR.PATCH")
            }
            Self::InvalidOrigin { value } => {
                write!(f, "skill origin `{value}` is not `user` or `agent`")
            }
            Self::InvalidStatus { value } => write!(
                f,
                "skill status `{value}` is not `trusted`, `proposed`, or `archived`"
            ),
            Self::InvalidSource { value } => {
                write!(f, "skill source `{value}` has an unknown prefix or length")
            }
            Self::InvalidDate { value } => {
                write!(
                    f,
                    "skill revised_at `{value}` is not a valid YYYY-MM-DD date"
                )
            }
            Self::RevisedAtRequired => write!(
                f,
                "skill source starts with `copied:` so `revised_at` is required"
            ),
            Self::InvalidRevisionNote { chars } => {
                write!(f, "skill revision_note is {chars} characters (max 500)")
            }
            Self::RevisionNoteRequired => write!(
                f,
                "an agent patch must carry a revision_note (what changed and why)"
            ),
            Self::InvalidPinned { value } => {
                write!(f, "skill pinned `{value}` is not `true` or `false`")
            }
            Self::InvalidNameRef { field, value } => {
                write!(
                    f,
                    "skill `{field}` value `{value}` is not a valid skill name"
                )
            }
            Self::AlreadyExists { name } => write!(
                f,
                "skill `{name}` already exists — patch it with patch_skill instead of creating a new one"
            ),
            Self::InvalidReferencePath { path } => write!(
                f,
                "reference path `{path}` is outside references/, templates/, or scripts/ (or escapes the skill directory)"
            ),
            Self::OversizeReference { path, bytes } => write!(
                f,
                "reference file {} is {bytes} bytes, over the 15,360-byte cap",
                path.display()
            ),
            Self::LicenceRefused { path, reason } => write!(
                f,
                "licence gate refused copying {}: {reason}",
                path.display()
            ),
            Self::DeleteRefused { name, reason } => {
                write!(f, "delete of skill `{name}` refused: {reason}")
            }
            Self::StatusTransitionRefused { from, to, reason } => {
                write!(f, "status transition `{from}` -> `{to}` refused: {reason}")
            }
            Self::PinnedPatchRefused { name } => write!(
                f,
                "skill `{name}` is pinned: autonomous patching is refused"
            ),
            Self::ParentNotFound { name } => {
                write!(f, "parent skill `{name}` does not exist in the library")
            }
        }
    }
}

impl std::error::Error for SkillError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(e) => Some(e),
            _ => None,
        }
    }
}

impl From<io::Error> for SkillError {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
