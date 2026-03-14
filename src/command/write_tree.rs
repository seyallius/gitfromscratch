//! write_tree.rs - Implements `git write-tree`: recursively snapshot the working directory as tree objects.

use crate::objects::{Kind, Object, HASH_LEN};
use anyhow::Context;
use std::{
    cmp,
    cmp::Ordering,
    collections::HashSet,
    fs,
    fs::{File, Metadata},
    io::{BufRead, BufReader, Cursor},
    os::unix::fs::PermissionsExt,
    path::Path,
};

// --------------------------------------------- Public API ---------------------------------------------

/// Entry point for the `write-tree` sub-command.
///
/// Recursively walks `.` (the current working directory), creates blob objects for
/// every file, assembles them into tree objects bottom-up, and prints the root tree hash.
///
/// Bails if the directory is empty — Git also refuses to write an empty root tree.
pub(crate) fn invoke() -> anyhow::Result<()> {
    let Some(hash) = write_tree_for(Path::new("."), &load_gitignore(Path::new(".gitignore")))
        .with_context(|| "failed to construct root tree object")?
    else {
        anyhow::bail!("cannot write to empty tree");
    };

    println!("{}", hex::encode(hash));

    Ok(())
}

// --------------------------------------------- Private Helper Functions ---------------------------------------------

/// Reads `.gitignore` and returns a set of patterns to skip.
///
/// Only handles simple name-based entries (no globs, no negations).
/// Missing file is silently ignored — not every repo has one.
fn load_gitignore(path: &Path) -> HashSet<String> {
    let Ok(file) = File::open(path) else {
        return HashSet::new();
    };

    BufReader::new(file)
        .lines()
        .filter_map(|l| l.ok())
        .map(|l| l.trim().to_string())
        // skip blank lines and comments
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        // strip trailing slashes so "target/" matches the dir name "target"
        .map(|l| l.trim_end_matches('/').to_string())
        .collect()
}

/// Returns true if this directory entry should be skipped.
fn is_ignored(file_name: &std::ffi::OsStr, ignore: &HashSet<String>) -> bool {
    file_name
        .to_str()
        .map(|name| ignore.contains(name))
        .unwrap_or(false)
}

