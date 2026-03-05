use anyhow::Context;
use flate2::read::ZlibDecoder;
use std::fmt::{Display, Formatter};
use std::{
    ffi::CStr,
    fs::File,
    io::{BufRead, BufReader, Read},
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

// --------------------------------------------- Public API ---------------------------------------------

impl Object<()> {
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
