//! PageRank against the dense oracle on multigraphs and multi-digraphs under each dangling
//! policy, how links count, its errors and iteration limit, relabelling, and the checker
//! against perturbed scores.

use campion_graph::{Digraph, Graph, NodeId};
use campion_network::brute_force;
use campion_network::pagerank::{self, Dangling, Links, PageRank, PageRankError, PageRankViolation};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// How far the dense oracle may be from the exact scores, in the 1-norm, on these small
/// systems, whose matrix is diagonally dominant by columns.
const ORACLE_ERROR: f64 = 1e-12;

/// Endpoint pairs on up to `max_nodes` nodes, with self-loops, parallel edges and nodes
/// without out-arcs likely.
fn any_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let pairs = prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize);
        (Just(nodes), pairs)
    })
}

/// A personalisation vector of `nodes` weights that sum to one, some of them zero.
fn personalisation(nodes: u32) -> impl Strategy<Value = Vec<f64>> {
    prop::collection::vec(0..4_u8, nodes as usize)
        .prop_filter("some weight is positive", |weights| {
            weights.iter().any(|&weight| weight > 0)
        })
        .prop_map(|weights| {
            let total: f64 = weights.iter().map(|&weight| f64::from(weight)).sum();
            weights.iter().map(|&weight| f64::from(weight) / total).collect()
        })
}

