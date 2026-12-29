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
//! format, so `tiny.pbqp.gz` is a gzip file in the `pbqp` format, as
//! [`instance_format`] returns it.
//!
//! When [`run`] refuses a run, a caller can turn its [`RunError`] into a
//! [`RefusalRecord`], which has the same schema as a run record and says why;
//! `campion pbqp solve --json` prints one.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::io;
use std::path::{Path, PathBuf};

use campion_core::{Direction, Limits, Report, StopReason};
use serde::Serialize;

mod input;
mod record;
mod refusal;

pub use input::{InstanceFile, instance_format, open};
pub use record::{
    CostRole, CostScale, CostValue, Evidence, InstanceIdentity, RecordedCost, RecordedSolution, RunRecord,
    SCHEMA_VERSION, SolverInfo, Trace, TracePoint, Tracer, sha256_hex,
};
pub use refusal::{RefusalRecord, RefusedInstance};

/// The error type of a family's reader or solver.
pub type FamilyError = Box<dyn Error + Send + Sync>;

/// What [`Adapter::solve_recorded`] returns: the report, and what the record
/// keeps beside it.
#[derive(Debug, Clone, PartialEq)]
pub struct Solved<C, A, W = ()> {
    /// The solver's report.
    pub report: Report<C, A, W>,
    /// The progress of the solve, if the adapter recorded it.
    pub trace: Option<Trace>,
    /// Why the solver stopped, if the adapter knows it from the solver.
    pub stop: Option<StopReason>,
    /// The family's evidence for the outcome, if the family has any that the
    /// record's other keys have no place for.
    pub evidence: Option<Evidence>,
}

/// The report of an adapter's solve, in the adapter's cost, assignment and
/// witness types.
type AdapterReport<A> = Report<<A as Adapter>::Cost, <A as Adapter>::Assignment, <A as Adapter>::Witness>;

/// The report of an adapter's solve with its trace and stop reason, as
/// [`Adapter::solve_recorded`] returns them.
type AdapterSolved<A> = Solved<<A as Adapter>::Cost, <A as Adapter>::Assignment, <A as Adapter>::Witness>;

/// Connects one solver of a family to the runner.
pub trait Adapter {
    /// The family's instance type.
    type Instance;
    /// The cost type of the solve.
    type Cost: RecordedCost;
    /// The family's assignment type, which the record keeps as its certificate.
    type Assignment: Serialize;
    /// The solver's dual witness, the evidence for its bound or for a weaker
    /// bound that it states, which the record keeps beside the bound. `()`
    /// means the solver gives none.
    type Witness: Serialize;

    /// Returns which way the problem's objective runs, as the record will
    /// show it.
    fn direction(&self) -> Direction;

    /// Returns whether the record's cost is the problem's objective or a
    /// summary of a result that has none, as the record will show it. The
    /// default is [`CostRole::Objective`]; an adapter whose cost is a count,
    /// a sum of distances or another summary returns [`CostRole::Summary`]
    /// and declares [`Direction::Minimise`].
    fn cost_role(&self) -> CostRole {
        CostRole::Objective
    }

    /// Describes the solver, as the record will show it.
    fn solver(&self) -> SolverInfo;

    /// Reads an instance from the decompressed `bytes` of a file. `format` is
    /// the file's extension.
    fn read(&self, format: &str, bytes: &[u8]) -> Result<Self::Instance, FamilyError>;

    /// Returns the decimal scale of the instance's costs: a stored cost is the
    /// real cost times 10 to this power.
    fn digits(&self, instance: &Self::Instance) -> u32;

    /// Returns an error message if the solver cannot honour `limits`, so
    /// that [`run`] refuses the run before it opens the instance rather than
    /// ignore the limit.
    ///
    /// The default accepts any time limit and refuses a node limit, as for a
    /// solver that runs to completion and counts no work. An adapter whose
    /// solver caps its work by [`Limits::nodes`] overrides this to accept the
    /// limit, and its documentation names the unit that the solver counts.
    fn check_limits(&self, limits: Limits) -> Result<(), String> {
        if limits.nodes.is_some() {
            return Err(format!(
                "{} runs to completion, so it takes no node limit",
                self.solver().id
            ));
        }
        Ok(())
    }

