//! Proposed writes — Phase 2, DF-2.01.
//!
//! The fork proposes; code disposes. The fork's final answer must be
//! one JSON object of the frozen shape:
//!
//! ```json
//! {"writes": [
//!   {"kind": "patch_skill", "name": "test-first-change",
//!    "append_body": "\n## Pitfalls\n\n...", "revision_note": "adds the missing rule"},
//!   {"kind": "create_skill", "name": "review-checklist",
//!    "category": "general", "description": "Checklist before review",
//!    "body": "..."},
//!   {"kind": "add_memory", "scope": "user", "text": "..."},
//!   {"kind": "append_support_file", "skill": "test-first-change",
//!    "file": "references/checklist.md", "content": "..."}
//! ]}
//! ```
//!
//! Strictness rules (decided at build time):
//! * One optional ```json fenced block is stripped; anything else
//!   must parse as the object above. Prose around the JSON, an
//!   unknown `kind`, or an unknown field rejects the whole output —
//!   the pass is abandoned and the rejection is recorded. A fork
//!   that cannot emit the shape is a broken fork, not a partial pass.
//! * `patch_skill` takes either `new_body` (full replacement) or
//!   `append_body`, never both; `revision_note` is required (one
//!   line, ≤ 500 chars — the skill frontmatter cap).
//! * Caps are checked here as well as at the write: skill bodies
//!   ≤ 15,360 chars, memory text ≤ 500 chars, support-file content
//!   ≤ 15,360 chars. A proposal that breaches a cap is refused at
//!   parse time, before scoring.
//! * Support-file paths must stay under `references/`, `templates/`,
//!   or `scripts/` inside the skill directory (the same rule the
//!   skill index enforces on reads); `..` is refused.

use serde::Deserialize;
use thiserror::Error;

use crate::memory::MEMORY_ENTRY_MAX_CHARS;
use crate::memory::MemoryScope;
use crate::skills::frontmatter::MAX_SKILL_BODY_CHARS;

/// A write the fork proposed. The pass validates, scores, and
/// applies (or refuses) each one in the ladder order (see
/// `write_path.rs`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposedWrite {
    /// Patch an existing skill (full body or append + optional
    /// description change).
    PatchSkill {
        name: String,
        new_body: Option<String>,
        append_body: Option<String>,
        new_description: Option<String>,
        revision_note: String,
    },
    /// Create a new class-level skill.
    CreateSkill {
        name: String,
        category: String,
        description: String,
        body: String,
    },
    /// Add one memory entry.
    AddMemory { scope: MemoryScope, text: String },
    /// Append to a support file under a skill directory.
    AppendSupportFile {
        skill: String,
        file: String,
        content: String,
    },
}

impl ProposedWrite {
    /// Short label for the ledger (never includes proposal text).
    pub fn label(&self) -> String {
        match self {
            ProposedWrite::PatchSkill { name, .. } => format!("patch_skill:{name}"),
            ProposedWrite::CreateSkill { name, .. } => format!("create_skill:{name}"),
            ProposedWrite::AddMemory { scope, .. } => format!("add_memory:{}", scope.as_str()),
            ProposedWrite::AppendSupportFile { skill, file, .. } => {
                format!("append_support_file:{skill}:{file}")
            }
        }
    }
}

/// Why a proposal could not be parsed or failed its own checks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProposalError {
    /// The fork's answer is not the frozen JSON shape.
    #[error("malformed proposal output: {0}")]
    Malformed(String),
    /// A proposal breaches a cap or a shape rule.
    #[error("invalid proposal: {0}")]
    Invalid(String),
}

