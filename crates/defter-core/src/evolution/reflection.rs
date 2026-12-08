//! Trace-reading proposer — Phase 2, DF-2.04.
//!
//! One reflection call per iteration: the model reads a skill, the
//! score it currently earns, and up to three failing traces (train
//! examples that failed, with their check output), and proposes a
//! revised instruction for **one** section. The target section
//! cycles round-robin over the four required sections; the model
//! may not revise a different section, and may not revise two.
//!
//! The model proposes; code disposes. The reply must be the frozen
//! JSON shape `{"section": "<slot>", "revised_text": "..."}` —
//! anything else abandons the iteration. A proposal for section
//! `"none"` means the model found nothing to change. The variant is
//! built by replacing that one section in the skill body (or
//! appending it when the skill lacks the section); the evaluator
//! — never the model — decides whether the variant is kept.

use serde::Deserialize;

use crate::eval::gates::{SECTION_GROUPS, blocklist_phrase, secret_shape_present};
use crate::skills::frontmatter::MAX_SKILL_BODY_CHARS;

/// The reflection system prompt (own wording). It states the one-
/// section rule, the frozen reply shape, and the do-NOT-capture
/// rules. The model is never asked to score anything — scoring is
/// the frozen evaluator's job.
pub const REFLECTION_SYSTEM_PROMPT: &str = "You read a skill and a few traces of where it failed, and propose one small revision to one section of that skill. \
Reply with ONLY a JSON object of this shape: {\"section\": \"<when-to-use | procedure | pitfalls | verification | none>\", \"revised_text\": \"<the full replacement text for that section, without the ## heading>\"}. \
Revise exactly the section named in the request, and no other. Keep the wording short, concrete, and durable: no secrets, no paths specific to one session, no transient errors, no blocklisted phrases. \
When nothing needs changing, reply {\"section\": \"none\", \"revised_text\": \"\"}.";

/// The four section slots, in round-robin order.
pub const SECTION_SLOTS: [&str; 4] = ["when-to-use", "procedure", "pitfalls", "verification"];

/// Canonical `## ` heading written when a revised section is
/// appended because the skill lacks it.
pub fn canonical_heading(slot: &str) -> &'static str {
    match slot {
        "when-to-use" => "When to Use",
        "procedure" => "Procedure",
        "pitfalls" => "Pitfalls",
        "verification" => "Verification",
        _ => "Notes",
    }
}

/// The target section slot for iteration `i` (0-based), cycling
/// round-robin over the four slots.
pub fn slot_for_iteration(i: u32) -> &'static str {
    SECTION_SLOTS[(i as usize) % SECTION_SLOTS.len()]
}

/// One failing trace handed to the reflection call: a train example
/// the current candidate failed (or could not run), with the check
/// output that says why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectionTrace {
    /// Eval example id.
    pub example_id: String,
    /// The task, as given to the agent.
    pub task: String,
    /// The example's deterministic check (prose).
    pub deterministic_check: String,
    /// What happened: `pass`, `fail: <reason/output>`, or `not run
    /// (prose-only check)`.
    pub outcome: String,
}

/// Build the reflection request's user message: the skill text, the
/// score it currently earns, the failing traces, and the one section
/// to revise this iteration.
pub fn build_reflection_prompt(
    skill: &str,
    skill_text: &str,
    static_summary: &str,
    traces: &[ReflectionTrace],
    target_slot: &str,
) -> String {
    let mut out = format!(
        "Skill: {skill}\n\nCurrent score: {static_summary}\n\nFailing traces (at most 3):\n"
    );
    if traces.is_empty() {
        out.push_str("(none — the skill passes its sampled train examples; revise for clarity and precision)\n");
    }
    for trace in traces {
        out.push_str(&format!(
            "- {}: task: {} — check: {} — outcome: {}\n",
            trace.example_id, trace.task, trace.deterministic_check, trace.outcome
        ));
    }
    out.push_str(&format!(
        "\nRevise the `{target_slot}` section only. Reply with the frozen JSON shape and nothing else."
    ));
    out.push_str(&format!("\n\n--- skill text ---\n{skill_text}"));
    out
}

/// A parsed reflection proposal: one section, one replacement text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReflectionProposal {
    /// Section slot (`when-to-use` | `procedure` | `pitfalls` |
    /// `verification` | `none`).
    pub section: String,
    /// Full replacement text for the section (without the `## `
    /// heading); empty when `section` is `none`.
    pub revised_text: String,
}

/// Why a reflection reply could not be used. The iteration is
/// abandoned, never partially applied.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReflectionError {
    /// Not the frozen JSON shape.
    Malformed(String),
    /// The shape parsed but breaks a rule (unknown section, a
    /// blocklisted phrase, a secret-shaped revision, an empty
    /// revision for a real section).
    Invalid(String),
}

