//! Enumeration of the simple cycles of a [`Digraph`].
//!
//! [`simple_cycles`] streams every simple cycle, as its edges in order, to a callback
//! that can stop the enumeration:
//!
//! ```
//! use std::ops::ControlFlow;
//!
//! use campion_graph::cycles::simple_cycles;
//! use campion_graph::{Digraph, EdgeId};
//!
//! // A triangle 0 → 1 → 2 → 0, a chord 1 → 0 and a self-loop on 2.
//! let graph = Digraph::from_edges(3, &[0, 1, 2, 1, 2], &[1, 2, 0, 0, 2])?;
//!
//! let mut cycles = Vec::new();
//! let ControlFlow::Continue(()) = simple_cycles(&graph, |cycle| {
//!     cycles.push(cycle.to_vec());
//!     ControlFlow::<()>::Continue(())
//! }) else {
//!     unreachable!("the callback never stops");
//! };
//! let edges = |ids: &[u32]| ids.iter().copied().map(EdgeId::new).collect::<Vec<_>>();
//! assert_eq!(cycles, [edges(&[0, 3]), edges(&[0, 1, 2]), edges(&[4])]);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Cycles
//!
//! A simple cycle is a closed walk along edges that repeats no node. Cycles are told
//! apart by their edges, so each of a group of parallel edges gives a cycle of its own,
//! and a self-loop is a cycle of one edge. Each cycle is reported once, starting with
//! the edge that leaves its lowest node. Cycles come in ascending order of that node,
//! and among those, in the order a depth-first search finds them along
//! [`Digraph::out_arcs`].
//!
//! A graph can have exponentially many cycles, so a caller who wants only some of them
//! returns [`ControlFlow::Break`] from the callback.
//!
//! # The algorithm
//!
//! Johnson's algorithm. It takes the lowest node that lies on a cycle among the nodes not
//! yet passed, and finds every cycle through it in its strongly connected component of
//! the graph those nodes induce, then passes it. The search from that node blocks each
//! node it enters, and unblocks a node only once a cycle runs through it, or through a
//! node it waits for. So every path the search extends leads to a cycle, and the time is
//! O((n + m)(c + 1)) for n nodes, m edges and c cycles. The search keeps explicit frames
//! rather than recursing, so a long cycle cannot overflow the thread's stack.
//!
//! - D. B. Johnson, Finding all the elementary circuits of a directed graph, SIAM
//!   Journal on Computing 4(1), 1975.

use std::iter::zip;
use std::mem;
use std::ops::ControlFlow;

use crate::scc::SccWorkspace;
use crate::{ArcId, Digraph, EdgeId, Mask, NodeId, View};

/// Reports each simple cycle of `graph` to `visit`, as its edges in order, with the
/// meaning and in the order [the module](self#cycles) gives.
///
/// The enumeration stops as soon as `visit` returns [`ControlFlow::Break`], and returns
/// that break; otherwise it returns [`ControlFlow::Continue`] after the last cycle.
pub fn simple_cycles<B>(graph: &Digraph, mut visit: impl FnMut(&[EdgeId]) -> ControlFlow<B>) -> ControlFlow<B> {
    let node_count = graph.node_count();
    let mut unpassed = Mask::showing_all(node_count);
    let mut components = SccWorkspace::new();
    let mut search = CycleSearch::new(node_count);
    let mut first_unpassed = 0;
    while first_unpassed < node_count {
        let view = View {
            nodes: Some(&unpassed),
            edges: None,
        };
        components
            .solve_in(graph, view)
            .expect("the mask has one flag per node");
        let labels = components.labels();
        let Some(start) = (first_unpassed..node_count)
            .map(NodeId::new)
            .find(|&node| lies_on_cycle(node, graph, labels))
        else {
            break;
        };
        search.report_cycles_through(start, graph, labels, &mut visit)?;
        for passed in first_unpassed as usize..=start.index() {
            unpassed.hide(passed);
        }
        first_unpassed = start.index() as u32 + 1;
    }
    ControlFlow::Continue(())
}

/// Returns whether `node` has an arc to a node of its component, itself included, which
/// holds exactly when it lies on a cycle of what the solve that gave `labels` saw.
fn lies_on_cycle(node: NodeId, graph: &Digraph, labels: &[Option<u32>]) -> bool {
    graph
        .out_neighbours(node)
        .iter()
        .any(|&head| labels[head.index()] == labels[node.index()])
}

