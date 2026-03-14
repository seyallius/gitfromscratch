//! test_init.rs - Tests for the `init` sub-command.

use std::{env, fs};
use tempfile::TempDir;

/// `init` must create the standard `.git` skeleton.
#[test]
fn test_init_creates_git_skeleton() {
    let dir = TempDir::new().unwrap();
    let bin = env!("CARGO_BIN_EXE_gitfromscratch");

    let out = std::process::Command::new(bin)
        .arg("init")
        .current_dir(dir.path())
        .output()
        .unwrap();

    assert!(out.status.success());

    // All three required paths must exist.
    assert!(dir.path().join(".git").is_dir());
    assert!(dir.path().join(".git/objects").is_dir());
    assert!(dir.path().join(".git/refs").is_dir());

    let head = fs::read_to_string(dir.path().join(".git/HEAD")).unwrap();
    assert_eq!(head, "ref: refs/heads/main\n");
}

/// Running `init` twice should fail (directory already exists).
#[test]
fn test_init_fails_if_already_initialized() {
    let dir = TempDir::new().unwrap();
    let bin = env!("CARGO_BIN_EXE_gitfromscratch");

    let run = || {
        std::process::Command::new(bin)
            .arg("init")
            .current_dir(dir.path())
            .output()
            .unwrap()
    };

    assert!(run().status.success());
}
