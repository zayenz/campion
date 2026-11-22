//! Smith's rule for 1‖ΣwjCj: weighted shortest processing time first.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, smith};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
//! let long = builder.add_job(3)?;
//! builder.add_job(1)?;
//! builder.set_weight(long, 2)?;
//! let instance = builder.build()?;
//!
//! // The short job has ratio 1/1 > 2/3, so it goes first: 1·1 + 2·4 = 9.
//! let sequence = smith::solve(&instance)?;
//! assert_eq!(sequence.order, [JobId::new(1), JobId::new(0)]);
//! assert_eq!(sequence.value, 9);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Ordering;

use crate::class::{ClassError, refuse_outside_class};
use crate::model::{Instance, JobId, MachineId, Objective};
use crate::sequence::{Sequence, run_in_order};

/// Minimises the weighted completion Σ w_j·C_j on one machine by running the
/// jobs in non-increasing order of w_j / p_j, ties broken by job id.
///
/// Jobs of processing time 0 come first, in id order, since they complete at
/// 0 there. The ratios are compared by cross-multiplying in `i128`, so they
/// are exact. The rule takes O(n log n) time for n jobs.
///
/// Returns a [`ClassError`] unless the instance is 1‖ΣwjCj: one machine,
/// no release dates, no precedences and the [`Objective::WeightedCompletion`]
/// objective. A preemptive instance is accepted, and the schedule does not
/// preempt.
pub fn solve(instance: &Instance) -> Result<Sequence, ClassError> {
    refuse_outside_class(instance, Objective::WeightedCompletion)?;
    let mut order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    order.sort_by(|&first, &second| higher_ratio_first(instance, first, second).then(first.cmp(&second)));
    Ok(run_in_order(instance, order))
}

/// Orders a job of processing time 0 before others, and otherwise the job of
/// larger w / p first.
fn higher_ratio_first(instance: &Instance, first: JobId, second: JobId) -> Ordering {
    let processing_time = |job| i128::from(instance.duration(job, MachineId::new(0)));
    let weight = |job| i128::from(instance.weight(job));
    let (first_time, second_time) = (processing_time(first), processing_time(second));
    match (first_time == 0, second_time == 0) {
        (true, true) => Ordering::Equal,
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        // w_1 / p_1 > w_2 / p_2 exactly when w_2·p_1 < w_1·p_2.
        (false, false) => (weight(second) * first_time).cmp(&(weight(first) * second_time)),
    }
}
