//! Dominator trees against a node-deletion oracle, and the low-high checker against wrong
//! claims.

use campion_graph::brute_force::{self, MAX_REACHABILITY_NODES};
use campion_graph::dominators::{DominatorWorkspace, Instance, RefusedView, UnknownRoot, Violation, dominator_tree};
use campion_graph::generators::directed_gnm;
use campion_graph::{Digraph, EdgeId, Mask, NodeId, View, ViewError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

const PATH_NODES: u32 = 1_000_000;

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

fn ids(nodes: &[u32]) -> Vec<NodeId> {
    nodes.iter().copied().map(NodeId::new).collect()
}

/// Immediate dominators written as `-1` for none and a node id otherwise.
fn dominators(entries: &[i32]) -> Vec<Option<NodeId>> {
    entries
        .iter()
        .map(|&entry| u32::try_from(entry).ok().map(NodeId::new))
        .collect()
}

fn instance(graph: &Digraph, root: u32) -> Instance<'_> {
    Instance::new(graph, NodeId::new(root)).unwrap()
}

/// Solves `graph` from `root`, confirms the result with the checker, and returns the
/// immediate dominators.
fn checked_dominators(graph: &Digraph, root: u32) -> Vec<Option<NodeId>> {
    let instance = instance(graph, root);
    let tree = dominator_tree(&instance);
    assert_eq!(
        instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order),
        Ok(())
    );
    tree.immediate_dominators
}

/// Returns the sum of the depths in the tree that `dominators` gives, which must have no
/// cycle.
fn depth_sum(dominators: &[Option<NodeId>]) -> u64 {
    let depth = |mut node: NodeId| {
        let mut depth = 0;
        while let Some(parent) = dominators[node.index()] {
            depth += 1;
            node = parent;
        }
        depth
    };
    (0..dominators.len() as u32).map(|node| depth(NodeId::new(node))).sum()
}

/// A digraph of up to `max_nodes` nodes that can have self-loops and parallel edges, with
/// a root.
fn rooted_digraph(max_nodes: u32) -> impl Strategy<Value = (Digraph, u32)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize);
        (pairs, 0..nodes).prop_map(move |(pairs, root)| (digraph(nodes, &pairs), root))
    })
}

/// Returns `graph` with its edges in another order.
fn with_edges_shuffled(graph: &Digraph, salt: u64) -> Digraph {
    let pairs: Vec<(u32, u32)> = shuffled(graph.edges().len(), salt)
        .into_iter()
        .map(|position| {
            let [source, target] = graph.edges()[position];
            (source.index() as u32, target.index() as u32)
        })
        .collect();
    digraph(graph.node_count(), &pairs)
}

/// Returns a mask of `len` flags that hides each index whose bit in `hidden` is set.
fn mask_hiding(len: u32, hidden: u64) -> Mask {
    let mut mask = Mask::showing_all(len);
    for index in (0..len as usize).filter(|&index| hidden >> (index % 64) & 1 == 1) {
        mask.hide(index);
    }
    mask
}

/// Returns a graph of the same nodes and only the edges that `view` shows.
fn visible_subgraph(graph: &Digraph, view: View<'_>) -> Digraph {
    let pairs: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .enumerate()
        .filter(|&(edge, &[source, target])| {
            let shows = |mask: Option<&Mask>, index: usize| mask.is_none_or(|mask| mask.shows(index));
            shows(view.edges, edge) && shows(view.nodes, source.index()) && shows(view.nodes, target.index())
        })
        .map(|(_, &[source, target])| (source.index() as u32, target.index() as u32))
        .collect();
    digraph(graph.node_count(), &pairs)
}

/// Figure 10 of Georgiadis and Tarjan, with s, a, b, c, d, e, f and g as nodes 0 to 7.
fn figure_ten() -> Digraph {
    let (s, a, b, c, d, e, f, g) = (0, 1, 2, 3, 4, 5, 6, 7);
    let arcs = [
        (s, a),
        (s, d),
        (d, b),
        (d, f),
        (b, a),
        (b, e),
        (b, g),
        (a, e),
        (g, e),
        (g, f),
        (g, c),
        (c, g),
        (f, c),
    ];
    digraph(8, &arcs)
}

fn diamond() -> Digraph {
    digraph(4, &[(0, 1), (0, 2), (1, 3), (2, 3)])
}

#[test]
fn the_join_of_a_diamond_is_dominated_by_the_root_alone() {
    let tree = dominator_tree(&instance(&diamond(), 0));

    assert_eq!(tree.immediate_dominators, dominators(&[-1, 0, 0, 0]));
    assert_eq!(tree.depth_sum, 3);
    assert_eq!(tree.low_high_order[0], NodeId::new(0));
}

