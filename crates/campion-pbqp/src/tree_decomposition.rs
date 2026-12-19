//! A min-fill elimination order and tree decomposition of an instance's
//! interaction graph.
//!
//! The interaction graph has a node for each PBQP node and joins two nodes
//! when an edge joins them. [`min_fill`] builds it as a
//! [`campion_graph::Graph`] and takes campion-graph's
//! [min-fill decomposition](campion_graph::tree_decomposition::min_fill), so
//! the order, its ties and its bags are exactly that crate's, with the nodes
//! renamed back to PBQP nodes. Local search neighbourhoods use the bags,
//! dynamic programming the order, and exact elimination the width:
//!
//! ```
//! use campion_pbqp::{Instance, NodeId};
//! use campion_pbqp::tree_decomposition::min_fill;
//!
//! // Four nodes in a cycle need one fill edge, which gives width 2.
//! let mut builder = Instance::<i64>::builder();
//! let nodes: Vec<NodeId> = (0..4).map(|_| builder.add_node(vec![0, 1])).collect::<Result<_, _>>()?;
//! let matrix = builder.add_matrix(2, 2, vec![0, 1, 1, 0])?;
//! for (index, &node) in nodes.iter().enumerate() {
//!     builder.add_edge(node, nodes[(index + 1) % 4], matrix)?;
//! }
//! let decomposition = min_fill(&builder.build()?);
//!
//! assert_eq!(decomposition.width(), 2);
//! assert_eq!(decomposition.order.len(), 4);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```
//!
//! Parallel edges join their nodes once. Of the nodes that add the fewest
//! fill edges, the one with the lowest id goes first, so the result depends
//! only on which nodes are joined, not on the order or number of the edges.
//! An instance without edges gets one bag per node and width 0.

use campion_core::Cost;
use campion_graph::Graph;

use crate::model::{Instance, NodeId};
use crate::search::Control;

/// A tree of bags of PBQP nodes, from eliminating every node in `order`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TreeDecomposition {
    /// Every node once, in the order of elimination.
    pub order: Vec<NodeId>,
    /// The bags, in which bag `i` holds `order[i]` and its later neighbours
    /// in the fill graph, in ascending order.
    pub bags: Vec<Vec<NodeId>>,
    /// The tree's edges, each joining two bags by their index in `bags`.
    pub edges: Vec<[usize; 2]>,
}

impl TreeDecomposition {
    /// Returns the size of the largest bag minus one, or zero if there are no
    /// bags.
    pub fn width(&self) -> usize {
        let largest = self.bags.iter().map(Vec::len).max().unwrap_or(0);
        largest.saturating_sub(1)
    }
}

/// Returns campion-graph's min-fill elimination order of the interaction
/// graph of `instance`, with its tree decomposition.
pub fn min_fill<C: Cost>(instance: &Instance<C>) -> TreeDecomposition {
    min_fill_until(instance, None).expect("a decomposition without a stop reaches its end")
}

/// [`min_fill`] that asks `stop`, if any, whether to go on before it scores
/// the nodes and before each elimination, through campion-graph's
/// [`min_fill_until`](campion_graph::tree_decomposition::min_fill_until), and
/// returns `None` once it must stop. Between two looks it eliminates one node
/// and rescores the nodes whose fill count that elimination changed.
pub(crate) fn min_fill_until<C: Cost>(instance: &Instance<C>, stop: Option<&Control>) -> Option<TreeDecomposition> {
    let nodes: Vec<NodeId> = (0..instance.node_count()).map(NodeId::new).collect();
    let joined = instance.edges().iter().map(|edge| [edge.first(), edge.second()]);
    min_fill_of_until(&nodes, joined, || stop.is_some_and(Control::must_stop))
}

/// Returns the min-fill decomposition of the graph on `nodes`, which must be
/// in ascending order, whose edges join each pair in `joined`. Both nodes of
/// every pair must be in `nodes`.
///
/// `nodes[i]` is node `i` of the graph that campion-graph sees, so its ties
/// by lowest id are ties by lowest PBQP node id. A solver working on a
/// reduced graph passes its remaining nodes and the pairs its live edges
/// join, rather than [`min_fill`]'s view of the whole instance.
pub(crate) fn min_fill_of(nodes: &[NodeId], joined: impl IntoIterator<Item = [NodeId; 2]>) -> TreeDecomposition {
    min_fill_of_until(nodes, joined, || false).expect("a decomposition without a stop reaches its end")
}

/// [`min_fill_of`] that calls `should_stop` as campion-graph's
/// [`min_fill_until`](campion_graph::tree_decomposition::min_fill_until)
/// does, and returns `None` once it returns `true`.
fn min_fill_of_until(
    nodes: &[NodeId],
    joined: impl IntoIterator<Item = [NodeId; 2]>,
    should_stop: impl FnMut() -> bool,
) -> Option<TreeDecomposition> {
    debug_assert!(nodes.is_sorted(), "the nodes are in ascending order");
    let graph_node = |node: NodeId| {
        let index = nodes.binary_search(&node).expect("both nodes of a pair are listed");
        u32::try_from(index).expect("an instance in memory has fewer than 2³² nodes")
    };
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = joined
        .into_iter()
        .map(|[first, second]| (graph_node(first), graph_node(second)))
        .unzip();
    let node_count = u32::try_from(nodes.len()).expect("an instance in memory has fewer than 2³² nodes");
    let graph = Graph::from_edges(node_count, &firsts, &seconds)
        .expect("the endpoints are graph nodes and an instance in memory has fewer than 2³¹ edges");

    let elimination = campion_graph::tree_decomposition::min_fill_until(&graph, should_stop)?;
    let pbqp_node = |node: &campion_graph::NodeId| nodes[node.index()];
    Some(TreeDecomposition {
        order: elimination.order.iter().map(pbqp_node).collect(),
        bags: elimination
            .decomposition
            .bags
            .iter()
            .map(|bag| bag.iter().map(pbqp_node).collect())
            .collect(),
        edges: elimination.decomposition.edges,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The remaining nodes of a reduced instance keep their PBQP ids, and
    /// their ids order the ties.
    #[test]
    fn a_subset_of_nodes_keeps_its_ids() {
        let [two, five, seven] = [2, 5, 7].map(NodeId::new);
        let decomposition = min_fill_of(&[two, five, seven], [[seven, two], [two, five]]);

        assert_eq!(decomposition.order, [five, two, seven]);
        assert_eq!(decomposition.bags, [vec![two, five], vec![two, seven], vec![seven]]);
        assert_eq!(decomposition.width(), 1);
    }
}
