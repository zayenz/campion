//! The parallel schedule-generation scheme for the classical
//! resource-constrained project scheduling problem (RCPSP), PS|prec|Cmax, with
//! the priority rules of the [serial scheme](crate::serial_sgs).
//!
//! The scheme moves forward in time. At each decision time it starts, in
//! priority order, every activity whose precedences allow it to start then and
//! for which every resource has room from then on, and then moves on to the
//! next time at which an activity finishes or a precedence is released.
//! [`solve`] takes the priorities from a [`Rule`], and a [`Workspace`] runs the
//! scheme on a priority list the caller gives, again and again without
//! allocating once warm.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_project_scheduling::Project;
//! use campion_project_scheduling::parallel_sgs::{self, Rule};
//!
//! let mut builder = Project::builder();
//! let crane = builder.add_resource(1)?;
//! let lift = builder.add_activity(3)?;
//! let place = builder.add_activity(2)?;
//! let inspect = builder.add_activity(1)?;
//! builder.set_demand(lift, crane, 1)?;
//! builder.set_demand(place, crane, 1)?;
//! // Inspection starts once lifting has finished.
//! builder.add_precedence(lift, inspect, 3)?;
//! let project = builder.build()?;
//!
//! let schedule = parallel_sgs::solve(&project, Rule::Lft)?;
//! assert_eq!(schedule.starts, [0, 3, 3]);
//! assert_eq!(schedule.makespan, 5);
//! let solution = Solution::new(schedule.starts, schedule.makespan).unwrap();
//! assert_eq!(project.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The scheme
//!
//! The scheme follows Kolisch (EJOR 90, 1996) and Hartmann and Kolisch
//! (EJOR 127, 2000). It starts at time 0. At a decision time t, an activity is
//! eligible if all its predecessors are scheduled and max(0, S_i + l) ≤ t over
//! the precedences (i, j, l) into it. The scheme repeatedly starts at t the
//! eligible activity of highest priority that every resource's [`Profile`] has
//! room for over its whole duration, until none is left. An activity of
//! duration zero may make its successors eligible at t, and they compete at t
//! too. The next decision time is the earliest time after t at which a
//! scheduled activity finishes or an unscheduled activity, whose predecessors
//! are all scheduled, may start.
//!
//! No activity starts after t once the scheme has passed a time t at which it
//! was eligible and fitted, so the schedule is non-delay: no activity could
//! start earlier, keeping the others in place, at a time its precedences
//! allow. Non-delay schedules are active too, but the set of them may miss
//! every optimal schedule, which the serial scheme's active schedules never
//! do.
//!
//! There are at most 2n decision times for n activities. Each scans the
//! unscheduled activities and checks the eligible ones against profiles of
//! O(n) steps, so the scheme takes O(n³ R + m) time for R resources and m
//! precedences.
//!
//! [`priority_list`] orders all the activities by their rule's priority, ties
//! to the lowest id, regardless of the precedences, and [`solve`] runs the
//! scheme on it. The rules and their priorities are those of
//! [`serial_sgs::Rule`](crate::serial_sgs::Rule), and [`Rule::Lft`] and
//! [`Rule::Lst`] read the latest starts of [`cpm::solve`].
//!
//! The scheme ignores the project's deadline, so a schedule may finish after
//! it. A schedule's starts and makespan never exceed the builder's bound H on
//! sums of times, so they cannot overflow.
//!
//! # Errors
//!
//! The scheme accepts classical RCPSP only, as the serial scheme does: every
//! precedence (i, j, l) must have l ≥ p_i, and a smaller lag is a
//! [`SgsError::LagBelowDuration`]. A priority list that is not a permutation of
//! the activities is refused, and so is a project whose precedences form a
//! cycle. [`solve`] and [`priority_list`] return the cycle as the error of
//! [`cpm::solve`], with its other errors, and a [`Workspace`] returns
//! [`SgsError::PrecedenceCycle`].

use crate::cpm;
use crate::cumulative::Profile;
use crate::model::{ActivityId, Project, ResourceId, Schedule};
use crate::precedence_groups::PrecedenceGroups;
use crate::serial_sgs::{check_classical, priority};

pub use crate::serial_sgs::{Rule, SgsError, SgsSchedule};

