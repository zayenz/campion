//! What the single-machine sequencing rules share: the class of instances they
//! accept and the schedule that runs a job order back to back.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::model::{Instance, JobId, MachineId, Machines, Objective, Piece, Schedule};

/// A schedule on one machine that runs the jobs back to back from time 0.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sequence {
    /// The jobs in the order the machine runs them.
    pub order: Vec<JobId>,
    /// One piece per job, in job order.
    pub schedule: Schedule,
    /// The objective value of the schedule.
    pub value: i64,
}

/// The reason a sequencing rule refused an instance outside the α|β|γ class it
/// solves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassError {
    /// The machine environment is not [`Machines::Single`].
    MachineEnvironment,
    /// Some job has a release date after 0.
    ReleaseDates,
    /// The instance has precedences.
    Precedences,
    /// The rule minimises `required`, not the instance's objective `found`.
    Objective { required: Objective, found: Objective },
}

impl Display for ClassError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::MachineEnvironment => write!(formatter, "the rule needs a single machine"),
            Self::ReleaseDates => write!(formatter, "the rule does not allow release dates"),
            Self::Precedences => write!(formatter, "the rule does not allow precedences"),
            Self::Objective { required, found } => {
                write!(formatter, "the rule minimises {required:?}, not {found:?}")
            }
        }
    }
}

impl Error for ClassError {}

/// Refuses an instance that is not on a single machine without release dates
/// and precedences, minimising `objective`. Preemption is allowed, since
/// without release dates it improves no regular objective on one machine.
pub(crate) fn refuse_outside_class(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    refuse_unless_one_machine_without_release_dates(instance)?;
    if instance.has_precedences() {
        return Err(ClassError::Precedences);
    }
    refuse_other_objective(instance, objective)
}

/// Refuses an instance as [`refuse_outside_class`] does, but allows
/// precedences.
pub(crate) fn refuse_outside_class_allowing_precedences(
    instance: &Instance,
    objective: Objective,
) -> Result<(), ClassError> {
    refuse_unless_one_machine_without_release_dates(instance)?;
    refuse_other_objective(instance, objective)
}

fn refuse_unless_one_machine_without_release_dates(instance: &Instance) -> Result<(), ClassError> {
    if *instance.machines() != Machines::Single {
        return Err(ClassError::MachineEnvironment);
    }
    if instance.has_release_dates() {
        return Err(ClassError::ReleaseDates);
    }
    Ok(())
}

fn refuse_other_objective(instance: &Instance, objective: Objective) -> Result<(), ClassError> {
    if instance.objective() != objective {
        return Err(ClassError::Objective {
            required: objective,
            found: instance.objective(),
        });
    }
    Ok(())
}

/// Returns the jobs in non-decreasing order of due date, ties broken by job
/// id. Every job must have a due date.
pub(crate) fn due_date_order(instance: &Instance) -> Vec<JobId> {
    let mut order: Vec<JobId> = (0..instance.job_count()).map(JobId::new).collect();
    order.sort_by_key(|&job| (due_date(instance, job), job));
    order
}

/// Returns the due date of `job`, which the objective requires.
pub(crate) fn due_date(instance: &Instance, job: JobId) -> i64 {
    instance
        .due_date(job)
        .expect("the builder requires due dates for this objective")
}

/// Returns `on_time` followed by the other jobs in id order. Run first in
/// their given order, the `on_time` jobs complete by their due dates.
pub(crate) fn on_time_then_late(instance: &Instance, mut on_time: Vec<JobId>) -> Vec<JobId> {
    let mut is_on_time = vec![false; instance.job_count()];
    for job in &on_time {
        is_on_time[job.index()] = true;
    }
    let late = (0..instance.job_count())
        .map(JobId::new)
        .filter(|job| !is_on_time[job.index()]);
    on_time.extend(late);
    on_time
}

/// Runs the jobs of a single-machine instance back to back from time 0 in
/// `order`, which holds each job once.
pub(crate) fn run_in_order(instance: &Instance, order: Vec<JobId>) -> Sequence {
    let machine = MachineId::new(0);
    let mut schedule = Vec::with_capacity(order.len());
    let mut time = 0;
    for &job in &order {
        // The builder keeps the sum of the durations within its horizon.
        let end = time + instance.duration(job, machine);
        schedule.push(Piece {
            machine,
            job,
            start: time,
            end,
        });
        time = end;
    }
    schedule.sort_unstable_by_key(|piece| piece.job);
    let completions: Vec<i64> = schedule.iter().map(|piece| piece.end).collect();
    Sequence {
        value: instance.objective_value(&completions),
        order,
        schedule,
    }
}
