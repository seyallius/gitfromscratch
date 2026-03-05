use crate::objects::{Kind, Object};
use anyhow::Context;
use std::io;

pub(crate) fn invoke(pretty_print: bool, object_hash: &str) -> anyhow::Result<()> {
    anyhow::ensure!(
        pretty_print,
        "mode '-p' should be give and we don't support other modes."
    );
    anyhow::ensure!(
        object_hash.len() == 40,
        "object hash must be 40 characters long"
    );

    let mut object = Object::read(object_hash).with_context(|| "failed to parse out blob object file")?;
    match object.kind {
        Kind::Blob => {
            let stdout = io::stdout();
            let mut stdout = stdout.lock();
            let n = io::copy(&mut object.reader, &mut stdout)
                .with_context(|| "write .git/objects file to stdout")?;
            anyhow::ensure!(
                n == object.expected_size,
                ".git/objects was not expected size (expected: {} actual: {})",
                object.expected_size,
                n
            );
        }
        _ => anyhow::bail!("object kind of kind: {} is not supported", object.kind),
    };

    Ok(())
}
