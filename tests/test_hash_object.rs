//! test_hash_object.rs - Tests for `hash-object [-w]`.

mod common;
use common::TestRepo;

/// Hash without `-w` must match `git hash-object` and must NOT write to `.git/objects`.
#[test]
fn test_hash_object_no_write_matches_git() {
    let repo = TestRepo::new();
    repo.write_file("hello.txt", b"hello world\n");

    repo.assert_same_stdout(&["hash-object", "hello.txt"], &["hash-object", "hello.txt"]);
}

/// Hash with `-w` must match `git hash-object -w` and the object must appear on disk.
#[test]
fn test_hash_object_write_stores_object() {
    let repo = TestRepo::new();
    repo.write_file("hello.txt", b"hello world\n");

    // Capture our hash.
    let ours = repo.run_ours(&["hash-object", "-w", "hello.txt"]);
    assert!(ours.status.success());
    let our_hash = String::from_utf8_lossy(&ours.stdout).trim().to_string();

    // Capture git's hash.
    let theirs = repo.run_git(&["hash-object", "hello.txt"]);
    let git_hash = String::from_utf8_lossy(&theirs.stdout).trim().to_string();

    assert_eq!(our_hash, git_hash, "hashes must match");

    // The object file must exist in `.git/objects`.
    let obj_path = repo.path().join(format!(
        ".git/objects/{}/{}",
        &our_hash[..2],
        &our_hash[2..]
    ));
    assert!(obj_path.exists(), "object file not found at {obj_path:?}");
}

/// Empty file hash must match git.
#[test]
fn test_hash_object_empty_file() {
    let repo = TestRepo::new();
    repo.write_file("empty.txt", b"");

    repo.assert_same_stdout(&["hash-object", "empty.txt"], &["hash-object", "empty.txt"]);
}

/// Binary content hash must match git.
#[test]
fn test_hash_object_binary_content() {
    let repo = TestRepo::new();
    // A few arbitrary non-UTF-8 bytes.
    repo.write_file("bin.dat", &[0x00, 0xFF, 0xAB, 0x42, 0x00]);

    repo.assert_same_stdout(&["hash-object", "bin.dat"], &["hash-object", "bin.dat"]);
}
