//! The minimal evolution run — Phase 2, DF-2.04.
//!
//! One run evolves one skill (tier 1 only), for at most
//! `iterations` iterations:
//!
//! 1. **Pre-flight.** Cron sessions refuse the run; an unverified
//!    seed refuses it (Guard 1); an unknown skill is an error; a
//!    pinned skill or a skill with no eval set is refused —
//!    evolution needs a set to measure against, and pinned skills
//!    are never rewritten by the loop.
//! 2. **Snapshot.** Every real (non-dry) run takes a curator
//!    snapshot first, so any run can be rolled back with
//!    `defter curator rollback <id>`.
//! 3. **Iterate.** Sample a parent (highest Pareto membership,
//!    earliest on ties), sample 3 train examples, read the failing
//!    traces, and make one reflection call proposing a revised
//!    instruction for one section (round-robin). The variant is
//!    built by replacing that one section; the sampled train
//!    machine checks run against the variant text (parallel,
//!    bounded by `parallelism`); the Pareto keep-set prunes the
//!    population; survivors go to the frozen evaluator, and only a
//!    `Keep` is staged — as files under the data dir, never as a
//!    live write. The convergence tracker (N = 3 noise-discards,
//!    oscillation) can stop the run early.
//! 4. **Record.** Every gated variant is recorded in the experiment
//!    log (`eval_run`); the run summary lands in the ledger
//!    (`evolution_run`).
//!
//! A failed reflection call, a malformed proposal, or a proposal
//! for the wrong section abandons that iteration only — the run
//! continues. Zero keeps is a completed run, not a failure.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use crate::eval::convergence::{ConvergenceDecision, ConvergenceTracker};
use crate::eval::gates::run_static_gates;
use crate::eval::runner::{CheckOutcome, DEFAULT_CHECK_TIMEOUT};
use crate::eval::score::{EvalVerdict, record_eval_run};
use crate::eval::set::{EvalSet, MachineCheck};
use crate::evolution::candidate::{Candidate, Population};
use crate::evolution::config::EvolutionConfig;
use crate::evolution::error::EvolutionError;
use crate::evolution::reflection::{
    REFLECTION_SYSTEM_PROMPT, ReflectionTrace, build_reflection_prompt, parse_reflection,
    replace_section, slot_for_iteration,
};
use crate::evolution::stage::{StagedFiles, stage_proposal};
use crate::learning::gate::WriteGate;
use crate::learning::write_path::apply_patch_to_text;
use crate::llm::{LlmMessage, LlmProvider, LlmRequest, UsageSplit};
use crate::skills::curator::snapshot::take_snapshot;
use crate::skills::curator::time::snapshot_id_for;
use crate::skills::frontmatter::parse_skill_file_in;
use crate::skills::write::{Provenance, ProvenanceSource, SkillPatch};
use crate::skills::{SkillError, SkillIndex};
use crate::store::Store;

/// Train examples sampled for one reflection call (spec: 3).
pub const SAMPLED_TRAIN_EXAMPLES: usize = 3;

/// Everything the run needs that is not the store or the config.
pub struct EvolutionDeps {
    /// Provider for the reflection calls (real provider, or the
    /// mock in tests).
    pub provider: Arc<dyn LlmProvider>,
    /// Evaluator gate for candidate variants (the frozen evaluator
    /// plus the full test suite result, run once by the caller).
    pub gate: WriteGate,
    /// Skill library on disk.
    pub skills_dir: PathBuf,
    /// Data directory: staged proposals live under
    /// `<data_dir>/evolution/<skill>/`, run scratch under
    /// `<data_dir>/evolution-runs/<run-id>/`.
    pub data_dir: PathBuf,
    /// The caller verified the approved seed before invoking the
    /// run. `false` refuses the run (Guard 1).
    pub seed_verified: bool,
    /// Score and report only; nothing is staged, no snapshot.
    pub dry_run: bool,
}

/// Whether the run completed or was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvolutionStatus {
    /// The run completed (it may have staged nothing).
    Completed,
    /// The run was refused (cron session, unverified seed, pinned
    /// skill, no eval set). Not an error.
    Refused,
}

/// What one evolution run did.
#[derive(Debug)]
pub struct EvolutionOutcome {
    /// Run id (UTC timestamp, unique per run).
    pub run_id: String,
    /// Skill evolved.
    pub skill: String,
    /// Completed or refused.
    pub status: EvolutionStatus,
    /// Reflection calls actually made.
    pub iterations: u32,
    /// Variants proposed (excluding the baseline).
    pub candidates: usize,
    /// Variants kept and staged.
    pub kept: usize,
    /// Variants the evaluator discarded.
    pub discarded: usize,
    /// Variants the Pareto keep-set dropped without gating.
    pub dominated: usize,
    /// Iterations abandoned (provider error, malformed proposal,
    /// wrong section, unrenderable variant).
    pub abandoned_iterations: usize,
    /// Iterations where the model proposed no change.
    pub no_change_iterations: usize,
    /// Snapshot guarding this run (`None` for a dry run or refusal).
    pub snapshot_id: Option<String>,
    /// Staged proposals (empty on a dry run).
    pub staged: Vec<StagedFiles>,
    /// The convergence tracker's decision after this run's gated
    /// variants.
    pub convergence: ConvergenceDecision,
    /// Why, in one line.
    pub reason: String,
}

