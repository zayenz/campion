//! The public behaviour of the seeded generators.

use std::collections::{BTreeMap, BTreeSet};

use campion_graph::generators::{
    GeneratorError, RandomBipartite, barabasi_albert, complete, cube, cycle, directed_gnm, dodecahedron, fill_weights,
    gnm, grid, grid_digraph, grid_network, havel_hakimi, heawood, icosahedron, k_tree, octahedron, partial_k_tree,
    path, petersen, planar_triangulation, point_distances, product_costs, random_bipartite, random_chordal, random_dag,
    random_regular, random_tree, ring_of_cliques, rooted_gnm, series_parallel, star, tetrahedron,
};
use campion_graph::{Digraph, Graph, NodeId, bfs, components, directed_bfs, two_colour};
use campion_testkit::property_config;
use proptest::prelude::*;

/// The most edges a graph can have, as `GraphError::TooManyEdges` states it.
const EDGE_LIMIT: u64 = (u32::MAX / 2) as u64;

fn pairs(edges: &[[NodeId; 2]]) -> Vec<(u32, u32)> {
    edges
        .iter()
        .map(|[first, second]| (first.index() as u32, second.index() as u32))
        .collect()
}

fn pairs_of(graph: &Graph) -> Vec<(u32, u32)> {
    pairs(graph.edges())
}

fn pairs_of_digraph(graph: &Digraph) -> Vec<(u32, u32)> {
    pairs(graph.edges())
}

fn is_simple(graph: &Graph) -> bool {
    let unordered: BTreeSet<_> = pairs_of(graph)
        .into_iter()
        .map(|(first, second)| (first.min(second), first.max(second)))
        .collect();
    unordered.len() == graph.edge_count() as usize && unordered.iter().all(|(first, second)| first != second)
}

fn is_connected(graph: &Graph) -> bool {
    components(graph).count == 1
}

#[test]
fn fixed_shapes_have_their_edges() {
    assert_eq!(pairs_of(&path(4).unwrap()), [(0, 1), (1, 2), (2, 3)]);
    assert_eq!(pairs_of(&cycle(3).unwrap()), [(0, 1), (1, 2), (2, 0)]);
    assert_eq!(pairs_of(&star(4).unwrap()), [(0, 1), (0, 2), (0, 3)]);
    assert_eq!(
        pairs_of(&complete(4).unwrap()),
        [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)]
    );
    assert_eq!(
        pairs_of(&grid(2, 3).unwrap()),
        [(0, 1), (0, 3), (1, 2), (1, 4), (2, 5), (3, 4), (4, 5)]
    );
}

#[test]
fn small_cycles_keep_one_edge_per_node() {
    assert_eq!(pairs_of(&cycle(1).unwrap()), [(0, 0)]);
    assert_eq!(pairs_of(&cycle(2).unwrap()), [(0, 1), (1, 0)]);
}

#[test]
fn no_nodes_give_an_empty_graph() {
    let empty = Graph::from_edges(0, &[], &[]).unwrap();
    let empty_digraph = Digraph::from_edges(0, &[], &[]).unwrap();

    assert_eq!(path(0).unwrap(), empty);
    assert_eq!(cycle(0).unwrap(), empty);
    assert_eq!(star(0).unwrap(), empty);
    assert_eq!(complete(0).unwrap(), empty);
    assert_eq!(grid(0, 0).unwrap(), empty);
    assert_eq!(grid(0, u32::MAX).unwrap(), empty);
    assert_eq!(grid(u32::MAX, 0).unwrap(), empty);
    assert_eq!(random_tree(0, 1).unwrap(), empty);
    assert_eq!(gnm(0, 0, 1).unwrap(), empty);
    assert_eq!(random_bipartite(0, 0, 0, 1).unwrap().graph, empty);
    assert_eq!(directed_gnm(0, 0, 1).unwrap(), empty_digraph);
    assert_eq!(random_dag(0, 0, 1).unwrap(), empty_digraph);
}

#[test]
fn one_node_has_no_edges_except_in_a_cycle() {
    let single = Graph::from_edges(1, &[], &[]).unwrap();

    assert_eq!(path(1).unwrap(), single);
    assert_eq!(star(1).unwrap(), single);
    assert_eq!(complete(1).unwrap(), single);
    assert_eq!(grid(1, 1).unwrap(), single);
    assert_eq!(random_tree(1, 1).unwrap(), single);
    assert_eq!(gnm(1, 0, 1).unwrap(), single);
    assert_eq!(directed_gnm(1, 0, 1).unwrap().edge_count(), 0);
    assert_eq!(random_dag(1, 0, 1).unwrap().edge_count(), 0);
}

#[test]
fn a_bipartite_graph_may_have_an_empty_side() {
    let RandomBipartite { graph, sides } = random_bipartite(3, 0, 0, 1).unwrap();
    assert_eq!((graph.node_count(), graph.edge_count()), (3, 0));
    assert!(!sides.is_right(NodeId::new(2)));

    let RandomBipartite { graph, sides } = random_bipartite(0, 3, 0, 1).unwrap();
    assert_eq!((graph.node_count(), graph.edge_count()), (3, 0));
    assert!(sides.is_right(NodeId::new(0)));
}