/// Builds the priority list of `rule` and runs the scheme on it, as [the
/// module](self) describes.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if
/// [`cpm::solve`] refuses it.
pub fn solve(project: &Project, rule: Rule) -> Result<SgsSchedule, SgsError> {
    let priorities = priority_list(project, rule)?;
    let mut workspace = Workspace::new();
    workspace.schedule(project, &priorities)?;
    Ok(SgsSchedule {
        starts: workspace.starts,
        makespan: workspace.makespan,
    })
}

/// Returns every activity from the highest priority under `rule` to the
/// lowest, ties to the lowest id. An activity may come before its
/// predecessors.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if
/// [`cpm::solve`] refuses it.
pub fn priority_list(project: &Project, rule: Rule) -> Result<Vec<ActivityId>, SgsError> {
    check_classical(project)?;
    let analysis = cpm::solve(project).map_err(SgsError::Cpm)?;
    Ok(priority::priority_order(project, rule, &analysis))
}

/// The buffers of the parallel scheme, which a caller keeps to schedule many
/// priority lists. Once its buffers have grown to a project's size, scheduling
/// that project, or a smaller one, allocates nothing.
///
/// ```
/// use campion_project_scheduling::{ActivityId, Project};
/// use campion_project_scheduling::parallel_sgs::Workspace;
///
/// let mut builder = Project::builder();
/// let machine = builder.add_resource(1)?;
/// for _ in 0..2 {
///     let activity = builder.add_activity(2)?;
///     builder.set_demand(activity, machine, 1)?;
/// }
/// let project = builder.build()?;
///
/// let mut workspace = Workspace::new();
/// workspace.schedule(&project, &[ActivityId::new(1), ActivityId::new(0)])?;
/// assert_eq!(workspace.starts(), [2, 0]);
/// assert_eq!(workspace.makespan(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct Workspace {
    /// One timetable per resource, in resource id order.
    profiles: Vec<Profile>,
    /// The precedences grouped by the activity they leave.
    outgoing: PrecedenceGroups,
    /// Per activity, how many precedences into it leave unscheduled activities.
    unscheduled_predecessor_counts: Vec<usize>,
    /// Per activity, the earliest start that its scheduled predecessors allow.
    ready_times: Vec<i64>,
    is_scheduled: Vec<bool>,
    /// The unscheduled activities, in priority order, as of the last decision
    /// time.
    pending: Vec<ActivityId>,
    starts: Schedule,
    makespan: i64,
}