/// One sampled train example's machine-check outcome, with the
/// failure reason for the reflection traces.
#[derive(Debug, Clone)]
struct ScoredExample {
    example_id: String,
    /// `Some(true)` pass, `Some(false)` fail, `None` no machine
    /// outcome (prose-only check).
    outcome: Option<bool>,
    /// Failure reason (empty when passed or not run).
    reason: String,
}

/// Run one minimal evolution run for one skill.
///
/// The caller invokes this explicitly (never from a cron schedule,
/// never mid-answer). Returns the outcome; a refused run is an
/// outcome, not an error.
#[allow(clippy::too_many_lines)]
pub async fn run_evolution(
    store: &Store,
    skill: &str,
    cfg: &EvolutionConfig,
    deps: EvolutionDeps,
    session_kind: Option<&str>,
    now: &str,
) -> Result<EvolutionOutcome, EvolutionError> {
    let mut tracker = ConvergenceTracker::new(3);
    let mut convergence = ConvergenceDecision::Continue;

    // -- Pre-flight ------------------------------------------------
    if session_kind == Some("cron") {
        let reason = "cron sessions never run evolution — it is explicit only".to_string();
        return Ok(refused_outcome(skill, reason));
    }
    if !deps.seed_verified {
        let reason =
            "the approved seed is not verified — the loop must not proceed on an unverified seed"
                .to_string();
        return Ok(refused_outcome(skill, reason));
    }
    let index = SkillIndex::load(&deps.skills_dir)?;
    let entry = index.get(skill).ok_or_else(|| SkillError::NotFound {
        name: skill.to_string(),
    })?;
    let skill_file = parse_skill_file_in(&deps.skills_dir, &entry.path)?;
    if skill_file.frontmatter.pinned {
        return Ok(refused_outcome(
            skill,
            "the skill is pinned — the loop never rewrites a pinned skill".to_string(),
        ));
    }
    let category = entry.category.clone();
    let baseline_content = std::fs::read_to_string(&entry.path).map_err(SkillError::Io)?;

    // The skill's eval set, truncated per `eval_set_size`
    // (train+val capped, every holdout example kept).
    let skill_sets: Vec<EvalSet> = deps
        .gate
        .sets
        .iter()
        .filter(|s| s.skill == skill)
        .cloned()
        .collect();
    if skill_sets.is_empty() {
        return Ok(refused_outcome(
            skill,
            "no eval set for this skill — evolution needs a set to measure against".to_string(),
        ));
    }
    let truncated = truncate_sets(&skill_sets, cfg.eval_set_size);
    // The gate scores every loaded set (cross-skill regressions
    // still reject a variant); only this skill's set is truncated.
    let mut gate_sets: Vec<EvalSet> = deps
        .gate
        .sets
        .iter()
        .filter(|s| s.skill != skill)
        .cloned()
        .collect();
    gate_sets.extend(truncated.clone());

    // -- Snapshot ---------------------------------------------------
    // A unique run id (the snapshot id when snapshotted, else the
    // same timestamp form).
    let run_id = unique_run_id(&deps.data_dir, now);
    let snapshot_id = if deps.dry_run {
        None
    } else {
        let snapshot = take_snapshot(&deps.skills_dir, "evolution run", now)?;
        Some(snapshot.id)
    };

    // Per-run gate: the suite result the caller measured, the
    // truncated sets, and scratch isolated under this run's dir.
    let run_data_dir = deps.data_dir.join("evolution-runs").join(&run_id);
    let gate = WriteGate {
        evaluator: deps.gate.evaluator.clone(),
        sets: gate_sets,
        suite_passed: deps.gate.suite_passed,
        runner: deps.gate.runner.clone(),
        data_dir: run_data_dir.clone(),
        check_variant_text: None,
    };

    // -- Population -------------------------------------------------
    let mut population = Population::from_baseline(skill, &baseline_content);
    let sampled = sample_train_examples(&truncated, SAMPLED_TRAIN_EXAMPLES);
    // Score the baseline on the sampled train examples once, so
    // the first reflection has real traces to read.
    let mut trace_reasons: HashMap<String, String> = HashMap::new();
    let baseline_scores = score_sampled_examples(
        &gate,
        skill,
        &population.baseline().content,
        &sampled,
        &run_data_dir,
        "baseline",
        cfg.parallelism,
    );
    record_scores(&mut population.members[0], &baseline_scores);
    record_reasons(&mut trace_reasons, "baseline", &baseline_scores);

    let mut iterations: u32 = 0;
    let mut candidates = 0usize;
    let mut kept = 0usize;
    let mut discarded = 0usize;
    let mut dominated = 0usize;
    let mut abandoned = 0usize;
    let mut no_change = 0usize;
    let mut staged: Vec<StagedFiles> = Vec::new();
    let mut stop_note = String::new();

    // -- Iterate ----------------------------------------------------
    for i in 0..cfg.iterations {
        let parent = population.sample_parent().clone();
        let target_slot = slot_for_iteration(i);
        let traces = traces_for_parent(&parent, &sampled, &trace_reasons);
        let static_summary = static_summary_of(&parent.content, skill);
        let prompt = build_reflection_prompt(
            skill,
            &parent.content,
            &static_summary,
            &traces,
            target_slot,
        );
        let request = LlmRequest {
            messages: vec![
                LlmMessage::System(REFLECTION_SYSTEM_PROMPT.to_string()),
                LlmMessage::User(prompt),
            ],
            tools: Vec::new(),
            system_split: UsageSplit::default(),
        };
        // One retry for a retryable provider error, then the
        // iteration is abandoned (the run continues).
        let mut response = None;
        let mut provider_error: Option<String> = None;
        for attempt in 0..2 {
            match deps.provider.complete(&request, &mut |_| {}).await {
                Ok(resp) => {
                    response = Some(resp);
                    break;
                }
                Err(e) => {
                    if e.is_retryable() && attempt == 0 {
                        tokio::time::sleep(std::time::Duration::from_secs(1)).await;
                        continue;
                    }
                    provider_error = Some(e.to_string());
                    break;
                }
            }
        }
        iterations += 1;
        let response = match response {
            Some(resp) => resp,
            None => {
                abandoned += 1;
                stop_note = format!(
                    "iteration {}: provider error: {}",
                    i + 1,
                    provider_error.unwrap_or_else(|| "unknown".to_string())
                );
                continue;
            }
        };
        let proposal = match parse_reflection(&response.text) {
            Ok(proposal) => proposal,
            Err(e) => {
                abandoned += 1;
                stop_note = format!("iteration {}: reflection proposal refused: {e}", i + 1);
                continue;
            }
        };
        if proposal.section == "none" {
            no_change += 1;
            continue;
        }
        if proposal.section != target_slot {
            abandoned += 1;
            stop_note = format!(
                "iteration {}: reflection proposed section `{}`, requested `{target_slot}`",
                i + 1,
                proposal.section
            );
            continue;
        }
        let candidate_id = format!("c{}", i + 1);
        let variant = match build_variant(
            &parent.content,
            skill,
            Some(&category),
            &proposal.section,
            &proposal.revised_text,
            &candidate_id,
        ) {
            Ok(variant) => variant,
            Err(e) => {
                abandoned += 1;
                stop_note = format!("iteration {}: variant render failed: {e}", i + 1);
                continue;
            }
        };
        candidates += 1;
        let mut candidate =
            Candidate::new(&candidate_id, skill, &parent, &variant, &proposal.section);
        let scores = score_sampled_examples(
            &gate,
            skill,
            &variant,
            &sampled,
            &run_data_dir,
            &candidate_id,
            cfg.parallelism,
        );
        record_scores(&mut candidate, &scores);
        record_reasons(&mut trace_reasons, &candidate_id, &scores);
        population.add(candidate);
        population.prune(usize::try_from(cfg.population).unwrap_or(5));
        // The new candidate may have been pruned as dominated: it
        // never reaches the evaluator, and the run continues.
        if !population.members.iter().any(|m| m.id == candidate_id) {
            dominated += 1;
            continue;
        }
        let member = population
            .members
            .iter()
            .find(|m| m.id == candidate_id)
            .expect("kept by the prune above")
            .clone();
        // Full gate: the frozen evaluator decides. The variant text
        // is present in the check scratch dirs, so a machine check
        // can read the variant under test.
        let gated = gate
            .clone()
            .with_variant_text(member.content.clone())
            .score_skill_change(skill, &baseline_content, &member.content, false);
        record_eval_run(store, &gated).map_err(EvolutionError::Store)?;
        let is_keep = matches!(gated.verdict, EvalVerdict::Keep { .. });
        convergence = tracker.observe(&member.body_hash, is_keep, gated.noise);
        if is_keep {
            kept += 1;
            if !deps.dry_run {
                let files = stage_proposal(
                    &deps.data_dir,
                    &member,
                    &run_id,
                    &gated,
                    snapshot_id.clone(),
                    now,
                )
                .map_err(EvolutionError::Io)?;
                staged.push(files);
            }
        } else {
            discarded += 1;
        }
        if !matches!(convergence, ConvergenceDecision::Continue) {
            break;
        }
    }

    let reason = match &convergence {
        ConvergenceDecision::Continue => {
            let tail = if stop_note.is_empty() {
                String::new()
            } else {
                format!(" — last note: {stop_note}")
            };
            format!(
                "{kept} kept, {discarded} discarded, {dominated} dominated, {abandoned} abandoned, {no_change} no-change over {iterations} iteration(s){tail}"
            )
        }
        ConvergenceDecision::StopNoise { count } => {
            format!("convergence stop: {count} consecutive noise-discards")
        }
        ConvergenceDecision::StopOscillation => "convergence stop: oscillation".to_string(),
    };
    record_run_ledger(
        store,
        &run_id,
        skill,
        iterations,
        candidates,
        kept,
        discarded,
        dominated,
        abandoned,
        snapshot_id.as_deref(),
        &convergence,
        &reason,
    );
    Ok(EvolutionOutcome {
        run_id,
        skill: skill.to_string(),
        status: EvolutionStatus::Completed,
        iterations,
        candidates,
        kept,
        discarded,
        dominated,
        abandoned_iterations: abandoned,
        no_change_iterations: no_change,
        snapshot_id,
        staged,
        convergence,
        reason,
    })
}

