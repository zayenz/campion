//! Simple temporal networks: whether a project's minimum and maximum lags are
//! consistent, ignoring resources.
//!
//! [`solve`] takes any [`Project`], whatever cycles its lags form, and returns
//! its [`Consistency`]: the earliest starts if some schedule meets every lag,
//! and otherwise a cycle of lags whose total is positive, which no schedule
//! can meet. On request it also returns the [`MinimalNetwork`], the tightest
//! lag that the network implies between every pair of activities. [`check`]
//! confirms either answer from the project alone:
//!
//! ```
//! use campion_project_scheduling::stn::{self, Consistency, Options};
//! use campion_project_scheduling::{PrecedenceId, Project};
//!
//! let mut builder = Project::builder();
//! let pour = builder.add_activity(2)?;
//! let strip = builder.add_activity(1)?;
//! // The formwork comes off at least 3 and at most 5 after the pour starts.
//! builder.add_precedence(pour, strip, 3)?;
//! builder.add_maximum_lag(pour, strip, 5)?;
//! let project = builder.build()?;
//!
//! let consistency = stn::solve(&project, Options { minimal_network: true })?;
//! let Consistency::Consistent(analysis) = &consistency else {
//!     panic!("the window from 3 to 5 is open");
//! };
//! assert_eq!(analysis.earliest_starts, [0, 3]);
//! assert_eq!(analysis.start_sum, 3);
//! let network = analysis.minimal_network.as_ref().unwrap();
//! assert_eq!(network.lag(pour, strip), Some(3));
//! assert_eq!(network.lag(strip, pour), Some(-5));
//! assert_eq!(stn::check(&project, &consistency), Ok(()));
//!
//! // At most 2 after the pour closes a cycle of lags with total 3 - 2 = 1.
//! builder = Project::builder();
//! let pour = builder.add_activity(2)?;
//! let strip = builder.add_activity(1)?;
//! builder.add_precedence(pour, strip, 3)?;
//! builder.add_maximum_lag(pour, strip, 2)?;
//! let project = builder.build()?;
//!
//! let consistency = stn::solve(&project, Options::default())?;
//! let Consistency::Inconsistent { cycle } = &consistency else {
//!     panic!("the lags contradict each other");
//! };
//! assert_eq!(cycle.len(), 2);
//! assert_eq!(stn::check(&project, &consistency), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The method
//!
//! A precedence (i, j, l) means S_j ≥ S_i + l, and every start is at least 0.
//! Add a time origin with an arc of weight zero to every activity, so that the
//! origin's arcs say S_j ≥ 0. A schedule that meets every lag then exists if
//! and only if no cycle of lags has a positive total, and the earliest start
//! of an activity is the length of a longest path to it from the origin. The
//! origin reaches every activity, so a positive cycle is found in whichever
//! component it lies, connected to the rest or not.
//!
//! [`campion_path_search::bellman_ford::shortest_paths`] runs from the origin
//! over the negated lags, where a longest path is a shortest one and a
//! positive cycle a negative one. It takes O(nm) time for n activities and m
//! precedences. No arc enters the origin, so every cycle it returns is a cycle
//! of the project's precedences.
//!
//! The minimal network holds, for each pair (i, j), the length of a longest
//! path from i to j: every schedule has S_j − S_i at least that, and the
//! earliest schedule after fixing S_i meets it with equality. A pair with no
//! path has no implied lag. [`campion_path_search::floyd_warshall::shortest_paths`]
//! finds them over the same negated lags in O(n³ + m) time, with two (n + 1) ×
//! (n + 1) matrices. The origin adds no path between two activities, because
//! no arc enters it.
//!
//! # The certificate
//!
//! The earliest starts are a schedule: they start at 0 or later and meet every
//! lag. They are also the earliest: tight lags join each activity to one that
//! starts at 0, so its start is the length of a path from time 0, which every
//! schedule must allow. A feasible schedule that starts any activity later has
//! an activity without such a chain. A cycle of lags with a positive total
//! proves that no schedule exists, since adding its inequalities gives 0 ≥ the
//! total. Each row of the minimal network is certified the same way, from the
//! row's activity at zero.
//!
//! # Errors
//!
//! - A deadline below the duration, the largest earliest finish, is a
//!   [`StnError::DeadlineBelowDuration`]. The earliest starts are the earliest,
//!   so no schedule meets the deadline.
//! - The builder keeps every sum of times below `i64::MAX`, but the searches
//!   need more room, as their [range rule](campion_path_search::single_source#range)
//!   says: four times one more than the activity count, rounded up to a power
//!   of two, times the largest lag magnitude must stay below `i64::MAX`, and
//!   for the minimal network the [all-pairs rule](campion_path_search::all_pairs#range)
//!   applies that factor twice. A project beyond either is a
//!   [`StnError::TimeRange`].
//! - Earliest starts whose sum reaches `i64::MAX`, the infinite
//!   [`Cost`](campion_core::Cost), are a [`StnError::StartSumOverflow`].
//! - A project with 2³² − 1 or more activities, so many precedences that the
//!   network's edges do not fit in `campion-graph`'s ids, or a minimal network
//!   too large to allocate is a [`StnError::TooLarge`].
//!
//! The earliest starts, the start sum, the minimal network and whether the
//! project is consistent are functions of the project. The cycle found can
//! change with the order of the precedences.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, NodeId};
use campion_path_search::all_pairs::{self, AllPairsError};
use campion_path_search::bellman_ford::{self, ShortestPathsOutcome};
use campion_path_search::floyd_warshall;
use campion_path_search::single_source::{self, NegativeCycle, PathError};

