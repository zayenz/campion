//! The Dulmage-Mendelsohn decomposition of a bipartite graph.
//!
//! The decomposition splits the nodes of a graph, divided by [`Sides`], by what every
//! maximum matching must do with them, and so tells which edges some maximum matching
//! contains. An alldifferent or GCC propagator removes the values whose edges no maximum
//! matching contains.
//!
//! Take any maximum matching. The coarse decomposition puts each node in one [`Part`]:
//!
//! - [`Part::OverDetermined`] holds the nodes that an alternating path from a free left
//!   node reaches. It has more left nodes than right ones.
//! - [`Part::UnderDetermined`] holds the nodes that an alternating path from a free right
//!   node reaches. It has more right nodes than left ones.
//! - [`Part::Square`] holds the rest, which the matching pairs among themselves.
//!
//! The names read the left nodes as the rows of a sparse matrix, or equations, and the
//! right nodes as its columns, or unknowns. The fine decomposition splits the square part
//! into blocks, the strongly connected components of the graph that runs every edge from
//! left to right and every matched edge back as well. Each block has a perfect matching.
//!
//! An edge lies in some maximum matching exactly when it is matched, or both its ends lie
//! in the over-determined part, or both lie in the under-determined part, or both lie in
//! one block. Self-loops are inert, so they lie in none, and parallel edges are judged one
//! by one. The decomposition depends on the graph alone, never on which maximum matching
//! it starts from.
//!
//! ```
//! use campion_graph::dulmage_mendelsohn::{Part, decompose};
//! use campion_graph::{Graph, Sides};
//!
//! // Left node 0 can only take right node 2, so left node 1 must take right node 3.
//! let graph = Graph::from_edges(4, &[0, 1, 1], &[2, 2, 3])?;
//! let sides = Sides::new(&graph, vec![false, false, true, true])?;
//!
//! let decomposition = decompose(&graph, &sides)?;
//!
//! assert_eq!(decomposition.parts, [Part::Square; 4]);
//! assert_eq!(decomposition.blocks, [Some(0), Some(1), Some(0), Some(1)]);
//! assert_eq!(decomposition.in_some_maximum_matching, [true, false, true]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`decompose`] finds a maximum matching first, and [`decompose_from`] takes the mates of
//! one, such as a [`MatchingWorkspace`](crate::matching::MatchingWorkspace) holds. Both
//! take O(n + m) time beyond the matching, for n nodes and m edges.
//!
//! - A. L. Dulmage and N. S. Mendelsohn, Coverings of bipartite graphs, Canadian Journal
//!   of Mathematics 10, 1958.
//! - A. Pothen and C.-J. Fan, Computing the block triangular form of a sparse matrix, ACM
//!   Transactions on Mathematical Software 16(4), 1990.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::matching::maximum_bipartite_matching;
use crate::scc::strongly_connected_components;
use crate::{ArcId, Digraph, EdgeId, Graph, NodeId, Sides, SidesError, View};

/// The coarse part of a node, as the [module documentation](self) describes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// Reached by an alternating path from a free left node.
    OverDetermined,
    /// Reached by an alternating path from a free right node.
    UnderDetermined,
    /// Perfectly matched within the part, by every maximum matching.
    Square,
}

/// The Dulmage-Mendelsohn decomposition of a bipartite graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Decomposition {
    /// Each node's coarse part, indexed by [`NodeId`].
    pub parts: Vec<Part>,
    /// Each node's block of the square part, indexed by [`NodeId`], or `None` outside
    /// it. Blocks are numbered from zero in the order of their lowest node.
    pub blocks: Vec<Option<u32>>,
    /// The number of blocks.
    pub block_count: u32,
    /// Per edge, indexed by [`EdgeId`], whether some maximum matching contains it.
    pub in_some_maximum_matching: Vec<bool>,
}

/// The reason [`decompose_from`] refuses its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecompositionError {
    /// The sides do not fit the graph.
    Sides(SidesError),
    /// There is not exactly one mate per node.
    MateCount { nodes: u32, mates: usize },
    /// The mate of `node` is no arc of the graph that leaves it along an edge to another
    /// node whose mate is the same edge. This is the lowest such node.
    InvalidMate { node: NodeId },
    /// An alternating path joins the free nodes `left` and `right`, so the matching is
    /// not maximum.
    NotMaximum { left: NodeId, right: NodeId },
}

