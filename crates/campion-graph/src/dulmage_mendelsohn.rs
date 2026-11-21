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
//! one, such as a [`MatchingWorkspace`] holds. Both take O(n + m) time beyond the
//! matching, for n nodes and m edges.
//!
//! [`DecompositionWorkspace`] is their repeatable form, for a propagator that decomposes
//! its graph on every call. The graph stays fixed and a [`View`] hides the values that
//! domains have lost, and [`MatchingWorkspace::repair`] keeps the matching maximum on
//! what the view shows. Once warm, the workspace allocates nothing:
//!
//! ```
//! use campion_graph::dulmage_mendelsohn::{DecompositionWorkspace, Part};
//! use campion_graph::matching::MatchingWorkspace;
//! use campion_graph::{Graph, Mask, Sides, View};
//!
//! let graph = Graph::from_edges(4, &[0, 1, 1], &[2, 2, 3])?;
//! let sides = Sides::new(&graph, vec![false, false, true, true])?;
//! let mut matching = MatchingWorkspace::new();
//! let mut workspace = DecompositionWorkspace::new();
//!
//! matching.repair(&graph, &sides, View::ALL)?;
//! workspace.decompose_in(&graph, &sides, View::ALL, matching.mates())?;
//! assert_eq!(workspace.in_some_maximum_matching(), [Some(true), Some(false), Some(true)]);
//!
//! // Without right node 3, both left nodes compete for right node 2.
//! let mut shown = Mask::showing_all(graph.node_count());
//! shown.hide(3);
//! let view = View { nodes: Some(&shown), edges: None };
//! matching.repair(&graph, &sides, view)?;
//! workspace.decompose_in(&graph, &sides, view, matching.mates())?;
//!
//! let over = Some(Part::OverDetermined);
//! assert_eq!(workspace.parts(), [over, over, over, None]);
//! assert_eq!(workspace.blocks(), [None; 4]);
//! assert_eq!(workspace.in_some_maximum_matching(), [Some(true), Some(true), None]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! - A. L. Dulmage and N. S. Mendelsohn, Coverings of bipartite graphs, Canadian Journal
//!   of Mathematics 10, 1958.
//! - A. Pothen and C.-J. Fan, Computing the block triangular form of a sparse matrix, ACM
//!   Transactions on Mathematical Software 16(4), 1990.
//!
//! [`MatchingWorkspace`]: crate::matching::MatchingWorkspace
//! [`MatchingWorkspace::repair`]: crate::matching::MatchingWorkspace::repair

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::matching::{is_matchable, maximum_bipartite_matching};
use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError, View};

/// The discovery number of a node that the search for blocks has not reached.
const UNSET: u32 = u32::MAX;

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

/// The reason [`decompose_from`] or [`DecompositionWorkspace::decompose_in`] refuses its
/// input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecompositionError {
    /// The sides do not fit what the view shows of the graph, or the view does not fit
    /// the graph.
    Sides(SidesError),
    /// There is not exactly one mate per node.
    MateCount { nodes: u32, mates: usize },
    /// The mate of `node` is no arc of the graph that leaves it along a visible edge to
    /// another node whose mate is the same edge. This is the lowest such node.
    InvalidMate { node: NodeId },
    /// An alternating path of visible edges joins the free nodes `left` and `right`, so
    /// the matching is not maximum.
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
    Ok(decompose_from(graph, sides, &matching.mates).expect("a matching from Hopcroft-Karp is maximum"))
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
    let mut workspace = DecompositionWorkspace::new();
    workspace.decompose_in(graph, sides, View::ALL, mates)?;
    Ok(workspace.into_decomposition())
}

