//! Strongly connected components, condensation and topological order of a [`Digraph`].
//!
//! Two nodes share a strongly connected component when each reaches the other along
//! edges. Every node is in exactly one component, and a node that lies on no cycle is a
//! component of its own.
//!
//! [`strongly_connected_components`] labels the nodes, [`topological_order`] orders them
//! or returns a [`Cycle`], and [`condensation`] contracts each component to a node.
//! [`SccWorkspace`] gives the same answers to a caller that repeats a solve, because it
//! keeps its buffers between calls, and takes a [`View`] that hides nodes and edges:
//!
//! ```
//! use campion_graph::scc::{strongly_connected_components, topological_order};
//! use campion_graph::{Digraph, NodeId};
//!
//! // Nodes 1 and 2 form a cycle, entered from node 0.
//! let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 1])?;
//!
//! let components = strongly_connected_components(&graph);
//! assert_eq!(components.count, 2);
//! assert_eq!(components.labels, [0, 1, 1]);
//! assert_eq!(topological_order(&graph).unwrap_err().arcs.len(), 2);
//!
//! let chain = Digraph::from_edges(3, &[2, 0], &[0, 1])?;
//! let order = topological_order(&chain).unwrap();
//! assert_eq!(order, [NodeId::new(2), NodeId::new(0), NodeId::new(1)]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Numbering
//!
//! Components are numbered from zero in a topological order of the condensation: an
//! edge between two components runs from the lower number to the higher. The number
//! comes from a search that tries nodes in ascending id order and each node's arcs in
//! [`Digraph::out_arcs`] order, which sorts by head. So the labels depend only on which
//! edges exist, and permuting the input edges leaves them unchanged. The same holds of
//! a topological order. A [`Cycle`] can differ among parallel edges, because it takes
//! the lowest arc id.
//!
//! # Self-loops and parallel edges
//!
//! A self-loop is inert, as everywhere in this crate. It joins nothing, it is no
//! [`Cycle`], and a graph whose only cycles are self-loops has a topological order,
//! which puts no constraint on them. A caller who treats `x before x` as a contradiction
//! must look for self-loops separately. Parallel edges change nothing here either, and
//! each one between two components stays an edge of the [`Condensation`].
//!
//! # The algorithm
//!
//! Tarjan's algorithm, in O(n + m) time for n nodes and m edges. Each node records the
//! lowest discovery number it can reach through the nodes still open, and a node whose
//! record stays its own number closes a component. The search keeps explicit frames
//! rather than recursing, so a deep graph cannot overflow the thread's stack.
//!
//! Tarjan's algorithm closes components sinks first, so a final pass reverses them. A
//! graph with no cycle then has one node per component, and the nodes in component order
//! are a topological order. Otherwise a walk inside the first component of two or more
//! nodes finds a cycle: each of its nodes has an arc to another of its nodes, so a walk
//! along such arcs must repeat a node.
//!
//! - R. E. Tarjan, Depth-first search and linear graph algorithms, SIAM Journal on
//!   Computing 1(2), 1972.
//!
//! # Checking
//!
//! [`Instance`] reads the graph and shares nothing with the search. Its
//! [`SolutionChecker`](campion_core::SolutionChecker) implementation proves a labelling
//! correct in O(n + m). If each label's nodes reach each other, no two components share
//! a label. If labels never fall along an edge, they stay equal around any cycle, so no
//! component is split across labels. The proof rests on that second condition, so it
//! accepts any numbering from zero up in which labels never fall, and refuses a correct
//! partition numbered otherwise. [`Instance::check_topological_order`] and
//! [`Instance::check_cycle`] confirm the other two results, and between them prove
//! whether the graph has a cycle.
//!
//! [`Instance::in_view`] checks what a [`View`] shows, and
//! [`Instance::check_labels`] takes the labels of [`SccWorkspace::solve_in`] as they
//! are: each check then follows visible arcs only, and a hidden node must have no
//! label. [`Instance::new`] is the case of [`View::ALL`].

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use crate::{ArcId, Digraph, EdgeId, NodeId, View, ViewError};

mod check;

pub use check::{Instance, Violation};