#[test]
fn random_families_pin_their_output_exactly() {
    // These values come from a separate model in arbitrary-precision arithmetic,
    // not from this code. A change here breaks every manifest that pins a
    // generated instance.
    assert_eq!(
        pairs_of(&gnm(8, 6, 42).unwrap()),
        [(0, 2), (2, 4), (1, 6), (3, 6), (4, 6), (4, 7)]
    );
    assert_eq!(
        pairs_of_digraph(&directed_gnm(5, 6, 42).unwrap()),
        [(0, 1), (0, 3), (0, 4), (1, 3), (3, 1), (3, 4)]
    );
    assert_eq!(
        pairs_of(&random_bipartite(3, 4, 5, 42).unwrap().graph),
        [(0, 4), (1, 4), (2, 3), (2, 5), (2, 6)]
    );
    assert_eq!(
        pairs_of_digraph(&random_dag(6, 5, 7).unwrap()),
        [(0, 1), (1, 2), (0, 3), (1, 3), (3, 4)]
    );
    assert_eq!(
        pairs_of(&random_tree(7, 42).unwrap()),
        [(0, 1), (1, 2), (0, 3), (0, 4), (0, 5), (0, 6)]
    );
    assert_eq!(
        pairs_of(&barabasi_albert(8, 2, 42).unwrap()),
        [
            (0, 2),
            (1, 2),
            (1, 3),
            (2, 3),
            (1, 4),
            (2, 4),
            (1, 5),
            (2, 5),
            (2, 6),
            (3, 6),
            (2, 7),
            (3, 7)
        ]
    );
    assert_eq!(
        pairs_of(&random_regular(8, 3, 42).unwrap()),
        [
            (0, 3),
            (0, 5),
            (0, 7),
            (1, 2),
            (1, 3),
            (1, 7),
            (2, 4),
            (2, 5),
            (3, 6),
            (4, 6),
            (4, 7),
            (5, 6)
        ]
    );
    // This one is made from its missing edges.
    assert_eq!(
        pairs_of(&random_regular(7, 4, 42).unwrap()),
        [
            (0, 3),
            (0, 4),
            (0, 5),
            (0, 6),
            (1, 3),
            (1, 4),
            (1, 5),
            (1, 6),
            (2, 3),
            (2, 4),
            (2, 5),
            (2, 6),
            (3, 6),
            (4, 5)
        ]
    );

    let mut weights = [0; 6];
    fill_weights(&mut weights, -10..=10, 42).unwrap();
    assert_eq!(weights, [9, 9, -10, -1, 3, 8]);

    let mut weights = [0; 3];
    fill_weights(&mut weights, i64::MIN..=i64::MAX, 42).unwrap();
    assert_eq!(
        weights,
        [4456085495900499605, -6273545944727883517, -4084088288392011950]
    );
}

#[test]
fn product_costs_multiply_positions_within_sides() {
    let RandomBipartite { graph, sides } = random_bipartite(3, 4, 5, 42).unwrap();

    // The edges are (0, 4), (1, 4), (2, 3), (2, 5) and (2, 6), and node 3 is the
    // first on the right.
    assert_eq!(product_costs(&graph, &sides, 5).unwrap(), [10, 20, 15, 45, 60]);
    assert_eq!(
        product_costs(&graph, &sides, i64::MAX / 4),
        Err(GeneratorError::CostOverflow)
    );
}

#[test]
fn point_distances_round_distances_within_the_square() {
    let graph = complete(30).unwrap();

    // Every coordinate is 0 or 1, so a distance is 0, 1 or √2, which rounds to 1.
    let distances = point_distances(&graph, 1, 7);
    assert!(distances.contains(&0) && distances.contains(&1));
    assert!(distances.iter().all(|&distance| distance <= 1));

    assert_eq!(point_distances(&graph, 1000, 7), point_distances(&graph, 1000, 7));
    assert_ne!(point_distances(&graph, 1000, 7), point_distances(&graph, 1000, 8));
    // The diagonal of the largest square is √2 (2³² − 1), which rounds to 6,074,001,000.
    let longest = point_distances(&graph, u32::MAX, 7).into_iter().max().unwrap();
    assert!((0..=6_074_001_000).contains(&longest));
}

#[test]
fn seeds_change_the_output() {
    assert_ne!(gnm(30, 40, 1).unwrap(), gnm(30, 40, 2).unwrap());
    assert_ne!(directed_gnm(30, 40, 1).unwrap(), directed_gnm(30, 40, 2).unwrap());
    assert_ne!(random_bipartite(15, 15, 40, 1), random_bipartite(15, 15, 40, 2));
    assert_ne!(random_dag(30, 40, 1).unwrap(), random_dag(30, 40, 2).unwrap());
    assert_ne!(random_tree(30, 1).unwrap(), random_tree(30, 2).unwrap());
}

#[test]
fn asking_for_every_pair_gives_every_pair() {
    let every_pair = |graph: &Graph| pairs_of(graph).into_iter().collect::<BTreeSet<_>>();
    assert_eq!(
        every_pair(&gnm(20, 190, 3).unwrap()),
        every_pair(&complete(20).unwrap())
    );

    assert_eq!(directed_gnm(20, 380, 3).unwrap().edge_count(), 380);
    assert_eq!(random_bipartite(9, 11, 99, 3).unwrap().graph.edge_count(), 99);
    assert_eq!(random_dag(20, 190, 3).unwrap().edge_count(), 190);
}

#[test]
fn asking_for_too_many_edges_is_an_error() {
    let too_many = |requested, limit| GeneratorError::TooManyEdges { requested, limit };

    assert_eq!(gnm(4, 7, 1).unwrap_err(), too_many(7, 6));
    assert_eq!(gnm(0, 1, 1).unwrap_err(), too_many(1, 0));
    assert_eq!(gnm(1, 1, 1).unwrap_err(), too_many(1, 0));
    assert_eq!(directed_gnm(4, 13, 1).unwrap_err(), too_many(13, 12));
    assert_eq!(directed_gnm(1, 1, 1).unwrap_err(), too_many(1, 0));
    assert_eq!(random_dag(4, 7, 1).unwrap_err(), too_many(7, 6));
    assert_eq!(random_bipartite(2, 3, 7, 1).unwrap_err(), too_many(7, 6));
    assert_eq!(random_bipartite(0, 3, 1, 1).unwrap_err(), too_many(1, 0));
}

