//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`].
//! Readers take the bytes of a file, already decompressed.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use gecode_iris::Failure;

use crate::BuildError;
use crate::intervals::IntervalError;

pub mod intervals;
pub mod machine;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the instance as a whole, such as a precedence cycle or weights too
    /// large to add up.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// The instance builder refused the file's values.
    Build(BuildError),
    /// [`IntervalInstance::new`](crate::intervals::IntervalInstance::new)
    /// refused the file's intervals.
    Intervals(IntervalError),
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
            Self::Intervals(error) => write!(formatter, "{error}"),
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
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let first_tokens = text
        .split('\n')
        .map(|line| line.split(SEPARATORS).find(|token| !token.is_empty()));
    let starts = first_tokens.enumerate().filter(|&(_, token)| token == Some(keyword));
    starts.map(|(index, _)| index + 1).nth(index)
}