/// The search's place in one node of the current path: the node, the position in its
/// [`Digraph::out_arcs`] of the next arc to try, and whether a cycle has closed through
/// it since it was entered.
#[derive(Debug, Clone, Copy)]
struct Frame {
    node: NodeId,
    next_arc: usize,
    found_cycle: bool,
}

/// Moves `frame` past its next arc to a node of the component and returns that arc and
/// its head, or `None` if its node has no such arc left.
fn next_arc_inside(frame: &mut Frame, graph: &Digraph, is_inside: impl Fn(NodeId) -> bool) -> Option<(ArcId, NodeId)> {
    let node = frame.node;
    let arcs = &graph.out_arcs(node)[frame.next_arc..];
    let heads = &graph.out_neighbours(node)[frame.next_arc..];
    for (&arc, &head) in zip(arcs, heads) {
        frame.next_arc += 1;
        if is_inside(head) {
            return Some((arc, head));
        }
    }
    None
}

/// The state of Johnson's search from one start node, kept between starts so that its
/// buffers are reused. Each search resets the flags and lists it reads.
struct CycleSearch {
    /// Whether the search may not enter a node: it is on the path, or no path from it
    /// back to the start avoids the path.
    blocked: Vec<bool>,
    /// Per node, the blocked nodes to unblock once it is unblocked, because each has an
    /// arc to it.
    waiting: Vec<Vec<NodeId>>,
    /// The edges of the path from the start, one per frame but the first.
    path: Vec<EdgeId>,
    frames: Vec<Frame>,
    /// The nodes still to unblock, during [`unblock`](Self::unblock).
    unblocking: Vec<NodeId>,
}

impl CycleSearch {
    fn new(node_count: u32) -> Self {
        let nodes = node_count as usize;
        Self {
            blocked: vec![false; nodes],
            waiting: vec![Vec::new(); nodes],
            path: Vec::new(),
            frames: Vec::new(),
            unblocking: Vec::new(),
        }
    }

    /// Reports to `visit` every cycle through `start` inside its component, as `labels`
    /// gives them, and stops early if `visit` breaks.
    fn report_cycles_through<B>(
        &mut self,
        start: NodeId,
        graph: &Digraph,
        labels: &[Option<u32>],
        visit: &mut impl FnMut(&[EdgeId]) -> ControlFlow<B>,
    ) -> ControlFlow<B> {
        let component = labels[start.index()];
        let is_inside = |head: NodeId| labels[head.index()] == component;
        self.blocked.fill(false);
        self.waiting.iter_mut().for_each(Vec::clear);
        self.path.clear();
        self.frames.clear();
        self.enter(start);
        while let Some(frame) = self.frames.last_mut() {
            let node = frame.node;
            let Some((arc, head)) = next_arc_inside(frame, graph, is_inside) else {
                self.leave(node, graph, is_inside);
                continue;
            };
            if head == start {
                frame.found_cycle = true;
                self.path.push(arc.edge());
                let reported = visit(&self.path);
                self.path.pop();
                reported?;
            } else if !self.blocked[head.index()] {
                self.path.push(arc.edge());
                self.enter(head);
            }
        }
        ControlFlow::Continue(())
    }

    /// Blocks `node` and extends the path to it.
    fn enter(&mut self, node: NodeId) {
        self.blocked[node.index()] = true;
        self.frames.push(Frame {
            node,
            next_arc: 0,
            found_cycle: false,
        });
    }

    /// Retreats from `node`, the last node of the path, once it has no arc left to try.
    /// A node that closed a cycle is unblocked, and one that did not waits for every
    /// node it has an arc to inside the component.
    fn leave(&mut self, node: NodeId, graph: &Digraph, is_inside: impl Fn(NodeId) -> bool) {
        let frame = self.frames.pop().expect("the node is the last of the path");
        if frame.found_cycle {
            self.unblock(node);
        } else {
            for &head in graph.out_neighbours(node).iter().filter(|&&head| is_inside(head)) {
                if !self.waiting[head.index()].contains(&node) {
                    self.waiting[head.index()].push(node);
                }
            }
        }
        if let Some(parent) = self.frames.last_mut() {
            parent.found_cycle |= frame.found_cycle;
            self.path.pop();
        }
    }

    /// Unblocks `node`, and with it every blocked node that waits for an unblocked one.
    fn unblock(&mut self, node: NodeId) {
        self.unblocking.push(node);
        while let Some(next) = self.unblocking.pop() {
            if mem::replace(&mut self.blocked[next.index()], false) {
                self.unblocking.append(&mut self.waiting[next.index()]);
            }
        }
    }
}
