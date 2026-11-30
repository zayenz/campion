//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`].
//! Readers take the bytes of a file, already decompressed.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use gecode_iris::Failure;

use crate::BuildError;

pub mod project;
pub mod psplib;
pub mod rcpsp_max;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the file as a whole, such as times that are too large to add up.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// The project builder refused the file's values.
    Build(BuildError),
}

impl Display for ReadError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        if let Some(line) = self.line {
            write!(formatter, "line {line}: ")?;
        }
        write!(formatter, "{}", self.kind)
    }
}

impl Display for ReadErrorKind {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layout { message } => write!(formatter, "{message}"),
            Self::Build(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ReadError {}

/// Maps an Iris failure to an error. Only language errors have a position.
fn layout_error(failure: Failure) -> ReadError {
    let (line, message) = match &failure {
        Failure::Language(error) => (
            error.input_location().and_then(|location| location.line),
            error.message().to_owned(),
        ),
        other => (None, other.to_string()),
    };
    ReadError {
        line,
        kind: ReadErrorKind::Layout { message },
    }
}

/// Returns the line, counted from one, that starts the record at `index` among
/// those that start with `keyword`. Iris data has no positions, so this finds
/// the line in a file that Iris has accepted.
fn record_line(input: &[u8], keyword: &str, index: usize) -> Option<usize> {
    let starts = first_tokens(input).filter(|&(_, token)| token == Some(keyword));
    starts.map(|(line, _)| line).nth(index)
}

/// Returns the line, counted from one, of the line with data at `index`,
/// skipping blank lines, in a file that Iris has accepted.
fn data_line(input: &[u8], index: usize) -> Option<usize> {
    let data_lines = first_tokens(input).filter(|(_, token)| token.is_some());
    data_lines.map(|(line, _)| line).nth(index)
}

/// Returns each line of a file that Iris has accepted, counted from one, with
/// its first token, if any.
fn first_tokens(input: &[u8]) -> impl Iterator<Item = (usize, Option<&str>)> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    text.split('\n').enumerate().map(|(index, line)| {
        let first_token = line.split(SEPARATORS).find(|token| !token.is_empty());
        (index + 1, first_token)
    })
}