fn refused_outcome(skill: &str, reason: String) -> EvolutionOutcome {
    EvolutionOutcome {
        run_id: String::new(),
        skill: skill.to_string(),
        status: EvolutionStatus::Refused,
        iterations: 0,
        candidates: 0,
        kept: 0,
        discarded: 0,
        dominated: 0,
        abandoned_iterations: 0,
        no_change_iterations: 0,
        snapshot_id: None,
        staged: Vec::new(),
        convergence: ConvergenceDecision::Continue,
        reason,
    }
}

/// Truncate each set's train+val examples to the first N by id
/// (deterministic); every holdout example is always kept — holdout
/// is never truncated.
fn truncate_sets(sets: &[EvalSet], size: usize) -> Vec<EvalSet> {
    sets.iter()
        .map(|set| {
            let mut examples = set.examples.clone();
            examples.sort_by(|a, b| a.id.cmp(&b.id));
            let holdout: Vec<_> = examples
                .iter()
                .filter(|e| e.split == "holdout")
                .cloned()
                .collect();
            let mut rest: Vec<_> = examples
                .into_iter()
                .filter(|e| e.split != "holdout")
                .collect();
            rest.truncate(size);
            rest.extend(holdout);
            rest.sort_by(|a, b| a.id.cmp(&b.id));
            EvalSet {
                skill: set.skill.clone(),
                version: set.version.clone(),
                examples: rest,
            }
        })
        .collect()
}