use crate::model::{ActivityId, PrecedenceId, Project};

mod check;

pub use check::{Violation, check};

/// What [`solve`] computes besides consistency.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// Whether to find the [`MinimalNetwork`] of a consistent project. The
    /// default is not to.
    pub minimal_network: bool,
}

/// Whether a project's lags admit a schedule, with the witness either way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Consistency {
    /// Some schedule meets every lag.
    Consistent(Analysis),
    /// No schedule meets every lag. `cycle` holds precedences in cycle order,
    /// the first leaving the activity where the last ends and each later one
    /// leaving the activity where the one before it ends, whose lags have a
    /// positive total.
    Inconsistent { cycle: Vec<PrecedenceId> },
}

/// The earliest starts of a consistent project, and its minimal network if
/// [`Options`] asked for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Analysis {
    /// Each activity's earliest start, in id order.
    pub earliest_starts: Vec<i64>,
    /// The sum of the earliest starts, which is the objective a run records.
    pub start_sum: i64,
    /// The minimal network, if it was asked for.
    pub minimal_network: Option<MinimalNetwork>,
}

/// The tightest lag that a consistent project's precedences imply between each
/// ordered pair of activities: the length of a longest path of lags from one
/// to the other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MinimalNetwork {
    /// The implied lag from activity i to activity j at i · n + j, for n
    /// activities, or `None` if no path of lags joins them. Every activity has
    /// lag 0 to itself.
    pub lags: Vec<Option<i64>>,
}

impl MinimalNetwork {
    /// Returns the implied lag from `from` to `to`: every schedule starts `to`
    /// at least that long after `from`. `None` means the precedences put no
    /// such bound.
    ///
    /// # Panics
    ///
    /// If either activity is out of range or `lags` is not n × n.
    pub fn lag(&self, from: ActivityId, to: ActivityId) -> Option<i64> {
        let activities = self.lags.len().isqrt();
        assert_eq!(activities * activities, self.lags.len(), "the lags are n × n");
        assert!(from.0 < activities && to.0 < activities, "both activities exist");
        self.lags[from.0 * activities + to.0]
    }
}

/// Decides whether the lags of `project` admit a schedule and finds the
/// earliest starts, or a cycle of lags with a positive total, as
/// [the module](self) describes.
///
/// # Errors
///
/// A [`StnError`] if the deadline is below the duration, or the project is
/// beyond the searches' range or size.
pub fn solve(project: &Project, options: Options) -> Result<Consistency, StnError> {
    let network = NegatedLags::new(project)?;
    let earliest_starts = match network.earliest_starts()? {
        EarliestStarts::Found(starts) => starts,
        EarliestStarts::Blocked { cycle } => return Ok(Consistency::Inconsistent { cycle }),
    };
    check_deadline(project, &earliest_starts)?;
    let start_sum = earliest_starts
        .iter()
        .try_fold(0_i64, |sum, &start| sum.checked_add(start))
        .filter(|&sum| sum < i64::MAX)
        .ok_or(StnError::StartSumOverflow)?;
    let minimal_network = options.minimal_network.then(|| network.minimal_network()).transpose()?;
    Ok(Consistency::Consistent(Analysis {
        earliest_starts,
        start_sum,
        minimal_network,
    }))
}

/// The precedences as a digraph weighted by their negated lags, so that a
/// shortest path is a longest path of lags, with the time origin.
///
/// Node i is activity i and node n the origin. Edge e below m is precedence
/// e, and edge m + i joins the origin to activity i with weight zero.
struct NegatedLags {
    graph: Digraph,
    weights: Vec<i64>,
    origin: NodeId,
}

/// What a search from the origin found.
enum EarliestStarts {
    /// Each activity's earliest start, in id order.
    Found(Vec<i64>),
    /// A cycle of precedences whose lags have a positive total.
    Blocked { cycle: Vec<PrecedenceId> },
}

impl NegatedLags {
    fn new(project: &Project) -> Result<Self, StnError> {
        let activities = project.activity_count();
        let origin = u32::try_from(activities).map_err(|_| StnError::TooLarge)?;
        let node_count = origin.checked_add(1).ok_or(StnError::TooLarge)?;
        let precedence_ends = project
            .precedences()
            .iter()
            .map(|precedence| (precedence.from.0 as u32, precedence.to.0 as u32));
        let origin_arc_ends = (0..origin).map(|activity| (origin, activity));
        let (sources, targets): (Vec<u32>, Vec<u32>) = precedence_ends.chain(origin_arc_ends).unzip();
        let graph = Digraph::from_edges(node_count, &sources, &targets).map_err(|_| StnError::TooLarge)?;

        // The builder keeps every lag's magnitude below `i64::MAX`, so each
        // negates.
        let negated_lags = project.precedences().iter().map(|precedence| -precedence.lag);
        let weights = negated_lags.chain((0..activities).map(|_| 0)).collect();
        Ok(Self {
            graph,
            weights,
            origin: NodeId::new(origin),
        })
    }

