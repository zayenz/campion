//! Strongly connected components, condensation and topological order against a
//! reachability oracle, and the checkers against wrong claims.

use campion_core::{CheckError, Solution, SolutionChecker};
use campion_graph::brute_force::{self, BruteForceError, MAX_REACHABILITY_NODES};
use campion_graph::generators::{directed_gnm, random_dag};
use campion_graph::scc::{
    Instance, SccWorkspace, Violation, condensation, strongly_connected_components, topological_order,
};
use campion_graph::{ArcId, Digraph, EdgeId, Mask, NodeId, View, ViewError};
use campion_testkit::{property_config, scrambled, shuffled};
use proptest::prelude::*;

const PATH_NODES: u32 = 1_000_000;

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

fn ids(nodes: &[u32]) -> Vec<NodeId> {
    nodes.iter().copied().map(NodeId::new).collect()
}

/// A digraph of up to `max_nodes` nodes that can have self-loops and parallel edges.
fn small_digraph(max_nodes: u32) -> impl Strategy<Value = Digraph> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize)
            .prop_map(move |pairs| digraph(nodes, &pairs))
    })
}

/// Returns `graph` with node `v` renamed to `names[v]`.
fn renamed(graph: &Digraph, names: &[u32]) -> Digraph {
    let pairs: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .map(|[source, target]| (names[source.index()], names[target.index()]))
        .collect();
    digraph(graph.node_count(), &pairs)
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

/// Renumbers labels by first appearance, so that two labellings of one partition match.
fn partition(labels: &[u32]) -> Vec<usize> {
    let mut seen = Vec::new();
    labels
        .iter()
        .map(|label| {
            seen.iter().position(|known| known == label).unwrap_or_else(|| {
                seen.push(*label);
                seen.len() - 1
            })
        })
        .collect()
}

fn claim(labels: Vec<u32>, count: i64) -> Solution<i64, Vec<u32>> {
    Solution::new(labels, count).unwrap()
}

fn violation(graph: &Digraph, labels: Vec<u32>, count: i64) -> Violation {
    match Instance::new(graph).check(&claim(labels, count)) {
        Err(CheckError::Violation(violation)) => violation,
        other => panic!("expected a violation, got {other:?}"),
    }
}

/// Hides the nodes and edges that `salt` picks, about one in four.
fn random_masks(graph: &Digraph, salt: u64) -> (Mask, Mask) {
    let mut nodes = Mask::showing_all(graph.node_count());
    let mut edges = Mask::showing_all(graph.edge_count());
    for index in 0..graph.node_count() as usize {
        if scrambled(salt, index).is_multiple_of(4) {
            nodes.hide(index);
        }
    }
    for index in 0..graph.edge_count() as usize {
        if scrambled(salt ^ 1, index).is_multiple_of(4) {
            edges.hide(index);
        }
    }
    (nodes, edges)
}

/// Rebuilds what the masks show as a graph of its own, and returns it with the old id of
/// each of its nodes.
fn visible_part(graph: &Digraph, nodes: &Mask, edges: &Mask) -> (Digraph, Vec<u32>) {
    let kept: Vec<u32> = (0..graph.node_count())
        .filter(|&node| nodes.shows(node as usize))
        .collect();
    let new_id = |node: NodeId| {
        kept.iter()
            .position(|&old| old as usize == node.index())
            .map(|id| id as u32)
    };
    let pairs: Vec<(u32, u32)> = graph
        .edges()
        .iter()
        .enumerate()
        .filter(|&(edge, _)| edges.shows(edge))
        .filter_map(|(_, &[source, target])| Some((new_id(source)?, new_id(target)?)))
        .collect();
    (digraph(kept.len() as u32, &pairs), kept)
}

#[test]
fn components_follow_the_cycles_and_number_sources_first() {
    // Cycle {0, 1} feeds cycle {2, 3}, which feeds node 4. Node 5 feeds the first cycle.
    let graph = digraph(6, &[(0, 1), (1, 0), (1, 2), (2, 3), (3, 2), (3, 4), (5, 0)]);

    let components = strongly_connected_components(&graph);

    assert_eq!(components.count, 4);
    assert_eq!(components.labels, [1, 1, 2, 2, 3, 0]);
}

#[test]
fn an_edge_into_a_closed_component_joins_nothing() {
    // Node 2 reaches node 1 only after node 1's component has closed, and it is no part
    // of that component. A search that took every discovered node as open would merge them.
    let graph = digraph(3, &[(0, 1), (2, 1), (0, 2)]);

    assert_eq!(strongly_connected_components(&graph).count, 3);
}

#[test]
fn a_cross_edge_inside_a_component_lowers_the_lowlink() {
    // Node 3 reaches the cycle only by way of node 2, which is open and not on its path.
    let graph = digraph(4, &[(0, 1), (0, 3), (1, 2), (2, 0), (3, 2)]);

    assert_eq!(strongly_connected_components(&graph).labels, [0, 0, 0, 0]);
}

#[test]
fn an_empty_graph_has_no_components() {
    let graph = digraph(0, &[]);

    let components = strongly_connected_components(&graph);

    assert_eq!(components.count, 0);
    assert!(components.labels.is_empty());
    assert_eq!(topological_order(&graph), Ok(Vec::new()));
    assert_eq!(condensation(&graph, View::ALL).unwrap().graph.node_count(), 0);
    assert_eq!(Instance::new(&graph).recompute_cost(&Vec::new()), Ok(0));
}

/// A recursive search would need a million frames here, far past a test thread's stack.
#[test]
fn a_path_of_a_million_nodes_does_not_overflow_the_stack() {
    let sources: Vec<u32> = (0..PATH_NODES - 1).collect();
    let targets: Vec<u32> = (1..PATH_NODES).collect();
    let graph = Digraph::from_edges(PATH_NODES, &sources, &targets).unwrap();

    let components = strongly_connected_components(&graph);

    assert_eq!(components.count, PATH_NODES);
    assert_eq!(components.labels[PATH_NODES as usize - 1], PATH_NODES - 1);
    assert_eq!(topological_order(&graph).unwrap().len(), PATH_NODES as usize);
}

#[test]
fn a_cycle_of_a_million_nodes_is_one_component_and_one_witness() {
    let sources: Vec<u32> = (0..PATH_NODES).collect();
    let targets: Vec<u32> = (0..PATH_NODES).map(|node| (node + 1) % PATH_NODES).collect();
    let graph = Digraph::from_edges(PATH_NODES, &sources, &targets).unwrap();

    assert_eq!(strongly_connected_components(&graph).count, 1);
    let cycle = topological_order(&graph).unwrap_err();
    assert_eq!(cycle.arcs.len(), PATH_NODES as usize);
    assert_eq!(Instance::new(&graph).check_cycle(&cycle.arcs), Ok(()));
}

#[test]
fn a_self_loop_is_inert() {
    let graph = digraph(2, &[(0, 0), (0, 1), (1, 1)]);

    assert_eq!(strongly_connected_components(&graph).count, 2);
    let order = topological_order(&graph).unwrap();
    assert_eq!(order, ids(&[0, 1]));
    assert_eq!(Instance::new(&graph).check_topological_order(&order), Ok(()));
    assert_eq!(condensation(&graph, View::ALL).unwrap().input_edges, [EdgeId::new(1)]);
}

#[test]
fn the_cycle_leaves_out_the_walk_that_led_to_it() {
    // All one component. The walk from node 0 reaches node 1, goes on to node 2 and
    // returns to node 1, so the cycle is the last two arcs and not the first.
    let graph = digraph(4, &[(0, 1), (1, 2), (2, 1), (1, 3), (3, 0)]);

    let cycle = topological_order(&graph).unwrap_err();

    assert_eq!(cycle.arcs, [ArcId::new(2), ArcId::new(4)]);
    assert_eq!(Instance::new(&graph).check_cycle(&cycle.arcs), Ok(()));
}

#[test]
fn the_oracle_refuses_a_large_graph() {
    let graph = digraph(MAX_REACHABILITY_NODES + 1, &[]);

    assert_eq!(
        brute_force::strong_components(&graph),
        Err(BruteForceError::TooManyReachabilityNodes {
            nodes: MAX_REACHABILITY_NODES + 1
        })
    );
    assert!(brute_force::strong_components(&digraph(MAX_REACHABILITY_NODES, &[])).is_ok());
}

#[test]
fn identity_order_is_refused_on_a_reversed_dag() {
    let dag = random_dag(30, 60, 1).unwrap();
    let names: Vec<u32> = (0..30).rev().collect();
    let reversed = renamed(&dag, &names);
    let identity: Vec<NodeId> = (0..30).map(NodeId::new).collect();

    let instance = Instance::new(&reversed);

    assert!(matches!(
        instance.check_topological_order(&identity),
        Err(Violation::BackwardEdge { .. })
    ));
    let order = topological_order(&reversed).unwrap();
    assert_ne!(order, identity);
    assert_eq!(instance.check_topological_order(&order), Ok(()));
}

#[test]
fn the_labels_checker_refuses_wrong_partitions() {
    // Cycle {0, 1} feeds node 2.
    let graph = digraph(3, &[(0, 1), (1, 0), (1, 2)]);
    let instance = Instance::new(&graph);

    assert_eq!(instance.recompute_cost(&vec![0, 0, 1]), Ok(2));
    // Split: each node on its own, in an order that runs every edge but one forward.
    assert!(matches!(
        violation(&graph, vec![0, 1, 2], 3),
        Violation::BackwardEdge { .. }
    ));
    // Merged: the whole graph as one component.
    assert_eq!(
        violation(&graph, vec![0, 0, 0], 1),
        Violation::NotStronglyConnected { node: NodeId::new(2) }
    );
    // The right partition, numbered against the edges.
    assert_eq!(
        violation(&graph, vec![1, 1, 0], 2),
        Violation::BackwardEdge { edge: EdgeId::new(2) }
    );
    assert_eq!(
        violation(&graph, vec![0, 0], 2),
        Violation::EntryCount { nodes: 3, entries: 2 }
    );
    assert_eq!(violation(&graph, vec![0, 0, 2], 2), Violation::UnusedLabel { label: 1 });
    assert_eq!(
        violation(&graph, vec![0, 0, 3], 2),
        Violation::LabelTooHigh { node: NodeId::new(2) }
    );
    assert_eq!(
        instance.check(&claim(vec![0, 0, 1], 3)),
        Err(CheckError::WrongCost {
            claimed: 3,
            recomputed: 2
        })
    );
}

/// Nodes 0 and 1 share a label and neither reaches the other, though no edge falls.
#[test]
fn the_labels_checker_needs_each_way_round() {
    let one_way = digraph(2, &[(0, 1)]);
    let two_sources = digraph(3, &[(0, 2), (1, 2)]);

    assert_eq!(
        violation(&one_way, vec![0, 0], 1),
        Violation::NotStronglyConnected { node: NodeId::new(1) }
    );
    assert_eq!(
        violation(&two_sources, vec![0, 0, 1], 2),
        Violation::NotStronglyConnected { node: NodeId::new(1) }
    );
}

#[test]
fn the_order_checker_refuses_wrong_orders() {
    let graph = digraph(3, &[(2, 0), (0, 1)]);
    let instance = Instance::new(&graph);

    assert_eq!(instance.check_topological_order(&ids(&[2, 0, 1])), Ok(()));
    assert_eq!(
        instance.check_topological_order(&ids(&[0, 2, 1])),
        Err(Violation::BackwardEdge { edge: EdgeId::new(0) })
    );
    assert_eq!(
        instance.check_topological_order(&ids(&[2, 0])),
        Err(Violation::EntryCount { nodes: 3, entries: 2 })
    );
    assert_eq!(
        instance.check_topological_order(&ids(&[2, 0, 0])),
        Err(Violation::RepeatedNode { node: NodeId::new(0) })
    );
    assert_eq!(
        instance.check_topological_order(&ids(&[2, 0, 3])),
        Err(Violation::UnknownNode { node: NodeId::new(3) })
    );
}

#[test]
fn the_cycle_checker_refuses_what_is_no_cycle() {
    // Edges: 0 -> 1, 1 -> 2, 2 -> 0, 1 -> 0, 2 -> 2, and 0 -> 1 again.
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0), (1, 0), (2, 2), (0, 1)]);
    let instance = Instance::new(&graph);
    let forward = |edges: &[u32]| -> Vec<ArcId> { edges.iter().map(|&edge| ArcId::new(2 * edge)).collect() };

    assert_eq!(instance.check_cycle(&forward(&[0, 1, 2])), Ok(()));
    assert_eq!(instance.check_cycle(&forward(&[5, 3])), Ok(()));
    assert_eq!(instance.check_cycle(&[]), Err(Violation::EmptyCycle));
    assert_eq!(
        instance.check_cycle(&forward(&[4])),
        Err(Violation::SingleArc { arc: ArcId::new(8) })
    );
    assert_eq!(
        instance.check_cycle(&forward(&[0, 2])),
        Err(Violation::BrokenCycle { arc: ArcId::new(4) })
    );
    assert_eq!(
        instance.check_cycle(&[ArcId::new(0), ArcId::new(1)]),
        Err(Violation::BackwardArc { arc: ArcId::new(1) })
    );
    assert_eq!(
        instance.check_cycle(&[ArcId::new(12), ArcId::new(0)]),
        Err(Violation::UnknownArc { arc: ArcId::new(12) })
    );
    // Round the same two-cycle twice, which passes node 0 again.
    assert_eq!(
        instance.check_cycle(&forward(&[0, 3, 0, 3])),
        Err(Violation::RepeatedNode { node: NodeId::new(0) })
    );
}

