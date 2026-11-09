//! The uniform way to run a Campion solver on an instance file.
//!
//! Family APIs stay concrete, so harnesses such as the command line and the
//! benchmarks drive solvers through this crate instead. A family implements
//! [`Adapter`] behind its `runner` feature. [`run`] opens the file, decompresses
//! it, lets the adapter read and solve it, and returns a [`RunRecord`], which
//! serializes to the versioned JSON schema that its documentation defines.
//!
//! The last suffix of the path chooses the compression: `.gz`, `.xz` or `.zst`,
//! and anything else means a plain file. The extension before that names the
//! format, so `tiny.pbqp.gz` is a gzip file in the `pbqp` format.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};

use campion_core::{Limits, Report};
use serde::Serialize;

mod input;
mod record;

pub use record::{
    CostScale, CostValue, InstanceIdentity, RecordedCost, RecordedSolution, RunRecord, SCHEMA_VERSION, SolverInfo,
    sha256_hex,
};

/// The error type of a family's reader or solver.
pub type FamilyError = Box<dyn Error + Send + Sync>;

/// Connects one solver of a family to the runner.
pub trait Adapter {
    /// The family's instance type.
    type Instance;
    /// The cost type of the solve.
    type Cost: RecordedCost;
    /// The family's assignment type, which the record keeps as its certificate.
    type Assignment: Serialize + Clone;

    /// Describes the solver, as the record will show it.
    fn solver(&self) -> SolverInfo;

    /// Reads an instance from the decompressed `bytes` of a file. `format` is
    /// the file's extension.
    fn read(&self, format: &str, bytes: &[u8]) -> Result<Self::Instance, FamilyError>;

    /// Returns the decimal scale of the instance's costs: a stored cost is the
    /// real cost times 10 to this power.
    fn digits(&self, instance: &Self::Instance) -> u32;

    /// Solves the instance within `limits`. An error means the solver refused
    /// the instance, so that there is nothing to record.
    fn solve(
        &self,
        instance: &Self::Instance,
        limits: Limits,
    ) -> Result<Report<Self::Cost, Self::Assignment>, FamilyError>;
}

/// Runs the adapter's solver on the instance file at `path`.
pub fn run<A: Adapter>(adapter: &A, path: &Path, limits: Limits) -> Result<RunRecord<A::Assignment>, RunError> {
    let (file, instance) = open_and_read(adapter, path)?;
    let digits = adapter.digits(&instance);
    let report = adapter.solve(&instance, limits).map_err(|source| RunError::Solve {
        path: path.to_owned(),
        source,
    })?;
    let identity = InstanceIdentity::new(path, file.format, &file.bytes);
    Ok(RunRecord::new(identity, adapter.solver(), limits, digits, report))
}

/// Reads the instance file at `path` with the adapter's reader, as [`run`]
/// does, without solving it.
pub fn read<A: Adapter>(adapter: &A, path: &Path) -> Result<A::Instance, RunError> {
    Ok(open_and_read(adapter, path)?.1)
}

fn open_and_read<A: Adapter>(adapter: &A, path: &Path) -> Result<(input::InstanceFile, A::Instance), RunError> {
    let file = input::open(path)?;
    let instance = adapter
        .read(&file.format, &file.bytes)
        .map_err(|source| RunError::Read {
            path: path.to_owned(),
            source,
        })?;
    Ok((file, instance))
}

/// The reason [`run`] or [`read`] returned nothing.
#[derive(Debug)]
pub enum RunError {
    /// The file could not be opened or read.
    Open { path: PathBuf, source: io::Error },
    /// The file's content does not match its compression suffix, or is damaged.
    Decompress { path: PathBuf, source: io::Error },
    /// The path has no extension to name the format, once any compression
    /// suffix is removed.
    UnknownFormat { path: PathBuf },
    /// The adapter could not read the instance.
    Read { path: PathBuf, source: FamilyError },
    /// The adapter refused to solve the instance.
    Solve { path: PathBuf, source: FamilyError },
}

impl Display for RunError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Open { path, source } => write!(formatter, "cannot open {}: {source}", path.display()),
            Self::Decompress { path, source } => write!(formatter, "cannot decompress {}: {source}", path.display()),
            Self::UnknownFormat { path } => {
                write!(formatter, "cannot tell the format of {}: no extension", path.display())
            }
            Self::Read { path, source } => write!(formatter, "cannot read {}: {source}", path.display()),
            Self::Solve { path, source } => write!(formatter, "cannot solve {}: {source}", path.display()),
        }
    }
}

impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Open { source, .. } | Self::Decompress { source, .. } => Some(source),
            Self::UnknownFormat { .. } => None,
            Self::Read { source, .. } | Self::Solve { source, .. } => Some(source.as_ref()),
        }
    }
}