/// Sample up to N train examples from the skill's sets (first N by
/// id, deterministic). Returns `(set skill, example)` pairs.
fn sample_train_examples(
    sets: &[EvalSet],
    n: usize,
) -> Vec<(String, crate::eval::set::EvalExample)> {
    let mut train: Vec<(String, crate::eval::set::EvalExample)> = Vec::new();
    for set in sets {
        for example in &set.examples {
            if example.split == "train" {
                train.push((set.skill.clone(), example.clone()));
            }
        }
    }
    train.sort_by(|a, b| a.1.id.cmp(&b.1.id));
    train.truncate(n);
    train
}

/// One-line static summary of a candidate's text for the reflection
/// prompt: score plus the failed checks, so the model reads why the
/// text scores what it does.
fn static_summary_of(content: &str, skill: &str) -> String {
    let report = run_static_gates(content, skill, None);
    let failed: Vec<String> = report
        .checks
        .iter()
        .filter(|c| !c.passed)
        .map(|c| {
            if c.detail.is_empty() {
                c.name.to_string()
            } else {
                format!("{} — {}", c.name, c.detail)
            }
        })
        .collect();
    if failed.is_empty() {
        format!(
            "{}/{} (all static checks pass)",
            report.score.0, report.score.1
        )
    } else {
        format!(
            "{}/{} (failed: {})",
            report.score.0,
            report.score.1,
            failed.join("; ")
        )
    }
}

/// Build the failing traces for a parent candidate: the sampled
/// train examples with the parent's outcomes on them (failures
/// first, then passes, then not-run — at most 3).
fn traces_for_parent(
    parent: &Candidate,
    sampled: &[(String, crate::eval::set::EvalExample)],
    reasons: &HashMap<String, String>,
) -> Vec<ReflectionTrace> {
    let mut traces: Vec<(u8, ReflectionTrace)> = Vec::new();
    for (_, example) in sampled {
        let scored = parent
            .per_example
            .iter()
            .find(|(id, _)| id == &example.id)
            .map(|(_, outcome)| *outcome);
        let (rank, outcome) = match scored {
            Some(Some(true)) => (1u8, "pass".to_string()),
            Some(Some(false)) => {
                let key = format!("{}:{}", parent.id, example.id);
                let reason = reasons.get(&key).cloned().unwrap_or_default();
                (
                    0u8,
                    if reason.is_empty() {
                        "fail".to_string()
                    } else {
                        format!("fail: {reason}")
                    },
                )
            }
            _ => (2u8, "not run (prose-only check)".to_string()),
        };
        traces.push((
            rank,
            ReflectionTrace {
                example_id: example.id.clone(),
                task: example.task.clone(),
                deterministic_check: example.deterministic_check.clone(),
                outcome,
            },
        ));
    }
    traces.sort_by_key(|(rank, _)| *rank);
    traces.truncate(3);
    traces.into_iter().map(|(_, trace)| trace).collect()
}

/// Score the sampled train examples against one candidate's text:
/// each example's machine check runs in its own scratch dir with
/// the candidate text present as `AGENT.md`, so the check can read
/// the variant under test. Checks run in parallel, bounded by
/// `parallelism` workers (each worker builds its own runner —
/// nothing is shared across threads). Prose-only examples report
/// no outcome.
fn score_sampled_examples(
    gate: &WriteGate,
    skill: &str,
    candidate_text: &str,
    sampled: &[(String, crate::eval::set::EvalExample)],
    run_data_dir: &std::path::Path,
    candidate_id: &str,
    parallelism: usize,
) -> Vec<ScoredExample> {
    let checks: Vec<(String, MachineCheck)> = sampled
        .iter()
        .filter(|(set_skill, _)| set_skill == skill)
        .filter_map(|(_, example)| {
            example
                .check
                .clone()
                .map(|check| (example.id.clone(), check))
        })
        .collect();
    let mut outcomes: HashMap<String, ScoredExample> = HashMap::new();
    // Run the checks in chunks of `parallelism`, one thread per
    // check inside the chunk (thread::scope borrows the gate and
    // the candidate text — nothing outlives the call).
    let workers = parallelism.max(1);
    for chunk in checks.chunks(workers) {
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (example_id, check) in chunk {
                let scratch = run_data_dir
                    .join("sampled")
                    .join(candidate_id)
                    .join(example_id);
                let _ = std::fs::create_dir_all(&scratch);
                let _ = std::fs::write(scratch.join("AGENT.md"), candidate_text);
                let runner = gate.runner.clone();
                let check = check.clone();
                let example_id = example_id.clone();
                handles.push(scope.spawn(move || {
                    let outcome = runner.run(&check, &scratch, DEFAULT_CHECK_TIMEOUT);
                    let (passed, reason) = match outcome {
                        CheckOutcome::Pass { .. } => (Some(true), String::new()),
                        CheckOutcome::Fail { reason, .. } => (Some(false), reason),
                    };
                    ScoredExample {
                        example_id,
                        outcome: passed,
                        reason,
                    }
                }));
            }
            for handle in handles {
                if let Ok(scored) = handle.join() {
                    outcomes.insert(scored.example_id.clone(), scored);
                }
            }
        });
    }
    sampled
        .iter()
        .map(|(_, example)| {
            outcomes.remove(&example.id).unwrap_or(ScoredExample {
                example_id: example.id.clone(),
                outcome: None,
                reason: String::new(),
            })
        })
        .collect()
}