fn any_dangling() -> impl Strategy<Value = Dangling> {
    prop_oneof![Just(Dangling::Personalisation), Just(Dangling::Uniform)]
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

fn distance(first: &[f64], second: &[f64]) -> f64 {
    first
        .iter()
        .zip(second)
        .map(|(first, second)| (first - second).abs())
        .sum()
}

/// Asserts that the solve agrees with the oracle within its error bound, and that the
/// checker accepts it.
fn assert_agrees_with_oracle(links: Links<'_>, options: &pagerank::Options<'_>) -> Result<(), TestCaseError> {
    let found = pagerank::solve(links, options)?;
    let oracle = brute_force::pagerank(links, options)?;
    prop_assert!(found.converged);
    prop_assert!(
        distance(&found.scores, &oracle) <= found.error_bound + ORACLE_ERROR,
        "{:?} is not within {} of {:?}",
        found.scores,
        found.error_bound,
        oracle
    );
    prop_assert_eq!(links.check_pagerank(options, &found), Ok(()));
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn pagerank_of_a_multigraph_is_the_oracles((nodes, pairs) in any_pairs(10), dangling in any_dangling()) {
        let options = pagerank::Options { dangling, ..pagerank::Options::default() };
        assert_agrees_with_oracle((&graph(nodes, &pairs)).into(), &options)?;
    }

    #[test]
    fn pagerank_of_a_multi_digraph_is_the_oracles((nodes, pairs) in any_pairs(10), dangling in any_dangling()) {
        let options = pagerank::Options { dangling, ..pagerank::Options::default() };
        assert_agrees_with_oracle((&digraph(nodes, &pairs)).into(), &options)?;
    }

    #[test]
    fn personalised_pagerank_is_the_oracles(
        (nodes, pairs, weights) in any_pairs(10).prop_flat_map(|(nodes, pairs)| {
            (Just(nodes), Just(pairs), personalisation(nodes))
        }),
        dangling in any_dangling(),
        alpha in 0.05..0.95_f64,
    ) {
        let options = pagerank::Options {
            alpha,
            personalisation: Some(&weights),
            dangling,
            ..pagerank::Options::default()
        };
        assert_agrees_with_oracle((&digraph(nodes, &pairs)).into(), &options)?;
        assert_agrees_with_oracle((&graph(nodes, &pairs)).into(), &options)?;
    }

    /// Exact scores permute with the nodes, and each solve is within its error bound of
    /// them, so the two solves are within the sum of their bounds. The bounds hold in exact
    /// arithmetic, so the check allows `ORACLE_ERROR` for the rounding of both solves.
    #[test]
    fn relabelling_nodes_permutes_the_scores_within_the_error_bounds(
        (nodes, pairs) in any_pairs(12),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let options = pagerank::Options::default();
        let solve = |pairs: &[(u32, u32)]| pagerank::solve((&digraph(nodes, pairs)).into(), &options).unwrap();
        let original = solve(&pairs);
        let moved = solve(&relabelled(&pairs, &new_ids));

        let permuted: Vec<f64> = new_ids.iter().map(|&new_id| moved.scores[new_id]).collect();
        prop_assert!(distance(&original.scores, &permuted) <= original.error_bound + moved.error_bound + ORACLE_ERROR);
    }
}

#[test]
fn a_graph_counts_as_the_digraph_with_both_directions() {
    // A path 0-1-2 with a doubled edge 1-2, a self-loop on node 0 and an isolated node 3.
    let undirected = graph(4, &[(0, 1), (1, 2), (2, 1), (0, 0)]);
    let directed = digraph(4, &[(0, 1), (1, 0), (1, 2), (2, 1), (2, 1), (1, 2), (0, 0)]);
    let options = pagerank::Options::default();

    let found = pagerank::solve((&undirected).into(), &options).unwrap();
    assert_eq!(found, pagerank::solve((&directed).into(), &options).unwrap());
}

#[test]
fn self_loops_and_parallel_edges_each_count_as_a_link() {
    // Node 0 links twice to node 1 and once to node 2, node 1 links to itself, and node 2
    // dangles. With α = 1/2 and uniform jumps and dangling, x0 = 1/6 + x2/6,
    // x1 = 1/6 + x0/3 + x1/2 + x2/6 and x2 = 1/6 + x0/6 + x2/6, so x0 = 6/29,
    // x1 = 16/29 and x2 = 7/29.
    let links = digraph(3, &[(0, 1), (0, 1), (0, 2), (1, 1)]);
    let options = pagerank::Options {
        alpha: 0.5,
        dangling: Dangling::Uniform,
        ..pagerank::Options::default()
    };

    let found = pagerank::solve((&links).into(), &options).unwrap();
    let exact = [6.0 / 29.0, 16.0 / 29.0, 7.0 / 29.0];
    assert!(distance(&found.scores, &exact) <= found.error_bound + ORACLE_ERROR);
}

#[test]
fn the_dangling_policy_decides_where_a_sink_sends_its_score() {
    // Node 0 links to node 1, which dangles, and all jumps go to node 0.
    let links = digraph(2, &[(0, 1)]);
    let weights = [1.0, 0.0];
    let options = |dangling| pagerank::Options {
        personalisation: Some(&weights),
        dangling,
        ..pagerank::Options::default()
    };

    // Following v, node 1 returns everything to node 0: x0 = 0.15 + 0.85 x1, x1 = 0.85 x0.
    let preferential = pagerank::solve((&links).into(), &options(Dangling::Personalisation)).unwrap();
    let x0 = 1.0 / 1.85;
    assert!(distance(&preferential.scores, &[x0, 0.85 * x0]) <= preferential.error_bound);
    // Uniformly, node 1 keeps half: x0 = 0.15 + 0.425 x1, x1 = 0.85 x0 + 0.425 x1.
    let uniform = pagerank::solve((&links).into(), &options(Dangling::Uniform)).unwrap();
    let x0 = 0.15 / (1.0 - 0.425 * 0.85 / 0.575);
    assert!(distance(&uniform.scores, &[x0, 0.85 * x0 / 0.575]) <= uniform.error_bound);
}

#[test]
fn an_empty_graph_has_no_scores_after_no_iterations() {
    let options = pagerank::Options::default();

    let found = pagerank::solve((&graph(0, &[])).into(), &options).unwrap();
    assert_eq!((found.scores.len(), found.iterations, found.converged), (0, 0, true));
    assert_eq!(found.residual, 0.0);
}

#[test]
fn alpha_must_be_strictly_between_zero_and_one() {
    let links = graph(2, &[(0, 1)]);
    for alpha in [0.0, 1.0, -0.5, 1.5, f64::NAN] {
        let options = pagerank::Options {
            alpha,
            ..pagerank::Options::default()
        };
        let error = pagerank::solve((&links).into(), &options).unwrap_err();
        assert!(matches!(error, PageRankError::Alpha { .. }), "{alpha}: {error}");
    }
}

#[test]
fn a_personalisation_vector_must_be_a_distribution_over_the_nodes() {
    let links = graph(3, &[(0, 1), (1, 2)]);
    let solve = |weights: &[f64]| {
        let options = pagerank::Options {
            personalisation: Some(weights),
            ..pagerank::Options::default()
        };
        pagerank::solve((&links).into(), &options).unwrap_err()
    };

    assert_eq!(
        solve(&[0.5, -0.1, 0.6]),
        PageRankError::PersonalisationWeight {
            node: NodeId::new(1),
            weight: -0.1
        }
    );
    assert_eq!(
        solve(&[0.25, 0.25, 0.25]),
        PageRankError::PersonalisationSum { sum: 0.75 }
    );
    assert_eq!(
        solve(&[0.5, 0.5]),
        PageRankError::PersonalisationLength { nodes: 3, length: 2 }
    );
    assert!(matches!(
        solve(&[f64::NAN, 0.5, 0.5]),
        PageRankError::PersonalisationWeight { .. }
    ));
}

#[test]
fn the_iteration_limit_returns_the_scores_with_their_residual_unconverged() {
    let links = digraph(4, &[(0, 1), (1, 2), (2, 0), (0, 2), (2, 3)]);
    let options = pagerank::Options {
        max_iterations: 3,
        ..pagerank::Options::default()
    };

    let found = pagerank::solve((&links).into(), &options).unwrap();
    assert_eq!((found.iterations, found.converged), (3, false));
    assert!(found.residual > 4.0 * options.tolerance);
    assert_eq!(Links::from(&links).check_pagerank(&options, &found), Ok(()));
    let oracle = brute_force::pagerank((&links).into(), &options).unwrap();
    assert!(distance(&found.scores, &oracle) <= found.error_bound + ORACLE_ERROR);
}

/// Returns the converged scores of a small digraph with a dangling node and a self-loop.
fn solved_example() -> (Digraph, PageRank) {
    let links = digraph(5, &[(0, 1), (1, 2), (2, 0), (2, 2), (0, 3), (3, 1), (1, 4)]);
    let found = pagerank::solve((&links).into(), &pagerank::Options::default()).unwrap();
    (links, found)
}

#[test]
fn the_checker_rejects_perturbed_scores() {
    let (links, mut found) = solved_example();
    let options = pagerank::Options::default();
    assert_eq!(Links::from(&links).check_pagerank(&options, &found), Ok(()));

    // Moving some score between two nodes keeps the sum but breaks the fixed point.
    found.scores[0] += 0.01;
    found.scores[4] -= 0.01;
    let violation = Links::from(&links).check_pagerank(&options, &found).unwrap_err();
    assert!(
        matches!(violation, PageRankViolation::ResidualAboveClaim { found, .. } if found > 0.01),
        "{violation}"
    );
}

#[test]
fn the_checker_rejects_a_short_bound_and_malformed_scores() {
    let (links, found) = solved_example();
    let options = pagerank::Options::default();
    let tampered = |tamper: fn(&mut PageRank)| {
        let mut result = found.clone();
        tamper(&mut result);
        Links::from(&links).check_pagerank(&options, &result).unwrap_err()
    };

    assert!(matches!(
        tampered(|result| result.error_bound = result.residual),
        PageRankViolation::BoundBelowResidual { .. }
    ));
    assert_eq!(
        tampered(|result| {
            result.scores.pop();
        }),
        PageRankViolation::Length { nodes: 5, length: 4 }
    );
    assert_eq!(
        tampered(|result| result.scores[2] = f64::INFINITY),
        PageRankViolation::NotFinite { node: NodeId::new(2) }
    );
}

#[test]
fn dangling_rows_are_normalised_even_close_to_unit_damping() {
    let graph = Digraph::from_edges(1, &[], &[]).unwrap();
    let options = pagerank::Options {
        personalisation: Some(&[1.0 + 2.0_f64.powi(-31)]),
        alpha: 1.0 - 2.0_f64.powi(-30),
        max_iterations: 0,
        ..pagerank::Options::default()
    };
    let result = pagerank::solve((&graph).into(), &options).unwrap();
    assert_eq!(result.error_bound, 0.0);
    Links::from(&graph).check_pagerank(&options, &result).unwrap();
}

#[test]
fn an_overflowing_norm_cannot_justify_a_zero_residual() {
    let graph = Digraph::from_edges(2, &[0, 1], &[0, 1]).unwrap();
    let options = pagerank::Options::default();
    let mut result = pagerank::solve((&graph).into(), &options).unwrap();
    result.scores.fill(f64::MAX);
    assert!(Links::from(&graph).check_pagerank(&options, &result).is_err());
}
