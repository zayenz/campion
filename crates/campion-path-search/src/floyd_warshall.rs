//! All-pairs shortest paths by the Floyd-Warshall algorithm, for dense graphs whose
//! weights may be negative.
//!
//! [`shortest_paths`] solves an [`Instance`] of [`all_pairs`](crate::all_pairs). It returns
//! the shortest paths between every pair of nodes as row-major n × n matrices of distances
//! and parent edges, or a cycle of negative total weight as a witness. The instance checks
//! either without trusting the solve, and the solve runs that check before it returns:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::all_pairs::{Instance, ShortestPathsOutcome};
//! use campion_path_search::floyd_warshall::shortest_paths;
//!
//! // An arc back from node 1 to node 2 closes a cycle of weight -1.
//! let graph = Digraph::from_edges(3, &[0, 0, 2, 1], &[1, 2, 1, 2])?;
//! let weights = [4_i64, 1, -2, 1];
//! let instance = Instance::directed(&graph, &weights)?;
//! let ShortestPathsOutcome::Infeasible { cycle } = shortest_paths(&instance)? else {
//!     panic!("the cycle through nodes 1 and 2 is negative");
//! };
//! assert_eq!(instance.check_negative_cycle(&cycle), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [module documentation of `all_pairs`](crate::all_pairs) describes the instance, its
//! range rule, rounding on `f64` and the checks. Here:
//!
//! - Any negative cycle is an outcome, whichever nodes it passes. A self-loop of negative
//!   weight is a cycle of one edge, and an undirected edge of negative weight a cycle of
//!   two, there and back.
//! - Parallel edges are kept, and the first of the lightest serves.
//! - A graph with no node gives empty matrices.
//!
//! On `i64` the distances, and whether there is a negative cycle, are a function of the
//! input: permuting the edges leaves them unchanged. The parents and the cycle found depend
//! on the edge order, as [the algorithm](self#the-algorithm) gives it, so a repeated call
//! returns the same result. On `f64` rounding can make one edge order give shortest paths
//! and another a negative cycle or [`Rounding`](AllPairsError::Rounding).
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! The matrices start with zero from each node to itself, and the lightest edge between
//! each pair, the first in id order among equals, as the distance and parent. A self-loop
//! lighter than zero sets the diagonal. Phase k then lets paths pass through node k: for
//! each pair (i, j) whose distance d(i, k) + d(k, j) is lower, it takes that distance and
//! the parent of (k, j). Rows are taken in order, and so are the entries of each row. That
//! takes O(n³ + m) time for n nodes and m edges, and two n² matrices.
//!
//! A parent of (i, j) is the last edge of a path from i to j, so the parents of row i trace
//! paths from i, which is what lets [`Instance::path`](crate::all_pairs::Instance::path)
//! rebuild them, and what lets each row be checked by the single-source check.
//!
//! - R. W. Floyd, Algorithm 97: Shortest path, Communications of the ACM 5, 1962.
//! - S. Warshall, A theorem on Boolean matrices, Journal of the ACM 9, 1962.
//!
//! # Negative cycles
//!
//! After phase k, d(i, j) is at most the sum along any path from i to j whose inner nodes
//! are at most k, and on `i64` it is the sum along some walk. If no diagonal entry is
//! negative, no such walk holds a negative cycle, so every distance is the sum along a
//! simple path. A negative cycle whose nodes are all at most k, but for one at most,
//! gives that node a negative diagonal entry after phase k. So the solve checks the
//! diagonal after setting up the matrices and after each phase, and stops at the first
//! negative entry.
//!
//! Stopping there is what keeps the arithmetic in range. Without it, distances on a
//! negative cycle can fall exponentially from phase to phase, as Hougardy shows. The
//! solve also stops if a distance falls below −L, with L from the
//! [range rule](crate::all_pairs#range). On `i64` that implies a negative cycle that the
//! diagonal shows after the same phase, because a simple path's sum is above −L. On `f64`
//! it can happen without one, and the solve returns
//! [`Rounding`](AllPairsError::Rounding).
//!
//! At the start of each phase every finite distance lies between −L and L. It is not
//! below −L, because of that stop. It is not above L, because it is at most a sum of the
//! weights along some simple path, added in some order: an entry that was infinite becomes
//! finite only as the sum of two such sums, which join at node k into one simple path, and
//! afterwards it only falls. Such a sum has at most n − 1 weights, so it is at most
//! (n − 1)W in exact arithmetic. On `f64` each weight passes through at most n − 2
//! roundings, whatever the order, so the sum is at most nW(1 + u)ⁿ, below 2nW ≤ L, as in
//! the bound of [`single_source`](crate::single_source). During
//! phase k, the entries of row k and column k do not change, because d(k, k) is zero: the
//! phase adds two distances from before it, whose sum lies within 2L = kW of zero. That is
//! finite by the range rule.
//!
//! The parents can stop tracing the distances once a cycle is negative, as Hougardy also
//! shows, so they are no witness. With a negative entry at (c, c), the solve runs
//! [`bellman_ford`] from c instead. On `i64` the entry is the sum of
//! a closed walk from c, which holds a negative cycle that c reaches, so Bellman-Ford finds
//! one and its check passes. That takes O(nm) time, once.
//!
//! - S. Hougardy, The Floyd-Warshall algorithm on graphs with negative cycles, Information
//!   Processing Letters 110, 2010.
//!
//! # Rounding
//!
//! A distance of Floyd-Warshall is a sum of two distances, not a sum in path order. So
//! before it returns, the solve sets every distance to the sum along its parents from the
//! source, in path order, and runs the single-source check on every row, which takes
//! O(n(n + m)) time. On `i64` the sums are the same and the check passes. On `f64` a failed
//! check, or a negative diagonal that Bellman-Ford does not confirm, gives
//! [`Rounding`](AllPairsError::Rounding).