/// Recursively builds a Git tree object for the directory at `path`.
///
/// Returns `None` if the directory is empty (or contains only `.git`), mirroring
/// Git's behavior of silently skipping empty directories.
///
/// # Algorithm
/// 1. Read all directory entries.
/// 2. Sort them using Git's custom comparator (see inline comments).
/// 3. For each entry:
///    - Skip `.git` and contents included in `.gitignore` entirely.
///    - Recurse into subdirectories; skip them if they produce no tree (empty).
///    - For files, write a blob object and record its hash.
/// 4. Serialize all entries into the tree object binary format and write it.
///
/// # Tree entry binary format
/// ```text
/// "<mode> <name>\0<20-byte-raw-sha1>"
/// ```
fn write_tree_for(path: &Path, ignore: &HashSet<String>) -> anyhow::Result<Option<[u8; HASH_LEN]>> {
    let mut dir = fs::read_dir(path)
        .with_context(|| format!("failed to read directory {}", path.display()))?;

    let mut sorted_entries = Vec::new();
    while let Some(entry) = dir.next() {
        let entry =
            entry.with_context(|| format!("invalid directory entry at {}", path.display()))?;
        let file_name = entry.file_name();

        // Skip .git and anything listed in .gitignore
        if file_name == ".git" || is_ignored(&file_name, ignore) {
            continue;
        }

        let meta = entry
            .metadata()
            .with_context(|| "failed to read file metadata")?;
        sorted_entries.push((entry, file_name, meta));
    }

    //note: Git does NOT sort entries with a plain lexicographic comparator.
    // Directories are compared as if they had a trailing `/`, which affects
    // their position relative to files that share a common prefix.
    // Reference: https://github.com/git/git/blob/e09f1254c54329773904fe25d7c545a1fb4fa920/tree.c#L99
    sorted_entries.sort_unstable_by(|entry_a, entry_b| {
        let a_bytes = &entry_a.1;
        let a_bytes = a_bytes.as_encoded_bytes();

        let b_bytes = &entry_b.1;
        let b_bytes = b_bytes.as_encoded_bytes();

        //note: git has a weird rule on name comparison
        // https://github.com/git/git/blob/e09f1254c54329773904fe25d7c545a1fb4fa920/tree.c#L99
        let common_len = cmp::min(a_bytes.len(), b_bytes.len());
        match a_bytes[..common_len].cmp(&b_bytes[..common_len]) {
            Ordering::Equal => {}
            ordering => return ordering,
        }

        // Names share a common prefix — the tiebreaker is the "virtual" character
        // after the shorter name: `/` for directories, nothing (None) for files.
        if a_bytes.len() == b_bytes.len() {
            return Ordering::Equal;
        }

        /// Returns the byte at `len` in `bytes`, or `b'/'` if the entry is a directory,
        /// and we've reached the end of its name (the virtual trailing slash).
        fn character(bytes: &[u8], len: usize, metadata: Metadata) -> Option<u8> {
            if let Some(c) = bytes.get(len) {
                Some(*c)
            } else if metadata.is_dir() {
                Some(b'/')
            } else {
                None // files have no virtual trailing character
            }
        }

        let c1 = character(a_bytes, common_len, entry_a.2.clone());
        let c2 = character(b_bytes, common_len, entry_b.2.clone());

        c1.cmp(&c2)
    });

    let mut tree_object_buf = Vec::new();
    for (entry, file_name, meta) in sorted_entries {
        // Git mode strings encode both the file type and Unix permission bits.
        let mode = if meta.is_dir() {
            "40000" // directory (no permission bits for trees)
        } else if meta.is_symlink() {
            "120000" // symbolic link
        } else if (meta.permissions().mode() & 0o111) != 0 {
            "100755" // regular executable file
        } else {
            "100644" // regular non-executable file
        };

        let path = entry.path();

        let hash = if meta.is_dir() {
            // Recurse: build the subtree first, then use its hash in this entry.
            let Some(hash) = write_tree_for(&path, &load_gitignore(Path::new(".gitignore")))?
            else {
                // empty dir - skip same as git
                continue;
            };
            hash
        } else {
            // Write the file as a blob object and capture its hash.
            // We stage to a temp file first so the final rename into `.git/objects` is atomic.
            let tmp = "temporary";
            let temp_file = File::create(tmp).with_context(|| {
                format!(
                    "failed to construct temporary file for blob {}",
                    path.display()
                )
            })?;
            let hash = Object::blob_from_file(&path)
                .with_context(|| "failed to read blob input file")?
                .write(temp_file)
                .with_context(|| "failed to stream file into blob")?;
            let hash_hex = hex::encode(hash);

            // Shard into a two-character prefix subdirectory, same as `write_to_objects`.
            fs::create_dir_all(format!(".git/objects/{}/", &hash_hex[..2])).with_context(|| {
                format!(
                    "failed to create blob subdirectory of .git/objects {}",
                    path.display()
                )
            })?;
            fs::rename(
                tmp,
                format!(".git/objects/{}/{}", &hash_hex[..2], &hash_hex[2..]),
            )
            .with_context(|| "failed to move blob file into .git/objects")?;
            hash
        };

        // Serialize this entry into the tree buffer.
        // Format: "<mode> <name>\0<20-byte-raw-hash>"
        tree_object_buf.extend(mode.as_bytes()); // mode
        tree_object_buf.push(b' '); // space separator
        tree_object_buf.extend(file_name.as_encoded_bytes()); // file name
        tree_object_buf.push(0); // null byte terminator
        tree_object_buf.extend(hash); // 20-byte raw SHA-1
    }

    if tree_object_buf.is_empty() {
        Ok(None)
    } else {
        // Wrap the serialized entries in an Object and persist it to `.git/objects`.
        let object = Object {
            kind: Kind::Tree,
            expected_size: tree_object_buf.len() as u64,
            // Cursor<Vec<u8>> implements Read, so we can stream it through the writer.
            reader: Cursor::new(tree_object_buf),
        };
        let hash = object
            .write_to_objects()
            .with_context(|| "failed to write tree object")?;
        Ok(Some(hash))
    }
}
