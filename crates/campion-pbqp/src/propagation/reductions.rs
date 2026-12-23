//! The elimination class, which schedules the reductions of
//! [`crate::reduction`].
//!
//! R0, RE and RI always run. RII and RM run as the class's [`Rules`] allow:
//! the heuristic runs both, and search runs neither by default.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist};
use crate::model::NodeId;
use crate::reduction::{
    determining_edge, eliminate_degree_one, eliminate_degree_two, eliminate_degree_zero, merge_into_neighbour,
    remove_independent_edge,
};
use crate::working::{GraphChange, GraphEdge, Observer, WorkingGraph};

/// The elimination rules that run besides R0, RE and RI.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Rules {
    /// Whether RII eliminates nodes of degree two.
    pub(crate) degree_two: bool,
    /// Whether RM merges nodes of higher degree into a neighbour that
    /// determines them.
    pub(crate) merge: bool,
}

impl Rules {
    pub(crate) const ALL: Self = Self {
        degree_two: true,
        merge: true,
    };
}

/// The elimination class: the edges and nodes whose rules still have to be
/// checked, on FIFO queues.
#[derive(Debug, Clone)]
pub(super) struct Reductions {
    rules: Rules,
    edges: Worklist,
    nodes: Worklist,
}

impl Reductions {
    /// Queues every edge and every node of `graph` in id order.
    pub(super) fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, rules: Rules) -> Self {
        Self {
            rules,
            edges: Worklist::full(graph.edge_count()),
            nodes: Worklist::full(graph.node_count()),
        }
    }

    /// Applies R0, RI, RII or RM to `node`, as its degree and the rules
    /// allow, unless it is already eliminated.
    ///
    /// R0, RI and RII apply to a node of degree zero, one and two, and RM to
    /// a node of higher degree that a neighbour determines. RI and RM queue
    /// the neighbour, and RII and RM each edge they created and its
    /// endpoints. When RI or RM removes options of the neighbour, they also
    /// queue its edges and its neighbours, to which RE or RM can then apply.
    /// RI and RM set `blamed` to the edge they use.
    fn reduce_node<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        node: NodeId,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<(), Wipeout> {
        if graph.is_eliminated(node) {
            return Ok(());
        }
        match graph.degree(node) {
            0 => eliminate_degree_zero(graph, node)?,
            1 => {
                let used = graph.adjacent(node)[0];
                *blamed = Some(used.edge);
                let options = graph.domain(used.neighbour).count();
                eliminate_degree_one(graph, node, used)?;
                self.push_folded_into(graph, used.neighbour, options);
            }
            2 if self.rules.degree_two => {
                let produced = eliminate_degree_two(graph, node)?;
                self.push_created(graph, produced);
            }
            2 => {}
            _ if self.rules.merge => {
                let Some(used) = determining_edge(graph, node) else {
                    return Ok(());
                };
                *blamed = Some(used.edge);
                let options = graph.domain(used.neighbour).count();
                let produced = merge_into_neighbour(graph, node, used)?;
                self.push_folded_into(graph, used.neighbour, options);
                for edge in produced.iter() {
                    self.push_created(graph, edge);
                }
            }
            _ => {}
        }
        Ok(())
    }

    /// Queues `node`, into which an edge was folded. If the node has fewer
    /// than `options` live options now, also queues its edges and neighbours.
    fn push_folded_into<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        node: NodeId,
        options: usize,
    ) {
        if graph.domain(node).count() < options {
            self.push_neighbourhood(graph, node);
        } else {
            self.nodes.push(node.index());
        }
    }

    /// Queues `node`, then each of its live edges and the neighbour across
    /// it, to which RE or RM can apply once the node has lost options.
    fn push_neighbourhood<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, node: NodeId) {
        self.nodes.push(node.index());
        for entry in graph.adjacent(node) {
            self.edges.push(entry.edge.index());
            self.nodes.push(entry.neighbour.index());
        }
    }

    fn push_endpoints<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) {
        let (first, second) = graph.endpoints(edge);
        self.nodes.push(first.index());
        self.nodes.push(second.index());
    }

    /// Queues `edge`, which was created, and its endpoints.
    fn push_created<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) {
        self.edges.push(edge.index());
        self.push_endpoints(graph, edge);
    }

    /// Stops RII: later steps leave nodes of degree two in place.
    pub(super) fn stop_degree_two(&mut self) {
        self.rules.degree_two = false;
    }

    /// Drops all queued work.
    pub(super) fn clear(&mut self) {
        self.edges.clear();
        self.nodes.clear();
    }
}

impl<C: Cost> PropagatorClass<C> for Reductions {
    /// Queues what another class or the caller changed: a node that lost
    /// options with its neighbourhood, the endpoints of a disconnected edge,
    /// a created edge with its endpoints, and a live edge whose costs moved,
    /// which RE may now remove. Eliminated nodes may be queued; a step skips
    /// them.
    ///
    /// The rules keep their explicit pushes rather than reading their own
    /// changes back, because the order of those pushes decides the
    /// heuristic's results.
    ///
    /// Edge projection can leave an edge constant by moving its costs into the unary
    /// costs, as after a decision. A disconnected edge is not queued, so the
    /// folds of an RN step wake nothing.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            GraphChange::OptionRemoved { node, .. } => self.push_neighbourhood(graph, node),
            GraphChange::EdgeDisconnected { edge } => self.push_endpoints(graph, edge),
            GraphChange::EdgeCreated { edge } => self.push_created(graph, edge),
            GraphChange::EdgeProjected { edge, .. } | GraphChange::EdgeExtended { edge, .. } => {
                if graph.is_live(edge) {
                    self.edges.push(edge.index());
                }
            }
        }
    }

    /// Applies one rule. Edges go first: a queued edge that RE applies to is
    /// disconnected and its endpoints are queued. With no edge queued, the
    /// next node gets [`reduce_node`](Reductions::reduce_node). A rule's
    /// condition is checked when its edge or node leaves the queue.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        _top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        if let Some(index) = self.edges.pop() {
            let edge = GraphEdge::new(index);
            if !graph.is_live(edge) {
                return Ok(true);
            }
            *blamed = Some(edge);
            if remove_independent_edge(graph, edge) {
                self.push_endpoints(graph, edge);
            }
        } else if let Some(index) = self.nodes.pop() {
            self.reduce_node(graph, NodeId::new(index), blamed)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}