/// Marks a node the search has not reached, and a node the walk for a cycle has not
/// passed. A discovery number or a position is below the node count, which a `u32`
/// holds, so neither can equal this.
const UNSET: u32 = u32::MAX;

/// The strongly connected components of a whole [`Digraph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StrongComponents {
    /// The number of components.
    pub count: u32,
    /// Each node's component, indexed by [`NodeId`], numbered as [the module](self#numbering) says.
    pub labels: Vec<u32>,
}

/// A directed cycle with no repeated node and at least two edges.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cycle {
    /// The cycle's forward arcs, in order. Each starts where the last one ended, and
    /// the last ends where the first starts.
    pub arcs: Vec<ArcId>,
}

impl Display for Cycle {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the graph has a cycle of {} edges", self.arcs.len())
    }
}

impl Error for Cycle {}

/// A graph with each strongly connected component contracted to a node, from
/// [`condensation`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Condensation {
    /// The contracted graph. Node `c` is component `c`, so each edge runs from a lower
    /// id to a higher one and the graph has no cycle. Every visible edge between two
    /// components stays, so this can have parallel edges.
    pub graph: Digraph,
    /// Per edge of `graph`, the edge of the input it stands for, in ascending order.
    pub input_edges: Vec<EdgeId>,
    /// Each input node's component, indexed by [`NodeId`], or `None` for a hidden node.
    pub labels: Vec<Option<u32>>,
}

/// Finds the strongly connected components of `graph`.
pub fn strongly_connected_components(graph: &Digraph) -> StrongComponents {
    let mut workspace = SccWorkspace::new();
    workspace.solve(graph);
    let labels = workspace
        .labels()
        .iter()
        .map(|label| label.expect("a solve with no view labels every node"))
        .collect();
    StrongComponents {
        count: workspace.count(),
        labels,
    }
}

/// Orders the nodes of `graph` so that every edge runs forward, or returns a [`Cycle`]
/// that shows no such order exists. Self-loops are [inert](self#self-loops-and-parallel-edges).
pub fn topological_order(graph: &Digraph) -> Result<Vec<NodeId>, Cycle> {
    let mut workspace = SccWorkspace::new();
    workspace.solve(graph);
    match workspace.topological_order() {
        Ok(order) => Ok(order.to_vec()),
        Err(arcs) => Err(Cycle { arcs: arcs.to_vec() }),
    }
}

/// Contracts each strongly connected component of what `view` shows of `graph`. Use
/// [`View::ALL`] for the whole graph. A self-loop and an edge inside a component leave
/// no edge.
pub fn condensation(graph: &Digraph, view: View<'_>) -> Result<Condensation, ViewError> {
    let mut workspace = SccWorkspace::new();
    workspace.solve_in(graph, view)?;
    let labels = workspace.labels;
    let mut input_edges = Vec::new();
    let mut ends = Vec::new();
    for (edge, &[source, target]) in (0..graph.edge_count()).map(EdgeId::new).zip(graph.edges()) {
        if !view.shows_edge(edge, [source, target]) {
            continue;
        }
        let (Some(from), Some(to)) = (labels[source.index()], labels[target.index()]) else {
            unreachable!("a visible edge has visible ends, and a solve labels those");
        };
        if from != to {
            input_edges.push(edge);
            ends.push([NodeId::new(from), NodeId::new(to)]);
        }
    }
    Ok(Condensation {
        graph: Digraph::from_ends(workspace.count, ends),
        input_edges,
        labels,
    })
}

/// A depth-first search's place in one node: the node, and the position in its
/// [`Digraph::out_arcs`] of the next arc to try.
#[derive(Debug, Clone, Copy)]
struct Frame {
    node: NodeId,
    next_arc: usize,
}

