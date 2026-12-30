//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`] and
//! the cost types of [`FileCost`]. Readers take the bytes of a file, because
//! `campion-runner` opens and decompresses files before they get here.
//!
//! A `.wcsp`, `.cfn`, `.uai` or `.h5` file can declare a domain, or a table with
//! a default cost or a closed form, far larger than itself. The readers refuse a
//! domain or such a table of more than 2^24 costs with a
//! [`Layout`](ReadErrorKind::Layout) error, rather than an allocation that could
//! exhaust memory. The [`opengm`] reader also refuses more than 2^28 such costs in
//! one file.
//!
//! # Integer targets
//!
//! Every reader takes `i64`, `i128` or `f64` costs, and the [`pbqp`] reader
//! also [`Lex`](campion_core::Lex) and [`HeapLex`](campion_core::HeapLex)
//! costs. Where a format's
//! documentation describes an `i64` target, an `i128` target follows the same
//! rules: the same scale, the same limit of 18 fraction digits and the same
//! ∞ token, with the wider range. A cost that does not fit the target gives
//! [`CostOutOfRange`](ReadErrorKind::CostOutOfRange), and costs that add up
//! beyond it give a [`BuildError::CostRange`].
//!
//! # Lexicographic targets
//!
//! Only [`pbqp`] files hold [`Lex`](campion_core::Lex) costs, under a
//! `cost lex W` line that `formats/pbqp.md` of this crate specifies.
//! [`HeapLex`](campion_core::HeapLex) takes its width from the file, so it
//! reads any `W`. Every reader checks the target before it reads a cost: a
//! lexicographic target refuses any other file with
//! [`ScalarCosts`](ReadErrorKind::ScalarCosts), `Lex` refuses a wider file
//! with [`LexWidth`](ReadErrorKind::LexWidth), and a scalar target refuses a
//! `cost lex` file with [`LexCosts`](ReadErrorKind::LexCosts). The [`wcsp`]
//! and [`cfn`] writers refuse lexicographic costs.
//!
//! The writers of [`pbqp`] and [`cfn`] write `i128` costs. The [`wcsp`] writer
//! writes `i128` costs whose upper bound fits `i64`, since toulbar2 reads
//! 64-bit costs, and refuses the rest with
//! [`WriteError::CostRange`](wcsp::WriteError::CostRange). Writing a
//! pseudo-Boolean encoding with `proof::write_opb`, under the `proof` feature,
//! writes `i128` costs as they are.

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use gecode_iris::{Data, Failure};

use crate::{BuildError, NodeId};

mod bound;
pub mod cfn;
mod cost;
mod hdf5;
pub mod opengm;
pub mod papa;
pub mod pbqp;
pub mod pbqpgraph;
pub mod qaplib;
pub mod uai;
pub mod wcsp;

pub use cost::FileCost;

/// The decimal scale that a reader targeting `i64` or `i128` gives to decimal
/// and float costs, unless the caller chooses another.
pub const DEFAULT_DIGITS: u32 = 6;

/// The bytes that separate tokens in Iris.
const SEPARATORS: [char; 6] = [' ', '\t', '\n', '\r', '\x0b', '\x0c'];

/// The bytes that may indent a comment in Iris.
const LINE_BLANKS: [char; 3] = [' ', '\t', '\r'];

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// the file as a whole, such as costs that are too large to add up.
    pub line: Option<usize>,
    /// What went wrong.
    pub kind: ReadErrorKind,
}