/// The Dulmage-Mendelsohn decomposition of what a [`View`] shows of a bipartite graph,
/// with the buffers that find it, reused between calls. The
/// [module documentation](self) has an example.
///
/// After [`decompose_in`](Self::decompose_in), the read methods answer for that call
/// until the next one. A hidden node has no part and no block, and a hidden edge, or one
/// with a hidden end, has no membership. Before the first call, and after a call that
/// fails, the workspace reads as an empty graph.
///
/// Once the workspace has decomposed a graph, a call on a graph with no more nodes and no
/// more edges allocates nothing, whatever the view and the shape of the graph.
#[derive(Debug, Clone, Default)]
pub struct DecompositionWorkspace {
    parts: Vec<Option<Part>>,
    /// Each node's block. While the blocks are being found, an entry holds a component
    /// of their search instead.
    blocks: Vec<Option<u32>>,
    block_count: u32,
    in_some_maximum_matching: Vec<Option<bool>>,
    /// The nodes that an alternating reach has still to leave, each with the free node
    /// its path starts from.
    reach_queue: Vec<(NodeId, NodeId)>,
    block_search: BlockSearch,
}

impl DecompositionWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Decomposes what `view` shows of `graph`, from the maximum matching of it that
    /// `mates` describes, and keeps the result here. The result is the same for every
    /// maximum matching of the view.
    ///
    /// `mates` has the form that [`MatchingWorkspace::mates`] returns: per node, the arc
    /// leaving it along its matched edge, or `None` if it is free. A hidden node must be
    /// free, and a matched edge visible.
    ///
    /// A [`DecompositionError`] says how the input is refused, and clears the results,
    /// because a path that shows the matching is not maximum can turn up after they are
    /// partly written. `sides` need fit only what `view` shows. This takes O(n + m) time
    /// for n nodes and m edges.
    ///
    /// [`MatchingWorkspace::mates`]: crate::matching::MatchingWorkspace::mates
    pub fn decompose_in(
        &mut self,
        graph: &Graph,
        sides: &Sides,
        view: View<'_>,
        mates: &[Option<ArcId>],
    ) -> Result<(), DecompositionError> {
        let filled = self.fill(graph, sides, view, mates);
        if filled.is_err() {
            self.clear();
        }
        filled
    }

    /// Returns each node's coarse part, indexed by [`NodeId`], or `None` for a hidden
    /// node.
    pub fn parts(&self) -> &[Option<Part>] {
        &self.parts
    }

    /// Returns each node's block of the square part, indexed by [`NodeId`], or `None` for
    /// a hidden node or one outside the square part. Blocks are numbered from zero in the
    /// order of their lowest node.
    pub fn blocks(&self) -> &[Option<u32>] {
        &self.blocks
    }

    /// Returns the number of blocks.
    pub fn block_count(&self) -> u32 {
        self.block_count
    }

    /// Returns, per edge, indexed by [`EdgeId`], whether some maximum matching of what the
    /// view shows contains it, or `None` for a hidden edge. A visible self-loop is in
    /// none.
    pub fn in_some_maximum_matching(&self) -> &[Option<bool>] {
        &self.in_some_maximum_matching
    }

    /// Converts the results of a view of everything, which shows every node and edge.
    fn into_decomposition(self) -> Decomposition {
        const SHOWN: &str = "a view of everything shows every node and edge";
        Decomposition {
            parts: self.parts.into_iter().map(|part| part.expect(SHOWN)).collect(),
            blocks: self.blocks,
            block_count: self.block_count,
            in_some_maximum_matching: self
                .in_some_maximum_matching
                .into_iter()
                .map(|membership| membership.expect(SHOWN))
                .collect(),
        }
    }

    /// Does the work of [`decompose_in`](Self::decompose_in), but leaves the results
    /// partly written if it refuses the input.
    fn fill(
        &mut self,
        graph: &Graph,
        sides: &Sides,
        view: View<'_>,
        mates: &[Option<ArcId>],
    ) -> Result<(), DecompositionError> {
        sides.confirm_fits(graph, view)?;
        confirm_matching(graph, view, mates)?;
        self.reset(graph, view);
        self.mark_outer_parts(graph, sides, view, mates)?;
        let square = SquarePart {
            graph,
            view,
            sides,
            mates,
            parts: &self.parts,
        };
        self.block_count = self.block_search.label(square, &mut self.blocks);
        self.record_memberships(graph, view, mates);
        Ok(())
    }

    /// Sizes every buffer for `graph`, puts each node that `view` shows in the square part
    /// until the reach marks it, and leaves the other results empty. Each list reserves
    /// its limit, so that a warm workspace never grows during a call.
    fn reset(&mut self, graph: &Graph, view: View<'_>) {
        let nodes = graph.node_count() as usize;
        self.parts.clear();
        self.parts
            .extend((0..graph.node_count()).map(|node| view.shows_node(NodeId::new(node)).then_some(Part::Square)));
        self.blocks.clear();
        self.blocks.resize(nodes, None);
        self.block_count = 0;
        self.in_some_maximum_matching.clear();
        self.in_some_maximum_matching.reserve(graph.edge_count() as usize);
        self.reach_queue.clear();
        self.reach_queue.reserve(nodes);
        self.block_search.reset(nodes);
    }

    /// Empties the results, so that the workspace reads as an empty graph.
    fn clear(&mut self) {
        self.parts.clear();
        self.blocks.clear();
        self.block_count = 0;
        self.in_some_maximum_matching.clear();
    }

    /// Marks the over-determined and the under-determined parts, and leaves the rest of
    /// the visible nodes in the square part. Refuses the matching if an alternating path
    /// joins two free nodes.
    fn mark_outer_parts(
        &mut self,
        graph: &Graph,
        sides: &Sides,
        view: View<'_>,
        mates: &[Option<ArcId>],
    ) -> Result<(), DecompositionError> {
        let free_nodes_on = |right: bool| {
            (0..graph.node_count()).map(NodeId::new).filter(move |&node| {
                view.shows_node(node) && mates[node.index()].is_none() && sides.is_right(node) == right
            })
        };
        self.mark_alternating_reach(graph, view, mates, free_nodes_on(false), Part::OverDetermined)
            .map_err(|[left, right]| DecompositionError::NotMaximum { left, right })?;
        self.mark_alternating_reach(graph, view, mates, free_nodes_on(true), Part::UnderDetermined)
            .map_err(|[right, left]| DecompositionError::NotMaximum { left, right })
    }

    /// Marks as `part` every node that an alternating path in `view` from `roots`, free
    /// nodes of one side, reaches. Such a path leaves that side along unmatched edges and
    /// returns along matched ones. If it reaches a free node of the other side, this
    /// returns the root and that node, the ends of an augmenting path, and the marks are
    /// incomplete.
    ///
    /// A node of the roots' side is marked only with its mate, or as a root, so each node
    /// enters the queue at most once.
    fn mark_alternating_reach(
        &mut self,
        graph: &Graph,
        view: View<'_>,
        mates: &[Option<ArcId>],
        roots: impl Iterator<Item = NodeId>,
        part: Part,
    ) -> Result<(), [NodeId; 2]> {
        self.reach_queue.clear();
        for root in roots {
            self.parts[root.index()] = Some(part);
            self.reach_queue.push((root, root));
        }
        while let Some((root, node)) = self.reach_queue.pop() {
            for &arc in graph.arcs(node) {
                let neighbour = graph.head(arc);
                if !is_matchable(graph, view, node, arc) || self.parts[neighbour.index()] == Some(part) {
                    continue;
                }
                let Some(back) = mates[neighbour.index()] else {
                    return Err([root, neighbour]);
                };
                let mate = graph.head(back);
                self.parts[neighbour.index()] = Some(part);
                self.parts[mate.index()] = Some(part);
                self.reach_queue.push((root, mate));
            }
        }
        Ok(())
    }

    /// Records, per edge, whether some maximum matching contains it, or `None` if `view`
    /// hides it. The parts and blocks are complete.
    fn record_memberships(&mut self, graph: &Graph, view: View<'_>, mates: &[Option<ArcId>]) {
        let judged = graph.edges().iter().enumerate().map(|(position, &ends)| {
            let edge = EdgeId::new(position as u32);
            view.shows_edge(edge, ends)
                .then(|| is_in_some_maximum_matching(graph, mates, &self.parts, &self.blocks, edge))
        });
        self.in_some_maximum_matching.extend(judged);
    }
}

