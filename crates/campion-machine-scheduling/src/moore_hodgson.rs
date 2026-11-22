//! Moore and Hodgson's algorithm for 1‖ΣUj: the fewest late jobs on one
//! machine.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, moore_hodgson};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::LateJobs);
//! for (processing_time, due_date) in [(2, 2), (3, 4), (1, 4)] {
//!     let job = builder.add_job(processing_time)?;
//!     builder.set_due_date(job, due_date)?;
//! }
//! let instance = builder.build()?;
//!
//! // Job 1 completes late at 5 after job 0, so it gives way: jobs 0 and 2
//! // complete on time at 2 and 3, and job 1 late at 6.
//! let sequence = moore_hodgson::solve(&instance)?;
//! assert_eq!(sequence.order, [JobId::new(0), JobId::new(2), JobId::new(1)]);
//! assert_eq!(sequence.value, 1);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::BinaryHeap;

use crate::class::{ClassError, refuse_outside_class};
use crate::model::{Instance, MachineId, Objective};
use crate::sequence::{Sequence, due_date, due_date_order, on_time_then_late, run_in_order};

/// Minimises the number of late jobs, those with C_j > d_j, on one machine.
///
/// The algorithm adds the jobs to an on-time set in non-decreasing order of
/// due date, ties broken by job id. Whenever the job just added would complete
/// after its due date, it drops the longest job of the set, the one of largest
/// id among equally long jobs. The schedule runs the jobs that remain in
/// due-date order, then the dropped ones in id order. It takes O(n log n) time
/// for n jobs.
///
/// Returns a [`ClassError`] unless the instance is 1‖ΣUj: one machine, no
/// release dates, no precedences and the [`Objective::LateJobs`] objective.
/// Weights do not count under that objective. A preemptive instance is
/// accepted, and the schedule does not preempt.
pub fn solve(instance: &Instance) -> Result<Sequence, ClassError> {
    refuse_outside_class(instance, Objective::LateJobs)?;
    let machine = MachineId::new(0);
    // The on-time jobs keyed by processing time, so that the longest is on top.
    let mut on_time = BinaryHeap::new();
    let mut completion = 0;
    for job in due_date_order(instance) {
        let processing_time = instance.duration(job, machine);
        on_time.push((processing_time, job));
        completion += processing_time;
        if completion > due_date(instance, job) {
            let (longest, _) = on_time.pop().expect("the job just added is in the set");
            completion -= longest;
        }
    }
    let mut on_time: Vec<_> = on_time.into_iter().map(|(_, job)| job).collect();
    on_time.sort_by_key(|&job| (due_date(instance, job), job));
    Ok(run_in_order(instance, on_time_then_late(instance, on_time)))
}
