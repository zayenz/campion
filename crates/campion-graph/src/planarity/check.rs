use std::collections::BTreeSet;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::{Embedding, KuratowskiGraph, KuratowskiSubdivision};
use crate::{ArcId, EdgeId, Graph, NodeId, UnionFind};

/// A [`Graph`] as a model, to check embeddings and Kuratowski subdivisions against. As
/// [the module](super#checking) says, it uses nothing of the algorithm.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph }
    }

    /// Confirms that `embedding` holds each arc of the graph once, among those of the node it
    /// leaves, that each component with an edge meets Euler's formula, nodes - edges + faces =
    /// 2, and that the face count is right. This proves the graph planar.
    pub fn check_embedding(&self, embedding: &Embedding) -> Result<(), Violation> {
        let clockwise_next = self.clockwise_successors(&embedding.rotation)?;
        let mut faces = 1;
        for component in self.component_sizes(&clockwise_next) {
            if component.nodes + component.boundaries != component.edges + 2 {
                return Err(Violation::NotPlane {
                    node: component.node,
                    nodes: component.nodes,
                    edges: component.edges,
                    faces: component.boundaries,
                });
            }
            faces += component.boundaries - 1;
        }
        if faces != u64::from(embedding.face_count) {
            return Err(Violation::FaceCount {
                claimed: embedding.face_count,
                actual: faces,
            });
        }
        Ok(())
    }

    /// Confirms that the edges of `subdivision` form a subdivision of the graph it names: its
    /// branch nodes have the right number and degree, every other node is inside one path
    /// between two of them, and these paths join the branch nodes as the graph's edges do.
    /// This proves the graph not planar.
    pub fn check_subdivision(&self, subdivision: &KuratowskiSubdivision) -> Result<(), Violation> {
        let part = self.part(&subdivision.edges)?;
        let branch_nodes = branch_nodes(&part, subdivision.graph)?;
        let mut is_used = vec![false; subdivision.edges.len()];
        let mut joined = BTreeSet::new();
        for &start in &branch_nodes {
            for &arc in part.arcs(start) {
                let end = follow_path(&part, arc, &mut is_used);
                if end == start {
                    return Err(Violation::ClosedPath { node: start });
                }
                // Each path is followed from both its ends, so a pair repeats only if two
                // paths join it.
                if !joined.insert([start, end]) {
                    return Err(Violation::RepeatedPath {
                        first: start,
                        second: end,
                    });
                }
            }
        }
        if let Some(position) = is_used.iter().position(|&is_used| !is_used) {
            return Err(Violation::StrayEdge {
                edge: subdivision.edges[position],
            });
        }
        match subdivision.graph {
            // Five nodes with four paths each, to different nodes, are all joined.
            KuratowskiGraph::K5 => Ok(()),
            KuratowskiGraph::K33 => check_sides(&branch_nodes, &joined),
        }
    }

    /// Returns per arc the one after it in its node's part of `rotation`, which must hold every
    /// arc once, in the part of the node it leaves.
    fn clockwise_successors(&self, rotation: &[ArcId]) -> Result<Vec<ArcId>, Violation> {
        let arc_count = 2 * self.graph.edge_count() as usize;
        if rotation.len() != arc_count {
            return Err(Violation::EntryCount {
                arcs: arc_count,
                entries: rotation.len(),
            });
        }
        let mut successors = vec![None; arc_count];
        let mut unread = rotation;
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            let (leaving, rest) = unread.split_at(self.graph.arcs(node).len());
            unread = rest;
            for (position, &arc) in leaving.iter().enumerate() {
                let successor = successors.get_mut(arc.index()).ok_or(Violation::UnknownArc { arc })?;
                if self.graph.head(arc.rev()) != node {
                    return Err(Violation::MisplacedArc { arc, node });
                }
                if successor.is_some() {
                    return Err(Violation::RepeatedArc { arc });
                }
                *successor = Some(leaving[(position + 1) % leaving.len()]);
            }
        }
        Ok(successors
            .into_iter()
            .map(|successor| successor.expect("distinct entries, one per arc, hold them all"))
            .collect())
    }

    /// Returns the size of each component with an edge, given the arc clockwise after each.
    fn component_sizes(&self, clockwise_next: &[ArcId]) -> Vec<ComponentSize> {
        let mut sets = UnionFind::new(self.graph.node_count());
        for &[first, second] in self.graph.edges() {
            sets.union(first, second);
        }
        let mut sizes: Vec<ComponentSize> = (0..self.graph.node_count())
            .map(|node| ComponentSize::empty(NodeId::new(node)))
            .collect();
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            sizes[sets.find(node).index()].nodes += 1;
        }
        for &[first, _] in self.graph.edges() {
            sizes[sets.find(first).index()].edges += 1;
        }
        let mut is_walked = vec![false; clockwise_next.len()];
        for start in (0..2 * self.graph.edge_count()).map(ArcId::new) {
            if is_walked[start.index()] {
                continue;
            }
            sizes[sets.find(self.graph.head(start)).index()].boundaries += 1;
            let mut arc = start;
            while !is_walked[arc.index()] {
                is_walked[arc.index()] = true;
                arc = clockwise_next[arc.rev().index()];
            }
        }
        sizes.retain(|size| size.edges > 0);
        sizes
    }

    /// Returns the graph of `edges` alone, numbered by their position, which must be distinct
    /// edges of the graph and no self-loops.
    fn part(&self, edges: &[EdgeId]) -> Result<Graph, Violation> {
        let mut is_listed = vec![false; self.graph.edge_count() as usize];
        let mut part_ends = Vec::with_capacity(edges.len());
        for &edge in edges {
            let is_listed = is_listed.get_mut(edge.index()).ok_or(Violation::UnknownEdge { edge })?;
            if *is_listed {
                return Err(Violation::RepeatedEdge { edge });
            }
            *is_listed = true;
            let [first, second] = self.graph.ends(edge);
            if first == second {
                return Err(Violation::SelfLoop { edge });
            }
            part_ends.push([first, second]);
        }
        Ok(Graph::from_ends(self.graph.node_count(), part_ends))
    }
}

