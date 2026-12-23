//! Forward-backward improvement for the classical resource-constrained project
//! scheduling problem (RCPSP), PS|prec|Cmax: double justification of a
//! schedule, repeated while it shortens the schedule.
//!
//! [`improve`] justifies a schedule the caller gives, and [`solve`] improves
//! the best schedule of [`multipass`]. Neither result is ever longer than a
//! feasible schedule it started from, and both are deterministic.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_project_scheduling::{Project, forward_backward, multipass};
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
//! let schedule = forward_backward::solve(&project)?;
//! assert!(schedule.makespan <= multipass::solve(&project)?.schedule.makespan);
//! let solution = Solution::new(schedule.starts, schedule.makespan).unwrap();
//! assert_eq!(project.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Double justification
//!
//! The method follows Valls, Ballestín and Quintanilla, Justification and
//! RCPSP: A technique that pays, EJOR 165(2), 2005. Justifying a schedule to
//! the right takes its activities from the latest finish to the earliest and
//! starts each as late as the precedences and resources allow, given those
//! already moved, without passing the makespan. Justifying it to the left then
//! takes them from the earliest start to the latest and starts each as early as
//! possible. Neither step lengthens the schedule: in each, an activity could
//! always stay where it was, given those moved before it, so the step places
//! it no later in its own direction of time.
//!
//! The right step is the [serial scheme](crate::serial_sgs) on the reversed
//! project, in which time runs backwards from the makespan: each precedence
//! (i, j, l) becomes (j, i, l + p_j − p_i), which is classical again, and an
//! activity's reversed start is the makespan minus its finish. The left step is
//! the serial scheme on the project itself. Each step's activity list is the
//! other step's activities from the latest finish to the earliest, which in the
//! step's own direction is from the earliest start to the latest, ties to the
//! lowest id among the activities whose predecessors are all listed.
//!
//! [`improve`] repeats double justification until a round no longer shortens
//! the schedule, and returns the shortest schedule, that of the last round but
//! one. The makespans fall strictly until then, so there are at most as many
//! rounds as the first makespan minus the critical path duration, plus two.
//! Each round decodes two lists, in O(n² R + m) time for n activities, R
//! resources and m precedences.
//!
//! # Errors
//!
//! [`improve`] and [`solve`] accept classical RCPSP only, as the schemes do,
//! and return their [`SgsError`]. [`improve`] refuses a schedule without one
//! start per activity as [`SgsError::ScheduleLength`], and a cycle of
//! precedences, which classical lags allow only through activities of duration
//! zero, as [`SgsError::PrecedenceCycle`]. [`solve`] returns the errors of
//! [`multipass::solve`].

use crate::model::{ActivityId, Precedence, Project};
use crate::multipass;
use crate::serial_sgs::{self, SgsError, SgsSchedule, check_classical, priority};

/// Improves the best schedule of [`multipass::solve`] by [`improve`].
///
/// # Errors
///
/// The [`SgsError`] of [`multipass::solve`].
pub fn solve(project: &Project) -> Result<SgsSchedule, SgsError> {
    let start = multipass::solve(project)?.schedule;
    improve(project, &start.starts)
}

/// Justifies the schedule of `starts` again and again, as [the module](self)
/// describes, and returns the shortest result. If `starts` meets the
/// precedences and the capacities, the result is no longer; if not, the result
/// meets them still.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, if `starts` does not
/// hold one start per activity, or if the precedences form a cycle.
pub fn improve(project: &Project, starts: &[i64]) -> Result<SgsSchedule, SgsError> {
    check_classical(project)?;
    if starts.len() != project.activity_count() {
        return Err(SgsError::ScheduleLength {
            expected: project.activity_count(),
            found: starts.len(),
        });
    }
    let improved = Justifier::new(project).improve(starts, 0, || true)?;
    Ok(improved.expect("without a budget, the first round decodes both directions"))
}

/// Double justification of one classical RCPSP project, reusable across
/// schedules and with a budget on its decodes. Each direction owns its
/// project, so the justifier borrows nothing.
pub(crate) struct Justifier {
    /// The serial scheme on the reversed project.
    right: Justification,
    /// The serial scheme on the project itself.
    left: Justification,
}

