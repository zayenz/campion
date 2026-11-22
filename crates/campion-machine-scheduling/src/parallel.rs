//! What the identical-machine rules share: their results, the makespan lower
//! bound and list scheduling.

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::model::{Instance, JobId, MachineId, Piece, Schedule};

/// A schedule on one or identical machines that its rule proves optimal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParallelSchedule {
    /// The pieces, ordered by job, then start.
    pub schedule: Schedule,
    /// The objective value of the schedule.
    pub value: i64,
}

/// A heuristic schedule on one or identical machines, with a lower bound on
/// the optimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Approximation {
    /// One piece per job, in job order.
    pub schedule: Schedule,
    /// The objective value of the schedule.
    pub value: i64,
    /// A lower bound on the least objective value of any schedule, at most
    /// `value`.
    pub lower_bound: i64,
}

/// Returns max(p_max, ⌈Σp / m⌉) for m machines, or 0 without jobs. No
/// schedule, even a preemptive one, completes every job sooner, and
/// McNaughton's wrap-around reaches it with preemption.
pub(crate) fn makespan_lower_bound(instance: &Instance) -> i64 {
    let machine_count = instance.machine_count() as i64;
    let processing_times = (0..instance.job_count()).map(|index| processing_time(instance, JobId::new(index)));
    let longest = processing_times.clone().max().unwrap_or(0);
    // The builder keeps the sum of the processing times within its horizon.
    let total: i64 = processing_times.sum();
    let average = total / machine_count + i64::from(total % machine_count != 0);
    longest.max(average)
}

/// Runs the jobs in `order`, which holds each job once, each on the machine
/// that becomes free first, the one of lowest id among machines free at once.
/// Returns one piece per job, in job order. It takes O(n log m) time for n
/// jobs on m machines.
pub(crate) fn list_schedule(instance: &Instance, order: &[JobId]) -> Schedule {
    let mut free_machines: BinaryHeap<Reverse<(i64, MachineId)>> = (0..instance.machine_count())
        .map(|index| Reverse((0, MachineId::new(index))))
        .collect();
    let mut schedule = Vec::with_capacity(order.len());
    for &job in order {
        let Reverse((start, machine)) = free_machines.pop().expect("the builder requires a machine");
        // No machine runs longer than the sum of the processing times.
        let end = start + processing_time(instance, job);
        schedule.push(Piece {
            machine,
            job,
            start,
            end,
        });
        free_machines.push(Reverse((end, machine)));
    }
    schedule.sort_unstable_by_key(|piece| piece.job);
    schedule
}

/// Returns the objective value of a schedule that holds every job, from the
/// end of each job's last piece.
pub(crate) fn objective_value(instance: &Instance, schedule: &[Piece]) -> i64 {
    let mut completions = vec![0; instance.job_count()];
    for piece in schedule {
        let completion = &mut completions[piece.job.index()];
        *completion = (*completion).max(piece.end);
    }
    instance.objective_value(&completions)
}

/// Returns p_j, which a job takes on every machine of one or identical
/// machines.
pub(crate) fn processing_time(instance: &Instance, job: JobId) -> i64 {
    instance.duration(job, MachineId::new(0))
}
