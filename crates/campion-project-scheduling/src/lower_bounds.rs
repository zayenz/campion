//! Lower bounds on the makespan of a classical resource-constrained project
//! scheduling problem (RCPSP): LB0 and LB1, which the RCPSP heuristics report
//! beside their schedules, and an interval-energy bound with a witness.
//!
//! - LB0 is the critical path duration, the makespan with every resource
//!   ignored, which [`cpm::solve`] returns as [`Analysis::duration`](cpm::Analysis::duration).
//! - LB1, which [`lb1`] returns, is the largest, over the resources, of the
//!   energy that the activities demand, the sum of demand times duration,
//!   divided by the capacity and rounded up. A resource of capacity zero
//!   carries no demand and bounds nothing.
//!
//! [`lower_bound`] returns max(LB0, LB1). Both bounds ignore the deadline and
//! hold for every schedule that meets the precedences and the capacities.
//!
//! ```
//! use campion_project_scheduling::{Project, cpm, lower_bounds};
//!
//! let mut builder = Project::builder();
//! let crane = builder.add_resource(2)?;
//! let lift = builder.add_activity(3)?;
//! let place = builder.add_activity(2)?;
//! builder.set_demand(lift, crane, 2)?;
//! builder.set_demand(place, crane, 1)?;
//! let project = builder.build()?;
//!
//! // The activities may run side by side, but the crane's energy of 8 needs 4.
//! assert_eq!(cpm::solve(&project)?.duration, 3);
//! assert_eq!(lower_bounds::lb1(&project), 4);
//! assert_eq!(lower_bounds::lower_bound(&project)?, 4);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The bounds follow Valls, Ballestín and Quintanilla, Justification and
//! RCPSP: A technique that pays, EJOR 165(2), 2005, and take O(n + m) and
//! O(n R) time for n activities, m precedences and R resources.
//!
//! # The interval-energy bound
//!
//! [`interval_energy`] tests candidate horizons H, starting from
//! max(LB0, LB1). In a schedule that finishes by H, activity i starts in
//! [est_i, lst_i], where est_i is its earliest start and lst_i = H − tail_i,
//! with tail_i the longest path from i to the end of the project. Inside a
//! window [a, b) the activity then runs for at least
//!
//! W_i = max(0, min(b − a, p_i, est_i + p_i − a, b − lst_i)),
//!
//! the smaller of its overlaps with the window at its two extreme starts. If
//! the demands on a resource, each times its activity's W_i, add up to more
//! than the capacity times b − a, no schedule finishes by H, and H + 1 is a
//! lower bound. The windows on each resource start at an est or lst of an
//! activity that demands it and end at such an activity's earliest or latest
//! finish. When a window rejects H, the bound jumps to one past the last
//! horizon that the same window rejects, since the energy a window needs never
//! grows with H, and stops at the first horizon that no window rejects.
//!
//! The [`EnergyWitness`] of the last rejection names the horizon, the
//! resource, the window and each activity's work inside it.
//! [`Project::check_energy_witness`] replays it from the project alone. With
//! three activities that share a unit resource and must all finish 2 before
//! the end of a project of duration 7, LB0 allows 7, but the window [0, 5)
//! would need 6 units of work:
//!
//! ```
//! use campion_project_scheduling::{Project, lower_bounds};
//!
//! let mut builder = Project::builder();
//! let machine = builder.add_resource(1)?;
//! let pack = builder.add_activity(2)?;
//! for _ in 0..3 {
//!     let part = builder.add_activity(2)?;
//!     builder.set_demand(part, machine, 1)?;
//!     builder.add_precedence(part, pack, 2)?;
//! }
//! builder.add_activity(7)?;
//! let project = builder.build()?;
//!
//! assert_eq!(lower_bounds::lower_bound(&project)?, 7);
//! let bound = lower_bounds::interval_energy(&project)?;
//! assert_eq!(bound.value, 8);
//! let witness = bound.witness.expect("the bound rose above max(LB0, LB1)");
//! assert_eq!((witness.horizon, witness.start, witness.end), (7, 0, 5));
//! assert_eq!(project.check_energy_witness(&witness), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Each horizon tried costs O(Σ_r k_r³) time, where k_r activities demand
//! resource r, and one horizon is tried per rejecting window plus one more.
//! This is the energetic reasoning of Baptiste, Le Pape and Nuijten,
//! Constraint-Based Scheduling, 2001, restricted to a subset of the windows;
//! it does not narrow any start time.

use crate::cpm::{self, Analysis, CpmError};
use crate::model::{ActivityId, Project, ResourceId};
use crate::serial_sgs::{SgsError, check_classical};

mod check;

pub use check::Violation;