    fn activity_count(&self) -> usize {
        self.origin.index()
    }

    /// Runs Bellman-Ford from the origin.
    fn earliest_starts(&self) -> Result<EarliestStarts, StnError> {
        let instance =
            single_source::Instance::directed(&self.graph, &self.weights, self.origin).map_err(range_error)?;
        let outcome = bellman_ford::shortest_paths(&instance).expect("Bellman-Ford never rounds on i64");
        Ok(match outcome {
            ShortestPathsOutcome::Optimal(paths) => EarliestStarts::Found(
                paths.distances[..self.activity_count()]
                    .iter()
                    .map(|&distance| {
                        assert_ne!(distance, i64::MAX, "the origin reaches every activity");
                        -distance
                    })
                    .collect(),
            ),
            ShortestPathsOutcome::Infeasible { cycle } => EarliestStarts::Blocked {
                cycle: self.precedences_of(&cycle),
            },
        })
    }

    /// Maps a cycle of the digraph to the project's precedences. No edge
    /// enters the origin, so every edge of a cycle is a precedence.
    fn precedences_of(&self, cycle: &NegativeCycle) -> Vec<PrecedenceId> {
        let precedences = self.weights.len() - self.activity_count();
        cycle
            .edges
            .iter()
            .map(|edge| {
                assert!(edge.index() < precedences, "no cycle passes the origin");
                PrecedenceId(edge.index())
            })
            .collect()
    }

    /// Runs Floyd-Warshall over the whole digraph and keeps the pairs of
    /// activities. Bellman-Ford has found no positive cycle, and the origin
    /// closes none, so the lags are consistent.
    fn minimal_network(&self) -> Result<MinimalNetwork, StnError> {
        let instance = all_pairs::Instance::directed(&self.graph, &self.weights).map_err(range_error)?;
        let paths = match floyd_warshall::shortest_paths(&instance) {
            Ok(all_pairs::ShortestPathsOutcome::Optimal(paths)) => paths,
            Ok(all_pairs::ShortestPathsOutcome::Infeasible { .. }) => {
                unreachable!("Bellman-Ford from the origin found no positive cycle")
            }
            Err(AllPairsError::TooLarge { .. }) => return Err(StnError::TooLarge),
            Err(AllPairsError::Rounding) => unreachable!("Floyd-Warshall never rounds on i64"),
        };
        let activities = self.activity_count();
        let width = activities + 1;
        let lags = (0..activities)
            .flat_map(|from| (0..activities).map(move |to| from * width + to))
            .map(|entry| match paths.distances[entry] {
                i64::MAX => None,
                distance => Some(-distance),
            })
            .collect();
        Ok(MinimalNetwork { lags })
    }
}

fn range_error(error: PathError) -> StnError {
    match error {
        PathError::Overflow => StnError::TimeRange,
        other => unreachable!("the network has a weight per edge, all finite, and the origin: {other}"),
    }
}

/// Refuses a deadline below the largest earliest finish.
fn check_deadline(project: &Project, earliest_starts: &[i64]) -> Result<(), StnError> {
    let Some(deadline) = project.deadline() else {
        return Ok(());
    };
    // Each earliest finish is at most the builder's horizon, below `i64::MAX`.
    let finishes = earliest_starts
        .iter()
        .enumerate()
        .map(|(index, &start)| start + project.duration(ActivityId(index)));
    let duration = finishes.max().unwrap_or(0);
    if deadline < duration {
        return Err(StnError::DeadlineBelowDuration { deadline, duration });
    }
    Ok(())
}

/// The reason [`solve`] could not decide a project.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StnError {
    /// The lags are consistent, but the project's deadline is below the largest
    /// earliest finish, so no schedule meets it.
    DeadlineBelowDuration { deadline: i64, duration: i64 },
    /// The lags are too large for the range rule of a search.
    TimeRange,
    /// The earliest starts add up to `i64::MAX` or more.
    StartSumOverflow,
    /// The project has too many activities or precedences for a
    /// `campion-graph` digraph, or its minimal network does not fit in memory.
    TooLarge,
}

impl Display for StnError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::DeadlineBelowDuration { deadline, duration } => write!(
                formatter,
                "the deadline {deadline} is below the earliest project duration {duration}"
            ),
            Self::TimeRange => write!(formatter, "the lags are too large for the path searches"),
            Self::StartSumOverflow => write!(formatter, "the earliest starts add up to too much for an i64 cost"),
            Self::TooLarge => write!(formatter, "the project has too many activities or precedences"),
        }
    }
}

impl Error for StnError {}