#[test]
fn sizes_past_the_id_limits_are_errors_rather_than_overflows() {
    let too_many_edges = |requested| GeneratorError::TooManyEdges {
        requested,
        limit: EDGE_LIMIT,
    };
    let nodes = u32::MAX;
    let pair_count = u64::from(nodes) * u64::from(nodes - 1) / 2;

    assert_eq!(path(nodes).unwrap_err(), too_many_edges(u64::from(nodes - 1)));
    assert_eq!(star(nodes).unwrap_err(), too_many_edges(u64::from(nodes - 1)));
    assert_eq!(cycle(nodes).unwrap_err(), too_many_edges(u64::from(nodes)));
    assert_eq!(complete(nodes).unwrap_err(), too_many_edges(pair_count));
    assert_eq!(random_tree(nodes, 1).unwrap_err(), too_many_edges(u64::from(nodes - 1)));
    assert_eq!(
        gnm(nodes, u32::MAX, 1).unwrap_err(),
        too_many_edges(u64::from(u32::MAX))
    );
    assert_eq!(
        directed_gnm(nodes, u32::MAX, 1).unwrap_err(),
        too_many_edges(u64::from(u32::MAX))
    );
    assert_eq!(
        random_dag(nodes, u32::MAX, 1).unwrap_err(),
        too_many_edges(u64::from(u32::MAX))
    );

    assert_eq!(
        grid(u32::MAX, u32::MAX),
        Err(GeneratorError::TooManyNodes {
            requested: u64::from(u32::MAX) * u64::from(u32::MAX)
        })
    );
    assert_eq!(
        random_bipartite(u32::MAX, 1, 0, 1),
        Err(GeneratorError::TooManyNodes { requested: 1 << 32 })
    );
}

#[test]
fn gnm_reaches_every_graph_about_equally_often() {
    // Four nodes and two edges allow 15 graphs, so 3,000 seeds give each about
    // 200, with a standard deviation of about 14.
    let mut counts = BTreeMap::new();
    for seed in 0..3000 {
        *counts.entry(pairs_of(&gnm(4, 2, seed).unwrap())).or_insert(0) += 1;
    }

    assert_eq!(counts.len(), 15);
    assert!(counts.values().all(|&count| (130..=270).contains(&count)), "{counts:?}");
}

#[test]
fn weights_cover_a_small_range_about_evenly() {
    let mut weights = vec![0; 7000];
    fill_weights(&mut weights, -3..=3, 5).unwrap();

    let mut counts = BTreeMap::new();
    for weight in weights {
        *counts.entry(weight).or_insert(0) += 1;
    }

    assert_eq!(counts.keys().copied().collect::<Vec<_>>(), [-3, -2, -1, 0, 1, 2, 3]);
    assert!(
        counts.values().all(|&count| (850..=1150).contains(&count)),
        "{counts:?}"
    );
}

#[test]
fn weights_stay_unbiased_on_a_range_wider_than_half_of_i64() {
    // The range holds 3 * 2^62 values. A plain modulo would put half of all
    // draws in its first third rather than a third of them.
    let third = 1_i64 << 62;
    let (min, max) = (i64::MIN, i64::MIN + third + (third - 1) + third);
    let mut weights = vec![0; 6000];
    fill_weights(&mut weights, min..=max, 9).unwrap();

    let in_first_third = weights.iter().filter(|&&weight| weight < min + third).count();

    assert!((1800..=2200).contains(&in_first_third), "{in_first_third}");
    assert!(weights.iter().all(|weight| (min..=max).contains(weight)));
}

#[test]
fn weights_handle_single_values_and_the_ends_of_i64() {
    for value in [i64::MIN, -1, 0, 1, i64::MAX] {
        let mut weights = [7; 4];
        fill_weights(&mut weights, value..=value, 1).unwrap();
        assert_eq!(weights, [value; 4]);
    }

    let mut weights = [0; 64];
    fill_weights(&mut weights, i64::MIN..=i64::MIN + 1, 1).unwrap();
    assert_eq!(
        weights.iter().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([i64::MIN, i64::MIN + 1])
    );

    fill_weights(&mut weights, i64::MAX - 1..=i64::MAX, 1).unwrap();
    assert_eq!(
        weights.iter().copied().collect::<BTreeSet<_>>(),
        BTreeSet::from([i64::MAX - 1, i64::MAX])
    );

    fill_weights(&mut weights, i64::MIN..=i64::MAX, 1).unwrap();
    assert!(weights.iter().any(|&weight| weight < 0));
    assert!(weights.iter().any(|&weight| weight > 0));
}

#[test]
fn a_longer_slice_extends_a_shorter_one() {
    let (mut short, mut long) = ([0; 4], [0; 8]);
    fill_weights(&mut short, 0..=1000, 11).unwrap();
    fill_weights(&mut long, 0..=1000, 11).unwrap();

    assert_eq!(short, long[..4]);
}

#[test]
fn an_empty_weight_range_is_an_error() {
    let mut weights = [5; 2];
    #[allow(clippy::reversed_empty_ranges)]
    let result = fill_weights(&mut weights, 2..=1, 1);

    assert_eq!(result, Err(GeneratorError::EmptyRange { min: 2, max: 1 }));
    assert_eq!(weights, [5; 2]);
}

