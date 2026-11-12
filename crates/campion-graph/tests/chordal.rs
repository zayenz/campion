//! Chordal recognition against the brute-force search for chordless cycles and known
//! families, its clique, colouring and independent set against the oracles, and its
//! checker against wrong claims.

use campion_graph::chordal::{Instance, PerfectEliminationOrder, Violation, recognise};
use campion_graph::generators::{complete, cycle, gnm, grid, k_tree, partial_k_tree, random_chordal, random_tree};
use campion_graph::{Graph, NodeId, brute_force, colouring};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Multigraphs with self-loops and parallel edges, small enough for the oracles. Few
/// edges make many of them chordal and many not.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..=10_u32).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=24).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

/// Chordal multigraphs small enough for the oracles: random chordal graphs with their
/// nodes relabelled, so that ids give no elimination order, and some edges doubled and
/// self-loops added.
fn chordal_multigraphs() -> impl Strategy<Value = Graph> {
    (1..=12_u32, 0..=5_u32, any::<u64>(), any::<u64>()).prop_flat_map(|(nodes, width, seed, salt)| {
        let chordal = random_chordal(nodes, width, seed).unwrap();
        let labels = shuffled(nodes as usize, salt);
        let pairs: Vec<(u32, u32)> = chordal
            .edges()
            .iter()
            .map(|&[first, second]| (labels[first.index()] as u32, labels[second.index()] as u32))
            .collect();
        let extras = prop::collection::vec((any::<prop::sample::Index>(), 0..nodes), 0..=4);
        extras.prop_map(move |extras| {
            let mut all = pairs.clone();
            for (doubled, looped) in extras {
                if !pairs.is_empty() {
                    all.push(pairs[doubled.index(pairs.len())]);
                }
                all.push((looped, looped));
            }
            graph(nodes, &all)
        })
    })
}

/// Recognises `graph` as chordal and checks its order, clique, colouring and independent
/// set, with as many colours as the clique has nodes.
fn checked_chordal(graph: &Graph) -> PerfectEliminationOrder {
    let order = recognise(graph).expect("the graph is chordal");
    let instance = Instance::new(graph);
    assert_eq!(instance.check_elimination_order(order.order()), Ok(()));
    assert_eq!(instance.check_independent_set(&order.maximum_independent_set()), Ok(()));
    let clique = order.maximum_clique();
    let colouring = order.colouring();
    let colouring_instance = colouring::Instance::new(graph);
    assert_eq!(colouring_instance.check_clique(&clique), Ok(()));
    assert_eq!(
        colouring_instance.check_colouring(&colouring.colours, colouring.colour_count),
        Ok(())
    );
    assert_eq!(colouring.colour_count as usize, clique.len());
    order
}

/// Fails to recognise `graph` as chordal and checks the chordless cycle it returns.
fn checked_cycle(graph: &Graph) -> Vec<NodeId> {
    let cycle = recognise(graph).expect_err("the graph is not chordal").nodes;
    assert_eq!(Instance::new(graph).check_chordless_cycle(&cycle), Ok(()));
    cycle
}

/// Two triangles 0-1-2 and 1-2-3 that share an edge, with a doubled edge and a self-loop,
/// and node 4 alone.
fn diamond() -> Graph {
    graph(5, &[(0, 1), (1, 2), (2, 0), (1, 3), (2, 3), (1, 0), (3, 3)])
}

#[test]
fn self_loops_and_parallel_edges_change_nothing() {
    let order = checked_chordal(&diamond());

    assert_eq!(order.maximum_clique().len(), 3);
    assert_eq!(order.maximum_independent_set(), nodes(&[0, 3, 4]));
}

#[test]
fn a_graph_with_no_nodes_is_chordal_and_empty() {
    let order = checked_chordal(&graph(0, &[]));

    assert!(order.order().is_empty());
    assert!(order.maximum_clique().is_empty());
    assert_eq!(order.colouring().colour_count, 0);
    assert!(order.maximum_independent_set().is_empty());
}

#[test]
fn every_cycle_of_four_or_more_nodes_is_its_own_witness() {
    for length in 4..=40 {
        assert_eq!(checked_cycle(&cycle(length).unwrap()).len(), length as usize);
    }
    assert_eq!(checked_chordal(&cycle(3).unwrap()).maximum_clique().len(), 3);
}

#[test]
fn complete_graphs_and_trees_are_chordal() {
    for size in 1..=12 {
        let order = checked_chordal(&complete(size).unwrap());
        assert_eq!(order.maximum_clique().len(), size as usize);
        assert_eq!(order.maximum_independent_set().len(), 1);
    }
    for seed in 0..8 {
        let order = checked_chordal(&random_tree(200, seed).unwrap());
        assert_eq!(order.maximum_clique().len(), 2);
    }
}

#[test]
fn every_k_tree_and_random_chordal_graph_is_recognised() {
    for width in 1..=6 {
        for seed in 0..4 {
            let order = checked_chordal(&k_tree(300, width, seed).unwrap());
            assert_eq!(order.maximum_clique().len(), width as usize + 1);

            let order = checked_chordal(&random_chordal(300, width, seed).unwrap());
            assert!(order.maximum_clique().len() <= width as usize + 1);
        }
    }
    checked_chordal(&random_chordal(50, 0, 1).unwrap());
}

