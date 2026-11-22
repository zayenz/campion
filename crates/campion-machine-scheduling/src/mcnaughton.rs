//! McNaughton's wrap-around rule for P|pmtn|Cmax: the least makespan on
//! identical machines when jobs may be preempted.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, MachineId, Machines, Objective, Piece, mcnaughton};
//!
//! let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
//! for time in [3, 2, 3] {
//!     builder.add_job(time)?;
//! }
//! builder.allow_preemption();
//! let instance = builder.build()?;
//!
//! // max(3, ⌈8 / 2⌉) = 4: job 1 runs over [3, 4) on machine 0, then [0, 1) on
//! // machine 1, before job 2.
//! let result = mcnaughton::solve(&instance)?;
//! assert_eq!(result.value, 4);
//! let (first, second) = (MachineId::new(0), MachineId::new(1));
//! assert_eq!(
//!     result.schedule,
//!     [
//!         Piece { machine: first, job: JobId::new(0), start: 0, end: 3 },
//!         Piece { machine: second, job: JobId::new(1), start: 0, end: 1 },
//!         Piece { machine: first, job: JobId::new(1), start: 3, end: 4 },
//!         Piece { machine: second, job: JobId::new(2), start: 1, end: 4 },
//!     ]
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::class::{ClassError, refuse_outside_identical_class};
use crate::model::{Instance, JobId, MachineId, Objective, Piece};
use crate::parallel::{ParallelSchedule, makespan_lower_bound, objective_value, processing_time};

/// Minimises the makespan on one or identical machines with preemption.
///
/// With C = max(p_max, ⌈Σp / m⌉) for m machines, which no schedule beats, the
/// rule fills the machines in turn from time 0 to C with the jobs in id order.
/// A job that does not fit before C on its machine runs to C there, and its
/// rest from time 0 on the next machine. Since p_j ≤ C, the two pieces of a
/// split job never overlap, and each job is split at most once. The split
/// points are integers, and the rule takes O(n + m) time for n jobs on m
/// machines.
///
/// The schedule's pieces are ordered by job, then start, and its value is C.
///
/// Returns a [`ClassError`] unless the instance is P|pmtn|Cmax: one or
/// identical machines, preemption allowed, no release dates, no precedences
/// and the [`Objective::Makespan`] objective.
pub fn solve(instance: &Instance) -> Result<ParallelSchedule, ClassError> {
    refuse_outside_identical_class(instance, Objective::Makespan)?;
    if !instance.allows_preemption() {
        return Err(ClassError::NonPreemptive);
    }
    let makespan = makespan_lower_bound(instance);
    let mut schedule = wrap_around(instance, makespan);
    schedule.sort_unstable_by_key(|piece| (piece.job, piece.start));
    Ok(ParallelSchedule {
        value: objective_value(instance, &schedule),
        schedule,
    })
}

/// Fills the machines in turn up to `makespan` with the jobs in id order, as
/// [`solve`] describes. The makespan must be at least every processing time
/// and at least the total work over the machine count.
fn wrap_around(instance: &Instance, makespan: i64) -> Vec<Piece> {
    let mut pieces = Vec::with_capacity(instance.job_count() + instance.machine_count());
    let mut machine = 0;
    let mut time = 0;
    for job in (0..instance.job_count()).map(JobId::new) {
        let work = processing_time(instance, job);
        // Move on only for a job with work, so that a full last machine takes
        // the jobs without work that follow.
        if time == makespan && work > 0 {
            machine += 1;
            time = 0;
        }
        let piece = |machine: usize, start, end| Piece {
            machine: MachineId::new(machine),
            job,
            start,
            end,
        };
        let end = time + work;
        if end <= makespan {
            pieces.push(piece(machine, time, end));
            time = end;
        } else {
            let rest = end - makespan;
            pieces.push(piece(machine, time, makespan));
            pieces.push(piece(machine + 1, 0, rest));
            machine += 1;
            time = rest;
        }
    }
    pieces
}
