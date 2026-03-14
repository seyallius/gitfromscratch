//! ls_tree.rs - Implements `git ls-tree [--name-only] <hash>`: list tree object entries.

use crate::objects::{Kind, Object};
use anyhow::{anyhow, Context};
use std::{
    ffi::CStr,
    io,
    io::Write,
    io::{BufRead, Read},
};

/// Entry point for the `ls-tree` sub-command.
///
/// Parses a tree object from `.git/objects` and prints its entries to stdout.
/// Each tree entry has the binary layout:
/// ```text
/// "<mode> <name>\0<20-byte-raw-sha1>"
/// ```
/// We read entries in a loop until EOF, decoding each one and printing either
/// just the name (`--name-only`) or the full `<mode> <type> <hash>\t<name>` line.
///
/// # Note
/// Tree entries are stored in Git's custom sort order (see `write_tree.rs`), not
/// simple lexicographic order. We don't re-sort here — we trust the stored order.
pub(crate) fn invoke(name_only: bool, tree_hash: &str) -> anyhow::Result<()> {
    let mut object =
        Object::read(tree_hash).with_context(|| "failed to parse out tree object file")?;

    match object.kind {
        Kind::Tree => {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();

            let mut buf = Vec::new();

            // SHA-1 hashes are stored as raw 20 bytes (binary), not hex strings.
            const SHA_LEN: usize = 20;
            let mut hash_buf = [0; SHA_LEN];

            loop {
                buf.clear();

                // Read "<mode> <name>\0" — the null byte is the entry delimiter.
                let n = object
                    .reader
                    .read_until(0, &mut buf)
                    .with_context(|| "failed to read next tree object entry")?;

                if n == 0 {
                    break; // EOF — no more entries.
                }

                // Immediately after the null byte come the raw 20 bytes of the child hash.
                object
                    .reader
                    .read_exact(&mut hash_buf)
                    .with_context(|| "failed to read tree entry object hash")?;

                // `buf` still contains the null terminator, so CStr parsing is safe.
                let mode_and_name =
                    CStr::from_bytes_until_nul(&buf).with_context(|| "invalid tree entry")?;

                //TODO: replace with `split_once`: https://github.com/rust-lang/rust/issues/112811
                // Split on the single space between mode and name (e.g. "100644 README.md").
                let mut bits = mode_and_name.to_bytes().splitn(2, |&b| b == b' ');
                let mode = bits.next().expect("split always yields once");
                let name = bits
                    .next()
                    .ok_or_else(|| anyhow!("tree entry has no file name"))?;

                if name_only {
                    // --name-only: just print the file/directory name.
                    stdout
                        .write_all(name)
                        .with_context(|| "failed to write tree entry name to stdout")?;
                } else {
                    // Full format: "<mode> <type> <hash>\t<name>"
                    // We need to open the child object to determine its type (blob vs tree).
                    let mode = str::from_utf8(mode)
                        .with_context(|| "mode must be always a valid UTF-8")?;
                    let hash = hex::encode(&hash_buf);
                    let object = Object::read(&hash)
                        .with_context(|| format!("failed to read object hash: {hash}"))?;

                    // Note: real git uses a tab between hash and name, matching that here.
                    write!(stdout, "{mode:0>6} {} {hash}\t", object.kind)
                        .with_context(|| "failed to write tree entry meta to stdout")?;
                    stdout
                        .write_all(name)
                        .with_context(|| "failed to write tree entry name to stdout")?;
                }

                writeln!(stdout, "").with_context(|| "failed to write newline to stdout")?
            }
        }
        _ => anyhow::bail!(
            "object kind of kind: {} is not supported for ls",
            object.kind
        ),
    };

    Ok(())
}