/// Confirms that `mates` pairs nodes along edges that `view` shows of `graph`, both ends
/// agreeing.
fn confirm_matching(graph: &Graph, view: View<'_>, mates: &[Option<ArcId>]) -> Result<(), DecompositionError> {
    if mates.len() != graph.node_count() as usize {
        return Err(DecompositionError::MateCount {
            nodes: graph.node_count(),
            mates: mates.len(),
        });
    }
    let is_valid_mate = |node: NodeId, arc: ArcId| {
        arc.edge().index() < graph.edge_count() as usize
            && graph.head(arc.rev()) == node
            && is_matchable(graph, view, node, arc)
            && mates[graph.head(arc).index()] == Some(arc.rev())
    };
    let invalid = (0..graph.node_count())
        .map(NodeId::new)
        .find(|&node| mates[node.index()].is_some_and(|arc| !is_valid_mate(node, arc)));
    match invalid {
        Some(node) => Err(DecompositionError::InvalidMate { node }),
        None => Ok(()),
    }
}

/// Returns whether some maximum matching contains `edge`, which is visible.
fn is_in_some_maximum_matching(
    graph: &Graph,
    mates: &[Option<ArcId>],
    parts: &[Option<Part>],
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
        (Some(Part::OverDetermined), Some(Part::OverDetermined))
        | (Some(Part::UnderDetermined), Some(Part::UnderDetermined)) => true,
        (Some(Part::Square), Some(Part::Square)) => blocks[first.index()] == blocks[second.index()],
        _ => false,
    }
}