/// Strongly connected components with reusable buffers.
///
/// After [`solve`](Self::solve) or [`solve_in`](Self::solve_in), the read methods answer
/// for that solve until the next one. Once the workspace has solved a graph, a solve of
/// a graph with no more nodes allocates nothing, whatever its shape, with or without
/// cycles. Before the first solve it reads as an empty graph.
///
/// ```
/// use campion_graph::scc::SccWorkspace;
/// use campion_graph::{Digraph, Mask, NodeId, View};
///
/// let graph = Digraph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
/// let mut workspace = SccWorkspace::new();
///
/// workspace.solve(&graph);
/// assert_eq!(workspace.count(), 1);
/// assert_eq!(workspace.cycle().len(), 3);
///
/// let mut hidden = Mask::showing_all(graph.node_count());
/// hidden.hide(1);
/// let view = View { nodes: Some(&hidden), edges: None };
/// workspace.solve_in(&graph, view)?;
/// assert_eq!(workspace.labels(), [Some(1), None, Some(0)]);
/// assert_eq!(workspace.topological_order(), Ok(&[NodeId::new(2), NodeId::new(0)][..]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct SccWorkspace {
    count: u32,
    /// Each node's component. During a search, `None` on a discovered node means that
    /// the node is still open.
    labels: Vec<Option<u32>>,
    /// The visible nodes, in order of their component's number.
    grouped_nodes: Vec<NodeId>,
    cycle: Vec<ArcId>,
    /// Each node's discovery number, or [`UNSET`].
    discovery: Vec<u32>,
    /// The lowest discovery number each node reaches through open nodes. The walk for a
    /// cycle reuses this for positions, as the search is over by then.
    lowlinks: Vec<u32>,
    /// The nodes discovered and not yet in a component, in order of discovery.
    open_nodes: Vec<NodeId>,
    frames: Vec<Frame>,
}