#[test]
fn large_graphs_that_are_not_chordal_give_a_chordless_cycle() {
    for seed in 0..4 {
        checked_cycle(&gnm(300, 900, seed).unwrap());
        checked_cycle(&partial_k_tree(300, 5, 900, seed).unwrap());
    }
    checked_cycle(&grid(12, 15).unwrap());
}

#[test]
fn the_checker_refuses_wrong_orders_cycles_and_independent_sets() {
    let diamond = diamond();
    let instance = Instance::new(&diamond);
    assert_eq!(instance.check_elimination_order(&nodes(&[0, 3, 1, 2, 4])), Ok(()));
    assert_eq!(instance.check_independent_set(&nodes(&[4, 0, 3])), Ok(()));

    assert_eq!(
        instance.check_elimination_order(&nodes(&[1, 0, 2, 3, 4])),
        Err(Violation::NotSimplicial {
            node: NodeId::new(1),
            first: NodeId::new(0),
            second: NodeId::new(3)
        })
    );
    assert_eq!(
        instance.check_elimination_order(&nodes(&[0, 3, 1, 2])),
        Err(Violation::EntryCount { nodes: 5, entries: 4 })
    );
    assert_eq!(
        instance.check_elimination_order(&nodes(&[0, 3, 1, 1, 4])),
        Err(Violation::RepeatedNode { node: NodeId::new(1) })
    );
    assert_eq!(
        instance.check_independent_set(&nodes(&[0, 3, 2])),
        Err(Violation::Joined {
            first: NodeId::new(0),
            second: NodeId::new(2)
        })
    );
    // The self-loop on node 3 does not join it to the set.
    assert_eq!(instance.check_independent_set(&nodes(&[3])), Ok(()));
    assert_eq!(
        instance.check_independent_set(&nodes(&[3, 5])),
        Err(Violation::UnknownNode { node: NodeId::new(5) })
    );

    // A five-cycle 0-1-2-3-4 with the chord 1-3.
    let house = graph(5, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 0), (1, 3)]);
    let instance = Instance::new(&house);
    assert_eq!(instance.check_chordless_cycle(&nodes(&[0, 1, 3, 4])), Ok(()));
    assert_eq!(
        instance.check_chordless_cycle(&nodes(&[0, 1, 2, 3, 4])),
        Err(Violation::Chord {
            first: NodeId::new(1),
            second: NodeId::new(3)
        })
    );
    assert_eq!(
        instance.check_chordless_cycle(&nodes(&[0, 1, 2, 4])),
        Err(Violation::NotAdjacent {
            first: NodeId::new(2),
            second: NodeId::new(4)
        })
    );
    assert_eq!(
        instance.check_chordless_cycle(&nodes(&[1, 2, 3])),
        Err(Violation::ShortCycle { length: 3 })
    );
    assert_eq!(
        instance.check_chordless_cycle(&nodes(&[0, 1, 3, 0])),
        Err(Violation::RepeatedNode { node: NodeId::new(0) })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_verdict_agrees_with_the_brute_force_search(graph in multigraphs()) {
        let is_chordal = brute_force::is_chordal(&graph).unwrap();

        prop_assert_eq!(recognise(&graph).is_ok(), is_chordal);
        if !is_chordal {
            checked_cycle(&graph);
        }
    }

    #[test]
    fn on_chordal_graphs_the_clique_colouring_and_independent_set_are_optimal(graph in chordal_multigraphs()) {
        prop_assert!(brute_force::is_chordal(&graph).unwrap());

        let order = checked_chordal(&graph);
        let clique_number = brute_force::clique_number(&graph).unwrap();
        prop_assert_eq!(order.maximum_clique().len() as u32, clique_number);
        prop_assert_eq!(order.colouring().colour_count, brute_force::chromatic_number(&graph).unwrap());
        prop_assert_eq!(
            order.maximum_independent_set().len() as u32,
            brute_force::independence_number(&graph).unwrap()
        );
    }

    #[test]
    fn permuting_the_edges_changes_neither_the_verdict_nor_the_clique_number(
        graph in multigraphs(),
        salt in any::<u64>(),
    ) {
        let pairs: Vec<(u32, u32)> = graph
            .edges()
            .iter()
            .map(|&[first, second]| (first.index() as u32, second.index() as u32))
            .collect();
        let order = shuffled(pairs.len(), salt);
        // Each edge may also be written from its other end.
        let permuted: Vec<(u32, u32)> = order
            .iter()
            .map(|&edge| {
                let (first, second) = pairs[edge];
                if edge % 2 == 0 { (first, second) } else { (second, first) }
            })
            .collect();
        let permuted = self::graph(graph.node_count(), &permuted);

        let clique_size = |graph: &Graph| recognise(graph).map(|order| order.maximum_clique().len());
        prop_assert_eq!(clique_size(&permuted).is_ok(), clique_size(&graph).is_ok());
        prop_assert_eq!(clique_size(&permuted).ok(), clique_size(&graph).ok());
    }
}