impl std::fmt::Display for ReflectionError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ReflectionError::Malformed(msg) | ReflectionError::Invalid(msg) => {
                write!(f, "{msg}")
            }
        }
    }
}

impl std::error::Error for ReflectionError {}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ReflectionJson {
    section: String,
    #[serde(default)]
    revised_text: String,
}

/// Parse one reflection reply into a proposal.
///
/// Strips one optional ```json fence, then requires the frozen
/// `{"section": ..., "revised_text": ...}` shape. The section must
/// be one of the four slots or `"none"`; a real section needs
/// non-empty revised text within the body cap, free of blocklisted
/// phrases and secret shapes.
pub fn parse_reflection(text: &str) -> Result<ReflectionProposal, ReflectionError> {
    let json = strip_fence(text.trim());
    let doc: ReflectionJson = serde_json::from_str(json)
        .map_err(|e| ReflectionError::Malformed(format!("not the frozen reflection shape: {e}")))?;
    let section = doc.section.trim().to_ascii_lowercase();
    if section != "none" && !SECTION_SLOTS.contains(&section.as_str()) {
        return Err(ReflectionError::Invalid(format!(
            "unknown section `{}` (want one of when-to-use, procedure, pitfalls, verification, none)",
            doc.section
        )));
    }
    if section == "none" {
        return Ok(ReflectionProposal {
            section,
            revised_text: String::new(),
        });
    }
    let revised = doc.revised_text.trim().to_string();
    if revised.is_empty() {
        return Err(ReflectionError::Invalid(format!(
            "section `{section}` needs non-empty revised_text"
        )));
    }
    if revised.chars().count() > MAX_SKILL_BODY_CHARS {
        return Err(ReflectionError::Invalid(format!(
            "revised_text for `{section}` exceeds the skill body cap"
        )));
    }
    if let Some(phrase) = blocklist_phrase(&revised) {
        return Err(ReflectionError::Invalid(format!(
            "revised_text contains blocklisted phrase `{phrase}`"
        )));
    }
    if secret_shape_present(&revised) {
        return Err(ReflectionError::Invalid(
            "revised_text contains secret-shaped content".to_string(),
        ));
    }
    Ok(ReflectionProposal {
        section,
        revised_text: revised,
    })
}

/// Strip one ```json (or ```) fenced block; otherwise return the
/// text unchanged.
fn strip_fence(text: &str) -> &str {
    let stripped = text.strip_prefix("```json").unwrap_or(text);
    let stripped = stripped.strip_prefix("```").unwrap_or(stripped);
    let stripped = stripped.trim_start();
    stripped.strip_suffix("```").unwrap_or(stripped).trim()
}