/// How many of each a component of the graph has.
struct ComponentSize {
    /// One of the component's nodes.
    node: NodeId,
    nodes: u64,
    edges: u64,
    /// The closed walks round its faces.
    boundaries: u64,
}

impl ComponentSize {
    fn empty(node: NodeId) -> Self {
        Self {
            node,
            nodes: 0,
            edges: 0,
            boundaries: 0,
        }
    }
}

/// Returns the branch nodes of `part`, whose other nodes must have degree two or zero, if they
/// have the number and degree of the nodes of `kuratowski_graph`.
fn branch_nodes(part: &Graph, kuratowski_graph: KuratowskiGraph) -> Result<Vec<NodeId>, Violation> {
    let (branch_count, branch_degree) = match kuratowski_graph {
        KuratowskiGraph::K5 => (5, 4),
        KuratowskiGraph::K33 => (6, 3),
    };
    let mut branch_nodes = Vec::new();
    for node in (0..part.node_count()).map(NodeId::new) {
        let degree = part.arcs(node).len();
        if degree == branch_degree {
            branch_nodes.push(node);
        } else if degree != 0 && degree != 2 {
            return Err(Violation::Degree { node, degree });
        }
    }
    if branch_nodes.len() != branch_count {
        return Err(Violation::BranchCount {
            expected: branch_count,
            found: branch_nodes.len(),
        });
    }
    Ok(branch_nodes)
}

/// Follows `arc` and the only way on through each node of degree two, marking the edges in
/// `is_used`, and returns the branch node at the end.
fn follow_path(part: &Graph, arc: ArcId, is_used: &mut [bool]) -> NodeId {
    let mut arc = arc;
    loop {
        is_used[arc.edge().index()] = true;
        let node = part.head(arc);
        let &[first, second] = part.arcs(node) else {
            return node;
        };
        arc = if first == arc.rev() { second } else { first };
    }
}

