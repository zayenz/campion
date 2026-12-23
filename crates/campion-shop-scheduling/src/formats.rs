//! Reading and writing instance files.
//!
//! Each submodule is one file format, and all of them share [`ReadError`].
//! Readers take the bytes of a file, already decompressed.
//!
//! A job-shop or Taillard file may hold several instances. Their `read_all`
//! returns every instance in file order, and their `read` returns the only
//! instance and refuses a file with several with
//! [`ReadErrorKind::SeveralInstances`].

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use gecode_iris::{Data, ErrorCode, Failure, Params, Spec};

use crate::{BuildError, Instance, MachineId, Visit};

pub mod jobshop;
pub mod shop;
pub mod taillard;

/// The reason a file could not be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadError {
    /// The line of the file, counted from one. It is `None` for a problem with
    /// an instance or the file as a whole, such as times too large to add up
    /// or several instances where one was expected.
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
    /// A reader that returns one instance got a file with `count` of them.
    SeveralInstances { count: usize },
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
            Self::SeveralInstances { count } => {
                write!(formatter, "the file holds {count} instances, not one")
            }
        }
    }
}

impl Error for ReadError {}

/// Reads the data of every instance of a file through `spec`, whose layout is
/// an Iris `instances` block, in file order.
///
/// Iris reads a file with one instance without a selection, and refuses one
/// with several. Then the catalog gives the count, and each instance is read
/// by its ordinal, from 1.
fn read_instances(spec: &Spec, input: &[u8], origin: &str) -> Result<Vec<Data>, ReadError> {
    match spec.read(input, origin, &Params::new()) {
        Ok(data) => return Ok(vec![data]),
        Err(Failure::Language(error)) if error.code == ErrorCode::InstanceSelection => {}
        Err(failure) => return Err(layout_error(failure)),
    }
    let catalog = spec.catalog(input, origin, &Params::new()).map_err(layout_error)?;
    let count = catalog.int("instances").expect("a catalog counts the instances");
    (1..=count)
        .map(|ordinal| {
            let mut params = Params::new();
            params.set("instance", ordinal.to_string());
            spec.read(input, origin, &params).map_err(layout_error)
        })
        .collect()
}

/// Returns the only instance, or refuses several.
fn only_instance(mut instances: Vec<Instance>) -> Result<Instance, ReadError> {
    if instances.len() != 1 {
        return Err(ReadError {
            line: None,
            kind: ReadErrorKind::SeveralInstances { count: instances.len() },
        });
    }
    Ok(instances.pop().expect("there is one instance"))
}

/// Pairs each machine, which the spec has checked, with its processing time.
fn visits(machines: &[i64], processing_times: &[i64]) -> Vec<Visit> {
    machines
        .iter()
        .zip(processing_times)
        .map(|(&machine, &processing_time)| Visit {
            machine: MachineId::new(machine as usize),
            processing_time,
        })
        .collect()
}

/// Maps a refusal of an instance as a whole, which has no line.
fn instance_error(error: BuildError) -> ReadError {
    ReadError {
        line: None,
        kind: ReadErrorKind::Build(error),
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
