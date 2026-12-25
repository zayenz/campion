//! Edge projection: moves each edge's least costs into the unary costs of
//! its endpoints.
//!
//! The propagator of an edge endpoint revises each live option a of its node
//! by moving min_b C̃(a, b) over the other node's live options b from the
//! edge into c̃(a), an EPT, or by removing a with
//! [`Reason::InfiniteSupport`] if every such cost is ∞. Afterwards some b has
//! C̃(a, b) = 0, the support of a. The scan for b stops at the first live b
//! whose cost is not above zero, as toulbar2's `findSupport` does: a has a
//! support already, and nothing moves. A revision reads every option's costs
//! through one view of the edge's matrix before it moves or removes anything,
//! with the same result as revising option by option, since each write
//! touches only its own option. With unary projection, which moves the unary
//! costs on into c₀, the fixpoint is the property the literature calls AC*
//! (Larrosa & Schiex 2004).
//!
//! Each endpoint keeps the support it last found for each option, a residue,
//! and a pending set of the other node's options that were removed, or whose
//! costs an extension raised, since its last revision. Extensions come from
//! directional and existential projection, which extend unary costs into
//! edges, and from the caller. A revision then looks again only at the
//! options whose residue is pending. The residues are
//! hints and are not trailed: after an undo they may be wrong, so the
//! engine trusts them only under the graph's history token of its last
//! fixpoint, and otherwise has the class check every residue it revises
//! before trusting it again. Only a removal or an extension can take away a
//! support, and both make the residue pending, so a revision from the pending
//! set changes the graph exactly as a revision of every option would, and the
//! hints never change a result.
//!
//! Undo can release a created edge and a later reduction can create another
//! at its index, so each endpoint record belongs to the edge generation it was
//! set up for.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist, endpoint_at, endpoint_index};
use crate::bitset::Bitset;
use crate::reduction::at_least_zero;
use crate::working::{
    AtFirst, AtSecond, EdgeGeneration, GraphChange, GraphEdge, Observer, Orientation, Reason, ReparametrisedLine, Side,
    WorkingGraph,
};

/// The edge projection class.
#[derive(Debug, Clone)]
pub(super) struct EdgeProjection<C> {
    /// Edge endpoints whose options are to be revised, numbered by
    /// [`endpoint_index`].
    queue: Worklist,
    /// The state of each endpoint, numbered as in `queue`.
    endpoints: Vec<Endpoint>,
    /// The current era of residues; an endpoint verified in an earlier era
    /// checks its residues before trusting them.
    era: u64,
    /// Scratch space for the pending set of the endpoint being revised.
    pending: Bitset,
    /// Scratch space for what a revision found for each option it looked at.
    findings: Vec<Finding<C>>,
}

/// What a revision found for one option of its endpoint.
#[derive(Debug, Clone, Copy)]
struct Finding<C> {
    own: usize,
    /// The support and the least cost that [`least_cost`] returned, or `None`
    /// if every cost is ∞.
    support: Option<(usize, C)>,
}

/// What edge projection keeps for one endpoint of an edge.
#[derive(Debug, Clone)]
struct Endpoint {
    /// The options of the other node that were removed, or whose costs an
    /// extension raised, since the last revision.
    pending: Bitset,
    /// For each option of this endpoint's node, the option of the other node
    /// that last supported it.
    residues: Vec<usize>,
    /// The era in which every residue of a live option was last checked, or
    /// zero if never.
    verified: u64,
    /// The generation of the edge this endpoint was set up for.
    generation: EdgeGeneration,
}

impl Endpoint {
    /// Returns the state of the `side` endpoint of `edge` before any revision.
    fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge, side: Side) -> Self {
        let node = graph.endpoint(edge, side);
        let partner = graph.endpoint(edge, side.other());
        Self {
            pending: Bitset::new(graph.domain(partner).len()),
            residues: vec![0; graph.domain(node).len()],
            verified: 0,
            generation: graph.edge_generation(edge),
        }
    }
}