#[test]
fn the_papers_example_has_its_dominator_tree_and_low_high_orders() {
    let graph = figure_ten();
    let instance = instance(&graph, 0);

    let tree = dominator_tree(&instance);

    // s dominates d, e and a, and d dominates b, g, c and f.
    assert_eq!(tree.immediate_dominators, dominators(&[-1, 0, 4, 4, 0, 0, 4, 4]));
    assert_eq!(tree.depth_sum, 11);
    assert_eq!(
        instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order),
        Ok(())
    );
    // The paper's own order: s, d, b, g, c, f, e and a.
    let paper = ids(&[0, 4, 2, 7, 3, 6, 5, 1]);
    assert_eq!(instance.check_low_high(&tree.immediate_dominators, &paper), Ok(()));
}

#[test]
fn a_node_the_root_cannot_reach_has_no_dominator_and_no_place_in_the_order() {
    // Node 3 reaches node 1 by way of node 2, but nothing reaches nodes 2 and 3.
    let graph = digraph(4, &[(0, 1), (2, 1), (3, 2)]);

    let tree = dominator_tree(&instance(&graph, 0));

    assert_eq!(tree.immediate_dominators, dominators(&[-1, 0, -1, -1]));
    assert_eq!(tree.low_high_order, ids(&[0, 1]));
    assert_eq!(tree.depth_sum, 1);
}

#[test]
fn parallel_arcs_count_as_one() {
    let graph = digraph(3, &[(0, 1), (0, 1), (1, 2), (1, 2)]);

    assert_eq!(checked_dominators(&graph, 0), dominators(&[-1, 0, 1]));
}

#[test]
fn self_loops_are_inert() {
    let graph = digraph(3, &[(0, 0), (0, 1), (1, 1), (1, 2), (2, 2)]);

    assert_eq!(checked_dominators(&graph, 0), dominators(&[-1, 0, 1]));
}

#[test]
fn arcs_into_the_root_are_inert() {
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2), (2, 0)]);

    assert_eq!(checked_dominators(&graph, 0), dominators(&[-1, 0, 1]));
}

#[test]
fn a_root_that_reaches_nothing_is_a_tree_of_one_node() {
    let graph = digraph(3, &[(1, 0), (1, 2)]);

    let tree = dominator_tree(&instance(&graph, 0));

    assert_eq!(tree.immediate_dominators, dominators(&[-1, -1, -1]));
    assert_eq!(tree.low_high_order, ids(&[0]));
    assert_eq!(tree.depth_sum, 0);
    assert_eq!(checked_dominators(&digraph(1, &[]), 0), dominators(&[-1]));
}

#[test]
fn any_node_can_be_the_root() {
    // From node 1 the path runs 1, 2, 0, and node 0 then reaches node 3 alone.
    let graph = digraph(4, &[(0, 1), (1, 2), (2, 0), (0, 3)]);

    assert_eq!(checked_dominators(&graph, 1), dominators(&[2, -1, 1, 0]));
}

#[test]
fn a_root_beyond_the_graph_is_refused() {
    let graph = digraph(2, &[(0, 1)]);

    let error = Instance::new(&graph, NodeId::new(2)).unwrap_err();

    assert_eq!(
        error,
        UnknownRoot {
            root: NodeId::new(2),
            nodes: 2
        }
    );
    assert!(Instance::new(&digraph(0, &[]), NodeId::new(0)).is_err());
}

#[test]
fn a_path_of_a_million_nodes_does_not_overflow_the_stack() {
    // The arc back to node 1 makes the search evaluate node 1's predecessor through the
    // whole linked chain, and the tree is a million deep.
    let mut sources: Vec<u32> = (0..PATH_NODES - 1).collect();
    let mut targets: Vec<u32> = (1..PATH_NODES).collect();
    sources.push(PATH_NODES - 1);
    targets.push(1);
    let graph = Digraph::from_edges(PATH_NODES, &sources, &targets).unwrap();
    let instance = instance(&graph, 0);

    let tree = dominator_tree(&instance);

    let last = PATH_NODES as usize - 1;
    assert_eq!(tree.immediate_dominators[last], Some(NodeId::new(last as u32 - 1)));
    assert_eq!(tree.depth_sum, u64::from(PATH_NODES) * u64::from(PATH_NODES - 1) / 2);
    assert_eq!(
        instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order),
        Ok(())
    );
}

