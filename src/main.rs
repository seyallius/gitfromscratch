use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

pub(crate) mod command;

/// Git directories.
const GIT_DIR: &str = ".git";
const GIT_OBJECT_DIR: &str = ".git/objects";
const GIT_REF_DIR: &str = ".git/refs";
const GIT_HEAD: &str = ".git/HEAD";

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
}

fn main() -> anyhow::Result<()> {
    let args = Args::parse();

    match args.command {
        Command::Init => {
            fs::create_dir(GIT_DIR)?;
            fs::create_dir(format!("{GIT_OBJECT_DIR}"))?;
            fs::create_dir(format!("{GIT_REF_DIR}"))?;
            fs::write(format!("{GIT_HEAD}"), "ref: refs/heads/main\n")?;
            println!("Initialized git directory")
        }
        Command::CatFile {
            pretty_print,
            object_hash,
        } => command::cat_file::invoke(pretty_print, &object_hash)?,
        Command::HashObject { write, file_path } => {
            command::hash_object::invoke(write, &file_path)?
        }
    }

    Ok(())
}
