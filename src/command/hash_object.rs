use anyhow::Context;
use flate2::{write::ZlibEncoder, Compression};
use sha1::{Digest, Sha1};
use std::{fs, fs::File, io, io::Write, path::Path};

// --------------------------------------------- Types ---------------------------------------------

struct HashWriter<W> {
    writer: W,
    hasher: Sha1,
}

// --------------------------------------------- Public API ---------------------------------------------

pub(crate) fn invoke(write: bool, file_path: &Path) -> anyhow::Result<()> {
    fn write_blob<W>(file: &Path, writer: W) -> anyhow::Result<String>
    where
        W: Write,
    {
        let stat = fs::metadata(&file).with_context(|| {
            format!(
                "Failed to read metadata from {} - stat: {}",
                ".git/objects",
                file.display()
            )
        })?;

        let mut hash_writer = HashWriter {
            writer: ZlibEncoder::new(writer, Compression::default()),
            hasher: Sha1::new(),
        };
        write!(hash_writer, "blob")?;
        write!(hash_writer, "{}", stat.len())?;
        write!(hash_writer, "\0")?;

        let mut file =
            File::open(&file).with_context(|| format!("failed to open file {}", file.display()))?;
        io::copy(&mut file, &mut hash_writer)
            .with_context(|| "failed to copy file to encoder - stream file into blob")?;

        let _ = hash_writer.writer.finish()?;
        let hash = hash_writer.hasher.finalize();

        Ok(hex::encode(hash))
    }

    let hash = if write {
        let tmp = "temporary";
        let tmp_writer =
            File::create(tmp).with_context(|| "failed to construct temporary file for blob")?;
        let hash = write_blob(&file_path, tmp_writer)?;
        fs::create_dir_all(format!(".git/objects/{}", &hash[..2]))
            .with_context(|| "failed to create subdir of .git/objects")?;
        fs::rename(tmp, format!(".git/objects/{}/{}", &hash[..2], &hash[2..]))
            .with_context(|| "failed to move temporary file to object directory")?;
        hash
    } else {
        write_blob(&file_path, io::sink())?
    };
    println!("{}", hash);

    Ok(())
}

// --------------------------------------------- Private ---------------------------------------------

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
