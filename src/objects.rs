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

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Blob,
    Tree,
    Commit,
}

impl Display for Kind {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        match self {
            Kind::Blob => write!(f, "blob"),
            Kind::Tree => write!(f, "tree"),
            Kind::Commit => write!(f, "commit"),
        }
    }
}

pub(crate) struct Object<R> {
    pub(crate) kind: Kind,
    pub(crate) expected_size: u64,
    pub(crate) reader: R,
}

struct HashWriter<W> {
    writer: W,
    hasher: Sha1,
}

pub(crate) const HASH_LEN: usize = 20;

// --------------------------------------------- Public API ---------------------------------------------

impl Object<()> {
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

    pub(crate) fn read(hash: &str) -> anyhow::Result<Object<impl BufRead>> {
        //TODO: support shortest unique object hash
        let file = File::open(format!(".git/objects/{}/{}", &hash[..2], &hash[2..]))
            .with_context(|| "Failed to open .git/objects".to_string())?;

        let zlib = ZlibDecoder::new(file);
        let mut zlib = BufReader::new(zlib);
        let mut buf = Vec::new();
        zlib.read_until(0, &mut buf)
            .with_context(|| "Failed to read header from .git/objects".to_string())?;
        let header = CStr::from_bytes_until_nul(&buf)
            .expect("there is only one nul and that is at the end - this should not fail");
        let header = header.to_str().with_context(|| "header is valid utf-8")?;

        let Some((kind, _)) = header.split_once(' ') else {
            anyhow::bail!(
                "corrupted .git/objects! header doesn't start with a known known kind: '{header}'"
            )
        };

        let kind = match kind {
            "blob" => Kind::Blob,
            "tree" => Kind::Tree,
            "commit" => Kind::Commit,
            _ => anyhow::bail!("kind {kind} is not implemented yet"),
        };

        let Some(size) = header.strip_prefix("blob ") else {
            anyhow::bail!("corrupted .git/objects! header doesn't start with 'blob ': '{header}'")
        };
        let size = size
            .parse::<u64>()
            .with_context(|| "failed to parse size: {size}")?;

        //note: this won't error if the decompressed file is too long, but will
        // avoid spamming stdout and be vulnerable to zipbomb
        let zlib = zlib.take(size);

        Ok(Object {
            kind,
            expected_size: size,
            reader: zlib,
        })
    }
}

// --------------------------------------------- Private ---------------------------------------------

impl<R> Object<R>
where
    R: Read,
{
    pub(crate) fn write(mut self, writer: impl Write) -> anyhow::Result<[u8; HASH_LEN]> {
        let mut hash_writer = HashWriter {
            writer: ZlibEncoder::new(writer, Compression::default()),
            hasher: Sha1::new(),
        };
        write!(hash_writer, "{}", self.kind)?;
        write!(hash_writer, "{}", self.expected_size)?;
        write!(hash_writer, "\0")?;

        io::copy(&mut self.reader, &mut hash_writer)
            .with_context(|| "failed to copy file to encoder - stream file into blob")?;

        let _ = hash_writer.writer.finish()?;
        let hash = hash_writer.hasher.finalize();

        Ok(hash.into())
    }

    pub(crate) fn write_to_objects(self) -> anyhow::Result<[u8; HASH_LEN]> {
        let tmp = "temporary";
        let temp_file =
            File::create(tmp).with_context(|| "failed to construct temporary file for tree")?;
        let hash = self
            .write(temp_file)
            .with_context(|| "failed to stream tree object into tree object file")?;
        let hash_hex = hex::encode(hash);
        fs::create_dir_all(format!(".git/objects/{}/", &hash_hex[..2]))
            .with_context(|| "failed to create tree subdirectory of .git/objects")?;
        fs::rename(
            tmp,
            format!(".git/objects/{}/{}", &hash_hex[..2], &hash_hex[2..]),
        )
        .with_context(|| "failed to move tree file into .git/objects")?;

        Ok(hash)
    }
}

impl<W> Write for HashWriter<W>
where
    W: Write,
{
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.writer.write(buf)?;
        self.hasher.update(&buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.writer.flush()
    }
}
