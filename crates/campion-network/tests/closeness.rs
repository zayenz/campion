//! Closeness against the Floyd-Warshall oracle exactly, and harmonic closeness against an
//! exact rational oracle within its rounding bound, on multigraphs and digraphs with and
//! without weights, connected or not, with the distance total, the empty graph, refused
//! weights, relabelling, and the check against tampered results.

use campion_graph::{Digraph, EdgeId, Graph, NodeId, Ratio};
use campion_network::brute_force::DistanceMatrix;
use campion_network::closeness::{self, Closeness, ClosenessViolation};
use campion_network::distance::{Instance, WeightError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The largest weight the property tests draw.
const MAX_WEIGHT: i64 = 9;

type Pairs = Vec<(u32, u32)>;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops and parallel edges likely,
/// connected or not.
fn any_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize);
        (Just(nodes), pairs)
    })
}

/// Adds a weight from 1 to [`MAX_WEIGHT`] to each pair.
fn with_weights((nodes, pairs): (u32, Pairs)) -> impl Strategy<Value = (u32, Pairs, Vec<i64>)> {
    let weights = prop::collection::vec(1..=MAX_WEIGHT, pairs.len());
    (Just(nodes), Just(pairs), weights)
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
}

fn digraph(nodes: u32, pairs: &[(u32, u32)]) -> Digraph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Digraph::from_edges(nodes, &sources, &targets).unwrap()
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Pairs {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

/// Returns whether `found` is within `relative` times `expected` of it.
fn is_within(found: f64, expected: f64, relative: f64) -> bool {
    (found - expected).abs() <= relative * expected
}

/// The relative error the harmonic closeness of a graph of `nodes` nodes may have, the
/// module's bound n · 2⁻⁵², and the rounding of the oracle's [`Ratio::to_f64`].
fn harmonic_tolerance(nodes: u32) -> f64 {
    f64::from(nodes + 2) * f64::EPSILON
}

/// Solves `instance`, and requires the oracle's closeness, its harmonic closeness within
/// the rounding bound, and the sum of the oracle's finite distances, and the check to pass.
fn assert_agrees_with_oracle(instance: &Instance<'_>) -> Result<(), TestCaseError> {
    let matrix = DistanceMatrix::of(instance);
    let found = closeness::solve(instance);
    prop_assert_eq!(instance.check_closeness(&found), Ok(()));
    let exact = matrix.closeness();
    prop_assert_eq!(found.as_slice(), exact.as_slice());

    let tolerance = harmonic_tolerance(instance.node_count());
    let exact_harmonic = matrix
        .harmonic_closeness()
        .expect("small weights give small denominators");
    for (&found, exact) in found.harmonic().iter().zip(exact_harmonic) {
        prop_assert!(is_within(found, exact.to_f64(), tolerance), "{found} is not {exact}");
    }

    let (nodes, matrix) = (|| (0..instance.node_count()).map(NodeId::new), &matrix);
    let total: u128 = nodes()
        .flat_map(|from| nodes().filter_map(move |to| matrix.distance(from, to)))
        .map(u128::from)
        .sum();
    prop_assert_eq!(found.distance_total(), total);
    Ok(())
}

/// Requires that `after`, the result on a relabelled graph, gives node `new_ids[v]` the
/// closeness of node v in `before`, and its harmonic closeness within twice the rounding
/// bound, since the relabelling changes the order of the sums.
fn assert_permuted(before: &Closeness, after: &Closeness, new_ids: &[usize]) -> Result<(), TestCaseError> {
    let tolerance = 2.0 * harmonic_tolerance(new_ids.len() as u32);
    for (node, &new_id) in new_ids.iter().enumerate() {
        let (node, new_node) = (NodeId::new(node as u32), NodeId::new(new_id as u32));
        prop_assert_eq!(after.of(new_node), before.of(node));
        let (moved, original) = (after.harmonic()[new_id], before.harmonic()[node.index()]);
        prop_assert!(is_within(moved, original, tolerance), "{moved} is not {original}");
    }
    prop_assert_eq!(after.distance_total(), before.distance_total());
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_closeness_of_any_multigraph_is_the_oracles((nodes, pairs) in any_pairs(10)) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::undirected(&graph))?;
    }

    #[test]
    fn the_weighted_closeness_of_any_multigraph_is_the_oracles(
        (nodes, pairs, weights) in any_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_undirected(&graph, &weights).unwrap())?;
    }

    #[test]
    fn the_closeness_of_any_digraph_is_the_oracles((nodes, pairs) in any_pairs(10)) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::directed(&graph))?;
    }

    #[test]
    fn the_weighted_closeness_of_any_digraph_is_the_oracles(
        (nodes, pairs, weights) in any_pairs(10).prop_flat_map(with_weights)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_directed(&graph, &weights).unwrap())?;
    }

    /// The check refuses a solved result with one value changed, on a graph and a
    /// digraph, with and without weights.
    #[test]
    fn the_check_refuses_a_tampered_value(
        (nodes, pairs, weights) in any_pairs(10).prop_flat_map(with_weights),
        tampered in any::<prop::sample::Index>(),
    ) {
        let (undirected, directed) = (graph(nodes, &pairs), digraph(nodes, &pairs));
        let instances = [
            Instance::undirected(&undirected),
            Instance::weighted_undirected(&undirected, &weights).unwrap(),
            Instance::directed(&directed),
            Instance::weighted_directed(&directed, &weights).unwrap(),
        ];
        let node = NodeId::new(tampered.index(nodes as usize) as u32);
        for instance in instances {
            let found = closeness::solve(&instance);
            let (by_node, harmonic, total) = (found.as_slice().to_vec(), found.harmonic().to_vec(), found.distance_total());

            let mut changed = by_node.clone();
            let exact = changed[node.index()];
            let claimed = Ratio::new(exact.numerator() + 1, exact.denominator()).unwrap();
            changed[node.index()] = claimed;
            prop_assert_eq!(
                instance.check_closeness(&Closeness::new(changed, harmonic.clone(), total)),
                Err(ClosenessViolation::ClosenessMismatch { node, claimed, found: exact })
            );

            let mut changed = harmonic.clone();
            let exact = changed[node.index()];
            let claimed = exact * 1.001 + 0.001;
            changed[node.index()] = claimed;
            prop_assert_eq!(
                instance.check_closeness(&Closeness::new(by_node.clone(), changed, total)),
                Err(ClosenessViolation::HarmonicMismatch { node, claimed, found: exact })
            );

            prop_assert_eq!(
                instance.check_closeness(&Closeness::new(by_node, harmonic, total + 1)),
                Err(ClosenessViolation::DistanceTotalMismatch { claimed: total + 1, found: total })
            );
        }
    }

    #[test]
    fn relabelling_nodes_permutes_the_closeness(
        (nodes, pairs, weights) in any_pairs(12).prop_flat_map(with_weights),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let moved_pairs = relabelled(&pairs, &new_ids);
        let (original, moved) = (graph(nodes, &pairs), graph(nodes, &moved_pairs));
        let (original_digraph, moved_digraph) = (digraph(nodes, &pairs), digraph(nodes, &moved_pairs));
        let instances = [
            (Instance::undirected(&original), Instance::undirected(&moved)),
            (
                Instance::weighted_undirected(&original, &weights).unwrap(),
                Instance::weighted_undirected(&moved, &weights).unwrap(),
            ),
            (Instance::directed(&original_digraph), Instance::directed(&moved_digraph)),
            (
                Instance::weighted_directed(&original_digraph, &weights).unwrap(),
                Instance::weighted_directed(&moved_digraph, &weights).unwrap(),
            ),
        ];
        for (original, moved) in instances {
            assert_permuted(&closeness::solve(&original), &closeness::solve(&moved), &new_ids)?;
        }
    }
}

