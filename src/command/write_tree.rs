use crate::objects::{Kind, Object, HASH_LEN};
use anyhow::Context;
use std::fs::File;
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::{fs, path::Path};
// --------------------------------------------- Public API ---------------------------------------------

pub(crate) fn invoke() -> anyhow::Result<()> {
    let Some(hash) =
        write_tree_for(Path::new(".")).with_context(|| "failed to construct root tree object")?
    else {
        anyhow::bail!("cannot write to empty tree");
    };

    println!("{}", hex::encode(hash));

    Ok(())
}

// --------------------------------------------- Private ---------------------------------------------

fn write_tree_for(path: &Path) -> anyhow::Result<Option<[u8; HASH_LEN]>> {
    let mut dir = fs::read_dir(path)
        .with_context(|| format!("failed to read directory {}", path.display()))?;
    let mut tree_object_buf = Vec::new();
    while let Some(entry) = dir.next() {
        let entry =
            entry.with_context(|| format!("invalid directory entry at {}", path.display()))?;

        let file_name = entry.file_name();
        if file_name == ".git" {
            continue;
        }
        let meta = entry
            .metadata()
            .with_context(|| "failed to read file metadata")?;
        let mode = if meta.is_dir() {
            "40000" // dir permission
        } else if meta.is_symlink() {
            "120000" // symlink permission
        } else if (meta.permissions().mode() & 0o111) != 0 {
            "100755" // executable file
        } else {
            "100644" // regular file
        };
        let path = entry.path();
        let hash = if meta.is_dir() {
            let Some(hash) = write_tree_for(&path)? else {
                // empty dir - skip same as git
                continue;
            };
            hash
        } else {
            let tmp = "temporary";
            let temp_file = File::create(tmp).with_context(|| {
                format!(
                    "failed to construct temporary file for blob {}",
                    path.display()
                )
            })?;
            let hash = Object::blob_from_file(&path)
                .with_context(|| "failed to read blob input file")?
                .write(temp_file)
                .with_context(|| "failed to stream file into blob")?;
            let hash_hex = hex::encode(hash);
            fs::create_dir_all(format!(".git/objects/{}/", &hash_hex[..2])).with_context(|| {
                format!(
                    "failed to create blob subdirectory of .git/objects {}",
                    path.display()
                )
            })?;
            fs::rename(
                tmp,
                format!(".git/objects/{}/{}", &hash_hex[..2], &hash_hex[2..]),
            )
            .with_context(|| "failed to move blob file into .git/objects")?;
            hash
        };

        tree_object_buf.extend(mode.as_bytes()); // mode
        tree_object_buf.push(b' '); // space separator
        tree_object_buf.extend(file_name.as_encoded_bytes()); // file name
        tree_object_buf.push(0); // null byte
        tree_object_buf.extend(hash); // 20 char hash
    }

    if tree_object_buf.is_empty() {
        Ok(None)
    } else {
        let object = Object {
            kind: Kind::Tree,
            expected_size: tree_object_buf.len() as u64,
            reader: Cursor::new(tree_object_buf),
        };
        let hash = object
            .write_to_objects()
            .with_context(|| "failed to write tree object")?;
        Ok(Some(hash))
    }
}
