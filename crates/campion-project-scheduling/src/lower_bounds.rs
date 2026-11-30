//! The LB0 and LB1 lower bounds on the makespan of a classical
//! resource-constrained project scheduling problem (RCPSP), which the RCPSP
//! heuristics report beside their schedules.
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

use crate::cpm::{self, CpmError};
use crate::model::{ActivityId, Project, ResourceId};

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
