//! Maximum-weight closures and densest subgraphs, as building blocks over [`flow`].
//!
//! - [`maximum_weight_closure`] takes a [`Digraph`] of dependencies and a weight per node,
//!   and returns the heaviest set of nodes that holds every node its members depend on.
//! - [`densest_subgraph`] takes a [`Graph`] and returns the nodes whose induced subgraph
//!   has the most edges per node.
//!
//! Each returns the value of a minimum cut as its certificate. Everything here counts in
//! `i64`, so all of it is exact. These run to completion, so they take no limits. They
//! are free functions, because nothing calls them in a loop yet, and a call builds its
//! own [`FlowWorkspace`].
//!
//! # Maximum-weight closure
//!
//! A closure of a digraph is a set of nodes with no edge leaving it: an edge from `u` to
//! `v` says that `u` needs `v`. Its weight is the sum of its nodes' weights, and the empty
//! set is a closure of weight 0.
//!
//! This is Picard's reduction. A network adds a source and a sink to the digraph, with an
//! edge from the source to each node of positive weight, of that capacity, and one from
//! each node of negative weight to the sink, of the opposite capacity. Every edge of the
//! digraph has infinite capacity, so that no minimum cut crosses it, and the source side of
//! a minimum cut is then a closure. A closure C cuts the positive nodes outside C and the
//! negative nodes inside it, so its cut's value is P − w(C), with P the total of the
//! positive weights. The minimum cut is therefore the heaviest closure, and the result is
//! the one closest to the source, which is the smallest heaviest closure.
//!
//! Self-loops and parallel edges have no effect. Weights must keep to the range of
//! [`flow`](crate::flow#range): with T the total of their magnitudes, 4T must stay below
//! `i64::MAX`, so T is at most 2⁶¹ − 1. Otherwise the result is [`ClosureError::Overflow`].
//!
//! - J.-C. Picard, Maximal closure of a graph and applications to combinatorial problems,
//!   Management Science 22(11), 1976.
//!
//! # Densest subgraph
//!
//! The density of a nonempty set S of nodes is |E(S)| / |S|, where E(S) holds the edges
//! with both ends in S. Parallel edges count once each, and so does a self-loop. Densities
//! are exact fractions of integers.
//!
//! At a density p / q, a subgraph S is denser exactly when q|E(S)| − p|S| > 0. That is the
//! weight of a closure over items: each edge is an item of weight q that needs its two
//! ends, and each node an item of weight −p. One [`FlowWorkspace`] and one network serve
//! every density, with only the capacities at the terminals changed. This is the selection
//! form of Goldberg's parametric reduction, searched by Dinkelbach's method:
//!
//! 1. Start with every node.
//! 2. At the density of the current nodes, find a heaviest closure.
//! 3. If it weighs more than 0, it is a denser subgraph, so take its nodes and repeat.
//!
//! Each round raises the density, so the search stops, after at most as many rounds as
//! there are distinct densities. The last round's minimum cut equals the total weight of
//! the edges, q times the number of edges, so the heaviest closure there weighs 0 and no
//! subgraph is denser than p / q. That value is
//! [`cut_value`](DensestSubgraph::cut_value).
//!
//! A graph with no edges has density 0, and its result holds every node. A graph with no
//! nodes has no subgraph to return.
//!
//! - A. V. Goldberg, Finding a maximum density subgraph, technical report UCB/CSD-84-171,
//!   University of California, Berkeley, 1984.
//! - W. Dinkelbach, On nonlinear fractional programming, Management Science 13(7), 1967.
//!
//! # Limits on size
//!
//! The network of a densest subgraph search has n + m + 2 nodes and 2n + 4m edges for n
//! nodes and m edges, which must fit in a `u32`, and its capacities total up to 2nm.
//! [`densest_subgraph`] panics if nm is 2⁶⁰ or more, or the network has too many ids.
//! The network of a closure has n + 2 nodes and m + 2n edges for a digraph of n nodes
//! and m edges, and [`maximum_weight_closure`] panics if those do not fit.
//!
//! [`flow`]: crate::flow
//! [`FlowWorkspace`]: crate::flow::FlowWorkspace

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::flow::FlowWorkspace;
use crate::{Digraph, EdgeId, Graph, NodeId};

mod network;

use network::ClosureNetwork;

/// The bound on the product of the node and edge counts of a densest subgraph search, as
/// the [module documentation](self#limits-on-size) gives it.
const DENSEST_PRODUCT_LIMIT: u64 = 1 << 60;

/// A heaviest closure, with the minimum cut that it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaximumClosure {
    /// Per node, whether it is in the closure.
    pub members: Vec<bool>,
    /// The total weight of the members.
    pub weight: i64,
    /// The value of the minimum cut, which is the total of the positive weights less
    /// [`weight`](Self::weight).
    pub cut_value: i64,
}

/// A densest subgraph, with the minimum cut that proves no subgraph denser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DensestSubgraph {
    /// The nodes, in ascending order, at least one of them.
    pub nodes: Vec<NodeId>,
    /// The edges with both ends among [`nodes`](Self::nodes), in ascending order. The
    /// density is their number over the number of nodes.
    pub edges: Vec<EdgeId>,
    /// The value of a minimum cut at this density, as the
    /// [module documentation](self#densest-subgraph) describes. It equals the number of
    /// nodes times the number of edges of the whole graph, which proves that no subgraph
    /// is denser.
    pub cut_value: i64,
}

