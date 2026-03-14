//! test_write_tree.rs - Tests for `write-tree`: our hash must equal `git write-tree`.

mod common;
use common::TestRepo;

/// The root hash from our `write-tree` must exactly match `git write-tree`.
#[test]
fn test_write_tree_single_file_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("hello.txt", b"hello world\n");

    // Stage with real git so both sides see the same working tree.
    repo.run_git(&["add", "."]);

    repo.assert_same_stdout(&["write-tree"], &["write-tree"]);
}

/// Multiple files at root level.
#[test]
fn test_write_tree_multiple_files_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("a.txt", b"aaa");
    repo.write_file("b.txt", b"bbb");
    repo.write_file("c.txt", b"ccc");

    repo.run_git(&["add", "."]);
    repo.assert_same_stdout(&["write-tree"], &["write-tree"]);
}

/// Nested subdirectories must produce the same hash.
#[test]
fn test_write_tree_nested_dirs_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("src/main.rs", b"fn main() {}");
    repo.write_file("src/lib.rs", b"pub fn hello() {}");
    repo.write_file("README.md", b"# Project");

    repo.run_git(&["add", "."]);
    repo.assert_same_stdout(&["write-tree"], &["write-tree"]);
}

/// Files whose names share a common prefix with a directory (tests Git's sort order).
#[test]
fn test_write_tree_sort_order_dir_vs_file_prefix() {
    let repo = TestRepo::new();
    // "foo" (file) vs "foo-bar" (file) vs "foo/" (dir) — tricky sort case.
    repo.write_file("foo", b"file foo");
    repo.write_file("foo-bar", b"file foo-bar");
    repo.write_file("foo_dir/baz.txt", b"inside foo_dir");

    repo.run_git(&["add", "."]);
    repo.assert_same_stdout(&["write-tree"], &["write-tree"]);
}

/// Deeply nested tree must match git.
#[test]
fn test_write_tree_deep_nesting() {
    let repo = TestRepo::new();
    repo.write_file("a/b/c/d/deep.txt", b"deep content");
    repo.write_file("a/b/sibling.txt", b"sibling");
    repo.write_file("top.txt", b"top");

    repo.run_git(&["add", "."]);
    repo.assert_same_stdout(&["write-tree"], &["write-tree"]);
}

/// After `write-tree`, the produced hash must be readable by `git cat-file -t`
/// and report `tree`.
#[test]
fn test_write_tree_object_is_valid_tree() {
    let repo = TestRepo::new();
    repo.write_file("file.txt", b"content");
    repo.run_git(&["add", "."]);

    let ours = repo.run_ours(&["write-tree"]);
    assert!(ours.status.success());
    let hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    // Ask real git to verify the object type.
    let type_check = repo.run_git(&["cat-file", "-t", &hash]);
    assert!(type_check.status.success());
    assert_eq!(
        String::from_utf8_lossy(&type_check.stdout).trim(),
        "tree",
        "written object must be a tree"
    );
}

/// Empty repo (no files) must fail — git also refuses to write an empty root tree.
#[test]
fn test_write_tree_empty_dir_fails() {
    let repo = TestRepo::new();
    let ours = repo.run_ours(&["write-tree"]);
    assert!(!ours.status.success());
}
