//! The shortest processing time rule for P‖ΣCj: the least total completion
//! on identical machines.
//!
//! ```
//! use campion_machine_scheduling::{Instance, Machines, Objective, spt};
//!
//! let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::WeightedCompletion);
//! for time in [3, 1, 2] {
//!     builder.add_job(time)?;
//! }
//! let instance = builder.build()?;
//!
//! // Jobs 1 and 2 start at 0 and complete at 1 and 2, and job 0 follows job 1
//! // to complete at 4: 1 + 2 + 4 = 7.
//! let result = spt::solve(&instance)?;
//! assert_eq!(result.value, 7);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::class::{ClassError, refuse_outside_identical_class, refuse_unequal_weights};
use crate::model::{Instance, JobId, Objective};
use crate::parallel::{ParallelSchedule, list_schedule, objective_value, processing_time};

/// Minimises the total completion Σ C_j on one or identical machines by list
/// scheduling the jobs in non-decreasing order of processing time, ties broken
/// by job id: each job runs on the machine that becomes free first, the one
/// of lowest id among machines free at once.
///
/// The order is optimal (Conway, Maxwell and Miller 1967): the k-th last job
/// on a machine adds its processing time k times to the sum, and taking the
/// shortest job next onto the machine that is free first keeps the long jobs
/// on the small multipliers. With equal weights w, the weighted completion is
/// w·Σ C_j, so the same schedule is optimal. The rule takes O(n log n) time
/// for n jobs.
///
/// The schedule has one piece per job, in job order.
///
/// Returns a [`ClassError`] unless the instance is P‖ΣCj: one or identical
/// machines, no release dates, no precedences, equal weights and the
/// [`Objective::WeightedCompletion`] objective. A preemptive instance is
/// accepted, since preemption cannot lower the total completion here, and the
/// schedule does not preempt.
pub fn solve(instance: &Instance) -> Result<ParallelSchedule, ClassError> {
    refuse_outside_identical_class(instance, Objective::WeightedCompletion)?;
    refuse_unequal_weights(instance)?;
    let mut order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    order.sort_by_key(|&job| (processing_time(instance, job), job));
    let schedule = list_schedule(instance, &order);
    Ok(ParallelSchedule {
        value: objective_value(instance, &schedule),
        schedule,
    })
}
