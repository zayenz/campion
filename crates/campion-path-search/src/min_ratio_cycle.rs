//! Minimum ratio cycles of a [`Digraph`] with a weight and a transit time per edge, by
//! Howard's policy iteration.
//!
//! The ratio of a cycle is its total weight over its total time. [`solve`] finds a cycle
//! of least ratio in an [`Instance`], with potentials that prove no cycle has a lower one,
//! or a topological order that proves the digraph has no cycle at all. The instance checks
//! either without trusting the solve:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_path_search::min_ratio_cycle::{Instance, MinRatioCycleOutcome, Ratio, solve};
//!
//! // Nodes 0 and 1 form a cycle of weight 3 over time 4, and node 2 a self-loop of
//! // weight 2 over time 1.
//! let graph = Digraph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 2, 2])?;
//! let instance = Instance::new(&graph, &[1, 2, 0, 2], &[3, 1, 0, 1])?;
//! let MinRatioCycleOutcome::Optimal(found) = solve(&instance) else {
//!     panic!("the digraph has cycles");
//! };
//! assert_eq!(found.ratio, Ratio::new(3, 4).unwrap());
//! assert_eq!(instance.check_ratio_cycle(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Weights are `i64`, and an infinite weight, `i64::MAX`, makes its edge absent, as
//! everywhere in this crate. Times are `i64` integers that are not negative, so that the
//! ratio is an exact rational, [`Ratio`]. Every cycle of edges of finite weight must take a
//! positive total time, or no ratio is defined: [`Instance::new`] refuses a cycle of zero
//! total time as [`RatioError::ZeroTimeCycle`], with the cycle. A self-loop of finite
//! weight is a cycle of one arc, and parallel edges are kept, each with its own id. Only
//! directed graphs are taken, as for [`min_mean_cycle`](crate::min_mean_cycle).
//!
//! With every time one, the ratio is the mean that
//! [`min_mean_cycle`](crate::min_mean_cycle) finds. The ratio is a function of the input:
//! permuting the edges leaves it unchanged. The cycle and the potentials can change with
//! the edge order. A repeated call returns the same result.
//!
//! # Certificate
//!
//! A [`RatioCycle`] holds a cycle of ratio λ = p / q, weight p over time q, and an integer
//! potential d per node under which every arc from u to v of finite weight w and time t has
//! d(v) ≤ d(u) + q·w − p·t, a reduced weight that is not negative. Around any cycle these
//! inequalities add up to q times its weight minus p times its time, at least zero, so no
//! cycle has a ratio below λ.
//!
//! [`Instance::check_ratio_cycle`] confirms a claim from the input alone. It requires, in
//! this order:
//!
//! 1. A cycle that [`single_source::Instance::check_cycle`] accepts: at least one edge and
//!    at most n, from a start that is a node, each edge of finite weight and leaving the
//!    node where the one before it ends, the last back into the start.
//! 2. A cycle whose weight over its time equals the claimed ratio, as rationals.
//! 3. A potential per node.
//! 4. Every edge of finite weight with a reduced weight that is not negative, for the
//!    claimed ratio's weight p and time q.
//!
//! The check of potentials computes in `i128`, so it is exact for any claimed potentials.
//! [`Instance::check_acyclic`] confirms the order of a digraph with no cycle, as for the
//! mean.
//!
//! # The algorithm
//!
//! [The algorithm of the mean](crate::min_mean_cycle#the-algorithm), with each edge's
//! time in place of one: the policy cycle of least ratio p / q gives the weights q·w − p·t,
//! and a component's distances for its own ratio p_c / q_c, scaled by q / q_c and rounded
//! down, certify p / q, because no time is negative.
//!
//! - A. Dasdan, S. S. Irani and R. K. Gupta, Efficient algorithms for optimum cycle mean
//!   and optimum cost to time ratio problems, Design Automation Conference, 1999.
//!
//! [`brute_force::minimum_cycle_ratio`](crate::brute_force::minimum_cycle_ratio) is the
//! oracle. It enumerates the simple cycles, so it serves small digraphs only.
//!
//! # Range
//!
//! A cycle time must fit in `i64`, so nT must fit even when every cost is zero.
//! Let W be the largest magnitude of a finite weight, T the largest time of an edge of
//! finite weight, or one if that is zero, and k be 4n rounded up to a power of two. Then
//! [`Instance::new`] applies the [range rule of `single_source`](crate::single_source#range)
//! with 4n²WT² in place of W: 4kn²WT² must stay below `i64::MAX`, and it refuses weights
//! and times that break the rule as [`PathError::Overflow`]. So with two nodes and every
//! time one, k is 8 and the largest magnitude accepted is 2⁵⁶ − 1, where the rule of the
//! mean accepts 2⁵⁸ − 1.
//!
//! A cycle's weight p is at most nW and its time q at most nT, so a weight q·w − p·t is at
//! most S = 2nWT in magnitude, and a distance of a solve, which the mean's argument bounds
//! by 2n of those, at most 2nS. The rule is stricter than the mean's, which has S in place
//! of 4n²WT², because a component's ratio can be as large as nW: scaled by q / q_c, which
//! is up to nT, a component's distances are each at most 2n_c·nT·S for its n_c nodes. The
//! spans of the components and one weight per arc between them, which the offsets add up
//! along a chain of components, stay below (2n + 1)·4n²WT², within the rule.