    /// Solves the instance within `limits`. An error means the solver refused
    /// the instance, so that there is nothing to record.
    fn solve(&self, instance: &Self::Instance, limits: Limits) -> Result<AdapterReport<Self>, FamilyError>;

    /// Solves as [`solve`](Self::solve) does and also returns the [`Trace`]
    /// of the solve's progress, why the solver stopped and the family's
    /// [`Evidence`], which [`run`] puts in the record. An adapter whose solver
    /// reports its progress records it with a [`Tracer`], one whose solver
    /// says why it stopped passes that on, and one whose family has evidence
    /// returns it; the default calls `solve` and returns none of them.
    fn solve_recorded(&self, instance: &Self::Instance, limits: Limits) -> Result<AdapterSolved<Self>, FamilyError> {
        Ok(Solved {
            report: self.solve(instance, limits)?,
            trace: None,
            stop: None,
            evidence: None,
        })
    }
}

/// Runs the adapter's solver on the instance file at `path`, once the adapter
/// accepts `limits`.
pub fn run<A: Adapter>(
    adapter: &A,
    path: &Path,
    limits: Limits,
) -> Result<RunRecord<A::Assignment, A::Witness>, RunError> {
    adapter
        .check_limits(limits)
        .map_err(|message| RunError::UnsupportedOption {
            path: path.to_owned(),
            message,
        })?;
    let (file, instance) = open_and_read(adapter, path)?;
    let identity = InstanceIdentity::new(path, file.format, &file.bytes);
    drop(file.bytes);
    let costs = CostScale {
        cost_type: <A::Cost as RecordedCost>::TYPE,
        digits: adapter.digits(&instance),
    };
    match adapter.solve_recorded(&instance, limits) {
        Ok(solved) => Ok(RunRecord::new(
            identity,
            adapter.solver(),
            adapter.direction(),
            adapter.cost_role(),
            limits,
            costs,
            solved,
        )),
        Err(source) => Err(RunError::Solve {
            path: path.to_owned(),
            instance: Box::new(identity),
            costs,
            source,
        }),
    }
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
    /// The adapter cannot honour a limit or another option of the run, which
    /// was refused before the adapter read the file.
    UnsupportedOption { path: PathBuf, message: String },
    /// The file could not be opened or read.
    Open { path: PathBuf, source: io::Error },
    /// The file's content does not match its compression suffix, or is damaged.
    Decompress { path: PathBuf, source: io::Error },
    /// The path has no extension to name the format, once any compression
    /// suffix is removed.
    UnknownFormat { path: PathBuf },
    /// The adapter could not read the instance.
    Read { path: PathBuf, source: FamilyError },
    /// The adapter refused to solve the instance, which it had read: the
    /// error keeps the instance's identity and cost scale.
    Solve {
        path: PathBuf,
        instance: Box<InstanceIdentity>,
        costs: CostScale,
        source: FamilyError,
    },
}

impl RunError {
    /// Returns the kind of the refusal, as a [`RefusalRecord`] names it:
    /// `unsupported_option`, `open`, `decompress`, `unknown_format`, `read`
    /// or `solve`.
    pub fn kind(&self) -> &'static str {
        match self {
            Self::UnsupportedOption { .. } => "unsupported_option",
            Self::Open { .. } => "open",
            Self::Decompress { .. } => "decompress",
            Self::UnknownFormat { .. } => "unknown_format",
            Self::Read { .. } => "read",
            Self::Solve { .. } => "solve",
        }
    }
}

impl Display for RunError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedOption { path, message } => {
                write!(formatter, "cannot solve {}: {message}", path.display())
            }
            Self::Open { path, source } => write!(formatter, "cannot open {}: {source}", path.display()),
            Self::Decompress { path, source } => write!(formatter, "cannot decompress {}: {source}", path.display()),
            Self::UnknownFormat { path } => {
                write!(formatter, "cannot tell the format of {}: no extension", path.display())
            }
            Self::Read { path, source } => write!(formatter, "cannot read {}: {source}", path.display()),
            Self::Solve { path, source, .. } => write!(formatter, "cannot solve {}: {source}", path.display()),
        }
    }
}

impl Error for RunError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Open { source, .. } | Self::Decompress { source, .. } => Some(source),
            Self::UnsupportedOption { .. } | Self::UnknownFormat { .. } => None,
            Self::Read { source, .. } | Self::Solve { source, .. } => Some(source.as_ref()),
        }
    }
}
