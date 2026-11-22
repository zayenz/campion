//! Lawler and Moore's dynamic program for 1‖ΣwjUj: the least total weight of
//! late jobs on one machine.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, lawler_moore};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::WeightedLateJobs);
//! for (processing_time, due_date, weight) in [(2, 2, 1), (3, 4, 5), (1, 4, 1)] {
//!     let job = builder.add_job(processing_time)?;
//!     builder.set_due_date(job, due_date)?;
//!     builder.set_weight(job, weight)?;
//! }
//! let instance = builder.build()?;
//!
//! // Jobs 0 and 1 cannot both be on time, and job 1 weighs more: job 1
//! // completes at 3 and job 2 at 4, on time, and job 0 late at 6.
//! let sequence = lawler_moore::solve(&instance)?;
//! assert_eq!(sequence.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
//! assert_eq!(sequence.value, 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::class::{ClassError, refuse_outside_class};
use crate::model::{Instance, JobId, MachineId, Objective};
use crate::sequence::{Sequence, due_date, due_date_order, on_time_then_late, run_in_order};

/// The most cells the program's table may have, n·(T + 1) for n jobs and
/// T = min(Σ p_j, max d_j). The table holds one byte per cell, so at this
/// size it takes 64 MiB and a solve about a second.
pub const MAX_TABLE_CELLS: u64 = 1 << 26;

/// Minimises the total weight Σ w_j of the late jobs, those with C_j > d_j, on
/// one machine.
///
/// Some optimal schedule runs its on-time jobs first in non-decreasing order
/// of due date, so the program considers the jobs in that order, ties broken
/// by job id. After each job it knows, for each total processing time t up to
/// T = min(Σ p_j, max d_j), the largest weight of an on-time set of the jobs so
/// far that takes exactly t; a job joins a set only if it then completes by
/// its due date. The heaviest on-time set runs first in due-date order, then
/// the late jobs in id order. Among equally heavy choices the program keeps a
/// job late. It takes O(n·T) time and space for n jobs.
///
/// Returns [`LawlerMooreError::OutsideClass`] unless the instance is
/// 1‖ΣwjUj: one machine, no release dates, no precedences and the
/// [`Objective::WeightedLateJobs`] objective. Returns
/// [`LawlerMooreError::TableTooLarge`] without solving if n·(T + 1) is above
/// [`MAX_TABLE_CELLS`]. A preemptive instance is accepted, and the schedule
/// does not preempt.
pub fn solve(instance: &Instance) -> Result<Sequence, LawlerMooreError> {
    refuse_outside_class(instance, Objective::WeightedLateJobs)?;
    let order = due_date_order(instance);
    let capacity = table_capacity(instance)?;
    let table = Table::fill(instance, &order, capacity);
    let on_time = table.heaviest_on_time_set(instance, &order);
    Ok(run_in_order(instance, on_time_then_late(instance, on_time)))
}

/// The reason [`solve`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LawlerMooreError {
    /// The instance is not 1‖ΣwjUj.
    OutsideClass(ClassError),
    /// The table would have `cells` cells, more than [`MAX_TABLE_CELLS`].
    TableTooLarge { cells: u128 },
}

impl From<ClassError> for LawlerMooreError {
    fn from(error: ClassError) -> Self {
        Self::OutsideClass(error)
    }
}

impl Display for LawlerMooreError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideClass(error) => error.fmt(formatter),
            Self::TableTooLarge { cells } => write!(
                formatter,
                "the dynamic program needs {cells} table cells, more than its limit of {MAX_TABLE_CELLS}"
            ),
        }
    }
}

impl Error for LawlerMooreError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::OutsideClass(error) => Some(error),
            Self::TableTooLarge { .. } => None,
        }
    }
}

/// Returns T = min(Σ p_j, max d_j), the largest total processing time of an
/// on-time set worth tracking, or the refusal if the table would be too large.
fn table_capacity(instance: &Instance) -> Result<usize, LawlerMooreError> {
    let jobs = (0..instance.job_count()).map(JobId::new);
    // The builder keeps the sum of the processing times within its horizon.
    let total_time: i64 = jobs.clone().map(|job| instance.duration(job, MachineId::new(0))).sum();
    let latest_due_date = jobs.map(|job| due_date(instance, job)).max().unwrap_or(0);
    let capacity = total_time.min(latest_due_date);
    let cells = instance.job_count() as u128 * (capacity as u128 + 1);
    if cells > u128::from(MAX_TABLE_CELLS) {
        return Err(LawlerMooreError::TableTooLarge { cells });
    }
    Ok(usize::try_from(capacity).expect("the table fits in memory"))
}

/// The filled dynamic program over the jobs in due-date order.
struct Table {
    /// The largest weight of an on-time set of all jobs that takes exactly
    /// each total time from 0 to the capacity, or `None` if no set does.
    heaviest: Vec<Option<i64>>,
    /// For each position in the order, row-major, whether the job there
    /// joined the heaviest set of each total time when it was considered.
    joined: Vec<bool>,
}

impl Table {
    /// Considers each job of `order` in turn, for total times up to
    /// `capacity`.
    fn fill(instance: &Instance, order: &[JobId], capacity: usize) -> Self {
        let width = capacity + 1;
        let mut heaviest = vec![None; width];
        heaviest[0] = Some(0);
        let mut joined = vec![false; order.len() * width];
        for (position, &job) in order.iter().enumerate() {
            let processing_time = processing_time(instance, job);
            let latest_total = capacity.min(usize::try_from(due_date(instance, job)).unwrap_or(usize::MAX));
            let row = &mut joined[position * width..(position + 1) * width];
            // Downwards, so that each set without the job is read before the
            // job can join it.
            for total in (processing_time..=latest_total).rev() {
                let Some(without) = heaviest[total - processing_time] else {
                    continue;
                };
                // The builder keeps the total weight below i64::MAX.
                let with = without + instance.weight(job);
                if heaviest[total].is_none_or(|current| with > current) {
                    heaviest[total] = Some(with);
                    row[total] = true;
                }
            }
        }
        Self { heaviest, joined }
    }

    /// Returns the jobs of the heaviest on-time set, in the order's sequence,
    /// taking the smallest total time among equally heavy sets.
    fn heaviest_on_time_set(&self, instance: &Instance, order: &[JobId]) -> Vec<JobId> {
        let width = self.heaviest.len();
        let mut total = (0..width)
            .filter(|&total| self.heaviest[total].is_some())
            .max_by_key(|&total| (self.heaviest[total], Reverse(total)))
            .expect("the empty set takes total time 0");
        let mut on_time = Vec::new();
        for (position, &job) in order.iter().enumerate().rev() {
            if self.joined[position * width + total] {
                on_time.push(job);
                total -= processing_time(instance, job);
            }
        }
        on_time.reverse();
        on_time
    }
}

fn processing_time(instance: &Instance, job: JobId) -> usize {
    usize::try_from(instance.duration(job, MachineId::new(0))).expect("processing times are non-negative")
}
