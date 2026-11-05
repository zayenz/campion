//! Disjoint paths and vertex connectivity, as building blocks over [`flow`].
//!
//! Menger's theorem says that the most paths between two nodes that share no edge equals
//! the fewest edges whose removal separates them, and likewise for paths that share no
//! inner node and nodes that separate them. A flow finds both halves at once.
//!
//! [`Instance`] takes a [`Digraph`] or a [`Graph`] and two terminals. Then:
//!
//! - [`edge_disjoint_paths`] returns paths that share no edge, with a cut as large.
//! - [`vertex_disjoint_paths`] returns paths that share no inner node, with a separator
//!   as large.
//!
//! [`vertex_connectivity`] and [`directed_vertex_connectivity`] return the fewest nodes
//! whose removal leaves a graph with no way between some two nodes.
//!
//! - A path is a list of [`ArcId`]s of the input graph, from the source to the sink, and
//!   visits no node twice. On a [`Graph`], either arc of an edge may appear.
//! - Parallel edges are separate paths, for edges and for nodes alike.
//! - A self-loop is inert.
//! - A source equal to the sink is [`FlowError::SameTerminals`], and a terminal outside
//!   the graph is [`FlowError::UnknownNode`].
//!
//! The results are functions of the input, so a repeated call returns the same result.
//! Permuting the edges can change which paths and cuts are found, but not their number.
//!
//! Everything here counts in `i64`, with no weights, so all of it is exact. These run to
//! completion, so they take no limits. They are free functions, because nothing calls
//! them in a loop yet, and a call builds its own [`FlowWorkspace`].
//!
//! # Edge-disjoint paths
//!
//! A flow with a capacity of 1 on each edge sends one unit along each path. The minimum
//! cut closest to the source is then a cut with one crossing edge per path. On a [`Graph`]
//! an edge crosses either way, and on a [`Digraph`] only out of the source side.
//!
//! # Vertex-disjoint paths
//!
//! The flow runs on a split of the network, in which each node `v` becomes an entry and
//! an exit joined by an arc of capacity 1. An edge from `u` to `v` runs from the exit of
//! `u` to the entry of `v`, so that a [`Graph`] gets two arcs for each edge, and has
//! infinite capacity, so that only nodes are cut. That gives 2n nodes and at most 2m + n
//! edges for n nodes and m edges. The flow runs from the exit of the source to the entry
//! of the sink, and results map back to the original nodes and edges.
//!
//! An edge from the source straight to the sink has no inner node, so no node can cut it.
//! Such an edge has capacity 1 in the split, and is a path of one arc. Menger's count
//! then includes it, and the cut holds it as one of
//! [`direct_edges`](VertexDisjointPaths::direct_edges). Every path holds a node of
//! [`separator`](VertexDisjointPaths::separator) or is one of those edges.
//!
//! # Vertex connectivity
//!
//! The connectivity of a graph is the fewest nodes whose removal leaves one node, or two
//! nodes with no way from one to the other. On a [`Digraph`], the way must follow the
//! edges, so the graph after removal is not strongly connected. A complete graph of n
//! nodes has connectivity n − 1, and a graph of no nodes or one node has connectivity 0.
//! Parallel edges and self-loops have no effect.
//!
//! This is Even's method. Take the nodes in id order, and find the fewest nodes that
//! separate each from every node it has no arc to, in both directions on a [`Digraph`].
//! Stop once as many nodes have been tried as the lowest count so far. A smallest
//! separating set of k nodes misses one of the first k + 1 nodes, and that node is
//! separated from a node on another side, so while the count is above k the method has
//! yet to try such a node. All the pairs share one split and one workspace, which makes
//! up to (k + 1)n flows, or twice that on a [`Digraph`]. Adjacent nodes cost next to nothing, because their edge has infinite
//! capacity in the split, so that the solve stops at once as infeasible.
//!
//! - K. Menger, Zur allgemeinen Kurventheorie, Fundamenta Mathematicae 10, 1927.
//! - S. Even, An algorithm for determining whether the connectivity of a graph is at
//!   least k, SIAM Journal on Computing 4(3), 1975.
//!
//! # Limits on size
//!
//! A split needs its ids in a `u32`. [`vertex_disjoint_paths`] and the connectivity
//! functions panic if a graph has 2³¹ nodes or more, or its split has too many edges.
//!
//! # Checking
//!
//! [`Instance::check_edge_disjoint`] and [`Instance::check_vertex_disjoint`] read the
//! graph alone and share nothing with the flow. They prove both halves of a result. Every
//! path must cross the cut, and the paths share nothing that the cut holds, so no set of
//! paths can outnumber a cut. So disjoint paths as many as the cut's size are a largest
//! set, and the cut is a smallest one.
//!
//! A count of vertex connectivity has no certificate. Tests compare it with
//! [`brute_force::vertex_connectivity`] and
//! [`brute_force::directed_vertex_connectivity`].
//!
//! [`brute_force::vertex_connectivity`]: crate::brute_force::vertex_connectivity
//! [`brute_force::directed_vertex_connectivity`]: crate::brute_force::directed_vertex_connectivity
//! [`flow`]: crate::flow
//! [`FlowWorkspace`]: crate::flow::FlowWorkspace

