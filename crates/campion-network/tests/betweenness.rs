//! Node and edge betweenness against the exact rational oracle within the module's
//! rounding bound, on multigraphs and digraphs with and without weights, with path counts
//! beyond `u64`, `u128` and f64's exact integers, normalisation, the empty graph, refused
//! weights, relabelling, and the check against tampered results.

use campion_graph::generators::grid;
use campion_graph::{Digraph, EdgeId, Graph, NodeId};
use campion_network::betweenness::{self, Betweenness, BetweennessError, BetweennessViolation, Counting};
use campion_network::brute_force;
use campion_network::distance::{Instance, WeightError};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The largest weight the property tests draw, small so that shortest paths tie often.
const MAX_WEIGHT: i64 = 3;

const EXACT: betweenness::Options = betweenness::Options {
    counting: Counting::Exact,
    normalized: false,
    endpoints: false,
};

const FLOAT: betweenness::Options = betweenness::Options {
    counting: Counting::Float,
    ..EXACT
};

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

/// A chain of `diamonds` diamonds, each node 3i joined to 3i + 1 and 3i + 2, and both to
/// 3i + 3, so that 2^diamonds shortest paths run from end to end.
fn diamond_chain(diamonds: u32) -> Graph {
    let pairs: Pairs = (0..diamonds)
        .flat_map(|diamond| {
            let first = 3 * diamond;
            [
                (first, first + 1),
                (first, first + 2),
                (first + 1, first + 3),
                (first + 2, first + 3),
            ]
        })
        .collect();
    graph(3 * diamonds + 1, &pairs)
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

/// The relative error the values of a graph of `nodes` nodes may have with exact counts,
/// the module's bound (n + 3)² · 2⁻⁵³, with room for the rounding of the oracle's
/// [`Ratio::to_f64`](campion_graph::Ratio::to_f64).
fn tolerance(nodes: u32) -> f64 {
    f64::from((nodes + 3) * (nodes + 3)) * f64::EPSILON
}

/// Requires `found` and `expected`, two lists of values, to agree within `relative`.
fn assert_close(found: &[f64], expected: &[f64], relative: f64) -> Result<(), TestCaseError> {
    prop_assert_eq!(found.len(), expected.len());
    for (&found, &expected) in found.iter().zip(expected) {
        prop_assert!(is_within(found, expected, relative), "{found} is not {expected}");
    }
    Ok(())
}

/// Every combination of normalisation and endpoints, with exact counts.
fn scalings() -> [betweenness::Options; 4] {
    [(false, false), (true, false), (false, true), (true, true)].map(|(normalized, endpoints)| betweenness::Options {
        normalized,
        endpoints,
        ..EXACT
    })
}

/// Solves `instance` with exact and with floating counts, and requires both to agree
/// with the oracle's exact rationals within the rounding bound, and the check to pass
/// them and the solve under every scaling.
fn assert_agrees_with_oracle(instance: &Instance<'_>) -> Result<(), TestCaseError> {
    let exact = brute_force::betweenness(instance).expect("small graphs give small denominators");
    let expected_nodes: Vec<f64> = exact.nodes.iter().map(|value| value.to_f64()).collect();
    let expected_edges: Vec<f64> = exact.edges.iter().map(|value| value.to_f64()).collect();
    let relative = tolerance(instance.node_count());
    for options in [EXACT, FLOAT] {
        let found = betweenness::solve(instance, &options).unwrap();
        assert_close(found.as_slice(), &expected_nodes, relative)?;
        assert_close(found.edges(), &expected_edges, relative)?;
        prop_assert_eq!(instance.check_betweenness(&found, &options), Ok(()));
    }
    for options in scalings() {
        let found = betweenness::solve(instance, &options).unwrap();
        prop_assert_eq!(instance.check_betweenness(&found, &options), Ok(()));
    }
    Ok(())
}

/// Requires that `after`, the result on a relabelled graph, gives node `new_ids[v]` the
/// value of node v in `before`, and each edge its value, within twice the rounding bound,
/// since the relabelling changes the order of the sums.
fn assert_permuted(before: &Betweenness, after: &Betweenness, new_ids: &[usize]) -> Result<(), TestCaseError> {
    let relative = 2.0 * tolerance(new_ids.len() as u32);
    for (node, &new_id) in new_ids.iter().enumerate() {
        let (moved, original) = (after.as_slice()[new_id], before.as_slice()[node]);
        prop_assert!(is_within(moved, original, relative), "{moved} is not {original}");
    }
    assert_close(after.edges(), before.edges(), relative)
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_betweenness_of_any_multigraph_is_the_oracles((nodes, pairs) in any_pairs(7)) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::undirected(&graph))?;
    }

    #[test]
    fn the_weighted_betweenness_of_any_multigraph_is_the_oracles(
        (nodes, pairs, weights) in any_pairs(7).prop_flat_map(with_weights)
    ) {
        let graph = graph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_undirected(&graph, &weights).unwrap())?;
    }

    #[test]
    fn the_betweenness_of_any_digraph_is_the_oracles((nodes, pairs) in any_pairs(7)) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::directed(&graph))?;
    }

    #[test]
    fn the_weighted_betweenness_of_any_digraph_is_the_oracles(
        (nodes, pairs, weights) in any_pairs(7).prop_flat_map(with_weights)
    ) {
        let graph = digraph(nodes, &pairs);
        assert_agrees_with_oracle(&Instance::weighted_directed(&graph, &weights).unwrap())?;
    }

    /// The check refuses a solved result with one node's or one edge's value changed, on
    /// a graph and a digraph, with and without weights.
    #[test]
    fn the_check_refuses_a_tampered_value(
        (nodes, pairs, weights) in any_pairs(8).prop_flat_map(with_weights),
        tampered in any::<prop::sample::Index>(),
        options in prop::sample::select(scalings().to_vec()),
    ) {
        let (undirected, directed) = (graph(nodes, &pairs), digraph(nodes, &pairs));
        let instances = [
            Instance::undirected(&undirected),
            Instance::weighted_undirected(&undirected, &weights).unwrap(),
            Instance::directed(&directed),
            Instance::weighted_directed(&directed, &weights).unwrap(),
        ];
        let change = |value: f64| value * 1.001 + 0.001;
        for instance in instances {
            let found = betweenness::solve(&instance, &options).unwrap();
            let (by_node, by_edge) = (found.as_slice().to_vec(), found.edges().to_vec());

            let node = tampered.index(by_node.len());
            let mut changed = by_node.clone();
            changed[node] = change(changed[node]);
            let error = instance.check_betweenness(&Betweenness::new(changed, by_edge.clone()), &options);
            let is_node_mismatch = matches!(
                error,
                Err(BetweennessViolation::NodeMismatch { node: found, .. }) if found.index() == node
            );
            prop_assert!(is_node_mismatch, "{error:?}");

            if by_edge.is_empty() {
                continue;
            }
            let edge = tampered.index(by_edge.len());
            let mut changed = by_edge;
            changed[edge] = change(changed[edge]);
            let error = instance.check_betweenness(&Betweenness::new(by_node, changed), &options);
            let is_edge_mismatch = matches!(
                error,
                Err(BetweennessViolation::EdgeMismatch { edge: found, .. }) if found.index() == edge
            );
            prop_assert!(is_edge_mismatch, "{error:?}");
        }
    }

    #[test]
    fn relabelling_nodes_permutes_the_betweenness(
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
            let (before, after) = (betweenness::solve(&original, &EXACT), betweenness::solve(&moved, &EXACT));
            assert_permuted(&before.unwrap(), &after.unwrap(), &new_ids)?;
        }
    }
}

