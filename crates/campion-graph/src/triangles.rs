//! Triangle counts, clustering coefficients and transitivity, on the simple graph that
//! [`SimpleGraph`] gives.
//!
//! A triangle is three nodes, each adjacent to the other two. [`count`] returns how many
//! triangles hold each node and how many the graph has. [`clustering`] returns each
//! node's local clustering coefficient, their average and the graph's transitivity, with
//! the meanings NetworkX gives `clustering`, `average_clustering` and `transitivity`:
//!
//! ```
//! use campion_graph::triangles::{self, count};
//! use campion_graph::{Graph, Ratio, SimpleGraph};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0, 1, 3], &[1, 2, 0, 3, 0, 3])?;
//! let simple = SimpleGraph::new(&graph);
//!
//! let counts = count(&simple);
//! assert_eq!(counts.per_node, [1, 1, 1, 0]);
//! assert_eq!(counts.total, 1);
//!
//! let clustering = triangles::clustering(&simple);
//! assert_eq!(clustering.local[0], Ratio::new(1, 3).unwrap());
//! assert_eq!(clustering.local[1], Ratio::from_integer(1));
//! assert_eq!(clustering.transitivity, Ratio::new(3, 5).unwrap());
//! assert!((clustering.average - 7.0 / 12.0).abs() < 1e-15);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Semantics
//!
//! Every measure counts on the simple graph, so a self-loop adds nothing and parallel
//! edges count once. On a [`Digraph`](crate::Digraph), build the view with
//! [`SimpleGraph::underlying`], which forgets each edge's direction.
//!
//! - A node's local clustering is the number of edges among its neighbours over the
//!   number of pairs of them, `T(v) / C(d, 2)` for `T(v)` triangles and degree `d`. A
//!   node of degree below two has clustering zero.
//! - The average clustering is the mean of the local values over every node, zero for
//!   a graph with no nodes. It is an `f64`, the sum of each exact local value as an
//!   `f64`, in node-id order, over the node count, because an exact sum would need an
//!   unbounded denominator.
//! - Transitivity is three times the number of triangles over the number of connected
//!   triples, the paths of two edges, which is `Σ C(d, 2)`. It is zero for a graph with
//!   no connected triple.
//!
//! Counts are exact integers, and local clustering and transitivity are exact
//! [`Ratio`]s.
//!
//! # Range
//!
//! A simple graph has fewer than 2^32 neighbour entries, so fewer than 2^31 edges. A
//! node is in at most `C(d, 2) < 2^63` triangles, and a graph of m edges has at most
//! `(2m)^1.5 / 6 < 2^47` triangles, so every count fits in a `u64` and none overflows.
//! The number of connected triples is below n·2^63 < 2^95, so transitivity is computed
//! in `i128` and does not overflow either.
//!
//! # The algorithms
//!
//! [`count`] and [`TriangleWorkspace`] run the edge iterator with degree orientation of
//! Ortmann and Brandes. Each edge is oriented from the end with the lower (degree, id)
//! to the higher, and each node keeps its out-neighbours in ascending id order. For each
//! oriented edge `uv`, the common out-neighbours of `u` and `v` close the triangles in
//! which `u` comes lowest and `v` second, so each triangle is found exactly once. It
//! takes O(m·√m) time, and O(n + m) space for the oriented lists.
//!
//! [`count_by_node_iterator`] is an independent second algorithm, the node iterator. It
//! marks each node's neighbours and counts the edges among them, which takes
//! O(Σ d²) time.
//!
//! - M. Ortmann and U. Brandes, Triangle listing algorithms: back from the diversion,
//!   ALENEX 2014.

use std::cmp::Ordering;

use crate::{NodeId, Ratio, SimpleGraph};

/// The triangles of a graph, from [`count`] or [`count_by_node_iterator`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriangleCounts {
    /// The number of triangles that hold each node, indexed by [`NodeId`].
    pub per_node: Vec<u64>,
    /// The number of triangles, a third of the sum of `per_node`.
    pub total: u64,
}

/// The clustering of a graph, from [`clustering`], with the meanings in
/// [the module](self#semantics).
#[derive(Debug, Clone, PartialEq)]
pub struct Clustering {
    /// Each node's local clustering coefficient, indexed by [`NodeId`].
    pub local: Vec<Ratio>,
    /// The mean of `local`, as an `f64`, or zero for a graph with no nodes.
    pub average: f64,
    /// Three times the number of triangles over the number of connected triples.
    pub transitivity: Ratio,
}

/// Counts the triangles of `graph` by the edge iterator.
pub fn count(graph: &SimpleGraph) -> TriangleCounts {
    let mut workspace = TriangleWorkspace::new();
    workspace.solve(graph);
    TriangleCounts {
        per_node: workspace.per_node,
        total: workspace.total,
    }
}

/// Counts the triangles of `graph` by the node iterator, which shares nothing with
/// [`count`] beyond the view.
pub fn count_by_node_iterator(graph: &SimpleGraph) -> TriangleCounts {
    let mut is_neighbour = vec![false; graph.node_count() as usize];
    let mut per_node = Vec::with_capacity(graph.node_count() as usize);
    for node in nodes(graph) {
        let neighbours = graph.neighbours(node);
        set_all(&mut is_neighbour, neighbours, true);
        // Each edge among the neighbours closes one triangle, and is seen from both ends.
        let ends: u64 = neighbours
            .iter()
            .map(|&neighbour| {
                let next = graph.neighbours(neighbour).iter();
                next.filter(|other| is_neighbour[other.index()]).count() as u64
            })
            .sum();
        per_node.push(ends / 2);
        set_all(&mut is_neighbour, neighbours, false);
    }
    let total = per_node.iter().sum::<u64>() / 3;
    TriangleCounts { per_node, total }
}

