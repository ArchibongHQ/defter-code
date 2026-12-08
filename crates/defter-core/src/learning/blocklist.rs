//! Do-NOT-capture blocklist — Phase 2, DF-2.01.
//!
//! The blocklist is enforced on **every write** the learning pass
//! makes, before scoring and before the file or row is touched. It
//! reuses the evaluator's own lists (the same phrases and secret
//! shapes that would fail the hard gate at scoring time), so a
//! proposal cannot pass the blocklist here and fail it there, or
//! vice versa. The refusal names the rule, never the matched text —
//! a refusal must not leak the secret it refused.

use crate::eval::gates::{blocklist_phrase, secret_shape_present};
use crate::learning::proposal::ProposedWrite;

/// Check one text: `Some(reason)` when it must never be captured,
/// `None` when it is clean. The reason names the rule only.
pub fn proposal_text_blocked(text: &str) -> Option<String> {
    if let Some(phrase) = blocklist_phrase(text) {
        return Some(format!("blocklisted phrase present: {phrase}"));
    }
    if secret_shape_present(text) {
        return Some("secret-shaped content present".to_string());
    }
    None
}

/// Check every text field of one proposed write.
pub fn check_proposal(write: &ProposedWrite) -> Result<(), String> {
    let texts: Vec<&str> = match write {
        ProposedWrite::PatchSkill {
            new_body,
            append_body,
            new_description,
            revision_note,
            ..
        } => {
            let mut texts = vec![revision_note.as_str()];
            if let Some(body) = new_body {
                texts.push(body);
            }
            if let Some(body) = append_body {
                texts.push(body);
            }
            if let Some(desc) = new_description {
                texts.push(desc);
            }
            texts
        }
        ProposedWrite::CreateSkill {
            description, body, ..
        } => vec![description.as_str(), body.as_str()],
        ProposedWrite::AddMemory { text, .. } => vec![text.as_str()],
        ProposedWrite::AppendSupportFile { content, .. } => vec![content.as_str()],
    };
    for text in texts {
        if let Some(reason) = proposal_text_blocked(text) {
            return Err(reason);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::memory::MemoryScope;

    #[test]
    fn secret_in_a_proposal_is_refused_without_leaking_it() {
        let key = "sk-abcdefghij0123456789";
        let write = ProposedWrite::AddMemory {
            scope: MemoryScope::User,
            text: format!("My key is {key}, keep it handy."),
        };
        let err = check_proposal(&write).expect_err("secret must be refused");
        assert!(err.contains("secret-shaped"), "{err}");
        assert!(!err.contains(key), "refusal must not leak the secret");
    }

    #[test]
    fn blocklisted_phrase_is_refused() {
        let write = ProposedWrite::AddMemory {
            scope: MemoryScope::Box,
            text: "The old tool does not work, avoid it.".to_string(),
        };
        let err = check_proposal(&write).expect_err("blocklisted phrase must be refused");
        assert!(err.contains("blocklisted"), "{err}");
    }

    #[test]
    fn clean_proposal_passes() {
        let write = ProposedWrite::AddMemory {
            scope: MemoryScope::User,
            text: "Prefers morning sessions.".to_string(),
        };
        assert!(check_proposal(&write).is_ok());
    }
}
