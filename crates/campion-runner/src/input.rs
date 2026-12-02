//! Opening and decompressing instance files.

use std::fs;
use std::io::{self, Read};
use std::path::Path;

use flate2::read::MultiGzDecoder;
use lzma_rust2::XzReader;
use ruzstd::decoding::StreamingDecoder;

use crate::RunError;

/// The decompressed content of an instance file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceFile {
    /// The file's extension, without any compression suffix.
    pub format: String,
    /// The decompressed bytes.
    pub bytes: Vec<u8>,
}

/// Reads the file at `path` and decompresses it as its suffix says, as a run
/// does, so a caller can look at the content before choosing how to run it.
///
/// # Errors
///
/// Returns [`RunError::Open`], [`RunError::UnknownFormat`] or
/// [`RunError::Decompress`].
pub fn open(path: &Path) -> Result<InstanceFile, RunError> {
    let stored = fs::read(path).map_err(|source| RunError::Open {
        path: path.to_owned(),
        source,
    })?;
    let format = instance_format(path).ok_or_else(|| RunError::UnknownFormat { path: path.to_owned() })?;
    let bytes = Compression::of(path)
        .decompress(stored)
        .map_err(|source| RunError::Decompress {
            path: path.to_owned(),
            source,
        })?;
    Ok(InstanceFile { format, bytes })
}

/// Returns the format of the instance file at `path`: its extension once any
/// compression suffix is gone, or `None` if it has none. The file is not opened.
///
/// ```
/// use std::path::Path;
///
/// use campion_runner::instance_format;
///
/// assert_eq!(instance_format(Path::new("pmed1.pmed.gz")).as_deref(), Some("pmed"));
/// assert_eq!(instance_format(Path::new("s1.points")).as_deref(), Some("points"));
/// assert_eq!(instance_format(Path::new("pmed1.gz")), None);
/// ```
pub fn instance_format(path: &Path) -> Option<String> {
    Compression::of(path).format_of(path)
}

#[derive(Clone, Copy)]
enum Compression {
    Plain,
    Gzip,
    Xz,
    Zstd,
}

impl Compression {
    fn of(path: &Path) -> Self {
        match path.extension().and_then(|suffix| suffix.to_str()) {
            Some("gz") => Self::Gzip,
            Some("xz") => Self::Xz,
            Some("zst") => Self::Zstd,
            _ => Self::Plain,
        }
    }

    /// Returns the extension of `path` once this compression's suffix is gone.
    fn format_of(self, path: &Path) -> Option<String> {
        let extension = match self {
            Self::Plain => path.extension()?,
            Self::Gzip | Self::Xz | Self::Zstd => Path::new(path.file_stem()?).extension()?,
        };
        extension.to_str().map(str::to_owned)
    }

    fn decompress(self, stored: Vec<u8>) -> io::Result<Vec<u8>> {
        match self {
            Self::Plain => Ok(stored),
            Self::Gzip => read_all(MultiGzDecoder::new(stored.as_slice())),
            Self::Xz => read_all(XzReader::new(stored.as_slice(), true)),
            Self::Zstd => decompress_zstd(&stored),
        }
    }
}

fn read_all(mut reader: impl Read) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    reader.read_to_end(&mut bytes)?;
    Ok(bytes)
}

fn decompress_zstd(mut input: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    // One decoder silently stops after its first frame, so each frame gets its
    // own decoder.
    while !input.is_empty() {
        let mut frame = StreamingDecoder::new(&mut input).map_err(io::Error::other)?;
        frame.read_to_end(&mut bytes)?;
        // ruzstd reads a frame's checksum but never compares it.
        let decoder = frame.into_frame_decoder();
        let stored_checksum = decoder.get_checksum_from_data();
        if stored_checksum.is_some() && stored_checksum != decoder.get_calculated_checksum() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a zstd frame does not match its checksum",
            ));
        }
    }
    Ok(bytes)
}
