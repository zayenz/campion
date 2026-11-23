//! The serial schedule-generation scheme for the classical resource-constrained
//! project scheduling problem (RCPSP), PS|prec|Cmax, with priority rules.
//!
//! The scheme takes the activities one at a time, in the order of an activity
//! list in which every activity comes after its predecessors, and starts each
//! at the earliest time that meets its precedences and leaves every resource
//! within its capacity, given the activities already started. [`solve`] builds
//! the list with a priority [`Rule`] and decodes it, and [`decode`] decodes a
//! list the caller gives. A [`Workspace`] decodes lists again and again without
//! allocating once warm.
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_project_scheduling::Project;
//! use campion_project_scheduling::serial_sgs::{self, Rule};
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
//! let schedule = serial_sgs::solve(&project, Rule::Lft)?;
//! assert_eq!(schedule.starts, [0, 3, 3]);
//! assert_eq!(schedule.makespan, 5);
//! let solution = Solution::new(schedule.starts, schedule.makespan).unwrap();
//! assert_eq!(project.check(&solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The scheme
//!
//! The scheme and rules follow Hartmann and Kolisch's evaluation of RCPSP
//! heuristics (EJOR 127, 2000). The serial scheme makes n stages for n activities. Stage k
//! takes the k-th activity j of the list, finds the earliest start that its
//! precedences allow, max(0, S_i + l) over the precedences (i, j, l), and moves
//! it to the first time from there at which each resource's [`Profile`] has
//! room for j's demand over its whole duration. The resulting schedule is
//! active: no activity can start earlier without delaying another. Each stage
//! scans the profiles, which have O(n) steps, so the scheme takes O(n² R + m)
//! time for R resources and m precedences.
//!
//! [`solve`] picks the activities as the scheme proceeds: at each stage the
//! eligible activity, one whose predecessors are all scheduled, with the best
//! priority under its rule, ties to the lowest id. The priorities do not
//! depend on the partial schedule, so this is the same as building the whole
//! list first, which [`activity_list`] returns, and decoding it. The rules
//! [`Rule::Lft`] and [`Rule::Lst`] read the latest starts of [`cpm::solve`].
//!
//! The scheme ignores the project's deadline, so a schedule may finish after
//! it. A schedule's starts and makespan never exceed the builder's bound H on
//! sums of times, so they cannot overflow.
//!
//! # Errors
//!
//! The scheme accepts classical RCPSP only: every precedence (i, j, l) must
//! have l ≥ p_i, so that j starts no earlier than i finishes, and l = p_i is a
//! plain finish-to-start precedence. A smaller lag, and so every negative or
//! maximum lag, is a [`SgsError::LagBelowDuration`]. A list that is not a
//! permutation of the activities, or that puts an activity before one of its
//! predecessors, is refused too. [`solve`] and [`activity_list`] also return
//! the errors of [`cpm::solve`]: a cycle of precedences, which classical lags
//! allow only through activities of duration zero, a deadline below the
//! critical path duration, or times beyond its range.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::cpm::{self, CpmError};
use crate::cumulative::Profile;
use crate::model::{ActivityId, Precedence, PrecedenceId, Project, ResourceId, Schedule};

mod priority;

pub use priority::Rule;

/// The schedule that the serial scheme builds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SerialSchedule {
    /// Each activity's start, in id order.
    pub starts: Schedule,
    /// The largest finish, or 0 for a project without activities.
    pub makespan: i64,
}

/// Builds the activity list of `rule` and decodes it, as [the module](self)
/// describes.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if
/// [`cpm::solve`] refuses it.
pub fn solve(project: &Project, rule: Rule) -> Result<SerialSchedule, SgsError> {
    let list = activity_list(project, rule)?;
    decode(project, &list)
}

/// Returns the activities in the order in which the serial scheme takes them
/// under `rule`. Every activity comes after its predecessors.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if
/// [`cpm::solve`] refuses it.
pub fn activity_list(project: &Project, rule: Rule) -> Result<Vec<ActivityId>, SgsError> {
    check_classical(project)?;
    let analysis = cpm::solve(project).map_err(SgsError::Cpm)?;
    Ok(priority::ordered_activities(project, rule, &analysis))
}