impl SccWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves the whole of `graph`.
    pub fn solve(&mut self, graph: &Digraph) {
        self.solve_in(graph, View::ALL)
            .expect("a view of everything fits any graph");
    }

    /// Solves what `view` shows of `graph`. A hidden node has no component and appears
    /// in no result, and a hidden edge joins nothing. A view that does not fit is
    /// refused, and leaves the last solve's results in place.
    pub fn solve_in(&mut self, graph: &Digraph, view: View<'_>) -> Result<(), ViewError> {
        view.confirm_fits(graph.node_count(), graph.edge_count())?;
        self.reset(graph.node_count());
        for root in (0..graph.node_count()).map(NodeId::new) {
            if view.shows_node(root) && self.discovery[root.index()] == UNSET {
                self.search_from(root, graph, view);
            }
        }
        self.number_sources_first();
        self.find_cycle(graph, view);
        Ok(())
    }

    /// Returns the number of components.
    pub fn count(&self) -> u32 {
        self.count
    }

    /// Returns each node's component, indexed by [`NodeId`], or `None` for a hidden
    /// node. They are numbered as [the module](self#numbering) says.
    pub fn labels(&self) -> &[Option<u32>] {
        &self.labels
    }

    /// Returns the visible nodes in order of their component's number.
    pub fn grouped_nodes(&self) -> &[NodeId] {
        &self.grouped_nodes
    }

    /// Returns the forward arcs of a [`Cycle`] of what the last solve saw, or nothing if
    /// it saw no cycle other than self-loops.
    pub fn cycle(&self) -> &[ArcId] {
        &self.cycle
    }

    /// Returns the visible nodes in an order that runs every visible edge forward, or
    /// the arcs of a [`Cycle`] that shows no such order exists.
    pub fn topological_order(&self) -> Result<&[NodeId], &[ArcId]> {
        match self.cycle.as_slice() {
            [] => Ok(&self.grouped_nodes),
            arcs => Err(arcs),
        }
    }

    /// Prepares every buffer for a graph of `node_count` nodes. The search's stacks can
    /// reach one entry per node, so they take that room now, whatever the graph's shape.
    fn reset(&mut self, node_count: u32) {
        let nodes = node_count as usize;
        self.count = 0;
        self.labels.clear();
        self.labels.resize(nodes, None);
        self.discovery.clear();
        self.discovery.resize(nodes, UNSET);
        self.lowlinks.clear();
        self.lowlinks.resize(nodes, UNSET);
        self.grouped_nodes.clear();
        self.grouped_nodes.reserve(nodes);
        self.cycle.clear();
        self.cycle.reserve(nodes);
        self.open_nodes.clear();
        self.open_nodes.reserve(nodes);
        self.frames.clear();
        self.frames.reserve(nodes);
    }

    /// Runs Tarjan's search from `root`, closing every component it reaches.
    fn search_from(&mut self, root: NodeId, graph: &Digraph, view: View<'_>) {
        self.open(root);
        while let Some(frame) = self.frames.last_mut() {
            let node = frame.node;
            let Some(head) = next_visible_head(frame, graph, view) else {
                self.frames.pop();
                self.finish(node);
                continue;
            };
            if self.discovery[head.index()] == UNSET {
                self.open(head);
            } else if self.labels[head.index()].is_none() {
                self.lowlinks[node.index()] = self.lowlinks[node.index()].min(self.discovery[head.index()]);
            }
        }
    }

    /// Discovers `node` and starts a frame on it. Every node discovered so far is open or
    /// in a component, so their number is the next discovery number.
    fn open(&mut self, node: NodeId) {
        let discovery = (self.open_nodes.len() + self.grouped_nodes.len()) as u32;
        self.discovery[node.index()] = discovery;
        self.lowlinks[node.index()] = discovery;
        self.open_nodes.push(node);
        self.frames.push(Frame { node, next_arc: 0 });
    }

    /// Hands `node`'s lowlink to its parent in the search, and closes a component if
    /// `node` is the first of one.
    fn finish(&mut self, node: NodeId) {
        let lowlink = self.lowlinks[node.index()];
        if let Some(parent) = self.frames.last() {
            let parent_lowlink = &mut self.lowlinks[parent.node.index()];
            *parent_lowlink = lowlink.min(*parent_lowlink);
        }
        if lowlink == self.discovery[node.index()] {
            self.close_component(node);
        }
    }

    /// Moves `first` and the nodes opened after it into a new component.
    fn close_component(&mut self, first: NodeId) {
        while let Some(member) = self.open_nodes.pop() {
            self.labels[member.index()] = Some(self.count);
            self.grouped_nodes.push(member);
            if member == first {
                break;
            }
        }
        self.count += 1;
    }

    /// Reverses the numbers and the groups. The search closes a component only after
    /// everything it reaches, so it numbered sinks first.
    fn number_sources_first(&mut self) {
        for label in self.labels.iter_mut().flatten() {
            *label = self.count - 1 - *label;
        }
        self.grouped_nodes.reverse();
    }

    /// Walks inside the first component of several nodes, if there is one, and keeps
    /// the cycle that closes when the walk repeats a node.
    fn find_cycle(&mut self, graph: &Digraph, view: View<'_>) {
        let shares_label = |pair: &&[NodeId]| self.labels[pair[0].index()] == self.labels[pair[1].index()];
        let Some(&[start, _]) = self.grouped_nodes.windows(2).find(shares_label) else {
            return;
        };
        let positions = &mut self.lowlinks;
        positions.fill(UNSET);
        let mut node = start;
        while positions[node.index()] == UNSET {
            positions[node.index()] = self.cycle.len() as u32;
            let (arc, head) = arc_inside_component(node, &self.labels, graph, view);
            self.cycle.push(arc);
            node = head;
        }
        self.cycle.drain(..positions[node.index()] as usize);
    }
}

/// Moves `frame` past its next visible arc and returns that arc's head, or `None` if
/// its node has no visible arc left. The frame's node is visible.
fn next_visible_head(frame: &mut Frame, graph: &Digraph, view: View<'_>) -> Option<NodeId> {
    let node = frame.node;
    let arcs = &graph.out_arcs(node)[frame.next_arc..];
    let heads = &graph.out_neighbours(node)[frame.next_arc..];
    for (&arc, &head) in zip(arcs, heads) {
        frame.next_arc += 1;
        if view.shows_edge(arc.edge(), [node, head]) {
            return Some(head);
        }
    }
    None
}

/// Returns the first visible arc from `node` to another node of its component, and that
/// node. The component has several nodes, so it is strongly connected only if there is one.
fn arc_inside_component(node: NodeId, labels: &[Option<u32>], graph: &Digraph, view: View<'_>) -> (ArcId, NodeId) {
    zip(graph.out_arcs(node), graph.out_neighbours(node))
        .map(|(&arc, &head)| (arc, head))
        .find(|&(arc, head)| {
            head != node && labels[head.index()] == labels[node.index()] && view.shows_edge(arc.edge(), [node, head])
        })
        .expect("each node of a strongly connected component of several nodes has an arc to another")
}
