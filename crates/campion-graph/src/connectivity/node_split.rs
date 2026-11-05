use campion_core::Cost;

use crate::flow::{self, Network};
use crate::{ArcId, Digraph, EdgeId, NodeId};

const TOO_LARGE: &str = "the ids of a split must fit in a u32";

/// A network with each node split in two, as the
/// [module documentation](super#vertex-disjoint-paths) describes. Edge `v` of the split
/// is the arc through node `v`, and the edges after those stand for arcs of the network.
pub(super) struct NodeSplit {
    pub(super) graph: Digraph,
    /// Per split edge after those through nodes, the arc of the network it stands for.
    origins: Vec<ArcId>,
    node_count: u32,
}

/// Returns the split node that the edges into `node` reach.
pub(super) fn entry(node: NodeId) -> NodeId {
    NodeId::new(2 * id(node))
}

/// Returns the split node that the edges out of `node` leave.
pub(super) fn exit(node: NodeId) -> NodeId {
    NodeId::new(2 * id(node) + 1)
}

fn id(node: NodeId) -> u32 {
    node.index() as u32
}

/// What a cut of a split holds, in the terms of the network.
pub(super) struct OriginalCut {
    pub(super) nodes: Vec<NodeId>,
    pub(super) edges: Vec<EdgeId>,
}

impl NodeSplit {
    pub(super) fn new(network: Network<'_>) -> Self {
        let node_count = network.node_count();
        let split_nodes = node_count.checked_mul(2).expect(TOO_LARGE);
        let nodes = (0..node_count).map(NodeId::new);
        let mut sources: Vec<u32> = nodes.clone().map(|node| id(entry(node))).collect();
        let mut targets: Vec<u32> = nodes.map(|node| id(exit(node))).collect();
        let mut origins = Vec::new();
        for (index, &[first, second]) in network.edges().iter().enumerate() {
            if first == second {
                continue;
            }
            let forward = ArcId::new(2 * index as u32);
            let arcs = [(first, second, forward), (second, first, forward.rev())];
            let count = if network.is_directed() { 1 } else { 2 };
            for (tail, head, arc) in arcs.into_iter().take(count) {
                sources.push(id(exit(tail)));
                targets.push(id(entry(head)));
                origins.push(arc);
            }
        }
        Self {
            graph: Digraph::from_edges(split_nodes, &sources, &targets).expect(TOO_LARGE),
            origins,
            node_count,
        }
    }

    /// Returns a capacity of 1 through each node and an infinite one on every other edge.
    pub(super) fn capacities(&self) -> Vec<i64> {
        let mut capacities = vec![i64::INFINITY; self.graph.edge_count() as usize];
        capacities[..self.node_count as usize].fill(1);
        capacities
    }

    /// Returns [`capacities`](Self::capacities), with a capacity of 1 on the edges from
    /// `source` straight to `sink`, so that the flow has a finite value.
    pub(super) fn capacities_with_finite_direct_arcs(&self, source: NodeId, sink: NodeId) -> Vec<i64> {
        let mut capacities = self.capacities();
        for &arc in self.graph.out_arcs(exit(source)) {
            if self.graph.head(arc) == entry(sink) {
                capacities[arc.edge().index()] = 1;
            }
        }
        capacities
    }

    /// Returns the flow network of the split, between two split nodes that are different
    /// by construction.
    pub(super) fn network<'a>(
        &'a self,
        capacities: &'a [i64],
        source: NodeId,
        sink: NodeId,
    ) -> flow::Instance<'a, i64> {
        flow::Instance::directed(&self.graph, capacities, source, sink)
            .expect("the terminals of a split differ, and its finite capacities are in range")
    }

    /// Returns `path` of the split as a path of the network, without the arcs through
    /// nodes.
    pub(super) fn original_path(&self, path: &[ArcId]) -> Vec<ArcId> {
        path.iter()
            .filter_map(|arc| arc.edge().index().checked_sub(self.node_count as usize))
            .map(|position| self.origins[position])
            .collect()
    }

    /// Returns what crosses out of `source_side` of the split. The edges among that are
    /// finite, so they are the edges from the source straight to the sink.
    pub(super) fn cut(&self, source_side: &[bool]) -> OriginalCut {
        let mut cut = OriginalCut {
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        for (index, &[tail, head]) in self.graph.edges().iter().enumerate() {
            if !source_side[tail.index()] || source_side[head.index()] {
                continue;
            }
            match index.checked_sub(self.node_count as usize) {
                None => cut.nodes.push(NodeId::new(index as u32)),
                Some(position) => cut.edges.push(self.origins[position].edge()),
            }
        }
        cut
    }
}
