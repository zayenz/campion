//! Carlier's branch and bound for 1|rj|Lmax: the least maximum lateness on one
//! machine when jobs have release dates and run without preemption.
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_machine_scheduling::{Instance, Machines, Objective, carlier};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
//! let long = builder.add_job(10)?;
//! let urgent = builder.add_job(1)?;
//! builder.set_release_date(urgent, 1)?;
//! builder.set_due_date(long, 100)?;
//! builder.set_due_date(urgent, 0)?;
//! let instance = builder.build()?;
//!
//! // Starting the long job at once makes the urgent one 11 late. Keeping the
//! // machine idle until the urgent job is released makes it only 2 late.
//! let report = carlier::solve(&instance, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! let solution = report.outcome.solution().unwrap();
//! assert_eq!(solution.cost(), 2);
//! assert_eq!(solution.assignment()[long.index()].start, 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Bound, Limits, Outcome, Report, Solution};

use crate::class::{ClassError, refuse_outside_non_preemptive_class};
use crate::model::{Instance, JobId, MachineId, Objective, Piece, Schedule};
use crate::sequence::due_date;
use crate::unary::{CarlierError, CarlierWorkspace};

/// Minimises the maximum lateness on one machine with release dates, by
/// Carlier's branch and bound as [`CarlierWorkspace::solve`] runs it, with
/// the release dates as heads and the negated due dates as tails.
///
/// The schedule has one piece per job, in job order. The outcome is
/// [`Outcome::Optimal`] when the search closes every node. When `limits` stop
/// it first, the outcome is [`Outcome::Feasible`] with the best schedule found
/// and a lower bound below its maximum lateness. Each evaluated node counts as
/// one search node. The root, with Schrage's schedule, is always evaluated, so
/// a zero node budget still returns that schedule and counts one node.
///
/// Returns [`SolveError::OutsideClass`] unless the instance is 1|rj|Lmax: one
/// machine, no precedences, the [`Objective::MaxLateness`] objective and no
/// preemption. Returns [`SolveError::TimeRange`] if the release dates, due
/// dates and processing times are too large for the search to stay within
/// `i64`, as [`CarlierError::TimeRange`] describes.
pub fn solve(instance: &Instance, limits: Limits) -> Result<Report<i64, Schedule>, SolveError> {
    refuse_outside_non_preemptive_class(instance, Objective::MaxLateness)?;
    let jobs = (0..instance.job_count()).map(JobId::new);
    let heads: Vec<i64> = jobs.clone().map(|job| instance.release_date(job)).collect();
    let processing_times: Vec<i64> = jobs
        .clone()
        .map(|job| instance.processing_time(job).expect("the machine is single"))
        .collect();
    let tails: Vec<i64> = jobs.map(|job| -due_date(instance, job)).collect();

    let mut workspace = CarlierWorkspace::new();
    workspace
        .solve(&heads, &processing_times, &tails, limits)
        .map_err(|error| match error {
            CarlierError::TimeRange => SolveError::TimeRange,
            CarlierError::LengthMismatch { .. } | CarlierError::NegativeProcessingTime { .. } => {
                unreachable!("the slices have one entry per job and the builder keeps processing times non-negative")
            }
        })?;

    let schedule: Schedule = workspace
        .starts()
        .iter()
        .zip(&processing_times)
        .enumerate()
        .map(|(job, (&start, &processing_time))| Piece {
            machine: MachineId::new(0),
            job: JobId::new(job),
            start,
            end: start + processing_time,
        })
        .collect();
    let solution = Solution::new(schedule, workspace.makespan().unwrap_or(0)).expect("the cost is finite");
    let outcome = if workspace.is_optimal() {
        Outcome::Optimal { solution, witness: () }
    } else {
        Outcome::Feasible {
            solution,
            bound: workspace.lower_bound().map(Bound::from),
        }
    };
    Ok(Report {
        outcome,
        statistics: workspace.statistics(),
    })
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SolveError {
    /// The instance is not 1|rj|Lmax.
    OutsideClass(ClassError),
    /// The release dates, due dates and processing times are too large for
    /// the search to stay within `i64`.
    TimeRange,
}

impl From<ClassError> for SolveError {
    fn from(error: ClassError) -> Self {
        Self::OutsideClass(error)
    }
}

impl Display for SolveError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideClass(error) => error.fmt(formatter),
            Self::TimeRange => write!(
                formatter,
                "the release dates, due dates and total processing time are too large for the search to stay in range"
            ),
        }
    }
}

impl Error for SolveError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::OutsideClass(error) => Some(error),
            Self::TimeRange => None,
        }
    }
}