use crate::flow::{self, FlowError, FlowStatus, FlowWorkspace, Network};
use crate::{ArcId, Digraph, EdgeId, Graph, NodeId};

mod check;
mod node_split;
mod unit_paths;

pub use check::Violation;
use node_split::{NodeSplit, entry, exit};
use unit_paths::unit_flow_paths;

/// Paths that share no edge, with a cut as large.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeDisjointPaths {
    /// The paths, as many as there can be.
    pub paths: Vec<Vec<ArcId>>,
    /// Per node, whether it is on the source side of a smallest cut. It is the one
    /// closest to the source, so as many edges cross it as there are paths.
    pub source_side: Vec<bool>,
}

/// Paths that share no inner node, with a cut as large.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VertexDisjointPaths {
    /// The paths, as many as there can be. At most one holds any given edge.
    pub paths: Vec<Vec<ArcId>>,
    /// The nodes of a smallest cut, in ascending order, none of them a terminal.
    pub separator: Vec<NodeId>,
    /// The edges from the source straight to the sink, in ascending order. No node can
    /// cut them, so the cut holds them too.
    pub direct_edges: Vec<EdgeId>,
}

/// A graph and two terminals, which is what a search takes and what claimed paths are
/// checked against. Building one allocates nothing.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    network: Network<'a>,
    source: NodeId,
    sink: NodeId,
}

impl<'a> Instance<'a> {
    /// Checks that `source` and `sink` are two different nodes of `graph`.
    pub fn directed(graph: &'a Digraph, source: NodeId, sink: NodeId) -> Result<Self, FlowError> {
        Self::new(Network::Directed(graph), source, sink)
    }

    /// Checks an undirected graph, as [`directed`](Self::directed) does.
    pub fn undirected(graph: &'a Graph, source: NodeId, sink: NodeId) -> Result<Self, FlowError> {
        Self::new(Network::Undirected(graph), source, sink)
    }

    fn new(network: Network<'a>, source: NodeId, sink: NodeId) -> Result<Self, FlowError> {
        flow::confirm_terminals(network, source, sink)?;
        Ok(Self { network, source, sink })
    }
}

/// Finds as many paths as there can be that share no edge, as the
/// [module documentation](self#edge-disjoint-paths) describes.
///
/// ```
/// use campion_graph::connectivity::{Instance, edge_disjoint_paths};
/// use campion_graph::{ArcId, Digraph, NodeId};
///
/// // Two ways from node 0 to node 2, and a third that needs edge 1 again.
/// let graph = Digraph::from_edges(3, &[0, 1, 0, 0], &[1, 2, 2, 1])?;
/// let instance = Instance::directed(&graph, NodeId::new(0), NodeId::new(2))?;
///
/// let found = edge_disjoint_paths(&instance);
/// assert_eq!(found.paths.len(), 2);
/// assert!(found.paths.contains(&vec![ArcId::new(4)]));
/// assert_eq!(instance.check_edge_disjoint(&found.paths, &found.source_side), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn edge_disjoint_paths(instance: &Instance<'_>) -> EdgeDisjointPaths {
    let Instance { network, source, sink } = *instance;
    let capacities = vec![1_i64; network.edges().len()];
    let unit_network = flow::Instance::new(network, &capacities, source, sink)
        .expect("entry confirmed the terminals, and unit capacities are in range");
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(&unit_network);
    assert_eq!(status, FlowStatus::Optimal, "every capacity is finite");
    EdgeDisjointPaths {
        paths: unit_flow_paths(network, workspace.flows(), workspace.value(), source, sink),
        source_side: workspace.closest_to_source().to_vec(),
    }
}

