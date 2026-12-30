//! Edge colourings against the maximum degree and the brute-force chromatic index, on
//! simple graphs, bipartite multigraphs and refused multigraphs, and their checker against
//! wrong claims.

use campion_graph::edge_colouring::{EdgeColouring, Instance, ParallelEdges, Violation, colour_edges};
use campion_graph::generators::{complete, cycle, gnm, star};
use campion_graph::{EdgeId, Graph, NodeId, brute_force, two_colour};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Simple graphs of up to `max_nodes` nodes, from empty to complete.
fn simple_graphs(max_nodes: u32) -> impl Strategy<Value = Graph> {
    (1..=max_nodes)
        .prop_flat_map(|nodes| (Just(nodes), 0..=nodes * (nodes - 1) / 2, any::<u64>()))
        .prop_map(|(nodes, edges, seed)| gnm(nodes, edges, seed).unwrap())
}

/// Endpoint pairs that join a left side below `left` to a right side, from either end, with
/// parallel edges and self-loops.
fn bipartite_multigraph_pairs() -> impl Strategy<Value = (u32, Pairs)> {
    (1..=12_u32, 1..=12_u32).prop_flat_map(|(left, right)| {
        let nodes = left + right;
        let pair = prop_oneof![
            8 => (0..left, left..nodes),
            8 => (left..nodes, 0..left),
            1 => (0..nodes).prop_map(|node| (node, node)),
        ];
        (Just(nodes), prop::collection::vec(pair, 0..=100))
    })
}

/// Endpoint pairs on up to ten nodes, with self-loops and parallel edges likely.
fn multigraph_pairs() -> impl Strategy<Value = (u32, Pairs)> {
    (1..=10_u32).prop_flat_map(|nodes| (Just(nodes), prop::collection::vec((0..nodes, 0..nodes), 0..=16)))
}

/// Returns the most edges other than self-loops at one node.
fn degree_bound(graph: &Graph) -> u32 {
    let mut degrees = vec![0; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        if first != second {
            degrees[first.index()] += 1;
            degrees[second.index()] += 1;
        }
    }
    degrees.into_iter().max().unwrap_or(0)
}

/// Colours the edges of `graph` and checks the result, whose colours must run from zero up
/// to their count and whose maximum degree must be right.
fn checked(graph: &Graph) -> EdgeColouring {
    let found = colour_edges(graph).unwrap();
    assert_eq!(
        Instance::new(graph).check_colouring(&found.colours, found.colour_count),
        Ok(())
    );
    assert!(
        found
            .colours
            .iter()
            .flatten()
            .all(|&colour| colour < found.colour_count)
    );
    assert_eq!(found.maximum_degree, degree_bound(graph));
    found
}

/// A path 0 - 1 - 2 - 3 with a self-loop on node 1.
fn path_with_loop() -> Graph {
    graph(4, &[(0, 1), (1, 2), (1, 1), (2, 3)])
}

#[test]
fn the_checker_accepts_any_proper_colouring() {
    let graph = path_with_loop();
    let instance = Instance::new(&graph);

    assert_eq!(instance.check_colouring(&[Some(0), Some(1), None, Some(0)], 2), Ok(()));
    assert_eq!(instance.check_colouring(&[Some(7), Some(1), None, Some(4)], 3), Ok(()));
}

#[test]
fn the_checker_refuses_wrong_claims() {
    let graph = path_with_loop();
    let instance = Instance::new(&graph);
    let edge = EdgeId::new;

    for (colours, colour_count, violation) in [
        (
            vec![Some(0), Some(1), Some(1), Some(1)],
            2,
            Violation::ColouredSelfLoop { edge: edge(2) },
        ),
        (
            vec![Some(0), Some(1), None, Some(1)],
            2,
            Violation::SameColour {
                node: NodeId::new(2),
                first: edge(1),
                second: edge(3),
            },
        ),
        (
            vec![Some(0), None, None, Some(1)],
            2,
            Violation::Uncoloured { edge: edge(1) },
        ),
        (
            vec![Some(0), Some(1), None],
            2,
            Violation::EntryCount { edges: 4, entries: 3 },
        ),
        (
            vec![Some(0), Some(1), None, Some(0)],
            3,
            Violation::WrongColourCount {
                claimed: 3,
                distinct: 2,
            },
        ),
        (
            vec![Some(0), Some(1), None, Some(0)],
            1,
            Violation::WrongColourCount {
                claimed: 1,
                distinct: 2,
            },
        ),
    ] {
        assert_eq!(instance.check_colouring(&colours, colour_count), Err(violation));
    }
}

#[test]
fn graphs_without_edges_need_no_colour() {
    for graph in [graph(0, &[]), graph(3, &[]), graph(2, &[(0, 0), (1, 1), (1, 1)])] {
        let found = checked(&graph);
        assert_eq!((found.colour_count, found.maximum_degree), (0, 0));
    }
}

