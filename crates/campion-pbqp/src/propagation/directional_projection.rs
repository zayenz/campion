//! Directional projection: moves unary costs towards earlier nodes in a
//! [`DacOrder`], so that cost collects where unary projection can move it
//! into c₀.
//!
//! The order is ascending node id, toulbar2's default DAC order, unless the
//! engine [sets another](super::Engine::set_dac_order). Under ascending order
//! the earlier endpoint of an edge is its first endpoint, because an edge's
//! first endpoint has the lower id; under descending order it is the second.
//! The propagator of a node j revises each live edge from an earlier
//! neighbour i. For each live option a of i it needs P(a), the least over
//! j's live options b of C̃(a, b) + c̃ⱼ(b). It extends each c̃ⱼ(b) into the
//! edge by the least amount that lets every a pay P(a), the largest
//! P(a) − C̃(a, b), and then projects the edge's least cost with each a into
//! c̃ᵢ(a), as edge projection would. Afterwards every live a has a full
//! support b, with C̃(a, b) = 0 and c̃ⱼ(b) = 0. That repair lives in
//! [`full_supports`](super::full_supports), which existential projection
//! shares. At the fixpoint of this class and both projections, every live
//! option at the earlier endpoint of each edge has a full support: the
//! property Larrosa & Schiex 2003 call FDAC* (AC* together with DAC), here
//! with NC* as the brief's NC.
//!
//! A node is queued when it loses an option, when one of its unary costs
//! rises, and when an extension or a created edge reaches it as the later
//! endpoint of an edge. A created edge, including one at the index of an edge
//! that undo released, takes part like any other: the class's only per-edge
//! records are its [residual full supports](super::full_supports), which
//! belong to the edge generation they were found on (D17). They are kept per
//! endpoint, so each order keeps its own.
//!
//! **Waves.** The queue pops the latest queued node in the order first, as
//! toulbar2 does, an exception to the FIFO queues of D16. Revising j queues
//! only earlier nodes, so the nodes this class revises fall in order, in a
//! wave. A node at or after the last one revised in the current wave starts
//! a new wave only if, since the wave began, an option was removed, an edge
//! disconnected or an edge created; otherwise the class drops it. A step of a
//! lower class, which runs only when this class's queue is empty, also ends
//! the wave. A wave revises each node at most once, and each run has at most
//! one wave more than it has such events and existential repairs, so every
//! run ends on any cost type.
//!
//! With exact arithmetic, as on i64, a node at or after the current one can
//! only be queued after such an event or in a new wave after a lower class
//! stepped, so the rule never drops work and a run
//! to the fixpoint reaches the FDAC* closure. On f64, edge projection's
//! repairs after an extension can round and move a hair of cost into a node
//! after the current one. The rule then drops that node, and the result is a
//! weaker state: NC* and AC* hold as on i64, and the full supports hold except
//! where only such roundings broke them. It is still a fixpoint of the engine,
//! and the same input gives the same state (D18). The argument depends only on
//! the positions of the nodes in the order, so it holds for either order.
//!
//! The class never removes an option, so it never wipes out.

use std::collections::BinaryHeap;

use campion_core::Cost;

use super::full_supports::FullSupports;
use super::{PropagatorClass, Wipeout};
use crate::model::NodeId;
use crate::working::{GraphChange, GraphEdge, Observer, Side, WorkingGraph};

/// The order of the nodes along which directional projection moves cost,
/// towards the earlier endpoint of each edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DacOrder {
    /// Ascending node id, toulbar2's default and the order search keeps.
    Ascending,
    /// Descending node id.
    Descending,
}

impl DacOrder {
    /// Returns the side of every edge whose endpoint comes earlier.
    fn earlier_side(self) -> Side {
        match self {
            Self::Ascending => Side::First,
            Self::Descending => Side::Second,
        }
    }

    /// Returns the position of node `index` in the order of `nodes` nodes,
    /// from 0. The map is its own inverse: the node at position `index` has
    /// the same index.
    fn position(self, index: usize, nodes: usize) -> usize {
        match self {
            Self::Ascending => index,
            Self::Descending => nodes - 1 - index,
        }
    }
}

