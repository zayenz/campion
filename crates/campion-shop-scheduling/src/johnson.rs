//! Johnson's rule for F2‖Cmax.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_shop_scheduling::{Instance, JobId, MachineId, Shop, Visit, johnson};
//!
//! let visits = |first, second| {
//!     [
//!         Visit { machine: MachineId::new(0), processing_time: first },
//!         Visit { machine: MachineId::new(1), processing_time: second },
//!     ]
//! };
//! let mut builder = Instance::builder(Shop::Flow, 2);
//! builder.add_job(&visits(3, 6))?;
//! builder.add_job(&visits(5, 2))?;
//! builder.add_job(&visits(1, 2))?;
//! let instance = builder.build()?;
//!
//! let schedule = johnson::solve(&instance)?;
//! assert_eq!(schedule.order, [JobId::new(2), JobId::new(0), JobId::new(1)]);
//! assert_eq!(schedule.makespan, 12);
//! let solution = Solution::new(schedule.selection, schedule.makespan).unwrap();
//! assert_eq!(instance.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::cmp::Reverse;

use crate::class::{ClassError, refuse_other_machine_count, refuse_other_shop};
use crate::model::{Instance, JobId, Shop};
use crate::permutation::{PermutationSchedule, schedule_permutation};

/// Minimises the makespan of a flow shop on two machines.
///
/// The rule runs first the jobs whose time on machine 0 is at most their time
/// on machine 1, in non-decreasing order of the time on machine 0, then the
/// other jobs, in non-increasing order of the time on machine 1. Ties are
/// broken by job id. Both machines run this one order, which is optimal for
/// F2‖Cmax (Johnson 1954). The rule takes O(n log n) time for n jobs.
///
/// Returns a [`ClassError`] unless the instance is a flow shop on two
/// machines.
pub fn solve(instance: &Instance) -> Result<PermutationSchedule, ClassError> {
    refuse_other_shop(instance, Shop::Flow)?;
    refuse_other_machine_count(instance, 2)?;
    let time = |job: JobId, machine: usize| {
        let operation = instance
            .job_operations(job)
            .nth(machine)
            .expect("a flow-shop job visits both machines");
        instance.operation(operation).processing_time
    };
    let (mut order, mut rest): (Vec<JobId>, Vec<JobId>) = (0..instance.job_count())
        .map(JobId::new)
        .partition(|&job| time(job, 0) <= time(job, 1));
    order.sort_by_key(|&job| (time(job, 0), job));
    rest.sort_by_key(|&job| (Reverse(time(job, 1)), job));
    order.append(&mut rest);
    Ok(schedule_permutation(instance, order))
}