#[test]
fn odd_complete_graphs_and_odd_cycles_take_one_colour_more_than_their_degree() {
    // A colour covers at most half of the nodes, rounded down, so these need the extra one.
    for nodes in [3, 5, 7, 9, 21] {
        assert_eq!(checked(&complete(nodes).unwrap()).colour_count, nodes);
        assert_eq!(checked(&cycle(nodes).unwrap()).colour_count, 3);
    }
}

#[test]
fn a_large_star_takes_a_colour_per_leaf() {
    assert_eq!(checked(&star(20_001).unwrap()).colour_count, 20_000);
}

#[test]
fn parallel_edges_are_refused_only_beside_an_odd_cycle() {
    let triangle = graph(5, &[(3, 4), (0, 1), (1, 2), (4, 3), (2, 0)]);
    let parallel = ParallelEdges {
        first: EdgeId::new(0),
        second: EdgeId::new(3),
    };
    assert_eq!(colour_edges(&triangle), Err(parallel));

    let square = graph(4, &[(0, 1), (1, 2), (2, 3), (3, 0), (1, 0)]);
    assert_eq!(checked(&square).colour_count, 3);
}

/// Three nodes with four parallel edges between each two have maximum degree 8, and need 12
/// colours, because every two edges share a node.
#[test]
fn the_oracle_shows_that_parallel_edges_break_the_degree_bound() {
    let fat_triangle = graph(3, &[(0, 1), (1, 2), (2, 0)].repeat(4));

    assert_eq!(brute_force::chromatic_index(&fat_triangle), Ok(12));
    assert_eq!(degree_bound(&fat_triangle), 8);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn simple_graphs_take_at_most_one_colour_more_than_their_degree(graph in simple_graphs(30)) {
        let found = checked(&graph);

        prop_assert!(found.colour_count <= found.maximum_degree + 1);
    }

    #[test]
    fn bipartite_multigraphs_take_exactly_their_degree((nodes, pairs) in bipartite_multigraph_pairs()) {
        let found = checked(&graph(nodes, &pairs));

        prop_assert_eq!(found.colour_count, found.maximum_degree);
    }

    /// The oracle agrees that the count is optimal on bipartite graphs and at most one more
    /// on the others, and the refused graphs are those with an odd cycle and parallel edges.
    #[test]
    fn small_multigraphs_meet_the_oracle((nodes, pairs) in multigraph_pairs()) {
        let graph = graph(nodes, &pairs);
        let is_bipartite = two_colour(&graph).is_ok();
        let has_parallel_edges = brute_force::simple_adjacency(&graph)
            .iter()
            .any(|neighbours| neighbours.values().any(|edges| edges.len() > 1));

        match colour_edges(&graph) {
            Ok(_) => {
                prop_assert!(is_bipartite || !has_parallel_edges);
                let colour_count = checked(&graph).colour_count;
                let chromatic_index = brute_force::chromatic_index(&graph).unwrap();
                let excess = u32::from(!is_bipartite);
                prop_assert!((chromatic_index..=chromatic_index + excess).contains(&colour_count));
            }
            Err(ParallelEdges { first, second }) => {
                prop_assert!(!is_bipartite);
                let ends = |edge| {
                    let mut ends = graph.ends(edge);
                    ends.sort_unstable();
                    ends
                };
                prop_assert!(first < second && ends(first) == ends(second));
            }
        }
    }

    #[test]
    fn permuting_the_input_edges_keeps_the_colours_of_a_simple_graph(graph in simple_graphs(20), salt: u64) {
        assert_same_colours_when_permuted(&graph, salt);
    }

    #[test]
    fn permuting_the_input_edges_keeps_the_colours_of_a_bipartite_multigraph(
        (nodes, pairs) in bipartite_multigraph_pairs(),
        salt: u64,
    ) {
        assert_same_colours_when_permuted(&graph(nodes, &pairs), salt);
    }
}

/// Permutes the edges of `before`, reversing some, and asserts that the colour count and
/// the colours between each two nodes stay the same.
fn assert_same_colours_when_permuted(before: &Graph, salt: u64) {
    let pairs: Pairs = shuffled(before.edge_count() as usize, salt)
        .into_iter()
        .map(|index| {
            let [first, second] = before.edges()[index].map(|node| node.index() as u32);
            if index % 2 == 0 {
                (first, second)
            } else {
                (second, first)
            }
        })
        .collect();
    let after = graph(before.node_count(), &pairs);

    let (found_before, found_after) = (checked(before), checked(&after));

    assert_eq!(found_before.colour_count, found_after.colour_count);
    assert_eq!(
        coloured_pairs(before, &found_before),
        coloured_pairs(&after, &found_after)
    );
}

/// Returns each edge's ends, the lower first, with its colour, in ascending order.
fn coloured_pairs(graph: &Graph, colouring: &EdgeColouring) -> Vec<([NodeId; 2], Option<u32>)> {
    let mut coloured: Vec<([NodeId; 2], Option<u32>)> = graph
        .edges()
        .iter()
        .zip(&colouring.colours)
        .map(|(&[first, second], &colour)| ([first.min(second), first.max(second)], colour))
        .collect();
    coloured.sort_unstable();
    coloured
}