/// Decodes `list` with a fresh [`Workspace`].
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if `list` is not
/// a permutation of its activities in which every activity comes after its
/// predecessors.
pub fn decode(project: &Project, list: &[ActivityId]) -> Result<SerialSchedule, SgsError> {
    let mut workspace = Workspace::new();
    workspace.decode(project, list)?;
    Ok(SerialSchedule {
        starts: workspace.starts,
        makespan: workspace.makespan,
    })
}

/// The buffers of the serial scheme, which a caller keeps to decode many
/// activity lists. Once its buffers have grown to a project's size, decoding
/// a list of that project, or of a smaller one, allocates nothing.
///
/// ```
/// use campion_project_scheduling::{ActivityId, Project};
/// use campion_project_scheduling::serial_sgs::Workspace;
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
/// workspace.decode(&project, &[ActivityId::new(1), ActivityId::new(0)])?;
/// assert_eq!(workspace.starts(), [2, 0]);
/// assert_eq!(workspace.makespan(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct Workspace {
    /// One timetable per resource, in resource id order.
    profiles: Vec<Profile>,
    /// The precedences into activity j are `incoming[offsets[j]..offsets[j + 1]]`.
    offsets: Vec<usize>,
    incoming: Vec<PrecedenceId>,
    is_scheduled: Vec<bool>,
    starts: Schedule,
    makespan: i64,
}

impl Workspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Schedules the activities of `project` in the order of `list` by the
    /// serial scheme. After an error, the starts and makespan are meaningless.
    ///
    /// # Errors
    ///
    /// An [`SgsError`] if the project is not classical RCPSP, or if `list` is
    /// not a permutation of its activities in which every activity comes after
    /// its predecessors.
    pub fn decode(&mut self, project: &Project, list: &[ActivityId]) -> Result<(), SgsError> {
        check_classical(project)?;
        if list.len() != project.activity_count() {
            return Err(SgsError::ListLength {
                expected: project.activity_count(),
                found: list.len(),
            });
        }
        self.reset(project);
        for &activity in list {
            match self.is_scheduled.get(activity.0) {
                None => return Err(SgsError::UnknownActivity(activity)),
                Some(true) => return Err(SgsError::RepeatedActivity(activity)),
                Some(false) => {}
            }
            let ready = self.precedence_ready_time(project, activity)?;
            let start = self.earliest_resource_fit(project, activity, ready);
            self.place(project, activity, start);
        }
        Ok(())
    }

    /// Returns each activity's start from the last decode, in id order.
    pub fn starts(&self) -> &[i64] {
        &self.starts
    }

    /// Returns the largest finish from the last decode, or 0 for a project
    /// without activities.
    pub fn makespan(&self) -> i64 {
        self.makespan
    }

    /// Empties the profiles, groups the precedences of `project` by the
    /// activity they enter and clears the schedule, reusing every buffer.
    fn reset(&mut self, project: &Project) {
        let activities = project.activity_count();
        self.profiles.resize_with(project.resource_count(), Profile::default);
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            profile.reset(project.capacity(ResourceId(index)));
        }
        self.group_incoming(project);
        self.is_scheduled.clear();
        self.is_scheduled.resize(activities, false);
        self.starts.clear();
        self.starts.resize(activities, 0);
        self.makespan = 0;
    }

    /// Fills `offsets` and `incoming` with the precedences of `project`
    /// grouped by the activity they enter, in id order within each group.
    fn group_incoming(&mut self, project: &Project) {
        let activities = project.activity_count();
        // A counting sort by the `to` activity. After the running sum,
        // `offsets[j]` is the end of j's group, and filling the group from its
        // end moves it back to the group's start.
        let precedences = project.precedences();
        self.offsets.clear();
        self.offsets.resize(activities + 1, 0);
        for precedence in precedences {
            self.offsets[precedence.to.0] += 1;
        }
        for index in 1..activities {
            self.offsets[index] += self.offsets[index - 1];
        }
        self.offsets[activities] = precedences.len();
        self.incoming.clear();
        self.incoming.resize(precedences.len(), PrecedenceId(0));
        for (index, precedence) in precedences.iter().enumerate().rev() {
            let slot = &mut self.offsets[precedence.to.0];
            *slot -= 1;
            self.incoming[*slot] = PrecedenceId(index);
        }
    }

    /// Returns the earliest start that the precedences into `activity` allow,
    /// given its scheduled predecessors.
    fn precedence_ready_time(&self, project: &Project, activity: ActivityId) -> Result<i64, SgsError> {
        let mut ready = 0;
        for &precedence_id in &self.incoming[self.offsets[activity.0]..self.offsets[activity.0 + 1]] {
            let precedence = project.precedence(precedence_id);
            if !self.is_scheduled[precedence.from.0] {
                return Err(SgsError::ListBreaksPrecedence {
                    precedence: precedence_id,
                });
            }
            ready = ready.max(self.starts[precedence.from.0] + precedence.lag);
        }
        Ok(ready)
    }

    /// Returns the earliest start from `ready` on at which every resource has
    /// room for `activity`. Each pass moves the start to the first fit on each
    /// profile in turn, until a pass moves it no further.
    fn earliest_resource_fit(&self, project: &Project, activity: ActivityId, ready: i64) -> i64 {
        let duration = project.duration(activity);
        let mut start = ready;
        loop {
            let mut has_moved = false;
            for (index, profile) in self.profiles.iter().enumerate() {
                let demand = project.demand(activity, ResourceId(index));
                let fit = profile
                    .earliest_fit(start, duration, demand)
                    .expect("the builder keeps each demand within its capacity");
                if fit > start {
                    start = fit;
                    has_moved = true;
                }
            }
            if !has_moved {
                return start;
            }
        }
    }

    /// Starts `activity` at `start` and adds its demands to the profiles.
    fn place(&mut self, project: &Project, activity: ActivityId, start: i64) {
        let duration = project.duration(activity);
        for (index, profile) in self.profiles.iter_mut().enumerate() {
            profile.add(start, duration, project.demand(activity, ResourceId(index)));
        }
        self.is_scheduled[activity.0] = true;
        self.starts[activity.0] = start;
        self.makespan = self.makespan.max(start + duration);
    }
}

