use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

pub(crate) mod command;
pub(crate) mod objects;

/// Application arguments.
#[derive(Parser, Debug)]
#[command(version, about, long_about = None)]
struct Args {
    #[command(subcommand)]
    command: Command,
}

/// Git sub commands (init, add, commit, push, etc.)
#[derive(Subcommand, Debug)]
enum Command {
    /// Initialize a new git repository.
    Init,

    /// Cat file contents in object.
    CatFile {
        #[clap(short = 'p')]
        pretty_print: bool,

        object_hash: String,
    },

    HashObject {
        #[clap(short = 'w')]
        write: bool,

        file_path: PathBuf,
    },

    LsTree {
        name_only: bool,
    },
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    match args.command {
        Command::Init => {
            fs::create_dir(".git")?;
            fs::create_dir(".git/objects")?;
            fs::create_dir(".git/refs")?;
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
        Command::LsTree { name_only } => command::ls_tree::invoke(name_only)?,
    }

    Ok(())
}
