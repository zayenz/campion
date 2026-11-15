//! Jackson's earliest due date rule for 1‖Lmax.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, edd};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
//! let first = builder.add_job(2)?;
//! let second = builder.add_job(3)?;
//! builder.set_due_date(first, 6)?;
//! builder.set_due_date(second, 2)?;
//! let instance = builder.build()?;
//!
//! // Job 1 completes at 3, one late, and job 0 at 5, one early.
//! let sequence = edd::solve(&instance)?;
//! assert_eq!(sequence.order, [JobId::new(1), JobId::new(0)]);
//! assert_eq!(sequence.value, 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::model::{Instance, JobId, Objective};
use crate::sequence::{ClassError, Sequence, refuse_outside_class, run_in_order};

/// Minimises the maximum lateness max (C_j − d_j) on one machine by running
/// the jobs in non-decreasing order of due date, ties broken by job id. The
/// rule takes O(n log n) time for n jobs.
///
/// Returns a [`ClassError`] unless the instance is 1‖Lmax: one machine, no
/// release dates, no precedences and the [`Objective::MaxLateness`]
/// objective. A preemptive instance is accepted, and the schedule does not
/// preempt.
pub fn solve(instance: &Instance) -> Result<Sequence, ClassError> {
    refuse_outside_class(instance, Objective::MaxLateness)?;
    let mut order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    order.sort_by_key(|&job| {
        let due_date = instance
            .due_date(job)
            .expect("the builder requires due dates for the maximum lateness");
        (due_date, job)
    });
    Ok(run_in_order(instance, order))
}
