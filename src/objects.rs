//! objects.rs - Core Git object model: reading, writing, and hashing blob/tree/commit objects.

use anyhow::Context;
use flate2::{read::ZlibDecoder, write::ZlibEncoder, Compression};
use sha1::{Digest, Sha1};
use std::path::Path;
use std::{
    ffi::CStr,
    fmt::{Display, Formatter},
    fs,
    fs::File,
    io,
    io::{BufRead, BufReader, Read, Write},
};

// --------------------------------------------- Types ---------------------------------------------

/// Represents the type of a Git object stored in `.git/objects`.
///
/// Git uses three core object types to represent everything in a repository:
/// - `Blob`   → file contents
/// - `Tree`   → directory listing (names + modes + hashes)
/// - `Commit` → snapshot metadata (tree hash, author, message, etc.)
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    /// A raw file content object.
    Blob,
    /// A directory tree object containing references to blobs and other trees.
    Tree,
    /// A commit object pointing to a root tree and containing metadata.
    Commit,
}

impl Display for Kind {
    /// Formats the kind as the lowercase string Git uses in object headers (e.g. `"blob"`).
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Blob => write!(f, "blob"),
            Kind::Tree => write!(f, "tree"),
            Kind::Commit => write!(f, "commit"),
        }
    }
}

/// A Git object with its type, declared size, and a streaming reader over its content.
///
/// The generic `R` lets us use any `Read` source — a file, a zlib-decompressed stream,
/// an in-memory `Cursor`, etc. — without heap allocation or boxing.
///
/// # Git object format (on disk, after zlib decompression)
/// ```text
/// "<kind> <size>\0<raw content bytes>"
/// ```
pub(crate) struct Object<R> {
    /// The type of this object (blob, tree, or commit).
    pub(crate) kind: Kind,
    /// The byte length of the content as declared in the object header.
    /// Used to validate that we read exactly the right number of bytes.
    pub(crate) expected_size: u64,
    /// A reader that streams the raw (uncompressed, header-stripped) content.
    pub(crate) reader: R,
}

/// A writer that simultaneously compresses data with zlib and feeds it into a SHA-1 hasher.
///
/// This lets us compute the object hash and write the compressed file in a single pass,
/// which is exactly how Git does it internally.
struct HashWriter<W> {
    /// The underlying zlib-compressed writer (usually a `File`).
    writer: W,
    /// Running SHA-1 state; call `.finalize()` when done writing.
    hasher: Sha1,
}

/// The byte length of a raw (binary) SHA-1 hash.
/// Hex-encoded this becomes 40 characters.
pub(crate) const HASH_LEN: usize = 20;

// --------------------------------------------- Public API ---------------------------------------------

impl Object<()> {
    /// Constructs a blob `Object` from a file path without reading its contents yet.
    ///
    /// The file is opened and its size is read from metadata so we can write the
    /// correct `"blob <size>\0"` header later. The actual bytes are streamed lazily.
    pub(crate) fn blob_from_file(file: impl AsRef<Path>) -> anyhow::Result<Object<impl Read>> {
        let file = file.as_ref();
        let stat = fs::metadata(file).with_context(|| {
            format!(
                "Failed to read metadata from {} - stat: {}",
                ".git/objects",
                file.display()
            )
        })?;
        let file =
            File::open(file).with_context(|| format!("failed to open file {}", file.display()))?;

        Ok(Object {
            kind: Kind::Blob,
            expected_size: stat.len(),
            reader: file,
        })
    }