#[test]
fn a_view_that_hides_the_root_is_refused() {
    let graph = diamond();
    let mut nodes = Mask::showing_all(4);
    nodes.hide(0);
    let short = Mask::showing_all(3);

    let hidden_root = instance(&graph, 0).in_view(View {
        nodes: Some(&nodes),
        edges: None,
    });
    let unfit = instance(&graph, 1).in_view(View {
        nodes: Some(&short),
        edges: None,
    });

    assert_eq!(
        hidden_root.unwrap_err(),
        RefusedView::HidesRoot { root: NodeId::new(0) }
    );
    assert_eq!(
        unfit.unwrap_err(),
        RefusedView::View(ViewError::NodeCount { nodes: 4, flags: 3 })
    );
    assert!(
        instance(&graph, 1)
            .in_view(View {
                nodes: Some(&nodes),
                edges: None
            })
            .is_ok()
    );
}

#[test]
fn the_check_under_a_view_refuses_a_tree_that_needs_a_hidden_arc() {
    // With the edge from node 2 to node 3 hidden, node 1 is the only way into node 3.
    let graph = diamond();
    let mut edges = Mask::showing_all(4);
    edges.hide(3);
    let viewed = instance(&graph, 0)
        .in_view(View {
            nodes: None,
            edges: Some(&edges),
        })
        .unwrap();
    let whole_tree = dominators(&[-1, 0, 0, 0]);
    let order = ids(&[0, 1, 3, 2]);

    assert_eq!(instance(&graph, 0).check_low_high(&whole_tree, &order), Ok(()));
    assert_eq!(
        viewed.check_low_high(&whole_tree, &order),
        Err(Violation::NotLowHigh { node: NodeId::new(3) })
    );
    assert_eq!(
        viewed.check_low_high(&dominators(&[-1, 0, 0, 1]), &ids(&[0, 1, 3, 2])),
        Ok(())
    );
}

fn refusal(graph: &Digraph, claimed: &[i32], order: &[u32]) -> Violation {
    instance(graph, 0)
        .check_low_high(&dominators(claimed), &ids(order))
        .unwrap_err()
}

#[test]
fn a_dominator_too_high_leaves_the_order_without_low_high_support() {
    let path = digraph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        refusal(&path, &[-1, 0, 0], &[0, 1, 2]),
        Violation::NotLowHigh { node: NodeId::new(2) }
    );
}

#[test]
fn a_dominator_too_low_breaks_the_parent_property() {
    assert_eq!(
        refusal(&diamond(), &[-1, 0, 0, 1], &[0, 1, 3, 2]),
        Violation::ParentNotAncestor { edge: EdgeId::new(3) }
    );
}

#[test]
fn a_reachable_node_claimed_unreachable_is_refused() {
    let path = digraph(3, &[(0, 1), (1, 2)]);

    assert_eq!(
        refusal(&path, &[-1, 0, -1], &[0, 1]),
        Violation::ArcIntoUnreachable { edge: EdgeId::new(1) }
    );
}

#[test]
fn an_unreachable_node_claimed_reachable_is_refused() {
    let graph = digraph(3, &[(0, 1), (2, 1)]);

    assert_eq!(
        refusal(&graph, &[-1, 0, 0], &[0, 2, 1]),
        Violation::NotLowHigh { node: NodeId::new(2) }
    );
}

#[test]
fn a_cycle_of_dominators_is_refused() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 1)]);

    assert_eq!(
        refusal(&graph, &[-1, 2, 1], &[0, 1, 2]),
        Violation::NotPreorder { node: NodeId::new(1) }
    );
}

#[test]
fn an_order_that_is_no_preorder_is_refused() {
    let graph = digraph(4, &[(0, 1), (1, 2), (0, 3)]);

    assert_eq!(
        refusal(&graph, &[-1, 0, 1, 0], &[0, 1, 3, 2]),
        Violation::NotPreorder { node: NodeId::new(2) }
    );
}

#[test]
fn a_preorder_of_the_true_tree_need_not_be_low_high() {
    // Node 3 needs one of nodes 1 and 2 on each side of it.
    let graph = diamond();
    let tree = [-1, 0, 0, 0];

    assert_eq!(
        instance(&graph, 0).check_low_high(&dominators(&tree), &ids(&[0, 1, 3, 2])),
        Ok(())
    );
    assert_eq!(
        refusal(&graph, &tree, &[0, 3, 1, 2]),
        Violation::NotLowHigh { node: NodeId::new(3) }
    );
    assert_eq!(
        refusal(&graph, &tree, &[0, 1, 2, 3]),
        Violation::NotLowHigh { node: NodeId::new(3) }
    );
}