/// Returns max(LB0, LB1), as [the module](self) describes.
///
/// # Errors
///
/// The [`CpmError`] of [`cpm::solve`], which finds LB0: a cycle of precedences,
/// a deadline below the critical path duration, or times beyond its range.
pub fn lower_bound(project: &Project) -> Result<i64, CpmError> {
    let lb0 = cpm::solve(project)?.duration;
    Ok(lb0.max(lb1(project)))
}

/// Returns LB1: the largest, over the resources, of the demanded energy divided
/// by the capacity and rounded up, or 0 without resources.
pub fn lb1(project: &Project) -> i64 {
    (0..project.resource_count())
        .map(|index| energy_bound(project, ResourceId(index)))
        .max()
        .unwrap_or(0)
}

/// Returns the energy that the activities demand of `resource` divided by its
/// capacity and rounded up, or 0 for a capacity of zero.
fn energy_bound(project: &Project, resource: ResourceId) -> i64 {
    let capacity = project.capacity(resource);
    if capacity == 0 {
        return 0;
    }
    // A product of demand and duration may overflow `i64`, but the quotient
    // is at most the sum of the durations, since no demand exceeds the
    // capacity, and the builder keeps that sum below `i64::MAX`.
    let energy: i128 = (0..project.activity_count())
        .map(ActivityId)
        .map(|activity| i128::from(project.demand(activity, resource)) * i128::from(project.duration(activity)))
        .sum();
    let capacity = i128::from(capacity);
    let bound = (energy + capacity - 1) / capacity;
    i64::try_from(bound).expect("the bound is at most the sum of the durations")
}

/// A makespan lower bound from [`interval_energy`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnergyBound {
    /// The bound: max(LB0, LB1), or one more than the witness's horizon.
    pub value: i64,
    /// The rejection of `value − 1`, or `None` when no window raised
    /// max(LB0, LB1).
    pub witness: Option<EnergyWitness>,
}

/// A window on a resource that needs more energy than the resource offers in
/// every schedule that finishes by `horizon`, so no schedule does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnergyWitness {
    /// The rejected horizon.
    pub horizon: i64,
    /// The resource whose capacity the window exceeds.
    pub resource: ResourceId,
    /// The first time of the window [start, end).
    pub start: i64,
    /// The time just after the window.
    pub end: i64,
    /// Each activity that must run inside the window, in ascending id order.
    pub contributions: Vec<Contribution>,
}

/// The least time an activity runs inside an [`EnergyWitness`]'s window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contribution {
    /// The activity.
    pub activity: ActivityId,
    /// Its time inside the window, above 0.
    pub work: i64,
}

/// Returns the interval-energy bound, as [the module](self) describes. It is
/// at least max(LB0, LB1) and ignores the deadline.
///
/// # Errors
///
/// [`SgsError::LagBelowDuration`] if the project is not classical RCPSP, and
/// [`SgsError::Cpm`] if the critical path method refuses it.
pub fn interval_energy(project: &Project) -> Result<EnergyBound, SgsError> {
    check_classical(project)?;
    let analysis = cpm::solve(project).map_err(SgsError::Cpm)?;
    let times = Times::new(project, &analysis);
    let mut horizon = analysis.duration.max(lb1(project));
    let mut witness = None;
    while let Some(window) = first_rejecting_window(project, &times, horizon) {
        let last = last_rejected_horizon(project, &times, window, horizon);
        witness = Some(witness_at(project, &times, window, last));
        horizon = last
            .checked_add(1)
            .expect("a rejected horizon is below the optimum, which the builder keeps below i64::MAX");
    }
    Ok(EnergyBound {
        value: horizon,
        witness,
    })
}

/// The earliest starts and the tails of the precedence relaxation, which give
/// each activity's start interval at any horizon.
struct Times {
    earliest_starts: Vec<i64>,
    /// The longest path from each activity to the end of the project, its
    /// duration included, so that its latest start is the horizon minus it.
    tails: Vec<i64>,
}

impl Times {
    fn new(project: &Project, analysis: &Analysis) -> Self {
        // The analysis computed its latest starts against this horizon, and a
        // tail does not depend on the horizon.
        let horizon = project.deadline().unwrap_or(analysis.duration);
        Self {
            earliest_starts: analysis.earliest_starts.clone(),
            tails: analysis.latest_starts.iter().map(|&start| horizon - start).collect(),
        }
    }

    fn earliest_finish(&self, project: &Project, activity: ActivityId) -> i64 {
        self.earliest_starts[activity.0] + project.duration(activity)
    }

    fn latest_start(&self, activity: ActivityId, horizon: i64) -> i64 {
        horizon - self.tails[activity.0]
    }

