//! Colour refinement against naive iterated refinement.

use campion_graph::colour_refinement::{ColourCountError, StableColouring, refine, stable_colouring};
use campion_graph::{Graph, NodeId};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// A graph of up to `max_nodes` nodes, with self-loops and parallel edges, and an initial
/// colouring of up to three colours.
fn coloured_graph(max_nodes: u32) -> impl Strategy<Value = (Graph, Vec<u32>)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        (
            prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize),
            prop::collection::vec(0..3u32, nodes as usize),
        )
            .prop_map(move |(pairs, initial)| (graph(nodes, &pairs), initial))
    })
}

/// Names each value by its rank among the distinct values.
fn ranked<T: Ord + Clone>(values: &[T]) -> Vec<u32> {
    let mut distinct = values.to_vec();
    distinct.sort();
    distinct.dedup();
    values
        .iter()
        .map(|value| distinct.binary_search(value).unwrap() as u32)
        .collect()
}

/// Refines `initial` by each node's multiset of neighbour colours until no class splits.
fn naive_refinement(graph: &Graph, initial: &[u32]) -> Vec<u32> {
    let mut colours = ranked(initial);
    loop {
        let signatures: Vec<(u32, Vec<u32>)> = (0..graph.node_count())
            .map(|node| {
                let mut around: Vec<u32> = graph
                    .neighbours(NodeId::new(node))
                    .iter()
                    .map(|neighbour| colours[neighbour.index()])
                    .collect();
                around.sort_unstable();
                (colours[node as usize], around)
            })
            .collect();
        let next = ranked(&signatures);
        if next.iter().max() == colours.iter().max() {
            return colours;
        }
        colours = next;
    }
}

/// Names each colour by the first node that has it, so that equal partitions are equal.
fn partition(colours: &[u32]) -> Vec<usize> {
    colours
        .iter()
        .map(|colour| colours.iter().position(|other| other == colour).unwrap())
        .collect()
}

/// Returns whether nodes of one colour have the same number of neighbours of each colour.
fn is_stable(graph: &Graph, colouring: &StableColouring) -> bool {
    let profiles: Vec<Vec<u32>> = (0..graph.node_count())
        .map(|node| {
            let mut profile = vec![0; colouring.count as usize];
            for neighbour in graph.neighbours(NodeId::new(node)) {
                profile[colouring.colours[neighbour.index()] as usize] += 1;
            }
            profile
        })
        .collect();
    let colours = &colouring.colours;
    (0..colours.len()).all(|a| (0..a).all(|b| colours[a] != colours[b] || profiles[a] == profiles[b]))
}

#[test]
fn colour_refinement_cannot_tell_a_hexagon_from_two_triangles() {
    let hexagon_and_triangles = graph(
        12,
        &[
            (0, 1),
            (1, 2),
            (2, 3),
            (3, 4),
            (4, 5),
            (5, 0),
            (6, 7),
            (7, 8),
            (8, 6),
            (9, 10),
            (10, 11),
            (11, 9),
        ],
    );

    assert_eq!(stable_colouring(&hexagon_and_triangles).count, 1);
}

#[test]
fn parallel_edges_count_as_multiplicities() {
    let path = graph(3, &[(0, 1), (0, 1), (1, 2)]);

    assert_eq!(stable_colouring(&path).count, 3);
}

#[test]
fn an_initial_colouring_needs_one_colour_per_node() {
    let path = graph(3, &[(0, 1), (1, 2)]);

    assert_eq!(refine(&path, &[0, 1]), Err(ColourCountError { nodes: 3, colours: 2 }));
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_colouring_is_stable_with_dense_names((graph, initial) in coloured_graph(10)) {
        for colouring in [stable_colouring(&graph), refine(&graph, &initial).unwrap()] {
            prop_assert!(is_stable(&graph, &colouring));
            let mut names = colouring.colours.clone();
            names.sort_unstable();
            names.dedup();
            prop_assert_eq!(names, (0..colouring.count).collect::<Vec<u32>>());
        }
    }

    #[test]
    fn the_partition_matches_naive_refinement((graph, initial) in coloured_graph(10)) {
        let uniform = vec![0; graph.node_count() as usize];

        prop_assert_eq!(
            partition(&stable_colouring(&graph).colours),
            partition(&naive_refinement(&graph, &uniform))
        );
        prop_assert_eq!(
            partition(&refine(&graph, &initial).unwrap().colours),
            partition(&naive_refinement(&graph, &initial))
        );
    }

    #[test]
    fn relabelling_the_nodes_keeps_every_colour_name(
        (graph, initial) in coloured_graph(10),
        node_salt: u64,
        edge_salt: u64,
    ) {
        let relabel = shuffled(graph.node_count() as usize, node_salt);
        let pairs: Vec<(u32, u32)> = shuffled(graph.edges().len(), edge_salt)
            .into_iter()
            .map(|position| {
                let [first, second] = graph.edges()[position];
                (relabel[first.index()] as u32, relabel[second.index()] as u32)
            })
            .collect();
        let relabelled = self::graph(graph.node_count(), &pairs);
        let mut moved_initial = vec![0; initial.len()];
        for (node, &colour) in initial.iter().enumerate() {
            moved_initial[relabel[node]] = colour;
        }

        let colouring = refine(&graph, &initial).unwrap();
        let moved = refine(&relabelled, &moved_initial).unwrap();

        prop_assert_eq!(moved.count, colouring.count);
        for (node, &colour) in colouring.colours.iter().enumerate() {
            prop_assert_eq!(moved.colours[relabel[node]], colour);
        }
    }
}