#[test]
fn malformed_claims_are_refused() {
    let path = digraph(3, &[(0, 1), (1, 2)]);
    let tree = [-1, 0, 1];

    assert_eq!(
        refusal(&path, &[-1, 0], &[0, 1]),
        Violation::EntryCount { nodes: 3, entries: 2 }
    );
    assert_eq!(refusal(&path, &[2, 0, 1], &[0, 1, 2]), Violation::RootHasDominator);
    assert_eq!(
        refusal(&path, &[-1, 0, 5], &[0, 1, 2]),
        Violation::UnknownNode { node: NodeId::new(5) }
    );
    assert_eq!(refusal(&path, &tree, &[1, 0, 2]), Violation::RootNotFirst);
    assert_eq!(refusal(&path, &tree, &[]), Violation::RootNotFirst);
    assert_eq!(
        refusal(&path, &tree, &[0, 1, 1]),
        Violation::RepeatedNode { node: NodeId::new(1) }
    );
    assert_eq!(
        refusal(&path, &tree, &[0, 1, 7]),
        Violation::UnknownNode { node: NodeId::new(7) }
    );
    assert_eq!(
        refusal(&path, &tree, &[0, 1]),
        Violation::MissingNode { node: NodeId::new(2) }
    );
    assert_eq!(
        refusal(&path, &[-1, 0, -1], &[0, 1, 2]),
        Violation::UnreachableInOrder { node: NodeId::new(2) }
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn dominators_agree_with_the_deletion_oracle((graph, root) in rooted_digraph(12)) {
        let instance = instance(&graph, root);
        let tree = dominator_tree(&instance);
        let oracle = brute_force::immediate_dominators(&graph, NodeId::new(root)).unwrap();

        prop_assert_eq!(&tree.immediate_dominators, &oracle);
        prop_assert_eq!(tree.depth_sum, depth_sum(&oracle));
        prop_assert_eq!(instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order), Ok(()));
    }

    #[test]
    fn dominators_of_random_graphs_agree_with_the_oracle(
        nodes in 2..=MAX_REACHABILITY_NODES,
        density in 1..=3_u32,
        seed: u64,
    ) {
        let edges = (density * nodes).min(nodes * (nodes - 1));
        let graph = directed_gnm(nodes, edges, seed).unwrap();
        let instance = instance(&graph, 0);

        let tree = dominator_tree(&instance);

        prop_assert_eq!(&tree.immediate_dominators, &brute_force::immediate_dominators(&graph, NodeId::new(0)).unwrap());
        prop_assert_eq!(instance.check_low_high(&tree.immediate_dominators, &tree.low_high_order), Ok(()));
    }

    #[test]
    fn permuting_the_edges_leaves_the_dominators_unchanged((graph, root) in rooted_digraph(16), salt: u64) {
        let shuffled = with_edges_shuffled(&graph, salt);

        prop_assert_eq!(
            dominator_tree(&instance(&shuffled, root)).immediate_dominators,
            dominator_tree(&instance(&graph, root)).immediate_dominators
        );
    }

    /// One workspace solves the whole graph and then a view of it, so the second solve
    /// also shows that nothing of the first survives into it.
    #[test]
    fn dominators_under_a_view_match_those_of_the_visible_subgraph(
        (graph, root) in rooted_digraph(12),
        hidden_nodes: u64,
        hidden_edges: u64,
    ) {
        let nodes = mask_hiding(graph.node_count(), hidden_nodes & !(1 << root));
        let edges = mask_hiding(graph.edge_count(), hidden_edges);
        let view = View { nodes: Some(&nodes), edges: Some(&edges) };
        let viewed = instance(&graph, root).in_view(view).unwrap();
        let mut workspace = DominatorWorkspace::new();
        workspace.solve(&instance(&graph, root));

        workspace.solve(&viewed);

        let expected = dominator_tree(&instance(&visible_subgraph(&graph, view), root));
        prop_assert_eq!(workspace.immediate_dominators(), &expected.immediate_dominators[..]);
        prop_assert_eq!(workspace.depth_sum(), expected.depth_sum);
        let hidden_with_dominator = (0..graph.node_count() as usize)
            .find(|&node| !nodes.shows(node) && workspace.immediate_dominators()[node].is_some());
        prop_assert_eq!(hidden_with_dominator, None);
        prop_assert_eq!(viewed.check_low_high(workspace.immediate_dominators(), workspace.low_high_order()), Ok(()));
    }

    /// The dominator tree is unique, so any other parent for any node must be refused,
    /// whatever the order.
    #[test]
    fn a_changed_dominator_is_refused((graph, root) in rooted_digraph(12), node: prop::sample::Index, parent: prop::sample::Index) {
        let instance = instance(&graph, root);
        let tree = dominator_tree(&instance);
        let nodes = graph.node_count() as usize;
        let node = node.index(nodes);
        let parent = parent.index(nodes + 1);
        let mut claimed = tree.immediate_dominators.clone();
        claimed[node] = (parent < nodes).then(|| NodeId::new(parent as u32));
        prop_assume!(claimed != tree.immediate_dominators);

        prop_assert!(instance.check_low_high(&claimed, &tree.low_high_order).is_err());
    }
}