impl Workspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Schedules the activities of `project` by the parallel scheme, where
    /// an activity earlier in `priorities` has the higher priority. After an
    /// error, the starts and makespan are meaningless.
    ///
    /// # Errors
    ///
    /// An [`SgsError`] if the project is not classical RCPSP, if its
    /// precedences form a cycle, or if `priorities` is not a permutation of its
    /// activities.
    pub fn schedule(&mut self, project: &Project, priorities: &[ActivityId]) -> Result<(), SgsError> {
        check_classical(project)?;
        self.check_permutation(project, priorities)?;
        self.reset(project, priorities);
        let mut time = 0;
        loop {
            self.start_eligible(project, time);
            let is_scheduled = &self.is_scheduled;
            self.pending.retain(|activity| !is_scheduled[activity.0]);
            if self.pending.is_empty() {
                return Ok(());
            }
            time = self
                .next_decision_time(project, time)
                .ok_or(SgsError::PrecedenceCycle)?;
        }
    }

    /// Returns each activity's start from the last schedule, in id order.
    pub fn starts(&self) -> &[i64] {
        &self.starts
    }

    /// Returns the largest finish from the last schedule, or 0 for a project
    /// without activities.
    pub fn makespan(&self) -> i64 {
        self.makespan
    }

    /// Returns an error unless `priorities` is a permutation of the activities
    /// of `project`.
    fn check_permutation(&mut self, project: &Project, priorities: &[ActivityId]) -> Result<(), SgsError> {
        let activities = project.activity_count();
        if priorities.len() != activities {
            return Err(SgsError::ListLength {
                expected: activities,
                found: priorities.len(),
            });
        }
        // `is_scheduled` marks the activities seen so far.
        self.is_scheduled.clear();
        self.is_scheduled.resize(activities, false);
        for &activity in priorities {
            match self.is_scheduled.get_mut(activity.0) {
                None => return Err(SgsError::UnknownActivity(activity)),
                Some(true) => return Err(SgsError::RepeatedActivity(activity)),
                Some(is_seen) => *is_seen = true,
            }
        }
        Ok(())
    }

    /// Empties the profiles, groups the precedences of `project`, marks every
    /// activity of `priorities` pending and clears the schedule, reusing every
    /// buffer.
    fn reset(&mut self, project: &Project, priorities: &[ActivityId]) {
        let activities = project.activity_count();
        self.profiles.resize_with(project.resource_count(), Profile::default);
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            profile.reset(project.capacity(ResourceId(index)));
        }
        self.outgoing.fill(project, |precedence| precedence.from);
        self.unscheduled_predecessor_counts.clear();
        self.unscheduled_predecessor_counts.resize(activities, 0);
        for precedence in project.precedences() {
            self.unscheduled_predecessor_counts[precedence.to.0] += 1;
        }
        self.ready_times.clear();
        self.ready_times.resize(activities, 0);
        self.is_scheduled.clear();
        self.is_scheduled.resize(activities, false);
        self.pending.clear();
        self.pending.extend_from_slice(priorities);
        self.starts.clear();
        self.starts.resize(activities, 0);
        self.makespan = 0;
    }

    /// Starts at `time`, in priority order, every pending activity that is
    /// eligible then and fits.
    fn start_eligible(&mut self, project: &Project, time: i64) {
        let mut index = 0;
        while let Some(&activity) = self.pending.get(index) {
            index += 1;
            if self.is_scheduled[activity.0] || !self.is_eligible(activity, time) || !self.fits(project, activity, time)
            {
                continue;
            }
            if self.place(project, activity, time) {
                // A newly eligible activity may have a higher priority than
                // those scanned so far, so the scan starts over. Each activity
                // before `index` that did not fit still does not.
                index = 0;
            }
        }
    }

    /// Returns whether every predecessor of `activity` is scheduled and lets
    /// it start at `time`.
    fn is_eligible(&self, activity: ActivityId, time: i64) -> bool {
        self.unscheduled_predecessor_counts[activity.0] == 0 && self.ready_times[activity.0] <= time
    }

    /// Returns whether every resource has room for `activity` from `time` on.
    fn fits(&self, project: &Project, activity: ActivityId, time: i64) -> bool {
        let duration = project.duration(activity);
        self.profiles
            .iter()
            .enumerate()
            .all(|(index, profile)| profile.fits(time, duration, project.demand(activity, ResourceId(index))))
    }

    /// Starts `activity` at `start`, adds its demands to the profiles and
    /// releases its successors. Returns whether a successor became eligible
    /// at `start`.
    fn place(&mut self, project: &Project, activity: ActivityId, start: i64) -> bool {
        let duration = project.duration(activity);
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            profile.add(start, duration, project.demand(activity, ResourceId(index)));
        }
        self.is_scheduled[activity.0] = true;
        self.starts[activity.0] = start;
        self.makespan = self.makespan.max(start + duration);

        let mut has_released_now = false;
        for &precedence_id in self.outgoing.of(activity) {
            let precedence = project.precedence(precedence_id);
            let successor = precedence.to.0;
            self.unscheduled_predecessor_counts[successor] -= 1;
            self.ready_times[successor] = self.ready_times[successor].max(start + precedence.lag);
            has_released_now |= self.is_eligible(precedence.to, start);
        }
        has_released_now
    }

    /// Returns the earliest time after `time` at which a scheduled activity
    /// finishes or a pending activity, whose predecessors are all scheduled,
    /// may start, or `None` if there is no such time.
    fn next_decision_time(&self, project: &Project, time: i64) -> Option<i64> {
        let finishes = (0..project.activity_count())
            .map(ActivityId)
            .filter(|activity| self.is_scheduled[activity.0])
            .map(|activity| self.starts[activity.0] + project.duration(activity));
        let releases = self
            .pending
            .iter()
            .filter(|activity| self.unscheduled_predecessor_counts[activity.0] == 0)
            .map(|activity| self.ready_times[activity.0]);
        finishes.chain(releases).filter(|&event| event > time).min()
    }
}
