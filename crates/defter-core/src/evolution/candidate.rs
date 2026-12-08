//! Candidates and the population — Phase 2, DF-2.04.
//!
//! A candidate is one skill variant: the full skill file text, its
//! parent id, and its full ancestry (every candidate id from the
//! baseline to its parent). The population holds the baseline plus
//! every proposed variant, pruned after each iteration to the
//! Pareto keep-set (plus the baseline) under the population cap.

use crate::store::migrations::sha256_hex;

/// One prompt variant in the population.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    /// Candidate id within the run (`baseline`, `c1`, `c2`, …).
    pub id: String,
    /// Skill this variant belongs to.
    pub skill: String,
    /// Parent candidate id (`None` for the baseline).
    pub parent_id: Option<String>,
    /// Full ancestry: candidate ids from the baseline to the parent,
    /// in order. The baseline's ancestry is empty.
    pub ancestry: Vec<String>,
    /// The variant's full skill file text (frontmatter + body).
    pub content: String,
    /// Section slot revised from the parent (`None` for the baseline).
    pub section_revised: Option<String>,
    /// Per-example machine-check outcomes on the sampled train
    /// examples: `(example id, Some(true) = pass, Some(false) =
    /// fail, None = no machine outcome — prose-only check)`.
    pub per_example: Vec<(String, Option<bool>)>,
    /// Per-example best-set membership: how many sampled examples
    /// this candidate is best on (assigned by the Pareto step).
    pub membership: usize,
    /// SHA-256 of the variant body (frontmatter excluded, so a
    /// version bump alone does not change it).
    pub body_hash: String,
}

/// The body of a skill file's text (after the frontmatter `---`
/// block); the whole text when there is no frontmatter.
fn body_of(content: &str) -> &str {
    let mut lines = content.split_inclusive('\n');
    let Some(first) = lines.next() else {
        return content;
    };
    if first.trim() != "---" {
        return content;
    }
    let mut offset = first.len();
    for line in lines {
        offset += line.len();
        if line.trim() == "---" {
            break;
        }
    }
    &content[offset.min(content.len())..]
}

impl Candidate {
    /// The baseline: the skill's current text, the root of every
    /// ancestry chain.
    pub fn baseline(skill: &str, content: &str) -> Self {
        Self {
            id: "baseline".to_string(),
            skill: skill.to_string(),
            parent_id: None,
            ancestry: Vec::new(),
            content: content.to_string(),
            section_revised: None,
            per_example: Vec::new(),
            membership: 0,
            body_hash: sha256_hex(body_of(content)),
        }
    }

    /// A new variant proposed from `parent`.
    pub fn new(
        id: &str,
        skill: &str,
        parent: &Candidate,
        content: &str,
        section_revised: &str,
    ) -> Self {
        let mut ancestry = parent.ancestry.clone();
        ancestry.push(parent.id.clone());
        Self {
            id: id.to_string(),
            skill: skill.to_string(),
            parent_id: Some(parent.id.clone()),
            ancestry,
            content: content.to_string(),
            section_revised: Some(section_revised.to_string()),
            per_example: Vec::new(),
            membership: 0,
            body_hash: sha256_hex(body_of(content)),
        }
    }

    /// True when this variant's body is identical to another
    /// candidate's (a version bump alone does not count).
    pub fn same_body_as(&self, other: &Candidate) -> bool {
        self.body_hash == other.body_hash
    }
}

/// The population for one evolution run: the baseline plus every
/// proposed variant, pruned after each iteration.
#[derive(Debug, Default)]
pub struct Population {
    /// Members in proposal order (baseline first).
    pub members: Vec<Candidate>,
}

impl Population {
    /// A population holding only the baseline.
    pub fn from_baseline(skill: &str, content: &str) -> Self {
        Self {
            members: vec![Candidate::baseline(skill, content)],
        }
    }

    /// Add a candidate (membership is assigned by the Pareto step
    /// that follows).
    pub fn add(&mut self, candidate: Candidate) {
        self.members.push(candidate);
    }

    /// The baseline (always member 0).
    pub fn baseline(&self) -> &Candidate {
        &self.members[0]
    }

    /// Sample a parent for the next iteration: the highest
    /// per-example best-set membership wins, earliest on ties (no
    /// randomness in the loop — the deterministic equivalent of
    /// sampling in proportion to membership). The baseline is
    /// eligible, so a run with no signal yet still proposes from
    /// the skill as it stands.
    pub fn sample_parent(&self) -> &Candidate {
        // Strict `>`: the first (earliest) member wins ties.
        let mut best = &self.members[0];
        for member in &self.members[1..] {
            if member.membership > best.membership {
                best = member;
            }
        }
        best
    }

