use std::time::Instant;

use campion_core::{Outcome, Report, Solution, Statistics};

use crate::cpm::CpmError;
use crate::serial_sgs::{self, Rule, SgsError};
use crate::{Project, Schedule, forward_backward, lower_bounds, multipass, parallel_sgs};

/// A classical RCPSP heuristic whose report draws the conclusions that its
/// schedule and max(LB0, LB1) of [`lower_bounds`] support. Use the schemes
/// directly when only their schedules matter.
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
        let outcome = match lower_bounds::lower_bound(project) {
            Err(CpmError::DeadlineBelowDuration { .. }) => Outcome::Infeasible,
            Err(error) => return Err(SgsError::Cpm(error)),
            Ok(bound) if project.deadline().is_some_and(|deadline| bound > deadline) => Outcome::Infeasible,
            Ok(bound) => self.schedule(project, bound)?,
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }

    /// Schedules `project` and judges the schedule against the deadline and
    /// the lower `bound`.
    fn schedule(self, project: &Project, bound: i64) -> Result<Outcome<i64, Schedule>, SgsError> {
        let schedule = match self {
            Self::Serial(rule) => serial_sgs::solve(project, rule)?,
            Self::Parallel(rule) => parallel_sgs::solve(project, rule)?,
            Self::Multipass => multipass::solve(project)?.schedule,
            Self::ForwardBackward => forward_backward::solve(project)?,
        };
        if project.deadline().is_some_and(|deadline| schedule.makespan > deadline) {
            return Ok(Outcome::Unknown {
                bound: Some(bound.into()),
            });
        }
        let solution = Solution::new(schedule.starts, schedule.makespan).expect("a makespan is finite");
        if schedule.makespan == bound {
            Ok(Outcome::Optimal { solution, witness: () })
        } else {
            Ok(Outcome::Feasible {
                solution,
                bound: Some(bound.into()),
            })
        }
    }
}
