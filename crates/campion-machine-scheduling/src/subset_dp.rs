//! The dynamic program over job subsets for 1‖ΣwjTj: the least weighted
//! tardiness on one machine, for instances small enough that a table of one
//! cost per subset of jobs fits within [`MAX_TABLE_BYTES`].
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_machine_scheduling::{Instance, Machines, Objective, subset_dp};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::WeightedTardiness);
//! for (processing_time, due_date, weight) in [(2, 2, 1), (3, 4, 2), (1, 2, 3)] {
//!     let job = builder.add_job(processing_time)?;
//!     builder.set_due_date(job, due_date)?;
//!     builder.set_weight(job, weight)?;
//! }
//! let instance = builder.build()?;
//!
//! // Job 2 first, then job 1 and job 0: only job 0 is late, by 4.
//! let report = subset_dp::solve(&instance, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().cost(), 4);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::class::{ClassError, refuse_outside_class};
use crate::model::{Instance, JobId, MachineId, Objective, Schedule};
use crate::sequence::{due_date, run_in_order};

/// The most bytes that the program's table may take: one `i64` per subset of
/// the jobs, 8·2ⁿ bytes for n jobs. At 64 MiB the program accepts up to 23
/// jobs, and a solve takes about a third of a second in a release build.
pub const MAX_TABLE_BYTES: u64 = 1 << 26;

/// How many subsets the program evaluates between readings of the clock.
const SUBSETS_PER_CLOCK_READING: u64 = 1 << 12;

/// Minimises the weighted tardiness Σ w_j·max(0, C_j − d_j) on one machine
/// with a dynamic program over the subsets of the jobs.
///
/// The jobs of a subset S that run first complete their last job at P(S), the
/// sum of their processing times, so the least cost F(S) of running S first
/// satisfies F(∅) = 0 and F(S) = min over j in S of
/// F(S \ {j}) + w_j·max(0, P(S) − d_j). F of all jobs is the optimum. The
/// program fills F in increasing order of the subsets' bit masks, which puts
/// each S \ {j} before S, then replays the minimum from the full set
/// downwards to recover the order, taking the lowest job id among equal
/// choices for the last job. It takes O(n·2ⁿ) time and 8·2ⁿ bytes for n jobs.
///
/// The schedule has one piece per job, in job order, back to back from time
/// 0. Each evaluated non-empty subset counts as one search node. When
/// `limits` stop the program before it reaches the full set, the outcome is
/// [`Outcome::Unknown`] without a bound.
///
/// Returns [`SubsetDpError::OutsideClass`] unless the instance is 1‖ΣwjTj:
/// one machine, no release dates, no precedences and the
/// [`Objective::WeightedTardiness`] objective. Returns
/// [`SubsetDpError::TableTooLarge`] before allocating the table if it would
/// take more than [`MAX_TABLE_BYTES`]. A preemptive instance is accepted, and
/// the schedule does not preempt.
pub fn solve(instance: &Instance, limits: Limits) -> Result<Report<i64, Schedule>, SubsetDpError> {
    refuse_outside_class(instance, Objective::WeightedTardiness)?;
    let subset_count = subset_count(instance.job_count())?;
    let jobs = Jobs::new(instance);
    let start = Instant::now();
    let mut statistics = Statistics::default();
    let outcome = match least_costs(&jobs, subset_count, limits, start, &mut statistics) {
        Some(costs) => {
            let sequence = run_in_order(instance, jobs.optimal_order(&costs));
            Outcome::Optimal {
                solution: Solution::new(sequence.schedule, sequence.value).expect("the cost is finite"),
                witness: (),
            }
        }
        None => Outcome::Unknown { bound: None },
    };
    statistics.elapsed = start.elapsed();
    Ok(Report { outcome, statistics })
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubsetDpError {
    /// The instance is not 1‖ΣwjTj.
    OutsideClass(ClassError),
    /// The table for the instance's `jobs` jobs, 8·2^`jobs` bytes, would take
    /// more than [`MAX_TABLE_BYTES`].
    TableTooLarge { jobs: usize },
}

impl From<ClassError> for SubsetDpError {
    fn from(error: ClassError) -> Self {
        Self::OutsideClass(error)
    }
}

impl Display for SubsetDpError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideClass(error) => error.fmt(formatter),
            Self::TableTooLarge { jobs } => write!(
                formatter,
                "the dynamic program needs 8·2^{jobs} table bytes for {jobs} jobs, more than its limit of \
                 {MAX_TABLE_BYTES} bytes"
            ),
        }
    }
}

