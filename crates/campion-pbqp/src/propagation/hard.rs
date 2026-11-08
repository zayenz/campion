//! Hard propagation: arc consistency on the ∞ entries of the edge matrices
//! and the unary costs.
//!
//! Δ is always finite, so an edge's forbidden pairs are the ∞ entries of its
//! normalised matrix, which never changes while the edge exists. That holds
//! for created edges too: their ∞ entries at dead options are never read for
//! a live one, because undo restores such an option only after releasing the
//! matrix. The class removes every option with an ∞ unary cost, and every
//! option that has no live option at finite cost across some live edge, with
//! the matching ∞ [`Reason`]. Its fixpoint is unique, so the order of its
//! steps affects only speed.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist};
use crate::model::NodeId;
use crate::reduction::remove_infinite_unary;
use crate::working::{AtFirst, AtSecond, GraphChange, GraphEdge, Observer, Orientation, Reason, Side, WorkingGraph};

/// The hard propagation class.
#[derive(Debug)]
pub(super) struct HardPropagation {
    /// Nodes whose options with an ∞ unary cost are still to be removed, or
    /// whose domain is still to be checked for a wipeout.
    nodes: Worklist,
    /// Edge endpoints whose node lost options since the other endpoint was
    /// last revised, numbered by [`endpoint_index`].
    endpoints: Worklist,
}

impl HardPropagation {
    /// Queues every node that is not eliminated, and both endpoints of every
    /// live edge.
    pub(super) fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let mut class = Self {
            nodes: Worklist::default(),
            endpoints: Worklist::default(),
        };
        for index in 0..graph.node_count() {
            if !graph.is_eliminated(NodeId::new(index)) {
                class.nodes.push(index);
            }
        }
        for index in 0..graph.edge_count() {
            let edge = GraphEdge::new(index);
            if graph.is_live(edge) {
                class.push_edge(edge);
            }
        }
        class
    }

    /// Queues both endpoints of `edge`.
    fn push_edge(&mut self, edge: GraphEdge) {
        self.endpoints.push(endpoint_index(edge, Side::First));
        self.endpoints.push(endpoint_index(edge, Side::Second));
    }

    /// Queues the endpoint that `node` is of each of its live edges.
    fn push_edges_of<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, node: NodeId) {
        for entry in graph.adjacent(node) {
            self.endpoints.push(endpoint_index(entry.edge, entry.side));
        }
    }

    /// Removes the options of `node` with an ∞ unary cost.
    fn remove_infinite<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        node: NodeId,
    ) -> Result<(), Wipeout> {
        let options = graph.domain(node).count();
        remove_infinite_unary(graph, node)?;
        if graph.domain(node).count() < options {
            self.push_edges_of(graph, node);
        }
        Ok(())
    }

    /// Removes the live options of the endpoint `O` of `edge` that have no
    /// live option of the other endpoint at finite cost.
    fn revise<C: Cost, Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
    ) -> Result<(), Wipeout> {
        let node = graph.endpoint(edge, O::SIDE);
        let partner = graph.endpoint(edge, O::SIDE.other());
        let mut removed = false;
        for own in 0..graph.domain(node).len() {
            let infinities = graph.matrix::<O>(edge).infinities(own);
            if graph.domain(node).contains(own) && graph.domain(partner).is_subset(infinities) {
                graph.remove_option(node, own, Reason::InfiniteSupport { edge });
                removed = true;
            }
        }
        if graph.domain(node).count() == 0 {
            return Err(Wipeout { node });
        }
        if removed {
            self.push_edges_of(graph, node);
        }
        Ok(())
    }
}

impl PropagatorClass for HardPropagation {
    fn notify<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            // The node is queued too, so that a removal which empties its
            // domain is found even when it has no live edges.
            GraphChange::OptionRemoved { node, .. } => {
                if !graph.is_eliminated(node) {
                    self.nodes.push(node.index());
                }
                self.push_edges_of(graph, node);
            }
            GraphChange::EdgeCreated { edge } => self.push_edge(edge),
            GraphChange::EdgeDisconnected { .. } => {}
        }
    }

    /// Removes the ∞ unary options of the next queued node, or else revises
    /// the far endpoint of the next queued endpoint's edge, if it is live.
    fn step<C: Cost, Obs: Observer<C>>(&mut self, graph: &mut WorkingGraph<'_, C, Obs>) -> Result<bool, Wipeout> {
        if let Some(index) = self.nodes.pop() {
            self.remove_infinite(graph, NodeId::new(index))?;
        } else if let Some(index) = self.endpoints.pop() {
            let (edge, changed) = endpoint_at(index);
            if graph.is_live(edge) {
                match changed.other() {
                    Side::First => self.revise::<_, _, AtFirst>(graph, edge)?,
                    Side::Second => self.revise::<_, _, AtSecond>(graph, edge)?,
                }
            }
        } else {
            return Ok(false);
        }
        Ok(true)
    }

    fn clear(&mut self) {
        self.nodes.clear();
        self.endpoints.clear();
    }
}

/// Returns the worklist index of the `side` endpoint of `edge`.
fn endpoint_index(edge: GraphEdge, side: Side) -> usize {
    let offset = match side {
        Side::First => 0,
        Side::Second => 1,
    };
    2 * edge.index() + offset
}

/// Returns the edge and side of the endpoint with worklist index `index`.
fn endpoint_at(index: usize) -> (GraphEdge, Side) {
    let side = if index.is_multiple_of(2) {
        Side::First
    } else {
        Side::Second
    };
    (GraphEdge::new(index / 2), side)
}
