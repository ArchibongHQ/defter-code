//! `defter seed verify` — the full seed check (DF-2.02; the stub spec
//! in `seed/SEED.md`, now implemented).
//!
//! Read-only: it never runs an eval, never scores a skill, and never
//! changes a file. It checks the live seed files against
//! `seed-manifest.json`:
//! 1. Every listed file exists and matches its recorded size and SHA-256.
//! 2. Every skill file: frontmatter present and complete, file ≤ 15 KB,
//!    no forbidden strings, no secret-shaped content.
//! 3. Every eval file: each example has `task`, `expected_outcome`,
//!    and `deterministic_check`; splits are exactly train/val/holdout
//!    as recorded; every holdout example is `checkable: true`; counts
//!    match the manifest.
//! 4. Capped-memory files: `USER.md` ≤ 1,375 chars, `MEMORY.md` ≤
//!    2,200 chars.
//! 5. The manifest itself: version, author, date, and ground-truth
//!    statements present; every file under `seed/` accounted for.
//!
//! On any failure the report says "seed re-verification required" and
//! the loop must not proceed on that seed until a human has reviewed
//! it. A tampered seed fails loudly, naming the file.

use std::path::Path;

use crate::memory::{MEMORY_MD_CAP_CHARS, USER_MD_CAP_CHARS};
use crate::skills::frontmatter::{MAX_SKILL_FILE_BYTES, parse_skill_text};
use crate::store::migrations::sha256_hex;

/// One seed check result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedCheck {
    /// Short name, e.g. `"manifest-files-match"`.
    pub name: String,
    /// Whether the check passed.
    pub passed: bool,
    /// What failed, when it did (empty when passed).
    pub detail: String,
}

/// The full seed verification report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SeedVerifyReport {
    /// Per-check results, in check order.
    pub checks: Vec<SeedCheck>,
    /// True when every check passed.
    pub passed: bool,
    /// Overall verdict in plain words.
    pub verdict: String,
}