#[test]
fn a_mask_can_break_a_cycle() {
    let graph = digraph(3, &[(0, 1), (1, 2), (2, 0)]);
    let mut edges = Mask::showing_all(3);
    edges.hide(2);
    let view = View {
        nodes: None,
        edges: Some(&edges),
    };
    let mut workspace = SccWorkspace::new();

    workspace.solve(&graph);
    assert!(workspace.topological_order().is_err());

    workspace.solve_in(&graph, view).unwrap();
    assert_eq!(workspace.count(), 3);
    assert_eq!(workspace.topological_order(), Ok(&ids(&[0, 1, 2])[..]));
    assert!(workspace.cycle().is_empty());
}

#[test]
fn a_hidden_node_has_no_component_and_takes_its_edges_with_it() {
    // Node 1 joins the rest to one component, and the edge from 0 to 3 stays.
    let graph = digraph(4, &[(0, 1), (1, 0), (1, 2), (2, 1), (0, 3)]);
    let mut nodes = Mask::showing_all(4);
    nodes.hide(1);
    let view = View {
        nodes: Some(&nodes),
        edges: None,
    };

    let contracted = condensation(&graph, view).unwrap();

    assert_eq!(contracted.graph.node_count(), 3);
    assert_eq!(contracted.input_edges, [EdgeId::new(4)]);
    assert_eq!(contracted.labels[1], None);
    assert!(contracted.labels.iter().flatten().all(|&label| label < 3));
}

