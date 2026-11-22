//! The min-fill tree decomposition of the interaction graph, checked by
//! campion-graph's validator on generated instances and the format fixtures.

use campion_graph::Graph;
use campion_graph::tree_decomposition::Instance as GraphModel;
use campion_pbqp::formats::{cfn, papa, pbqp, pbqpgraph, qaplib, uai, wcsp};
use campion_pbqp::generators::{Grid, Isel, Pairwise, Regalloc, Uniform, grid, isel, regalloc, uniform};
use campion_pbqp::tree_decomposition::{TreeDecomposition, min_fill};
use campion_pbqp::{Instance, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// Asserts that `decomposition` is a tree decomposition of the interaction
/// graph of `instance`, as campion-graph's validator reads it, and that bag
/// `i` is made for `order[i]`.
fn assert_valid(instance: &Instance<i64>, decomposition: &TreeDecomposition) {
    let to_graph = |node: NodeId| campion_graph::NodeId::new(node.index() as u32);
    let (firsts, seconds): (Vec<u32>, Vec<u32>) = instance
        .edges()
        .iter()
        .map(|edge| (edge.first().index() as u32, edge.second().index() as u32))
        .unzip();
    let graph = Graph::from_edges(instance.node_count() as u32, &firsts, &seconds).unwrap();
    let in_graph_terms = campion_graph::tree_decomposition::TreeDecomposition {
        bags: decomposition
            .bags
            .iter()
            .map(|bag| bag.iter().copied().map(to_graph).collect())
            .collect(),
        edges: decomposition.edges.clone(),
    };

    assert_eq!(
        GraphModel::new(&graph).check_tree_decomposition(&in_graph_terms),
        Ok(())
    );
    let mut eliminated = decomposition.order.clone();
    eliminated.sort();
    assert_eq!(
        eliminated,
        (0..instance.node_count()).map(NodeId::new).collect::<Vec<_>>()
    );
    for (bag, &node) in decomposition.bags.iter().zip(&decomposition.order) {
        assert!(bag.contains(&node));
    }
}

/// Builds an instance on `node_count` one-option nodes with an edge for each
/// pair in `pairs`, in that order and orientation.
fn joining(node_count: usize, pairs: &[(usize, usize)]) -> Instance<i64> {
    let mut builder = Instance::builder();
    let nodes: Vec<NodeId> = (0..node_count).map(|_| builder.add_node(vec![0]).unwrap()).collect();
    let matrix = builder.add_matrix(1, 1, vec![0]).unwrap();
    for &(first, second) in pairs {
        builder.add_edge(nodes[first], nodes[second], matrix).unwrap();
    }
    builder.build().unwrap()
}

fn pairs() -> impl Strategy<Value = (usize, Vec<(usize, usize)>)> {
    (2..=14_usize).prop_flat_map(|nodes| {
        let pair = (0..nodes, 0..nodes).prop_filter("an edge joins two nodes", |(first, second)| first != second);
        (Just(nodes), prop::collection::vec(pair, 0..=40))
    })
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn uniform_instances_get_valid_decompositions(
        nodes in 0..=30_usize,
        edge_percent in 0..=60_u32,
        seed in any::<u64>(),
    ) {
        let parameters = Uniform { nodes, max_options: 3, edge_percent, forbidden_percent: 10, max_magnitude: 9 };
        let instance = uniform(&parameters, seed, |draw| draw).unwrap();
        assert_valid(&instance, &min_fill(&instance));
    }

    /// The result depends only on which nodes are joined: reordering the
    /// edges, swapping their ends and repeating them changes nothing.
    #[test]
    fn edge_order_orientation_and_repeats_leave_the_decomposition_unchanged(
        (nodes, pairs) in pairs(),
        salt in any::<u64>(),
    ) {
        let instance = joining(nodes, &pairs);
        let decomposition = min_fill(&instance);
        assert_valid(&instance, &decomposition);

        let reordered: Vec<(usize, usize)> = shuffled(pairs.len(), salt)
            .into_iter()
            .map(|index| (pairs[index].1, pairs[index].0))
            .chain(pairs.iter().copied())
            .collect();
        prop_assert_eq!(min_fill(&joining(nodes, &reordered)), decomposition);
    }
}

#[test]
fn shaped_generators_get_valid_decompositions() {
    let regalloc_parameters = Regalloc {
        nodes: 60,
        program_points: 40,
        max_live_range: 12,
        registers: 4,
        single_percent: 30,
        remat_percent: 20,
        coalesce_percent: 10,
        max_cost: 50,
    };
    let grid_parameters = Grid {
        width: 7,
        height: 5,
        labels: 3,
        max_cost: 9,
        pairwise: Pairwise::Potts,
    };
    let isel_parameters = Isel {
        nodes: 50,
        kinds: 4,
        max_patterns: 4,
        max_operands: 3,
        convertible_percent: 30,
        max_cost: 20,
    };
    for seed in 0..4 {
        for instance in [
            regalloc(&regalloc_parameters, seed, |draw| draw).unwrap(),
            grid(&grid_parameters, seed, |draw| draw).unwrap(),
            isel(&isel_parameters, seed, |draw| draw).unwrap(),
        ] {
            assert_valid(&instance, &min_fill(&instance));
        }
    }
}

#[test]
fn format_fixtures_get_valid_decompositions() {
    let fixtures: [Instance<i64>; 7] = [
        pbqp::read(include_bytes!("fixtures/tiny.pbqp")).unwrap(),
        pbqpgraph::read(include_bytes!("fixtures/tiny.pbqpgraph")).unwrap(),
        papa::read(include_bytes!("fixtures/tiny-papa.json")).unwrap(),
        wcsp::read(include_bytes!("fixtures/tiny.wcsp")).unwrap(),
        cfn::read(include_bytes!("fixtures/tiny.cfn")).unwrap(),
        uai::read(include_bytes!("fixtures/tiny.uai")).unwrap(),
        qaplib::read(include_bytes!("fixtures/tiny.dat")).unwrap(),
    ];
    for instance in &fixtures {
        assert_valid(instance, &min_fill(instance));
    }
}

#[test]
fn an_instance_without_edges_gets_singleton_bags_of_width_zero() {
    let instance = joining(4, &[]);
    let decomposition = min_fill(&instance);

    let nodes: Vec<NodeId> = (0..4).map(NodeId::new).collect();
    assert_eq!(decomposition.order, nodes);
    assert_eq!(
        decomposition.bags,
        nodes.iter().map(|&node| vec![node]).collect::<Vec<_>>()
    );
    assert_eq!(decomposition.width(), 0);
    assert_valid(&instance, &decomposition);
    assert_eq!(min_fill(&joining(0, &[])).width(), 0);
}
