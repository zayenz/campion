//! Graham's longest processing time rule for P‖Cmax: list scheduling with
//! the longest jobs first, within 4/3 − 1/(3m) of the least makespan.
//!
//! ```
//! use campion_machine_scheduling::{Instance, Machines, Objective, lpt};
//!
//! let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
//! for time in [1, 1, 2] {
//!     builder.add_job(time)?;
//! }
//! let instance = builder.build()?;
//!
//! // Job 2 runs alone on machine 0, and jobs 0 and 1 share machine 1.
//! let approximation = lpt::solve(&instance)?;
//! assert_eq!(approximation.value, 2);
//! assert_eq!(approximation.lower_bound, 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Reverse;

use crate::class::{ClassError, refuse_outside_identical_class};
use crate::model::{Instance, JobId, Objective};
use crate::parallel::{Approximation, list_schedule, makespan_lower_bound, objective_value, processing_time};

/// Approximates the least makespan on one or identical machines by list
/// scheduling the jobs in non-increasing order of processing time, ties broken
/// by job id: each job runs on the machine that becomes free first, the one
/// of lowest id among machines free at once.
///
/// The makespan is at most 4/3 − 1/(3m) times the optimum on m machines
/// (Graham 1969). The lower bound is max(p_max, ⌈Σp / m⌉). The rule takes
/// O(n log n) time for n jobs.
///
/// Returns a [`ClassError`] unless the instance is P‖Cmax: one or identical
/// machines, no release dates, no precedences and the
/// [`Objective::Makespan`] objective. A preemptive instance is accepted, and
/// the schedule does not preempt.
pub fn solve(instance: &Instance) -> Result<Approximation, ClassError> {
    refuse_outside_identical_class(instance, Objective::Makespan)?;
    let mut order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    order.sort_by_key(|&job| (Reverse(processing_time(instance, job)), job));
    let schedule = list_schedule(instance, &order);
    Ok(Approximation {
        value: objective_value(instance, &schedule),
        lower_bound: makespan_lower_bound(instance),
        schedule,
    })
}
