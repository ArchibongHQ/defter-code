//! `git` tool (plan §2.5): `git2` for status/diff/log; the shell `git`
//! binary only for operations `git2` lacks (`push`, `pull`, `fetch`,
//! `stash`).
//!
//! Snapshot/rollback (plan §2.5): checkpoint-before-write is slice 1.7's
//! `safety::Snapshot` over the working tree; the `git` tool itself does
//! not invent its own checkpoint format — `git stash` via the shell path
//! below is the only checkpoint-adjacent op here, and it requires
//! approval (see `policy.rs`).

use std::path::Path;

use anyhow::{Context, Result, anyhow};
use git2::{DiffFormat, Repository, StatusOptions};

use super::bounding::{DEFAULT_MAX_OUTPUT_BYTES, cap_text};

/// Read-only subcommands served by `git2`.
pub const READ_ONLY_SUBCOMMANDS: &[&str] = &["status", "diff", "log", "branch", "show"];
/// Mutating subcommands served by shelling out to the `git` binary.
pub const SHELL_SUBCOMMANDS: &[&str] = &["push", "pull", "fetch", "stash"];
/// Mutating subcommands served by `git2` directly.
pub const GIT2_MUTATING_SUBCOMMANDS: &[&str] = &["add", "commit"];

/// Open the repository containing `path` (walks up to the `.git` dir).
pub fn open_repo(path: &Path) -> Result<Repository> {
    Repository::discover(path).context("no git repository found at or above this path")
}

/// `git status` — short porcelain-style lines (`XY path`).
pub fn git_status(repo: &Repository) -> Result<String> {
    let mut opts = StatusOptions::new();
    opts.include_untracked(true).recurse_untracked_dirs(true);
    let statuses = repo.statuses(Some(&mut opts))?;
    if statuses.is_empty() {
        return Ok("Working tree clean.\n".to_string());
    }
    let mut out = String::new();
    for entry in statuses.iter() {
        let status = entry.status();
        let code = format!(
            "{}{}",
            status_code(
                status,
                git2::Status::INDEX_NEW,
                git2::Status::INDEX_MODIFIED,
                git2::Status::INDEX_DELETED,
                git2::Status::INDEX_RENAMED,
                git2::Status::INDEX_TYPECHANGE
            ),
            status_code(
                status,
                git2::Status::WT_NEW,
                git2::Status::WT_MODIFIED,
                git2::Status::WT_DELETED,
                git2::Status::WT_RENAMED,
                git2::Status::WT_TYPECHANGE
            ),
        );
        out.push_str(&format!("{} {}\n", code, entry.path().unwrap_or("?")));
    }
    Ok(out)
}

fn status_code(
    status: git2::Status,
    new: git2::Status,
    modified: git2::Status,
    deleted: git2::Status,
    renamed: git2::Status,
    typechange: git2::Status,
) -> char {
    if status.contains(new) {
        'A'
    } else if status.contains(modified) {
        'M'
    } else if status.contains(deleted) {
        'D'
    } else if status.contains(renamed) {
        'R'
    } else if status.contains(typechange) {
        'T'
    } else {
        ' '
    }
}

/// `git diff` — unified patch of workdir vs index, or index vs HEAD when
/// `staged` is true. `path` limits the diff to one path when given.
pub fn git_diff(repo: &Repository, path: Option<&str>, staged: bool) -> Result<String> {
    let diff = if staged {
        let head = repo.head()?.peel_to_tree()?;
        repo.diff_tree_to_index(Some(&head), None, None)?
    } else {
        repo.diff_index_to_workdir(None, None)?
    };
    let mut patch = String::new();
    diff.print(DiffFormat::Patch, |_delta, _hunk, line| {
        push_diff_line(&mut patch, &line);
        true
    })?;
    if let Some(p) = path {
        patch = filter_patch_by_path(&patch, p);
    }
    if patch.is_empty() {
        return Ok("No differences.\n".to_string());
    }
    let bounded = cap_text(&patch, DEFAULT_MAX_OUTPUT_BYTES);
    Ok(bounded.text)
}

/// Append one diff line to a patch. `git2::DiffLine::content()` is the
/// line *without* its `+`/`-`/` ` prefix, so the prefix comes from
/// `origin()` — except for file/hunk headers, whose content already
/// carries the full header text.
fn push_diff_line(patch: &mut String, line: &git2::DiffLine) {
    let origin = line.origin();
    if origin == ' ' || origin == '+' || origin == '-' {
        patch.push(origin);
    }
    patch.push_str(std::str::from_utf8(line.content()).unwrap_or(""));
}