    /// Reads and parses a Git object from `.git/objects/<xx>/<38>` by its 40-char hex hash.
    ///
    /// Steps performed:
    /// 1. Open the loose object file.
    /// 2. Wrap it in a zlib decoder to decompress on the fly.
    /// 3. Read the null-terminated header (`"<kind> <size>\0"`).
    /// 4. Parse the kind and size from the header.
    /// 5. Return an `Object` whose reader is capped at `size` bytes to prevent over-reading.
    ///
    /// # Note
    /// The `.take(size)` guard also protects against zip-bomb style objects that claim
    /// a small size but decompress to gigabytes — we simply stop reading at the declared limit.
    ///
    //TODO: support shortest unique object hash
    pub(crate) fn read(hash: &str) -> anyhow::Result<Object<impl BufRead>> {
        let file = File::open(format!(".git/objects/{}/{}", &hash[..2], &hash[2..]))
            .with_context(|| "Failed to open .git/objects".to_string())?;

        let zlib = ZlibDecoder::new(file);
        let mut zlib = BufReader::new(zlib);
        let mut buf = Vec::new();

        // Read bytes up to and including the null terminator — that's the full header.
        zlib.read_until(0, &mut buf)
            .with_context(|| "Failed to read header from .git/objects".to_string())?;

        // Safety: we just read until the first `\0`, so there is exactly one nul at the end.
        let header = CStr::from_bytes_until_nul(&buf)
            .expect("there is only one nul and that is at the end - this should not fail");
        let header = header.to_str().with_context(|| "header is valid utf-8")?;

        let Some((kind, _)) = header.split_once(' ') else {
            anyhow::bail!(
                "corrupted .git/objects header doesn't start with a known known kind: '{header}'"
            )
        };

        let kind = match kind {
            "blob" => Kind::Blob,
            "tree" => Kind::Tree,
            "commit" => Kind::Commit,
            _ => anyhow::bail!("kind {kind} is not implemented yet"),
        };

        // Re-parse the size from the part after the kind prefix.
        // We strip the kind prefix (e.g. "blob ") to isolate the numeric size string.
        let Some(size) = header.strip_prefix(&format!("{kind} ")) else {
            anyhow::bail!("corrupted .git/objects header doesn't match kind '{kind}': '{header}'")
        };
        let size = size
            .parse::<u64>()
            .with_context(|| "failed to parse size: {size}")?;

        // note: this won't error if the decompressed file is too long, but will
        // avoid spamming stdout and be vulnerable to zipbomb
        let zlib = zlib.take(size);

        Ok(Object {
            kind,
            expected_size: size,
            reader: zlib,
        })
    }
}

impl<R> Object<R>
where
    R: Read,
{
    /// Writes this object in Git's loose-object format to `writer`, returning the SHA-1 hash.
    ///
    /// The on-disk format is:
    /// ```text
    /// zlib( "<kind> <size>\0<content bytes>" )
    /// ```
    /// The hash is computed over the *uncompressed* bytes (header + content), which is
    /// what Git uses as the object's identity / file name.
    pub(crate) fn write(mut self, writer: impl Write) -> anyhow::Result<[u8; HASH_LEN]> {
        let mut hash_writer = HashWriter {
            // Wrap the destination writer in zlib compression.
            writer: ZlibEncoder::new(writer, Compression::default()),
            hasher: Sha1::new(),
        };

        // Write the header: "<kind> <size>\0"
        write!(hash_writer, "{}", self.kind)?;
        write!(hash_writer, " ")?;
        write!(hash_writer, "{}", self.expected_size)?;
        write!(hash_writer, "\0")?;

        // Stream the content bytes through the hash+compress writer in one pass.
        io::copy(&mut self.reader, &mut hash_writer)
            .with_context(|| "failed to copy file to encoder - stream file into blob")?;

        // Flush and finalise the zlib stream (writes the zlib checksum trailer).
        let _ = hash_writer.writer.finish()?;

        // Finalise the SHA-1 and return the raw 20-byte digest.
        let hash = hash_writer.hasher.finalize();

        Ok(hash.into())
    }

    /// Writes this object to `.git/objects/<xx>/<38>`, creating the directory if needed.
    ///
    /// Uses a `"temporary"` staging file so the final rename is atomic — this mirrors
    /// how real Git avoids partial writes corrupting the object store.
    ///
    /// # Note
    /// The temporary file is written in the current working directory. In a production
    /// implementation you'd use `tempfile` crate or at least place it inside `.git/`.
    pub(crate) fn write_to_objects(self) -> anyhow::Result<[u8; HASH_LEN]> {
        let tmp = "temporary";
        let temp_file =
            File::create(tmp).with_context(|| "failed to construct temporary file for tree")?;

        let hash = self
            .write(temp_file)
            .with_context(|| "failed to stream tree object into tree object file")?;

        let hash_hex = hex::encode(hash);

        // Git shards objects into 256 subdirectories (first byte of hash) to avoid
        // filesystem performance issues with huge flat directories.
        fs::create_dir_all(format!(".git/objects/{}/", &hash_hex[..2]))
            .with_context(|| "failed to create tree subdirectory of .git/objects")?;

        // Atomic rename: the object either appears fully or not at all.
        fs::rename(
            tmp,
            format!(".git/objects/{}/{}", &hash_hex[..2], &hash_hex[2..]),
        )
        .with_context(|| "failed to move tree file into .git/objects")?;

        Ok(hash)
    }
}

// --------------------------------------------- Private ---------------------------------------------

impl<W> Write for HashWriter<W>
where
    W: Write,
{
    /// Writes `buf` to the inner zlib writer and updates the SHA-1 hasher with the same bytes.
    ///
    /// Only the bytes actually accepted by the writer (`n`) are hashed, keeping the two
    /// streams in sync even on short writes.
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.writer.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    /// Flushes the inner writer's buffer.
    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}
