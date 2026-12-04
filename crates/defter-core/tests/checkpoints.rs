//! Integration tests for slice 1.10 checkpoints / rewind, through the
//! public `CheckpointStore` API only — the same surface the CLI uses.

use std::io::Write as _;
use std::path::{Path, PathBuf};

use defter_core::safety::{CheckpointStore, RewindMode, is_checkpoint_ref, refuse_push_of_ref};
use tempfile::TempDir;

fn write(path: &Path, contents: &str) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("create parent");
    }
    let mut file = std::fs::File::create(path).expect("create file");
    file.write_all(contents.as_bytes()).expect("write file");
}

fn tree_contents(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(current) = stack.pop() {
        for entry in std::fs::read_dir(&current).expect("read dir") {
            let entry = entry.expect("dir entry");
            let path = entry.path();
            if path.is_dir() {
                stack.push(path);
            } else {
                out.push((
                    path.strip_prefix(dir).expect("strip prefix").to_path_buf(),
                    std::fs::read(&path).expect("read file"),
                ));
            }
        }
    }
    out.sort();
    out
}

fn fixture_tree(tmp: &TempDir) -> PathBuf {
    let tree = tmp.path().join("work");
    write(&tree.join("src/main.rs"), "fn main() {}\n");
    write(&tree.join("notes.txt"), "original notes\n");
    tree
}

#[test]
fn per_turn_checkpoints_accumulate_and_rewind_to_any_turn() {
    let tmp = tempfile::tempdir().unwrap();
    let tree = fixture_tree(&tmp);
    let store = CheckpointStore::new(tmp.path().join("checkpoints")).unwrap();

    let first = store.create("sess-1", 0, 1, &tree).unwrap();
    write(&tree.join("notes.txt"), "turn one notes\n");
    let second = store.create("sess-1", 1, 2, &tree).unwrap();
    assert_ne!(first.id, second.id);

    let listed = store.list("sess-1").unwrap();
    assert_eq!(listed.len(), 2);
    assert_eq!(listed[0].turn_index, 0);
    assert_eq!(listed[1].turn_index, 1);

    // Rewind to the first turn restores the original notes.
    write(&tree.join("notes.txt"), "turn two notes\n");
    store
        .rewind(&first.id, RewindMode::RevertFiles, &[])
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(tree.join("notes.txt")).unwrap(),
        "original notes\n"
    );
    // And the second turn is still rewindable afterwards.
    store
        .rewind(&second.id, RewindMode::RevertFiles, &[])
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(tree.join("notes.txt")).unwrap(),
        "turn one notes\n"
    );
}

#[test]
fn rewind_failure_is_error() {
    let tmp = tempfile::tempdir().unwrap();
    let tree = fixture_tree(&tmp);
    let store = CheckpointStore::new(tmp.path().join("checkpoints")).unwrap();
    let checkpoint = store.create("sess-1", 0, 1, &tree).unwrap();

    // Unknown checkpoint id.
    let err = store
        .rewind("no-such-checkpoint", RewindMode::RevertFiles, &[])
        .expect_err("unknown checkpoint must fail");
    assert!(err.to_string().contains("not found"), "{err}");

    // Unknown rewind mode string.
    assert!(RewindMode::parse("partial").is_err());
    assert_eq!(
        RewindMode::parse("revert-files").unwrap(),
        RewindMode::RevertFiles
    );
    assert_eq!(
        RewindMode::parse("keep-files").unwrap(),
        RewindMode::KeepFiles
    );

    // Corrupt the stored snapshot, then rewind: error, tree untouched.
    let entries = store.root().join(&checkpoint.id).join("entries");
    std::fs::remove_dir_all(entries.join("0")).unwrap();
    write(&tree.join("notes.txt"), "mutated after checkpoint\n");
    let err = store
        .rewind(&checkpoint.id, RewindMode::RevertFiles, &[])
        .expect_err("incomplete checkpoint must fail, never Ok-partial");
    assert!(err.to_string().contains("incomplete"), "{err}");
    assert_eq!(
        std::fs::read_to_string(tree.join("notes.txt")).unwrap(),
        "mutated after checkpoint\n"
    );

    // A failed rewind leaves the checkpoint itself listed and usable
    // for keep-files (which needs no snapshot).
    assert_eq!(store.list("sess-1").unwrap().len(), 1);
    let outcome = store
        .rewind(&checkpoint.id, RewindMode::KeepFiles, &[])
        .unwrap();
    assert_eq!(outcome.files_restored, 0);
}

#[test]
fn byte_identical_restore_after_heavy_mutation() {
    let tmp = tempfile::tempdir().unwrap();
    let tree = fixture_tree(&tmp);
    write(&tree.join("data.bin"), "binary-ish \u{0} bytes\n");
    let before = tree_contents(&tree);
    let store = CheckpointStore::new(tmp.path().join("checkpoints")).unwrap();
    let checkpoint = store.create("sess-1", 0, 1, &tree).unwrap();

    // Heavy mutation: corrupt, delete, add, add a whole subtree.
    write(&tree.join("src/main.rs"), "fn main() { panic!() }\n");
    std::fs::remove_file(tree.join("notes.txt")).unwrap();
    write(&tree.join("new.txt"), "added\n");
    write(&tree.join("deep/nested/file.txt"), "nested\n");

    store
        .rewind(&checkpoint.id, RewindMode::RevertFiles, &[])
        .unwrap();
    assert_eq!(tree_contents(&tree), before);
}

#[test]
fn checkpoint_ref_push_is_refused() {
    assert!(is_checkpoint_ref("refs/defter/checkpoints/abc"));
    assert!(!is_checkpoint_ref("refs/heads/main"));
    assert!(refuse_push_of_ref(&["origin".into(), "main".into()]).is_ok());
    assert!(refuse_push_of_ref(&["origin".into(), "refs/defter/checkpoints/abc".into()]).is_err());
}
