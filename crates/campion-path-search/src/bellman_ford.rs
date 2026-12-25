//! Single-source shortest paths by the Bellman-Ford algorithm, on a
//! [`Digraph`](campion_graph::Digraph) or a [`Graph`](campion_graph::Graph) whose weights
//! may be negative.
//!
//! [`shortest_paths`] solves an [`Instance`] of [`single_source`](crate::single_source).
//! It returns the shortest paths, with a distance and a parent edge per node, or, if the
//! source reaches a cycle of negative total weight, that cycle as a witness. The
//! instance checks either without trusting the search, and the solve runs that check
//! before it returns. Any [`Cost`] type serves:
//!
//! ```
//! use campion_graph::{Digraph, EdgeId, NodeId};
//! use campion_path_search::bellman_ford::{ShortestPathsOutcome, shortest_paths};
//! use campion_path_search::single_source::{Instance, NegativeCycle};
//!
//! // Node 1 is cheaper by way of node 2, through the negative arc back.
//! let graph = Digraph::from_edges(3, &[0, 0, 2], &[1, 2, 1])?;
//! let weights = [4_i64, 1, -2];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//! let ShortestPathsOutcome::Optimal(paths) = shortest_paths(&instance)? else {
//!     panic!("the graph has no cycle");
//! };
//! assert_eq!(paths.distances, [0, -1, 1]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//!
//! // An arc back from node 1 to node 2 closes a cycle of weight -1.
//! let graph = Digraph::from_edges(3, &[0, 0, 2, 1], &[1, 2, 1, 2])?;
//! let weights = [4_i64, 1, -2, 1];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//! let ShortestPathsOutcome::Infeasible { cycle } = shortest_paths(&instance)? else {
//!     panic!("the cycle through nodes 1 and 2 is negative");
//! };
//! assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [module documentation of `single_source`](crate::single_source) describes the
//! instance, its range rule, rounding on `f64` and the checks. Here:
//!
//! - A negative cycle that the source reaches is an outcome, not an error. A negative
//!   cycle that the source cannot reach does not affect its paths and is ignored.
//! - An undirected edge of negative weight is a negative cycle, there and back, and so is
//!   a self-loop of negative weight.
//! - A single node gives a distance of zero and no parent.
//!
//! On `i64` the outcome is a function of the input: permuting the edges leaves every
//! distance and whether the source reaches a negative cycle unchanged. On `f64` a
//! returned set of shortest paths is still the least sums over paths in its arithmetic,
//! so two orders that both give shortest paths give the same distances, but rounding can
//! make one order give shortest paths and another a negative cycle or [`Rounding`]. The
//! parents and the cycle found depend on the edge order, as
//! [the algorithm](self#the-algorithm) gives it, so a repeated call returns the same
//! result.
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Each pass relaxes every edge in id order, the first end to the second and, for an
//! undirected edge, then back. A relaxation that lowers a distance takes effect at once,
//! so a later edge in the same pass sees it, and the node's parent becomes that edge. A
//! pass that lowers nothing ends the solve with the shortest paths. Without a negative
//! cycle that happens by pass n, so the solve takes O(nm) time for n nodes and m edges,
//! and fewer passes when the edge order follows the paths.
//!
//! # Negative cycles
//!
//! After k passes each distance is at most the least sum along a walk of at most k arcs
//! from the source. If pass n still lowers the distance of a node v, its distance is below
//! every sum along a walk of at most n − 1 arcs. Each node's distance is at least its
//! parent's distance plus the parent edge's weight, with equality when it was set, since
//! distances only fall. So if v's parents led back to the source, their path would have a
//! sum at most v's distance and at most n − 1 arcs, which cannot be. They therefore run
//! into a cycle within n steps.
//!
//! The solve also stops as soon as a distance falls below −L, with L from the
//! [range rule](crate::single_source#range). A path of parents back to the source would
//! have a sum above −L, so the parents of that node run into a cycle too. That stop keeps
//! the arithmetic in range: without it, parallel edges around a negative cycle could
//! lower a distance by up to mW in every pass.
//!
//! A cycle among the parents always has a negative total weight on `i64`: when the edge
//! that closed it was relaxed, its tail's distance plus the weights around the cycle came
//! out below the head's distance before. The solve follows the parents n steps from the
//! node, which lands on the cycle, and returns the cycle from there.
//!
//! # Rounding
//!
//! On `i64` every sum is exact, so the arguments above hold and a result always passes
//! its check. On `f64` they can fail, because a sum along the parents and a sum around a
//! cycle from zero round differently. A quiet pass can leave the parents in a cycle that
//! rounding made look like a shortcut: with arcs (0, 1, 0.1), (1, 2, 0.4) and
//! (2, 1, −0.4), the last lowers node 1 from 0.1 to 0.09999999999999998, and the parents
//! of nodes 1 and 2 then point at each other. A pass can also lower the source's distance,
//! or the parents can lead back to the source where a cycle was expected, or the cycle
//! found can sum to zero or more from zero.
//!
//! So before it returns, the solve runs
//! [`check_shortest_paths`](Instance::check_shortest_paths) on shortest paths, or
//! [`check_negative_cycle`](Instance::check_negative_cycle) on a cycle, and returns
//! [`Rounding`] if the check fails. Each check takes O(n + m) time, less than the solve.
//! On `i64` they always pass. On `f64` a returned result is therefore certified in the
//! arithmetic of `f64`, with the limits that [`single_source`](crate::single_source#f64)
//! gives.
//!
//! - R. Bellman, On a routing problem, Quarterly of Applied Mathematics 16, 1958.
//! - L. R. Ford, Network flow theory, RAND paper P-923, 1956.
//! - E. F. Moore, The shortest path through a maze, Proceedings of the International
//!   Symposium on the Theory of Switching, 1959.
//! - B. V. Cherkassky and A. V. Goldberg, Negative-cycle detection algorithms,
//!   Mathematical Programming 85, 1999.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::Cost;
use campion_graph::{EdgeId, NodeId};

