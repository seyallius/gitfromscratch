//! hash_object.rs - Implements `git hash-object [-w] <file>`: hash a file as a blob object.

use crate::objects::Object;
use anyhow::Context;
use std::{io, path::Path};

/// Entry point for the `hash-object` sub-command.
///
/// Computes the SHA-1 hash of `file_path` as a Git blob object and prints it as a
/// 40-character hex string. If `write` is `true`, the blob is also persisted to
/// `.git/objects` so it can be referenced by future tree or commit objects.
///
/// # Note
/// When `write` is `false` we pass `io::sink()` as the writer so the zlib-compressed
/// bytes are discarded — we only care about the hash in that case.
pub(crate) fn invoke(write: bool, file_path: &Path) -> anyhow::Result<()> {
    let object =
        Object::blob_from_file(file_path).with_context(|| "failed to open blob input file")?;

    let hash = if write {
        // Persist the blob and return its hash.
        object
            .write_to_objects()
            .with_context(|| "failed to stream file into blob")?
    } else {
        // Compute the hash without writing anything to disk.
        object
            .write(io::sink())
            .with_context(|| "failed to stream file into blob object")?
    };

    println!("{}", hex::encode(hash));

    Ok(())
}
