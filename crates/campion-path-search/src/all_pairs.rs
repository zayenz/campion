//! The all-pairs shortest path problem that [`floyd_warshall`](crate::floyd_warshall) and
//! [`johnson`](crate::johnson) solve: its instance, its result, its range rule and the
//! checks that confirm a result without trusting the algorithm.
//!
//! [`Instance::directed`] and [`Instance::undirected`] take a graph and a weight per
//! [`EdgeId`], with the meaning of [`single_source`]: an infinite
//! weight makes its edge absent, weights may be negative, and an undirected edge of
//! negative weight is a negative cycle, there and back. A result is a row-major n × n
//! matrix: the entry at `source * n + target` belongs to the path from `source` to
//! `target`.
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::all_pairs::{Instance, ShortestPathsOutcome};
//! use campion_path_search::{floyd_warshall, johnson};
//!
//! // Node 1 is cheaper from node 0 by way of node 2, through the negative arc back.
//! let graph = Digraph::from_edges(3, &[0, 0, 2], &[1, 2, 1])?;
//! let weights = [4, 1, -2];
//! let instance = Instance::directed(&graph, &weights)?;
//!
//! let ShortestPathsOutcome::Optimal(paths) = floyd_warshall::shortest_paths(&instance)? else {
//!     panic!("the graph has no cycle");
//! };
//! let inf = i64::MAX;
//! assert_eq!(paths.distances, [0, -1, 1, inf, 0, inf, inf, -2, 0]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! assert_eq!(instance.path(&paths, NodeId::new(0), NodeId::new(1)).unwrap().len(), 2);
//! assert_eq!(johnson::shortest_paths(&instance)?, ShortestPathsOutcome::Optimal(paths));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Row s of a result is the [`single_source`] result from source s:
//! a distance per node, infinite for a node that s cannot reach, and a parent edge per node,
//! the edge by which a shortest path from s enters it. Following parents back from a target
//! traces a shortest path, which [`Instance::path`] returns.
//!
//! A cycle of negative total weight anywhere in the graph leaves the pair of any of its
//! nodes with itself without a shortest path, so either algorithm returns a
//! [`NegativeCycle`] instead, whose start is a node of it.
//!
//! # Range
//!
//! The rule of [`single_source`](crate::single_source#range) holds, with W, k and L as
//! defined there, and one more: k²W must stay finite too, on `i64` below `i64::MAX` and on
//! `f64` at most `f64::MAX`. With three nodes, k is 16, so the largest `i64` magnitude
//! accepted is 2⁵⁵ − 1. [`Instance::directed`] and [`Instance::undirected`] refuse weights
//! out of this range as [`PathError::Overflow`].
//!
//! The first rule covers every sum of Floyd-Warshall, of a check and of the steps of
//! Johnson that use the original weights, as each module shows. The second covers Johnson's
//! reweighted weights: with potentials between −L and zero, a reweighted weight is at most
//! W + L ≤ kW, once rounded on `f64` too, so the reweighted weights pass the first rule
//! with W replaced by kW. Both algorithms accept the same instances, so they can be
//! compared on any of them.
//!
//! The sum of the distances over all pairs, which [`distance_sum`] gives for the matrix,
//! can reach about n³W / 6 in magnitude, which neither rule bounds. So it is checked after
//! a solve rather than refused on entry.
//!
//! An n × n matrix may not fit in memory. A solve checks on entry that n² entries of either
//! matrix can be allocated, and returns [`AllPairsError::TooLarge`] if not.
//!
//! # `f64`
//!
//! On `i64` every sum is exact, so every result and check holds as stated. On `f64` each
//! row is a single-source result and holds what [`single_source`](crate::single_source#f64)
//! says of one: each distance is the sum along its parents from the source in path order,
//! the least such sum in the arithmetic of `f64`, and rounding can hide a negative cycle.
//! Neither algorithm adds in path order by itself, so each recomputes the distances along
//! the parents it found, from the source in path order, and checks every row before it
//! returns. If rounding broke the result it returns [`AllPairsError::Rounding`] instead,
//! which `i64` never gives. With integer weights and k²W at most 2⁵³, every sum is exact
//! and everything said for `i64` holds, except for the sum of the distances, which is exact
//! when the sum of their magnitudes is at most 2⁵³.
//!
//! # Checking
//!
//! [`Instance::check_shortest_paths`] requires n² distances and n² parents, and then runs
//! [the check of `single_source`](crate::single_source#checking) on each row with that
//! row's node as the source. That check confirms a row from the input alone, so the matrix
//! check is as strong as it is: on `i64` a proof that every distance is the shortest and
//! that no negative cycle exists, since every node is a source, and on `f64` a proof in the
//! arithmetic of `f64` only.
//!
//! [`Instance::check_negative_cycle`] runs the check of
//! [`single_source`](crate::single_source#checking) with the cycle's start as the source,
//! which always reaches it, so steps 1 to 4 decide.
//!
//! The [`SolutionChecker`] implementation runs the matrix check and recomputes the cost:
//! [`distance_sum`] over the whole matrix, with the pairs of a node with itself at zero.
//! A pair whose target its source cannot reach has an infinite distance, which the sum
//! leaves out, as a single-source sum leaves out a node the source cannot reach.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Cost, Direction, SolutionChecker};
use campion_graph::{Digraph, EdgeId, Graph, NodeId};

