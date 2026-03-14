//! test_commit_tree.rs - Tests for `commit-tree -m <message> [-p <parent>] <tree-hash>`.

mod common;
use common::TestRepo;

/// Helper: stage everything and return the tree hash from real git.
fn git_write_tree(repo: &TestRepo) -> String {
    let out = repo.run_git(&["write-tree"]);
    assert!(out.status.success());
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A root commit (no parent) must produce a valid commit object readable by `git cat-file -t`.
#[test]
fn test_commit_tree_root_commit_is_valid() {
    let repo = TestRepo::new();
    repo.write_file("hello.txt", b"hello world\n");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    let ours = repo.run_ours(&["commit-tree", &tree_hash, "-m", "initial commit"]);
    assert!(ours.status.success());
    let commit_hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    // Real git must recognise the object as a commit.
    let type_check = repo.run_git(&["cat-file", "-t", &commit_hash]);
    assert!(type_check.status.success());
    assert_eq!(
        String::from_utf8_lossy(&type_check.stdout).trim(),
        "commit",
        "written object must be a commit"
    );
}

/// The commit content must contain the correct tree hash line.
#[test]
fn test_commit_tree_contains_tree_hash() {
    let repo = TestRepo::new();
    repo.write_file("file.txt", b"content");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    let ours = repo.run_ours(&["commit-tree", &tree_hash, "-m", "test message"]);
    assert!(ours.status.success());
    let commit_hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    let content = repo.run_git(&["cat-file", "-p", &commit_hash]);
    assert!(content.status.success());
    let body = String::from_utf8_lossy(&content.stdout);

    assert!(
        body.contains(&format!("tree {tree_hash}")),
        "commit must reference the tree hash\ngot:\n{body}"
    );
}

/// The commit content must contain the message.
#[test]
fn test_commit_tree_contains_message() {
    let repo = TestRepo::new();
    repo.write_file("file.txt", b"content");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    let msg = "feat(objects): add commit-tree support";
    let ours = repo.run_ours(&["commit-tree", &tree_hash, "-m", msg]);
    assert!(ours.status.success());
    let commit_hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    let content = repo.run_git(&["cat-file", "-p", &commit_hash]);
    let body = String::from_utf8_lossy(&content.stdout);

    assert!(
        body.contains(msg),
        "commit must contain the message\ngot:\n{body}"
    );
}

/// A commit with `-p` must include a parent line.
#[test]
fn test_commit_tree_with_parent() {
    let repo = TestRepo::new();
    repo.write_file("a.txt", b"aaa");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    // Create the root commit first.
    let root = repo.run_ours(&["commit-tree", &tree_hash, "-m", "root"]);
    assert!(root.status.success());
    let parent_hash = String::from_utf8_lossy(&root.stdout).trim().to_string();

    // Create a child commit pointing at the same tree but with a parent.
    let child = repo.run_ours(&["commit-tree", &tree_hash, "-p", &parent_hash, "-m", "child"]);
    assert!(child.status.success());
    let child_hash = String::from_utf8_lossy(&child.stdout).trim().to_string();

    let content = repo.run_git(&["cat-file", "-p", &child_hash]);
    let body = String::from_utf8_lossy(&content.stdout);

    assert!(
        body.contains(&format!("parent {parent_hash}")),
        "child commit must reference the parent hash\ngot:\n{body}"
    );
}

/// A root commit (no `-p`) must NOT contain a parent line.
#[test]
fn test_commit_tree_root_has_no_parent_line() {
    let repo = TestRepo::new();
    repo.write_file("x.txt", b"x");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    let ours = repo.run_ours(&["commit-tree", &tree_hash, "-m", "no parent"]);
    assert!(ours.status.success());
    let commit_hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    let content = repo.run_git(&["cat-file", "-p", &commit_hash]);
    let body = String::from_utf8_lossy(&content.stdout);

    assert!(
        !body.contains("parent "),
        "root commit must not have a parent line\ngot:\n{body}"
    );
}

/// The output hash must be exactly 40 hex characters.
#[test]
fn test_commit_tree_output_is_40_hex_chars() {
    let repo = TestRepo::new();
    repo.write_file("f.txt", b"f");
    repo.run_git(&["add", "."]);
    let tree_hash = git_write_tree(&repo);

    let ours = repo.run_ours(&["commit-tree", &tree_hash, "-m", "hash length check"]);
    assert!(ours.status.success());
    let hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    assert_eq!(hash.len(), 40, "hash must be 40 chars, got: {hash}");
    assert!(
        hash.chars().all(|c| c.is_ascii_hexdigit()),
        "hash must be valid hex, got: {hash}"
    );
}
