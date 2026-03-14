//! test_cat_file.rs - Tests for `cat-file -p <hash>`.

mod common;
use common::TestRepo;

/// `cat-file -p` on a blob must reproduce the original file content exactly.
#[test]
fn test_cat_file_blob_content() {
    let repo = TestRepo::new();
    repo.write_file("hello.txt", b"hello world\n");

    // Use real git to store the blob so we have a known-good hash.
    let hash_out = repo.run_git(&["hash-object", "-w", "hello.txt"]);
    let hash = String::from_utf8_lossy(&hash_out.stdout).trim().to_string();

    // Our cat-file must reproduce the original bytes.
    let ours = repo.run_ours(&["cat-file", "-p", &hash]);
    assert!(ours.status.success());
    assert_eq!(ours.stdout, b"hello world\n");
}

/// `cat-file -p` output must match `git cat-file -p` byte-for-byte.
#[test]
fn test_cat_file_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("data.txt", b"line1\nline2\nline3\n");

    let hash_out = repo.run_git(&["hash-object", "-w", "data.txt"]);
    let hash = String::from_utf8_lossy(&hash_out.stdout).trim().to_string();

    repo.assert_same_stdout(&["cat-file", "-p", &hash], &["cat-file", "-p", &hash]);
}

/// `cat-file -p` on binary content must not corrupt bytes.
#[test]
fn test_cat_file_binary_roundtrip() {
    let content: Vec<u8> = (0u8..=255).collect();
    let repo = TestRepo::new();
    repo.write_file("bin.dat", &content);

    let hash_out = repo.run_git(&["hash-object", "-w", "bin.dat"]);
    let hash = String::from_utf8_lossy(&hash_out.stdout).trim().to_string();

    let ours = repo.run_ours(&["cat-file", "-p", &hash]);
    assert!(ours.status.success());
    assert_eq!(
        ours.stdout, content,
        "binary content must round-trip cleanly"
    );
}

/// `cat-file -p` with a bad hash must fail.
#[test]
fn test_cat_file_bad_hash_fails() {
    let repo = TestRepo::new();
    let ours = repo.run_ours(&["cat-file", "-p", &"a".repeat(40)]);
    assert!(!ours.status.success());
}
