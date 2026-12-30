//! Unary projection: moves each node's least unary cost into c₀ and prunes
//! the options whose cost reaches the upper bound.
//!
//! The propagator of a node removes its options with an ∞ unary cost, with
//! [`Reason::InfiniteUnary`], and those with c₀ + c̃(a) ≥ top, with
//! [`Reason::Bound`], then moves its least live reparametrised unary cost
//! into c₀, an EPT that raises the lower bound. At its fixpoint every node
//! has a live option of zero unary cost and none that reaches `top`, the
//! property Larrosa & Schiex 2004 call NC* (Definition 17).
//!
//! A node is revisited when it loses an option or an edge moves cost into
//! one of its unary costs. A rise in c₀ or a lower `top` can prune at nodes
//! that nothing woke, so when its queue empties the class reads the nodes
//! that can now prune from the graph's bucket index. A pruning scope limits
//! those reads to its nodes, so that a search of one component of the graph
//! never prunes another under a cutoff that holds only for its own.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist};
use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::reduction::at_least_zero;
use crate::working::{GraphChange, GraphEdge, Observer, Reason, UnaryCostRange, WorkingGraph};

/// The unary projection class.
#[derive(Debug, Clone)]
pub(super) struct UnaryProjection<C> {
    /// Nodes whose propagator is to run.
    nodes: Worklist,
    /// c₀ when this run last pruned the nodes that the buckets name, or
    /// `None` before it did. The upper bound may have fallen and the graph
    /// may have been undone since the run before, so each run prunes them
    /// once, and again whenever c₀ rises.
    pruned_at: Option<C>,
    /// The nodes that the buckets' reads may prune, or `None` for every
    /// node. Unlike the queued work, it persists across runs.
    scope: Option<Bitset>,
}

impl<C: Cost> UnaryProjection<C> {
    /// Queues every node.
    pub(super) fn new<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        Self {
            nodes: Worklist::full(graph.node_count()),
            pruned_at: None,
            scope: None,
        }
    }

    /// Limits the nodes that the buckets' reads prune to `scope`, or lifts
    /// the limit with `None`, and returns the scope before.
    pub(super) fn set_scope(&mut self, scope: Option<Bitset>) -> Option<Bitset> {
        std::mem::replace(&mut self.scope, scope)
    }

    /// Returns the nodes that the buckets' reads may prune, or `None` for
    /// every node.
    pub(super) fn scope(&self) -> Option<&Bitset> {
        self.scope.as_ref()
    }

    /// Runs the propagator of `node`, unless it is eliminated: prunes it,
    /// moves its least cost into c₀ and files it in the bucket of its largest
    /// cost.
    fn revise<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        node: NodeId,
        top: C,
    ) -> Result<(), Wipeout> {
        if graph.is_eliminated(node) {
            return Ok(());
        }
        let range = prune(graph, node, top)?;
        let amount = at_least_zero(range.least);
        graph.project_unary(node, amount.clone());
        // Projecting zero changes no cost, so the largest cost still holds.
        if amount == C::ZERO {
            graph.refile_with_largest(node, range.largest);
        } else {
            graph.refile(node);
        }
        Ok(())
    }

    /// Prunes the nodes in scope whose largest cost may reach `top` from c₀,
    /// as the buckets tell, refiles them, and queues each that lost an option, whose
    /// least cost may have risen.
    fn prune_reaching<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        top: C,
    ) -> Result<(), Wipeout> {
        let constant = graph.constant();
        self.pruned_at = Some(constant.clone());
        let mut reaching = graph.nodes_reaching(top.clone().minus(constant));
        if let Some(scope) = &self.scope {
            reaching.intersect_with(scope);
        }
        for index in reaching.iter() {
            let node = NodeId::new(index);
            if graph.is_eliminated(node) {
                continue;
            }
            let options = graph.domain(node).count();
            let range = prune(graph, node, top.clone())?;
            graph.refile_with_largest(node, range.largest);
            if graph.domain(node).count() < options {
                self.nodes.push(index);
            }
        }
        Ok(())
    }

    /// Returns whether the nodes that the buckets name may have options to
    /// prune that no revision has seen.
    fn is_pruning_due<Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>, top: C) -> bool {
        !top.is_infinite()
            && self
                .pruned_at
                .as_ref()
                .is_none_or(|constant| graph.constant() > *constant)
    }

    /// Drops all queued work and forgets this run's pruning.
    pub(super) fn clear(&mut self) {
        self.nodes.clear();
        self.pruned_at = None;
    }
}

impl<C: Cost> PropagatorClass<C> for UnaryProjection<C> {
    /// Queues a node that lost an option or into one of whose unary costs an
    /// edge moved cost, unless it is eliminated.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        let node = match change {
            GraphChange::OptionRemoved { node, .. } => node,
            GraphChange::EdgeProjected { edge, side, .. } => graph.endpoint(edge, side),
            GraphChange::EdgeDisconnected { .. }
            | GraphChange::EdgeCreated { .. }
            | GraphChange::EdgeExtended { .. } => {
                return;
            }
        };
        if !graph.is_eliminated(node) {
            self.nodes.push(node.index());
        }
    }

    /// Revises the next queued node, or else prunes the nodes that the
    /// buckets name if c₀ has risen since this run last did.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        top: C,
        _blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        if let Some(index) = self.nodes.pop() {
            self.revise(graph, NodeId::new(index), top)?;
        } else if self.is_pruning_due(graph, top.clone()) {
            self.prune_reaching(graph, top)?;
        } else {
            return Ok(false);
        }
        Ok(true)
    }
}

/// Removes the live options of `node` whose unary cost is ∞, or whose cost
/// plus c₀ reaches `top`, and returns the least and the largest cost of
/// those left. Returns a [`Wipeout`] if none is left.
///
/// One scan finds both costs, and a second runs only when the first shows
/// that some option may go.
fn prune<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
    top: C,
) -> Result<UnaryCostRange<C>, Wipeout> {
    let mut range = graph.unary_cost_range(node);
    if may_prune(graph, range.largest.clone(), top.clone()) {
        remove_reaching_top(graph, node, top);
        range = graph.unary_cost_range(node);
    }
    if graph.domain(node).count() == 0 {
        return Err(Wipeout { node });
    }
    Ok(range)
}

/// Returns whether some live option of a node whose largest cost is
/// `largest` may have an ∞ unary cost or one that reaches `top` from c₀:
/// whether the largest does. Adding c₀ is monotone, so no smaller cost
/// reaches `top` if the largest does not.
fn may_prune<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, largest: C, top: C) -> bool {
    largest.is_infinite() || (!top.is_infinite() && graph.constant().plus(largest) >= top)
}

/// Removes the live options of `node` whose unary cost is ∞, or whose cost
/// plus c₀ reaches `top`.
fn remove_reaching_top<C: Cost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, node: NodeId, top: C) {
    for option in 0..graph.domain(node).len() {
        if !graph.domain(node).contains(option) {
            continue;
        }
        let cost = graph.unary_cost(node, option);
        if cost.is_infinite() {
            graph.remove_option(node, option, Reason::InfiniteUnary);
        } else if !top.is_infinite() && graph.constant().plus(cost) >= top {
            graph.remove_option(node, option, Reason::Bound { top: top.clone() });
        }
    }
}
