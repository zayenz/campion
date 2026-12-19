//! The critical path method: earliest and latest starts, slack and a critical
//! path of a project's lag network, ignoring resources.
//!
//! [`solve`] takes a [`Project`] whose precedences form no cycle, whatever the
//! signs of their lags, and returns an [`Analysis`]. [`Project::check_cpm`]
//! confirms an analysis from the project alone:
//!
//! ```
//! use campion_project_scheduling::cpm::{self, CriticalPath};
//! use campion_project_scheduling::{ActivityId, PrecedenceId, Project};
//!
//! let mut builder = Project::builder();
//! let design = builder.add_activity(3)?;
//! let order = builder.add_activity(1)?;
//! let build = builder.add_activity(4)?;
//! builder.add_precedence(design, build, 3)?;
//! builder.add_precedence(order, build, 1)?;
//! let project = builder.build()?;
//!
//! let analysis = cpm::solve(&project)?;
//! assert_eq!(analysis.duration, 7);
//! assert_eq!(analysis.earliest_starts, [0, 0, 3]);
//! assert_eq!(analysis.latest_starts, [0, 2, 3]);
//! assert_eq!(analysis.slacks, [0, 2, 0]);
//! assert_eq!(
//!     analysis.critical_path,
//!     Some(CriticalPath { first: ActivityId::new(0), precedences: vec![PrecedenceId::new(0)] })
//! );
//! assert_eq!(project.check_cpm(&analysis), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The method
//!
//! A precedence (i, j, l) means S_j ≥ S_i + l, and every start is at least 0.
//! So the earliest start of an activity is the length of a longest path to it
//! in the network of the precedences, from a source with an arc of weight zero
//! to every activity. [`campion_path_search::dag_paths::longest_paths`] finds
//! those lengths, or refuses a network with a cycle. The project duration is the
//! largest earliest finish, or 0 for a project with no activities.
//!
//! The latest starts are computed against a horizon: the project's deadline if
//! it has one, and otherwise the duration. The tail of an activity is the
//! longest path from it to a sink in the same network, with an arc from each
//! activity to the sink weighted by its duration, and its latest start is the
//! horizon minus its tail. The same longest-path search, over the reversed
//! network from the sink, finds the tails. The latest starts meet every lag and
//! finish by the horizon, and no activity can start later in a schedule that
//! does. The slack of an activity is its latest start minus its earliest start.
//!
//! Both searches take O(n + m) time for n activities and m precedences.
//!
//! # The certificate
//!
//! The earliest starts are potentials: they meet every lag, start at 0 or
//! later and finish by the duration, so the duration is reachable. The
//! [`CriticalPath`] is a chain of tight lags from the source: it starts with an
//! activity at time 0, each lag is tight under the earliest starts, and the
//! final activity's duration ends the chain at the duration. Every schedule
//! starts that chain's activities at least as late, so no schedule is shorter.
//!
//! # Errors
//!
//! - A network with a cycle, as maximum lags usually create, has no topological
//!   order and is a [`CpmError::Cyclic`]. The simple temporal network solver,
//!   `stn`, handles such projects.
//! - A deadline below the duration is a [`CpmError::DeadlineBelowDuration`].
//! - The builder keeps every sum of times below `i64::MAX`, but the longest-path
//!   search needs more room, as its [range rule](campion_path_search::single_source#range)
//!   says: four times one more than the activity count, rounded up to a power of
//!   two, times the largest duration or lag magnitude must stay below `i64::MAX`. A project
//!   beyond that is a [`CpmError::TimeRange`].
//! - A project with 2³² − 1 or more activities, or so many precedences that the
//!   network's edges do not fit in `campion-graph`'s ids, is a
//!   [`CpmError::TooLarge`].
//!
//! The analysis is a function of the project apart from the critical path,
//! which ends at the activity of lowest id among those that finish last, and
//! can change with the order of the precedences among tight ones.

use std::cmp::Reverse;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, NodeId};
use campion_path_search::dag_paths;
use campion_path_search::single_source::{Instance, LongestPaths, PathError};

use crate::model::{ActivityId, PrecedenceId, Project};

mod check;

pub use check::Violation;

/// The earliest and latest starts, slacks and a critical path of a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// The project duration: the largest earliest finish, or 0 without
    /// activities.
    pub duration: i64,
    /// Each activity's earliest start, in id order.
    pub earliest_starts: Vec<i64>,
    /// Each activity's latest start against the deadline, or against the
    /// duration if the project has no deadline, in id order.
    pub latest_starts: Vec<i64>,
    /// Each activity's latest start minus its earliest start, in id order.
    pub slacks: Vec<i64>,
    /// A chain of tight lags whose length is the duration, or `None` for a
    /// project with no activities.
    pub critical_path: Option<CriticalPath>,
}

/// A chain of precedences, each tight under the earliest starts, from an
/// activity that starts at 0 to one that finishes at the project duration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CriticalPath {
    /// The activity that starts the chain, at time 0.
    pub first: ActivityId,
    /// The precedences in chain order: the first leaves `first`, and each
    /// later one leaves the activity that the one before it enters.
    pub precedences: Vec<PrecedenceId>,
}