impl Justifier {
    pub(crate) fn new(project: &Project) -> Self {
        Self {
            right: Justification::new(reversed(project)),
            left: Justification::new(project.clone()),
        }
    }

    /// Justifies the schedule of `starts`, one start per activity, to the
    /// right and to the left, round after round, and returns the best result,
    /// or `None` if it decoded nothing. The first round's result is always
    /// taken, and a later round's only when it is shorter. It stops when a
    /// round does not shorten the schedule, when the schedule reaches `floor`,
    /// or when `may_decode`, asked before each serial decode, refuses. A right
    /// step whose left step is refused still gives a schedule, the right
    /// step's mirrored back into forward time.
    ///
    /// # Errors
    ///
    /// [`SgsError::PrecedenceCycle`] if the precedences form a cycle.
    pub(crate) fn improve(
        &mut self,
        starts: &[i64],
        floor: i64,
        mut may_decode: impl FnMut() -> bool,
    ) -> Result<Option<SgsSchedule>, SgsError> {
        let mut best: Option<SgsSchedule> = None;
        while may_decode() {
            let from = best.as_ref().map_or(starts, |best| &best.starts);
            self.right.decode_latest_finish_first(from)?;
            let is_left_allowed = may_decode();
            let next = if is_left_allowed {
                self.left.decode_latest_finish_first(self.right.workspace.starts())?;
                SgsSchedule {
                    starts: self.left.workspace.starts().to_vec(),
                    makespan: self.left.workspace.makespan(),
                }
            } else {
                self.right_schedule_forward()
            };
            if best.as_ref().is_some_and(|best| next.makespan >= best.makespan) {
                break;
            }
            let has_reached_floor = next.makespan <= floor;
            best = Some(next);
            if has_reached_floor || !is_left_allowed {
                break;
            }
        }
        Ok(best)
    }

    /// Returns the last right step's schedule in forward time: an activity
    /// that finishes at f in reversed time starts at the makespan minus f.
    fn right_schedule_forward(&self) -> SgsSchedule {
        let makespan = self.right.workspace.makespan();
        let starts = self
            .right
            .workspace
            .starts()
            .iter()
            .enumerate()
            .map(|(index, start)| makespan - (start + self.right.project.duration(ActivityId(index))))
            .collect();
        SgsSchedule { starts, makespan }
    }
}

/// Returns `project` with time running backwards: a schedule of it, mirrored
/// about its makespan, is a schedule of `project` of the same makespan.
fn reversed(project: &Project) -> Project {
    let precedences = project
        .precedences()
        .iter()
        .map(|precedence| Precedence {
            from: precedence.to,
            to: precedence.from,
            lag: precedence.lag + project.duration(precedence.to) - project.duration(precedence.from),
        })
        .collect();
    Project {
        precedences,
        deadline: None,
        ..project.clone()
    }
}

/// One direction of double justification: the serial scheme on one project,
/// with the project's successor lists for building activity lists.
struct Justification {
    project: Project,
    successors: Vec<Vec<usize>>,
    workspace: serial_sgs::Workspace,
}

impl Justification {
    fn new(project: Project) -> Self {
        Self {
            successors: priority::successor_lists(&project),
            project,
            workspace: serial_sgs::Workspace::new(),
        }
    }

    /// Decodes the activities from the latest finish under `starts` to the
    /// earliest, each after its predecessors in this direction, ties to the
    /// lowest id. The durations are the same in both directions.
    fn decode_latest_finish_first(&mut self, starts: &[i64]) -> Result<(), SgsError> {
        let negated_finishes: Vec<i64> = starts
            .iter()
            .enumerate()
            .map(|(index, start)| {
                let finish = start.saturating_add(self.project.duration(ActivityId(index)));
                finish.saturating_neg()
            })
            .collect();
        let list = priority::eligible_order(&self.successors, &negated_finishes);
        if list.len() < self.project.activity_count() {
            return Err(SgsError::PrecedenceCycle);
        }
        self.workspace.decode(&self.project, &list)
    }
}