fn set_all(flags: &mut [bool], nodes: &[NodeId], value: bool) {
    for node in nodes {
        flags[node.index()] = value;
    }
}

/// Returns the local and average clustering and the transitivity of `graph`, from its
/// triangles by the edge iterator.
pub fn clustering(graph: &SimpleGraph) -> Clustering {
    let counts = count(graph);
    let pairs_of_neighbours = |node: NodeId| {
        let degree = i128::from(graph.degree(node));
        degree * (degree - 1) / 2
    };
    // A node of degree below two has no pair of neighbours, and clustering zero.
    let local: Vec<Ratio> = nodes(graph)
        .zip(&counts.per_node)
        .map(|(node, &triangles)| {
            Ratio::new(i128::from(triangles), pairs_of_neighbours(node)).unwrap_or(Ratio::from_integer(0))
        })
        .collect();
    let average = if local.is_empty() {
        0.0
    } else {
        local.iter().map(|ratio| ratio.to_f64()).sum::<f64>() / local.len() as f64
    };
    let triples: i128 = nodes(graph).map(pairs_of_neighbours).sum();
    let transitivity = Ratio::new(3 * i128::from(counts.total), triples).unwrap_or(Ratio::from_integer(0));
    Clustering {
        local,
        average,
        transitivity,
    }
}

fn nodes(graph: &SimpleGraph) -> impl Iterator<Item = NodeId> {
    (0..graph.node_count()).map(NodeId::new)
}

/// The buffers of the edge iterator, kept between solves so that a caller who counts
/// the triangles of many graphs allocates only when a graph is larger than any before.
///
/// ```
/// use campion_graph::triangles::TriangleWorkspace;
/// use campion_graph::{Graph, SimpleGraph};
///
/// let square_with_diagonal = Graph::from_edges(4, &[0, 1, 2, 3, 0], &[1, 2, 3, 0, 2])?;
/// let mut workspace = TriangleWorkspace::new();
/// workspace.solve(&SimpleGraph::new(&square_with_diagonal));
///
/// assert_eq!(workspace.per_node(), [2, 1, 2, 1]);
/// assert_eq!(workspace.total(), 2);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct TriangleWorkspace {
    /// The out-neighbours of node `v` are at positions `offsets[v]..offsets[v + 1]`.
    offsets: Vec<u32>,
    /// Each node's out-neighbours, the neighbours above it in (degree, id) order, in
    /// ascending id order.
    out_neighbours: Vec<NodeId>,
    per_node: Vec<u64>,
    total: u64,
}

impl TriangleWorkspace {
    /// Returns a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Counts the triangles of `graph`, replacing the last solve's counts.
    pub fn solve(&mut self, graph: &SimpleGraph) {
        self.orient(graph);
        let Self {
            offsets,
            out_neighbours,
            per_node,
            total,
        } = self;
        let (offsets, out_neighbours) = (&*offsets, &*out_neighbours);
        let out_neighbours_of = move |node: NodeId| segment(offsets, out_neighbours, node);
        per_node.clear();
        per_node.resize(graph.node_count() as usize, 0);
        *total = 0;
        for lowest in nodes(graph) {
            let lowest_out = out_neighbours_of(lowest);
            for &second in lowest_out {
                for_each_common(lowest_out, out_neighbours_of(second), |highest| {
                    for node in [lowest, second, highest] {
                        per_node[node.index()] += 1;
                    }
                    *total += 1;
                });
            }
        }
    }

    /// Returns the number of triangles that hold each node in the last solve, indexed
    /// by [`NodeId`].
    pub fn per_node(&self) -> &[u64] {
        &self.per_node
    }

    /// Returns the number of triangles in the last solve.
    pub fn total(&self) -> u64 {
        self.total
    }

    /// Keeps, for each node, its neighbours above it in (degree, id) order.
    fn orient(&mut self, graph: &SimpleGraph) {
        let rank = |node: NodeId| (graph.degree(node), node);
        self.offsets.clear();
        self.offsets.push(0);
        self.out_neighbours.clear();
        for node in nodes(graph) {
            let above = graph
                .neighbours(node)
                .iter()
                .filter(|&&neighbour| rank(node) < rank(neighbour));
            self.out_neighbours.extend(above);
            self.offsets.push(self.out_neighbours.len() as u32);
        }
    }
}

/// Returns the out-neighbours of `node`, from the workspace's `offsets` and lists.
fn segment<'a>(offsets: &[u32], out_neighbours: &'a [NodeId], node: NodeId) -> &'a [NodeId] {
    &out_neighbours[offsets[node.index()] as usize..offsets[node.index() + 1] as usize]
}

/// Calls `found` with each node in both ascending lists, in ascending order.
fn for_each_common(first: &[NodeId], second: &[NodeId], mut found: impl FnMut(NodeId)) {
    let (mut i, mut j) = (0, 0);
    while i < first.len() && j < second.len() {
        match first[i].cmp(&second[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => {
                found(first[i]);
                i += 1;
                j += 1;
            }
        }
    }
}