/// Confirms that every path of `joined` runs between the branch nodes joined to the first of
/// `branch_nodes`, which are three, and the other three.
fn check_sides(branch_nodes: &[NodeId], joined: &BTreeSet<[NodeId; 2]>) -> Result<(), Violation> {
    let is_opposite_first = |node: NodeId| joined.contains(&[branch_nodes[0], node]);
    match joined
        .iter()
        .find(|[first, second]| is_opposite_first(*first) == is_opposite_first(*second))
    {
        Some(&[first, second]) => Err(Violation::SameSide { first, second }),
        None => Ok(()),
    }
}

/// The reason a claimed embedding or subdivision is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The rotation has `entries` entries for a graph with `arcs` arcs.
    EntryCount { arcs: usize, entries: usize },
    /// The graph has no such arc.
    UnknownArc { arc: ArcId },
    /// The rotation holds the arc twice.
    RepeatedArc { arc: ArcId },
    /// The rotation holds the arc among those that leave `node`, and it leaves another one.
    MisplacedArc { arc: ArcId, node: NodeId },
    /// The component of `node` does not meet Euler's formula, so the drawing has crossings.
    NotPlane {
        node: NodeId,
        nodes: u64,
        edges: u64,
        faces: u64,
    },
    /// The drawing has `actual` faces.
    FaceCount { claimed: u32, actual: u64 },
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// The subdivision lists the edge twice.
    RepeatedEdge { edge: EdgeId },
    /// The subdivision holds a self-loop.
    SelfLoop { edge: EdgeId },
    /// The degree of `node` in the subdivision is neither two nor that of a branch node.
    Degree { node: NodeId, degree: usize },
    /// The subdivision has the wrong number of branch nodes.
    BranchCount { expected: usize, found: usize },
    /// A path from the branch node `node` leads back to it.
    ClosedPath { node: NodeId },
    /// Two paths join the same branch nodes.
    RepeatedPath { first: NodeId, second: NodeId },
    /// The edge is on no path between branch nodes.
    StrayEdge { edge: EdgeId },
    /// A path joins two branch nodes that K3,3 would have on one side.
    SameSide { first: NodeId, second: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { arcs, entries } => {
                write!(formatter, "the rotation has {entries} entries for {arcs} arcs")
            }
            Self::UnknownArc { arc } => write!(formatter, "the graph has no arc {}", arc.index()),
            Self::RepeatedArc { arc } => write!(formatter, "arc {} is in the rotation twice", arc.index()),
            Self::MisplacedArc { arc, node } => {
                write!(formatter, "arc {} does not leave node {}", arc.index(), node.index())
            }
            Self::NotPlane {
                node,
                nodes,
                edges,
                faces,
            } => write!(
                formatter,
                "the component of node {} has {nodes} nodes, {edges} edges and {faces} faces, which breaks Euler's formula",
                node.index()
            ),
            Self::FaceCount { claimed, actual } => {
                write!(formatter, "the drawing has {actual} faces, not {claimed}")
            }
            Self::UnknownEdge { edge } => write!(formatter, "the graph has no edge {}", edge.index()),
            Self::RepeatedEdge { edge } => write!(formatter, "edge {} is in the subdivision twice", edge.index()),
            Self::SelfLoop { edge } => write!(formatter, "edge {} is a self-loop", edge.index()),
            Self::Degree { node, degree } => {
                write!(
                    formatter,
                    "node {} has degree {degree} in the subdivision",
                    node.index()
                )
            }
            Self::BranchCount { expected, found } => {
                write!(formatter, "the subdivision has {found} branch nodes, not {expected}")
            }
            Self::ClosedPath { node } => {
                write!(formatter, "a path from branch node {} leads back to it", node.index())
            }
            Self::RepeatedPath { first, second } => write!(
                formatter,
                "two paths join branch nodes {} and {}",
                first.index(),
                second.index()
            ),
            Self::StrayEdge { edge } => {
                write!(formatter, "edge {} is on no path between branch nodes", edge.index())
            }
            Self::SameSide { first, second } => write!(
                formatter,
                "a path joins branch nodes {} and {}, which are on one side",
                first.index(),
                second.index()
            ),
        }
    }
}

impl Error for Violation {}
