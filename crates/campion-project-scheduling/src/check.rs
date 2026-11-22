use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use crate::model::{ActivityId, PrecedenceId, Project, ResourceId, Schedule};

/// Recomputes the makespan of a schedule from the project alone. This code
/// shares nothing with the solvers, so that a mistake in a solver cannot hide
/// here too.
///
/// The checks run in this order and report the first violation: the length of
/// the schedule, then each activity's start, finish and deadline in id order,
/// then each precedence in id order, then each resource in id order.
impl SolutionChecker for Project {
    type Cost = i64;
    type Assignment = Schedule;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, schedule: &Schedule) -> Result<i64, Violation> {
        if schedule.len() != self.activity_count() {
            return Err(Violation::WrongLength {
                expected: self.activity_count(),
                found: schedule.len(),
            });
        }
        let makespan = check_activity_times(self, schedule)?;
        check_lags(self, schedule)?;
        for resource in (0..self.resource_count()).map(ResourceId) {
            if let Some(overload) = first_overload(self, resource, schedule) {
                return Err(overload);
            }
        }
        Ok(makespan)
    }
}

/// Checks that each activity starts at 0 or later and finishes below
/// `i64::MAX` and by the deadline, and returns the largest finish, or 0 with
/// no activities.
fn check_activity_times(project: &Project, starts: &[i64]) -> Result<i64, Violation> {
    let mut makespan = 0;
    for (index, &start) in starts.iter().enumerate() {
        let activity = ActivityId(index);
        if start < 0 {
            return Err(Violation::NegativeStart { activity, start });
        }
        let finish = start
            .checked_add(project.duration(activity))
            .filter(|&finish| finish < i64::MAX)
            .ok_or(Violation::FinishOutOfRange { activity, start })?;
        if project.deadline().is_some_and(|deadline| finish > deadline) {
            return Err(Violation::DeadlineMissed { activity, finish });
        }
        makespan = makespan.max(finish);
    }
    Ok(makespan)
}

/// Checks every precedence. The starts must already be non-negative, so that
/// their difference cannot overflow.
fn check_lags(project: &Project, starts: &[i64]) -> Result<(), Violation> {
    for (index, precedence) in project.precedences().iter().enumerate() {
        let from_start = starts[precedence.from.0];
        let to_start = starts[precedence.to.0];
        if to_start - from_start < precedence.lag {
            return Err(Violation::BrokenLag {
                precedence: PrecedenceId(index),
                from_start,
                to_start,
            });
        }
    }
    Ok(())
}

/// Returns the earliest time at which `resource` carries more than its
/// capacity, as a [`Violation::Overload`].
///
/// An activity holds its demand over the half-open interval from its start to
/// its finish. The sweep applies every start and finish at one time before it
/// compares the load with the capacity, so an activity may start exactly when
/// another finishes. The finishes must already be in range, and the builder
/// keeps the sum of the demands below `i64::MAX`.
fn first_overload(project: &Project, resource: ResourceId, starts: &[i64]) -> Option<Violation> {
    // Each event is a (time, change in load) pair.
    let mut events: Vec<(i64, i64)> = Vec::new();
    for (index, &start) in starts.iter().enumerate() {
        let activity = ActivityId(index);
        let demand = project.demand(activity, resource);
        let duration = project.duration(activity);
        if demand > 0 && duration > 0 {
            events.push((start, demand));
            events.push((start + duration, -demand));
        }
    }
    // Releases come first at each time, so the running load never exceeds the
    // sum of the demands.
    events.sort_unstable();

    let capacity = project.capacity(resource);
    let mut load = 0;
    for simultaneous in events.chunk_by(|first, second| first.0 == second.0) {
        load += simultaneous.iter().map(|&(_, change)| change).sum::<i64>();
        if load > capacity {
            return Some(Violation::Overload {
                resource,
                time: simultaneous[0].0,
                load,
            });
        }
    }
    None
}

/// The reason a schedule is not a solution of a [`Project`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The schedule does not have exactly one start per activity.
    WrongLength { expected: usize, found: usize },
    /// The activity starts before time 0.
    NegativeStart { activity: ActivityId, start: i64 },
    /// The activity's finish is `i64::MAX` or beyond.
    FinishOutOfRange { activity: ActivityId, start: i64 },
    /// The activity finishes after the project deadline.
    DeadlineMissed { activity: ActivityId, finish: i64 },
    /// The start of the precedence's `to` activity comes less than its lag
    /// after the start of its `from` activity.
    BrokenLag {
        precedence: PrecedenceId,
        from_start: i64,
        to_start: i64,
    },
    /// The activities running at `time` together demand `load`, which is more
    /// than the resource's capacity.
    Overload { resource: ResourceId, time: i64, load: i64 },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WrongLength { expected, found } => {
                write!(formatter, "the schedule needs {expected} starts but has {found}")
            }
            Self::NegativeStart { activity, start } => {
                write!(formatter, "activity {} starts at {start}, before 0", activity.index())
            }
            Self::FinishOutOfRange { activity, start } => write!(
                formatter,
                "activity {} starts at {start} and finishes too late to represent",
                activity.index()
            ),
            Self::DeadlineMissed { activity, finish } => write!(
                formatter,
                "activity {} finishes at {finish}, after the deadline",
                activity.index()
            ),
            Self::BrokenLag {
                precedence,
                from_start,
                to_start,
            } => write!(
                formatter,
                "precedence {} is broken by starts {from_start} and {to_start}",
                precedence.index()
            ),
            Self::Overload { resource, time, load } => write!(
                formatter,
                "resource {} carries {load} at time {time}, above its capacity",
                resource.index()
            ),
        }
    }
}

impl Error for Violation {}