use crate::single_source::{Instance, NegativeCycle, Network, ShortestPaths};

/// Finds the shortest paths from the instance's source to every node, or a cycle of
/// negative total weight that the source reaches. Either result has passed the
/// instance's check before it is returned.
///
/// # Errors
///
/// [`Rounding`] if rounding on `f64` gave a result that fails its check, as
/// [the module documentation](self#rounding) explains. That cannot happen on `i64`.
pub fn shortest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<ShortestPathsOutcome<C>, Rounding> {
    let nodes = instance.network().node_count();
    let mut search = Search::new(instance);
    for pass in 1..=nodes {
        match search.relax_every_edge() {
            Pass::Quiet => return search.into_optimal(),
            Pass::BelowLimit(node) => return search.infeasible_from(node),
            Pass::Lowered(node) if pass == nodes => return search.infeasible_from(node),
            Pass::Lowered(_) => {}
        }
    }
    unreachable!("pass n either lowers nothing or ends the solve with a negative cycle")
}

/// The result of [`potentials`]: feasible potentials, or a negative cycle.
pub(crate) enum PotentialsOutcome<C> {
    /// Each node's potential, at most zero: the least sum along a walk that ends at the
    /// node, starting anywhere from zero. Every usable arc from u to v then has
    /// p(v) ≤ p(u) + w in exact arithmetic, which on `f64` the caller must confirm.
    Feasible(Vec<C>),
    /// A cycle of negative total weight, which has passed the check of an instance whose
    /// source is its start.
    Infeasible { cycle: NegativeCycle },
}

/// Finds potentials for Johnson's reweighting, as Bellman-Ford from a virtual source with
/// an arc of weight zero to every node would: every node starts at zero, which is that
/// source's first pass, and the passes then run as in [`shortest_paths`]. The instance's
/// source is ignored.
///
/// Each pass relaxes every edge in id order, as [`shortest_paths`] does. A path from the
/// virtual source has at most n − 1 arcs of the graph after its first, so pass n lowers a
/// distance only if a negative cycle exists, and the argument of
/// [Negative cycles](self#negative-cycles) holds with a node that has no parent, at
/// distance zero, in place of the source. The stop below −L and the range argument hold as
/// there too: distances start at zero and only fall.
///
/// # Errors
///
/// [`Rounding`] if rounding on `f64` gave a cycle that fails its check. On `i64` a cycle
/// always passes.
pub(crate) fn potentials<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<PotentialsOutcome<C>, Rounding> {
    let nodes = instance.network().node_count();
    let mut search = Search::new(instance);
    search.distances.fill(C::ZERO);
    for pass in 1..=nodes {
        let node = match search.relax_every_edge() {
            Pass::Quiet => return Ok(PotentialsOutcome::Feasible(search.distances)),
            Pass::BelowLimit(node) => node,
            Pass::Lowered(node) if pass == nodes => node,
            Pass::Lowered(_) => continue,
        };
        let cycle = search.cycle_from(node).ok_or(Rounding)?;
        instance
            .with_source(cycle.start)
            .check_negative_cycle(&cycle)
            .map_err(|_| Rounding)?;
        return Ok(PotentialsOutcome::Infeasible { cycle });
    }
    // A graph with no node has no edge to relax.
    Ok(PotentialsOutcome::Feasible(search.distances))
}

/// Rounding on `f64` gave a result that fails the instance's check: shortest paths whose
/// parents do not trace back to the source, or a cycle whose own sum is not negative. It
/// cannot happen on `i64`, as [the module documentation](self#rounding) explains.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rounding;