fn filter_patch_by_path(patch: &str, path: &str) -> String {
    let mut out = String::new();
    let mut keep = false;
    for line in patch.lines() {
        if line.starts_with("diff --git ") {
            keep = line.contains(path);
        }
        if keep {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// `git log` — the last `n` commits, one line each.
pub fn git_log(repo: &Repository, n: usize) -> Result<String> {
    let mut walk = repo.revwalk()?;
    walk.push_head()?;
    let mut out = String::new();
    for oid in walk.take(n.max(1)) {
        let oid = oid?;
        let commit = repo.find_commit(oid)?;
        let short = &oid.to_string()[..7.min(oid.to_string().len())];
        let author = commit.author();
        let name = author.name().unwrap_or("?");
        let time = commit.time().seconds();
        let summary = commit.summary().ok().flatten().unwrap_or("(no message)");
        out.push_str(&format!("{short} {name} {time} {summary}\n"));
    }
    if out.is_empty() {
        return Ok("No commits yet.\n".to_string());
    }
    Ok(out)
}

/// `git branch` — current branch first (marked `*`), then local branches.
pub fn git_branch(repo: &Repository) -> Result<String> {
    let mut out = String::new();
    let head = repo.head().ok();
    let current = head
        .as_ref()
        .and_then(|h| h.shorthand().ok())
        .map(str::to_string);
    for branch in repo.branches(Some(git2::BranchType::Local))? {
        let (branch, _) = branch?;
        let name = branch.name()?.unwrap_or("?").to_string();
        let mark = if Some(&name) == current.as_ref() {
            "*"
        } else {
            " "
        };
        out.push_str(&format!("{mark} {name}\n"));
    }
    if out.is_empty() {
        return Ok("No branches.\n".to_string());
    }
    Ok(out)
}

/// `git show <rev>` — commit metadata plus its unified patch (bounded).
pub fn git_show(repo: &Repository, rev: &str) -> Result<String> {
    let object = repo
        .revparse_single(rev)
        .with_context(|| format!("unknown revision `{rev}`"))?;
    let commit = object
        .peel_to_commit()
        .with_context(|| format!("`{rev}` is not a commit"))?;
    let mut out = String::new();
    out.push_str(&format!(
        "commit {}\nAuthor: {} <{}>\nDate: {}\n\n    {}\n\n",
        commit.id(),
        commit.author().name().unwrap_or("?"),
        commit.author().email().unwrap_or("?"),
        commit.time().seconds(),
        commit.summary().ok().flatten().unwrap_or(""),
    ));
    let tree = commit.tree()?;
    let parent_tree = commit.parent(0).ok().and_then(|p| p.tree().ok());
    let diff = repo.diff_tree_to_tree(parent_tree.as_ref(), Some(&tree), None)?;
    let mut patch = String::new();
    diff.print(DiffFormat::Patch, |_delta, _hunk, line| {
        push_diff_line(&mut patch, &line);
        true
    })?;
    out.push_str(&patch);
    let bounded = cap_text(&out, DEFAULT_MAX_OUTPUT_BYTES);
    Ok(bounded.text)
}

/// `git add <paths...>` via the `git2` index.
pub fn git_add(repo: &Repository, paths: &[String]) -> Result<String> {
    if paths.is_empty() {
        return Err(anyhow!("`git add` needs at least one path"));
    }
    let mut index = repo.index()?;
    for path in paths {
        index.add_path(Path::new(path))?;
    }
    index.write()?;
    Ok(format!("Staged {} path(s).\n", paths.len()))
}

/// `git commit -m <message>` via `git2` (signature from git config).
pub fn git_commit(repo: &Repository, message: &str) -> Result<String> {
    if message.trim().is_empty() {
        return Err(anyhow!("`git commit` needs a non-empty message"));
    }
    let mut index = repo.index()?;
    let tree_oid = index.write_tree()?;
    let tree = repo.find_tree(tree_oid)?;
    let signature = repo
        .signature()
        .context("no git identity configured (set user.name / user.email)")?;
    let parent = repo.head().ok().and_then(|h| h.peel_to_commit().ok());
    let parents: Vec<&git2::Commit> = parent.iter().collect();
    let oid = repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        message,
        &tree,
        &parents,
    )?;
    Ok(format!("Committed {}.\n", oid))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn init_repo() -> (TempDir, Repository) {
        let tmp = tempfile::tempdir().unwrap();
        let repo = Repository::init(tmp.path()).unwrap();
        let mut config = repo.config().unwrap();
        config.set_str("user.name", "Test").unwrap();
        config.set_str("user.email", "test@example.com").unwrap();
        (tmp, repo)
    }

    #[test]
    fn status_diff_log_branch_round_trip() {
        let (tmp, repo) = init_repo();
        std::fs::write(tmp.path().join("a.txt"), "one\n").unwrap();
        assert!(git_status(&repo).unwrap().contains("a.txt"));
        git_add(&repo, &["a.txt".to_string()]).unwrap();
        let oid_msg = git_commit(&repo, "first").unwrap();
        assert!(oid_msg.contains("Committed"));
        assert!(git_status(&repo).unwrap().contains("clean"));
        let log = git_log(&repo, 5).unwrap();
        assert!(log.contains("first"));
        let branches = git_branch(&repo).unwrap();
        assert!(branches.contains('*'));
        std::fs::write(tmp.path().join("a.txt"), "two\n").unwrap();
        let diff = git_diff(&repo, None, false).unwrap();
        assert!(diff.contains("-one"), "diff was:\n{diff}");
        assert!(diff.contains("+two"), "diff was:\n{diff}");
        let show = git_show(&repo, "HEAD").unwrap();
        assert!(show.contains("first"));
    }

    #[test]
    fn empty_repo_reports_cleanly() {
        let (_tmp, repo) = init_repo();
        assert!(git_log(&repo, 5).is_err() || git_log(&repo, 5).unwrap().contains("No commits"));
    }
}