/// Returns an error for the first precedence whose lag is below the duration
/// of its `from` activity.
pub(crate) fn check_classical(project: &Project) -> Result<(), SgsError> {
    let is_below_duration = |precedence: &Precedence| precedence.lag < project.duration(precedence.from);
    match project.precedences().iter().position(is_below_duration) {
        Some(index) => Err(SgsError::LagBelowDuration {
            precedence: PrecedenceId(index),
        }),
        None => Ok(()),
    }
}

/// The reason the serial scheme refused a project or an activity list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SgsError {
    /// The precedence's lag is below the duration of its `from` activity, so
    /// the project is not classical RCPSP. Every negative and maximum lag is
    /// one of these.
    LagBelowDuration { precedence: PrecedenceId },
    /// The list does not have one entry per activity.
    ListLength { expected: usize, found: usize },
    /// The list holds an activity that the project does not have.
    UnknownActivity(ActivityId),
    /// The list holds the activity twice.
    RepeatedActivity(ActivityId),
    /// The list puts the precedence's `to` activity before its `from` activity.
    ListBreaksPrecedence { precedence: PrecedenceId },
    /// The critical path method, which the priority rules rely on, refused the
    /// project.
    Cpm(CpmError),
}

impl Display for SgsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LagBelowDuration { precedence } => write!(
                formatter,
                "precedence {} has a lag below the duration of its first activity, which the schedule-generation \
                 schemes cannot handle; they accept classical RCPSP only",
                precedence.index()
            ),
            Self::ListLength { expected, found } => {
                write!(formatter, "the activity list needs {expected} entries but has {found}")
            }
            Self::UnknownActivity(activity) => {
                write!(
                    formatter,
                    "the activity list holds activity {}, which does not exist",
                    activity.index()
                )
            }
            Self::RepeatedActivity(activity) => {
                write!(formatter, "the activity list holds activity {} twice", activity.index())
            }
            Self::ListBreaksPrecedence { precedence } => write!(
                formatter,
                "the activity list puts the second activity of precedence {} before the first",
                precedence.index()
            ),
            Self::Cpm(error) => write!(formatter, "the critical path method failed: {error}"),
        }
    }
}

impl Error for SgsError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Cpm(error) => Some(error),
            _ => None,
        }
    }
}
