//! common/mod.rs - Shared test helpers: temp repo setup, command runners, git comparison utils.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};
use tempfile::TempDir;

/// A temporary Git repository for integration testing.
///
/// Drops and cleans up the directory automatically when it goes out of scope.
pub struct TestRepo {
    /// The temp dir handle — must be kept alive for the duration of the test.
    pub dir: TempDir,
}

impl TestRepo {
    /// Creates a new temp directory and initializes it with `git init`.
    pub fn new() -> Self {
        let dir = TempDir::new().expect("failed to create temp dir");
        // Initialize with real git so we have a valid .git structure.
        let status = Command::new("git")
            .args(["init", "-b", "main"])
            .current_dir(dir.path())
            .output()
            .expect("git init failed");
        assert!(status.status.success(), "git init failed: {:?}", status);
        Self { dir }
    }

    /// Returns the path to the temp repo root.
    #[allow(dead_code)]
    pub fn path(&self) -> &Path {
        self.dir.path()
    }

    /// Writes a file relative to the repo root, creating parent dirs as needed.
    pub fn write_file(&self, rel_path: &str, content: &[u8]) -> PathBuf {
        let full = self.dir.path().join(rel_path);
        if let Some(parent) = full.parent() {
            fs::create_dir_all(parent).expect("failed to create dirs");
        }
        fs::write(&full, content).expect("failed to write file");
        full
    }

    /// Runs our binary (`cargo run --`) with the given args inside the temp repo.
    pub fn run_ours(&self, args: &[&str]) -> Output {
        // Use the binary built by cargo — CARGO_BIN_EXE_* is set during `cargo test`.
        let bin = env!("CARGO_BIN_EXE_gitfromscratch");
        Command::new(bin)
            .args(args)
            .current_dir(self.dir.path())
            .output()
            .expect("failed to run our binary")
    }

    /// Runs real `git` with the given args inside the temp repo.
    pub fn run_git(&self, args: &[&str]) -> Output {
        Command::new("git")
            .args(args)
            .current_dir(self.dir.path())
            .output()
            .expect("failed to run git")
    }

    /// Asserts that our binary's stdout matches real git's stdout exactly.
    #[allow(dead_code)]
    pub fn assert_same_stdout(&self, our_args: &[&str], git_args: &[&str]) {
        let ours = self.run_ours(our_args);
        let theirs = self.run_git(git_args);

        assert!(
            ours.status.success(),
            "our command failed:\nstderr: {}",
            String::from_utf8_lossy(&ours.stderr)
        );
        assert!(
            theirs.status.success(),
            "git command failed:\nstderr: {}",
            String::from_utf8_lossy(&theirs.stderr)
        );
        assert_eq!(
            String::from_utf8_lossy(&ours.stdout),
            String::from_utf8_lossy(&theirs.stdout),
            "stdout mismatch!\nours:   {:?}\ntheirs: {:?}",
            String::from_utf8_lossy(&ours.stdout),
            String::from_utf8_lossy(&theirs.stdout),
        );
    }
}