#[test]
fn a_view_that_does_not_fit_is_refused_and_leaves_the_last_result() {
    let graph = digraph(2, &[(0, 1), (1, 0)]);
    let short = Mask::showing_all(1);
    let mut workspace = SccWorkspace::new();
    workspace.solve(&graph);

    let nodes = View {
        nodes: Some(&short),
        edges: None,
    };
    let edges = View {
        nodes: None,
        edges: Some(&short),
    };

    assert_eq!(
        workspace.solve_in(&graph, nodes),
        Err(ViewError::NodeCount { nodes: 2, flags: 1 })
    );
    assert_eq!(
        condensation(&graph, edges),
        Err(ViewError::EdgeCount { edges: 2, flags: 1 })
    );
    assert_eq!(workspace.count(), 1);
}

#[test]
fn the_view_checker_follows_only_what_the_view_shows() {
    // Cycle {0, 1} feeds node 2, which feeds node 4. Edge 3, from 2 back to 0, is hidden,
    // and so is node 3 with the edge to it.
    let graph = digraph(5, &[(0, 1), (1, 0), (1, 2), (2, 0), (2, 3), (2, 4)]);
    let mut nodes = Mask::showing_all(5);
    nodes.hide(3);
    let mut edges = Mask::showing_all(6);
    edges.hide(3);
    let view = View {
        nodes: Some(&nodes),
        edges: Some(&edges),
    };
    let instance = Instance::in_view(&graph, view).unwrap();
    let check = |labels: [Option<u32>; 5]| instance.check_labels(&labels);

    // The labels fall along hidden edge 3, which constrains nothing.
    assert_eq!(check([Some(0), Some(0), Some(1), None, Some(2)]), Ok(3));
    assert_eq!(
        check([Some(0), Some(0), Some(1), Some(3), Some(2)]),
        Err(Violation::HiddenNode { node: NodeId::new(3) })
    );
    assert_eq!(
        check([Some(0), Some(0), Some(1), None, None]),
        Err(Violation::UnlabelledNode { node: NodeId::new(4) })
    );
    // Right for the whole graph, where edge 3 closes the cycle {0, 1, 2}.
    assert_eq!(Instance::new(&graph).recompute_cost(&vec![0, 0, 0, 1, 2]), Ok(3));
    assert_eq!(
        check([Some(0), Some(0), Some(0), None, Some(1)]),
        Err(Violation::NotStronglyConnected { node: NodeId::new(2) })
    );
    assert_eq!(
        check([Some(0), Some(0), Some(1), None, Some(1)]),
        Err(Violation::NotStronglyConnected { node: NodeId::new(4) })
    );
    assert_eq!(
        check([Some(1), Some(1), Some(0), None, Some(2)]),
        Err(Violation::BackwardEdge { edge: EdgeId::new(2) })
    );
    assert_eq!(
        instance.check_topological_order(&ids(&[0, 1, 2, 3])),
        Err(Violation::HiddenNode { node: NodeId::new(3) })
    );
    assert_eq!(
        instance.check_cycle(&[ArcId::new(0), ArcId::new(4), ArcId::new(6)]),
        Err(Violation::HiddenArc { arc: ArcId::new(6) })
    );
    assert_eq!(
        Instance::in_view(&digraph(4, &[]), view).unwrap_err(),
        ViewError::NodeCount { nodes: 4, flags: 5 }
    );
}