use std::cmp::Ordering;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::scc::SccWorkspace;
use campion_graph::{Digraph, EdgeId, Mask, NodeId, View};

use crate::howard::{self, CycleNetwork};
use crate::single_source::{self, Cycle, Network, PathError};

mod check;

pub use check::Violation;

/// A digraph with validated weights and times, which is what a solve takes and what a
/// claimed result is checked against. It borrows all three.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Digraph,
    /// The same digraph and weights as a single-source instance, for its check of a cycle.
    paths: single_source::Instance<'a, i64>,
    times: &'a [i64],
}

impl<'a> Instance<'a> {
    /// Prepares a solve on `graph`. It checks, in this order, that there is one weight per
    /// edge, that no weight is `i64::MIN`, that there is one time per edge, that no time is
    /// negative, that the weights and times are in the range that [the module](self#range)
    /// gives, and that no cycle of edges of finite weight takes zero total time.
    pub fn new(graph: &'a Digraph, weights: &'a [i64], times: &'a [i64]) -> Result<Self, RatioError> {
        let paths = single_source::Instance::for_every_source(Network::Directed(graph), weights)?;
        if times.len() != weights.len() {
            return Err(RatioError::TimeCount {
                edges: weights.len(),
                times: times.len(),
            });
        }
        if let Some(position) = times.iter().position(|&time| time < 0) {
            return Err(RatioError::NegativeTime {
                edge: EdgeId::new(position as u32),
            });
        }
        let instance = Self { graph, paths, times };
        instance.confirm_range()?;
        match instance.zero_time_cycle() {
            Some(cycle) => Err(RatioError::ZeroTimeCycle(cycle)),
            None => Ok(instance),
        }
    }

    /// Returns the digraph.
    pub fn graph(&self) -> &'a Digraph {
        self.graph
    }

    /// Returns the weight of each edge, indexed by [`EdgeId`].
    pub fn weights(&self) -> &'a [i64] {
        self.paths.weights()
    }

    /// Returns the time of each edge, indexed by [`EdgeId`].
    pub fn times(&self) -> &'a [i64] {
        self.times
    }

    fn network(&self) -> CycleNetwork<'a> {
        CycleNetwork {
            graph: self.graph,
            weights: self.weights(),
            times: Some(self.times),
        }
    }

    /// Applies [the range rule](self#range) to the weights and times.
    fn confirm_range(&self) -> Result<(), PathError> {
        let nodes = self.graph.node_count();
        let network = self.network();
        let edges = (0..self.graph.edge_count()).map(EdgeId::new);
        let longest = edges
            .filter(|&edge| network.is_present(edge))
            .map(|edge| network.time(edge))
            .max()
            .unwrap_or(0)
            .max(1);
        let n = i64::from(nodes);
        // A zero cost makes the product below zero even when a cycle's time overflows.
        n.checked_mul(longest).ok_or(PathError::Overflow)?;
        // 4n²WT², checking each product, because n² alone can overflow.
        let largest_scaled = [4 * n, n, longest, longest]
            .into_iter()
            .try_fold(single_source::largest_magnitude(self.weights()), i64::checked_mul)
            .ok_or(PathError::Overflow)?;
        single_source::distance_limit(largest_scaled, nodes).ok_or(PathError::Overflow)?;
        Ok(())
    }

    /// Returns a cycle of edges of finite weight and time zero, if there is one: a
    /// self-loop, or else a cycle that [`campion_graph::scc`] finds among those edges.
    fn zero_time_cycle(&self) -> Option<Cycle> {
        let network = self.network();
        let is_instant = |edge: EdgeId| network.is_present(edge) && network.time(edge) == 0;
        let edges = self.graph.edges();
        let self_loop = (0..edges.len()).find(|&position| {
            let [from, to] = edges[position];
            from == to && is_instant(EdgeId::new(position as u32))
        });
        if let Some(position) = self_loop {
            return Some(Cycle {
                start: edges[position][0],
                edges: vec![EdgeId::new(position as u32)],
            });
        }
        let mut instant_edges = Mask::showing_all(self.graph.edge_count());
        for position in 0..edges.len() {
            if !is_instant(EdgeId::new(position as u32)) {
                instant_edges.hide(position);
            }
        }
        let view = View {
            nodes: None,
            edges: Some(&instant_edges),
        };
        let mut workspace = SccWorkspace::new();
        workspace
            .solve_in(self.graph, view)
            .expect("the mask has one flag per edge of the graph");
        let arcs = workspace.cycle();
        let first = arcs.first()?;
        Some(Cycle {
            start: self.graph.ends(first.edge())[0],
            edges: arcs.iter().map(|arc| arc.edge()).collect(),
        })
    }
}

