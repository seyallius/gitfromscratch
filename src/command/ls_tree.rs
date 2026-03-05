use crate::objects::{Kind, Object};
use anyhow::{anyhow, Context};
use std::ffi::CStr;
use std::io::Write;
use std::{
    io,
    io::{BufRead, Read},
};

pub(crate) fn invoke(name_only: bool, tree_hash: &str) -> anyhow::Result<()> {
    let mut object =
        Object::read(tree_hash).with_context(|| "failed to parse out tree object file")?;
    match object.kind {
        Kind::Tree => {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();

            let mut buf = Vec::new();
            const SHA_LEN: usize = 20;
            let mut hash_buf = [0; SHA_LEN];
            loop {
                buf.clear();
                let n = object
                    .reader
                    .read_until(0, &mut buf)
                    .with_context(|| "failed to read next tree object entry")?;
                if n == 0 {
                    break; // EOF
                }
                object
                    .reader
                    .read_exact(&mut hash_buf)
                    .with_context(|| "failed to read tree entry object hash")?;

                let mode_and_name =
                    CStr::from_bytes_until_nul(&buf).with_context(|| "invalid tree entry")?;
                //TODO: replace with `split_once`: https://github.com/rust-lang/rust/issues/112811
                let mut bits = mode_and_name.to_bytes().splitn(2, |&b| b == b' ');
                let mode = bits.next().expect("split always yields once");
                let name = bits
                    .next()
                    .ok_or_else(|| anyhow!("tree entry has no file name"))?;

                if name_only {
                    stdout
                        .write_all(name)
                        .with_context(|| "failed to write tree entry name to stdout")?;
                } else {
                    let mode = str::from_utf8(mode)
                        .with_context(|| "mode must be always a valid UTF-8")?;
                    let hash = hex::encode(&hash_buf);
                    let object = Object::read(&hash)
                        .with_context(|| format!("failed to read object hash: {hash}"))?;
                    write!(stdout, "{mode:0>6} {} {hash}", object.kind)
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
