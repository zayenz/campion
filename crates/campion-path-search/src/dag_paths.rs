//! Shortest and longest paths from one source in a graph with no cycle, in linear time.
//!
//! [`shortest_paths`] and [`longest_paths`] solve an [`Instance`] of
//! [`single_source`](crate::single_source), whose weights may be negative. A graph whose
//! edges of finite weight close a cycle has no topological order, and either solve refuses
//! it with that [`Cycle`] as the error. The instance checks every result without trusting
//! the solve:
//!
//! ```
//! use campion_graph::{Digraph, NodeId};
//! use campion_path_search::dag_paths::{longest_paths, shortest_paths};
//! use campion_path_search::single_source::Instance;
//!
//! // Node 0 reaches node 2 directly, or through node 1. Node 3 reaches nothing.
//! let graph = Digraph::from_edges(4, &[1, 0, 0], &[2, 1, 2])?;
//! let weights = [-4_i64, 3, 1];
//! let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
//!
//! let shortest = shortest_paths(&instance)?;
//! assert_eq!(shortest.distances, [0, 3, -1, i64::MAX]);
//! assert_eq!(instance.check_shortest_paths(&shortest.distances, &shortest.parents), Ok(()));
//!
//! let longest = longest_paths(&instance)?;
//! assert_eq!(longest.lengths, [Some(0), Some(3), Some(1), None]);
//! assert_eq!(instance.check_longest_paths(&longest.lengths, &longest.parents), Ok(()));
//!
//! // An arc back from node 2 to node 0 closes a cycle.
//! let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//! let instance = Instance::directed(&graph, &[1_i64, 1, 1], NodeId::new(0))?;
//! let cycle = shortest_paths(&instance).unwrap_err();
//! assert_eq!(cycle.edges.len(), 3);
//! assert_eq!(instance.check_cycle(&cycle), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! The [module documentation of `single_source`](crate::single_source) describes the
//! instance, its range rule, rounding on `f64`, longest paths and the checks. Here:
//!
//! - Any cycle of edges of finite weight is refused, whether or not the source reaches
//!   it. An edge of infinite weight is absent, so it closes no cycle.
//! - A self-loop of finite weight is a cycle of one edge. Elsewhere in
//!   [`campion_graph`] a self-loop is inert, but here it would make a path as short or as
//!   long as one likes, depending on its sign.
//! - An undirected edge of finite weight is a cycle of two edges, there and back, so an
//!   [`Instance::undirected`] is acyclic only when every weight is infinite.
//! - The range rule of the instance covers longest paths too, because a longest path in a
//!   graph with no cycle is simple: its sum has at most n − 1 weights, as a shortest path's
//!   does. Its magnitude is below nW in exact arithmetic and below 2nW ≤ L once rounded on
//!   `f64`, as [`single_source`](crate::single_source) shows.
//!
//! On `i64` the distances and lengths are functions of the input: permuting the edges
//! leaves them unchanged. The parents can change with the edge order among parallel edges,
//! and the cycle among parallel edges and between self-loops. A repeated call returns the
//! same result.
//!
//! These solves run to completion, so they take no limits.
//!
//! # The algorithm
//!
//! [`campion_graph::scc`] gives a topological order of the edges of finite weight, or a
//! cycle among them, in O(n + m) time. The solve then takes the nodes in that order and
//! relaxes the arcs out of each node at a finite distance. Every arc into a node comes
//! from a node before it, so its distance is final when the solve reaches it. That takes
//! O(n + m) time in all, for n nodes and m edges. Each node keeps the first arc in that
//! order that gives its least distance as its parent.
//!
//! [`longest_paths`] runs [`shortest_paths`] on the negated weights, which costs a copy of
//! the weights, and negates the distances back. The [module documentation of
//! `single_source`](crate::single_source#longest-paths) says why negation is exact and
//! stays in range.
//!
//! # Rounding
//!
//! On `f64` a returned result always passes its check, so the solve does not run it
//! first. A node's distance is the least of its parent candidates, each the distance of an
//! earlier node plus a weight, rounded once. Rounding is monotone, so that is the least sum
//! along a path in path order in the arithmetic of `f64`, which is what the check of
//! shortest paths asks for. Its feasible potentials and tight parents hold exactly by
//! construction, every distance is a sum of at most n weights and so at most L in
//! magnitude by the [range rule](crate::single_source#range), and parents always point to
//! an earlier node in the order, so they form no cycle. Negation is exact and rounding to
//! nearest symmetric, so the same holds of longest paths. On `i64` every sum is exact.
//!
//! - T. H. Cormen, C. E. Leiserson, R. L. Rivest and C. Stein, Introduction to Algorithms,
//!   section 24.2, Single-source shortest paths in directed acyclic graphs.