fn is_matched(mates: &[Option<ArcId>], end: NodeId, edge: EdgeId) -> bool {
    mates[end.index()].is_some_and(|arc| arc.edge() == edge)
}

/// The square part, read as a digraph on its left nodes.
///
/// The blocks are the strongly connected components of the graph that runs every edge of
/// the square part from left to right and every matched edge back as well. Every node of
/// the square part is matched within it, so the only way on from a right node is to its
/// mate. Merging each right node into its mate leaves an arc from each left node to the
/// mate of each of its right neighbours, with the same components.
#[derive(Clone, Copy)]
struct SquarePart<'a> {
    graph: &'a Graph,
    view: View<'a>,
    sides: &'a Sides,
    mates: &'a [Option<ArcId>],
    parts: &'a [Option<Part>],
}

impl SquarePart<'_> {
    fn is_left_node(self, node: NodeId) -> bool {
        self.parts[node.index()] == Some(Part::Square) && !self.sides.is_right(node)
    }

    fn mate(self, node: NodeId) -> NodeId {
        let arc = self.mates[node.index()].expect("every node of the square part is matched");
        self.graph.head(arc)
    }

    /// Moves `frame` past the arcs of its node up to the next one that leads to another
    /// left node of the square part, and returns that node, or `None` if no arc is left.
    fn next_head(self, frame: &mut Frame) -> Option<NodeId> {
        let node = frame.node;
        for &arc in &self.graph.arcs(node)[frame.next_arc..] {
            frame.next_arc += 1;
            let right = self.graph.head(arc);
            if !is_matchable(self.graph, self.view, node, arc) || self.parts[right.index()] != Some(Part::Square) {
                continue;
            }
            let head = self.mate(right);
            if head != node {
                return Some(head);
            }
        }
        None
    }
}

/// A search's place in one node: the node, and the position in its
/// [`Graph::arcs`] of the next arc to try.
#[derive(Debug, Clone, Copy)]
struct Frame {
    node: NodeId,
    next_arc: usize,
}

/// Tarjan's search for the strongly connected components of a [`SquarePart`], which
/// numbers them as blocks.
#[derive(Debug, Clone, Default)]
struct BlockSearch {
    discovered: u32,
    component_count: u32,
    /// Each node's discovery number, or [`UNSET`].
    discovery: Vec<u32>,
    /// The lowest discovery number each node reaches through open nodes.
    lowlinks: Vec<u32>,
    /// The nodes discovered and not yet in a component, in order of discovery.
    open_nodes: Vec<NodeId>,
    frames: Vec<Frame>,
    /// Each component's block, once a node of it has been numbered.
    block_of_component: Vec<Option<u32>>,
}

