//! The family's oracle for the classical resource-constrained project
//! scheduling problem (RCPSP), PS|prec|Cmax, which the exact algorithms are
//! compared with on small instances.
//!
//! [`solve`] decodes every activity list in which each activity comes after
//! its predecessors with the [serial scheme](crate::serial_sgs), so it serves
//! on small projects only:
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_project_scheduling::{Project, brute_force};
//!
//! let mut builder = Project::builder();
//! let crane = builder.add_resource(2)?;
//! let lift = builder.add_activity(1)?;
//! let place = builder.add_activity(1)?;
//! let weld = builder.add_activity(3)?;
//! builder.set_demand(lift, crane, 1)?;
//! builder.set_demand(place, crane, 2)?;
//! builder.set_demand(weld, crane, 1)?;
//! builder.add_precedence(lift, place, 1)?;
//! let project = builder.build()?;
//!
//! // Placing needs the whole crane, so it cannot overlap welding.
//! let report = brute_force::solve(&project, Limits::default())?;
//! assert_eq!(report.outcome.status(), Status::Optimal);
//! assert_eq!(report.outcome.solution().unwrap().cost(), 4);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Optimality
//!
//! The makespan is a regular objective, so some active schedule is optimal,
//! and the serial scheme turns some precedence-feasible activity list into
//! each active schedule (Kolisch, Serial and parallel resource-constrained
//! project scheduling methods revisited, EJOR 90, 1996; citation
//! *Unverified*). The tests check the oracle against a time-indexed
//! enumeration of start times that shares no code with the scheme.
//!
//! # Errors
//!
//! The oracle accepts what the serial scheme accepts, classical RCPSP, and
//! refuses the rest with the scheme's [`SgsError`]: a lag below the duration
//! of its first activity, a cycle of precedences, or times beyond the range of
//! [`cpm::solve`].

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};

use crate::cpm::{self, CpmError};
use crate::model::{ActivityId, Project, Schedule};
use crate::serial_sgs::{self, SgsError, Workspace};

/// The most activity lists [`solve`] agrees to enumerate, counted as n! for n
/// activities, so it takes projects of up to 10 activities. At this size a
/// solve takes seconds.
pub const MAX_ACTIVITY_LISTS: u64 = 1 << 22;

/// Finds a schedule of least makespan that meets the deadline by decoding
/// every precedence-feasible activity list with the serial scheme.
///
/// The schedule holds each activity's start, in id order. Among equal
/// makespans the solver keeps the schedule of the first list: it fills each
/// position of the list with the eligible activities in id order. Each list
/// decoded counts as one search node.
///
/// A deadline below the critical path duration, or below the least makespan,
/// makes the outcome [`Outcome::Infeasible`]. If `limits` stop the solve
/// before the last list, the outcome is [`Outcome::Feasible`] with the best
/// schedule so far, or [`Outcome::Unknown`] if none met the deadline.
///
/// # Errors
///
/// [`BruteForceError::TooManyActivityLists`] without searching if n! is above
/// [`MAX_ACTIVITY_LISTS`], and [`BruteForceError::Scheme`] if the serial scheme
/// would refuse the project, as [the module](self) describes.
pub fn solve(project: &Project, limits: Limits) -> Result<Report<i64, Schedule>, BruteForceError> {
    let start = Instant::now();
    refuse_too_many_activity_lists(project)?;
    serial_sgs::check_classical(project).map_err(BruteForceError::Scheme)?;
    match cpm::solve(project) {
        Ok(_) => {}
        Err(CpmError::DeadlineBelowDuration { .. }) => {
            return Ok(Report {
                outcome: Outcome::Infeasible,
                statistics: Statistics {
                    nodes: 0,
                    elapsed: start.elapsed(),
                },
            });
        }
        Err(error) => return Err(BruteForceError::Scheme(SgsError::Cpm(error))),
    }

    let mut search = Search::new(project, limits, start);
    let tried_all = search.extend().is_continue();
    search.statistics.elapsed = start.elapsed();

    let is_within_deadline = |makespan: i64| project.deadline().is_none_or(|deadline| makespan <= deadline);
    let outcome = match (search.best.filter(|best| is_within_deadline(best.cost())), tried_all) {
        (Some(solution), true) => Outcome::Optimal { solution, witness: () },
        (None, true) => Outcome::Infeasible,
        (Some(solution), false) => Outcome::Feasible { solution, bound: None },
        (None, false) => Outcome::Unknown { bound: None },
    };
    Ok(Report {
        outcome,
        statistics: search.statistics,
    })
}

