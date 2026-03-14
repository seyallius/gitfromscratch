//! commit_tree.rs - Implements `git commit-tree [-p <parent>] -m <message> <tree-hash>`: create a commit object.

use crate::objects::{Kind, Object};
use anyhow::Context;
use std::{fmt::Write, io::Cursor};

/// Entry point for the `commit-tree` sub-command.
///
/// Builds a commit object pointing at `tree_hash`, optionally chaining to a
/// `parent_hash`, and writes it to `.git/objects`. The 40-char hex hash of the
/// new commit is printed to stdout.
///
/// # Commit object format
/// ```text
/// tree <tree-hash>\n
/// parent <parent-hash>\n   (optional, omitted for root commits)
/// author <name> <email> <timestamp> <tz>\n
/// committer <name> <email> <timestamp> <tz>\n
/// \n
/// <message>\n
/// ```
pub(crate) fn invoke(
    message: String,
    tree_hash: String,
    parent_hash: Option<String>,
) -> anyhow::Result<()> {
    let mut commit = String::new();
    
    //note: the ?s here for write will never trigger as we're writing to String.
    writeln!(commit, "tree {tree_hash}")?;
    if let Some(parent_hash) = parent_hash {
        writeln!(commit, "parent {parent_hash}")?;
    }
    writeln!(
        commit,
        "author seyedali <seyed.ali.devl@gmail.com> 1773459733 +0330"
    )?; //todo: hardcoded
    writeln!(
        commit,
        "committer seyedali <seyed.ali.devl@gmail.com> 1773459733 +0330"
    )?; //todo: hardcoded
    writeln!(commit, "")?;
    writeln!(commit, "{message}")?;

    let object = Object {
        kind: Kind::Commit,
        expected_size: commit.len() as u64,
        reader: Cursor::new(commit),
    };
    let hash = object
        .write_to_objects()
        .with_context(|| "failed to write commit object")?;

    println!("{}", hex::encode(hash));

    Ok(())
}
