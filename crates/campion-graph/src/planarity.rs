//! Planarity: a drawing in the plane without crossings, or a subdivision of K5 or K3,3.
//!
//! [`solve`] returns a [`PlanarityOutcome`]: an [`Embedding`], which says in which order the
//! edges leave each node of a drawing without crossings, or a [`KuratowskiSubdivision`], a
//! part of the graph that no such drawing can hold. [`Instance`] checks either against the
//! graph alone:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::planarity::{Instance, KuratowskiGraph, PlanarityOutcome, solve};
//!
//! // A square with both its diagonals: one of them can go round the outside.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 3, 0, 1], &[1, 2, 3, 0, 2, 3])?;
//! let PlanarityOutcome::Planar(embedding) = solve(&graph) else {
//!     panic!("four nodes are always planar");
//! };
//! assert_eq!(embedding.face_count, 4);
//! assert_eq!(Instance::new(&graph).check_embedding(&embedding), Ok(()));
//!
//! // Three houses, 0 to 2, each joined to three utilities, 3 to 5.
//! let graph = Graph::from_edges(6, &[0, 0, 0, 1, 1, 1, 2, 2, 2], &[3, 4, 5, 3, 4, 5, 3, 4, 5])?;
//! let PlanarityOutcome::NonPlanar(witness) = solve(&graph) else {
//!     panic!("K3,3 is not planar");
//! };
//! assert_eq!(witness.graph, KuratowskiGraph::K33);
//! assert_eq!(Instance::new(&graph).check_subdivision(&witness), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! [`is_planar`] gives the verdict alone. On a graph that is not planar it is much cheaper
//! than [`solve`], which also [extracts the witness](self#the-witness).
//!
//! # The embedding
//!
//! [`Embedding::rotation`] holds each arc of the graph once: those leaving node 0 in
//! clockwise order, then those leaving node 1, and so on, so node `v` has as many entries as
//! [`Graph::arcs`]`(v)`. Each node's arcs start with one to its smallest neighbour. This
//! rotation system fixes the drawing up to the choice of the outer face of each component
//! and the face that each component lies in.
//!
//! To walk round a face, keeping it on the left, follow arc `a` to its head and leave by the
//! arc clockwise after `a.rev()` there.
//!
//! Self-loops and parallel edges do not affect planarity. Parallel edges lie side by side,
//! in ascending order of id at their lower end and descending at their higher end. The two
//! arcs of a self-loop are adjacent, and come after the node's other arcs, in ascending
//! order. So each self-loop, and each parallel edge after the first, adds one face.
//!
//! [`Embedding::face_count`] counts the faces of a drawing of the whole graph in one plane,
//! in which the components share the outer face. It is m - n + c + 1 for n nodes, m edges and
//! c components, isolated nodes included, and 1 for a graph with no nodes. [`solve`] counts
//! the faces by walking round them.
//!
//! The verdict, the order of each node's neighbours in the rotation and the pairs of nodes
//! that the witness joins depend only on which pairs of nodes have an edge, so permuting the
//! edges of the input changes none of them.
//!
//! # The algorithm
//!
//! The left-right planarity test of de Fraysseix and Rosenstiehl, as Brandes states it, on
//! the simple graph underneath. A depth-first search orients the edges, so that each edge
//! outside its tree returns to an ancestor. A graph is planar exactly when every returning
//! edge can go on the left or the right of the tree without forcing two edges that overlap
//! onto one side. A second walk over the tree keeps a stack of these constraints and stops at
//! a contradiction, and a third places the edges in the order that the sides give. A simple
//! planar graph of n > 2 nodes has at most 3n - 6 edges, so more edges give the verdict at
//! once.
//!
//! The test and the embedding take O(n log n + m) time for n nodes and m edges, because
//! they sort each node's edges by comparison. Brandes' bucket sort would make this linear.
//! No step recurses, so a deep graph cannot overflow the call stack.
//!
//! - U. Brandes, The left-right planarity test, manuscript, 2009.
//! - H. de Fraysseix, P. Ossona de Mendez and P. Rosenstiehl, Trémaux trees and planarity,
//!   International Journal of Foundations of Computer Science 17(5), 2006.
//!
//! # The witness
//!
//! By Kuratowski's theorem a graph is not planar exactly when it holds a subdivision of K5
//! or K3,3: that graph with its edges replaced by paths that share no inner node. The
//! left-right test does not produce one, so [`solve`] deletes edges for as long as the rest
//! stays non-planar, and tests again after each deletion. What is left when no edge can go is
//! the witness. Every smaller part of it is planar, though the graph may hold a smaller
//! witness elsewhere.
//!
//! It deletes the edges in groups that halve in size down to single edges, after dropping all
//! but the first 3n - 5, which are already too many. This takes at most about twice as many
//! tests as there are edges, and O(k + k log(n / k)) tests for a witness of k edges. A test
//! takes O(l log l) time for the l edges left, so the worst case is O(n² log n + m) time.
//!
//! # Checking
//!
//! [`Instance::check_embedding`] walks round every face and confirms Euler's formula, nodes -
//! edges + faces = 2, for each component with an edge. No rotation system has more faces than
//! that, and only one that a drawing without crossings gives has as many.
//! [`Instance::check_subdivision`] follows the paths of the witness and confirms that they
//! join its branch nodes as K5 or K3,3 does. The checks share nothing with the algorithm.

