//! Core numbers and degeneracy orders against the brute-force oracle and known families,
//! and their checker against wrong claims.

use campion_graph::degeneracy::{CoreDecomposition, Instance, Violation, core_decomposition};
use campion_graph::generators::{complete, k_tree};
use campion_graph::{Graph, NodeId, brute_force};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Multigraphs with self-loops and parallel edges, dense enough for cores of several
/// sizes.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..=10_u32).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=30).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

fn checked(graph: &Graph) -> CoreDecomposition {
    let found = core_decomposition(graph);
    let instance = Instance::new(graph);
    assert_eq!(
        instance.check_decomposition(&found.core_numbers, &found.order, found.degeneracy),
        Ok(())
    );
    found
}

/// A triangle of nodes 0, 1 and 2 with a doubled edge and a self-loop, a pendant node 3
/// on node 0, and node 4 alone.
fn triangle_with_pendant() -> Graph {
    graph(5, &[(0, 1), (1, 2), (2, 0), (1, 0), (2, 2), (0, 3)])
}

#[test]
fn parallel_edges_and_self_loops_add_nothing() {
    let found = checked(&triangle_with_pendant());

    assert_eq!(found.core_numbers, [2, 2, 2, 1, 0]);
    assert_eq!(found.degeneracy, 2);
    assert_eq!(found.order, nodes(&[4, 3, 0, 2, 1]));
    assert_eq!(found.core(), nodes(&[0, 2, 1]));
}

#[test]
fn a_graph_with_no_nodes_has_degeneracy_zero() {
    let found = checked(&graph(0, &[]));

    assert_eq!(found.degeneracy, 0);
    assert!(found.order.is_empty() && found.core().is_empty());
}

#[test]
fn the_degeneracy_of_a_k_tree_is_k() {
    for width in 1..=6 {
        let tree = k_tree(300, width, u64::from(width)).unwrap();

        let found = checked(&tree);

        assert_eq!(found.degeneracy, width);
        assert!(found.core_numbers.iter().all(|&core_number| core_number == width));
    }
}

#[test]
fn the_degeneracy_of_a_complete_graph_is_one_less_than_its_nodes() {
    for nodes in 1..=30 {
        assert_eq!(checked(&complete(nodes).unwrap()).degeneracy, nodes - 1);
    }
}

#[test]
fn the_checker_refuses_wrong_orders_cores_and_values() {
    let graph = triangle_with_pendant();
    let instance = Instance::new(&graph);
    let core_numbers = [2, 2, 2, 1, 0];
    let order = nodes(&[4, 3, 2, 1, 0]);
    let check = |core_numbers: &[u32], order: &[u32], degeneracy| {
        instance.check_decomposition(core_numbers, &nodes(order), degeneracy)
    };
    assert_eq!(instance.check_decomposition(&core_numbers, &order, 2), Ok(()));

    assert_eq!(
        check(&core_numbers[..4], &[4, 3, 2, 1, 0], 2),
        Err(Violation::EntryCount { nodes: 5, entries: 4 })
    );
    assert_eq!(
        check(&core_numbers, &[4, 3, 2, 1], 2),
        Err(Violation::EntryCount { nodes: 5, entries: 4 })
    );
    assert_eq!(
        check(&core_numbers, &[4, 3, 2, 1, 5], 2),
        Err(Violation::UnknownNode { node: NodeId::new(5) })
    );
    assert_eq!(
        check(&core_numbers, &[4, 3, 2, 2, 0], 2),
        Err(Violation::RepeatedNode { node: NodeId::new(2) })
    );
    // Too high a core number for the pendant node.
    assert_eq!(
        check(&[2, 2, 2, 2, 0], &[4, 2, 1, 0, 3], 2),
        Err(Violation::TooFewNeighbours { node: NodeId::new(3) })
    );
    // Too low a core number for the triangle: node 2 has two later neighbours.
    assert_eq!(
        check(&[1, 1, 1, 1, 0], &[4, 3, 2, 1, 0], 1),
        Err(Violation::TooManyLaterNeighbours { node: NodeId::new(2) })
    );
    // A degeneracy order that the peeling cannot give, because core numbers fall.
    assert_eq!(
        check(&core_numbers, &[2, 1, 0, 3, 4], 2),
        Err(Violation::FallingCoreNumber { node: NodeId::new(3) })
    );
    assert_eq!(
        check(&core_numbers, &[4, 3, 2, 1, 0], 1),
        Err(Violation::WrongDegeneracy { claimed: 1, largest: 2 })
    );
    assert_eq!(
        instance.check_decomposition(&core_numbers, &order, 3),
        Err(Violation::WrongDegeneracy { claimed: 3, largest: 2 })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn core_numbers_agree_with_the_oracle(graph in multigraphs()) {
        let found = checked(&graph);

        prop_assert_eq!(&found.core_numbers, &brute_force::core_numbers(&graph).unwrap());
        let core = found.core();
        prop_assert!(core.iter().all(|node| found.core_numbers[node.index()] == found.degeneracy));
    }

    #[test]
    fn permuting_the_edges_changes_no_core_number(graph in multigraphs(), salt in any::<u64>()) {
        let pairs: Vec<(u32, u32)> = graph
            .edges()
            .iter()
            .map(|&[first, second]| (first.index() as u32, second.index() as u32))
            .collect();
        let order = shuffled(pairs.len(), salt);
        let permuted: Vec<(u32, u32)> = order.iter().map(|&edge| pairs[edge]).collect();

        let found = checked(&self::graph(graph.node_count(), &permuted));

        prop_assert_eq!(found.core_numbers, core_decomposition(&graph).core_numbers);
    }
}