impl<C: Cost> EdgeProjection<C> {
    /// Queues both endpoints of every live edge for a revision of every
    /// option.
    pub(super) fn new<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let mut class = Self {
            queue: Worklist::default(),
            endpoints: Vec::new(),
            era: 1,
            pending: Bitset::new(0),
            findings: Vec::new(),
        };
        for index in 0..graph.edge_count() {
            class.reset(graph, GraphEdge::new(index));
        }
        class
    }

    /// Starts a new era, after which every endpoint checks its residues
    /// before trusting them. The engine calls this when the graph may have
    /// changed in ways the class was not told of.
    pub(super) fn distrust_supports(&mut self) {
        self.era += 1;
    }

    /// Drops all queued work.
    pub(super) fn clear(&mut self) {
        while let Some(index) = self.queue.pop() {
            self.endpoints[index].pending.clear();
        }
    }

    /// Sets up both endpoints of `edge` for its generation, which replaces
    /// the records of an edge that undo released at its index, and queues
    /// them if the edge is live.
    fn reset<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, edge: GraphEdge) {
        for side in [Side::First, Side::Second] {
            let index = endpoint_index(edge, side);
            let endpoint = Endpoint::new(graph, edge, side);
            match self.endpoints.get_mut(index) {
                Some(slot) => *slot = endpoint,
                None => {
                    assert_eq!(
                        index,
                        self.endpoints.len(),
                        "edge projection is told of every created edge"
                    );
                    self.endpoints.push(endpoint);
                }
            }
            if graph.is_live(edge) {
                self.queue.push(index);
            }
        }
    }

    /// Marks `option` of the other node as pending at the endpoint numbered
    /// `index`, and queues it, if the endpoint is set up for its edge.
    ///
    /// The engine passes on changes oldest first but against the graph after
    /// all of them, so a removal can reach an edge created after it, whose
    /// index may still hold the records of an edge that undo released. The
    /// new edge's creation, passed on later, sets up its endpoints and queues
    /// a revision of every option, so the mark is skipped. Acting on it would
    /// queue the endpoint early, and after an undo the queue order, and with
    /// it the result, would depend on what ran before.
    fn mark_pending<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, index: usize, option: usize) {
        if self.is_set_up(graph, index) {
            self.endpoints[index].pending.insert(option);
            self.queue.push(index);
        }
    }

    /// Returns whether the endpoint numbered `index` is set up for the edge
    /// that holds its edge index now.
    fn is_set_up<Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>, index: usize) -> bool {
        let (edge, _) = endpoint_at(index);
        self.endpoints
            .get(index)
            .is_some_and(|endpoint| endpoint.generation == graph.edge_generation(edge))
    }

    /// Revises the endpoint numbered `index` if its edge is live: every
    /// option if it is not verified in this era, and otherwise the options
    /// whose residue is pending. Afterwards it is verified in this era.
    fn revise<Obs: Observer<C>>(&mut self, graph: &mut WorkingGraph<'_, C, Obs>, index: usize) -> Result<(), Wipeout> {
        let (edge, side) = endpoint_at(index);
        let endpoint = &mut self.endpoints[index];
        self.pending.clone_from(&endpoint.pending);
        endpoint.pending.clear();
        if !graph.is_live(edge) {
            return Ok(());
        }
        let scope = if endpoint.verified == self.era {
            Scope::Pending(&self.pending)
        } else {
            Scope::Unsupported
        };
        let mut findings = std::mem::take(&mut self.findings);
        findings.clear();
        match side {
            Side::First => revise_oriented::<_, _, AtFirst>(graph, edge, endpoint, scope, &mut findings),
            Side::Second => revise_oriented::<_, _, AtSecond>(graph, edge, endpoint, scope, &mut findings),
        }
        endpoint.verified = self.era;
        let node = graph.endpoint(edge, side);
        if graph.domain(node).count() == 0 {
            self.findings = findings;
            return Err(Wipeout { node });
        }
        for finding in findings.iter().filter(|finding| finding.support.is_none()) {
            for entry in graph.adjacent(node) {
                self.mark_pending(graph, endpoint_index(entry.edge, entry.side.other()), finding.own);
            }
        }
        self.findings = findings;
        Ok(())
    }
}