use crate::single_source::{
    self, CycleViolation, NegativeCycle, Network, PathError, Violation, distance_limit, distance_sum,
};

/// A graph with validated weights, which is what a solve takes and what a claimed result is
/// checked against. It borrows both, as a single-source instance does.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    /// The instance of every row, whose source a row sets.
    rows: single_source::Instance<'a, C>,
}

impl<'a, C: Cost + Copy> Instance<'a, C> {
    /// Prepares a solve on `graph`, whose edges run from source to target. It checks, in
    /// this order, that there is one weight per edge, that every weight is valid, that the
    /// cost is scalar, and that the weights are in the range [the module](self#range)
    /// gives. It allocates nothing.
    pub fn directed(graph: &'a Digraph, weights: &'a [C]) -> Result<Self, PathError> {
        Self::new(Network::Directed(graph), weights)
    }

    /// Prepares a solve on `graph`, whose edges run both ways, with the checks of
    /// [`directed`](Self::directed).
    pub fn undirected(graph: &'a Graph, weights: &'a [C]) -> Result<Self, PathError> {
        Self::new(Network::Undirected(graph), weights)
    }

    fn new(network: Network<'a>, weights: &'a [C]) -> Result<Self, PathError> {
        let rows = single_source::Instance::for_every_source(network, weights)?;
        // The rule for single sources holds, so kW = 2L is finite. A limit for kW in
        // place of W exists when k²W is finite too.
        let limit = rows.distance_limit();
        distance_limit(limit.plus(limit), network.node_count()).ok_or(PathError::Overflow)?;
        Ok(Self { rows })
    }

    /// Returns the number of nodes, n.
    pub fn node_count(&self) -> u32 {
        self.rows.network().node_count()
    }

    /// Returns the instance of the row of `source`, which must be a node.
    pub(crate) fn row(&self, source: NodeId) -> single_source::Instance<'a, C> {
        self.rows.with_source(source)
    }

    /// Returns the instance of every row, whose source is meaningless.
    pub(crate) fn rows(&self) -> single_source::Instance<'a, C> {
        self.rows
    }

    /// Checks that `distances` are the shortest distances between every pair of nodes and
    /// that `parents` trace shortest paths, both row-major n × n matrices. The
    /// [module documentation](self#checking) gives the conditions. On `i64` this is a proof,
    /// which includes that the graph has no negative cycle. On `f64` it holds in the
    /// arithmetic of `f64` only, as [its section](self#f64) says.
    pub fn check_shortest_paths(&self, distances: &[C], parents: &[Option<EdgeId>]) -> Result<(), MatrixViolation> {
        let nodes = self.node_count();
        let entries = u64::from(nodes) * u64::from(nodes);
        if distances.len() as u64 != entries {
            return Err(MatrixViolation::DistanceCount {
                nodes,
                distances: distances.len(),
            });
        }
        if parents.len() as u64 != entries {
            return Err(MatrixViolation::ParentCount {
                nodes,
                parents: parents.len(),
            });
        }
        let width = nodes as usize;
        for source in (0..nodes).map(NodeId::new) {
            let row = source.index() * width..(source.index() + 1) * width;
            self.row(source)
                .check_shortest_paths(&distances[row.clone()], &parents[row])
                .map_err(|violation| MatrixViolation::Row { source, violation })?;
        }
        Ok(())
    }

    /// Checks that `cycle` is a cycle of negative total weight, which on `i64` proves that
    /// some pair has no shortest path, as [the module documentation](self#checking) says.
    /// On `f64` it proves the total negative in the arithmetic of `f64` only.
    pub fn check_negative_cycle(&self, cycle: &NegativeCycle) -> Result<(), CycleViolation> {
        if cycle.start.index() >= self.node_count() as usize {
            return Err(CycleViolation::UnknownStart { start: cycle.start });
        }
        self.row(cycle.start).check_negative_cycle(cycle)
    }

    /// Returns the edges of the path from `source` to `target` that the parents of `paths`
    /// trace, in path order, or `None` if `source` cannot reach `target`. The path from a
    /// node to itself has no edge. It also returns `None` if the parents do not lead back to
    /// `source` within n edges, which a result that has passed
    /// [`check_shortest_paths`](Self::check_shortest_paths) rules out. For such a result,
    /// the weights along the path, added from zero in path order, give the distance.
    ///
    /// # Panics
    ///
    /// If `source` or `target` is not a node, or `paths` does not have n² parents.
    pub fn path(&self, paths: &ShortestPaths<C>, source: NodeId, target: NodeId) -> Option<Vec<EdgeId>> {
        let width = self.node_count() as usize;
        assert!(source.index() < width && target.index() < width, "both ends are nodes");
        let parents = &paths.parents[source.index() * width..(source.index() + 1) * width];
        let network = self.rows.network();
        let mut edges = Vec::new();
        let mut node = target;
        while node != source {
            if edges.len() == width {
                return None;
            }
            let edge = parents[node.index()]?;
            edges.push(edge);
            node = network.tail_entering(edge, node)?;
        }
        edges.reverse();
        Some(edges)
    }

    /// Turns `parents` into a result: it sets every distance to the sum along its parents
    /// from the source in path order, and checks every row, as
    /// [the module documentation](self#f64) explains. `distances` is a buffer of n²
    /// entries, whatever they hold. On `i64` the check always passes for parents that trace
    /// shortest paths.
    pub(crate) fn finish(
        &self,
        mut distances: Vec<C>,
        parents: Vec<Option<EdgeId>>,
    ) -> Result<ShortestPaths<C>, AllPairsError> {
        let width = self.node_count() as usize;
        let mut sums = PathSums::new(width);
        for source in (0..self.node_count()).map(NodeId::new) {
            let row = source.index() * width..(source.index() + 1) * width;
            let row_instance = self.row(source);
            sums.sum_along(&row_instance, &parents[row.clone()], &mut distances[row.clone()])
                .ok_or(AllPairsError::Rounding)?;
            row_instance
                .check_shortest_paths(&distances[row.clone()], &parents[row])
                .map_err(|_| AllPairsError::Rounding)?;
        }
        Ok(ShortestPaths { distances, parents })
    }
}

