//! Pareto keep-set — Phase 2, DF-2.04.
//!
//! The keep-set is the per-example best union: for every sampled
//! train example, the candidates achieving the best score on that
//! example are kept; a candidate best on no example is dominated
//! and removed. Specialists survive even if mediocre overall — a
//! candidate best on one example stays, whatever its other scores.
//!
//! Scores are machine-check outcomes (pass = 1, fail = 0). An
//! example nobody passes puts every candidate that ran it in its
//! best set (best = 0, ties included) — it cannot dominate anyone.
//! A candidate with no scored example at all is in no best set and
//! is dominated, unless no candidate has any score: then nothing
//! can be compared and the whole population is kept.

use crate::evolution::candidate::Candidate;

/// The Pareto keep-set over a population slice.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParetoResult {
    /// Indices (into the population slice) in the keep-set.
    pub kept: Vec<usize>,
    /// Indices dominated (best on no example).
    pub dominated: Vec<usize>,
    /// Per-candidate membership: how many examples the candidate
    /// is best on (parents are sampled in proportion to this).
    pub membership: Vec<usize>,
}

/// Compute the Pareto keep-set for `candidates`.
///
/// Membership counts best-set appearances; `kept` is every index
/// with membership ≥ 1 — or every index when no candidate has a
/// scored example at all.
pub fn pareto_keep_set(candidates: &[Candidate]) -> ParetoResult {
    let mut membership = vec![0usize; candidates.len()];
    // Every example id with at least one scored outcome, in first-
    // seen order (deterministic).
    let mut example_ids: Vec<String> = Vec::new();
    for candidate in candidates {
        for (id, outcome) in &candidate.per_example {
            if outcome.is_some() && !example_ids.contains(id) {
                example_ids.push(id.clone());
            }
        }
    }
    if example_ids.is_empty() {
        // No signal anywhere: nothing is dominated.
        return ParetoResult {
            kept: (0..candidates.len()).collect(),
            dominated: Vec::new(),
            membership,
        };
    }
    for id in &example_ids {
        // Best score on this example (pass beats fail).
        let best = candidates
            .iter()
            .filter_map(|c| {
                c.per_example
                    .iter()
                    .find(|(eid, _)| eid == id)
                    .and_then(|(_, outcome)| *outcome)
            })
            .max();
        let Some(best) = best else {
            continue;
        };
        for (i, candidate) in candidates.iter().enumerate() {
            let scored = candidate
                .per_example
                .iter()
                .find(|(eid, _)| eid == id)
                .and_then(|(_, outcome)| *outcome);
            if scored == Some(best) {
                membership[i] += 1;
            }
        }
    }
    let mut kept = Vec::new();
    let mut dominated = Vec::new();
    for (i, count) in membership.iter().enumerate() {
        if *count >= 1 {
            kept.push(i);
        } else {
            dominated.push(i);
        }
    }
    ParetoResult {
        kept,
        dominated,
        membership,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::evolution::candidate::Candidate;

    fn candidate(id: &str, per_example: Vec<(&str, Option<bool>)>) -> Candidate {
        let mut c = Candidate::baseline("test-first-change", "body");
        c.id = id.to_string();
        c.per_example = per_example
            .into_iter()
            .map(|(e, o)| (e.to_string(), o))
            .collect();
        c
    }

    #[test]
    fn per_example_best_union_keeps_specialists_and_drops_the_dominated() {
        let pop = vec![
            candidate(
                "all-rounder",
                vec![("ex-1", Some(true)), ("ex-2", Some(true))],
            ),
            candidate(
                "specialist-1",
                vec![("ex-1", Some(true)), ("ex-2", Some(false))],
            ),
            candidate(
                "specialist-2",
                vec![("ex-1", Some(false)), ("ex-2", Some(true))],
            ),
            candidate(
                "dominated",
                vec![("ex-1", Some(false)), ("ex-2", Some(false))],
            ),
        ];
        let result = pareto_keep_set(&pop);
        assert_eq!(result.kept, vec![0, 1, 2]);
        assert_eq!(result.dominated, vec![3]);
        assert_eq!(result.membership, vec![2, 1, 1, 0]);
    }

    #[test]
    fn a_specialist_survives_even_when_mediocre_overall() {
        // The specialist fails 2 of 3 examples but is the ONLY
        // candidate passing ex-3: it stays.
        let pop = vec![
            candidate(
                "generalist",
                vec![
                    ("ex-1", Some(true)),
                    ("ex-2", Some(true)),
                    ("ex-3", Some(false)),
                ],
            ),
            candidate(
                "specialist",
                vec![
                    ("ex-1", Some(false)),
                    ("ex-2", Some(false)),
                    ("ex-3", Some(true)),
                ],
            ),
        ];
        let result = pareto_keep_set(&pop);
        assert_eq!(result.kept, vec![0, 1]);
        assert!(result.dominated.is_empty());
        assert_eq!(result.membership, vec![2, 1]);
    }

    #[test]
    fn an_example_nobody_passes_dominates_no_one() {
        let pop = vec![
            candidate("a", vec![("ex-1", Some(false))]),
            candidate("b", vec![("ex-1", Some(false))]),
        ];
        let result = pareto_keep_set(&pop);
        assert_eq!(result.kept, vec![0, 1]);
        assert!(result.dominated.is_empty());
        assert_eq!(result.membership, vec![1, 1]);
    }

    #[test]
    fn prose_only_examples_carry_no_signal_so_nothing_is_dominated() {
        let pop = vec![
            candidate("a", vec![("ex-1", None)]),
            candidate("b", vec![("ex-1", None)]),
        ];
        let result = pareto_keep_set(&pop);
        assert_eq!(result.kept, vec![0, 1]);
        assert!(result.dominated.is_empty());
        assert_eq!(result.membership, vec![0, 0]);
    }

    #[test]
    fn a_candidate_with_no_scores_is_dominated_when_others_have_signal() {
        let pop = vec![
            candidate("scored", vec![("ex-1", Some(true))]),
            candidate("unscored", vec![]),
        ];
        let result = pareto_keep_set(&pop);
        assert_eq!(result.kept, vec![0]);
        assert_eq!(result.dominated, vec![1]);
    }
}
