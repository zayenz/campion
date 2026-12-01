//! Jackson's preemptive schedule for 1|rj,pmtn|Lmax: the least maximum
//! lateness on one machine when jobs have release dates and may be
//! preempted.
//!
//! ```
//! use campion_machine_scheduling::{Instance, JobId, Machines, Objective, jps};
//!
//! let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
//! let long = builder.add_job(4)?;
//! let urgent = builder.add_job(2)?;
//! builder.set_release_date(urgent, 1)?;
//! builder.set_due_date(long, 6)?;
//! builder.set_due_date(urgent, 2)?;
//! builder.allow_preemption();
//! let instance = builder.build()?;
//!
//! // Job 1 preempts job 0 at time 1 and completes at 3, one late. Job 1 alone
//! // proves that no schedule does better: 1 + 2 − 2 = 1.
//! let result = jps::solve(&instance)?;
//! assert_eq!(result.value, 1);
//! assert_eq!(result.schedule.len(), 3);
//! assert_eq!(result.witness, [JobId::new(1)]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use crate::class::{ClassError, refuse_outside_preemptive_class};
use crate::model::{Instance, JobId, Objective, Schedule};
use crate::sequence::due_date;
use crate::unary::JpsWorkspace;

/// A preemptive schedule on one machine with a set of jobs that proves it
/// optimal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreemptiveSchedule {
    /// The pieces in time order, all on machine 0.
    pub schedule: Schedule,
    /// The maximum lateness of the schedule, or 0 without jobs.
    pub value: i64,
    /// The witness Ω in increasing order of job id, whose bound
    /// min r(Ω) + p(Ω) − max d(Ω) equals `value`. It is empty without jobs.
    pub witness: Vec<JobId>,
}

/// Minimises the maximum lateness on one machine with release dates and
/// preemption, by Jackson's preemptive schedule as
/// [`JpsWorkspace::solve`] computes it.
///
/// Returns a [`ClassError`] unless the instance is 1|rj,pmtn|Lmax: one
/// machine, no precedences, the [`Objective::MaxLateness`] objective and
/// preemption allowed.
pub fn solve(instance: &Instance) -> Result<PreemptiveSchedule, ClassError> {
    refuse_outside_preemptive_class(instance, Objective::MaxLateness)?;
    let jobs = (0..instance.job_count()).map(JobId::new);
    let release_dates: Vec<i64> = jobs.clone().map(|job| instance.release_date(job)).collect();
    let processing_times: Vec<i64> = jobs
        .clone()
        .map(|job| instance.processing_time(job).expect("the machine is single"))
        .collect();
    let due_dates: Vec<i64> = jobs.map(|job| due_date(instance, job)).collect();
    let mut workspace = JpsWorkspace::new();
    workspace
        .solve(&release_dates, &processing_times, &due_dates)
        .expect("the builder keeps processing times non-negative and every time and lateness in range");
    Ok(PreemptiveSchedule {
        schedule: workspace.schedule().to_vec(),
        value: workspace.max_lateness().unwrap_or(0),
        witness: workspace.witness().to_vec(),
    })
}