/// Verify the seed at `repo_root` (the directory containing `seed/`).
/// Read-only.
pub fn verify_seed(repo_root: &Path) -> SeedVerifyReport {
    let seed_dir = repo_root.join("seed");
    let mut checks: Vec<SeedCheck> = Vec::new();
    let check = |checks: &mut Vec<SeedCheck>, name: &str, passed: bool, detail: String| {
        checks.push(SeedCheck {
            name: name.to_string(),
            passed,
            detail,
        });
    };

    let manifest_path = seed_dir.join("seed-manifest.json");
    let manifest_text = match std::fs::read_to_string(&manifest_path) {
        Ok(text) => text,
        Err(e) => {
            check(
                &mut checks,
                "manifest-readable",
                false,
                format!("seed-manifest.json unreadable: {e}"),
            );
            return finish(checks);
        }
    };
    check(&mut checks, "manifest-readable", true, String::new());
    let manifest: serde_json::Value = match serde_json::from_str(&manifest_text) {
        Ok(value) => value,
        Err(e) => {
            check(
                &mut checks,
                "manifest-parses",
                false,
                format!("seed-manifest.json is not valid JSON: {e}"),
            );
            return finish(checks);
        }
    };
    check(&mut checks, "manifest-parses", true, String::new());

    // 5a. Manifest self-check: version, author, date, ground truth.
    let mut missing: Vec<&str> = Vec::new();
    for field in ["seed_version", "date", "author", "ground_truth", "status"] {
        if manifest
            .get(field)
            .and_then(|v| v.as_str())
            .is_none_or(|s| s.trim().is_empty())
        {
            missing.push(field);
        }
    }
    check(
        &mut checks,
        "manifest-fields",
        missing.is_empty(),
        if missing.is_empty() {
            String::new()
        } else {
            format!("manifest is missing: {}", missing.join(", "))
        },
    );
    let seed_version = manifest
        .get("seed_version")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // 1. Every listed file exists, matches size and SHA-256.
    let files = manifest
        .get("files")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if files.is_empty() {
        check(
            &mut checks,
            "manifest-files-match",
            false,
            "manifest lists no files".to_string(),
        );
    } else {
        let mut failures: Vec<String> = Vec::new();
        for entry in &files {
            let rel = entry.get("path").and_then(|v| v.as_str()).unwrap_or("");
            let expect_bytes = entry.get("bytes").and_then(|v| v.as_u64()).unwrap_or(0);
            let expect_sha = entry.get("sha256").and_then(|v| v.as_str()).unwrap_or("");
            let path = seed_dir.join(rel);
            match std::fs::read(&path) {
                Ok(bytes) => {
                    if bytes.len() as u64 != expect_bytes {
                        failures.push(format!(
                            "{rel}: size {} != recorded {expect_bytes}",
                            bytes.len()
                        ));
                    }
                    let actual = sha256_hex(&String::from_utf8_lossy(&bytes));
                    if actual != expect_sha {
                        failures.push(format!("{rel}: sha256 mismatch (file changed)"));
                    }
                }
                Err(_) => failures.push(format!("{rel}: missing")),
            }
        }
        check(
            &mut checks,
            "manifest-files-match",
            failures.is_empty(),
            failures.join("; "),
        );
    }

    // 2. Skill files: frontmatter complete, ≤ 15 KB, no forbidden
    // strings, no secret-shaped content.
    let skills = manifest
        .get("skills")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    let mut skill_failures: Vec<String> = Vec::new();
    for entry in &skills {
        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let file = entry.get("file").and_then(|v| v.as_str()).unwrap_or("");
        let version = entry.get("version").and_then(|v| v.as_str()).unwrap_or("");
        if version != seed_version {
            skill_failures.push(format!("{name}: version {version} != seed {seed_version}"));
        }
        let path = seed_dir.join(file);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                skill_failures.push(format!("{name}: file missing ({file})"));
                continue;
            }
        };
        if text.len() > MAX_SKILL_FILE_BYTES {
            skill_failures.push(format!(
                "{name}: file {} bytes exceeds 15 KB cap",
                text.len()
            ));
        }
        match parse_skill_text(&text, &path, name, None) {
            Ok(parsed) => {
                let fm = &parsed.frontmatter;
                if fm.name != name {
                    skill_failures.push(format!("{name}: frontmatter name is {}", fm.name));
                }
                if fm.description.is_empty() || fm.description.chars().count() > 60 {
                    skill_failures.push(format!("{name}: bad description"));
                }
                if fm.origin.as_str() != "user" {
                    skill_failures.push(format!("{name}: origin is not user"));
                }
            }
            Err(e) => skill_failures.push(format!("{name}: frontmatter invalid: {e}")),
        }
        let lower = text.to_ascii_lowercase();
        for forbidden in ["api_key", "password =", "sk-"] {
            if lower.contains(forbidden) {
                skill_failures.push(format!("{name}: forbidden string `{forbidden}`"));
            }
        }
    }
    check(
        &mut checks,
        "skill-files",
        skill_failures.is_empty(),
        skill_failures.join("; "),
    );

    // 3. Eval files: fields, splits, holdout checkable, counts.
    let mut eval_failures: Vec<String> = Vec::new();
    let per_skill = manifest
        .get("evals")
        .and_then(|v| v.get("per_skill"))
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    let expect_per_skill = per_skill.get("total").and_then(|v| v.as_u64()).unwrap_or(3);
    for entry in &skills {
        let name = entry.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let path = seed_dir.join("evals").join(format!("{name}.json"));
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                eval_failures.push(format!("{name}: eval file missing"));
                continue;
            }
        };
        let value: serde_json::Value = match serde_json::from_str(&text) {
            Ok(value) => value,
            Err(e) => {
                eval_failures.push(format!("{name}: eval JSON invalid: {e}"));
                continue;
            }
        };
        let examples = value
            .get("examples")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        if examples.len() as u64 != expect_per_skill {
            eval_failures.push(format!(
                "{name}: {} examples, manifest records {expect_per_skill}",
                examples.len()
            ));
        }
        let mut splits: Vec<String> = Vec::new();
        for example in &examples {
            let id = example.get("id").and_then(|v| v.as_str()).unwrap_or("?");
            for field in ["task", "expected_outcome", "deterministic_check"] {
                if example
                    .get(field)
                    .and_then(|v| v.as_str())
                    .is_none_or(|s| s.trim().is_empty())
                {
                    eval_failures.push(format!("{name}/{id}: missing {field}"));
                }
            }
            let split = example
                .get("split")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if !matches!(split.as_str(), "train" | "val" | "holdout") {
                eval_failures.push(format!("{name}/{id}: invalid split {split}"));
            }
            if split == "holdout"
                && !example
                    .get("checkable")
                    .and_then(|v| v.as_bool())
                    .unwrap_or(false)
            {
                eval_failures.push(format!("{name}/{id}: holdout must be checkable"));
            }
            splits.push(split);
        }
        splits.sort();
        if splits != ["holdout", "train", "val"] {
            eval_failures.push(format!("{name}: splits are not train/val/holdout"));
        }
    }
    check(
        &mut checks,
        "eval-files",
        eval_failures.is_empty(),
        eval_failures.join("; "),
    );

    // 4. Capped-memory files.
    let mut memory_failures: Vec<String> = Vec::new();
    for (file, cap) in [
        ("USER.md", USER_MD_CAP_CHARS),
        ("MEMORY.md", MEMORY_MD_CAP_CHARS),
    ] {
        match std::fs::read_to_string(seed_dir.join(file)) {
            Ok(text) => {
                let chars = text.chars().count();
                if chars > cap {
                    memory_failures.push(format!("{file}: {chars} chars exceeds cap {cap}"));
                }
            }
            Err(_) => memory_failures.push(format!("{file}: missing")),
        }
    }
    check(
        &mut checks,
        "memory-caps",
        memory_failures.is_empty(),
        memory_failures.join("; "),
    );

    // 5b. Every file under seed/ is accounted for in the manifest —
    // except the manifest itself, which cannot list its own hash.
    let listed: std::collections::HashSet<String> = files
        .iter()
        .filter_map(|e| e.get("path").and_then(|v| v.as_str()).map(str::to_string))
        .collect();
    let mut unlisted: Vec<String> = Vec::new();
    collect_seed_files(&seed_dir, &seed_dir, &mut unlisted);
    unlisted.retain(|rel| rel != "seed-manifest.json" && !listed.contains(rel));
    unlisted.sort();
    check(
        &mut checks,
        "manifest-covers-seed",
        unlisted.is_empty(),
        if unlisted.is_empty() {
            String::new()
        } else {
            format!(
                "files under seed/ not in the manifest: {}",
                unlisted.join(", ")
            )
        },
    );

    finish(checks)
}