impl From<SidesError> for DecompositionError {
    fn from(error: SidesError) -> Self {
        Self::Sides(error)
    }
}

impl Display for DecompositionError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Sides(error) => error.fmt(formatter),
            Self::MateCount { nodes, mates } => write!(formatter, "{mates} mates do not match {nodes} nodes"),
            Self::InvalidMate { node } => write!(formatter, "node {} has an invalid mate", node.index()),
            Self::NotMaximum { left, right } => write!(
                formatter,
                "an augmenting path joins nodes {} and {}, so the matching is not maximum",
                left.index(),
                right.index()
            ),
        }
    }
}

impl Error for DecompositionError {}

/// Finds the Dulmage-Mendelsohn decomposition of `graph`, as the
/// [module documentation](self) describes. `sides` must fit `graph`, and [`SidesError`]
/// says how it does not.
pub fn decompose(graph: &Graph, sides: &Sides) -> Result<Decomposition, SidesError> {
    let matching = maximum_bipartite_matching(graph, sides)?;
    Ok(decompose_maximum(graph, sides, &matching.mates).expect("a matching from Hopcroft-Karp is maximum"))
}

/// Finds the Dulmage-Mendelsohn decomposition of `graph` from the maximum matching that
/// `mates` describes: per node, the arc leaving it along its matched edge, or `None` if it
/// is free. The result is the same for every maximum matching.
///
/// ```
/// use campion_graph::dulmage_mendelsohn::{DecompositionError, decompose_from};
/// use campion_graph::{ArcId, Graph, NodeId, Sides};
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let sides = Sides::new(&path, vec![false, true, false])?;
///
/// let middle_free = [None, None, None];
/// let error = decompose_from(&path, &sides, &middle_free).unwrap_err();
/// assert_eq!(error, DecompositionError::NotMaximum { left: NodeId::new(2), right: NodeId::new(1) });
///
/// let first_matched = [Some(ArcId::new(0)), Some(ArcId::new(1)), None];
/// let decomposition = decompose_from(&path, &sides, &first_matched)?;
/// assert_eq!(decomposition.in_some_maximum_matching, [true, true]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn decompose_from(
    graph: &Graph,
    sides: &Sides,
    mates: &[Option<ArcId>],
) -> Result<Decomposition, DecompositionError> {
    sides.confirm_fits(graph, View::ALL)?;
    confirm_matching(graph, mates)?;
    decompose_maximum(graph, sides, mates)
}

/// Decomposes `graph` from a valid matching, which this confirms is maximum.
fn decompose_maximum(
    graph: &Graph,
    sides: &Sides,
    mates: &[Option<ArcId>],
) -> Result<Decomposition, DecompositionError> {
    let mut parts = vec![Part::Square; graph.node_count() as usize];
    let free_nodes_on = |right: bool| {
        (0..graph.node_count())
            .map(NodeId::new)
            .filter(move |&node| mates[node.index()].is_none() && sides.is_right(node) == right)
    };
    mark_alternating_reach(graph, mates, free_nodes_on(false), Part::OverDetermined, &mut parts)
        .map_err(|[left, right]| DecompositionError::NotMaximum { left, right })?;
    mark_alternating_reach(graph, mates, free_nodes_on(true), Part::UnderDetermined, &mut parts)
        .map_err(|[right, left]| DecompositionError::NotMaximum { left, right })?;
    let (blocks, block_count) = square_blocks(graph, sides, mates, &parts);
    let in_some_maximum_matching = (0..graph.edge_count())
        .map(|edge| is_in_some_maximum_matching(graph, mates, &parts, &blocks, EdgeId::new(edge)))
        .collect();
    Ok(Decomposition {
        parts,
        blocks,
        block_count,
        in_some_maximum_matching,
    })
}