    /// Prune to the Pareto keep-set plus the baseline, under the
    /// population cap. When the keep-set alone still exceeds the
    /// cap, the lowest-membership members go first, oldest first
    /// among equals; the baseline is never dropped.
    pub fn prune(&mut self, cap: usize) {
        let cap = cap.max(1);
        let pareto = crate::evolution::pareto::pareto_keep_set(&self.members);
        // Write the memberships back onto the members.
        for (member, membership) in self.members.iter_mut().zip(pareto.membership.iter()) {
            member.membership = *membership;
        }
        // The keep-set, plus the baseline (always survives).
        let mut keep: Vec<usize> = pareto.kept;
        if !keep.contains(&0) {
            keep.push(0);
        }
        keep.sort_unstable();
        if keep.len() > cap {
            // Over the cap: drop lowest membership, oldest first
            // among equals — never the baseline.
            let mut droppable: Vec<usize> = keep.iter().copied().filter(|i| *i != 0).collect();
            droppable.sort_by(|a, b| {
                self.members[*a]
                    .membership
                    .cmp(&self.members[*b].membership)
                    .then(a.cmp(b))
            });
            let excess = keep.len() - cap;
            let drop: std::collections::HashSet<usize> =
                droppable.into_iter().take(excess).collect();
            keep.retain(|i| !drop.contains(i));
        }
        self.members = keep.into_iter().map(|i| self.members[i].clone()).collect();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, per_example: Vec<(String, Option<bool>)>) -> Candidate {
        let mut c = Candidate::baseline("test-first-change", "body");
        c.id = id.to_string();
        c.per_example = per_example;
        c
    }

    #[test]
    fn baseline_ancestry_is_empty_and_body_hash_is_stable() {
        let a = Candidate::baseline("s", "---\nname: s\n---\n\nBody.\n");
        let b = Candidate::baseline("s", "---\nname: s\n---\n\nBody.\n");
        assert!(a.ancestry.is_empty());
        assert!(a.parent_id.is_none());
        assert_eq!(a.body_hash, b.body_hash);
        assert!(a.same_body_as(&b));
    }

    #[test]
    fn child_records_parent_and_full_ancestry() {
        let base = Candidate::baseline("s", "Body one.");
        let child = Candidate::new("c1", "s", &base, "Body two.", "pitfalls");
        assert_eq!(child.parent_id.as_deref(), Some("baseline"));
        assert_eq!(child.ancestry, vec!["baseline"]);
        assert_eq!(child.section_revised.as_deref(), Some("pitfalls"));
        let grandchild = Candidate::new("c2", "s", &child, "Body three.", "procedure");
        assert_eq!(grandchild.ancestry, vec!["baseline", "c1"]);
        assert!(!child.same_body_as(&grandchild));
    }

    #[test]
    fn sample_parent_prefers_highest_membership_earliest_on_ties() {
        let mut pop = Population::from_baseline("s", "Body.");
        let mut c1 = candidate("c1", vec![]);
        c1.membership = 2;
        let mut c2 = candidate("c2", vec![]);
        c2.membership = 2;
        pop.add(c1);
        pop.add(c2);
        // Tie at 2: the earliest (c1) is the parent.
        assert_eq!(pop.sample_parent().id, "c1");
        pop.members[2].membership = 3;
        assert_eq!(pop.sample_parent().id, "c2");
    }

    #[test]
    fn prune_keeps_the_pareto_set_and_the_baseline_under_the_cap() {
        let mut pop = Population::from_baseline("s", "Body.");
        // c1 best on ex-1, c2 best on ex-2, c3 dominated (fails both).
        pop.add(candidate(
            "c1",
            vec![
                ("ex-1".to_string(), Some(true)),
                ("ex-2".to_string(), Some(false)),
            ],
        ));
        pop.add(candidate(
            "c2",
            vec![
                ("ex-1".to_string(), Some(false)),
                ("ex-2".to_string(), Some(true)),
            ],
        ));
        pop.add(candidate(
            "c3",
            vec![
                ("ex-1".to_string(), Some(false)),
                ("ex-2".to_string(), Some(false)),
            ],
        ));
        pop.prune(5);
        let ids: Vec<&str> = pop.members.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["baseline", "c1", "c2"], "c3 is dominated");
        assert_eq!(pop.members[1].membership, 1);
        assert_eq!(pop.members[2].membership, 1);
    }

    #[test]
    fn prune_over_the_cap_drops_lowest_membership_oldest_first() {
        let mut pop = Population::from_baseline("s", "Body.");
        // Three specialists, each best on a different example.
        for (i, ex) in ["ex-1", "ex-2", "ex-3"].iter().enumerate() {
            let mut per: Vec<(String, Option<bool>)> = ["ex-1", "ex-2", "ex-3"]
                .iter()
                .map(|e| (e.to_string(), Some(*e == *ex)))
                .collect();
            per.sort();
            pop.add(candidate(&format!("c{}", i + 1), per));
        }
        // Cap 3: baseline + 2 of the 3 specialists; the oldest
        // specialist (c1, membership 1 like the others) goes first.
        pop.prune(3);
        let ids: Vec<&str> = pop.members.iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids, vec!["baseline", "c2", "c3"]);
    }
}