/// Collect relative file paths under `dir` (excluding nothing: the
/// manifest must account for every file, including hidden ones).
fn collect_seed_files(root: &Path, dir: &Path, out: &mut Vec<String>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_seed_files(root, &path, out);
        } else if let Ok(rel) = path.strip_prefix(root) {
            out.push(rel.to_string_lossy().replace('\\', "/"));
        }
    }
}

fn finish(checks: Vec<SeedCheck>) -> SeedVerifyReport {
    let passed = checks.iter().all(|c| c.passed);
    let verdict = if passed {
        "seed verified: all checks passed".to_string()
    } else {
        "seed re-verification required: a check failed — the loop must not proceed on this seed until a human has reviewed it".to_string()
    };
    SeedVerifyReport {
        checks,
        passed,
        verdict,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// Copy the real seed tree into `<temp>/seed` so tests can tamper
    /// with a copy, never the repo's seed. Returns the temp root
    /// (`verify_seed` expects `<root>/seed`).
    fn temp_seed_copy() -> PathBuf {
        // crates/defter-core is two levels below the repo root:
        // <root>/crates/defter-core -> <root>/seed.
        let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .expect("repo root")
            .join("seed");
        let root = std::env::temp_dir().join(format!(
            "defter-seed-verify-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        copy_dir(&src, &root.join("seed"));
        root
    }

    fn copy_dir(src: &Path, dst: &Path) {
        std::fs::create_dir_all(dst).unwrap();
        for entry in std::fs::read_dir(src).unwrap().flatten() {
            let from = entry.path();
            let to = dst.join(entry.file_name());
            if from.is_dir() {
                copy_dir(&from, &to);
            } else {
                std::fs::copy(&from, &to).unwrap();
            }
        }
    }

    #[test]
    fn repo_seed_drift_is_reported_file_by_file() {
        // The repo's seed files changed after the manifest was written
        // (4 Dec rename, commit 0582c41, which replaced the assistant's
        // former name with "a coding agent" in USER.md / MEMORY.md /
        // SEED.md) and the manifest was never re-issued. The verifier
        // must report exactly that drift — it must NOT pass a seed whose
        // manifest is stale. Re-issuing the manifest is a seed change
        // needing human approval, so this test documents the drift
        // rather than fixing it.
        let root = temp_seed_copy();
        let report = verify_seed(&root);
        assert!(!report.passed);
        let failed = report
            .checks
            .iter()
            .find(|c| c.name == "manifest-files-match")
            .expect("check exists");
        assert!(!failed.passed);
        for name in ["MEMORY.md", "SEED.md", "USER.md"] {
            assert!(
                failed.detail.contains(name),
                "drift must name {name}: {}",
                failed.detail
            );
        }
        assert!(report.verdict.contains("re-verification required"));
        // The other checks still pass: the drift is confined to the
        // three renamed files.
        assert!(
            report
                .checks
                .iter()
                .filter(|c| c.name != "manifest-files-match")
                .all(|c| c.passed),
            "only the manifest match should fail: {:?}",
            report.checks
        );
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn matching_seed_verifies() {
        // A synthetic seed whose manifest matches its files verifies:
        // this is the pass path, independent of the repo seed's stale
        // manifest (see the drift test above).
        let root = std::env::temp_dir().join(format!(
            "defter-seed-verify-pass-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let seed = root.join("seed");
        std::fs::create_dir_all(seed.join("skills/test-skill")).unwrap();
        std::fs::create_dir_all(seed.join("evals")).unwrap();
        let skill = "---\nname: test-skill\ndescription: A test skill for verification.\nversion: 1.0.0\norigin: user\nstatus: trusted\ncategory: general\nsource: user\n---\n\n# Test skill\n\nBody.\n";
        let eval = "{\"skill\": \"test-skill\", \"version\": \"1.0.0\", \"examples\": [\
            {\"id\": \"test-skill-01\", \"split\": \"train\", \"task\": \"Do it.\", \"expected_outcome\": \"Done.\", \"deterministic_check\": \"Check (exit 0).\", \"checkable\": true}, \
            {\"id\": \"test-skill-02\", \"split\": \"val\", \"task\": \"Do it well.\", \"expected_outcome\": \"Done well.\", \"deterministic_check\": \"Check (exit 0).\", \"checkable\": true}, \
            {\"id\": \"test-skill-03\", \"split\": \"holdout\", \"task\": \"Do it right.\", \"expected_outcome\": \"Done right.\", \"deterministic_check\": \"Check (exit 0).\", \"checkable\": true}]}";
        let files: Vec<(&str, String)> = vec![
            ("SEED.md", "# Seed\n".to_string()),
            ("USER.md", "Test user.\n".to_string()),
            ("MEMORY.md", "Test facts.\n".to_string()),
            ("skills/test-skill/AGENT.md", skill.to_string()),
            ("evals/test-skill.json", eval.to_string()),
        ];
        for (rel, text) in &files {
            std::fs::write(seed.join(rel), text).unwrap();
        }
        let manifest_files: Vec<String> = files
            .iter()
            .map(|(rel, text)| {
                format!(
                    "{{\"path\": \"{rel}\", \"bytes\": {}, \"sha256\": \"{}\"}}",
                    text.len(),
                    crate::store::migrations::sha256_hex(text)
                )
            })
            .collect();
        let manifest = format!(
            "{{\"seed_version\": \"1.0.0\", \"date\": \"2026-12-07\", \
              \"status\": \"APPROVED\", \"author\": \"test\", \
              \"ground_truth\": \"synthetic test seed\", \
              \"skills\": [{{\"name\": \"test-skill\", \"file\": \"skills/test-skill/AGENT.md\", \"version\": \"1.0.0\", \"origin\": \"user\", \"status\": \"trusted\"}}], \
              \"evals\": {{\"per_skill\": {{\"total\": 3}}}}, \
              \"files\": [{}]}}",
            manifest_files.join(", ")
        );
        std::fs::write(seed.join("seed-manifest.json"), manifest).unwrap();
        let report = verify_seed(&root);
        assert!(
            report.passed,
            "matching seed must verify: {:?}",
            report.checks
        );
        assert!(report.verdict.contains("all checks passed"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn tampered_seed_file_fails_loudly_naming_the_file() {
        let root = temp_seed_copy();
        let skill = root.join("seed/skills/test-first-change/AGENT.md");
        let mut text = std::fs::read_to_string(&skill).unwrap();
        text.push_str("\nTampered line.\n");
        std::fs::write(&skill, text).unwrap();
        let report = verify_seed(&root);
        assert!(!report.passed);
        let failed = report
            .checks
            .iter()
            .find(|c| c.name == "manifest-files-match")
            .expect("check exists");
        assert!(!failed.passed);
        assert!(failed.detail.contains("test-first-change"));
        assert!(report.verdict.contains("re-verification required"));
        std::fs::remove_dir_all(&root).ok();
    }

    #[test]
    fn missing_manifest_fails() {
        let dir =
            std::env::temp_dir().join(format!("defter-seed-verify-missing-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("seed")).unwrap();
        let report = verify_seed(&dir);
        assert!(!report.passed);
        std::fs::remove_dir_all(&dir).ok();
    }
}
