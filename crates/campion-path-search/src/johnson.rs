//! All-pairs shortest paths by Johnson's algorithm, for sparse graphs whose weights may be
//! negative.
//!
//! [`shortest_paths`] solves an [`Instance`] of [`all_pairs`](crate::all_pairs), as
//! [`floyd_warshall`](crate::floyd_warshall) does, with the same result: row-major n × n
//! matrices of distances and parent edges, or a cycle of negative total weight as a
//! witness. The instance checks either without trusting the solve, and the solve runs that
//! check before it returns:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::all_pairs::{Instance, ShortestPathsOutcome};
//! use campion_path_search::johnson::shortest_paths;
//!
//! // Node 1 is cheaper from node 0 by way of node 2, through the negative arc back.
//! let graph = Digraph::from_edges(3, &[0, 0, 2], &[1, 2, 1])?;
//! let weights = [4_i64, 1, -2];
//! let instance = Instance::directed(&graph, &weights)?;
//! let ShortestPathsOutcome::Optimal(paths) = shortest_paths(&instance)? else {
//!     panic!("the graph has no cycle");
//! };
//! assert_eq!(paths.distances[..3], [0, -1, 1]);
//! assert_eq!(instance.check_shortest_paths(&paths.distances, &paths.parents), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [module documentation of `all_pairs`](crate::all_pairs) describes the instance, its
//! range rule, rounding on `f64` and the checks. Here, as for Floyd-Warshall, any negative
//! cycle is an outcome, and a graph with no node gives empty matrices.
//!
//! On `i64` the distances, and whether there is a negative cycle, are a function of the
//! input: permuting the edges leaves them unchanged. The parents and the cycle found depend
//! on the edge order, as [the algorithm](self#the-algorithm) gives it, so a repeated call
//! returns the same result. Among tied paths its parents can differ from those of
//! Floyd-Warshall. On `f64` rounding can make one edge order give shortest paths and
//! another a negative cycle or [`Rounding`](AllPairsError::Rounding).
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! 1. Bellman-Ford from a virtual source with an arc of weight zero to every node gives
//!    each node v a potential p(v), at most zero, or a negative cycle. Every node starts at
//!    zero rather than the graph gaining a node, and the passes then run as in
//!    [`bellman_ford`], so a cycle comes as that module finds one, and
//!    is checked with its start as the source.
//! 2. Each arc from u to v of weight w gets the reweighted weight w + p(u) − p(v), which is
//!    not negative in exact arithmetic. The weight of every path from s to t changes by
//!    p(s) − p(t), the same for all of them, so the shortest paths stay the same. If every
//!    potential is zero, as when no weight is negative, the weights stay as they are. An
//!    undirected edge of negative weight is a negative cycle, so an undirected graph never
//!    needs reweighting.
//! 3. Dijkstra's algorithm runs from each node on the reweighted weights, reusing one
//!    [`DijkstraWorkspace`], and its parents become the row of that node. Its parents follow
//!    the order of [`dijkstra`](crate::dijkstra) on the reweighted weights.
//! 4. The distances come from the original weights, added along the parents from the
//!    source in path order, rather than by subtracting the potentials again, and every row
//!    is checked, as [`all_pairs`](crate::all_pairs#f64) describes.
//!
//! That takes O(nm) time for Bellman-Ford and O(n(n + m) log m) for the searches, for n
//! nodes and m edges, besides the two n² matrices. It suits sparse graphs, where
//! Floyd-Warshall's O(n³) is the larger.
//!
//! - D. B. Johnson, Efficient algorithms for shortest paths in sparse networks, Journal of
//!   the ACM 24, 1977.
//!
//! # Range
//!
//! Steps 1 and 4 and the check use the original weights, and the rule of
//! [`single_source`](crate::single_source#range) covers them: the potentials stay between
//! −L and zero, because Bellman-Ford stops below −L, and a sum along parents has at most
//! n − 1 weights. A reweighted weight is then at most W + L ≤ kW, also once rounded on
//! `f64`, because p(u) is at most zero, and its −p(v) at most L. The second rule of
//! [`all_pairs`](crate::all_pairs#range), that k²W is finite, makes these weights pass the
//! first rule with kW in place of W, which covers step 3.
//!
//! # Rounding
//!
//! On `i64` each step is exact, so the reweighted weights are not negative, Dijkstra's
//! parents trace shortest paths, and the check passes. On `f64` the parents can fail the
//! check, and the solve returns [`Rounding`](AllPairsError::Rounding) then, and also when a
//! cycle of step 1 fails its check. A reweighted weight is computed as (p(u) + w) − p(v),
//! which is at least zero exactly when p(u) + w, rounded, is at least p(v). The quiet last
//! pass of step 1 confirmed that for every arc, so no reweighted weight is negative; the
//! solve still checks, and returns `Rounding` rather than run Dijkstra on one.

use campion_core::Cost;
use campion_graph::NodeId;

use crate::all_pairs::{AllPairsError, Instance, ShortestPaths, ShortestPathsOutcome, matrices};
use crate::bellman_ford::{self, PotentialsOutcome};
use crate::dijkstra::DijkstraWorkspace;
use crate::single_source;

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
    let (distances, mut parents) = matrices::<C>(instance.node_count())?;
    if instance.node_count() == 0 {
        return Ok(ShortestPathsOutcome::Optimal(ShortestPaths { distances, parents }));
    }
    let rows = instance.rows();
    let potentials = match bellman_ford::potentials(&rows).map_err(|_| AllPairsError::Rounding)? {
        PotentialsOutcome::Feasible(potentials) => potentials,
        PotentialsOutcome::Infeasible { cycle } => return Ok(ShortestPathsOutcome::Infeasible { cycle }),
    };
    let reweighted_weights;
    let reweighted = if potentials.iter().all(|&potential| potential == C::ZERO) {
        rows
    } else {
        reweighted_weights = reweight(&rows, &potentials).ok_or(AllPairsError::Rounding)?;
        single_source::Instance::for_every_source(rows.network(), &reweighted_weights)
            .expect("reweighted weights pass the range rule when k²W is finite, as the module shows")
    };

    let width = instance.node_count() as usize;
    let mut workspace = DijkstraWorkspace::new();
    for (source, row_parents) in parents.chunks_exact_mut(width).enumerate() {
        let source = NodeId::new(source as u32);
        workspace
            .solve(&reweighted.with_source(source))
            .expect("no reweighted weight is negative");
        row_parents.copy_from_slice(workspace.parents());
    }
    instance.finish(distances, parents).map(ShortestPathsOutcome::Optimal)
}

/// Returns each edge's reweighted weight (p(u) + w) − p(v), from its first end u to its
/// second end v, keeping an infinite weight, or `None` if one rounds below zero, which
/// only `f64` can give. An undirected edge would need a weight per direction, so an
/// undirected graph gives `None` too. Its potentials are all zero unless it has a negative
/// edge, which is a negative cycle, so that cannot happen on `i64`.
fn reweight<C: Cost + Copy>(instance: &single_source::Instance<'_, C>, potentials: &[C]) -> Option<Vec<C>> {
    let network = instance.network();
    if !network.is_directed() {
        return None;
    }
    let reduce = |(&[first, second], &weight): (&[NodeId; 2], &C)| {
        if weight.is_infinite() {
            return Some(weight);
        }
        let reduced = potentials[first.index()].plus(weight).minus(potentials[second.index()]);
        (reduced >= C::ZERO).then_some(reduced)
    };
    network.edges().iter().zip(instance.weights()).map(reduce).collect()
}