/// What went wrong while reading a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReadErrorKind {
    /// The file does not have the layout of the format.
    Layout { message: String },
    /// A cost is not written the way the format requires.
    InvalidCost { token: String },
    /// A cost does not fit the target cost type.
    CostOutOfRange { token: String },
    /// A cost has more fraction digits than the target's scale can hold.
    CostPrecision { token: String },
    /// A label is not a well-formed quoted string.
    InvalidLabel { token: String },
    /// A node line does not have the id of its position.
    NodeOrder { expected: usize, found: usize },
    /// Two nodes have the same id.
    DuplicateNode { id: u64 },
    /// An edge names a node that the file has not defined.
    UnknownNode { id: u64 },
    /// Two matrices have the same name.
    DuplicateMatrix { name: String },
    /// An edge names a matrix that the file does not define.
    UnknownMatrix { name: String },
    /// A cost function has more than two variables.
    NonPairwise { arity: usize },
    /// A cost function is defined by a keyword rather than by a table of costs.
    IntensionalFunction { keyword: String },
    /// An OpenGM file uses a function type that the reader does not support,
    /// given by its number in the file.
    UnsupportedFunctionType { id: u64 },
    /// An OpenGM file uses a part of HDF5 that the reader does not support.
    UnsupportedHdf5Feature { feature: String },
    /// The costs of a file can add up to its upper bound, which limits the total
    /// cost of an assignment. The model has no such limit. A `.cfn` file with
    /// fractions counts both numbers in units of its finest decimal place.
    TotalReachesBound { bound: i128, total: i128 },
    /// A file asks to maximise, and the model only minimises.
    Maximisation,
    /// The file holds lexicographic costs of this width, and the target
    /// cost type is scalar.
    LexCosts { width: usize },
    /// The file holds scalar costs, and the target is lexicographic, which
    /// only a `cost lex` `.pbqp` file fills.
    ScalarCosts,
    /// The file's lexicographic costs have more components than the target
    /// holds.
    LexWidth { width: usize, capacity: usize },
    /// The model refused the instance.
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
            Self::InvalidCost { token } => write!(formatter, "'{token}' is not a valid cost here"),
            Self::CostOutOfRange { token } => write!(formatter, "the cost '{token}' is out of range"),
            Self::CostPrecision { token } => {
                write!(formatter, "the cost '{token}' has more digits than the target scale")
            }
            Self::InvalidLabel { token } => write!(formatter, "'{token}' is not a valid label"),
            Self::NodeOrder { expected, found } => {
                write!(formatter, "expected node {expected} but found node {found}")
            }
            Self::DuplicateNode { id } => write!(formatter, "the node {id} is defined twice"),
            Self::UnknownNode { id } => write!(formatter, "there is no node {id}"),
            Self::DuplicateMatrix { name } => write!(formatter, "the matrix '{name}' is defined twice"),
            Self::UnknownMatrix { name } => write!(formatter, "there is no matrix '{name}'"),
            Self::NonPairwise { arity } => write!(formatter, "a cost function of arity {arity} is not pairwise"),
            Self::IntensionalFunction { keyword } => {
                write!(formatter, "the cost function '{keyword}' has no table of costs")
            }
            Self::UnsupportedFunctionType { id } => {
                write!(formatter, "the OpenGM function type {id} is not supported")
            }
            Self::UnsupportedHdf5Feature { feature } => {
                write!(formatter, "the HDF5 file uses {feature}, which is not supported")
            }
            Self::TotalReachesBound { bound, total } => {
                write!(
                    formatter,
                    "the costs can add up to {total}, which reaches the upper bound {bound}"
                )
            }
            Self::Maximisation => write!(formatter, "a maximisation problem cannot keep its costs in the model"),
            Self::LexCosts { width } => {
                write!(
                    formatter,
                    "the file holds lexicographic costs of width {width}, not scalar ones"
                )
            }
            Self::ScalarCosts => write!(
                formatter,
                "lexicographic costs need a .pbqp file with a `cost lex` line, not scalar costs"
            ),
            Self::LexWidth { width, capacity } => write!(
                formatter,
                "lexicographic costs of width {width} do not fit {capacity} components"
            ),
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

fn whole_file_error(error: BuildError) -> ReadError {
    ReadError {
        line: None,
        kind: ReadErrorKind::Build(error),
    }
}

fn at(line: Option<usize>) -> impl Fn(ReadErrorKind) -> ReadError {
    move |kind| ReadError { line, kind }
}

/// Returns the line number, counted from one, of each line that Iris reads
/// rather than skips, given the spec's `comment` prefix. Iris has checked that
/// the input is UTF-8.
fn data_lines(input: &[u8], comment: Option<char>) -> Vec<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let is_data = |line: &str| {
        let is_blank = line.chars().all(|character| SEPARATORS.contains(&character));
        let is_comment = comment.is_some_and(|prefix| line.trim_start_matches(LINE_BLANKS).starts_with(prefix));
        !is_blank && !is_comment
    };
    text.split('\n')
        .enumerate()
        .filter(|(_, line)| is_data(line))
        .map(|(index, _)| index + 1)
        .collect()
}

/// Returns the line number, counted from one, of each token of the input, for a
/// format without comments. Iris has checked that the input is UTF-8.
fn token_lines(input: &[u8]) -> Vec<usize> {
    let text = str::from_utf8(input).expect("Iris accepted the input, so it is UTF-8");
    let tokens_on_line = |line: &str| line.split(SEPARATORS).filter(|token| !token.is_empty()).count();
    text.split('\n')
        .enumerate()
        .flat_map(|(index, line)| std::iter::repeat_n(index + 1, tokens_on_line(line)))
        .collect()
}

fn int_at(data: &Data, name: &str, index: usize) -> usize {
    data.value(name, &[index])
        .and_then(|value| value.as_int())
        .expect("the spec defines this integer for every record") as usize
}

fn word<'a>(data: &'a Data, name: &str, path: &[usize]) -> &'a str {
    data.value(name, path)
        .and_then(|value| value.as_str())
        .expect("the spec defines this word")
}

/// The model's nodes by the ids of a file whose ids need not be dense.
#[derive(Default)]
struct FileNodes(HashMap<u64, NodeId>);

impl FileNodes {
    fn insert(&mut self, id: u64, node: NodeId) -> Result<(), ReadErrorKind> {
        match self.0.insert(id, node) {
            Some(_) => Err(ReadErrorKind::DuplicateNode { id }),
            None => Ok(()),
        }
    }

    fn get(&self, id: u64) -> Result<NodeId, ReadErrorKind> {
        self.0.get(&id).copied().ok_or(ReadErrorKind::UnknownNode { id })
    }
}