use crate::{ArcId, EdgeId, Graph, NodeId, SimpleGraph, components};

mod check;
mod kuratowski;
mod left_right;

pub use check::{Instance, Violation};

/// What [`solve`] found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanarityOutcome {
    /// The graph can be drawn without crossings, as the embedding says.
    Planar(Embedding),
    /// The graph cannot, and the subdivision proves it.
    NonPlanar(KuratowskiSubdivision),
}

/// A drawing in the plane without crossings, given by the order in which the edges leave
/// each node; see the [module documentation](self#the-embedding).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Embedding {
    /// Every arc once: those leaving each node in clockwise order, node after node.
    pub rotation: Vec<ArcId>,
    /// The number of faces, the outer face included.
    pub face_count: u32,
}

/// A part of a graph that is a subdivision of K5 or K3,3, and so proves the graph not planar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KuratowskiSubdivision {
    pub graph: KuratowskiGraph,
    /// The edges of the subdivision, in ascending order.
    pub edges: Vec<EdgeId>,
}

/// The two graphs of which every non-planar graph holds a subdivision.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KuratowskiGraph {
    /// The complete graph on five nodes.
    K5,
    /// The complete bipartite graph of three nodes and three.
    K33,
}

/// Returns an embedding of `graph` in the plane if it is planar, and a subdivision of K5 or
/// K3,3 in it otherwise, by the [algorithm](self#the-algorithm) of the module.
///
/// On a graph that is not planar, [extracting the subdivision](self#the-witness) can take
/// quadratic time, and [`is_planar`] avoids it.
pub fn solve(graph: &Graph) -> PlanarityOutcome {
    let simple = SimpleCopy::new(graph);
    let Some(simple_rotation) = left_right::rotation(&simple.graph) else {
        let witness = kuratowski::extract(&simple.graph);
        let mut edges: Vec<EdgeId> = witness.edges.iter().map(|&edge| simple.input_edges(edge)[0]).collect();
        edges.sort_unstable();
        return PlanarityOutcome::NonPlanar(KuratowskiSubdivision { edges, ..witness });
    };
    let rotation = simple.expand(&simple_rotation, graph);
    let face_count = count_faces(graph, &rotation);
    PlanarityOutcome::Planar(Embedding { rotation, face_count })
}

/// Returns whether `graph` can be drawn in the plane without crossings, in
/// O(n log n + m) time for n nodes and m edges.
pub fn is_planar(graph: &Graph) -> bool {
    left_right::is_planar(&SimpleCopy::new(graph).graph)
}

