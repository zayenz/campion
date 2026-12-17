use std::fs;
use std::io::{self, BufWriter, Write};
use std::path::{Path, PathBuf};

use tempfile::NamedTempFile;

/// Writes a model and proof beside their destinations. A failed solve or flush
/// leaves both destinations untouched. Each final rename is atomic on its own.
pub fn write_files<T, E: From<io::Error>>(
    model: &Path,
    proof: &Path,
    solve: impl FnOnce(&mut dyn Write, &mut dyn Write) -> Result<T, E>,
) -> Result<T, E> {
    let model = destination(model)?;
    let proof = destination(proof)?;
    if model == proof {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "the model and the proof need different files",
        )
        .into());
    }
    let mut opb = temporary(&model)?;
    let mut pbp = temporary(&proof)?;
    let result = {
        let mut model_writer = BufWriter::new(&mut opb);
        let mut proof_writer = BufWriter::new(&mut pbp);
        let result = solve(&mut model_writer, &mut proof_writer)?;
        model_writer.flush()?;
        proof_writer.flush()?;
        result
    };
    opb.persist(model).map_err(|e| e.error)?;
    pbp.persist(proof).map_err(|e| e.error)?;
    Ok(result)
}

fn destination(path: &Path) -> io::Result<PathBuf> {
    // Resolve the directory even when the file does not exist yet.
    let absolute = std::path::absolute(path)?;
    match fs::canonicalize(&absolute) {
        Ok(file) if file.is_file() => Ok(file),
        Ok(_) => Err(io::Error::other(format!(
            "cannot create {}: expected a regular file",
            path.display()
        ))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let parent = absolute.parent().ok_or(error)?;
            let dir = fs::canonicalize(parent)
                .map_err(|e| io::Error::new(e.kind(), format!("cannot create {}: {e}", path.display())))?;
            Ok(dir.join(
                absolute
                    .file_name()
                    .ok_or_else(|| io::Error::other("missing file name"))?,
            ))
        }
        Err(error) => Err(error),
    }
}

fn temporary(path: &Path) -> io::Result<NamedTempFile> {
    NamedTempFile::new_in(path.parent().expect("a destination has a file name"))
        .map_err(|e| io::Error::new(e.kind(), format!("cannot create {}: {e}", path.display())))
}