impl Display for Rounding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "rounding gave a result that fails its check")
    }
}

impl Error for Rounding {}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum ShortestPathsOutcome<C> {
    /// The shortest paths, which on `f64` are the least sums in its arithmetic, as
    /// [`single_source`](crate::single_source#f64) says.
    Optimal(ShortestPaths<C>),
    /// The source reaches `cycle`, whose total weight is negative, so no shortest paths
    /// exist.
    Infeasible { cycle: NegativeCycle },
}

/// The state of a solve: each node's distance and parent so far.
struct Search<'i, 'a, C> {
    instance: &'i Instance<'a, C>,
    distances: Vec<C>,
    parents: Vec<Option<EdgeId>>,
    /// −L, below which a distance shows a negative cycle, exactly so on `i64`.
    lowest_distance: C,
}

/// What one pass over the edges did.
enum Pass {
    /// No distance fell.
    Quiet,
    /// This node's distance was the last to fall.
    Lowered(NodeId),
    /// This node's distance fell below −L, which ended the pass.
    BelowLimit(NodeId),
}

impl<'i, 'a, C: Cost + Copy> Search<'i, 'a, C> {
    fn new(instance: &'i Instance<'a, C>) -> Self {
        let nodes = instance.network().node_count() as usize;
        let mut distances = vec![C::INFINITY; nodes];
        distances[instance.source().index()] = C::ZERO;
        Self {
            instance,
            distances,
            parents: vec![None; nodes],
            lowest_distance: C::ZERO.minus(instance.distance_limit()),
        }
    }

    fn network(&self) -> Network<'a> {
        self.instance.network()
    }

    /// Relaxes every edge in id order, in each direction it can be used.
    fn relax_every_edge(&mut self) -> Pass {
        let mut pass = Pass::Quiet;
        for (position, &[first, second]) in self.network().edges().iter().enumerate() {
            let edge = EdgeId::new(position as u32);
            let weight = self.instance.weights()[position];
            if weight.is_infinite() {
                continue;
            }
            let backwards = (!self.network().is_directed()).then_some((second, first));
            for (tail, head) in [(first, second)].into_iter().chain(backwards) {
                let from = self.distances[tail.index()];
                if from.is_infinite() {
                    continue;
                }
                let candidate = from.plus(weight);
                if candidate < self.distances[head.index()] {
                    self.distances[head.index()] = candidate;
                    self.parents[head.index()] = Some(edge);
                    if candidate < self.lowest_distance {
                        return Pass::BelowLimit(head);
                    }
                    pass = Pass::Lowered(head);
                }
            }
        }
        pass
    }

    /// Returns the shortest paths once their check passes, which it always does on `i64`.
    fn into_optimal(self) -> Result<ShortestPathsOutcome<C>, Rounding> {
        self.instance
            .check_shortest_paths(&self.distances, &self.parents)
            .map_err(|_| Rounding)?;
        Ok(ShortestPathsOutcome::Optimal(ShortestPaths {
            distances: self.distances,
            parents: self.parents,
        }))
    }

    /// Returns the outcome with the cycle that the parents of `node` run into, which the
    /// [module documentation](self#negative-cycles) shows exists and is negative on
    /// `i64`, once its check passes.
    fn infeasible_from(&self, node: NodeId) -> Result<ShortestPathsOutcome<C>, Rounding> {
        let cycle = self.cycle_from(node).ok_or(Rounding)?;
        self.instance.check_negative_cycle(&cycle).map_err(|_| Rounding)?;
        Ok(ShortestPathsOutcome::Infeasible { cycle })
    }

    /// Returns the cycle that the parents of `node` run into, or `None` if they reach a
    /// node with no parent first, which on `f64` rounding can cause.
    fn cycle_from(&self, node: NodeId) -> Option<NegativeCycle> {
        let nodes = self.network().node_count();
        let mut start = node;
        for _ in 0..nodes {
            start = self.parent_tail(start)?;
        }
        // After n steps the walk is on the cycle, so it returns to `start`.
        let mut edges = Vec::new();
        let mut node = start;
        loop {
            edges.push(self.parents[node.index()]?);
            node = self.parent_tail(node)?;
            if node == start {
                break;
            }
        }
        // The walk followed the parents backwards.
        edges.reverse();
        Some(NegativeCycle { start, edges })
    }

    /// Returns the node from which `node`'s parent edge enters it, or `None` if it has no
    /// parent, which on `f64` rounding can cause.
    fn parent_tail(&self, node: NodeId) -> Option<NodeId> {
        let edge = self.parents[node.index()]?;
        Some(
            self.network()
                .tail_entering(edge, node)
                .expect("a parent edge was relaxed into its node"),
        )
    }
}