#[test]
fn a_workspace_forgets_the_graph_before() {
    let cyclic = digraph(5, &[(0, 1), (1, 0), (3, 4), (4, 3)]);
    let chain = digraph(3, &[(0, 1), (1, 2)]);
    let mut workspace = SccWorkspace::new();

    assert_eq!(workspace.count(), 0);
    assert!(workspace.labels().is_empty());

    workspace.solve(&cyclic);
    workspace.solve(&chain);

    assert_eq!(workspace.count(), 3);
    assert_eq!(workspace.labels(), [Some(0), Some(1), Some(2)]);
    assert_eq!(workspace.grouped_nodes(), ids(&[0, 1, 2]));
    assert!(workspace.cycle().is_empty());
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn components_agree_with_the_reachability_oracle(graph in small_digraph(12)) {
        let components = strongly_connected_components(&graph);
        let oracle = brute_force::strong_components(&graph).unwrap();

        prop_assert_eq!(partition(&components.labels), partition(&oracle));
        prop_assert_eq!(components.count as usize, oracle.iter().max().map_or(0, |&last| last as usize + 1));
        let claimed = claim(components.labels, i64::from(components.count));
        prop_assert_eq!(Instance::new(&graph).check(&claimed), Ok(()));
    }

    #[test]
    fn components_of_random_graphs_agree_with_the_oracle(
        nodes in 2..=MAX_REACHABILITY_NODES,
        density in 1..=3_u32,
        seed: u64,
    ) {
        let edges = (density * nodes).min(nodes * (nodes - 1));
        let graph = directed_gnm(nodes, edges, seed).unwrap();

        let components = strongly_connected_components(&graph);

        prop_assert_eq!(partition(&components.labels), partition(&brute_force::strong_components(&graph).unwrap()));
    }

    #[test]
    fn a_split_or_merged_component_is_refused(graph in small_digraph(10), salt: u64) {
        let labels = strongly_connected_components(&graph).labels;
        let wrong: Vec<u32> = labels
            .iter()
            .enumerate()
            .map(|(node, &label)| label + u32::from(scrambled(salt, node).is_multiple_of(3)))
            .collect();
        prop_assume!(partition(&wrong) != partition(&labels));

        prop_assert!(Instance::new(&graph).recompute_cost(&wrong).is_err());
    }

    /// `random_dag` runs every edge up the ids, so node id order would pass on its own
    /// output. Renaming the nodes takes that away.
    #[test]
    fn the_order_is_topological_on_dags_with_renamed_nodes(
        nodes in 1..60_u32,
        fill in 0.0..=1.0_f64,
        seed: u64,
        salt: u64,
    ) {
        let edges = (f64::from(nodes * (nodes - 1) / 2) * fill) as u32;
        let dag = random_dag(nodes, edges, seed).unwrap();
        let names: Vec<u32> = shuffled(nodes as usize, salt).into_iter().map(|name| name as u32).collect();

        for graph in [renamed(&dag, &names), dag] {
            let order = topological_order(&graph).unwrap();

            prop_assert_eq!(Instance::new(&graph).check_topological_order(&order), Ok(()));
            let mut position = vec![0; order.len()];
            for (index, node) in order.iter().enumerate() {
                position[node.index()] = index;
            }
            for [source, target] in graph.edges() {
                prop_assert!(position[source.index()] < position[target.index()]);
            }
        }
    }

    #[test]
    fn a_graph_has_an_order_or_a_real_cycle(graph in small_digraph(12)) {
        let instance = Instance::new(&graph);
        let has_a_cycle = strongly_connected_components(&graph).count < graph.node_count();

        match topological_order(&graph) {
            Ok(order) => {
                prop_assert!(!has_a_cycle);
                prop_assert_eq!(instance.check_topological_order(&order), Ok(()));
            }
            Err(cycle) => {
                prop_assert!(has_a_cycle);
                prop_assert_eq!(instance.check_cycle(&cycle.arcs), Ok(()));
                // Walked by hand, away from the checker.
                let first = graph.head(cycle.arcs[0].rev());
                let mut node = first;
                for arc in &cycle.arcs {
                    prop_assert!(arc.is_forward());
                    prop_assert_eq!(graph.ends(arc.edge())[0], node);
                    node = graph.ends(arc.edge())[1];
                }
                prop_assert_eq!(node, first);
            }
        }
    }

    #[test]
    fn the_condensation_is_a_dag_of_the_components(graph in small_digraph(12)) {
        let contracted = condensation(&graph, View::ALL).unwrap();
        let oracle = brute_force::strong_components(&graph).unwrap();

        let labels: Vec<u32> = contracted.labels.iter().map(|label| label.unwrap()).collect();
        prop_assert_eq!(partition(&labels), partition(&oracle));

        // Every component stands alone in the contracted graph, so it has no cycle.
        let reduced = brute_force::strong_components(&contracted.graph).unwrap();
        prop_assert_eq!(partition(&reduced), (0..reduced.len()).collect::<Vec<usize>>());
        prop_assert!(topological_order(&contracted.graph).is_ok());

        let crossing: Vec<EdgeId> = (0..graph.edge_count())
            .map(EdgeId::new)
            .filter(|&edge| {
                let [source, target] = graph.ends(edge);
                labels[source.index()] != labels[target.index()]
            })
            .collect();
        prop_assert_eq!(&contracted.input_edges, &crossing);
        for (&input, &[from, to]) in contracted.input_edges.iter().zip(contracted.graph.edges()) {
            let [source, target] = graph.ends(input);
            prop_assert_eq!(from.index() as u32, labels[source.index()]);
            prop_assert_eq!(to.index() as u32, labels[target.index()]);
            prop_assert!(from < to);
        }
    }

    #[test]
    fn a_mask_gives_the_result_of_the_visible_graph(graph in small_digraph(12), salt: u64) {
        let (nodes, edges) = random_masks(&graph, salt);
        let view = View { nodes: Some(&nodes), edges: Some(&edges) };
        let (visible, kept) = visible_part(&graph, &nodes, &edges);
        let mut workspace = SccWorkspace::new();

        workspace.solve_in(&graph, view).unwrap();

        let instance = Instance::in_view(&graph, view).unwrap();
        prop_assert_eq!(instance.check_labels(workspace.labels()), Ok(workspace.count()));
        let expected = brute_force::strong_components(&visible).unwrap();
        let found: Vec<u32> = kept.iter().map(|&old| workspace.labels()[old as usize].unwrap()).collect();
        prop_assert_eq!(partition(&found), partition(&expected));
        prop_assert_eq!(workspace.labels().iter().flatten().count(), kept.len());
        prop_assert_eq!(workspace.grouped_nodes().len(), kept.len());
        prop_assert!(workspace.grouped_nodes().iter().all(|node| nodes.shows(node.index())));

        match workspace.topological_order() {
            Ok(order) => {
                let renamed: Vec<NodeId> = order
                    .iter()
                    .map(|node| kept.iter().position(|&old| old as usize == node.index()).unwrap() as u32)
                    .map(NodeId::new)
                    .collect();
                prop_assert_eq!(Instance::new(&visible).check_topological_order(&renamed), Ok(()));
                prop_assert_eq!(instance.check_topological_order(order), Ok(()));
            }
            Err(arcs) => {
                prop_assert_eq!(instance.check_cycle(arcs), Ok(()));
                for arc in arcs {
                    let [source, target] = graph.ends(arc.edge());
                    prop_assert!(edges.shows(arc.edge().index()));
                    prop_assert!(nodes.shows(source.index()) && nodes.shows(target.index()));
                }
            }
        }

        let contracted = condensation(&graph, view).unwrap();
        prop_assert_eq!(contracted.graph.node_count(), workspace.count());
        prop_assert_eq!(contracted.labels, workspace.labels());
        for edge in contracted.input_edges {
            let [source, target] = graph.ends(edge);
            prop_assert!(edges.shows(edge.index()));
            prop_assert!(nodes.shows(source.index()) && nodes.shows(target.index()));
        }
    }

    #[test]
    fn permuting_the_edges_changes_no_component(graph in small_digraph(12), salt: u64) {
        let components = strongly_connected_components(&graph);

        let permuted = strongly_connected_components(&with_edges_shuffled(&graph, salt));

        prop_assert_eq!(permuted.count, components.count);
        prop_assert_eq!(permuted.labels, components.labels);
    }

    #[test]
    fn permuting_a_larger_graph_keeps_the_component_count(
        nodes in 2..300_u32,
        seed: u64,
        salt: u64,
    ) {
        let graph = directed_gnm(nodes, nodes, seed).unwrap();

        let permuted = with_edges_shuffled(&graph, salt);

        prop_assert_eq!(
            strongly_connected_components(&permuted).count,
            strongly_connected_components(&graph).count
        );
    }

    #[test]
    fn a_repeated_solve_gives_the_same_result(graph in small_digraph(12), other in small_digraph(12)) {
        let mut workspace = SccWorkspace::new();
        workspace.solve(&graph);
        let (labels, grouped, cycle) =
            (workspace.labels().to_vec(), workspace.grouped_nodes().to_vec(), workspace.cycle().to_vec());

        workspace.solve(&other);
        workspace.solve(&graph);

        prop_assert_eq!(workspace.labels(), labels);
        prop_assert_eq!(workspace.grouped_nodes(), grouped);
        prop_assert_eq!(workspace.cycle(), cycle);
    }
}