    fn latest_finish(&self, project: &Project, activity: ActivityId, horizon: i64) -> i64 {
        self.latest_start(activity, horizon) + project.duration(activity)
    }
}

/// An interval [start, end) on a resource.
#[derive(Debug, Clone, Copy)]
struct Window {
    resource: ResourceId,
    start: i64,
    end: i64,
}

/// Returns the first window, by resource, then start, then end, that rejects
/// `horizon`, or `None` if every window fits.
fn first_rejecting_window(project: &Project, times: &Times, horizon: i64) -> Option<Window> {
    for resource in (0..project.resource_count()).map(ResourceId) {
        let activities = demanding_activities(project, resource);
        let (starts, ends) = window_endpoints(project, times, &activities, horizon);
        for &start in &starts {
            for &end in ends.iter().filter(|&&end| end > start) {
                let window = Window { resource, start, end };
                if rejects(project, times, &activities, window, horizon) {
                    return Some(window);
                }
            }
        }
    }
    None
}

/// Returns the ascending, distinct window starts and ends at `horizon`: the
/// earliest and latest starts of `activities`, and their earliest and latest
/// finishes.
fn window_endpoints(project: &Project, times: &Times, activities: &[ActivityId], horizon: i64) -> (Vec<i64>, Vec<i64>) {
    let mut starts = Vec::with_capacity(2 * activities.len());
    let mut ends = Vec::with_capacity(2 * activities.len());
    for &activity in activities {
        starts.extend([times.earliest_starts[activity.0], times.latest_start(activity, horizon)]);
        ends.extend([
            times.earliest_finish(project, activity),
            times.latest_finish(project, activity, horizon),
        ]);
    }
    for points in [&mut starts, &mut ends] {
        points.sort_unstable();
        points.dedup();
    }
    (starts, ends)
}

/// Returns the last horizon from `horizon`, which `window` rejects, that the
/// window still rejects.
fn last_rejected_horizon(project: &Project, times: &Times, window: Window, horizon: i64) -> i64 {
    let activities = demanding_activities(project, window.resource);
    // The window needs no energy once every latest start reaches its end,
    // which happens by `horizon + end` since every tail is at most `horizon`.
    let (mut rejected, mut accepted) = (horizon, horizon.saturating_add(window.end));
    while accepted - rejected > 1 {
        let middle = rejected + (accepted - rejected) / 2;
        if rejects(project, times, &activities, window, middle) {
            rejected = middle;
        } else {
            accepted = middle;
        }
    }
    rejected
}

/// Returns the witness that `window` rejects `horizon`.
fn witness_at(project: &Project, times: &Times, window: Window, horizon: i64) -> EnergyWitness {
    let contributions = demanding_activities(project, window.resource)
        .into_iter()
        .map(|activity| Contribution {
            activity,
            work: minimum_work(project, times, activity, window, horizon),
        })
        .filter(|contribution| contribution.work > 0)
        .collect();
    EnergyWitness {
        horizon,
        resource: window.resource,
        start: window.start,
        end: window.end,
        contributions,
    }
}

/// Returns the activities, in id order, that demand `resource` for a positive
/// duration.
fn demanding_activities(project: &Project, resource: ResourceId) -> Vec<ActivityId> {
    (0..project.activity_count())
        .map(ActivityId)
        .filter(|&activity| project.duration(activity) > 0 && project.demand(activity, resource) > 0)
        .collect()
}

/// Says whether `activities`, the ones that demand the window's resource, need
/// more energy inside `window` than it offers in every schedule that finishes
/// by `horizon`.
fn rejects(project: &Project, times: &Times, activities: &[ActivityId], window: Window, horizon: i64) -> bool {
    // Each term is below the demand sum times the horizon, both below
    // `i64::MAX`, so the sums fit in `i128`.
    let energy: i128 = activities
        .iter()
        .map(|&activity| {
            let work = minimum_work(project, times, activity, window, horizon);
            i128::from(project.demand(activity, window.resource)) * i128::from(work)
        })
        .sum();
    let available = i128::from(project.capacity(window.resource)) * i128::from(window.end - window.start);
    energy > available
}

/// Returns the least time `activity` runs inside `window` when it starts
/// between its earliest start and its latest start at `horizon`.
fn minimum_work(project: &Project, times: &Times, activity: ActivityId, window: Window, horizon: i64) -> i64 {
    let length = window.end - window.start;
    let duration = project.duration(activity);
    // The part of the run after the window's start if the activity starts at
    // its earliest, and before the window's end if it starts at its latest.
    let after_start = times.earliest_finish(project, activity) - window.start;
    let before_end = window.end - times.latest_start(activity, horizon);
    length.min(duration).min(after_start).min(before_end).max(0)
}
