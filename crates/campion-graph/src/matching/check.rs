use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use crate::{EdgeId, Graph, NodeId, UnionFind, View, ViewError};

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
    /// edge, a cover need not cover one, and a barrier counts only what is visible.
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

    /// Proves that `edges` is a maximum matching, with `barrier` as the certificate.
    ///
    /// The nodes of `barrier` must be distinct. Removing them leaves some odd
    /// components, and a matching leaves a node of each one free, except for those
    /// that it joins to a barrier node. With n visible nodes, that bounds every matching
    /// at (n + barrier size - odd components) / 2 edges, the Tutte-Berge formula, and
    /// `edges` must reach the bound. Unlike a cover, such a set exists on every graph.
    ///
    /// A hidden node in `barrier` only loosens the bound, so it proves nothing false.
    pub fn check_barrier(&self, edges: &[EdgeId], barrier: &[NodeId]) -> Result<(), Violation> {
        self.confirm_matching(edges)?;
        let is_in_barrier = self.marks_of(barrier)?;
        let bound = self.matching_bound(&is_in_barrier, barrier.len());
        if edges.len() != bound {
            return Err(Violation::BarrierBound {
                bound,
                matching: edges.len(),
            });
        }
        Ok(())
    }

    /// Proves that no matching covers every visible node, with `barrier` as the
    /// certificate. The bound of [`check_barrier`](Self::check_barrier) must fall short of
    /// half the visible nodes, which is Tutte's condition, so this needs no matching.
    pub fn check_no_perfect_matching(&self, barrier: &[NodeId]) -> Result<(), Violation> {
        let is_in_barrier = self.marks_of(barrier)?;
        let bound = self.matching_bound(&is_in_barrier, barrier.len());
        let nodes = self.visible_nodes();
        if 2 * bound >= nodes {
            return Err(Violation::BarrierAllowsPerfect { bound, nodes });
        }
        Ok(())
    }

    /// Proves that no matching covers every node of `set`, a Hall set: its nodes must be
    /// known, distinct and visible, with fewer visible neighbours than members. A matching
    /// that covered the set would give each member a mate of its own among those
    /// neighbours. A self-loop gives no neighbour, because it is never matched. The
    /// members need not share a side, so this needs no [`Sides`](crate::Sides).
    pub fn check_hall_set(&self, set: &[NodeId]) -> Result<(), Violation> {
        let is_member = self.marks_of(set)?;
        if let Some(&node) = set.iter().find(|&&node| !self.view.shows_node(node)) {
            return Err(Violation::HiddenNode { node });
        }
        let neighbours = self.neighbour_count(&is_member);
        if neighbours >= set.len() {
            return Err(Violation::EnoughNeighbours {
                neighbours,
                nodes: set.len(),
            });
        }
        Ok(())
    }

    /// Counts the nodes that a visible edge other than a self-loop joins to a member.
    fn neighbour_count(&self, is_member: &[bool]) -> usize {
        let mut is_neighbour = vec![false; is_member.len()];
        for (position, &[first, second]) in self.graph.edges().iter().enumerate() {
            if first == second || !self.view.shows_edge(EdgeId::new(position as u32), [first, second]) {
                continue;
            }
            is_neighbour[second.index()] |= is_member[first.index()];
            is_neighbour[first.index()] |= is_member[second.index()];
        }
        is_neighbour.iter().filter(|&&flag| flag).count()
    }

    /// Returns the Tutte-Berge bound of a barrier of `barrier_size` nodes. There are at
    /// most as many odd components as visible nodes, so the subtraction cannot underflow.
    fn matching_bound(&self, is_in_barrier: &[bool], barrier_size: usize) -> usize {
        (self.visible_nodes() + barrier_size - self.odd_components(is_in_barrier)) / 2
    }

    fn visible_nodes(&self) -> usize {
        let is_visible = |&node: &NodeId| self.view.shows_node(node);
        (0..self.graph.node_count()).map(NodeId::new).filter(is_visible).count()
    }

    /// Counts the components with an odd number of nodes among the visible nodes
    /// outside the barrier.
    fn odd_components(&self, is_in_barrier: &[bool]) -> usize {
        let mut components = UnionFind::new(self.graph.node_count());
        for (position, &[first, second]) in self.graph.edges().iter().enumerate() {
            let is_kept = !is_in_barrier[first.index()]
                && !is_in_barrier[second.index()]
                && self.view.shows_edge(EdgeId::new(position as u32), [first, second]);
            if is_kept {
                components.union(first, second);
            }
        }

        let mut sizes = vec![0_u32; self.graph.node_count() as usize];
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            if self.view.shows_node(node) && !is_in_barrier[node.index()] {
                sizes[components.find(node).index()] += 1;
            }
        }
        sizes.iter().filter(|&&size| size % 2 == 1).count()
    }

    /// Confirms that `edges` are known edges that share no node. This also
    /// refuses a repeated edge, which shares its own ends.
    pub(super) fn confirm_matching(&self, edges: &[EdgeId]) -> Result<(), Violation> {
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

    /// Returns a flag per node for `nodes`, if they are known and distinct.
    fn marks_of(&self, nodes: &[NodeId]) -> Result<Vec<bool>, Violation> {
        let mut is_marked = vec![false; self.graph.node_count() as usize];
        for &node in nodes {
            let mark = is_marked.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if *mark {
                return Err(Violation::RepeatedNode { node });
            }
            *mark = true;
        }
        Ok(is_marked)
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
/// [`Instance::check_cover`] and [`Instance::check_barrier`] are the checks that do.
impl SolutionChecker for Instance<'_> {
    type Cost = i64;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn recompute_cost(&self, matching: &Vec<EdgeId>) -> Result<i64, Violation> {
        self.confirm_matching(matching)?;
        Ok(matching.len() as i64)
    }
}

/// The reason a set of edges is not a matching of an [`Instance`] or a
/// [`WeightedInstance`](super::WeightedInstance), or a certificate of it fails its check.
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
    /// The cover, the barrier, a blossom or a Hall set holds this node twice.
    RepeatedNode { node: NodeId },
    /// The view hides this node of a Hall set.
    HiddenNode { node: NodeId },
    /// The cover holds neither end of this edge.
    UncoveredEdge { edge: EdgeId },
    /// The Hall set of this many `nodes` has this many visible `neighbours`, which is
    /// not fewer.
    EnoughNeighbours { neighbours: usize, nodes: usize },
    /// The cover and the matching differ in size.
    CoverSize { cover: usize, matching: usize },
    /// The barrier bounds matchings at `bound` edges, which is not the matching's size.
    BarrierBound { bound: usize, matching: usize },
    /// The barrier bounds matchings at `bound` edges, which is enough to cover `nodes`.
    BarrierAllowsPerfect { bound: usize, nodes: usize },
    /// The matching of this many edges leaves some of these `nodes` free.
    NotPerfect { matching: usize, nodes: usize },
    /// The weight of this claimed edge is infinite, so the edge is absent.
    ForbiddenEdge { edge: EdgeId },
    /// The weights of the claimed edges have no total that the cost type can hold.
    TotalRange,
    /// There is not exactly one node dual per node.
    NodeDualCount { expected: u32, duals: usize },
    /// The dual of this node is invalid or infinite.
    NodeDualRange { node: NodeId },
    /// The dual of this node is negative, which maximum weight does not allow.
    NegativeNodeDual { node: NodeId },
    /// The dual of the blossom at this position is invalid or infinite.
    BlossomDualRange { blossom: usize },
    /// The dual of the blossom at this position is negative.
    NegativeBlossomDual { blossom: usize },
    /// The blossom at this position does not have an odd number of nodes, at least 3.
    BlossomSize { blossom: usize, nodes: usize },
    /// The blossoms at these positions neither are disjoint nor nest strictly.
    NotLaminar { first: usize, second: usize },
    /// The duals of this edge are too large for its slack to be computed.
    SlackRange { edge: EdgeId },
    /// The duals of this edge add up to less than its weight.
    NegativeSlack { edge: EdgeId },
    /// The duals of this matched edge do not add up to its weight.
    SlackOnMatched { edge: EdgeId },
    /// The dual of this free node is not the value its mode requires.
    FreeNodeDual { node: NodeId },
    /// The blossom at this position has a positive dual but too few matched edges.
    NotFull { blossom: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::SelfLoop { edge } => write!(formatter, "edge {} is a self-loop", edge.index()),
            Self::HiddenEdge { edge } => write!(formatter, "edge {} is hidden", edge.index()),
            Self::SharedNode { node } => write!(formatter, "two matched edges meet at node {}", node.index()),
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::RepeatedNode { node } => {
                write!(
                    formatter,
                    "a cover, barrier, blossom or Hall set repeats node {}",
                    node.index()
                )
            }
            Self::HiddenNode { node } => write!(formatter, "node {} of the Hall set is hidden", node.index()),
            Self::UncoveredEdge { edge } => write!(formatter, "the cover misses edge {}", edge.index()),
            Self::EnoughNeighbours { neighbours, nodes } => {
                write!(formatter, "a Hall set of {nodes} nodes has {neighbours} neighbours")
            }
            Self::CoverSize { cover, matching } => {
                write!(
                    formatter,
                    "a cover of {cover} nodes does not fit a matching of {matching} edges"
                )
            }
            Self::BarrierBound { bound, matching } => {
                write!(
                    formatter,
                    "a barrier bounding matchings at {bound} edges does not fit a matching of {matching} edges"
                )
            }
            Self::BarrierAllowsPerfect { bound, nodes } => {
                write!(
                    formatter,
                    "a barrier bounding matchings at {bound} edges does not rule out covering {nodes} nodes"
                )
            }
            Self::NotPerfect { matching, nodes } => {
                write!(formatter, "a matching of {matching} edges does not cover {nodes} nodes")
            }
            Self::ForbiddenEdge { edge } => write!(formatter, "edge {} has an infinite weight", edge.index()),
            Self::TotalRange => write!(formatter, "the total weight overflows the cost type"),
            Self::NodeDualCount { expected, duals } => {
                write!(formatter, "{duals} node duals do not match {expected} nodes")
            }
            Self::NodeDualRange { node } => write!(formatter, "the dual of node {} is out of range", node.index()),
            Self::NegativeNodeDual { node } => write!(formatter, "the dual of node {} is negative", node.index()),
            Self::BlossomDualRange { blossom } => write!(formatter, "the dual of blossom {blossom} is out of range"),
            Self::NegativeBlossomDual { blossom } => write!(formatter, "the dual of blossom {blossom} is negative"),
            Self::BlossomSize { blossom, nodes } => {
                write!(
                    formatter,
                    "blossom {blossom} has {nodes} nodes, not an odd number of at least 3"
                )
            }
            Self::NotLaminar { first, second } => {
                write!(formatter, "blossoms {first} and {second} are not laminar")
            }
            Self::SlackRange { edge } => write!(formatter, "the slack of edge {} is out of range", edge.index()),
            Self::NegativeSlack { edge } => {
                write!(
                    formatter,
                    "the duals of edge {} add up to less than its weight",
                    edge.index()
                )
            }
            Self::SlackOnMatched { edge } => {
                write!(
                    formatter,
                    "the duals of matched edge {} do not add up to its weight",
                    edge.index()
                )
            }
            Self::FreeNodeDual { node } => {
                write!(formatter, "the free node {} has the wrong dual", node.index())
            }
            Self::NotFull { blossom } => write!(formatter, "blossom {blossom} has a positive dual but is not full"),
        }
    }
}

impl Error for Violation {}