/// The reason [`solve`] refused a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BruteForceError {
    /// The project has more than [`MAX_ACTIVITY_LISTS`] activity lists to
    /// enumerate.
    TooManyActivityLists,
    /// The serial scheme refuses the project: it is not classical RCPSP, or
    /// the critical path method refused it.
    Scheme(SgsError),
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyActivityLists => write!(
                formatter,
                "the project has more than {MAX_ACTIVITY_LISTS} activity lists to enumerate"
            ),
            Self::Scheme(error) => write!(formatter, "the serial scheme refuses the project: {error}"),
        }
    }
}

impl Error for BruteForceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::TooManyActivityLists => None,
            Self::Scheme(error) => Some(error),
        }
    }
}

fn refuse_too_many_activity_lists(project: &Project) -> Result<(), BruteForceError> {
    let mut lists: u64 = 1;
    for activities in 1..=project.activity_count() as u64 {
        lists = lists
            .checked_mul(activities)
            .filter(|&product| product <= MAX_ACTIVITY_LISTS)
            .ok_or(BruteForceError::TooManyActivityLists)?;
    }
    Ok(())
}

/// The depth-first enumeration of precedence-feasible activity lists. The
/// activities listed so far form a prefix of the list.
struct Search<'a> {
    project: &'a Project,
    limits: Limits,
    start: Instant,
    statistics: Statistics,
    successors: Vec<Vec<ActivityId>>,
    /// Per activity, how many of its incoming precedences come from
    /// activities not yet listed.
    unlisted_predecessor_counts: Vec<usize>,
    is_listed: Vec<bool>,
    list: Vec<ActivityId>,
    workspace: Workspace,
    best: Option<Solution<i64, Schedule>>,
}

impl<'a> Search<'a> {
    fn new(project: &'a Project, limits: Limits, start: Instant) -> Self {
        let activities = project.activity_count();
        let mut successors = vec![Vec::new(); activities];
        let mut unlisted_predecessor_counts = vec![0; activities];
        for precedence in project.precedences() {
            successors[precedence.from.index()].push(precedence.to);
            unlisted_predecessor_counts[precedence.to.index()] += 1;
        }
        Self {
            project,
            limits,
            start,
            statistics: Statistics::default(),
            successors,
            unlisted_predecessor_counts,
            is_listed: vec![false; activities],
            list: Vec::with_capacity(activities),
            workspace: Workspace::new(),
            best: None,
        }
    }

    /// Tries every completion of the current prefix, or breaks when the limits
    /// are reached.
    fn extend(&mut self) -> ControlFlow<()> {
        let activities = self.project.activity_count();
        if self.list.len() == activities {
            return self.record_list();
        }
        for activity in (0..activities).map(ActivityId::new) {
            if self.is_listed[activity.index()] || self.unlisted_predecessor_counts[activity.index()] > 0 {
                continue;
            }
            self.push(activity);
            let flow = self.extend();
            self.pop(activity);
            flow?;
        }
        ControlFlow::Continue(())
    }

    /// Appends `activity` to the list.
    fn push(&mut self, activity: ActivityId) {
        self.list.push(activity);
        self.is_listed[activity.index()] = true;
        for successor in &self.successors[activity.index()] {
            self.unlisted_predecessor_counts[successor.index()] -= 1;
        }
    }

    /// Removes `activity`, which must be the last of the list.
    fn pop(&mut self, activity: ActivityId) {
        self.list.pop();
        self.is_listed[activity.index()] = false;
        for successor in &self.successors[activity.index()] {
            self.unlisted_predecessor_counts[successor.index()] += 1;
        }
    }

    /// Counts the complete list as a node, decodes it and keeps its schedule
    /// if it is the best so far, or breaks if the limits are already reached.
    fn record_list(&mut self) -> ControlFlow<()> {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            return ControlFlow::Break(());
        }
        self.statistics.nodes += 1;
        self.workspace
            .decode(self.project, &self.list)
            .expect("the project is classical and the list precedence-feasible");
        let makespan = self.workspace.makespan();
        if self.best.as_ref().is_none_or(|best| makespan < best.cost()) {
            let starts = self.workspace.starts().to_vec();
            self.best = Some(Solution::new(starts, makespan).expect("a makespan is finite"));
        }
        ControlFlow::Continue(())
    }
}