/// Confirms that a result holds the shortest paths of the instance, as
/// [`Instance::check_shortest_paths`] does, and returns the [`distance_sum`] of the whole
/// matrix, which leaves out the pairs whose target the source cannot reach.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = ShortestPaths<C>;
    type Violation = MatrixViolation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, paths: &ShortestPaths<C>) -> Result<C, MatrixViolation> {
        self.check_shortest_paths(&paths.distances, &paths.parents)?;
        distance_sum(&paths.distances).ok_or(MatrixViolation::SumOverflow)
    }
}

/// The buffers that recompute the distances of a row along its parents.
struct PathSums {
    marks: Vec<Mark>,
    walk: Vec<NodeId>,
}

/// What [`PathSums::sum_along`] knows about a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Mark {
    Unseen,
    /// The current walk has passed the node.
    OnWalk,
    /// The node's distance is set.
    Summed,
}

impl PathSums {
    fn new(nodes: usize) -> Self {
        Self {
            marks: Vec::with_capacity(nodes),
            walk: Vec::with_capacity(nodes),
        }
    }

    /// Sets each node's distance to the sum of the weights along its parents from the
    /// source, added from zero in path order, and infinity for a node with no parent. Each
    /// sum has at most n − 1 weights, so the range rule keeps it finite. Returns `None` if
    /// the parents of a node do not lead back to the source, which on `f64` rounding can
    /// cause.
    fn sum_along<C: Cost + Copy>(
        &mut self,
        instance: &single_source::Instance<'_, C>,
        parents: &[Option<EdgeId>],
        distances: &mut [C],
    ) -> Option<()> {
        let network = instance.network();
        let weights = instance.weights();
        let source = instance.source();
        self.marks.clear();
        self.marks.resize(parents.len(), Mark::Unseen);
        distances.fill(C::INFINITY);
        distances[source.index()] = C::ZERO;
        self.marks[source.index()] = Mark::Summed;
        for position in 0..parents.len() {
            if self.marks[position] != Mark::Unseen {
                continue;
            }
            if parents[position].is_none() {
                self.marks[position] = Mark::Summed;
                continue;
            }
            // Walk back to a node whose distance is set, then add along the way forward.
            self.walk.clear();
            let mut node = NodeId::new(position as u32);
            while self.marks[node.index()] == Mark::Unseen {
                self.marks[node.index()] = Mark::OnWalk;
                self.walk.push(node);
                node = network.tail_entering(parents[node.index()]?, node)?;
            }
            if self.marks[node.index()] == Mark::OnWalk || distances[node.index()].is_infinite() {
                return None;
            }
            for &node in self.walk.iter().rev() {
                let edge = parents[node.index()].expect("every node on the walk has a parent");
                let tail = network.tail_entering(edge, node).expect("the walk confirmed the edge");
                distances[node.index()] = distances[tail.index()].plus(weights[edge.index()]);
                self.marks[node.index()] = Mark::Summed;
            }
        }
        Some(())
    }
}