fn record_scores(candidate: &mut Candidate, scores: &[ScoredExample]) {
    candidate.per_example = scores
        .iter()
        .map(|s| (s.example_id.clone(), s.outcome))
        .collect();
}

fn record_reasons(
    reasons: &mut HashMap<String, String>,
    candidate_id: &str,
    scores: &[ScoredExample],
) {
    for scored in scores {
        if !scored.reason.is_empty() {
            reasons.insert(
                format!("{candidate_id}:{}", scored.example_id),
                scored.reason.clone(),
            );
        }
    }
}

/// Build a variant from a parent's text: replace one section with
/// the revised text, then render exactly as the learning pass
/// would (version bump, provenance tag, re-parse validation).
fn build_variant(
    parent_content: &str,
    skill: &str,
    category: Option<&str>,
    slot: &str,
    revised_text: &str,
    candidate_id: &str,
) -> Result<String, String> {
    let body = crate::learning::write_path::body_of(parent_content);
    let (new_body, _) = replace_section(body, slot, revised_text)?;
    let patch = SkillPatch {
        new_description: None,
        new_body: Some(new_body),
        append_body: None,
        new_status: None,
        bump: None,
        revision_note: Some(format!("evolution variant {candidate_id}")),
        pinned: None,
    };
    let provenance = Provenance::now(
        ProvenanceSource::Evolution,
        &format!("evolution {candidate_id}"),
    );
    apply_patch_to_text(parent_content, skill, category, &patch, &provenance)
        .map_err(|e| e.to_string())
}

/// A unique run id under the data dir (timestamp form, suffixed on
/// collision — same shape as the curator snapshot ids).
fn unique_run_id(data_dir: &std::path::Path, now: &str) -> String {
    let base = snapshot_id_for(now);
    let root = data_dir.join("evolution-runs");
    let mut id = base.clone();
    let mut n = 2;
    while root.join(&id).exists() {
        id = format!("{base}-{n}");
        n += 1;
    }
    id
}