/// The directional projection class.
#[derive(Debug, Clone)]
pub(super) struct DirectionalProjection<C> {
    /// The order the class moves cost along.
    order: DacOrder,
    /// The positions in `order` of the nodes whose propagator is to run,
    /// latest first.
    queue: BinaryHeap<usize>,
    /// Whether each node, by index, is in `queue`.
    queued: Vec<bool>,
    /// The position of the node that the current wave revised last, if a
    /// wave has started in this run.
    floor: Option<usize>,
    /// Whether an option was removed, an edge disconnected or an edge created
    /// since the current wave began, which lets a new wave start. Events
    /// before a run's first wave are the work of that wave.
    may_restart: bool,
    /// The residual full supports of the earlier endpoint of each edge in
    /// each order, kept across waves, runs, orders and undo.
    full_supports: FullSupports<C>,
    /// Scratch space for the edges a step revises.
    earlier: Vec<GraphEdge>,
}

impl<C: Cost> DirectionalProjection<C> {
    /// Queues every node, in ascending order.
    pub(super) fn new<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let nodes = graph.node_count();
        Self {
            order: DacOrder::Ascending,
            queue: (0..nodes).collect(),
            queued: vec![true; nodes],
            floor: None,
            may_restart: false,
            full_supports: FullSupports::default(),
            earlier: Vec::new(),
        }
    }

    /// Moves cost along `order` from now on, and queues every node, so that
    /// the next run revises the whole graph in that order. The engine calls
    /// it between runs, with the queue empty.
    pub(super) fn set_order(&mut self, order: DacOrder) {
        self.clear();
        self.order = order;
        for index in 0..self.queued.len() {
            self.push(NodeId::new(index));
        }
    }

    /// Drops all queued work and ends the current wave.
    pub(super) fn clear(&mut self) {
        let nodes = self.queued.len();
        for position in self.queue.drain() {
            self.queued[self.order.position(position, nodes)] = false;
        }
        self.end_wave();
    }

    /// Ends the current wave, so that the next node popped starts a new one.
    /// The engine calls it when a lower class steps, which happens only with
    /// this class's queue empty.
    pub(super) fn end_wave(&mut self) {
        self.floor = None;
        self.may_restart = false;
    }

    fn push(&mut self, node: NodeId) {
        let index = node.index();
        if !self.queued[index] {
            self.queued[index] = true;
            self.queue.push(self.order.position(index, self.queued.len()));
        }
    }

    /// Pops the next node of the current wave, or the first of a new wave if
    /// one may start, dropping the nodes that may not.
    fn pop(&mut self) -> Option<NodeId> {
        let nodes = self.queued.len();
        while let Some(position) = self.queue.pop() {
            let index = self.order.position(position, nodes);
            self.queued[index] = false;
            let is_in_wave = self.floor.is_some_and(|floor| position < floor);
            let starts_wave = !is_in_wave && (self.floor.is_none() || self.may_restart);
            if is_in_wave || starts_wave {
                if starts_wave {
                    self.may_restart = false;
                }
                self.floor = Some(position);
                return Some(NodeId::new(index));
            }
        }
        None
    }
}

impl<C: Cost> PropagatorClass<C> for DirectionalProjection<C> {
    /// Queues a node that lost an option or into one of whose unary costs an
    /// edge moved cost, the later endpoint of a live edge that was extended
    /// or created, and lets a new wave start after a removal, a disconnection
    /// or a creation.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            GraphChange::OptionRemoved { node, .. } => {
                self.push(node);
                self.may_restart = true;
            }
            GraphChange::EdgeProjected { edge, side, .. } => self.push(graph.endpoint(edge, side)),
            GraphChange::EdgeExtended { edge, .. } => {
                if graph.is_live(edge) {
                    self.push(graph.endpoint(edge, self.order.earlier_side().other()));
                }
            }
            GraphChange::EdgeCreated { edge } => {
                self.push(graph.endpoint(edge, self.order.earlier_side().other()));
                self.may_restart = true;
            }
            GraphChange::EdgeDisconnected { .. } => self.may_restart = true,
        }
    }

    /// Revises each live edge from an earlier neighbour of the next node,
    /// unless the node is eliminated, and queues each neighbour whose unary
    /// costs rose.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        _top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        let Some(node) = self.pop() else {
            return Ok(false);
        };
        if graph.is_eliminated(node) {
            return Ok(true);
        }
        let earlier_side = self.order.earlier_side();
        // A revision changes costs but not the adjacency list.
        let mut earlier = std::mem::take(&mut self.earlier);
        earlier.clear();
        earlier.extend(
            graph
                .adjacent(node)
                .iter()
                .filter(|entry| entry.side != earlier_side)
                .map(|entry| entry.edge),
        );
        for &edge in &earlier {
            if self.full_supports.give(graph, edge, earlier_side, blamed) {
                self.push(graph.endpoint(edge, earlier_side));
            }
        }
        self.earlier = earlier;
        Ok(true)
    }
}
