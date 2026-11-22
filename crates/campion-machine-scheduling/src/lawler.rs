//! Lawler's backward algorithm for 1|prec|fmax: the least largest job cost on
//! one machine under precedences.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, Step, lawler};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::MaxCost);
//! let first = builder.add_job(2)?;
//! let second = builder.add_job(3)?;
//! let third = builder.add_job(1)?;
//! builder.set_due_date(first, 3)?;
//! builder.set_due_date(second, 4)?;
//! builder.set_step_cost(third, &[Step { time: 0, cost: 0 }, Step { time: 5, cost: 4 }])?;
//! builder.add_precedence(second, first)?;
//! let instance = builder.build()?;
//!
//! // At time 6, job 0 costs 6 − 3 = 3 and job 2 costs 4, so job 0 runs last.
//! // At time 4, jobs 1 and 2 both cost 0, and job 2, of larger id, runs
//! // before job 0.
//! let sequence = lawler::solve(&instance)?;
//! assert_eq!(sequence.order, [JobId::new(1), JobId::new(2), JobId::new(0)]);
//! assert_eq!(sequence.value, 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Reverse;

use crate::class::{ClassError, refuse_outside_class_allowing_precedences};
use crate::model::{Instance, JobId, MachineId, Objective};
use crate::sequence::{Sequence, run_in_order};

/// Minimises the largest job cost max f_j(C_j) on one machine, where each job
/// runs after its predecessors.
///
/// The algorithm fills the order from the back. With T the total processing
/// time of the jobs not yet placed, it places last among them the job whose
/// successors are all placed and whose cost at T is least, the one of largest
/// id among equally cheap jobs. Each cost function is non-decreasing, so no
/// other choice can complete at T more cheaply. It takes O(n² + e) cost
/// evaluations and steps for n jobs and e precedences; a step table costs a
/// binary search per evaluation.
///
/// With unit weights and no precedences, fmax is Lmax and the order is the
/// earliest due date order of [`edd`](crate::edd).
///
/// Returns a [`ClassError`] unless the instance is 1|prec|fmax: one machine,
/// no release dates and the [`Objective::MaxCost`] objective. A preemptive
/// instance is accepted, and the schedule does not preempt.
pub fn solve(instance: &Instance) -> Result<Sequence, ClassError> {
    refuse_outside_class_allowing_precedences(instance, Objective::MaxCost)?;
    Ok(run_in_order(instance, backward_order(instance)))
}

/// Returns the order that Lawler's rule builds from the back.
fn backward_order(instance: &Instance) -> Vec<JobId> {
    let job_count = instance.job_count();
    let duration = |job: JobId| instance.duration(job, MachineId::new(0));
    let mut predecessors = vec![Vec::new(); job_count];
    let mut unplaced_successors = vec![0_usize; job_count];
    for precedence in instance.precedences() {
        predecessors[precedence.after.index()].push(precedence.before);
        unplaced_successors[precedence.before.index()] += 1;
    }
    // The jobs not yet placed whose successors are all placed.
    let mut candidates: Vec<JobId> = (0..job_count)
        .map(JobId::new)
        .filter(|job| unplaced_successors[job.index()] == 0)
        .collect();
    // The builder keeps the sum of the processing times within its horizon.
    let mut completion: i64 = (0..job_count).map(JobId::new).map(duration).sum();
    let mut reversed_order = Vec::with_capacity(job_count);
    // The precedences are acyclic, so the candidates run out only once every
    // job is placed.
    while let Some(position) = cheapest_at(instance, &candidates, completion) {
        let job = candidates.swap_remove(position);
        reversed_order.push(job);
        completion -= duration(job);
        for &before in &predecessors[job.index()] {
            unplaced_successors[before.index()] -= 1;
            if unplaced_successors[before.index()] == 0 {
                candidates.push(before);
            }
        }
    }
    reversed_order.reverse();
    reversed_order
}

/// Returns the position in `candidates` of the job that costs least when it
/// completes at `completion`, the one of largest id among equally cheap jobs,
/// or `None` if there are no candidates.
fn cheapest_at(instance: &Instance, candidates: &[JobId], completion: i64) -> Option<usize> {
    let cost = |job: JobId| {
        instance
            .cost_function(job)
            .expect("the builder requires a due date or step table for the maximum cost")
            .at(completion)
            .expect("the builder keeps every cost within the horizon in range")
    };
    candidates
        .iter()
        .enumerate()
        .min_by_key(|&(_, &job)| (cost(job), Reverse(job)))
        .map(|(position, _)| position)
}
