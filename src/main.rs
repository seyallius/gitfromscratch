//! main.rs - Entry point and CLI argument definitions for the git-from-scratch implementation.

use clap::{Parser, Subcommand};
use std::{fs, path::PathBuf};

pub(crate) mod command;
pub(crate) mod objects;

/// Top-level CLI arguments parsed by clap.
///
/// Every invocation must provide exactly one subcommand (e.g. `init`, `cat-file`).
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

/// All supported git sub-commands.
///
/// Each variant maps 1-to-1 to a module under `src/command/`.
/// New commands should be added here and dispatched in `main`.
#[derive(Subcommand, Debug)]
enum Command {
    /// Initialize a new git repository by creating the `.git` skeleton.
    Init,

    /// Print the contents (or metadata) of a git object by its hash.
    ///
    /// Equivalent to `git cat-file -p <hash>`.
    CatFile {
        /// Pretty-print the object contents. Currently, the only supported mode.
        #[clap(short = 'p')]
        pretty_print: bool,

        /// The 40-character hex SHA-1 hash of the object to inspect.
        object_hash: String,
    },

    /// Compute the SHA-1 hash of a file and optionally store it as a blob object.
    ///
    /// Equivalent to `git hash-object [-w] <file>`.
    HashObject {
        /// If set, write the blob object into `.git/objects` in addition to printing the hash.
        #[clap(short = 'w')]
        write: bool,

        /// Path to the file to hash.
        file_path: PathBuf,
    },

    /// List the contents of a tree object.
    ///
    /// Equivalent to `git ls-tree [--name-only] <tree-hash>`.
    LsTree {
        /// Print only file/directory names, omitting mode, type, and hash columns.
        #[clap(long)]
        name_only: bool,

        /// The 40-character hex SHA-1 hash of the tree object to list.
        tree_hash: String,
    },

    /// Recursively write the current working directory as a tree object.
    ///
    /// Equivalent to `git write-tree`. Walks the directory, creates blob objects for
    /// all files, and assembles them into nested tree objects, printing the root hash.
    WriteTree,

    /// Create a new commit object from a tree hash, optional parent, and message.
    ///
    /// Equivalent to `git commit-tree <tree-hash> -p <parent> -m <message>`.
    CommitTree {
        /// The commit message describing this snapshot.
        #[clap(short = 'm')]
        message: String,

        /// Optional parent commit hash to chain history. Omit for root commits.
        #[clap(short = 'p')]
        parent_hash: Option<String>,

        /// The 40-character hex SHA-1 hash of the tree object this commit points to.
        tree_hash: String,
    },
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    match args.command {
        Command::Init => {
            // Create the minimal `.git` directory structure that Git expects.
            fs::create_dir(".git")?;
            fs::create_dir(".git/objects")?;
            fs::create_dir(".git/refs")?;
            // Point HEAD at `main` — modern Git default branch name.
            fs::write(".git/HEAD", "ref: refs/heads/main\n")?;
            println!("Initialized git directory")
        }
        Command::CatFile {
            pretty_print,
            object_hash,
        } => command::cat_file::invoke(pretty_print, &object_hash)?,
        Command::HashObject { write, file_path } => {
            command::hash_object::invoke(write, &file_path)?
        }
        Command::LsTree {
            name_only,
            tree_hash,
        } => command::ls_tree::invoke(name_only, &tree_hash)?,
        Command::WriteTree => command::write_tree::invoke()?,
        Command::CommitTree {
            message,
            parent_hash,
            tree_hash,
        } => command::commit_tree::invoke(message, tree_hash, parent_hash)?,
    }

    Ok(())
}
