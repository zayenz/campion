use std::time::Instant;

use campion_core::{Outcome, Report, Solution, Statistics};

use crate::cpm::CpmError;
use crate::serial_sgs::{self, Rule, SgsError, SgsSchedule};
use crate::{Project, Schedule, forward_backward, lower_bounds, multipass, parallel_sgs};

/// A classical RCPSP heuristic whose report draws the conclusions that its
/// schedule and max(LB0, LB1) of [`lower_bounds`] support. Use the schemes
/// directly when only their schedules matter. [`sampling`](crate::sampling)
/// draws the same conclusions, but takes a seed and limits, so it is not one
/// of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heuristic {
    /// [`serial_sgs::solve`] under the rule.
    Serial(Rule),
    /// [`parallel_sgs::solve`] under the rule.
    Parallel(Rule),
    /// The best schedule of [`multipass::solve`].
    Multipass,
    /// [`forward_backward::solve`] from the multipass schedule.
    ForwardBackward,
}

impl Heuristic {
    /// Finds the lower bound, then schedules `project` unless the bound
    /// already settles it. The outcome is
    ///
    /// - infeasible, without a schedule, when the bound exceeds the deadline,
    /// - unknown with the bound when the schedule misses the deadline, since a
    ///   heuristic's schedule proves nothing about other schedules,
    /// - optimal when the schedule's makespan equals the bound,
    /// - and feasible with the bound otherwise.
    ///
    /// The report counts no search nodes.
    ///
    /// # Errors
    ///
    /// The [`SgsError`] of a project outside classical RCPSP or of a failed
    /// critical path analysis other than a deadline below the duration.
    pub fn solve(self, project: &Project) -> Result<Report<i64, Schedule>, SgsError> {
        let start = Instant::now();
        serial_sgs::check_classical(project)?;
        let outcome = match bound_evidence(project)? {
            BoundEvidence::DeadlineInfeasible => Outcome::Infeasible,
            BoundEvidence::Bound(bound) => schedule_outcome(project, self.schedule(project)?, bound),
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }

    /// Returns the heuristic's schedule of `project`.
    fn schedule(self, project: &Project) -> Result<SgsSchedule, SgsError> {
        match self {
            Self::Serial(rule) => serial_sgs::solve(project, rule),
            Self::Parallel(rule) => parallel_sgs::solve(project, rule),
            Self::Multipass => Ok(multipass::solve(project)?.schedule),
            Self::ForwardBackward => forward_backward::solve(project),
        }
    }
}

/// What max(LB0, LB1) of [`lower_bounds`] says about a project before any
/// schedule exists.
pub(crate) enum BoundEvidence {
    /// The bound, or the critical path alone, exceeds the deadline, so no
    /// schedule meets it.
    DeadlineInfeasible,
    /// The bound, which the deadline allows.
    Bound(i64),
}

/// Finds max(LB0, LB1) of a classical RCPSP `project` and compares it with the
/// deadline.
///
/// # Errors
///
/// [`SgsError::Cpm`] for a failed critical path analysis other than a deadline
/// below the duration.
pub(crate) fn bound_evidence(project: &Project) -> Result<BoundEvidence, SgsError> {
    match lower_bounds::lower_bound(project) {
        Err(CpmError::DeadlineBelowDuration { .. }) => Ok(BoundEvidence::DeadlineInfeasible),
        Err(error) => Err(SgsError::Cpm(error)),
        Ok(bound) if project.deadline().is_some_and(|deadline| bound > deadline) => {
            Ok(BoundEvidence::DeadlineInfeasible)
        }
        Ok(bound) => Ok(BoundEvidence::Bound(bound)),
    }
}

/// Returns the outcome that a heuristic's `schedule` of `project` supports,
/// given the lower `bound` that the deadline allows: unknown if the schedule
/// misses the deadline, optimal if its makespan equals the bound, and feasible
/// with the bound otherwise.
pub(crate) fn schedule_outcome(project: &Project, schedule: SgsSchedule, bound: i64) -> Outcome<i64, Schedule> {
    if project.deadline().is_some_and(|deadline| schedule.makespan > deadline) {
        return Outcome::Unknown {
            bound: Some(bound.into()),
        };
    }
    let is_optimal = schedule.makespan == bound;
    let solution = Solution::new(schedule.starts, schedule.makespan).expect("a makespan is finite");
    if is_optimal {
        Outcome::Optimal { solution, witness: () }
    } else {
        Outcome::Feasible {
            solution,
            bound: Some(bound.into()),
        }
    }
}
