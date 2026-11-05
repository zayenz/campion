//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`] and
//! [`WriteError`]. Readers take the bytes of a file, already decompressed.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;

use gecode_iris::Failure;

use crate::GraphError;

pub mod edge;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// What starts a comment line in the DIMACS formats.
const COMMENT: char = 'c';

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the file as a whole.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// The file does not have the number of edges its `p` line declares.
    EdgeCount { declared: usize, found: usize },
    /// The graph refused the file's edges.
    Build(GraphError),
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
            Self::EdgeCount { declared, found } => {
                write!(formatter, "the file declares {declared} edges but has {found}")
            }
            Self::Build(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ReadError {}

/// The reason a writer refused a graph or could not finish.
#[derive(Debug)]
pub enum WriteError {
    /// The weights do not pair up with the edges.
    WeightCount { edges: usize, weights: usize },
    /// The output failed.
    Io(io::Error),
}

impl Display for WriteError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { edges, weights } => {
                write!(formatter, "{weights} weights do not pair up with {edges} edges")
            }
            Self::Io(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for WriteError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::WeightCount { .. } => None,
        }
    }
}

impl From<io::Error> for WriteError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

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

/// Returns the line, counted from one, of the first line that is neither blank
/// nor a comment. Iris data has no positions, so this finds the `p` line of a
/// file that Iris has accepted, where every line before it is blank or a
/// comment.
fn problem_line(input: &[u8]) -> Option<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let is_data = |line: &str| {
        let line = line.trim_start_matches(SEPARATORS);
        !line.is_empty() && !line.starts_with(COMMENT)
    };
    text.split('\n').position(is_data).map(|index| index + 1)
}
