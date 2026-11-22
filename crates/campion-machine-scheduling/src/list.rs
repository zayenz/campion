//! Graham's list scheduling for P‖Cmax: each job in id order on the machine
//! that becomes free first, within 2 − 1/m of the least makespan.
//!
//! ```
//! use campion_machine_scheduling::{Instance, Machines, Objective, list};
//!
//! let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
//! for time in [1, 1, 2] {
//!     builder.add_job(time)?;
//! }
//! let instance = builder.build()?;
//!
//! // Jobs 0 and 1 take both machines over [0, 1), and job 2 follows on
//! // machine 0, which the optimum of 2 would give to job 1 alone.
//! let approximation = list::solve(&instance)?;
//! assert_eq!(approximation.value, 3);
//! assert_eq!(approximation.lower_bound, 2);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::class::{ClassError, refuse_outside_identical_class};
use crate::model::{Instance, JobId, Objective};
use crate::parallel::{Approximation, list_schedule, makespan_lower_bound, objective_value};

/// Approximates the least makespan on one or identical machines by running
/// the jobs in id order, each on the machine that becomes free first, the one
/// of lowest id among machines free at once.
///
/// The makespan is at most 2 − 1/m times the optimum on m machines (Graham
/// 1966): the job that completes last starts no later than the average load
/// of the other jobs. The lower bound is max(p_max, ⌈Σp / m⌉). The rule takes
/// O(n log m) time for n jobs.
///
/// Returns a [`ClassError`] unless the instance is P‖Cmax: one or identical
/// machines, no release dates, no precedences and the
/// [`Objective::Makespan`] objective. A preemptive instance is accepted, and
/// the schedule does not preempt.
pub fn solve(instance: &Instance) -> Result<Approximation, ClassError> {
    refuse_outside_identical_class(instance, Objective::Makespan)?;
    let order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    let schedule = list_schedule(instance, &order);
    Ok(Approximation {
        value: objective_value(instance, &schedule),
        lower_bound: makespan_lower_bound(instance),
        schedule,
    })
}