/// Finds a heaviest closure of `dependencies` under one weight per node, as the
/// [module documentation](self#maximum-weight-closure) describes.
///
/// ```
/// use campion_graph::Digraph;
/// use campion_graph::closure::maximum_weight_closure;
///
/// // Node 0 needs node 1, and node 2 needs node 3.
/// let dependencies = Digraph::from_edges(4, &[0, 2], &[1, 3])?;
/// let weights = [5, -3, 1, -2];
///
/// let found = maximum_weight_closure(&dependencies, &weights)?;
/// assert_eq!(found.members, [true, true, false, false]);
/// assert_eq!(found.weight, 2);
/// assert_eq!(found.cut_value, 6 - 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_weight_closure(dependencies: &Digraph, weights: &[i64]) -> Result<MaximumClosure, ClosureError> {
    let node_count = dependencies.node_count();
    if weights.len() != node_count as usize {
        return Err(ClosureError::WeightCount {
            expected: node_count,
            weights: weights.len(),
        });
    }
    let is_out_of_range = |weight: &i64| weight.unsigned_abs() >= i64::MAX.unsigned_abs();
    if weights.iter().any(is_out_of_range) {
        return Err(ClosureError::Overflow);
    }
    let mut network = ClosureNetwork::new(node_count, dependencies.edges());
    let mut workspace = FlowWorkspace::new();
    // Entry confirmed the terminals and the shape, so only the range can be refused.
    let cut = network
        .solve(weights, &mut workspace)
        .map_err(|_| ClosureError::Overflow)?;
    let positive_total: i64 = weights.iter().map(|&weight| weight.max(0)).sum();
    Ok(MaximumClosure {
        members: cut.members.to_vec(),
        weight: positive_total - cut.value,
        cut_value: cut.value,
    })
}

/// Finds a densest subgraph of `graph`, as the
/// [module documentation](self#densest-subgraph) describes, or `None` if `graph` has no
/// nodes.
///
/// ```
/// use campion_graph::closure::densest_subgraph;
/// use campion_graph::{EdgeId, Graph, NodeId};
///
/// // Four nodes all joined, with density 6 / 4, and a fifth hanging off node 3.
/// let graph = Graph::from_edges(5, &[0, 0, 0, 1, 1, 2, 3], &[1, 2, 3, 2, 3, 3, 4])?;
///
/// let found = densest_subgraph(&graph).unwrap();
/// let nodes: Vec<NodeId> = (0..4).map(NodeId::new).collect();
/// let edges: Vec<EdgeId> = (0..6).map(EdgeId::new).collect();
/// assert_eq!((found.nodes, found.edges), (nodes, edges));
/// assert_eq!(found.cut_value, 4 * 7);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn densest_subgraph(graph: &Graph) -> Option<DensestSubgraph> {
    let (node_count, edge_count) = (graph.node_count(), graph.edge_count());
    if node_count == 0 {
        return None;
    }
    assert!(
        u64::from(node_count) * u64::from(edge_count) < DENSEST_PRODUCT_LIMIT,
        "a densest subgraph search needs fewer than 2⁶⁰ for the nodes times the edges"
    );
    let item_count = edge_count.checked_add(node_count).expect("the items must fit in a u32");
    let mut network = ClosureNetwork::new(item_count, &edge_dependencies(graph));
    let mut workspace = FlowWorkspace::new();
    let mut weights = vec![0; item_count as usize];

    let edge_items = edge_count as usize;
    let mut members = vec![true; node_count as usize];
    loop {
        let candidate = Subgraph::induced(graph, &members);
        let (candidate_nodes, candidate_edges) = (candidate.nodes.len() as i64, candidate.edges.len() as i64);
        weights[..edge_items].fill(candidate_nodes);
        weights[edge_items..].fill(-candidate_edges);
        let cut = network
            .solve(&weights, &mut workspace)
            .expect("the size limit keeps the weights in range");
        if cut.value == candidate_nodes * i64::from(edge_count) {
            return Some(DensestSubgraph {
                nodes: candidate.nodes,
                edges: candidate.edges,
                cut_value: cut.value,
            });
        }
        members.copy_from_slice(&cut.members[edge_items..]);
    }
}

/// Returns the dependencies of the items of a densest subgraph search: items below the
/// edge count are the edges of `graph`, the nodes follow, and each edge needs its ends.
fn edge_dependencies(graph: &Graph) -> Vec<[NodeId; 2]> {
    let edge_count = graph.edge_count();
    let node_item = |node: NodeId| NodeId::new(edge_count + node.index() as u32);
    (0..edge_count)
        .map(NodeId::new)
        .zip(graph.edges())
        .flat_map(|(edge_item, ends)| ends.map(|end| [edge_item, node_item(end)]))
        .collect()
}

/// The nodes of a set and the edges with both ends in it, each in ascending order.
struct Subgraph {
    nodes: Vec<NodeId>,
    edges: Vec<EdgeId>,
}

impl Subgraph {
    /// Returns the subgraph induced by the nodes that `members` marks.
    fn induced(graph: &Graph, members: &[bool]) -> Self {
        let is_member = |node: &NodeId| members[node.index()];
        let nodes = (0..graph.node_count()).map(NodeId::new).filter(is_member).collect();
        let edges = (0..graph.edge_count())
            .map(EdgeId::new)
            .filter(|&edge| graph.ends(edge).iter().all(is_member))
            .collect();
        Self { nodes, edges }
    }
}

/// The reason a closure problem was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClosureError {
    /// There is not exactly one weight per node.
    WeightCount { expected: u32, weights: usize },
    /// The weights are past the range the [module documentation](self#maximum-weight-closure)
    /// gives.
    Overflow,
}

impl Display for ClosureError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { expected, weights } => {
                write!(formatter, "{weights} weights do not match {expected} nodes")
            }
            Self::Overflow => write!(formatter, "the weights could overflow"),
        }
    }
}

impl Error for ClosureError {}
