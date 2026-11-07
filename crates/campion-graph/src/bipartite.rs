use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::traversal::{Parent, bfs_forest};
use crate::{ArcId, EdgeId, Graph, NodeId, View, ViewError};

/// A split of a graph's nodes into a left and a right side, with no edge inside
/// either side.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sides {
    is_right: Vec<bool>,
}

impl Sides {
    /// Checks a split given as one flag per node, `true` for the right side,
    /// against every edge of `graph`. Self-loops are inert and never count as
    /// an edge inside a side.
    pub fn new(graph: &Graph, is_right: Vec<bool>) -> Result<Self, SidesError> {
        Self::in_view(graph, View::ALL, is_right)
    }

    /// Checks a split as [`Sides::new`] does, against the edges of `graph` that
    /// `view` shows. A view can be bipartite when its graph is not, and such a split
    /// then fits only views that hide the same edges.
    pub fn in_view(graph: &Graph, view: View<'_>, is_right: Vec<bool>) -> Result<Self, SidesError> {
        let sides = Self { is_right };
        sides.confirm_fits(graph, view)?;
        Ok(sides)
    }

    /// Confirms that this split and `view` are valid for `graph`, as
    /// [`Sides::in_view`] requires. A split checked against one graph or view says
    /// nothing about another.
    pub(crate) fn confirm_fits(&self, graph: &Graph, view: View<'_>) -> Result<(), SidesError> {
        if self.is_right.len() != graph.node_count() as usize {
            return Err(SidesError::NodeCount {
                nodes: graph.node_count(),
                flags: self.is_right.len(),
            });
        }
        view.confirm_fits(graph.node_count(), graph.edge_count())?;
        match first_edge_inside_a_side(graph, view, &self.is_right) {
            Some(edge) => Err(SidesError::EdgeInsideSide { edge }),
            None => Ok(()),
        }
    }

    /// Returns whether `node` is on the right side.
    ///
    /// Panics if the graph has no such node.
    pub fn is_right(&self, node: NodeId) -> bool {
        self.is_right[node.index()]
    }

    /// Replaces this split with `is_right`, checked against `graph` as
    /// [`Sides::new`] checks it, reusing this split's buffer. On an error the split
    /// is left empty, so it fits only a graph with no nodes.
    pub fn replace(&mut self, graph: &Graph, is_right: &[bool]) -> Result<(), SidesError> {
        self.is_right.clear();
        self.is_right.extend_from_slice(is_right);
        let fits = self.confirm_fits(graph, View::ALL);
        if fits.is_err() {
            self.is_right.clear();
        }
        fits
    }
}

/// The reason a split is not valid [`Sides`] for a graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidesError {
    /// There is not exactly one flag per node.
    NodeCount { nodes: u32, flags: usize },
    /// Both ends of `edge` are on one side. This is the lowest such edge.
    EdgeInsideSide { edge: EdgeId },
    /// The view that the split was checked against does not fit the graph.
    View(ViewError),
}

impl From<ViewError> for SidesError {
    fn from(error: ViewError) -> Self {
        Self::View(error)
    }
}

impl Display for SidesError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeCount { nodes, flags } => write!(formatter, "{flags} side flags do not match {nodes} nodes"),
            Self::EdgeInsideSide { edge } => write!(formatter, "edge {} joins one side to itself", edge.index()),
            Self::View(error) => error.fmt(formatter),
        }
    }
}

impl Error for SidesError {}

/// A cycle of odd length, which proves a graph is not bipartite.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OddCycle {
    /// The cycle's arcs in walking order. Each arc starts where the one before
    /// it ends, and the last ends where the first starts. No node repeats.
    pub arcs: Vec<ArcId>,
}

impl Display for OddCycle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the graph has an odd cycle of {} edges", self.arcs.len())
    }
}

impl Error for OddCycle {}

/// Splits the nodes of `graph` into two sides, or returns an odd cycle if it
/// has one. The smallest node of each connected component goes on the left.
/// Self-loops are inert, so they neither count as odd cycles nor affect the
/// split.
pub fn two_colour(graph: &Graph) -> Result<Sides, OddCycle> {
    let forest = bfs_forest(graph);
    let is_right: Vec<bool> = forest
        .levels
        .iter()
        .map(|level| level.is_some_and(|level| level % 2 == 1))
        .collect();
    match first_edge_inside_a_side(graph, View::ALL, &is_right) {
        Some(edge) => Err(close_odd_cycle(graph, &forest.parents, edge)),
        None => Ok(Sides { is_right }),
    }
}

fn first_edge_inside_a_side(graph: &Graph, view: View<'_>, is_right: &[bool]) -> Option<EdgeId> {
    let position = graph
        .edges()
        .iter()
        .enumerate()
        .position(|(position, &[first, second])| {
            first != second
                && is_right[first.index()] == is_right[second.index()]
                && view.shows_edge(EdgeId::new(position as u32), [first, second])
        })?;
    Some(EdgeId::new(position as u32))
}

/// Closes `edge` into a cycle through the breadth-first forest. Its ends share
/// a side, and an edge spans at most one level, so they share a level. Climbing
/// from both in step therefore meets at their nearest common ancestor, which
/// leaves two disjoint tree paths of equal length, plus `edge`.
fn close_odd_cycle(graph: &Graph, parents: &[Option<Parent>], edge: EdgeId) -> OddCycle {
    let parent_of = |node: NodeId| parents[node.index()].expect("a node below a common ancestor has a parent");
    let [mut first, mut second] = graph.ends(edge);
    // Collected from `edge` outwards, so the walk to `first` is backwards.
    let mut arcs = vec![ArcId::new(2 * edge.index() as u32)];
    let mut arcs_to_ancestor = Vec::new();
    while first != second {
        let (first_parent, second_parent) = (parent_of(first), parent_of(second));
        arcs.push(first_parent.arc);
        arcs_to_ancestor.push(second_parent.arc.rev());
        first = first_parent.node;
        second = second_parent.node;
    }
    arcs.reverse();
    arcs.append(&mut arcs_to_ancestor);
    OddCycle { arcs }
}