#[derive(Debug, Deserialize)]
struct ProposalDoc {
    writes: Vec<ProposalJson>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum ProposalJson {
    PatchSkill {
        name: String,
        #[serde(default)]
        new_body: Option<String>,
        #[serde(default)]
        append_body: Option<String>,
        #[serde(default)]
        new_description: Option<String>,
        revision_note: String,
    },
    CreateSkill {
        name: String,
        #[serde(default = "default_category")]
        category: String,
        description: String,
        body: String,
    },
    AddMemory {
        scope: String,
        text: String,
    },
    AppendSupportFile {
        skill: String,
        file: String,
        content: String,
    },
}

fn default_category() -> String {
    "general".to_string()
}

/// Parse the fork's final answer into proposed writes.
///
/// Strips one optional ```json fence, then requires the frozen
/// `{"writes": [...]}` shape. Any failure is [`ProposalError`]
/// (the pass is abandoned, not partially applied).
pub fn parse_proposals(text: &str) -> Result<Vec<ProposedWrite>, ProposalError> {
    let json = strip_fence(text.trim());
    let doc: ProposalDoc = serde_json::from_str(json)
        .map_err(|e| ProposalError::Malformed(format!("not the frozen proposal shape: {e}")))?;
    let mut out = Vec::with_capacity(doc.writes.len());
    for write in doc.writes {
        out.push(validate(write)?);
    }
    Ok(out)
}

/// Strip one ```json (or ```) fenced block; otherwise return the
/// text unchanged.
fn strip_fence(text: &str) -> &str {
    let stripped = text.strip_prefix("```json").unwrap_or(text);
    let stripped = stripped.strip_prefix("```").unwrap_or(stripped);
    let stripped = stripped.trim_start();
    stripped.strip_suffix("```").unwrap_or(stripped).trim()
}

fn validate(write: ProposalJson) -> Result<ProposedWrite, ProposalError> {
    let invalid = |msg: &str| ProposalError::Invalid(msg.to_string());
    match write {
        ProposalJson::PatchSkill {
            name,
            new_body,
            append_body,
            new_description,
            revision_note,
        } => {
            if name.trim().is_empty() {
                return Err(invalid("patch_skill needs a non-empty name"));
            }
            if new_body.is_some() && append_body.is_some() {
                return Err(invalid(
                    "patch_skill takes new_body or append_body, never both",
                ));
            }
            if new_body.is_none() && append_body.is_none() && new_description.is_none() {
                return Err(invalid("patch_skill changes nothing"));
            }
            if let Some(body) = &new_body
                && body.chars().count() > MAX_SKILL_BODY_CHARS
            {
                return Err(invalid("patch_skill new_body exceeds the skill body cap"));
            }
            if let Some(body) = &append_body
                && body.chars().count() > MAX_SKILL_BODY_CHARS
            {
                return Err(invalid(
                    "patch_skill append_body exceeds the skill body cap",
                ));
            }
            let note_chars = revision_note.chars().count();
            if revision_note.trim().is_empty() || note_chars > 500 {
                return Err(invalid(
                    "patch_skill needs a one-line revision_note (≤ 500 chars)",
                ));
            }
            Ok(ProposedWrite::PatchSkill {
                name,
                new_body,
                append_body,
                new_description,
                revision_note,
            })
        }
        ProposalJson::CreateSkill {
            name,
            category,
            description,
            body,
        } => {
            if name.trim().is_empty() || description.trim().is_empty() {
                return Err(invalid("create_skill needs a name and a description"));
            }
            if body.chars().count() > MAX_SKILL_BODY_CHARS {
                return Err(invalid("create_skill body exceeds the skill body cap"));
            }
            if body.trim().is_empty() {
                return Err(invalid("create_skill needs a non-empty body"));
            }
            Ok(ProposedWrite::CreateSkill {
                name,
                category,
                description,
                body,
            })
        }
        ProposalJson::AddMemory { scope, text } => {
            let scope = match scope.as_str() {
                "user" => MemoryScope::User,
                "box" => MemoryScope::Box,
                other => {
                    return Err(invalid(&format!(
                        "add_memory scope must be `user` or `box`, got `{other}`"
                    )));
                }
            };
            if text.chars().count() > MEMORY_ENTRY_MAX_CHARS {
                return Err(invalid("add_memory text exceeds the 500-char entry cap"));
            }
            if text.trim().is_empty() {
                return Err(invalid("add_memory needs non-empty text"));
            }
            Ok(ProposedWrite::AddMemory { scope, text })
        }
        ProposalJson::AppendSupportFile {
            skill,
            file,
            content,
        } => {
            if skill.trim().is_empty() || file.trim().is_empty() {
                return Err(invalid("append_support_file needs a skill and a file"));
            }
            if !is_support_path(&file) {
                return Err(invalid(
                    "append_support_file path must stay under references/, templates/, or scripts/",
                ));
            }
            if content.chars().count() > MAX_SKILL_BODY_CHARS {
                return Err(invalid("append_support_file content exceeds the 15 KB cap"));
            }
            Ok(ProposedWrite::AppendSupportFile {
                skill,
                file,
                content,
            })
        }
    }
}

/// Support files live under `references/`, `templates/`, or
/// `scripts/` inside the skill directory. Paths escaping the skill
/// directory (`..`, absolute) are refused.
pub fn is_support_path(path: &str) -> bool {
    if path.starts_with('/') || path.contains("..") {
        return false;
    }
    ["references/", "templates/", "scripts/"]
        .iter()
        .any(|prefix| path.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_the_frozen_shape() {
        let text = r#"{"writes": [
            {"kind": "patch_skill", "name": "test-first-change",
             "append_body": "\n## Pitfalls\n\nDo not skip the red step.\n",
             "revision_note": "adds the missing rule"},
            {"kind": "add_memory", "scope": "user", "text": "Prefers morning sessions."}
        ]}"#;
        let writes = parse_proposals(text).unwrap();
        assert_eq!(writes.len(), 2);
        assert!(matches!(
            writes[0],
            ProposedWrite::PatchSkill { ref name, .. } if name == "test-first-change"
        ));
        assert!(matches!(
            writes[1],
            ProposedWrite::AddMemory {
                scope: MemoryScope::User,
                ..
            }
        ));
    }