fn nodes_and_edges() -> impl Strategy<Value = (u32, u32)> {
    (0..24_u32).prop_flat_map(|nodes| (Just(nodes), 0..=nodes * nodes.saturating_sub(1) / 2))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn gnm_is_simple_with_exactly_the_edges_asked_for((nodes, edges) in nodes_and_edges(), seed: u64) {
        let graph = gnm(nodes, edges, seed).unwrap();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (nodes, edges));
        prop_assert!(is_simple(&graph));
        prop_assert_eq!(graph, gnm(nodes, edges, seed).unwrap());
    }

    #[test]
    fn directed_gnm_is_simple_with_exactly_the_edges_asked_for(
        (nodes, half_of_edges) in nodes_and_edges(),
        seed: u64,
    ) {
        let edges = 2 * half_of_edges;
        let graph = directed_gnm(nodes, edges, seed).unwrap();
        let distinct: BTreeSet<_> = pairs_of_digraph(&graph).into_iter().collect();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (nodes, edges));
        prop_assert_eq!(distinct.len(), edges as usize);
        prop_assert!(distinct.iter().all(|(source, target)| source != target));
        prop_assert_eq!(graph, directed_gnm(nodes, edges, seed).unwrap());
    }

    #[test]
    fn random_dag_edges_all_run_forward((nodes, edges) in nodes_and_edges(), seed: u64) {
        let graph = random_dag(nodes, edges, seed).unwrap();
        let distinct: BTreeSet<_> = pairs_of_digraph(&graph).into_iter().collect();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (nodes, edges));
        prop_assert_eq!(distinct.len(), edges as usize);
        prop_assert!(distinct.iter().all(|(source, target)| source < target));
        prop_assert_eq!(graph, random_dag(nodes, edges, seed).unwrap());
    }

    #[test]
    fn random_bipartite_sides_are_valid_for_its_graph(
        (left, right, edges) in (0..12_u32, 0..12_u32)
            .prop_flat_map(|(left, right)| (Just(left), Just(right), 0..=left * right)),
        seed: u64,
    ) {
        let RandomBipartite { graph, sides } = random_bipartite(left, right, edges, seed).unwrap();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (left + right, edges));
        prop_assert!(is_simple(&graph));
        prop_assert!(two_colour(&graph).is_ok());
        for node in 0..left + right {
            prop_assert_eq!(sides.is_right(NodeId::new(node)), node >= left);
        }
        for &[first, second] in graph.edges() {
            prop_assert!(!sides.is_right(first) && sides.is_right(second));
        }
    }

    #[test]
    fn random_tree_is_a_tree(nodes in 1..200_u32, seed: u64) {
        let graph = random_tree(nodes, seed).unwrap();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (nodes, nodes - 1));
        prop_assert!(is_connected(&graph));
        prop_assert_eq!(graph, random_tree(nodes, seed).unwrap());
    }

    #[test]
    fn a_rooted_gnm_reaches_every_node_from_the_first(nodes in 1..40_u32, extra in 0..40_u32, seed: u64) {
        let extra = extra.min(nodes * (nodes - 1));
        let graph = rooted_gnm(nodes, extra, seed).unwrap();

        prop_assert_eq!(graph.edge_count(), nodes - 1 + extra);
        let levels = directed_bfs(&graph, NodeId::new(0)).levels;
        prop_assert!(levels.iter().all(Option::is_some));
        prop_assert!(graph.edges().iter().all(|[tail, head]| tail != head));
        prop_assert_eq!(&graph, &rooted_gnm(nodes, extra, seed).unwrap());
    }

    #[test]
    fn grid_has_the_edges_of_its_shape(rows in 1..12_u32, columns in 1..12_u32) {
        let graph = grid(rows, columns).unwrap();

        prop_assert_eq!(graph.node_count(), rows * columns);
        prop_assert_eq!(graph.edge_count(), rows * (columns - 1) + columns * (rows - 1));
        prop_assert!(is_simple(&graph));
        prop_assert!(is_connected(&graph));
        prop_assert!(two_colour(&graph).is_ok());
    }

    #[test]
    fn weights_stay_in_any_range(first: i64, second: i64, seed: u64) {
        let (min, max) = (first.min(second), first.max(second));
        let mut weights = [0; 16];
        fill_weights(&mut weights, min..=max, seed).unwrap();

        prop_assert!(weights.iter().all(|weight| (min..=max).contains(weight)));
    }
}

#[test]
fn a_rooted_gnm_starts_with_its_tree_and_keeps_parallel_edges() {
    let tree = pairs_of(&random_tree(3, 7).unwrap());
    let extra = pairs_of_digraph(&directed_gnm(3, 6, 8).unwrap());

    let graph = rooted_gnm(3, 6, 7).unwrap();

    assert_eq!(pairs_of_digraph(&graph), [tree, extra].concat());
}

#[test]
fn a_rooted_gnm_handles_no_nodes_and_refuses_too_many_extra_edges() {
    assert_eq!(rooted_gnm(0, 0, 1).unwrap().node_count(), 0);
    assert_eq!(rooted_gnm(1, 0, 1).unwrap().edge_count(), 0);
    assert!(matches!(rooted_gnm(0, 1, 1), Err(GeneratorError::TooManyEdges { .. })));
    assert!(matches!(rooted_gnm(3, 7, 1), Err(GeneratorError::TooManyEdges { .. })));
}

#[test]
fn a_grid_digraph_runs_each_grid_edge_forward_then_back() {
    let digraph = grid_digraph(2, 3).unwrap();

    assert_eq!(digraph.node_count(), 6);
    assert_eq!(
        pairs_of_digraph(&digraph),
        [
            (0, 1),
            (1, 0),
            (0, 3),
            (3, 0),
            (1, 2),
            (2, 1),
            (1, 4),
            (4, 1),
            (2, 5),
            (5, 2),
            (3, 4),
            (4, 3),
            (4, 5),
            (5, 4),
        ]
    );
}

#[test]
fn a_grid_digraph_with_no_cells_is_empty_and_counts_both_directions() {
    let empty = Digraph::from_edges(0, &[], &[]).unwrap();
    for (rows, columns) in [(0, 0), (0, u32::MAX), (u32::MAX, 0)] {
        assert_eq!(grid_digraph(rows, columns).unwrap(), empty);
    }
    assert_eq!(grid_digraph(1, 1).unwrap().edge_count(), 0);
    assert_eq!(
        grid_digraph(u32::MAX, u32::MAX),
        Err(GeneratorError::TooManyNodes {
            requested: u64::from(u32::MAX) * u64::from(u32::MAX)
        })
    );
    // One row of 2^30 + 1 nodes has 2^30 grid edges, within the limit, but twice as many arcs.
    assert_eq!(
        grid_digraph(1, (1 << 30) + 1),
        Err(GeneratorError::TooManyEdges {
            requested: 1 << 31,
            limit: EDGE_LIMIT
        })
    );
}

