use crate::objects::Object;
use anyhow::Context;
use std::{io, io::Write, path::Path};

pub(crate) fn invoke(write: bool, file_path: &Path) -> anyhow::Result<()> {
    let object =
        Object::blob_from_file(file_path).with_context(|| "failed to open blob input file")?;

    let hash = if write {
        object
            .write_to_objects()
            .with_context(|| "failed to stream file into blob")?
    } else {
        object
            .write(io::sink())
            .with_context(|| "failed to stream file into blob object")?
    };
    println!("{}", hex::encode(hash));

    Ok(())
}