#[test]
fn a_graph_without_nodes_has_empty_results() {
    let (graph, directed) = (graph(0, &[]), digraph(0, &[]));
    let instances = [
        Instance::undirected(&graph),
        Instance::directed(&directed),
        Instance::weighted_undirected(&graph, &[]).unwrap(),
        Instance::weighted_directed(&directed, &[]).unwrap(),
    ];

    for instance in instances {
        let found = closeness::solve(&instance);
        assert!(found.as_slice().is_empty());
        assert!(found.harmonic().is_empty());
        assert_eq!(found.distance_total(), 0);
    }
}

#[test]
fn a_node_on_its_own_has_closeness_zero() {
    // One node with a self-loop, which never shortens a path.
    let graph = graph(1, &[(0, 0)]);

    let found = closeness::solve(&Instance::weighted_undirected(&graph, &[3]).unwrap());
    assert_eq!(found.as_slice(), [Ratio::from_integer(0)]);
    assert_eq!(found.harmonic(), [0.0]);
    assert_eq!(found.distance_total(), 0);
}

#[test]
fn a_digraph_takes_incoming_distances() {
    // A directed path 0 → 1 → 2: no node reaches node 0, and node 2 is reached from both
    // others, at distances 1 and 2, so its closeness is (2/2) · (2/3).
    let path = digraph(3, &[(0, 1), (1, 2)]);

    let found = closeness::solve(&Instance::directed(&path));
    let expected = [(0, 1), (1, 2), (2, 3)].map(|(numerator, denominator)| Ratio::new(numerator, denominator).unwrap());
    assert_eq!(found.as_slice(), expected);
    assert_eq!(found.harmonic(), [0.0, 1.0, 1.5]);
    assert_eq!(found.distance_total(), 4);
}