impl BlockSearch {
    /// Prepares every buffer for a graph of `nodes` nodes. Each list can reach one entry
    /// per node, so it takes that room now, whatever the graph's shape.
    fn reset(&mut self, nodes: usize) {
        self.discovered = 0;
        self.component_count = 0;
        self.discovery.clear();
        self.discovery.resize(nodes, UNSET);
        self.lowlinks.clear();
        self.lowlinks.resize(nodes, UNSET);
        self.open_nodes.clear();
        self.open_nodes.reserve(nodes);
        self.frames.clear();
        self.frames.reserve(nodes);
        self.block_of_component.clear();
        self.block_of_component.reserve(nodes);
    }

    /// Writes each node's block of `square` into `blocks`, which holds `None` for every
    /// node, and returns the number of blocks. Blocks are numbered from zero in the order
    /// of their lowest node.
    fn label(&mut self, square: SquarePart<'_>, blocks: &mut [Option<u32>]) -> u32 {
        for root in (0..square.graph.node_count()).map(NodeId::new) {
            if square.is_left_node(root) && self.discovery[root.index()] == UNSET {
                self.search_from(root, square, blocks);
            }
        }
        self.number_by_lowest_node(blocks)
    }

    /// Runs Tarjan's search from `root`, closing every component it reaches into
    /// `components`. `None` there on a discovered node means that the node is still open.
    fn search_from(&mut self, root: NodeId, square: SquarePart<'_>, components: &mut [Option<u32>]) {
        self.open(root);
        while let Some(frame) = self.frames.last_mut() {
            let node = frame.node;
            let Some(head) = square.next_head(frame) else {
                self.frames.pop();
                self.finish(node, square, components);
                continue;
            };
            if self.discovery[head.index()] == UNSET {
                self.open(head);
            } else if components[head.index()].is_none() {
                self.lowlinks[node.index()] = self.lowlinks[node.index()].min(self.discovery[head.index()]);
            }
        }
    }

    fn open(&mut self, node: NodeId) {
        self.discovery[node.index()] = self.discovered;
        self.lowlinks[node.index()] = self.discovered;
        self.discovered += 1;
        self.open_nodes.push(node);
        self.frames.push(Frame { node, next_arc: 0 });
    }

    /// Hands `node`'s lowlink to its parent in the search, and closes a component if
    /// `node` is the first of one.
    fn finish(&mut self, node: NodeId, square: SquarePart<'_>, components: &mut [Option<u32>]) {
        let lowlink = self.lowlinks[node.index()];
        if let Some(parent) = self.frames.last() {
            let parent_lowlink = &mut self.lowlinks[parent.node.index()];
            *parent_lowlink = lowlink.min(*parent_lowlink);
        }
        if lowlink == self.discovery[node.index()] {
            self.close_component(node, square, components);
        }
    }

    /// Moves `first` and the nodes opened after it into a new component, each with the
    /// right node merged into it.
    fn close_component(&mut self, first: NodeId, square: SquarePart<'_>, components: &mut [Option<u32>]) {
        while let Some(member) = self.open_nodes.pop() {
            components[member.index()] = Some(self.component_count);
            components[square.mate(member).index()] = Some(self.component_count);
            if member == first {
                break;
            }
        }
        self.component_count += 1;
    }

    /// Replaces each component in `labels` by its block, numbered in the order of the
    /// lowest node of each, and returns the number of blocks.
    fn number_by_lowest_node(&mut self, labels: &mut [Option<u32>]) -> u32 {
        self.block_of_component.resize(self.component_count as usize, None);
        let mut block_count = 0;
        for label in labels.iter_mut().flatten() {
            let block = self.block_of_component[*label as usize].get_or_insert_with(|| {
                block_count += 1;
                block_count - 1
            });
            *label = *block;
        }
        block_count
    }
}