use campion_core::Cost;
use campion_graph::scc::SccWorkspace;
use campion_graph::{EdgeId, Mask, NodeId, View};

use crate::single_source::{Cycle, Instance, LongestPaths, Network, ShortestPaths};

/// Finds the shortest paths from the instance's source to every node.
///
/// # Errors
///
/// A [`Cycle`] of edges of finite weight, if the graph has one, which
/// [`Instance::check_cycle`] confirms.
pub fn shortest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<ShortestPaths<C>, Cycle> {
    let order = topological_order(instance)?;
    Ok(relax_in_order(instance, &order))
}

/// Finds the longest paths from the instance's source to every node, with `None` for a
/// node it cannot reach.
///
/// # Errors
///
/// A [`Cycle`] of edges of finite weight, if the graph has one, which
/// [`Instance::check_cycle`] confirms.
pub fn longest_paths<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<LongestPaths<C>, Cycle> {
    let negated_weights = instance.negated_weights();
    let ShortestPaths { distances, parents } = shortest_paths(&instance.reweighted(&negated_weights))?;
    let lengths = distances
        .into_iter()
        .map(|distance| (!distance.is_infinite()).then(|| C::ZERO.minus(distance)))
        .collect();
    Ok(LongestPaths { lengths, parents })
}

/// Returns the nodes in an order that runs every edge of finite weight forward, or a cycle
/// of such edges, the lowest self-loop first.
fn topological_order<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<Vec<NodeId>, Cycle> {
    let weights = instance.weights();
    let network = instance.network();
    let finite_edges = || {
        network
            .edges()
            .iter()
            .enumerate()
            .filter(|&(position, _)| !weights[position].is_infinite())
            .map(|(position, &ends)| (EdgeId::new(position as u32), ends))
    };
    let graph = match network {
        Network::Directed(graph) => graph,
        Network::Undirected(graph) => {
            return match finite_edges().next() {
                Some((edge, [first, second])) if first == second => Err(Cycle {
                    start: first,
                    edges: vec![edge],
                }),
                Some((edge, [first, _])) => Err(Cycle {
                    start: first,
                    edges: vec![edge, edge],
                }),
                None => Ok((0..graph.node_count()).map(NodeId::new).collect()),
            };
        }
    };
    if let Some((edge, [node, _])) = finite_edges().find(|&(_, [first, second])| first == second) {
        return Err(Cycle {
            start: node,
            edges: vec![edge],
        });
    }
    let mut shown_edges = Mask::showing_all(graph.edge_count());
    for (position, weight) in weights.iter().enumerate() {
        if weight.is_infinite() {
            shown_edges.hide(position);
        }
    }
    let view = View {
        nodes: None,
        edges: Some(&shown_edges),
    };
    let mut workspace = SccWorkspace::new();
    workspace
        .solve_in(graph, view)
        .expect("the mask has one flag per edge of the graph");
    match workspace.topological_order() {
        Ok(order) => Ok(order.to_vec()),
        Err(arcs) => {
            let edges: Vec<EdgeId> = arcs.iter().map(|arc| arc.edge()).collect();
            let [start, _] = graph.edges()[edges[0].index()];
            Err(Cycle { start, edges })
        }
    }
}

/// Relaxes the arcs out of each node at a finite distance, taking the nodes in `order`,
/// which runs every arc of finite weight forward.
fn relax_in_order<C: Cost + Copy>(instance: &Instance<'_, C>, order: &[NodeId]) -> ShortestPaths<C> {
    let network = instance.network();
    let weights = instance.weights();
    let nodes = network.node_count() as usize;
    let mut distances = vec![C::INFINITY; nodes];
    let mut parents = vec![None; nodes];
    distances[instance.source().index()] = C::ZERO;
    for &node in order {
        let from = distances[node.index()];
        if from.is_infinite() {
            continue;
        }
        for &arc in network.search_arcs(node) {
            let weight = weights[arc.edge().index()];
            if weight.is_infinite() {
                continue;
            }
            let head = network.head(arc);
            let candidate = from.plus(weight);
            if candidate < distances[head.index()] {
                distances[head.index()] = candidate;
                parents[head.index()] = Some(arc.edge());
            }
        }
    }
    ShortestPaths { distances, parents }
}