#[test]
fn the_lightest_parallel_edge_serves_and_an_undirected_pair_counts_twice() {
    // Nodes 0 and 1 joined twice, at weights 5 and 2, and node 1 with a light self-loop.
    let graph = graph(3, &[(0, 1), (1, 0), (1, 1), (1, 2)]);
    let instance = Instance::weighted_undirected(&graph, &[5, 2, 1, 4]).unwrap();

    let found = closeness::solve(&instance);
    // Node 0 is 2 from node 1 and 6 from node 2, out of two others that both reach it.
    assert_eq!(found.of(NodeId::new(0)), Ratio::new(1, 4).unwrap());
    assert_eq!(found.harmonic()[0], 0.5 + 1.0 / 6.0);
    assert_eq!(found.distance_total(), 2 * (2 + 6 + 4));
}

#[test]
fn a_weight_that_is_not_positive_and_finite_is_refused() {
    let graph = graph(3, &[(0, 1), (1, 2)]);
    let directed = digraph(3, &[(0, 1), (1, 2)]);
    let edge = EdgeId::new(1);

    for (weights, error) in [
        ([1, 0], WeightError::NonPositive { edge }),
        ([1, -4], WeightError::NonPositive { edge }),
        ([1, i64::MAX], WeightError::Infinite { edge }),
    ] {
        assert_eq!(Instance::weighted_undirected(&graph, &weights).unwrap_err(), error);
        assert_eq!(Instance::weighted_directed(&directed, &weights).unwrap_err(), error);
    }
}

#[test]
fn the_check_refuses_a_result_of_the_wrong_length() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::undirected(&path);
    let found = closeness::solve(&instance);
    let (by_node, harmonic) = (found.as_slice().to_vec(), found.harmonic().to_vec());

    assert_eq!(
        instance.check_closeness(&Closeness::new(by_node[..2].to_vec(), harmonic.clone(), 8)),
        Err(ClosenessViolation::Length { nodes: 3, length: 2 })
    );
    assert_eq!(
        instance.check_closeness(&Closeness::new(by_node, Vec::new(), 8)),
        Err(ClosenessViolation::HarmonicLength { nodes: 3, length: 0 })
    );
}

#[test]
fn the_check_sums_distances_beyond_u64() {
    // A path through nodes 0 to 16, and node 16 as the hub of 15 leaves, every edge as
    // heavy as the range rule allows on 32 nodes, so a node's distance sum passes 2⁶⁴.
    let path = (0..16).map(|node| (node, node + 1));
    let leaves = (17..32).map(|leaf| (16, leaf));
    let tree = graph(32, &path.chain(leaves).collect::<Pairs>());
    let weights = vec![(1 << 56) - 1; tree.edge_count() as usize];
    let instance = Instance::weighted_undirected(&tree, &weights).unwrap();

    let found = closeness::solve(&instance);
    assert!(found.distance_total() > u128::from(u64::MAX));
    assert_eq!(instance.check_closeness(&found), Ok(()));
}