/// The ratio of a cycle: its weight over its time, an exact rational with a positive time.
///
/// Ratios compare and equal as rationals, so 2 / 4 equals 1 / 2, while
/// [`weight`](Self::weight) and [`time`](Self::time) keep the cycle's own numbers.
#[derive(Debug, Clone, Copy)]
pub struct Ratio {
    weight: i64,
    time: i64,
}

impl Ratio {
    /// Returns the ratio of `weight` over `time`, or `None` if `time` is not positive.
    pub fn new(weight: i64, time: i64) -> Option<Self> {
        (time > 0).then_some(Self { weight, time })
    }

    /// Returns the total weight p of the ratio p / q.
    pub fn weight(self) -> i64 {
        self.weight
    }

    /// Returns the total time q of the ratio p / q, which is positive.
    pub fn time(self) -> i64 {
        self.time
    }
}

impl PartialEq for Ratio {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Ratio {}

impl PartialOrd for Ratio {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Ratio {
    /// Compares p₁ / q₁ with p₂ / q₂ as p₁q₂ with p₂q₁, which `i128` holds exactly.
    fn cmp(&self, other: &Self) -> Ordering {
        let cross = |ratio: &Self, by: &Self| i128::from(ratio.weight) * i128::from(by.time);
        cross(self, other).cmp(&cross(other, self))
    }
}

/// A cycle of least ratio, with the potentials that prove it, as
/// [the module](self#certificate) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct RatioCycle {
    /// The cycle's own weight over its time.
    pub ratio: Ratio,
    /// The cycle, its edges in order from its start back to it.
    pub cycle: Cycle,
    /// Each node's potential, indexed by [`NodeId`], under which every edge of finite
    /// weight w and time t from u to v has d(v) ≤ d(u) + q·w − p·t for the ratio p / q.
    /// None is above zero.
    pub potentials: Vec<i64>,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum MinRatioCycleOutcome {
    /// A cycle of least ratio.
    Optimal(RatioCycle),
    /// The edges of finite weight close no cycle, as `order` shows: every node once, and
    /// every edge of finite weight from an earlier node to a later one.
    Infeasible { order: Vec<NodeId> },
}

/// Finds a cycle of least ratio in the instance, or a topological order if the edges of
/// finite weight close no cycle, by [the algorithm](self#the-algorithm) of the module.
pub fn solve(instance: &Instance<'_>) -> MinRatioCycleOutcome {
    howard::solve(&instance.network())
}

/// The reason [`Instance::new`] refuses its input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RatioError {
    /// The weights do not fit the graph, or the weights and times are out of
    /// [range](self#range), as [`PathError::Overflow`].
    Path(PathError),
    /// The slice does not have one time per edge.
    TimeCount { edges: usize, times: usize },
    /// The time of this edge is negative.
    NegativeTime { edge: EdgeId },
    /// This cycle of edges of finite weight takes zero total time, so it has no ratio.
    ZeroTimeCycle(Cycle),
}

impl Display for RatioError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Path(error) => error.fmt(formatter),
            Self::TimeCount { edges, times } => write!(formatter, "the graph has {edges} edges but {times} times"),
            Self::NegativeTime { edge } => write!(formatter, "edge {} has a negative time", edge.index()),
            Self::ZeroTimeCycle(cycle) => write!(
                formatter,
                "a cycle of {} edges through node {} takes zero total time",
                cycle.edges.len(),
                cycle.start.index()
            ),
        }
    }
}

impl Error for RatioError {}

impl From<PathError> for RatioError {
    fn from(error: PathError) -> Self {
        Self::Path(error)
    }
}