#[test]
fn exact_counts_reach_beyond_u64_on_a_grid() {
    // Corner to corner on a 35 × 35 grid, C(68, 34) ≈ 2.8 · 10¹⁹ shortest paths, beyond u64.
    let grid = grid(35, 35).unwrap();
    let instance = Instance::undirected(&grid);

    let exact = betweenness::solve(&instance, &EXACT).unwrap();
    let float = betweenness::solve(&instance, &FLOAT).unwrap();
    // Floating counts add their own rounding, at most twice the bound again.
    let relative = 3.0 * tolerance(instance.node_count());
    for (&exact, &float) in exact.as_slice().iter().zip(float.as_slice()) {
        assert!(is_within(float, exact, relative), "{float} is not {exact}");
    }
    assert!(exact.maximum() > 0.0);
}

#[test]
fn exact_counts_beyond_u128_are_an_overflow() {
    let chain = diamond_chain(130);

    let instance = Instance::undirected(&chain);
    let error = betweenness::solve(&instance, &EXACT).unwrap_err();
    assert_eq!(error, BetweennessError::CountOverflow);

    // The check counts exactly too, so it cannot recompute these values, whatever they are.
    let zeros = Betweenness::new(
        vec![0.0; chain.node_count() as usize],
        vec![0.0; chain.edge_count() as usize],
    );
    assert_eq!(
        instance.check_betweenness(&zeros, &EXACT),
        Err(BetweennessViolation::CountOverflow)
    );
}

#[test]
fn the_check_passes_exact_counts_beyond_u64() {
    // 2⁸⁰ paths from end to end, beyond u64 and f64's exact integers.
    let chain = diamond_chain(80);
    let instance = Instance::undirected(&chain);
    let found = betweenness::solve(&instance, &EXACT).unwrap();
    assert_eq!(instance.check_betweenness(&found, &EXACT), Ok(()));
}

