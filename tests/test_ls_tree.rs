//! test_ls_tree.rs - Tests for `ls-tree [--name-only] <hash>`.

mod common;
use common::TestRepo;

/// Helper: use real git to write a tree for the current index and return its hash.
fn git_write_tree(repo: &TestRepo) -> String {
    let out = repo.run_git(&["write-tree"]);
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// `ls-tree --name-only` must match `git ls-tree --name-only`.
#[test]
fn test_ls_tree_name_only_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("a.txt", b"aaa");
    repo.write_file("b.txt", b"bbb");
    repo.write_file("c.txt", b"ccc");

    // Stage all files so git write-tree includes them.
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    repo.assert_same_stdout(
        &["ls-tree", "--name-only", &tree_hash],
        &["ls-tree", "--name-only", &tree_hash],
    );
}

/// `ls-tree --name-only` on a tree with a subdirectory must match git.
#[test]
fn test_ls_tree_with_subdirectory() {
    let repo = TestRepo::new();
    repo.write_file("root.txt", b"root");
    repo.write_file("sub/child.txt", b"child");

    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    repo.assert_same_stdout(
        &["ls-tree", "--name-only", &tree_hash],
        &["ls-tree", "--name-only", &tree_hash],
    );
}

/// Full `ls-tree` output (mode + type + hash + name) must match git.
#[test]
fn test_ls_tree_full_output_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("readme.md", b"# Hello");
    repo.write_file("src/main.rs", b"fn main() {}");

    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    repo.assert_same_stdout(&["ls-tree", &tree_hash], &["ls-tree", &tree_hash]);
}

/// `ls-tree` on a bad hash must fail.
#[test]
fn test_ls_tree_bad_hash_fails() {
    let repo = TestRepo::new();
    let ours = repo.run_ours(&["ls-tree", "--name-only", &"b".repeat(40)]);
    assert!(!ours.status.success());
}