#[test]
fn a_grid_network_runs_right_and_both_ways_between_rows() {
    let network = grid_network(2, 2).unwrap();

    assert_eq!(network.node_count(), 6);
    assert_eq!(
        pairs_of_digraph(&network),
        [
            (0, 1),
            (0, 2),
            (2, 0),
            (1, 3),
            (3, 1),
            (2, 3),
            (4, 0),
            (4, 2),
            (1, 5),
            (3, 5),
        ]
    );
}

#[test]
fn a_grid_network_ends_with_the_edges_of_its_terminals() {
    let network = grid_network(3, 5).unwrap();
    let (source, sink) = (15, 16);

    let edges = pairs_of_digraph(&network);
    let (inner, terminal) = edges.split_at(edges.len() - 6);

    assert_eq!(network.node_count(), 17);
    assert_eq!(terminal[..3], [(source, 0), (source, 5), (source, 10)]);
    assert_eq!(terminal[3..], [(4, sink), (9, sink), (14, sink)]);
    assert!(inner.iter().all(|&(first, second)| first < source && second < source));
    assert!(
        inner
            .iter()
            .all(|&(first, second)| second != first.wrapping_sub(1) || first % 5 == 0)
    );
}

#[test]
fn a_grid_network_with_no_cells_has_only_its_terminals() {
    for (rows, columns) in [(0, 0), (0, 4), (4, 0)] {
        let network = grid_network(rows, columns).unwrap();

        assert_eq!(network.node_count(), 2);
        assert_eq!(network.edge_count(), 0);
    }
}

#[test]
fn a_grid_network_of_one_row_or_column_has_no_missing_edges() {
    assert_eq!(pairs_of_digraph(&grid_network(1, 2).unwrap()), [(0, 1), (2, 0), (1, 3)]);
    assert_eq!(
        pairs_of_digraph(&grid_network(2, 1).unwrap()),
        [(0, 1), (1, 0), (2, 0), (2, 1), (0, 3), (1, 3)]
    );
}

#[test]
fn a_grid_network_refuses_too_many_nodes_or_edges() {
    assert_eq!(
        grid_network(1 << 16, 1 << 16),
        Err(GeneratorError::TooManyNodes {
            requested: (1 << 32) + 2
        })
    );
    assert_eq!(
        grid_network(u32::MAX, u32::MAX),
        Err(GeneratorError::TooManyNodes {
            requested: u64::from(u32::MAX) * u64::from(u32::MAX) + 2
        })
    );
    assert_eq!(
        grid_network(1 << 15, 1 << 15),
        Err(GeneratorError::TooManyEdges {
            requested: 3_221_192_704,
            limit: EDGE_LIMIT
        })
    );
}

#[test]
fn a_ring_of_cliques_has_its_cliques_first_and_its_bridges_last() {
    let graph = ring_of_cliques(3, 3, 2, 5).unwrap();
    let edges = pairs_of(&graph);

    assert_eq!(graph.node_count(), 9);
    assert_eq!(edges.len(), 3 * 3 + 3 * 2);
    assert_eq!(edges[..3], [(0, 1), (0, 2), (1, 2)]);
    assert_eq!(edges[6..9], [(6, 7), (6, 8), (7, 8)]);
    for (position, &(first, second)) in edges[9..].iter().enumerate() {
        let clique = position as u32 / 2;
        assert_eq!(first / 3, clique);
        assert_eq!(second / 3, (clique + 1) % 3);
    }
    assert_eq!(components(&graph).count, 1);
    assert_eq!(graph, ring_of_cliques(3, 3, 2, 5).unwrap());
    assert_ne!(graph, ring_of_cliques(3, 3, 2, 6).unwrap());
}

#[test]
fn a_ring_of_cliques_stays_simple() {
    for cliques in 0..5 {
        let graph = ring_of_cliques(cliques, 2, 4, 1).unwrap();
        let mut edges: Vec<(u32, u32)> = pairs_of(&graph)
            .into_iter()
            .map(|(first, second)| (first.min(second), first.max(second)))
            .collect();
        let count = edges.len();
        edges.sort_unstable();
        edges.dedup();

        assert_eq!(edges.len(), count, "{cliques} cliques");
    }
}

#[test]
fn a_ring_of_cliques_refuses_what_cannot_exist() {
    assert_eq!(
        ring_of_cliques(3, 2, 5, 1),
        Err(GeneratorError::TooManyEdges { requested: 5, limit: 4 })
    );
    assert_eq!(
        ring_of_cliques(u32::MAX, 2, 0, 1),
        Err(GeneratorError::TooManyNodes {
            requested: 2 * u64::from(u32::MAX)
        })
    );
}

/// The neighbours of each node that has not been deleted.
type Adjacency = BTreeMap<u32, BTreeSet<u32>>;

fn adjacency(graph: &Graph) -> Adjacency {
    let mut adjacency: Adjacency = (0..graph.node_count()).map(|node| (node, BTreeSet::new())).collect();
    for (first, second) in pairs_of(graph) {
        adjacency.get_mut(&first).unwrap().insert(second);
        adjacency.get_mut(&second).unwrap().insert(first);
    }
    adjacency
}

fn is_simplicial(adjacency: &Adjacency, node: u32) -> bool {
    let neighbours = &adjacency[&node];
    neighbours.iter().all(|first| {
        neighbours
            .iter()
            .all(|second| first == second || adjacency[first].contains(second))
    })
}

/// Deletes nodes that `is_deletable` accepts, one at a time, until it accepts
/// none or `remaining` nodes are left.
fn delete_while(adjacency: &mut Adjacency, remaining: usize, is_deletable: impl Fn(&Adjacency, u32) -> bool) {
    while adjacency.len() > remaining {
        let Some(node) = adjacency.keys().copied().find(|&node| is_deletable(adjacency, node)) else {
            return;
        };
        for neighbour in adjacency.remove(&node).unwrap() {
            adjacency.get_mut(&neighbour).unwrap().remove(&node);
        }
    }
}