impl Error for SubsetDpError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::OutsideClass(error) => Some(error),
            Self::TableTooLarge { .. } => None,
        }
    }
}

/// Returns 2ⁿ, the number of subsets of `job_count` jobs, or the refusal if
/// their table of one `i64` each would take more than [`MAX_TABLE_BYTES`].
fn subset_count(job_count: usize) -> Result<usize, SubsetDpError> {
    let too_large = SubsetDpError::TableTooLarge { jobs: job_count };
    let subsets = u32::try_from(job_count)
        .ok()
        .and_then(|jobs| 1_u64.checked_shl(jobs))
        .ok_or(too_large)?;
    let bytes = subsets.checked_mul(size_of::<i64>() as u64).ok_or(too_large)?;
    if bytes > MAX_TABLE_BYTES {
        return Err(too_large);
    }
    Ok(usize::try_from(subsets).expect("a table within the byte limit fits in memory"))
}

/// Fills F for every subset of the jobs, indexed by bit mask, or returns
/// `None` if `limits` stop it first.
fn least_costs(
    jobs: &Jobs,
    subset_count: usize,
    limits: Limits,
    start: Instant,
    statistics: &mut Statistics,
) -> Option<Vec<i64>> {
    let mut costs = vec![0; subset_count];
    for subset in 1..subset_count {
        if statistics.nodes.is_multiple_of(SUBSETS_PER_CLOCK_READING) {
            statistics.elapsed = start.elapsed();
        }
        if limits.is_reached_by(statistics) {
            return None;
        }
        costs[subset] = jobs.least_cost(subset, &costs);
        statistics.nodes += 1;
    }
    Some(costs)
}

/// The processing time, due date and weight of each job, indexed by job id,
/// which is also the job's bit in a subset's mask.
struct Jobs {
    processing_times: Vec<i64>,
    due_dates: Vec<i64>,
    weights: Vec<i64>,
}

impl Jobs {
    fn new(instance: &Instance) -> Self {
        let ids = || (0..instance.job_count()).map(JobId::new);
        Self {
            processing_times: ids().map(|job| instance.duration(job, MachineId::new(0))).collect(),
            due_dates: ids().map(|job| due_date(instance, job)).collect(),
            weights: ids().map(|job| instance.weight(job)).collect(),
        }
    }

    /// Returns F(`subset`) from the costs of its subsets with one job fewer.
    fn least_cost(&self, subset: usize, costs: &[i64]) -> i64 {
        self.last_job_choices(subset, costs)
            .map(|(_, cost)| cost)
            .min()
            .expect("the subset is not empty")
    }

    /// Returns the job order that F, filled for every subset, proves optimal.
    fn optimal_order(&self, costs: &[i64]) -> Vec<JobId> {
        let mut order = Vec::with_capacity(self.weights.len());
        let mut subset = costs.len() - 1;
        while subset != 0 {
            let (last, _) = self
                .last_job_choices(subset, costs)
                .find(|&(_, cost)| cost == costs[subset])
                .expect("some job achieves the subset's least cost");
            order.push(JobId::new(last));
            subset &= !(1 << last);
        }
        order.reverse();
        order
    }

    /// Returns, for each job j of `subset` in id order, j and the cost
    /// F(subset \ {j}) + w_j·max(0, P(subset) − d_j) of running j last.
    fn last_job_choices<'a>(&'a self, subset: usize, costs: &'a [i64]) -> impl Iterator<Item = (usize, i64)> + 'a {
        // The builder keeps the total processing time within its horizon H and
        // Σ w_j·H below i64::MAX, so neither sum overflows.
        let completion: i64 = members(subset).map(|job| self.processing_times[job]).sum();
        members(subset).map(move |job| {
            let tardiness = (completion - self.due_dates[job]).max(0);
            (job, costs[subset & !(1 << job)] + self.weights[job] * tardiness)
        })
    }
}

/// Returns the ids of the jobs in `subset`, in increasing order.
fn members(subset: usize) -> impl Iterator<Item = usize> {
    let mut rest = subset;
    std::iter::from_fn(move || {
        if rest == 0 {
            return None;
        }
        let job = rest.trailing_zeros() as usize;
        rest &= rest - 1;
        Some(job)
    })
}
