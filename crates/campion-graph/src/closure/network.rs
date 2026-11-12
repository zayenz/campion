use campion_core::Cost;

use crate::flow::{self, FlowError, FlowStatus, FlowWorkspace};
use crate::{Digraph, NodeId};

const TOO_LARGE: &str = "the ids of a closure network must fit in a u32";

/// Picard's network over some items and their dependencies, as the
/// [module documentation](super#maximum-weight-closure) describes. Nodes below the item
/// count are the items, and the two after them are the source and the sink. Edges are the
/// dependencies, then an edge from the source to each item, then one from each item to
/// the sink.
pub(super) struct ClosureNetwork {
    graph: Digraph,
    /// Per edge, its capacity for the weights of the last solve.
    capacities: Vec<i64>,
    item_count: u32,
}

/// A minimum cut of a [`ClosureNetwork`], which borrows the workspace that found it.
pub(super) struct ClosureCut<'a> {
    pub(super) value: i64,
    /// Per item, whether it is in the closure, which is the source side of the minimum
    /// cut closest to the source.
    pub(super) members: &'a [bool],
}

impl ClosureNetwork {
    /// Builds the network for `item_count` items, in which the item at the tail of each
    /// of `dependencies` needs the item at its head.
    pub(super) fn new(item_count: u32, dependencies: &[[NodeId; 2]]) -> Self {
        let source = item_count;
        let sink = item_count.checked_add(1).expect(TOO_LARGE);
        let items = 0..item_count;
        let dependency_tails = dependencies.iter().map(|[tail, _]| tail.index() as u32);
        let dependency_heads = dependencies.iter().map(|[_, head]| head.index() as u32);
        let tails: Vec<u32> = dependency_tails
            .chain(items.clone().map(|_| source))
            .chain(items.clone())
            .collect();
        let heads: Vec<u32> = dependency_heads
            .chain(items.clone())
            .chain(items.map(|_| sink))
            .collect();
        let mut capacities = vec![i64::INFINITY; tails.len()];
        capacities[dependencies.len()..].fill(0);
        Self {
            graph: Digraph::from_edges(sink + 1, &tails, &heads).expect(TOO_LARGE),
            capacities,
            item_count,
        }
    }

    /// Finds a maximum-weight closure for one weight per item, none of them infinite, and
    /// returns its cut, or [`FlowError::Overflow`] if the weights are past the range of
    /// [`flow`].
    pub(super) fn solve<'w>(
        &mut self,
        weights: &[i64],
        workspace: &'w mut FlowWorkspace<i64>,
    ) -> Result<ClosureCut<'w>, FlowError> {
        let item_count = self.item_count as usize;
        let first_terminal_arc = self.capacities.len() - 2 * item_count;
        let (source_arcs, sink_arcs) = self.capacities[first_terminal_arc..].split_at_mut(item_count);
        for ((source_arc, sink_arc), &weight) in source_arcs.iter_mut().zip(sink_arcs).zip(weights) {
            *source_arc = weight.max(0);
            *sink_arc = -weight.min(0);
        }
        let (source, sink) = (NodeId::new(self.item_count), NodeId::new(self.item_count + 1));
        let instance = flow::Instance::directed(&self.graph, &self.capacities, source, sink)?;
        let status = workspace.maximum_flow(&instance);
        assert_eq!(status, FlowStatus::Optimal, "the arcs at the terminals are finite");
        Ok(ClosureCut {
            value: workspace.value(),
            members: &workspace.closest_to_source()[..item_count],
        })
    }
}
