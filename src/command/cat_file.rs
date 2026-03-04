use anyhow::Context;
use flate2::read::ZlibDecoder;
use std::{
    ffi::CStr,
    fs::File,
    io,
    io::{BufRead, BufReader, Read},
};

// --------------------------------------------- Types ---------------------------------------------

enum Kind {
    Blob,
}

// --------------------------------------------- Public API ---------------------------------------------

pub(crate) fn invoke(pretty_print: bool, object_hash: &str) -> anyhow::Result<()> {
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
    let mut zlib = zlib.take(size);
    match kind {
        Kind::Blob => {
            let n = io::copy(&mut zlib, &mut buf)
                .with_context(|| "write .git/objects file to stdout")?;
            anyhow::ensure!(
                n == size,
                ".git/objects was not expected size (expected: {size} actual: {n})"
            );
        }
    };
    Ok(())
}