use campion_core::Cost;
use campion_graph::{EdgeId, NodeId};

use crate::all_pairs::{AllPairsError, Instance, ShortestPathsOutcome, matrices};
use crate::bellman_ford;

/// Finds the shortest paths between every pair of nodes, or a cycle of negative total
/// weight. Either result has passed the instance's check before it is returned.
///
/// # Errors
///
/// [`AllPairsError::TooLarge`] if the n × n matrices do not fit in memory, which it checks
/// before anything else. [`AllPairsError::Rounding`] if rounding on `f64` gave a result
/// that fails its check, as [the module documentation](self#rounding) explains. That cannot
/// happen on `i64`.
pub fn shortest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<ShortestPathsOutcome<C>, AllPairsError> {
    let (mut distances, mut parents) = matrices::<C>(instance.node_count())?;
    let mut search = Search {
        instance,
        width: instance.node_count() as usize,
        distances: &mut distances,
        parents: &mut parents,
    };
    search.start();
    if let Some(node) = search.negative_diagonal() {
        return search.witness(node);
    }
    let lowest_distance = C::ZERO.minus(instance.rows().distance_limit());
    let mut through_row = Vec::with_capacity(search.width);
    let mut through_parents = Vec::with_capacity(search.width);
    for k in 0..search.width {
        let is_below_limit = search.pass_through(k, lowest_distance, &mut through_row, &mut through_parents);
        if let Some(node) = search.negative_diagonal() {
            return search.witness(node);
        }
        if is_below_limit {
            return Err(AllPairsError::Rounding);
        }
    }
    instance.finish(distances, parents).map(ShortestPathsOutcome::Optimal)
}

/// The matrices of a solve.
struct Search<'s, 'a, C> {
    instance: &'s Instance<'a, C>,
    /// The number of nodes, which is the length of a row.
    width: usize,
    distances: &'s mut [C],
    parents: &'s mut [Option<EdgeId>],
}

impl<C: Cost + Copy> Search<'_, '_, C> {
    /// Sets zero from each node to itself, and the lightest edge between each pair, the
    /// first among equals, in each direction it can be used.
    fn start(&mut self) {
        let rows = self.instance.rows();
        let network = rows.network();
        for node in 0..self.width {
            self.distances[node * self.width + node] = C::ZERO;
        }
        for (position, (&[first, second], &weight)) in network.edges().iter().zip(rows.weights()).enumerate() {
            if weight.is_infinite() {
                continue;
            }
            let backwards = (!network.is_directed()).then_some((second, first));
            for (tail, head) in [(first, second)].into_iter().chain(backwards) {
                let entry = tail.index() * self.width + head.index();
                if weight < self.distances[entry] {
                    self.distances[entry] = weight;
                    self.parents[entry] = Some(EdgeId::new(position as u32));
                }
            }
        }
    }

    /// Runs phase `k`, which lets paths pass through node `k`, and returns whether a
    /// distance fell below `lowest_distance`. It copies row `k` into the two buffers
    /// first, which the phase leaves unchanged, as [the module](self#negative-cycles) says.
    fn pass_through(
        &mut self,
        k: usize,
        lowest_distance: C,
        through_row: &mut Vec<C>,
        through_parents: &mut Vec<Option<EdgeId>>,
    ) -> bool {
        let width = self.width;
        through_row.clear();
        through_row.extend_from_slice(&self.distances[k * width..(k + 1) * width]);
        through_parents.clear();
        through_parents.extend_from_slice(&self.parents[k * width..(k + 1) * width]);
        let mut is_below_limit = false;
        for i in (0..width).filter(|&i| i != k) {
            let to_k = self.distances[i * width + k];
            if to_k.is_infinite() {
                continue;
            }
            let row = &mut self.distances[i * width..(i + 1) * width];
            let row_parents = &mut self.parents[i * width..(i + 1) * width];
            for (j, &onward) in through_row.iter().enumerate() {
                if onward.is_infinite() {
                    continue;
                }
                let candidate = to_k.plus(onward);
                if candidate < row[j] {
                    row[j] = candidate;
                    row_parents[j] = through_parents[j];
                    is_below_limit |= candidate < lowest_distance;
                }
            }
        }
        is_below_limit
    }

    /// Returns the first node whose distance to itself is negative, if any.
    fn negative_diagonal(&self) -> Option<NodeId> {
        (0..self.width)
            .find(|&node| self.distances[node * self.width + node] < C::ZERO)
            .map(|node| NodeId::new(node as u32))
    }

    /// Returns the negative cycle that Bellman-Ford from `node` finds, as
    /// [the module documentation](self#negative-cycles) explains, or
    /// [`AllPairsError::Rounding`] if it finds none, which only `f64` can give.
    fn witness(&self, node: NodeId) -> Result<ShortestPathsOutcome<C>, AllPairsError> {
        match bellman_ford::shortest_paths(&self.instance.row(node)) {
            Ok(bellman_ford::ShortestPathsOutcome::Infeasible { cycle }) => {
                Ok(ShortestPathsOutcome::Infeasible { cycle })
            }
            Ok(bellman_ford::ShortestPathsOutcome::Optimal(_)) | Err(bellman_ford::Rounding) => {
                Err(AllPairsError::Rounding)
            }
        }
    }
}