/// Applies series reductions to the nodes other than terminals 0 and 1, with
/// parallel edges merged as they arise, and returns the edges left.
fn reduce_series_parallel(graph: &Graph) -> BTreeSet<(u32, u32)> {
    let mut adjacency = adjacency(graph);
    let is_reducible = |adjacency: &Adjacency, node: u32| node > 1 && adjacency[&node].len() == 2;
    while let Some(node) = adjacency.keys().copied().find(|&node| is_reducible(&adjacency, node)) {
        let neighbours: Vec<u32> = adjacency.remove(&node).unwrap().into_iter().collect();
        let [first, second] = neighbours[..] else {
            unreachable!()
        };
        for (end, other) in [(first, second), (second, first)] {
            let ends = adjacency.get_mut(&end).unwrap();
            ends.remove(&node);
            ends.insert(other);
        }
    }
    adjacency
        .iter()
        .flat_map(|(&node, neighbours)| {
            neighbours
                .iter()
                .filter(move |&&other| node < other)
                .map(move |&other| (node, other))
        })
        .collect()
}

#[test]
fn treewidth_families_refuse_too_few_nodes() {
    let too_few = |requested, minimum| GeneratorError::TooFewNodes { requested, minimum };

    assert_eq!(k_tree(2, 2, 1).unwrap_err(), too_few(2, 3));
    assert_eq!(k_tree(0, 0, 1).unwrap_err(), too_few(0, 1));
    assert_eq!(k_tree(5, u32::MAX, 1).unwrap_err(), too_few(5, 1 << 32));
    assert_eq!(partial_k_tree(3, 3, 0, 1).unwrap_err(), too_few(3, 4));
    assert_eq!(series_parallel(1, 1).unwrap_err(), too_few(1, 2));
}

#[test]
fn treewidth_families_refuse_too_many_edges() {
    assert_eq!(
        partial_k_tree(5, 2, 8, 1).unwrap_err(),
        GeneratorError::TooManyEdges { requested: 8, limit: 7 }
    );
    let too_many = |requested| GeneratorError::TooManyEdges {
        requested,
        limit: EDGE_LIMIT,
    };
    assert_eq!(k_tree(u32::MAX, 1, 1).unwrap_err(), too_many(u64::from(u32::MAX) - 1));
    assert_eq!(
        random_chordal(u32::MAX, 1, 1).unwrap_err(),
        too_many(u64::from(u32::MAX) - 1)
    );
    assert_eq!(
        series_parallel(u32::MAX, 1).unwrap_err(),
        too_many(2 * u64::from(u32::MAX) - 3)
    );
}

#[test]
fn treewidth_families_have_small_cases() {
    assert_eq!(pairs_of(&k_tree(3, 2, 1).unwrap()), [(0, 1), (0, 2), (1, 2)]);
    assert_eq!(k_tree(4, 0, 1).unwrap().edge_count(), 0);
    assert_eq!(random_chordal(0, 3, 1).unwrap().node_count(), 0);
    assert_eq!(random_chordal(6, 0, 1).unwrap().edge_count(), 0);
    assert_eq!(pairs_of(&series_parallel(2, 1).unwrap()), [(0, 1)]);
}

#[test]
fn treewidth_families_follow_their_seed() {
    assert_eq!(k_tree(30, 3, 1).unwrap(), k_tree(30, 3, 1).unwrap());
    assert_ne!(k_tree(30, 3, 1).unwrap(), k_tree(30, 3, 2).unwrap());
    assert_eq!(
        partial_k_tree(30, 3, 40, 1).unwrap(),
        partial_k_tree(30, 3, 40, 1).unwrap()
    );
    assert_ne!(
        partial_k_tree(30, 3, 40, 1).unwrap(),
        partial_k_tree(30, 3, 40, 2).unwrap()
    );
    assert_eq!(random_chordal(30, 3, 1).unwrap(), random_chordal(30, 3, 1).unwrap());
    assert_ne!(random_chordal(30, 3, 1).unwrap(), random_chordal(30, 3, 2).unwrap());
    assert_eq!(series_parallel(30, 1).unwrap(), series_parallel(30, 1).unwrap());
    assert_ne!(series_parallel(30, 1).unwrap(), series_parallel(30, 2).unwrap());
}

#[test]
fn a_planar_triangulation_places_each_node_in_a_face() {
    assert_eq!(pairs_of(&planar_triangulation(3, 1).unwrap()), [(0, 1), (0, 2), (1, 2)]);
    // Node 3 takes one of the faces 0 1 2, node 4 the face 1 2 3 that this makes, and
    // node 5 the other face 0 1 2.
    assert_eq!(
        pairs_of(&planar_triangulation(6, 1).unwrap()),
        [
            (0, 1),
            (0, 2),
            (1, 2),
            (0, 3),
            (1, 3),
            (2, 3),
            (1, 4),
            (2, 4),
            (3, 4),
            (0, 5),
            (1, 5),
            (2, 5)
        ]
    );
}

#[test]
fn a_planar_triangulation_follows_its_seed() {
    assert_eq!(
        planar_triangulation(30, 1).unwrap(),
        planar_triangulation(30, 1).unwrap()
    );
    assert_ne!(
        planar_triangulation(30, 1).unwrap(),
        planar_triangulation(30, 2).unwrap()
    );
}

#[test]
fn a_planar_triangulation_refuses_sizes_it_cannot_have() {
    assert_eq!(
        planar_triangulation(2, 1).unwrap_err(),
        GeneratorError::TooFewNodes {
            requested: 2,
            minimum: 3
        }
    );
    assert_eq!(
        planar_triangulation(u32::MAX, 1).unwrap_err(),
        GeneratorError::TooManyEdges {
            requested: 3 * u64::from(u32::MAX) - 6,
            limit: EDGE_LIMIT
        }
    );
}