/// Record the run summary in the ledger (best-effort: a failure is
/// reported to stderr, never fatal — the staged files and the
/// experiment log are the records that matter).
#[allow(clippy::too_many_arguments)]
fn record_run_ledger(
    store: &Store,
    run_id: &str,
    skill: &str,
    iterations: u32,
    candidates: usize,
    kept: usize,
    discarded: usize,
    dominated: usize,
    abandoned: usize,
    snapshot_id: Option<&str>,
    convergence: &ConvergenceDecision,
    reason: &str,
) {
    let convergence = match convergence {
        ConvergenceDecision::Continue => "continue".to_string(),
        ConvergenceDecision::StopNoise { count } => format!("stop-noise:{count}"),
        ConvergenceDecision::StopOscillation => "stop-oscillation".to_string(),
    };
    let escape = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let detail = format!(
        "{{\"run_id\":\"{run_id}\",\"skill\":\"{}\",\"iterations\":{iterations},\"candidates\":{candidates},\
         \"kept\":{kept},\"discarded\":{discarded},\"dominated\":{dominated},\"abandoned\":{abandoned},\
         \"snapshot\":{},\"convergence\":\"{convergence}\",\"reason\":\"{}\"}}",
        escape(skill),
        snapshot_id
            .map(|id| format!("\"{id}\""))
            .unwrap_or_else(|| "null".to_string()),
        escape(reason),
    );
    if let Err(e) = store.record_ledger(None, "evolution_run", &detail) {
        eprintln!("warning: evolution_run ledger record failed ({e})");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval::set::{EvalExample, EvalSet};
    use crate::eval::version::EvaluatorVersion;
    use crate::learning::gate::WriteGate;
    use crate::llm::mock::{LlmErrorKind, MockProvider, MockStep};
    use crate::llm::types::Usage;
    use serde_json::json;
    use std::path::Path;

    fn test_store() -> Store {
        let dir = std::env::temp_dir().join(format!("defter-evolve-test-{}", uuid::Uuid::new_v4()));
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

    fn example_with_check(id: &str, split: &str, needle: &str) -> EvalExample {
        EvalExample {
            id: id.to_string(),
            split: split.to_string(),
            task: "Do the thing.".to_string(),
            expected_outcome: "Done.".to_string(),
            deterministic_check: format!("The skill text mentions `{needle}`."),
            checkable: true,
            check: Some(MachineCheck::Command {
                argv: vec![
                    "grep".to_string(),
                    "-q".to_string(),
                    needle.to_string(),
                    "AGENT.md".to_string(),
                ],
                expect_exit: 0,
                output_contains: None,
            }),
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

    fn sets_with_checks() -> Vec<EvalSet> {
        // Needles live in the section bodies, never the headings
        // (a heading survives every revision, so it cannot
        // discriminate variants).
        vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example_with_check("test-first-01", "train", "red step"),
                example_with_check("test-first-02", "val", "test first"),
                example_with_check("test-first-03", "holdout", "new test"),
            ],
        }]
    }

    fn gate(sets: Vec<EvalSet>, suite_passed: Option<bool>) -> WriteGate {
        let dir = std::env::temp_dir().join(format!("defter-evolve-test-{}", uuid::Uuid::new_v4()));
        WriteGate::new(
            EvaluatorVersion::v1_0_0("canonical-test-sets"),
            sets,
            suite_passed,
            dir,
        )
    }

    /// A temp skills dir holding one skill missing its When to Use
    /// section (7/8): adding it is a measurable improvement.
    fn skills_dir_with_baseline() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("defter-evolve-test-{}", uuid::Uuid::new_v4()));
        let skill_dir = dir.join("general").join("test-first-change");
        std::fs::create_dir_all(&skill_dir).unwrap();
        let text = "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n\n## Verification\n\nRun the new test before and after.\n";
        std::fs::write(skill_dir.join("AGENT.md"), text).unwrap();
        dir
    }

    fn skills_dir_pinned() -> PathBuf {
        let dir = skills_dir_with_baseline();
        let path = dir
            .join("general")
            .join("test-first-change")
            .join("AGENT.md");
        let text = std::fs::read_to_string(&path).unwrap();
        let pinned = text.replace("status: trusted", "status: trusted\npinned: true");
        std::fs::write(&path, pinned).unwrap();
        dir
    }

    fn data_dir() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("defter-evolve-test-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn deps(
        provider: Arc<dyn LlmProvider>,
        skills_dir: &Path,
        data: &Path,
        gate: WriteGate,
    ) -> EvolutionDeps {
        EvolutionDeps {
            provider,
            gate,
            skills_dir: skills_dir.to_path_buf(),
            data_dir: data.to_path_buf(),
            seed_verified: true,
            dry_run: false,
        }
    }

    fn revision_json(section: &str, revised: &str) -> String {
        serde_json::to_string(&json!({"section": section, "revised_text": revised})).unwrap()
    }

    #[tokio::test]
    async fn improving_variant_is_gated_kept_and_staged_not_applied_live() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        let live_before = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        // Iteration 1 targets when-to-use: the mock adds the
        // missing section (7/8 -> 8/8, a Keep).
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour, when the change is not yet covered by a test.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 1,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 1, "{}", outcome.reason);
        assert_eq!(outcome.staged.len(), 1, "{}", outcome.reason);
        // The live skill file is untouched: staged, not applied.
        let live_after = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        assert_eq!(
            live_after, live_before,
            "evolution never writes the live skill"
        );
        // The staged variant carries the new section.
        let staged_text = std::fs::read_to_string(&outcome.staged[0].variant_path).unwrap();
        assert!(
            staged_text.contains("## When to Use"),
            "staged variant has the section"
        );
        assert!(
            staged_text.contains("version: 1.0.1"),
            "staged variant bumps the version"
        );
        // A snapshot guards the run, and the run is on the ledger.
        assert!(
            outcome.snapshot_id.is_some(),
            "every real run snapshots first"
        );
        let runs: i64 = store
            .test_conn()
            .query_row(
                "SELECT COUNT(*) FROM ledger WHERE kind = 'evolution_run'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(runs, 1);
        // The staged proposal lists with its ancestry.
        let listed = crate::evolution::stage::list_staged(&data, "test-first-change").unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].ancestry, vec!["baseline"]);
        assert_eq!(listed[0].section_revised.as_deref(), Some("when-to-use"));
    }

    #[tokio::test]
    async fn discarded_variant_is_not_staged_and_the_library_matches_the_snapshot() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        // Iteration 1 targets when-to-use, but the mock revises it
        // to the same text the skill already has elsewhere... use a
        // revision that adds nothing: replacing the procedure
        // section is not the target, so instead the mock proposes a
        // when-to-use section identical to a no-op — the variant
        // scores identically everywhere (noise discard).
        //
        // The baseline lacks When to Use, so ANY when-to-use text
        // improves the static score; to force a discard, the mock
        // proposes section `none` twice and a duplicate lesson once:
        // use iterations = 1 with a revision that trips the
        // duplicated-lesson check (the same line twice).
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour.\n\nBefore changing behaviour.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 1,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 0, "{}", outcome.reason);
        assert_eq!(outcome.discarded, 1, "{}", outcome.reason);
        assert!(outcome.staged.is_empty(), "a discard is never staged");
        // The snapshot still guards the run: rolling it back
        // restores the library byte-identically (nothing changed,
        // so the restore is a no-op that proves the machinery).
        let snapshot_id = outcome.snapshot_id.expect("snapshot taken");
        let before = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        let rollback =
            crate::skills::curator::rollback(&skills_dir, &snapshot_id, "2026-12-08T02:31:00Z")
                .unwrap();
        assert_eq!(rollback.restored_from, snapshot_id);
        let after = std::fs::read_to_string(
            skills_dir
                .join("general")
                .join("test-first-change")
                .join("AGENT.md"),
        )
        .unwrap();
        assert_eq!(after, before, "rollback restores byte-identically");
    }

    #[tokio::test]
    async fn three_noise_discards_stop_the_run_early() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        // Iteration 1 (when-to-use) keeps: the missing section is
        // added. Iterations 2–4 revise procedure / pitfalls /
        // verification to their own current text — identical bodies,
        // noise discards — and the third stops the run.
        let procedure = "Write the test first.";
        let pitfalls = "Do not skip the red step.";
        let verification = "Run the new test before and after.";
        let provider = Arc::new(MockProvider::new(vec![
            MockStep::Answer {
                text: revision_json(
                    "when-to-use",
                    "Before changing behaviour, when the change is not yet covered by a test.",
                ),
                tool_calls: vec![],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: revision_json("procedure", procedure),
                tool_calls: vec![],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: revision_json("pitfalls", pitfalls),
                tool_calls: vec![],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: revision_json("verification", verification),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 10,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 1, "{}", outcome.reason);
        assert_eq!(outcome.discarded, 3, "{}", outcome.reason);
        assert_eq!(
            outcome.iterations, 4,
            "the run stops early: {}",
            outcome.reason
        );
        assert!(
            matches!(
                outcome.convergence,
                ConvergenceDecision::StopNoise { count: 3 }
            ),
            "{:?}",
            outcome.convergence
        );
    }

    #[tokio::test]
    async fn wrong_section_proposal_abandons_only_that_iteration() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        // Iteration 1 requests when-to-use; the mock revises
        // pitfalls instead — refused, the run continues to
        // iteration 2 (procedure), which the mock answers in
        // kind... the mock answers once, so iteration 2 sees the
        // script run out and gets a plain final answer (empty text
        // -> malformed -> abandoned). The run still completes.
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "pitfalls",
            "Do not skip the red step, ever.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 2,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 0);
        assert_eq!(outcome.candidates, 0, "no variant was ever built");
        assert_eq!(outcome.abandoned_iterations, 2, "{}", outcome.reason);
    }

    #[tokio::test]
    async fn provider_failure_abandons_the_iteration_not_the_run() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        // Iteration 1 burns both attempts on retryable failures
        // and is abandoned. Iteration 2 (procedure) gets its
        // answer and is gated (a noise discard — the revision
        // changes the wording but not the score). The run completes
        // instead of dying on the first failure.
        let provider = Arc::new(MockProvider::new(vec![
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Fail(LlmErrorKind::Retryable),
            MockStep::Answer {
                text: revision_json("procedure", "Write the test first, then watch it fail."),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 2,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.iterations, 2, "{}", outcome.reason);
        assert_eq!(outcome.abandoned_iterations, 1, "{}", outcome.reason);
        assert_eq!(outcome.discarded, 1, "{}", outcome.reason);
        assert_eq!(outcome.kept, 0, "{}", outcome.reason);
    }

    #[tokio::test]
    async fn dry_run_scores_but_stages_nothing_and_snapshots_nothing() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour, when the change is not yet covered by a test.",
        )));
        let mut d = deps(provider, &skills_dir, &data, gate(sets(), Some(true)));
        d.dry_run = true;
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 1,
                ..EvolutionConfig::default()
            },
            d,
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 1, "the keep is scored, just not staged");
        assert!(outcome.staged.is_empty(), "dry run stages nothing");
        assert!(outcome.snapshot_id.is_none(), "dry run takes no snapshot");
        assert!(
            !skills_dir.join(".curator_backups").exists(),
            "dry run takes no snapshot"
        );
        assert!(
            crate::evolution::stage::list_staged(&data, "test-first-change")
                .unwrap()
                .is_empty()
        );
    }

    #[tokio::test]
    async fn unverified_seed_and_cron_refuse_before_any_provider_call() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour.",
        )));
        let mut d = deps(
            provider.clone(),
            &skills_dir,
            &data,
            gate(sets(), Some(true)),
        );
        d.seed_verified = false;
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig::default(),
            d,
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, EvolutionStatus::Refused);
        assert!(outcome.reason.contains("seed"), "{}", outcome.reason);
        assert_eq!(
            provider.calls_made(),
            0,
            "no provider call on unverified seed"
        );

        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig::default(),
            deps(
                provider.clone(),
                &skills_dir,
                &data,
                gate(sets(), Some(true)),
            ),
            Some("cron"),
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, EvolutionStatus::Refused);
        assert!(outcome.reason.contains("cron"), "{}", outcome.reason);
        assert_eq!(provider.calls_made(), 0, "no provider call for cron");
    }

    #[tokio::test]
    async fn pinned_skill_is_refused_and_unknown_skill_is_an_error() {
        let store = test_store();
        let skills_dir = skills_dir_pinned();
        let data = data_dir();
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig::default(),
            deps(provider, &skills_dir, &data, gate(sets(), Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, EvolutionStatus::Refused);
        assert!(outcome.reason.contains("pinned"), "{}", outcome.reason);

        let outcome = run_evolution(
            &store,
            "no-such-skill",
            &EvolutionConfig::default(),
            deps(
                Arc::new(MockProvider::answer_only("{}")),
                &skills_dir,
                &data,
                gate(sets(), Some(true)),
            ),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await;
        assert!(matches!(outcome, Err(EvolutionError::Skill(_))));
    }

    #[tokio::test]
    async fn skill_without_an_eval_set_is_refused() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour.",
        )));
        // The gate holds sets for a different skill only.
        let other_sets = vec![EvalSet {
            skill: "debugging".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![example("debugging-01", "train")],
        }];
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig::default(),
            deps(provider, &skills_dir, &data, gate(other_sets, Some(true))),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(outcome.status, EvolutionStatus::Refused);
        assert!(outcome.reason.contains("eval set"), "{}", outcome.reason);
    }

    #[tokio::test]
    async fn machine_checks_run_against_the_variant_text() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        // The checks grep for words in the section bodies (never
        // the headings, which survive every revision): the
        // baseline passes all three, so the sampled scores carry
        // real per-example signal.
        let provider = Arc::new(MockProvider::new(vec![
            MockStep::Answer {
                text: revision_json(
                    "when-to-use",
                    "Before changing behaviour, when the change is not yet covered by a test.",
                ),
                tool_calls: vec![],
                usage: Usage::default(),
            },
            MockStep::Answer {
                text: revision_json("procedure", "Write the test first, then watch it fail."),
                tool_calls: vec![],
                usage: Usage::default(),
            },
        ]));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 2,
                parallelism: 1,
                ..EvolutionConfig::default()
            },
            deps(
                provider,
                &skills_dir,
                &data,
                gate(sets_with_checks(), Some(true)),
            ),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        // Iteration 1 keeps on the static improvement (7/8 ->
        // 8/8). Iteration 2 revises the procedure from the baseline
        // (membership tie: the earliest parent wins) and passes the
        // val/holdout checks the baseline never ran — the
        // evaluator counts a passed check as an improvement over a
        // never-run baseline, so it keeps too.
        assert_eq!(outcome.kept, 2, "{}", outcome.reason);
        assert_eq!(outcome.discarded, 0, "{}", outcome.reason);
        // The sampled checks ran against the variant text: the run
        // scratch holds each candidate's AGENT.md.
        let sampled = data
            .join("evolution-runs")
            .join(&outcome.run_id)
            .join("sampled");
        assert!(
            sampled
                .join("c1")
                .join("test-first-01")
                .join("AGENT.md")
                .exists()
        );
        assert!(
            sampled
                .join("c2")
                .join("test-first-01")
                .join("AGENT.md")
                .exists()
        );
        let staged = crate::evolution::stage::list_staged(&data, "test-first-change").unwrap();
        assert_eq!(staged.len(), 2);
        assert_eq!(staged[0].static_score, (8, 8));
        assert_eq!(staged[0].static_baseline, (7, 8));
        assert_eq!(staged[1].static_score, (7, 8));
    }

    #[tokio::test]
    async fn suite_not_run_never_keeps() {
        let store = test_store();
        let skills_dir = skills_dir_with_baseline();
        let data = data_dir();
        let provider = Arc::new(MockProvider::answer_only(&revision_json(
            "when-to-use",
            "Before changing behaviour, when the change is not yet covered by a test.",
        )));
        let outcome = run_evolution(
            &store,
            "test-first-change",
            &EvolutionConfig {
                iterations: 1,
                ..EvolutionConfig::default()
            },
            deps(provider, &skills_dir, &data, gate(sets(), None)),
            None,
            "2026-12-08T02:30:00Z",
        )
        .await
        .unwrap();
        assert_eq!(
            outcome.status,
            EvolutionStatus::Completed,
            "{}",
            outcome.reason
        );
        assert_eq!(outcome.kept, 0, "no suite run means no keep");
        assert_eq!(outcome.discarded, 1, "{}", outcome.reason);
    }

    #[test]
    fn truncate_sets_caps_train_and_val_but_never_holdout() {
        let mut examples = Vec::new();
        for i in 1..=6 {
            examples.push(example(&format!("t-{i:02}"), "train"));
        }
        for i in 1..=4 {
            examples.push(example(&format!("v-{i:02}"), "val"));
        }
        examples.push(example("h-01", "holdout"));
        examples.push(example("h-02", "holdout"));
        let sets = vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples,
        }];
        let truncated = truncate_sets(&sets, 3);
        assert_eq!(truncated[0].examples.len(), 5, "3 train/val + 2 holdout");
        assert_eq!(
            truncated[0]
                .examples
                .iter()
                .filter(|e| e.split == "holdout")
                .count(),
            2,
            "holdout is never truncated"
        );
        assert!(
            truncated[0].examples.iter().any(|e| e.id == "t-01"),
            "first N by id"
        );
    }

    #[test]
    fn sample_train_examples_takes_the_first_three_by_id() {
        let sets = vec![EvalSet {
            skill: "test-first-change".to_string(),
            version: "1.0.0".to_string(),
            examples: vec![
                example("test-first-05", "train"),
                example("test-first-01", "train"),
                example("test-first-03", "train"),
                example("test-first-02", "train"),
                example("test-first-04", "val"),
                example("test-first-06", "holdout"),
            ],
        }];
        let sampled = sample_train_examples(&sets, 3);
        let ids: Vec<&str> = sampled.iter().map(|(_, e)| e.id.as_str()).collect();
        assert_eq!(
            ids,
            vec!["test-first-01", "test-first-02", "test-first-03"],
            "first 3 train by id, val/holdout excluded"
        );
    }

    #[test]
    fn static_summary_names_the_failed_checks() {
        let baseline = "---\nname: test-first-change\ndescription: Write the failing test before the change.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test first\n\n## Procedure\n\nWrite the test first.\n\n## Pitfalls\n\nDo not skip the red step.\n";
        let summary = static_summary_of(baseline, "test-first-change");
        assert!(summary.starts_with("7/8"), "{summary}");
        assert!(summary.contains("required-sections"), "{summary}");
        assert!(summary.contains("verification"), "{summary}");
    }
}