    #[test]
    fn fenced_json_is_accepted() {
        let text = "```json\n{\"writes\": []}\n```";
        assert_eq!(parse_proposals(text).unwrap(), Vec::new());
    }

    #[test]
    fn empty_writes_list_is_a_valid_no_learning_answer() {
        assert_eq!(parse_proposals("{\"writes\": []}").unwrap(), Vec::new());
    }

    #[test]
    fn prose_around_json_is_malformed() {
        let text = "Here is what I learned: {\"writes\": []}";
        assert!(matches!(
            parse_proposals(text),
            Err(ProposalError::Malformed(_))
        ));
    }

    #[test]
    fn unknown_kind_is_malformed() {
        let text = r#"{"writes": [{"kind": "delete_skill", "name": "x"}]}"#;
        assert!(matches!(
            parse_proposals(text),
            Err(ProposalError::Malformed(_))
        ));
    }

    #[test]
    fn patch_with_both_bodies_is_invalid() {
        let text = r#"{"writes": [{"kind": "patch_skill", "name": "x",
            "new_body": "a", "append_body": "b", "revision_note": "n"}]}"#;
        assert!(matches!(
            parse_proposals(text),
            Err(ProposalError::Invalid(_))
        ));
    }

    #[test]
    fn oversize_memory_text_is_invalid() {
        let text = format!(
            "{{\"writes\": [{{\"kind\": \"add_memory\", \"scope\": \"user\", \"text\": \"{}\"}}]}}",
            "x".repeat(501)
        );
        assert!(matches!(
            parse_proposals(&text),
            Err(ProposalError::Invalid(_))
        ));
    }

    #[test]
    fn support_path_must_stay_inside_the_skill() {
        assert!(is_support_path("references/checklist.md"));
        assert!(is_support_path("templates/plan.md"));
        assert!(!is_support_path("../AGENT.md"));
        assert!(!is_support_path("/etc/passwd"));
        assert!(!is_support_path("AGENT.md"));
    }
}
