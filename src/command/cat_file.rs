//! cat_file.rs - Implements `git cat-file -p <hash>`: pretty-print a git object's content.

use crate::objects::{Kind, Object};
use anyhow::Context;
use std::io;

/// Entry point for the `cat-file` sub-command.
///
/// Reads the object identified by `object_hash` from `.git/objects` and streams
/// its raw content to stdout. Currently only blob objects are supported.
///
/// # Errors
/// - Returns an error if `pretty_print` is `false` (other modes not implemented).
/// - Returns an error if `object_hash` is not exactly 40 characters.
/// - Returns an error if the actual byte count differs from the declared size in the header.
pub(crate) fn invoke(pretty_print: bool, object_hash: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        pretty_print,
        "mode '-p' should be give and we don't support other modes."
    );
    anyhow::ensure!(
        object_hash.len() == 40,
        "object hash must be 40 characters long"
    );

    let mut object =
        Object::read(object_hash).with_context(|| "failed to parse out blob object file")?;

    match object.kind {
        Kind::Blob => {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();

            // Stream directly from the decompressed object reader to stdout —
            // no intermediate buffer needed, works for arbitrarily large blobs.
            let n = io::copy(&mut object.reader, &mut stdout)
                .with_context(|| "write .git/objects file to stdout")?;

            // Sanity-check: the number of bytes we actually read must match the
            // size declared in the object header, otherwise the object is corrupt.
            anyhow::ensure!(
                n == object.expected_size,
                ".git/objects was not expected size (expected: {} actual: {})",
                object.expected_size,
                n
            );
        }
        // Tree and Commit pretty-printing are not yet implemented.
        _ => anyhow::bail!("object kind of kind: {} is not supported", object.kind),
    };

    Ok(())
}
