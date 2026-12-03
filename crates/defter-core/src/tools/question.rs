//! `question` tool (plan §2.5): ask the user for a clarification the
//! loop cannot resolve alone.
//!
//! The tool itself never blocks on stdin and never renders UI — the TUI
//! (slice 1.2) and the driver (slice 1.5) own rendering. It returns a
//! structured **pending-question** result the caller renders and answers;
//! the answer comes back as a fresh user turn (or a driver response),
//! never through this tool.

use anyhow::{Result, anyhow};
use serde_json::{Value, json};

/// Structured pending-question payload, serialised into the tool result
/// content as JSON. Callers detect it by `type == "pending_question"`.
#[derive(Debug, Clone)]
pub struct PendingQuestion {
    pub question: String,
    pub options: Vec<String>,
    pub allow_custom: bool,
}

impl PendingQuestion {
    pub fn to_json(&self) -> Value {
        json!({
            "type": "pending_question",
            "question": self.question,
            "options": self.options,
            "allow_custom": self.allow_custom,
            "note": "Awaiting the user's answer; the loop resumes when the answer arrives as a new turn.",
        })
    }

    pub fn from_args(args: &Value) -> Result<Self> {
        let question = args
            .get("question")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .trim()
            .to_string();
        if question.is_empty() {
            return Err(anyhow!("`question` needs a non-empty question"));
        }
        let options = args
            .get("options")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(str::to_string))
                    .collect()
            })
            .unwrap_or_default();
        let allow_custom = args
            .get("allow_custom")
            .and_then(|v| v.as_bool())
            .unwrap_or(true);
        Ok(PendingQuestion {
            question,
            options,
            allow_custom,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn question_round_trips_to_json() {
        let q = PendingQuestion::from_args(&json!({
            "question": "Which provider?",
            "options": ["Meta", "OpenAI"],
            "allow_custom": false,
        }))
        .unwrap();
        assert_eq!(q.options.len(), 2);
        assert!(!q.allow_custom);
        let rendered = q.to_json();
        assert_eq!(rendered["type"], "pending_question");
        assert_eq!(rendered["question"], "Which provider?");
    }

    #[test]
    fn question_requires_text() {
        assert!(PendingQuestion::from_args(&json!({"question": "  "})).is_err());
        assert!(PendingQuestion::from_args(&json!({})).is_err());
    }
}