/// The simple graph underneath an input graph as a [`Graph`] of its own. Each edge has its
/// lower end first, and the edges are sorted by lower, then higher end, so they do not depend
/// on the order of the input edges.
struct SimpleCopy {
    neighbours: SimpleGraph,
    graph: Graph,
}

impl SimpleCopy {
    fn new(input: &Graph) -> Self {
        let neighbours = SimpleGraph::new(input);
        let ends = nodes(input)
            .flat_map(|lower| {
                let higher = neighbours.neighbours(lower).iter().filter(move |&&other| other > lower);
                higher.map(move |&higher| [lower, higher])
            })
            .collect();
        let graph = Graph::from_ends(input.node_count(), ends);
        Self { neighbours, graph }
    }

    /// Returns the input edges, in ascending order, that `edge` of the simple graph stands
    /// for. There is at least one.
    fn input_edges(&self, edge: EdgeId) -> &[EdgeId] {
        let [lower, higher] = self.graph.ends(edge);
        let index = self.neighbours.neighbours(lower).binary_search(&higher);
        self.neighbours
            .parallel_edges(lower, index.expect("the ends of an edge are neighbours"))
    }

    /// Turns a rotation of the simple graph into one of `input`, with parallel edges and
    /// self-loops where the [module documentation](self#the-embedding) says.
    fn expand(&self, simple_rotation: &[ArcId], input: &Graph) -> Vec<ArcId> {
        let mut rotation = Vec::with_capacity(2 * input.edge_count() as usize);
        let mut unread = simple_rotation;
        for node in nodes(input) {
            let (simple_arcs, rest) = unread.split_at(self.graph.arcs(node).len());
            unread = rest;
            for &simple_arc in simple_arcs {
                let copies = self.input_edges(simple_arc.edge()).iter();
                let leaving = |&edge: &EdgeId| arc_leaving(input, edge, node);
                if simple_arc.is_forward() {
                    rotation.extend(copies.map(leaving));
                } else {
                    rotation.extend(copies.rev().map(leaving));
                }
            }
            rotation.extend(input.arcs(node).iter().filter(|&&arc| input.head(arc) == node));
        }
        rotation
    }
}

/// Returns the arc of `edge` that leaves `node`, one of its two ends.
fn arc_leaving(graph: &Graph, edge: EdgeId, node: NodeId) -> ArcId {
    let forward = ArcId::new(2 * edge.index() as u32);
    if graph.ends(edge)[0] == node {
        forward
    } else {
        forward.rev()
    }
}

/// Counts the faces of the drawing that `rotation` gives, in which the components share the
/// outer face, by walking round each of them.
fn count_faces(graph: &Graph, rotation: &[ArcId]) -> u32 {
    let mut clockwise_next = vec![ArcId::new(0); rotation.len()];
    let mut start = 0;
    for node in nodes(graph) {
        let end = start + graph.arcs(node).len();
        for position in start..end {
            let next = if position + 1 == end { start } else { position + 1 };
            clockwise_next[rotation[position].index()] = rotation[next];
        }
        start = end;
    }

    let mut is_walked = vec![false; rotation.len()];
    let mut boundary_count = 0;
    for &first in rotation {
        if is_walked[first.index()] {
            continue;
        }
        boundary_count += 1;
        let mut arc = first;
        while !is_walked[arc.index()] {
            is_walked[arc.index()] = true;
            arc = clockwise_next[arc.rev().index()];
        }
    }

    // Each component with an edge has a boundary of its own round the shared outer face.
    let isolated_count = nodes(graph).filter(|&node| graph.arcs(node).is_empty()).count() as u32;
    let outer_boundary_count = components(graph).count - isolated_count;
    1 + boundary_count - outer_boundary_count
}

fn nodes(graph: &Graph) -> impl Iterator<Item = NodeId> + use<> {
    (0..graph.node_count()).map(NodeId::new)
}
