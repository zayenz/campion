use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::SolutionChecker;

use crate::{EdgeId, Graph, NodeId, View, ViewError};

/// A graph, which is the model that a claimed matching is checked against. It
/// needs no [`Sides`](crate::Sides), so it serves general graphs too.
///
/// The adapter in `runner` has an owned instance type of its own, because a runner
/// instance cannot borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Graph,
    view: View<'a>,
}

impl<'a> Instance<'a> {
    pub fn new(graph: &'a Graph) -> Self {
        Self { graph, view: View::ALL }
    }

    /// Checks claims against what `view` shows of `graph`: a matching uses no hidden
    /// edge, and a cover need not cover one.
    pub fn in_view(graph: &'a Graph, view: View<'a>) -> Result<Self, ViewError> {
        view.confirm_fits(graph.node_count(), graph.edge_count())?;
        Ok(Self { graph, view })
    }

    /// Proves that `edges` is a maximum matching, with `cover` as the certificate.
    ///
    /// The nodes of `cover` must be distinct, must hold an end of every visible edge
    /// other than a self-loop, and must be as many as `edges`. Each matched
    /// edge then needs a cover node of its own, and any matching has to fit the
    /// same way, so none is larger. This holds on any graph, but only a bipartite
    /// graph always has such a cover.
    pub fn check_cover(&self, edges: &[EdgeId], cover: &[NodeId]) -> Result<(), Violation> {
        self.confirm_matching(edges)?;
        let is_covered = self.marks_of(cover)?;
        self.confirm_covers_every_edge(&is_covered)?;
        if cover.len() != edges.len() {
            return Err(Violation::CoverSize {
                cover: cover.len(),
                matching: edges.len(),
            });
        }
        Ok(())
    }

    /// Confirms that `edges` are known edges that share no node. This also
    /// refuses a repeated edge, which shares its own ends.
    fn confirm_matching(&self, edges: &[EdgeId]) -> Result<(), Violation> {
        let mut is_used = vec![false; self.graph.node_count() as usize];
        for &edge in edges {
            let [first, second] = *self
                .graph
                .edges()
                .get(edge.index())
                .ok_or(Violation::UnknownEdge { edge })?;
            if first == second {
                return Err(Violation::SelfLoop { edge });
            }
            if !self.view.shows_edge(edge, [first, second]) {
                return Err(Violation::HiddenEdge { edge });
            }
            for node in [first, second] {
                if is_used[node.index()] {
                    return Err(Violation::SharedNode { node });
                }
                is_used[node.index()] = true;
            }
        }
        Ok(())
    }

    /// Returns a flag per node for the nodes of `cover`, if they are known and
    /// distinct.
    fn marks_of(&self, cover: &[NodeId]) -> Result<Vec<bool>, Violation> {
        let mut is_covered = vec![false; self.graph.node_count() as usize];
        for &node in cover {
            let mark = is_covered
                .get_mut(node.index())
                .ok_or(Violation::UnknownNode { node })?;
            if *mark {
                return Err(Violation::RepeatedNode { node });
            }
            *mark = true;
        }
        Ok(is_covered)
    }

    fn confirm_covers_every_edge(&self, is_covered: &[bool]) -> Result<(), Violation> {
        let is_uncovered = |(position, &[first, second]): (usize, &[NodeId; 2])| {
            first != second
                && !is_covered[first.index()]
                && !is_covered[second.index()]
                && self.view.shows_edge(EdgeId::new(position as u32), [first, second])
        };
        match self.graph.edges().iter().enumerate().position(is_uncovered) {
            Some(position) => Err(Violation::UncoveredEdge {
                edge: EdgeId::new(position as u32),
            }),
            None => Ok(()),
        }
    }
}

/// Decides whether a claimed set of edges is a matching, and returns its size as
/// the cost. This does not prove the matching maximum, and
/// [`Instance::check_cover`] is the check that does.
impl SolutionChecker for Instance<'_> {
    type Cost = i64;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn recompute_cost(&self, matching: &Vec<EdgeId>) -> Result<i64, Violation> {
        self.confirm_matching(matching)?;
        Ok(matching.len() as i64)
    }
}

/// The reason a set of edges is not a matching of an [`Instance`], or a set of
/// nodes does not prove it maximum.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// The edge is a self-loop, which is inert and never matched.
    SelfLoop { edge: EdgeId },
    /// The view hides the edge, or one of its ends.
    HiddenEdge { edge: EdgeId },
    /// Two claimed edges meet at this node, or one edge is claimed twice.
    SharedNode { node: NodeId },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// The cover holds this node twice.
    RepeatedNode { node: NodeId },
    /// The cover holds neither end of this edge.
    UncoveredEdge { edge: EdgeId },
    /// The cover and the matching differ in size.
    CoverSize { cover: usize, matching: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::SelfLoop { edge } => write!(formatter, "edge {} is a self-loop", edge.index()),
            Self::HiddenEdge { edge } => write!(formatter, "edge {} is hidden", edge.index()),
            Self::SharedNode { node } => write!(formatter, "two matched edges meet at node {}", node.index()),
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "the cover repeats node {}", node.index()),
            Self::UncoveredEdge { edge } => write!(formatter, "the cover misses edge {}", edge.index()),
            Self::CoverSize { cover, matching } => {
                write!(
                    formatter,
                    "a cover of {cover} nodes does not fit a matching of {matching} edges"
                )
            }
        }
    }
}

impl Error for Violation {}