/// Finds the earliest and latest starts, the slacks and a critical path of
/// `project`, as [the module](self) describes.
///
/// # Errors
///
/// A [`CpmError`] if the precedences form a cycle, the deadline is below the
/// duration, or the project is beyond the search's range or size.
pub fn solve(project: &Project) -> Result<Analysis, CpmError> {
    let earliest = longest_paths(project, Direction::Forward)?;
    let earliest_starts = activity_lengths(&earliest);
    let last_finisher = (0..project.activity_count()).map(ActivityId).max_by_key(|&activity| {
        (
            earliest_starts[activity.0] + project.duration(activity),
            Reverse(activity),
        )
    });
    let duration = last_finisher.map_or(0, |last| earliest_starts[last.0] + project.duration(last));

    let horizon = match project.deadline() {
        Some(deadline) if deadline < duration => return Err(CpmError::DeadlineBelowDuration { deadline, duration }),
        Some(deadline) => deadline,
        None => duration,
    };
    // The forward search has already refused any cycle.
    let tails = activity_lengths(&longest_paths(project, Direction::Backward)?);
    let latest_starts: Vec<i64> = tails.iter().map(|tail| horizon - tail).collect();
    let slacks = latest_starts
        .iter()
        .zip(&earliest_starts)
        .map(|(latest, earliest)| latest - earliest)
        .collect();

    Ok(Analysis {
        duration,
        critical_path: last_finisher.map(|last| trace_critical_path(project, &earliest, last)),
        earliest_starts,
        latest_starts,
        slacks,
    })
}

/// Which way [`longest_paths`] runs through the precedences.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Direction {
    /// Along the precedences, from a source joined to every activity by an arc
    /// of weight zero, which gives the earliest starts.
    Forward,
    /// Against the precedences, from a sink joined to every activity by an arc
    /// weighted by the activity's duration, which gives the tails.
    Backward,
}

/// Finds the longest paths over the precedences in `direction`, from an extra
/// node.
///
/// Node i is activity i and node n the extra node. Edge e below m is
/// precedence e, and edge m + i joins the extra node to activity i.
fn longest_paths(project: &Project, direction: Direction) -> Result<LongestPaths<i64>, CpmError> {
    let activities = project.activity_count();
    let extra_node = u32::try_from(activities).map_err(|_| CpmError::TooLarge)?;
    let node_count = extra_node.checked_add(1).ok_or(CpmError::TooLarge)?;
    let precedence_ends = project.precedences().iter().map(|precedence| match direction {
        Direction::Forward => (precedence.from.0 as u32, precedence.to.0 as u32),
        Direction::Backward => (precedence.to.0 as u32, precedence.from.0 as u32),
    });
    let extra_arc_ends = (0..extra_node).map(|activity| (extra_node, activity));
    let (sources, targets): (Vec<u32>, Vec<u32>) = precedence_ends.chain(extra_arc_ends).unzip();
    let graph = Digraph::from_edges(node_count, &sources, &targets).map_err(|_| CpmError::TooLarge)?;

    let lags = project.precedences().iter().map(|precedence| precedence.lag);
    let extra_arc_weights = (0..activities).map(|activity| match direction {
        Direction::Forward => 0,
        Direction::Backward => project.duration(ActivityId(activity)),
    });
    let weights: Vec<i64> = lags.chain(extra_arc_weights).collect();

    let instance = Instance::directed(&graph, &weights, NodeId::new(extra_node)).map_err(|error| match error {
        PathError::Overflow => CpmError::TimeRange,
        other => unreachable!("the network has a weight per edge, all finite, and the extra node: {other}"),
    })?;
    dag_paths::longest_paths(&instance).map_err(|cycle| CpmError::Cyclic {
        precedences: cycle.edges.iter().map(|edge| PrecedenceId(edge.index())).collect(),
    })
}

/// Returns the activities' lengths from a search of [`longest_paths`], which
/// reaches every activity from the extra node.
fn activity_lengths(paths: &LongestPaths<i64>) -> Vec<i64> {
    let activities = paths.lengths.len() - 1;
    paths.lengths[..activities]
        .iter()
        .map(|length| length.expect("the extra node reaches every activity"))
        .collect()
}

/// Follows the parents of the forward search back from `last` to the source,
/// which gives a chain of tight precedences.
fn trace_critical_path(project: &Project, earliest: &LongestPaths<i64>, last: ActivityId) -> CriticalPath {
    let mut precedences = Vec::new();
    let mut activity = last;
    loop {
        let edge = earliest.parents[activity.0].expect("the extra node reaches every activity");
        // An edge past the precedences is the arc from the source.
        let Some(precedence) = project.precedences().get(edge.index()) else {
            break;
        };
        precedences.push(PrecedenceId(edge.index()));
        activity = precedence.from;
    }
    precedences.reverse();
    CriticalPath {
        first: activity,
        precedences,
    }
}

/// The reason [`solve`] could not analyse a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CpmError {
    /// The precedences form a cycle, given in cycle order, so the network has
    /// no topological order.
    Cyclic { precedences: Vec<PrecedenceId> },
    /// The project's deadline is below its duration.
    DeadlineBelowDuration { deadline: i64, duration: i64 },
    /// The durations and lags are too large for the longest-path search's
    /// range rule.
    TimeRange,
    /// The project has too many activities or precedences for a
    /// `campion-graph` digraph.
    TooLarge,
}

impl Display for CpmError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cyclic { precedences } => write!(
                formatter,
                "the precedences form a cycle of {} lags, which the critical path method cannot \
                 handle; the simple temporal network solver (stn) handles cyclic lag networks",
                precedences.len()
            ),
            Self::DeadlineBelowDuration { deadline, duration } => {
                write!(
                    formatter,
                    "the deadline {deadline} is below the project duration {duration}"
                )
            }
            Self::TimeRange => write!(
                formatter,
                "the durations and lags are too large for the longest-path search"
            ),
            Self::TooLarge => write!(formatter, "the project has too many activities or precedences"),
        }
    }
}

impl Error for CpmError {}
