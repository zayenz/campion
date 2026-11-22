//! R‖ΣCj as an assignment: the least total completion on unrelated machines,
//! certified by the assignment's potentials.
//!
//! ```
//! use campion_graph::assignment::DenseInstance;
//! use campion_machine_scheduling::{Instance, Machines, Objective, assignment};
//!
//! let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::WeightedCompletion);
//! for times in [[1, 4], [2, 1], [3, 3]] {
//!     builder.add_unrelated_job(&times)?;
//! }
//! let instance = builder.build()?;
//!
//! // Machine 0 runs job 0, which completes at 1, and machine 1 runs job 1,
//! // then job 2, which complete at 1 and 4: 1 + 1 + 4 = 6.
//! let result = assignment::solve(&instance)?;
//! assert_eq!(result.value, 6);
//!
//! // The potentials prove the job-to-slot assignment optimal.
//! let costs = assignment::slot_costs(&instance)?;
//! let slots = assignment::slot_count(&instance);
//! let matrix = DenseInstance::new(3, slots, &costs)?;
//! let certificate = &result.certificate;
//! let proof = matrix.check_potentials(
//!     &certificate.columns,
//!     &certificate.row_potentials,
//!     &certificate.column_potentials,
//! );
//! assert_eq!(proof, Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::assignment::{self as graph_assignment, AssignmentOutcome, DenseAssignment};

use crate::class::{ClassError, refuse_outside_unrelated_class, refuse_unequal_weights};
use crate::model::{Instance, JobId, MachineId, Objective, Piece, Schedule};
use crate::parallel::objective_value;

/// The most cells the slot cost matrix may have, n·m·n for n jobs on m
/// machines. At this size it takes 128 MiB.
pub const MAX_MATRIX_CELLS: u64 = 1 << 24;

/// A schedule on unrelated machines that its assignment proves optimal.
#[derive(Debug, Clone, PartialEq)]
pub struct AssignmentSchedule {
    /// One piece per job, in job order.
    pub schedule: Schedule,
    /// The objective value of the schedule.
    pub value: i64,
    /// The optimal assignment of jobs, the matrix rows, to slots, the matrix
    /// columns, of [`slot_costs`], with the row and column potentials that
    /// [`DenseInstance::check_potentials`](campion_graph::assignment::DenseInstance::check_potentials)
    /// accepts as its certificate. Its cost is Σ C_j, which `value` multiplies
    /// by the common weight.
    pub certificate: DenseAssignment<i64>,
}

/// Minimises the total completion Σ C_j on one, identical, uniform or
/// unrelated machines by reducing it to an assignment (Brucker).
///
/// A job in the k-th last position on machine i delays itself and the k − 1
/// jobs after it, so it adds k·p_ij to the sum, where p_ij is its duration on
/// that machine. A least-cost assignment of the jobs to the slots (i, k), as
/// [`slot_costs`] prices them, is therefore an optimal schedule: each machine
/// runs its jobs back to back from 0, from the highest position down. With
/// equal weights w, the weighted completion is w·Σ C_j, so the same schedule is
/// optimal. The assignment takes O(n²·mn) time and O(mn²) space for n jobs on
/// m machines.
///
/// Returns [`AssignmentError::OutsideClass`] unless the instance has no
/// release dates, no precedences, no preemption, equal weights and the
/// [`Objective::WeightedCompletion`] objective,
/// [`AssignmentError::MatrixTooLarge`] or [`AssignmentError::CostRange`] as
/// [`slot_costs`] does, and [`AssignmentError::CostRange`] also when the slot
/// costs are too large for the assignment's arithmetic, as the range section
/// of [`campion_graph::assignment`] describes.
pub fn solve(instance: &Instance) -> Result<AssignmentSchedule, AssignmentError> {
    refuse_outside_unrelated_class(instance, Objective::WeightedCompletion)?;
    refuse_unequal_weights(instance)?;
    let costs = slot_costs(instance)?;
    let job_count = u32::try_from(instance.job_count()).expect("the matrix limit bounds the jobs");
    let outcome = graph_assignment::dense_minimum_assignment(job_count, slot_count(instance), &costs).map_err(
        |error| match error {
            graph_assignment::AssignmentError::Overflow => AssignmentError::CostRange,
            other => unreachable!("the slot costs fit the assignment's input: {other}"),
        },
    )?;
    let AssignmentOutcome::Optimal(certificate) = outcome else {
        unreachable!("every job may take every slot");
    };
    let schedule = schedule_from_slots(instance, &certificate.columns);
    Ok(AssignmentSchedule {
        value: objective_value(instance, &schedule),
        schedule,
        certificate,
    })
}

