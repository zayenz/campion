//! Greedy colourings and the greedy clique against the brute-force chromatic number and
//! known families, and their checker against wrong claims.

use campion_graph::colouring::{
    Colouring, Instance, Violation, dsatur, greedy_clique, largest_first, rlf, smallest_last,
};
use campion_graph::generators::{complete, cycle, gnm, grid, k_tree, random_bipartite};
use campion_graph::{Graph, NodeId, brute_force, degeneracy};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Heuristic = fn(&Graph) -> Colouring;

/// Each heuristic, with its name for failure messages.
const HEURISTICS: [(&str, Heuristic); 4] = [
    ("dsatur", dsatur),
    ("largest_first", largest_first),
    ("smallest_last", smallest_last),
    ("rlf", rlf),
];

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Multigraphs with self-loops and parallel edges, small enough for the oracle.
fn multigraphs() -> impl Strategy<Value = Graph> {
    (1..=10_u32).prop_flat_map(|nodes| {
        prop::collection::vec((0..nodes, 0..nodes), 0..=30).prop_map(move |pairs| graph(nodes, &pairs))
    })
}

/// Bipartite multigraphs, with the left side below `left` and parallel edges.
fn bipartite_multigraphs() -> impl Strategy<Value = Graph> {
    (1..=12_u32, 1..=12_u32).prop_flat_map(|(left, right)| {
        prop::collection::vec((0..left, left..left + right), 0..=60).prop_map(move |pairs| graph(left + right, &pairs))
    })
}

fn max_degree(graph: &Graph) -> u32 {
    brute_force::simple_adjacency(graph)
        .iter()
        .map(|neighbours| neighbours.len() as u32)
        .max()
        .unwrap_or(0)
}

/// Runs `heuristic` on `graph` and checks its colouring, which must use colours from zero
/// up to its count.
fn checked(heuristic: Heuristic, graph: &Graph) -> Colouring {
    let found = heuristic(graph);
    assert_eq!(
        Instance::new(graph).check_colouring(&found.colours, found.colour_count),
        Ok(())
    );
    assert!(found.colours.iter().all(|&colour| colour < found.colour_count));
    found
}

fn checked_clique(graph: &Graph) -> Vec<NodeId> {
    let clique = greedy_clique(graph);
    assert_eq!(Instance::new(graph).check_clique(&clique), Ok(()));
    clique
}

/// Asserts that every heuristic stays within the maximum degree plus one colours, and
/// smallest-last within the degeneracy plus one.
fn assert_within_degree_bounds(graph: &Graph) {
    let bound = max_degree(graph) + 1;
    for (name, heuristic) in HEURISTICS {
        let found = checked(heuristic, graph);
        assert!(
            found.colour_count <= bound,
            "{name} uses {} colours",
            found.colour_count
        );
    }
    let degeneracy = degeneracy::core_decomposition(graph).degeneracy;
    assert!(checked(smallest_last, graph).colour_count <= degeneracy + 1);
}

/// A triangle of nodes 0, 1 and 2 with a doubled edge and a self-loop, a pendant node 3
/// on node 0, and node 4 alone.
fn triangle_with_pendant() -> Graph {
    graph(5, &[(0, 1), (1, 2), (2, 0), (1, 0), (2, 2), (0, 3)])
}

#[test]
fn self_loops_and_parallel_edges_change_nothing() {
    let graph = triangle_with_pendant();

    for (name, heuristic) in HEURISTICS {
        let found = checked(heuristic, &graph);
        assert_eq!(found.colour_count, 3, "{name}");
    }
    assert_eq!(dsatur(&graph).colours, [0, 1, 2, 1, 0]);
    assert_eq!(checked_clique(&graph), nodes(&[0, 1, 2]));
}

#[test]
fn a_graph_with_no_nodes_needs_no_colours() {
    let graph = graph(0, &[]);

    for (name, heuristic) in HEURISTICS {
        assert_eq!(checked(heuristic, &graph).colour_count, 0, "{name}");
    }
    assert!(checked_clique(&graph).is_empty());
}

#[test]
fn a_complete_graph_needs_a_colour_per_node() {
    for size in 1..=12 {
        let graph = complete(size).unwrap();
        for (name, heuristic) in HEURISTICS {
            assert_eq!(checked(heuristic, &graph).colour_count, size, "{name}");
        }
        assert_eq!(checked_clique(&graph).len(), size as usize);
        assert_eq!(brute_force::chromatic_number(&graph), Ok(size));
    }
}