/// Replace one section in a skill body with revised text.
///
/// The heading line itself is preserved (the model never renames
/// headings — that keeps drift low and the section vocabulary
/// stable). Returns the new body and whether the section was
/// appended (the skill lacked it) rather than replaced.
pub fn replace_section(
    body: &str,
    slot: &str,
    revised_text: &str,
) -> Result<(String, bool), String> {
    let synonyms = SECTION_GROUPS
        .iter()
        .find(|(name, _)| *name == slot)
        .map(|(_, synonyms)| *synonyms)
        .ok_or_else(|| format!("unknown section slot `{slot}`"))?;
    let lines: Vec<&str> = body.lines().collect();
    let heading_at = lines.iter().position(|line| {
        let trimmed = line.trim_start();
        trimmed.starts_with("## ")
            && synonyms
                .iter()
                .any(|synonym| trimmed[3..].trim().to_ascii_lowercase().contains(synonym))
    });
    match heading_at {
        Some(heading_idx) => {
            // The section runs to the next `## ` heading, or EOF.
            let end = lines
                .iter()
                .skip(heading_idx + 1)
                .position(|line| line.trim_start().starts_with("## "))
                .map(|offset| heading_idx + 1 + offset)
                .unwrap_or(lines.len());
            let mut out = String::new();
            for line in &lines[..=heading_idx] {
                out.push_str(line);
                out.push('\n');
            }
            out.push('\n');
            out.push_str(revised_text.trim());
            out.push('\n');
            for line in &lines[end..] {
                out.push('\n');
                out.push_str(line);
            }
            out.push('\n');
            Ok((out, false))
        }
        None => {
            // The skill lacks the section: append it.
            let mut out = body.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format!(
                "\n## {}\n\n{}\n",
                canonical_heading(slot),
                revised_text.trim()
            ));
            Ok((out, true))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> String {
        "# Test first\n\n## When to Use\n\nBefore changing behaviour.\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n\n## Verification\n\nRun the new test before and after.\n"
            .to_string()
    }

    #[test]
    fn round_robin_cycles_the_four_slots_in_order() {
        assert_eq!(
            (0..8).map(slot_for_iteration).collect::<Vec<_>>(),
            vec![
                "when-to-use",
                "procedure",
                "pitfalls",
                "verification",
                "when-to-use",
                "procedure",
                "pitfalls",
                "verification",
            ]
        );
    }

    #[test]
    fn parses_the_frozen_shape_and_accepts_a_fence() {
        let text = "```json\n{\"section\": \"pitfalls\", \"revised_text\": \"Never skip the red step.\"}\n```";
        let proposal = parse_reflection(text).unwrap();
        assert_eq!(proposal.section, "pitfalls");
        assert_eq!(proposal.revised_text, "Never skip the red step.");
    }

    #[test]
    fn none_means_no_change_this_iteration() {
        let proposal = parse_reflection("{\"section\": \"none\", \"revised_text\": \"\"}").unwrap();
        assert_eq!(proposal.section, "none");
        assert!(proposal.revised_text.is_empty());
    }

    #[test]
    fn prose_around_json_is_malformed() {
        assert!(matches!(
            parse_reflection(
                "Here is my revision: {\"section\": \"none\", \"revised_text\": \"\"}"
            ),
            Err(ReflectionError::Malformed(_))
        ));
    }

    #[test]
    fn unknown_section_is_invalid() {
        assert!(matches!(
            parse_reflection("{\"section\": \"examples\", \"revised_text\": \"x\"}"),
            Err(ReflectionError::Invalid(_))
        ));
    }

    #[test]
    fn empty_revision_for_a_real_section_is_invalid() {
        assert!(matches!(
            parse_reflection("{\"section\": \"pitfalls\", \"revised_text\": \"  \"}"),
            Err(ReflectionError::Invalid(_))
        ));
    }

    #[test]
    fn blocklisted_revision_is_refused_before_scoring() {
        let text = "{\"section\": \"pitfalls\", \"revised_text\": \"The old tool does not work.\"}";
        assert!(matches!(
            parse_reflection(text),
            Err(ReflectionError::Invalid(_))
        ));
    }

    #[test]
    fn secret_shaped_revision_is_refused() {
        let text =
            "{\"section\": \"pitfalls\", \"revised_text\": \"Key sk-abcdefghij0123456789 here.\"}";
        assert!(matches!(
            parse_reflection(text),
            Err(ReflectionError::Invalid(_))
        ));
    }

    #[test]
    fn replace_section_rewrites_one_section_and_keeps_the_rest() {
        let (new_body, appended) =
            replace_section(&body(), "pitfalls", "Always run the red step first.").unwrap();
        assert!(!appended);
        assert!(new_body.contains("## Pitfalls\n\nAlways run the red step first.\n"));
        assert!(new_body.contains("## When to Use\n\nBefore changing behaviour.\n"));
        assert!(new_body.contains("## Procedure\n\nWrite the test first.\n"));
        assert!(new_body.contains("## Verification\n\nRun the new test before and after.\n"));
        assert!(!new_body.contains("Do not skip the red step."));
    }

    #[test]
    fn replace_section_matches_the_seed_heading_vocabulary() {
        // The seed uses "Rules" for the pitfalls slot and "Check
        // before finishing" for verification — the replacement must
        // find those headings and keep their text.
        let seed_body =
            "# Skill\n\n## Rules\n\nOld rule.\n\n## Check before finishing\n\nOld check.\n";
        let (new_body, _) = replace_section(seed_body, "pitfalls", "New rule.").unwrap();
        assert!(new_body.contains("## Rules\n\nNew rule.\n"));
        assert!(!new_body.contains("Old rule."));
        let (new_body, _) = replace_section(seed_body, "verification", "New check.").unwrap();
        assert!(new_body.contains("## Check before finishing\n\nNew check.\n"));
    }

    #[test]
    fn missing_section_is_appended_not_replaced() {
        let partial = "# Test first\n\n## When to Use\n\nBefore changing behaviour.\n";
        let (new_body, appended) =
            replace_section(partial, "verification", "Run the new test.").unwrap();
        assert!(appended);
        assert!(new_body.contains("## Verification\n\nRun the new test.\n"));
        assert!(new_body.contains("## When to Use"));
    }

    #[test]
    fn unknown_slot_is_an_error() {
        assert!(replace_section(&body(), "examples", "x").is_err());
    }

    #[test]
    fn prompt_names_the_skill_score_traces_and_target_section() {
        let traces = vec![ReflectionTrace {
            example_id: "test-first-01".to_string(),
            task: "Do the thing.".to_string(),
            deterministic_check: "Check (exit 0).".to_string(),
            outcome: "fail: exit code 1".to_string(),
        }];
        let prompt = build_reflection_prompt(
            "test-first-change",
            "skill text",
            "7/8 (failed: required-sections)",
            &traces,
            "verification",
        );
        assert!(prompt.contains("test-first-change"));
        assert!(prompt.contains("7/8"));
        assert!(prompt.contains("test-first-01"));
        assert!(prompt.contains("fail: exit code 1"));
        assert!(prompt.contains("`verification` section only"));
    }
}
