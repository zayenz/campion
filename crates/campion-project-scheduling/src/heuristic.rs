use std::time::Instant;

use campion_core::{Outcome, Report, Solution, Statistics};

use crate::cpm::CpmError;
use crate::serial_sgs::{self, Rule, SgsError};
use crate::{Project, Schedule, forward_backward, lower_bounds, multipass, parallel_sgs};

/// A classical RCPSP heuristic with a common deadline and optimality check.
/// Use the individual schemes directly when you only need their schedules.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Heuristic {
    Serial(Rule),
    Parallel(Rule),
    Multipass,
    ForwardBackward,
}

impl Heuristic {
    /// Reports an optimal schedule when its makespan reaches the lower bound.
    /// A deadline below the bound proves infeasibility before scheduling.
    /// Missing any later deadline leaves the result unknown.
    ///
    /// Returns [`SgsError`] for projects outside classical RCPSP or a failed
    /// critical path analysis.
    pub fn solve(self, project: &Project) -> Result<Report<i64, Schedule>, SgsError> {
        let start = Instant::now();
        serial_sgs::check_classical(project)?;
        let outcome = match lower_bounds::lower_bound(project) {
            Err(CpmError::DeadlineBelowDuration { .. }) => Outcome::Infeasible,
            Err(error) => return Err(SgsError::Cpm(error)),
            Ok(lower) if project.deadline().is_some_and(|deadline| lower > deadline) => Outcome::Infeasible,
            Ok(lower) => self.schedule(project, lower)?,
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }

    fn schedule(self, project: &Project, lower: i64) -> Result<Outcome<i64, Schedule>, SgsError> {
        let schedule = match self {
            Self::Serial(rule) => serial_sgs::solve(project, rule)?,
            Self::Parallel(rule) => parallel_sgs::solve(project, rule)?,
            Self::Multipass => multipass::solve(project)?.schedule,
            Self::ForwardBackward => forward_backward::solve(project)?,
        };
        let bound = Some(lower.into());
        if project.deadline().is_some_and(|deadline| schedule.makespan > deadline) {
            return Ok(Outcome::Unknown { bound });
        }
        let solution = Solution::new(schedule.starts, schedule.makespan).expect("a makespan is finite");
        if schedule.makespan == lower {
            Ok(Outcome::Optimal { solution, witness: () })
        } else {
            Ok(Outcome::Feasible { solution, bound })
        }
    }
}