#[test]
fn an_odd_cycle_needs_three_colours_and_an_even_one_two() {
    for length in 3..=12 {
        let graph = cycle(length).unwrap();
        let needed = if length % 2 == 0 { 2 } else { 3 };
        assert_eq!(checked(dsatur, &graph).colour_count, needed);
        assert_eq!(brute_force::chromatic_number(&graph), Ok(needed));
    }
}

#[test]
fn a_k_tree_has_a_clique_that_proves_its_colouring_optimal() {
    for width in 1..=6 {
        let tree = k_tree(300, width, u64::from(width)).unwrap();

        assert_eq!(checked(smallest_last, &tree).colour_count, width + 1);
        assert_eq!(checked_clique(&tree).len(), width as usize + 1);
    }
}

#[test]
fn every_heuristic_stays_within_the_degree_bounds_on_generated_graphs() {
    for seed in 0..4 {
        assert_within_degree_bounds(&gnm(200, 1500, seed).unwrap());
        assert_within_degree_bounds(&k_tree(150, 4, seed).unwrap());
    }
    assert_within_degree_bounds(&grid(12, 15).unwrap());
}

#[test]
fn dsatur_colours_generated_bipartite_graphs_with_two_colours() {
    for seed in 0..8 {
        let bipartite = random_bipartite(40, 60, 400, seed).unwrap();
        assert!(checked(dsatur, &bipartite.graph).colour_count <= 2);
    }
    assert_eq!(checked(dsatur, &grid(9, 11).unwrap()).colour_count, 2);
}

#[test]
fn the_checker_refuses_improper_colourings_wrong_counts_and_false_cliques() {
    let graph = triangle_with_pendant();
    let instance = Instance::new(&graph);
    assert_eq!(instance.check_colouring(&[0, 1, 2, 1, 0], 3), Ok(()));
    assert_eq!(instance.check_clique(&nodes(&[2, 0, 1])), Ok(()));

    assert_eq!(
        instance.check_colouring(&[0, 1, 2, 1], 3),
        Err(Violation::EntryCount { nodes: 5, entries: 4 })
    );
    assert_eq!(
        instance.check_colouring(&[0, 1, 1, 2, 0], 3),
        Err(Violation::SameColour {
            first: NodeId::new(1),
            second: NodeId::new(2)
        })
    );
    assert_eq!(
        instance.check_colouring(&[0, 1, 2, 1, 0], 2),
        Err(Violation::WrongColourCount {
            claimed: 2,
            distinct: 3
        })
    );
    assert_eq!(
        instance.check_colouring(&[0, 1, 2, 1, 3], 3),
        Err(Violation::WrongColourCount {
            claimed: 3,
            distinct: 4
        })
    );
    assert_eq!(
        instance.check_clique(&nodes(&[0, 1, 3])),
        Err(Violation::NotAdjacent {
            first: NodeId::new(1),
            second: NodeId::new(3)
        })
    );
    // The self-loop on node 2 does not make it a clique with itself.
    assert_eq!(
        instance.check_clique(&nodes(&[2, 2])),
        Err(Violation::RepeatedNode { node: NodeId::new(2) })
    );
    assert_eq!(
        instance.check_clique(&nodes(&[0, 5])),
        Err(Violation::UnknownNode { node: NodeId::new(5) })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn no_colouring_beats_the_chromatic_number_and_no_clique_exceeds_it(graph in multigraphs()) {
        let chromatic_number = brute_force::chromatic_number(&graph).unwrap();

        for (name, heuristic) in HEURISTICS {
            let found = checked(heuristic, &graph);
            prop_assert!(found.colour_count >= chromatic_number, "{name}");
        }
        prop_assert!(checked_clique(&graph).len() as u32 <= chromatic_number);
    }

    #[test]
    fn every_heuristic_stays_within_the_degree_bounds(graph in multigraphs()) {
        assert_within_degree_bounds(&graph);
    }

    #[test]
    fn dsatur_colours_a_bipartite_graph_with_two_colours(graph in bipartite_multigraphs()) {
        prop_assert!(checked(dsatur, &graph).colour_count <= 2);
    }

    #[test]
    fn permuting_the_edges_changes_no_colouring(graph in multigraphs(), salt in any::<u64>()) {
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

        for (name, heuristic) in HEURISTICS {
            prop_assert_eq!(heuristic(&permuted), heuristic(&graph), "{}", name);
        }
        prop_assert_eq!(greedy_clique(&permuted), greedy_clique(&graph));
    }
}
