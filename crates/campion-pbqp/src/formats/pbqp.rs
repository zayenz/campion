//! The native `.pbqp` text format, specified in `formats/pbqp.md` of this crate.
//!
//! [`read`] turns the bytes of a file into an [`Instance`](crate::Instance) and
//! [`write()`] turns an instance back into a file:
//!
//! ```
//! use campion_pbqp::Instance;
//! use campion_pbqp::formats::pbqp;
//!
//! let file = b"pbqp 1
//! cost decimal 6
//! nodes 2
//! matrices 0
//! edges 1
//! node 0 \"first\" 1.500000 inf
//! node 1 0.250000
//! edge 0 1 inline 0.000000 1.000000
//! ";
//! let instance: Instance<i64> = pbqp::read(file)?;
//! assert_eq!(instance.digits(), 6);
//! assert_eq!(instance.node_count(), 2);
//!
//! let mut written = Vec::new();
//! pbqp::write(&instance, &mut written)?;
//! assert_eq!(written, file);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Cost types
//!
//! The file's cost line and the target cost type decide how costs convert.
//!
//! - An `f64` target keeps the values of the file, and its instance has zero
//!   digits. [`read_with_digits`] ignores its argument for this target.
//! - An `i64` target stores each cost times 10 to the power of
//!   [`Instance::digits`](crate::Instance::digits). With [`read`], that power
//!   is zero for `cost int` and [`DEFAULT_DIGITS`](super::DEFAULT_DIGITS) for
//!   `cost decimal` and `cost float`, whatever digit count the file gives.
//!   [`read_with_digits`] chooses it instead, and a file with more digits than
//!   the default needs that to read exactly.
//! - Integer and decimal costs convert exactly. A cost with more significant
//!   fraction digits than the target keeps fails with
//!   [`ReadErrorKind::CostPrecision`] and is never rounded. Float costs round
//!   to the nearest integer.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::BuildError;

mod cost;
mod read;
mod write;

pub use cost::FileCost;
pub use read::{read, read_with_digits};
pub use write::write;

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
    /// A cost is not written the way the cost line requires.
    InvalidCost { token: String },
    /// A cost does not fit the target cost type.
    CostOutOfRange { token: String },
    /// A cost has more fraction digits than the target's scale can hold.
    CostPrecision { token: String },
    /// A label is not a well-formed quoted string.
    InvalidLabel { token: String },
    /// A node line does not have the id of its position.
    NodeOrder { expected: usize, found: usize },
    /// Two matrices have the same name.
    DuplicateMatrix { name: String },
    /// An edge names a matrix that the file does not define.
    UnknownMatrix { name: String },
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
            Self::DuplicateMatrix { name } => write!(formatter, "the matrix '{name}' is defined twice"),
            Self::UnknownMatrix { name } => write!(formatter, "there is no matrix '{name}'"),
            Self::Build(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for ReadError {}

/// Returns whether a label must write `character` as an escape.
fn needs_escape(character: char) -> bool {
    character <= ' ' || matches!(character, '\x7f' | '"' | '\\')
}