fn nodes_and_width() -> impl Strategy<Value = (u32, u32)> {
    (0..6_u32).prop_flat_map(|width| (width + 1..width + 30, Just(width)))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_k_tree_deletes_down_to_its_first_clique((nodes, width) in nodes_and_width(), seed: u64) {
        let graph = k_tree(nodes, width, seed).unwrap();
        let mut adjacency = adjacency(&graph);
        let clique_size = width as usize + 1;

        delete_while(&mut adjacency, clique_size, |adjacency, node| {
            adjacency[&node].len() == width as usize && is_simplicial(adjacency, node)
        });

        prop_assert!(is_simple(&graph));
        prop_assert_eq!(
            u64::from(graph.edge_count()),
            u64::from(width * (width + 1) / 2 + (nodes - width - 1) * width)
        );
        prop_assert_eq!(adjacency.len(), clique_size);
        prop_assert!(adjacency.values().all(|neighbours| neighbours.len() == width as usize));
    }

    #[test]
    fn a_partial_k_tree_is_part_of_its_k_tree(
        (nodes, width) in nodes_and_width(),
        kept_percent in 0..=100_u32,
        seed: u64,
    ) {
        let tree = k_tree(nodes, width, seed).unwrap();
        let edges = tree.edge_count() * kept_percent / 100;
        let partial = partial_k_tree(nodes, width, edges, seed).unwrap();
        let tree_edges: BTreeSet<_> = pairs_of(&tree).into_iter().collect();

        prop_assert_eq!((partial.node_count(), partial.edge_count()), (nodes, edges));
        prop_assert!(pairs_of(&partial).iter().all(|pair| tree_edges.contains(pair)));
    }

    #[test]
    fn a_random_chordal_graph_deletes_simplicial_nodes_to_nothing(
        nodes in 0..40_u32,
        width in 0..6_u32,
        seed: u64,
    ) {
        let graph = random_chordal(nodes, width, seed).unwrap();
        let mut adjacency = adjacency(&graph);

        delete_while(&mut adjacency, 0, is_simplicial);

        prop_assert!(is_simple(&graph));
        prop_assert!(adjacency.is_empty());
        prop_assert!(width == 0 || nodes == 0 || is_connected(&graph));
    }

    #[test]
    fn a_series_parallel_graph_reduces_to_one_edge(nodes in 2..60_u32, seed: u64) {
        let graph = series_parallel(nodes, seed).unwrap();

        prop_assert!(is_simple(&graph));
        prop_assert_eq!(reduce_series_parallel(&graph), BTreeSet::from([(0, 1)]));
    }

    /// Taking out the latest node must leave the triangulation without it, so each node
    /// has exactly three earlier neighbours, and they must be joined to each other.
    #[test]
    fn a_planar_triangulation_deletes_down_to_its_first_triangle(nodes in 3..60_u32, seed: u64) {
        let graph = planar_triangulation(nodes, seed).unwrap();
        let mut adjacency = adjacency(&graph);

        prop_assert!(is_simple(&graph));
        prop_assert_eq!(graph.edge_count(), 3 * nodes - 6);
        for node in (3..nodes).rev() {
            prop_assert_eq!(adjacency[&node].len(), 3);
            prop_assert!(is_simplicial(&adjacency, node));
            for neighbour in adjacency.remove(&node).unwrap() {
                adjacency.get_mut(&neighbour).unwrap().remove(&node);
            }
        }
    }
}

fn degrees_of(graph: &Graph) -> Vec<u32> {
    (0..graph.node_count())
        .map(|node| graph.neighbours(NodeId::new(node)).len() as u32)
        .collect()
}

#[test]
fn named_graphs_have_their_known_distances() {
    // How many nodes lie at each distance from every node. The second entry is the degree.
    let cases: [(&str, Graph, u32, &[usize]); 7] = [
        ("Petersen", petersen(), 15, &[1, 3, 6]),
        ("Heawood", heawood(), 21, &[1, 3, 6, 4]),
        ("tetrahedron", tetrahedron(), 6, &[1, 3]),
        ("cube", cube(), 12, &[1, 3, 3, 1]),
        ("octahedron", octahedron(), 12, &[1, 4, 1]),
        ("dodecahedron", dodecahedron(), 30, &[1, 3, 6, 6, 3, 1]),
        ("icosahedron", icosahedron(), 30, &[1, 5, 5, 1]),
    ];
    for (name, graph, edges, nodes_at_distance) in cases {
        assert_eq!(graph.edge_count(), edges, "{name}");
        assert!(is_simple(&graph), "{name}");
        assert_eq!(
            degrees_of(&graph),
            vec![nodes_at_distance[1] as u32; nodes_at_distance.iter().sum()],
            "{name}"
        );
        for source in (0..graph.node_count()).map(NodeId::new) {
            let mut counts = vec![0; nodes_at_distance.len()];
            for level in bfs(&graph, source).levels {
                counts[level.expect("every named graph is connected") as usize] += 1;
            }
            assert_eq!(counts, nodes_at_distance, "{name} from {source:?}");
        }
    }
}

#[test]
fn barabasi_albert_refuses_too_few_nodes_and_too_many_edges() {
    assert_eq!(
        barabasi_albert(3, 3, 1).unwrap_err(),
        GeneratorError::TooFewNodes {
            requested: 3,
            minimum: 4
        }
    );
    assert_eq!(
        barabasi_albert(u32::MAX, 1, 1).unwrap_err(),
        GeneratorError::TooManyEdges {
            requested: u64::from(u32::MAX) - 1,
            limit: EDGE_LIMIT
        }
    );
    assert_eq!(barabasi_albert(5, 0, 1).unwrap().edge_count(), 0);
}

#[test]
fn barabasi_albert_prefers_nodes_of_high_degree() {
    // The first three nodes make a path. Its middle has two of the four edge ends, so node
    // 3 joins it in half of all graphs, where a uniform choice would give a third.
    let joins_middle = |seed: &u64| {
        let graph = barabasi_albert(4, 1, *seed).unwrap();
        degrees_of(&graph).contains(&3)
    };
    let count = (0..4000).filter(joins_middle).count();

    assert!((1850..=2150).contains(&count), "{count}");
}