#[test]
fn the_check_refuses_a_result_of_the_wrong_length() {
    let path = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::undirected(&path);
    let check = |by_node: &[f64], by_edge: &[f64]| {
        instance.check_betweenness(&Betweenness::new(by_node.to_vec(), by_edge.to_vec()), &EXACT)
    };

    assert_eq!(check(&[0.0, 1.0, 0.0], &[2.0, 2.0]), Ok(()));
    assert_eq!(
        check(&[0.0, 1.0], &[2.0, 2.0]),
        Err(BetweennessViolation::Length { nodes: 3, length: 2 })
    );
    assert_eq!(
        check(&[0.0, 1.0, 0.0], &[2.0]),
        Err(BetweennessViolation::EdgeLength { edges: 2, length: 1 })
    );
}

#[test]
fn floating_counts_go_beyond_exact_integers_until_they_are_infinite() {
    // 2⁶⁰ paths from end to end, beyond f64's exact integers but within u128.
    let chain = diamond_chain(60);
    let instance = Instance::undirected(&chain);
    let exact = betweenness::solve(&instance, &EXACT).unwrap();
    let float = betweenness::solve(&instance, &FLOAT).unwrap();
    let relative = 3.0 * tolerance(instance.node_count());
    let values = |found: &Betweenness| [found.as_slice(), found.edges()].concat();
    for (exact, float) in values(&exact).into_iter().zip(values(&float)) {
        assert!(is_within(float, exact, relative), "{float} is not {exact}");
    }
    // The middle joint lies on every path between the 90 nodes on each side of it.
    assert!(exact.of(NodeId::new(3 * 30)) >= 90.0 * 90.0);

    // 2¹⁰³⁰ paths exceed f64's range.
    let chain = diamond_chain(1030);
    let error = betweenness::solve(&Instance::undirected(&chain), &FLOAT).unwrap_err();
    assert_eq!(error, BetweennessError::NonFinite);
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
        for options in [EXACT, FLOAT] {
            let found = betweenness::solve(&instance, &options).unwrap();
            assert!(found.as_slice().is_empty());
            assert!(found.edges().is_empty());
            assert_eq!(found.maximum(), 0.0);
        }
    }
}

#[test]
fn normalisation_follows_networkx() {
    // NetworkX gives a path 0-1-2 the node values 0, 1, 0 normalised, 0, 1, 0 too
    // unnormalised, and 2/3, 1, 2/3 normalised with endpoints, and each edge 2/3
    // normalised.
    let path = graph(3, &[(0, 1), (1, 2)]);
    let instance = Instance::undirected(&path);
    let solve = |normalized, endpoints| {
        let options = betweenness::Options {
            normalized,
            endpoints,
            ..EXACT
        };
        betweenness::solve(&instance, &options).unwrap()
    };

    assert_eq!(solve(false, false).as_slice(), [0.0, 1.0, 0.0]);
    assert_eq!(solve(true, false).as_slice(), [0.0, 1.0, 0.0]);
    assert_eq!(solve(false, true).as_slice(), [2.0, 3.0, 2.0]);
    assert_eq!(solve(true, true).as_slice(), [2.0 / 3.0, 1.0, 2.0 / 3.0]);
    assert_eq!(solve(false, false).edges(), [2.0, 2.0]);
    assert_eq!(solve(true, true).edges(), [2.0 / 3.0, 2.0 / 3.0]);

    // A directed path 0 → 1 → 2 counts its one pair once, so normalised it is 1/2.
    let directed = digraph(3, &[(0, 1), (1, 2)]);
    let options = betweenness::Options {
        normalized: true,
        ..EXACT
    };
    let found = betweenness::solve(&Instance::directed(&directed), &options).unwrap();
    assert_eq!(found.as_slice(), [0.0, 0.5, 0.0]);
    assert_eq!(found.edges(), [2.0 / 6.0, 2.0 / 6.0]);
}

#[test]
fn the_lightest_parallel_edges_carry_their_pairs_value() {
    // Nodes 0 and 1 joined three times, at weights 2, 5 and 2, then 1-2 and a self-loop.
    let graph = graph(3, &[(0, 1), (1, 0), (0, 1), (1, 2), (2, 2)]);
    let instance = Instance::weighted_undirected(&graph, &[2, 5, 2, 1, 1]).unwrap();

    let found = betweenness::solve(&instance, &EXACT).unwrap();
    assert_eq!(found.as_slice(), [0.0, 1.0, 0.0]);
    assert_eq!(found.edges(), [2.0, 0.0, 2.0, 2.0, 0.0]);
    assert_eq!(found.of_edge(EdgeId::new(1)), 0.0);

    // Without weights every parallel edge is as light as the others.
    let found = betweenness::solve(&Instance::undirected(&graph), &EXACT).unwrap();
    assert_eq!(found.edges(), [2.0, 2.0, 2.0, 2.0, 0.0]);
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