/// Confirms that `mates` pairs nodes along edges of `graph`, both ends agreeing.
fn confirm_matching(graph: &Graph, mates: &[Option<ArcId>]) -> Result<(), DecompositionError> {
    if mates.len() != graph.node_count() as usize {
        return Err(DecompositionError::MateCount {
            nodes: graph.node_count(),
            mates: mates.len(),
        });
    }
    let arc_count = 2 * graph.edge_count() as usize;
    let is_valid_mate = |node: NodeId, arc: ArcId| {
        if arc.index() >= arc_count || graph.head(arc.rev()) != node {
            return false;
        }
        let head = graph.head(arc);
        head != node && mates[head.index()] == Some(arc.rev())
    };
    let invalid = (0..graph.node_count())
        .map(NodeId::new)
        .find(|&node| mates[node.index()].is_some_and(|arc| !is_valid_mate(node, arc)));
    match invalid {
        Some(node) => Err(DecompositionError::InvalidMate { node }),
        None => Ok(()),
    }
}

/// Marks as `part` every node that an alternating path from `roots`, free nodes of one
/// side, reaches. Such a path leaves that side along unmatched edges and returns along
/// matched ones. If it reaches a free node of the other side, this returns the root and
/// that node, the ends of an augmenting path, and the marks are incomplete.
fn mark_alternating_reach(
    graph: &Graph,
    mates: &[Option<ArcId>],
    roots: impl Iterator<Item = NodeId>,
    part: Part,
    parts: &mut [Part],
) -> Result<(), [NodeId; 2]> {
    let mut queue: Vec<(NodeId, NodeId)> = Vec::new();
    for root in roots {
        parts[root.index()] = part;
        queue.push((root, root));
    }
    while let Some((root, node)) = queue.pop() {
        for &arc in graph.arcs(node) {
            let neighbour = graph.head(arc);
            if neighbour == node || parts[neighbour.index()] == part {
                continue;
            }
            let Some(back) = mates[neighbour.index()] else {
                return Err([root, neighbour]);
            };
            let mate = graph.head(back);
            parts[neighbour.index()] = part;
            parts[mate.index()] = part;
            queue.push((root, mate));
        }
    }
    Ok(())
}

/// Labels the blocks of the square part, numbered in the order of their lowest node, and
/// returns them with their number.
fn square_blocks(graph: &Graph, sides: &Sides, mates: &[Option<ArcId>], parts: &[Part]) -> (Vec<Option<u32>>, u32) {
    let (mut sources, mut targets) = (Vec::new(), Vec::new());
    for (position, &[first, second]) in graph.edges().iter().enumerate() {
        let is_square = |node: NodeId| parts[node.index()] == Part::Square;
        if first == second || !is_square(first) || !is_square(second) {
            continue;
        }
        let [left, right] = if sides.is_right(first) {
            [second, first]
        } else {
            [first, second]
        };
        sources.push(left.index() as u32);
        targets.push(right.index() as u32);
        if is_matched(mates, left, EdgeId::new(position as u32)) {
            sources.push(right.index() as u32);
            targets.push(left.index() as u32);
        }
    }
    let oriented = Digraph::from_edges(graph.node_count(), &sources, &targets)
        .expect("the oriented edges join nodes of the graph");
    let components = strongly_connected_components(&oriented);

    let mut block_of_component: Vec<Option<u32>> = vec![None; components.count as usize];
    let mut block_count = 0;
    let blocks = (0..graph.node_count() as usize)
        .map(|node| {
            if parts[node] != Part::Square {
                return None;
            }
            let block = block_of_component[components.labels[node] as usize].get_or_insert_with(|| {
                block_count += 1;
                block_count - 1
            });
            Some(*block)
        })
        .collect();
    (blocks, block_count)
}

fn is_in_some_maximum_matching(
    graph: &Graph,
    mates: &[Option<ArcId>],
    parts: &[Part],
    blocks: &[Option<u32>],
    edge: EdgeId,
) -> bool {
    let [first, second] = graph.ends(edge);
    if first == second {
        return false;
    }
    if is_matched(mates, first, edge) {
        return true;
    }
    match (parts[first.index()], parts[second.index()]) {
        (Part::OverDetermined, Part::OverDetermined) | (Part::UnderDetermined, Part::UnderDetermined) => true,
        (Part::Square, Part::Square) => blocks[first.index()] == blocks[second.index()],
        _ => false,
    }
}

fn is_matched(mates: &[Option<ArcId>], end: NodeId, edge: EdgeId) -> bool {
    mates[end.index()].is_some_and(|arc| arc.edge() == edge)
}