/// Finds as many paths as there can be that share no inner node, as the
/// [module documentation](self#vertex-disjoint-paths) describes.
///
/// ```
/// use campion_graph::connectivity::{Instance, vertex_disjoint_paths};
/// use campion_graph::{Graph, NodeId};
///
/// // A bow tie: every way from node 0 to node 4 passes through node 2.
/// let graph = Graph::from_edges(5, &[0, 0, 1, 2, 2, 3], &[1, 2, 2, 3, 4, 4])?;
/// let instance = Instance::undirected(&graph, NodeId::new(0), NodeId::new(4))?;
///
/// let found = vertex_disjoint_paths(&instance);
/// assert_eq!(found.paths.len(), 1);
/// assert_eq!(found.separator, [NodeId::new(2)]);
/// assert_eq!(
///     instance.check_vertex_disjoint(&found.paths, &found.separator, &found.direct_edges),
///     Ok(())
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn vertex_disjoint_paths(instance: &Instance<'_>) -> VertexDisjointPaths {
    let split = NodeSplit::new(instance.network);
    let capacities = split.capacities_with_finite_direct_arcs(instance.source, instance.sink);
    let (source, sink) = (exit(instance.source), entry(instance.sink));
    let mut workspace = FlowWorkspace::new();
    let status = workspace.maximum_flow(&split.network(&capacities, source, sink));
    assert_eq!(status, FlowStatus::Optimal, "every path holds an arc of capacity 1");

    let split_network = Network::Directed(&split.graph);
    let paths = unit_flow_paths(split_network, workspace.flows(), workspace.value(), source, sink);
    let cut = split.cut(workspace.closest_to_source());
    VertexDisjointPaths {
        paths: paths.iter().map(|path| split.original_path(path)).collect(),
        separator: cut.nodes,
        direct_edges: cut.edges,
    }
}

/// Returns the connectivity of `graph`, as the
/// [module documentation](self#vertex-connectivity) defines it.
///
/// ```
/// use campion_graph::connectivity::vertex_connectivity;
/// use campion_graph::Graph;
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// assert_eq!(vertex_connectivity(&square), 2);
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// assert_eq!(vertex_connectivity(&path), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn vertex_connectivity(graph: &Graph) -> u32 {
    lowest_separation(Network::Undirected(graph))
}

/// Returns the connectivity of `graph`, as the
/// [module documentation](self#vertex-connectivity) defines it.
///
/// ```
/// use campion_graph::Digraph;
/// use campion_graph::connectivity::directed_vertex_connectivity;
///
/// let ring = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
/// assert_eq!(directed_vertex_connectivity(&ring), 1);
///
/// let path = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// assert_eq!(directed_vertex_connectivity(&path), 0);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn directed_vertex_connectivity(graph: &Digraph) -> u32 {
    lowest_separation(Network::Directed(graph))
}

/// Runs Even's method, as the [module documentation](self#vertex-connectivity) describes.
fn lowest_separation(network: Network<'_>) -> u32 {
    let node_count = network.node_count();
    if node_count < 2 {
        return 0;
    }
    let split = NodeSplit::new(network);
    let capacities = split.capacities();
    let mut workspace = FlowWorkspace::new();
    let mut separate = |source: NodeId, sink: NodeId| {
        let solve = workspace.maximum_flow(&split.network(&capacities, exit(source), entry(sink)));
        (solve == FlowStatus::Optimal).then(|| workspace.value() as u32)
    };

    let mut lowest = node_count - 1;
    let mut start = 0;
    while start < lowest {
        let first = NodeId::new(start);
        for second in (0..node_count).filter(|&other| other != start).map(NodeId::new) {
            let separated = separate(first, second);
            let reverse = network.is_directed().then(|| separate(second, first)).flatten();
            for count in [separated, reverse].into_iter().flatten() {
                lowest = lowest.min(count);
            }
        }
        start += 1;
    }
    lowest
}