/// Returns the number of slots, m·n for n jobs on m machines, which is the
/// number of columns of [`slot_costs`].
///
/// # Panics
///
/// Panics if the count does not fit in a `u32`, which the matrix limit of
/// [`slot_costs`] rules out.
pub fn slot_count(instance: &Instance) -> u32 {
    let slots = instance.machine_count() * instance.job_count();
    u32::try_from(slots).expect("the slot count fits in a u32")
}

/// Returns the cost of putting each job in each slot, row-major: one row per
/// job and one column per slot. Column i·n + k − 1, for n jobs, is the k-th
/// last position on machine i, and putting job j there costs k·p_ij.
///
/// Returns [`AssignmentError::MatrixTooLarge`] if the matrix would have more
/// than [`MAX_MATRIX_CELLS`] cells, and [`AssignmentError::CostRange`] unless
/// the largest cost, n·p_ij, is below `i64::MAX`, which the assignment reads
/// as a forbidden pair.
pub fn slot_costs(instance: &Instance) -> Result<Vec<i64>, AssignmentError> {
    let (job_count, machine_count) = (instance.job_count(), instance.machine_count());
    let cells = job_count as u128 * machine_count as u128 * job_count as u128;
    if cells > u128::from(MAX_MATRIX_CELLS) {
        return Err(AssignmentError::MatrixTooLarge { cells });
    }
    let jobs = (0..job_count).map(JobId::new);
    let longest = jobs
        .clone()
        .flat_map(|job| (0..machine_count).map(move |machine| instance.duration(job, MachineId::new(machine))))
        .max()
        .unwrap_or(0);
    if longest
        .checked_mul(job_count as i64)
        .is_none_or(|cost| cost == i64::MAX)
    {
        return Err(AssignmentError::CostRange);
    }
    let mut costs = Vec::with_capacity(cells as usize);
    for job in jobs {
        for machine in (0..machine_count).map(MachineId::new) {
            let duration = instance.duration(job, machine);
            costs.extend((1..=job_count as i64).map(|position| position * duration));
        }
    }
    Ok(costs)
}

/// The reason [`solve`] or [`slot_costs`] refused an instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentError {
    /// The instance is not R‖ΣCj.
    OutsideClass(ClassError),
    /// The slot cost matrix would have `cells` cells, more than
    /// [`MAX_MATRIX_CELLS`].
    MatrixTooLarge { cells: u128 },
    /// A slot cost is so large that the assignment could overflow.
    CostRange,
}

impl From<ClassError> for AssignmentError {
    fn from(error: ClassError) -> Self {
        Self::OutsideClass(error)
    }
}

impl Display for AssignmentError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::OutsideClass(error) => error.fmt(formatter),
            Self::MatrixTooLarge { cells } => write!(
                formatter,
                "the assignment needs {cells} matrix cells, more than its limit of {MAX_MATRIX_CELLS}"
            ),
            Self::CostRange => write!(formatter, "the processing times are too large to assign safely"),
        }
    }
}

impl Error for AssignmentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::OutsideClass(error) => Some(error),
            Self::MatrixTooLarge { .. } | Self::CostRange => None,
        }
    }
}

/// Runs the jobs that `columns` puts on each machine back to back from 0,
/// from the highest position down, and returns one piece per job, in job
/// order. `columns` holds each job's slot, as numbered by [`slot_costs`].
fn schedule_from_slots(instance: &Instance, columns: &[Option<u32>]) -> Schedule {
    let job_count = instance.job_count();
    // Per machine, its jobs by position, the k-th last at index k − 1.
    let mut positions = vec![vec![None; job_count]; instance.machine_count()];
    for (index, column) in columns.iter().enumerate() {
        let slot = column.expect("the jobs, the smaller side, are all assigned") as usize;
        positions[slot / job_count][slot % job_count] = Some(JobId::new(index));
    }
    let mut schedule = Vec::with_capacity(job_count);
    for (machine, jobs) in positions
        .iter()
        .enumerate()
        .map(|(index, jobs)| (MachineId::new(index), jobs))
    {
        let mut start = 0;
        for &job in jobs.iter().rev().flatten() {
            // No machine runs longer than the builder's horizon.
            let end = start + instance.duration(job, machine);
            schedule.push(Piece {
                machine,
                job,
                start,
                end,
            });
            start = end;
        }
    }
    schedule.sort_unstable_by_key(|piece| piece.job);
    schedule
}