impl<C: Cost> PropagatorClass<C> for EdgeProjection<C> {
    /// Marks a removed option as pending at the far endpoint of each live
    /// edge of its node. Marks an extended option as pending at the far
    /// endpoint of its edge, and has the near endpoint, whose option lost its
    /// support, check every residue. Sets up and queues a created edge.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            GraphChange::OptionRemoved { node, option } => {
                for entry in graph.adjacent(node) {
                    self.mark_pending(graph, endpoint_index(entry.edge, entry.side.other()), option);
                }
            }
            GraphChange::EdgeExtended { edge, side, option } => {
                if graph.is_live(edge) {
                    let index = endpoint_index(edge, side);
                    debug_assert!(
                        self.is_set_up(graph, index),
                        "an edge's creation is passed on before its extensions"
                    );
                    self.mark_pending(graph, endpoint_index(edge, side.other()), option);
                    self.endpoints[index].verified = 0;
                    self.queue.push(index);
                }
            }
            GraphChange::EdgeCreated { edge } => self.reset(graph, edge),
            // A projection only lowers the edge's costs, and a disconnected
            // edge is not revised.
            GraphChange::EdgeProjected { .. } | GraphChange::EdgeDisconnected { .. } => {}
        }
    }

    /// Revises the next queued endpoint.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        _top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        let Some(index) = self.queue.pop() else {
            return Ok(false);
        };
        let (edge, _) = endpoint_at(index);
        if graph.is_live(edge) {
            *blamed = Some(edge);
        }
        self.revise(graph, index)?;
        Ok(true)
    }
}

/// The options of an endpoint whose support a revision looks for again.
#[derive(Debug, Clone, Copy)]
enum Scope<'p> {
    /// Those whose residue is in this pending set.
    Pending(&'p Bitset),
    /// Those whose residue no longer supports them.
    Unsupported,
}

/// Finds a new support for each live option of the endpoint `O` of `edge`
/// in `scope`. Moves the least cost with the other node's live options into
/// the option's unary cost and records the option [`least_cost`] returns as
/// its residue, or removes the option if every such cost is ∞. Lists what it
/// found in `findings`, in option order.
///
/// It reads every option's costs through one matrix view first and writes
/// afterwards, in option order. The writes for an option touch only its own
/// Δ, unary cost, liveness and residue, which the reads for another option do
/// not look at, since an edge joins two distinct nodes. So the graph changes,
/// and the events come, exactly as if each option were read and written in
/// turn.
fn revise_oriented<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    endpoint: &mut Endpoint,
    scope: Scope<'_>,
    findings: &mut Vec<Finding<C>>,
) {
    let node = graph.endpoint(edge, O::SIDE);
    let partner = graph.endpoint(edge, O::SIDE.other());
    debug_assert_ne!(node, partner, "an edge joins two distinct nodes");
    let matrix = graph.reparametrised::<O>(edge);
    let partners = graph.domain(partner);
    for own in graph.domain(node).iter() {
        let line = matrix.line(own);
        let residue = endpoint.residues[own];
        let is_in_scope = match scope {
            Scope::Pending(pending) => pending.contains(residue),
            Scope::Unsupported => !is_support(&line, partners, residue),
        };
        if is_in_scope {
            findings.push(Finding {
                own,
                support: least_cost(&line, partners),
            });
        }
    }
    for &Finding { own, ref support } in findings.iter() {
        match support {
            Some((support, least)) => {
                graph.project_edge(edge, O::SIDE, own, at_least_zero(least.clone()));
                endpoint.residues[own] = *support;
            }
            None => {
                graph.remove_option(node, own, Reason::InfiniteSupport { edge });
            }
        }
    }
}

/// Returns whether `other` is a live option of the partner, one of
/// `partners`, and supports the option of `line`: whether their
/// reparametrised cost is zero. On f64 a cost a rounding error below zero
/// counts as zero.
fn is_support<C: Cost, O: Orientation>(line: &ReparametrisedLine<'_, C, O>, partners: &Bitset, other: usize) -> bool {
    if !partners.contains(other) {
        return false;
    }
    let cost = line.cost(other);
    !cost.is_infinite() && cost <= C::ZERO
}

/// Returns a live option of the partner, one of `partners`, and its cost
/// with the option of `line`: the first in domain order whose cost is finite
/// and not above zero, a support already, or else the lowest at the least
/// finite cost. Returns `None` if every such cost is ∞.
///
/// Either way the caller projects the same amount, the least cost or zero,
/// so stopping at the first support changes only which support becomes the
/// residue.
fn least_cost<C: Cost, O: Orientation>(line: &ReparametrisedLine<'_, C, O>, partners: &Bitset) -> Option<(usize, C)> {
    let mut least: Option<(usize, C)> = None;
    for other in partners.iter() {
        let cost = line.cost(other);
        if cost.is_infinite() {
            continue;
        }
        if cost <= C::ZERO {
            return Some((other, cost));
        }
        if least.as_ref().is_none_or(|(_, lowest)| cost < *lowest) {
            least = Some((other, cost));
        }
    }
    least
}
