//! Existential projection: gives each node an option that is fully supported
//! on every edge at once, which can raise c₀ where directional projection
//! alone does not.
//!
//! A node i is existentially supported when some live option a has
//! c̃ᵢ(a) = 0 and, on every live edge at i, a full support b at the other end,
//! with C̃(a, b) = 0 and c̃(b) = 0. That is existential arc consistency (EAC),
//! and together with FDAC* it is the EDAC* of Larrosa, de Givry, Heras &
//! Zytnicki 2005. When no option of i qualifies, the class repairs i: it gives
//! every live option of i a full support on each of its edges, through the
//! [shared repair](super::full_supports), which extends the neighbours' unary
//! costs into the edges and projects them into i. Afterwards every option of
//! i that lacked a full support costs more than zero, so unary projection
//! moves cost into c₀.
//!
//! The class mirrors toulbar2's two EAC queues:
//!
//! - **Changed nodes**, a set of nodes that lost an option or one of whose
//!   unary costs rose. Either can break the supports of the node itself and
//!   of its neighbours, whose full costs through the node rose.
//! - **Candidates**, a FIFO queue of nodes to check. When it is empty, it is
//!   refilled from the changed nodes in ascending id, each node followed by
//!   its neighbours.
//!
//! A check that finds a supported option writes nothing. A repair queues
//! every neighbour of the repaired node as a candidate.
//!
//! **Budget.** Each run allows at most `budget` repairs; checks are not
//! counted. A repair that would pass the budget is not made: the class drops
//! its queued work and ignores the rest of the run, so it exhausts. The other
//! classes still reach their fixpoint, so the run ends in the FDAC* state and
//! is never partial. The budget resets for the next run, which revisits only
//! the nodes that its own changes wake. This also ends every run on f64,
//! where rounding can make repairs that gain nothing.
//!
//! The class's only per-edge records are its own [residual full
//! supports](super::full_supports), for both endpoints of each edge, which
//! belong to the edge generation they were found on. So a created edge,
//! including one at the index of an edge that undo released, needs nothing
//! more (D17). The class never removes an option, so it never wipes out.

use campion_core::Cost;

use super::full_supports::FullSupports;
use super::{PropagatorClass, Wipeout, Worklist};
use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::working::{Adjacent, GraphChange, GraphEdge, Observer, WorkingGraph};

/// The existential projection class.
#[derive(Debug, Clone)]
pub(super) struct ExistentialProjection<C> {
    /// Nodes that lost an option or one of whose unary costs rose since the
    /// candidates were last refilled.
    changed: Bitset,
    /// Nodes to check, oldest first.
    candidates: Worklist,
    /// The most repairs a run may make.
    budget: u64,
    /// The repairs made in this run.
    repairs: u64,
    /// Whether this run ran out of budget, which stops the class until the
    /// run ends.
    is_exhausted: bool,
    /// The residual full supports of both endpoints of each edge, kept across
    /// runs and undo.
    full_supports: FullSupports<C>,
    /// Scratch space for the adjacency of the node a step repairs.
    entries: Vec<Adjacent>,
}

impl<C: Cost> ExistentialProjection<C> {
    /// Queues every node as a candidate, with `budget` repairs per run.
    pub(super) fn new<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, budget: u64) -> Self {
        let nodes = graph.node_count();
        Self {
            changed: Bitset::new(nodes),
            candidates: Worklist::full(nodes),
            budget,
            repairs: 0,
            is_exhausted: false,
            full_supports: FullSupports::default(),
            entries: Vec::new(),
        }
    }

    /// Queues every node as a candidate, in ascending id.
    pub(super) fn queue_every_node(&mut self) {
        // `changed` has a place for every node.
        for index in 0..self.changed.len() {
            self.candidates.push(index);
        }
    }

    /// Returns whether the class ran out of budget since the last
    /// [`clear`](Self::clear).
    pub(super) fn is_exhausted(&self) -> bool {
        self.is_exhausted
    }

    /// Drops all queued work and gives the next run its whole budget.
    pub(super) fn clear(&mut self) {
        self.candidates.clear();
        self.changed.clear();
        self.repairs = 0;
        self.is_exhausted = false;
    }

    /// Pops the next candidate, refilling the candidates from the changed
    /// nodes first if there are none.
    fn pop<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>) -> Option<usize> {
        if let Some(index) = self.candidates.pop() {
            return Some(index);
        }
        for index in self.changed.iter() {
            let node = NodeId::new(index);
            if !graph.is_eliminated(node) {
                self.candidates.push(index);
            }
            for entry in graph.adjacent(node) {
                self.candidates.push(entry.neighbour.index());
            }
        }
        self.changed.clear();
        self.candidates.pop()
    }
}

impl<C: Cost> PropagatorClass<C> for ExistentialProjection<C> {
    /// Marks a node that lost an option, or into one of whose unary costs an
    /// edge moved cost, as changed. Queues both endpoints of a created edge,
    /// and the endpoint across a live edge from an extended option: with
    /// exact arithmetic its full costs through the extended option do not
    /// change, but on f64 the two halves of the move round separately. Does
    /// nothing once the class has run out of budget.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        if self.is_exhausted {
            return;
        }
        match change {
            GraphChange::OptionRemoved { node, .. } => self.changed.insert(node.index()),
            GraphChange::EdgeProjected { edge, side, .. } => self.changed.insert(graph.endpoint(edge, side).index()),
            GraphChange::EdgeExtended { edge, side, .. } => {
                if graph.is_live(edge) {
                    self.candidates.push(graph.endpoint(edge, side.other()).index());
                }
            }
            GraphChange::EdgeCreated { edge } => {
                let (first, second) = graph.endpoints(edge);
                self.candidates.push(first.index());
                self.candidates.push(second.index());
            }
            GraphChange::EdgeDisconnected { .. } => {}
        }
    }

    /// Checks the next candidate, unless it is eliminated, and repairs it if
    /// no option is existentially supported and the budget allows.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        _top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        let Some(index) = self.pop(graph) else {
            return Ok(false);
        };
        let node = NodeId::new(index);
        if graph.is_eliminated(node) || is_existentially_supported(&mut self.full_supports, graph, node) {
            return Ok(true);
        }
        if self.repairs == self.budget {
            self.candidates.clear();
            self.changed.clear();
            self.is_exhausted = true;
            return Ok(true);
        }
        self.repairs += 1;
        // A repair changes costs but not the adjacency list.
        let mut entries = std::mem::take(&mut self.entries);
        entries.clear();
        entries.extend_from_slice(graph.adjacent(node));
        for entry in &entries {
            self.full_supports.give(graph, entry.edge, entry.side, blamed);
        }
        for entry in &entries {
            self.candidates.push(entry.neighbour.index());
        }
        self.entries = entries;
        Ok(true)
    }
}

/// Returns whether some live option of `node` has a unary cost not above
/// zero and, on every live edge at `node`, an option at the other end whose
/// full cost with it is not above zero, consulting and updating
/// `full_supports`.
fn is_existentially_supported<C: Cost, Obs: Observer<C>>(
    full_supports: &mut FullSupports<C>,
    graph: &WorkingGraph<'_, C, Obs>,
    node: NodeId,
) -> bool {
    graph.domain(node).iter().any(|option| {
        graph.unary_cost(node, option) <= C::ZERO
            && graph
                .adjacent(node)
                .iter()
                .all(|entry| full_supports.is_supported(graph, entry.edge, entry.side, option))
    })
}
