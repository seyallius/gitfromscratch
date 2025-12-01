use anyhow::Context;
use flate2::write::ZlibEncoder;
use flate2::Compression;
use sha1::{Digest, Sha1};
use std::fs;
use std::fs::File;
use std::io::Write;
use std::path::Path;

pub (crate) fn invoke(write: bool, file_path: &Path) -> anyhow::Result<()> {
    fn write_blob<W: Write>(file: &Path, writer: W) -> anyhow::Result<String> {
        let stat = fs::metadata(&file).with_context(|| {
            format!(
                "Failed to read metadata from {} - stat: {}",
                ".git/objects",
                file.display()
            )
        })?;

        let writer = ZlibEncoder::new(writer, Compression::default());
        let mut writer = HashWriter {
            writer,
            hasher: Sha1::new(),
        };
        write!(writer, "blob")?;
        write!(writer, "{}\0", stat.len())?;
        let mut file =
            File::open(file).with_context(|| format!("failed to open file {}", file.display()))?;
        std::io::copy(&mut file, &mut writer)
            .context("failed to copy file to encoder - stream file into blob")?;

        let _ = writer.writer.finish()?;
        let hash = writer.hasher.finalize();

        Ok(hex::encode(hash))
    }

    let hash = if write {
        let tmp = "temporary";
        let hash = write_blob(
            &file_path,
            File::create(tmp).context("failed to construct temporary file for blob")?,
        )?;
        fs::rename(tmp, format!(".git/objects/{}/{}", &hash[..2], &hash[2..]))
            .context("failed to move temporary file to object directory")?;
        hash
    } else {
        write_blob(&file_path, std::io::sink())?
    };
    println!("{}", hash);
    Ok(())
}

struct HashWriter<W> {
    writer: W,
    hasher: Sha1,
}

impl<W> Write for HashWriter<W>
where
    W: Write,
{
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        use sha1::digest::Digest;
        let n = self.writer.write(buf)?;
        Digest::update(&mut self.hasher, &buf[..n]);
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.writer.flush()
    }
}