/// Returns n² buffers of distances and parents, filled with infinity and `None`, or
/// [`AllPairsError::TooLarge`] if either cannot be allocated.
pub(crate) fn matrices<C: Cost + Copy>(nodes: u32) -> Result<(Vec<C>, Vec<Option<EdgeId>>), AllPairsError> {
    let too_large = AllPairsError::TooLarge { nodes };
    let entries = (nodes as usize).checked_mul(nodes as usize).ok_or(too_large)?;
    let distances = filled(entries, C::INFINITY).ok_or(too_large)?;
    let parents = filled(entries, None).ok_or(too_large)?;
    Ok((distances, parents))
}

/// Returns `entries` copies of `value`, or `None` if they need more than `isize::MAX` bytes
/// or the allocation fails.
fn filled<T: Clone>(entries: usize, value: T) -> Option<Vec<T>> {
    let mut matrix = Vec::new();
    matrix.try_reserve_exact(entries).ok()?;
    matrix.resize(entries, value);
    Some(matrix)
}

/// The shortest paths between every pair of nodes, as row-major n × n matrices. On `f64`
/// each distance is the least sum along a path in the arithmetic of `f64`, as the
/// [module documentation](self#f64) says.
#[derive(Debug, Clone, PartialEq)]
pub struct ShortestPaths<C> {
    /// The distance from `source` to `target` at `source * n + target`, or infinity if the
    /// source cannot reach the target. A node is at distance zero from itself.
    pub distances: Vec<C>,
    /// At `source * n + target`, the edge by which a shortest path from `source` enters
    /// `target`. A node has none in its own row, and neither has a target the source cannot
    /// reach. [`Instance::path`] follows them.
    pub parents: Vec<Option<EdgeId>>,
}

/// The result of an all-pairs solve.
#[derive(Debug, Clone, PartialEq)]
pub enum ShortestPathsOutcome<C> {
    /// The shortest paths, which on `f64` are the least sums in its arithmetic.
    Optimal(ShortestPaths<C>),
    /// The graph has `cycle`, whose total weight is negative, so its nodes have no shortest
    /// path to themselves.
    Infeasible { cycle: NegativeCycle },
}

/// The reason an all-pairs solve gave no outcome.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AllPairsError {
    /// An n × n matrix of distances or parents cannot be allocated.
    TooLarge { nodes: u32 },
    /// Rounding on `f64` gave a result that fails its check, as
    /// [the module documentation](self#f64) explains. It cannot happen on `i64`.
    Rounding,
}

impl Display for AllPairsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLarge { nodes } => {
                write!(
                    formatter,
                    "a matrix of {nodes} by {nodes} entries does not fit in memory"
                )
            }
            Self::Rounding => write!(formatter, "rounding gave a result that fails its check"),
        }
    }
}

impl Error for AllPairsError {}

/// The reason a claimed all-pairs result does not hold for an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixViolation {
    /// A result needs n² distances.
    DistanceCount { nodes: u32, distances: usize },
    /// A result needs n² parent entries.
    ParentCount { nodes: u32, parents: usize },
    /// The row of this source fails the single-source check.
    Row { source: NodeId, violation: Violation },
    /// The sum of the distances overflows the cost type.
    SumOverflow,
}

impl Display for MatrixViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::DistanceCount { nodes, distances } => {
                write!(formatter, "the graph has {nodes} nodes but {distances} distances")
            }
            Self::ParentCount { nodes, parents } => {
                write!(formatter, "the graph has {nodes} nodes but {parents} parents")
            }
            Self::Row { source, violation } => write!(formatter, "from node {}, {violation}", source.index()),
            Self::SumOverflow => write!(formatter, "the sum of the distances overflows the cost type"),
        }
    }
}

impl Error for MatrixViolation {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matrices_that_cannot_be_allocated_are_too_large() {
        // A graph of this many nodes would itself need gigabytes, so the check is
        // tested directly.
        assert_eq!(
            matrices::<i64>(u32::MAX).unwrap_err(),
            AllPairsError::TooLarge { nodes: u32::MAX }
        );
        let (distances, parents) = matrices::<i64>(3).unwrap();
        assert_eq!(distances, [i64::MAX; 9]);
        assert_eq!(parents, [None; 9]);
    }
}