#[test]
fn random_regular_gives_every_degree_that_exists() {
    // Up to 16 nodes, this covers every degree, up to the complete graph.
    for nodes in 0..=16 {
        for degree in 0..nodes + 2 {
            let result = random_regular(nodes, degree, 5);
            if nodes > 0 && (degree >= nodes || nodes * degree % 2 == 1) {
                assert_eq!(result, Err(GeneratorError::NotGraphical), "{nodes} nodes of {degree}");
                continue;
            }
            let graph = result.unwrap();
            assert!(is_simple(&graph), "{nodes} nodes of {degree}");
            assert_eq!(degrees_of(&graph), vec![degree; nodes as usize]);
        }
    }
    assert_eq!(random_regular(9, 8, 1).unwrap(), complete(9).unwrap());
    assert_eq!(
        random_regular(u32::MAX - 1, 3, 1).unwrap_err(),
        GeneratorError::TooManyEdges {
            requested: u64::from(u32::MAX - 1) * 3 / 2,
            limit: EDGE_LIMIT
        }
    );
}

#[test]
fn random_regular_reaches_every_small_graph_about_equally_often() {
    // There are 70 graphs on six nodes of degree 2, and as many of degree 3, which are
    // made from them. So 7,000 seeds give each about 100, with a standard deviation of 10.
    for degree in [2, 3] {
        let mut counts = BTreeMap::new();
        for seed in 0..7000 {
            *counts
                .entry(pairs_of(&random_regular(6, degree, seed).unwrap()))
                .or_insert(0) += 1;
        }

        assert_eq!(counts.len(), 70);
        assert!(counts.values().all(|&count| (50..=150).contains(&count)), "{counts:?}");
    }
}

#[test]
fn growth_and_switches_follow_their_seed() {
    assert_ne!(barabasi_albert(30, 3, 1).unwrap(), barabasi_albert(30, 3, 2).unwrap());
    assert_ne!(random_regular(30, 4, 1).unwrap(), random_regular(30, 4, 2).unwrap());
    assert_ne!(random_regular(30, 25, 1).unwrap(), random_regular(30, 25, 2).unwrap());
}

/// The Erdős-Gallai test: an even sum, and for each k the k largest degrees need no more
/// ends than they have among themselves and at the other nodes.
fn is_graphical(degrees: &[u32]) -> bool {
    let mut sorted = degrees.to_vec();
    sorted.sort_unstable_by(|first, second| second.cmp(first));
    let has_room = |k: usize| {
        let needed: u32 = sorted[..k].iter().sum();
        let from_others: u32 = sorted[k..].iter().map(|&degree| degree.min(k as u32)).sum();
        needed <= (k * (k - 1)) as u32 + from_others
    };
    sorted.iter().sum::<u32>() % 2 == 0 && (1..=sorted.len()).all(has_room)
}

fn check_havel_hakimi(degrees: &[u32]) {
    let result = havel_hakimi(degrees);
    if is_graphical(degrees) {
        let graph = result.unwrap();
        assert!(is_simple(&graph), "{degrees:?}");
        assert_eq!(degrees_of(&graph), degrees);
        assert_eq!(graph, havel_hakimi(degrees).unwrap());
    } else {
        assert_eq!(result, Err(GeneratorError::NotGraphical), "{degrees:?}");
    }
}

#[test]
fn havel_hakimi_agrees_with_erdos_gallai_on_every_short_sequence() {
    // Every sequence of up to five degrees from 0 to 5, so some reach the node count.
    for length in 0..=5 {
        for code in 0..6_u32.pow(length) {
            let degrees: Vec<u32> = (0..length).map(|place| code / 6_u32.pow(place) % 6).collect();
            check_havel_hakimi(&degrees);
        }
    }
}

#[test]
fn havel_hakimi_joins_the_neediest_nodes_first() {
    assert_eq!(
        pairs_of(&havel_hakimi(&[1, 3, 2, 2, 0]).unwrap()),
        [(1, 2), (1, 3), (1, 0), (2, 3)]
    );
    assert_eq!(
        havel_hakimi(&[u32::MAX, u32::MAX]),
        Err(GeneratorError::TooManyEdges {
            requested: u64::from(u32::MAX),
            limit: EDGE_LIMIT
        })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn a_barabasi_albert_graph_joins_each_later_node_to_distinct_earlier_ones(
        attachments in 1..8_u32,
        later_nodes in 1..60_u32,
        seed: u64,
    ) {
        let nodes = attachments + later_nodes;
        let graph = barabasi_albert(nodes, attachments, seed).unwrap();

        prop_assert_eq!((graph.node_count(), graph.edge_count()), (nodes, later_nodes * attachments));
        prop_assert!(is_simple(&graph));
        prop_assert!(is_connected(&graph));
        for (index, (earlier, later)) in pairs_of(&graph).into_iter().enumerate() {
            prop_assert!(earlier < later);
            prop_assert_eq!(later, attachments + index as u32 / attachments);
        }
        prop_assert_eq!(&graph, &barabasi_albert(nodes, attachments, seed).unwrap());
    }

    #[test]
    fn a_random_regular_graph_is_simple_with_every_degree_equal(
        (nodes, degree) in (1..40_u32).prop_flat_map(|nodes| (Just(nodes), 0..nodes)),
        seed: u64,
    ) {
        prop_assume!(nodes * degree % 2 == 0);
        let graph = random_regular(nodes, degree, seed).unwrap();

        prop_assert!(is_simple(&graph));
        prop_assert_eq!(degrees_of(&graph), vec![degree; nodes as usize]);
        prop_assert_eq!(&graph, &random_regular(nodes, degree, seed).unwrap());
    }

    #[test]
    fn havel_hakimi_agrees_with_erdos_gallai(degrees in proptest::collection::vec(0..12_u32, 0..30)) {
        check_havel_hakimi(&degrees);
    }
}
