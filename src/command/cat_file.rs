use anyhow::Context;
use flate2::read::ZlibDecoder;
use std::ffi::CStr;
use std::fs::File;
use std::io::{BufRead, BufReader, Read};

enum Kind {
    Blob,
}

pub (crate) fn invoke(pretty_print: bool, object_hash: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        pretty_print,
        "mode '-p' should be give and we don't support other modes."
    );
    anyhow::ensure!(
        object_hash.len() == 40,
        "object hash must be 40 characters long"
    );
    //TODO: support shortest unique object hash
    let file = File::open(format!(
        ".git/objects/{}/{}",
        &object_hash[..2],
        &object_hash[2..]
    ))
    .context("Failed to open .git/objects".to_string())?;

    let zlib = ZlibDecoder::new(file);
    let mut zlib = BufReader::new(zlib);
    let mut buf = Vec::new();
    zlib.read_until(0, &mut buf)
        .context("Failed to read header from .git/objects".to_string())?;
    let header = CStr::from_bytes_until_nul(&buf)
        .expect("there is only one nul and that is at the end - this should not fail");
    let header = header.to_str().context("header is valid utf-8")?;

    let Some((kind, _)) = header.split_once(' ') else {
        anyhow::bail!(
            "corrupted .git/objects! header doesn't start with a known known kind: '{header}'"
        )
    };

    let kind = match kind {
        "blob" => Kind::Blob,
        _ => anyhow::bail!("kind {kind} is not implemented yet"),
    };

    let Some(size) = header.strip_prefix("blob ") else {
        anyhow::bail!("corrupted .git/objects! header doesn't start with 'blob ': '{header}'")
    };
    let size = size
        .parse::<u64>()
        .context("failed to parse size: {size}")?;

    let mut zlib = LimitReader {
        reader: zlib,
        limit: size as usize,
    };

    match kind {
        Kind::Blob => {
            let n =
                std::io::copy(&mut zlib, &mut buf).context("write .git/objects file to stdout")?;
            anyhow::ensure!(
                n == size,
                ".git/objects was not expected size (expected: {size} actual: {n}"
            );
        }
    };
    Ok(())
}

struct LimitReader<R> {
    reader: R,
    limit: usize,
}

impl<R> Read for LimitReader<R>
where
    R: Read,
{
    fn read(&mut self, mut buf: &mut [u8]) -> std::io::Result<usize> {
        if buf.len() > self.limit {
            buf = &mut buf[..self.limit + 1];
        }
        let n = self.reader.read(buf)?;
        if n > self.limit {
            return Err(std::io::Error::new(
                std::io::ErrorKind::Other,
                "limit exceeded",
            ));
        }
        self.limit -= n;
        Ok(n)
    }
}
