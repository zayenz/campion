//! Katz centrality against the dense linear solve on graphs and digraphs with self-loops
//! and parallel edges, its errors and convergence condition, the checker, and relabelling.

use campion_graph::{Digraph, Graph};
use campion_network::brute_force;
use campion_network::katz::{self, Katz, KatzError, KatzViolation};
use campion_network::pagerank::Links;
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// How far, relative to the largest score's magnitude or one, the solve may be from the
/// dense solve in its largest entry. The solve stops at a residual of 1e-12 times that
/// magnitude, and α times the largest in-degree stays at most 0.9 here, so its error is
/// at most 1e-11 times it.
const VECTOR_TOLERANCE: f64 = 1e-9;

/// How far the reported residual may be from a recomputation, relative to the largest
/// score's magnitude or one, for the rounding of either computation.
const ROUNDING: f64 = 1e-12;

/// A graph or digraph on up to `max_nodes` nodes, as its node count, edges and whether it
/// is directed, with self-loops and parallel edges likely.
fn any_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs, bool)> {
    (0..=max_nodes).prop_flat_map(|nodes| {
        let pairs = if nodes == 0 {
            Just(Vec::new()).boxed()
        } else {
            prop::collection::vec((0..nodes, 0..nodes), 0..=3 * nodes as usize).boxed()
        };
        (Just(nodes), pairs, any::<bool>())
    })
}

/// A graph or a digraph, held so that its links can be borrowed.
enum Instance {
    Graph(Graph),
    Digraph(Digraph),
}

impl Instance {
    fn new(nodes: u32, pairs: &[(u32, u32)], directed: bool) -> Self {
        let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
        if directed {
            Self::Digraph(Digraph::from_edges(nodes, &sources, &targets).unwrap())
        } else {
            Self::Graph(Graph::from_edges(nodes, &sources, &targets).unwrap())
        }
    }

    fn links(&self) -> Links<'_> {
        match self {
            Self::Graph(graph) => graph.into(),
            Self::Digraph(digraph) => digraph.into(),
        }
    }
}

/// Returns the largest number of arcs into one node of `links`.
fn largest_in_degree(links: Links<'_>) -> u32 {
    let mut in_degrees = vec![0; links.node_count() as usize];
    for [_, head] in links.arcs() {
        in_degrees[head.index()] += 1;
    }
    in_degrees.into_iter().max().unwrap_or(0)
}

/// Options whose α is `share` of the reciprocal of the largest in-degree of `links`, so
/// that convergence is guaranteed for a share below one.
fn guaranteed_options(links: Links<'_>, share: f64, beta: f64) -> katz::Options {
    katz::Options {
        alpha: share / f64::from(largest_in_degree(links).max(1)),
        beta,
        ..katz::Options::default()
    }
}

/// Gives node `v` the new id `new_ids[v]`, keeping the edges in order.
fn relabelled(pairs: &[(u32, u32)], new_ids: &[usize]) -> Pairs {
    let new_id = |node: u32| new_ids[node as usize] as u32;
    pairs
        .iter()
        .map(|&(first, second)| (new_id(first), new_id(second)))
        .collect()
}

fn largest_difference(first: &[f64], second: &[f64]) -> f64 {
    first
        .iter()
        .zip(second)
        .map(|(first, second)| (first - second).abs())
        .fold(0.0, f64::max)
}

/// The largest score's magnitude, or one if that is smaller.
fn scale(scores: &[f64]) -> f64 {
    scores.iter().fold(1.0, |largest: f64, score| largest.max(score.abs()))
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn katz_agrees_with_the_dense_solve(
        (nodes, pairs, directed) in any_pairs(10),
        share in 0.0..0.9,
        beta in -2.0..2.0,
    ) {
        let instance = Instance::new(nodes, &pairs, directed);
        let links = instance.links();
        let options = guaranteed_options(links, share, beta);

        let found = katz::solve(links, &options)?;
        let exact = brute_force::katz(links, &options)?;
        let scale = scale(&exact);
        let difference = largest_difference(&found.scores, &exact);
        prop_assert!(difference <= VECTOR_TOLERANCE * scale, "{:?} is {difference} from {exact:?}", found.scores);
        let error_bound = found.error_bound.expect("convergence is guaranteed");
        prop_assert!(difference <= error_bound + ROUNDING * scale, "{difference} > {error_bound}");
        let recomputed = brute_force::katz_residual(links, &options, &found.scores);
        prop_assert!((found.residual - recomputed).abs() <= ROUNDING * scale);
        prop_assert_eq!(links.check_katz(&options, &found), Ok(()));
    }

    /// The exact centrality permutes with the nodes, and each solve is within
    /// `VECTOR_TOLERANCE` of it, so the two solves are within twice that.
    #[test]
    fn relabelling_nodes_permutes_the_centrality_within_tolerance(
        (nodes, pairs, directed) in any_pairs(12),
        share in 0.0..0.9,
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let original_instance = Instance::new(nodes, &pairs, directed);
        let moved_instance = Instance::new(nodes, &relabelled(&pairs, &new_ids), directed);
        // Relabelling keeps the largest in-degree, so both solves take the same α.
        let options = guaranteed_options(original_instance.links(), share, 1.0);
        let original = katz::solve(original_instance.links(), &options).unwrap();
        let moved = katz::solve(moved_instance.links(), &options).unwrap();

        let permuted: Vec<f64> = new_ids.iter().map(|&new_id| moved.scores[new_id]).collect();
        let difference = largest_difference(&original.scores, &permuted);
        prop_assert!(difference <= 2.0 * VECTOR_TOLERANCE * scale(&original.scores));
    }
}

#[test]
fn self_loops_and_parallel_edges_each_count_as_a_link() {
    // A = [[1, 2], [2, 0]], with a self-loop on node 0 and a doubled edge. With α = 1/5,
    // x0 = (x0 + 2 x1)/5 + 1 and x1 = 2 x0/5 + 1, so x = (35/16, 15/8).
    let graph = Graph::from_edges(2, &[0, 0, 1], &[0, 1, 0]).unwrap();
    // As a digraph, 0 -> 0 and twice 0 -> 1: with α = 1/4, x0 = x0/4 + 1 and
    // x1 = 2 x0/4 + 1, so x = (4/3, 5/3).
    let digraph = Digraph::from_edges(2, &[0, 0, 0], &[0, 1, 1]).unwrap();
    let cases: [(Links<'_>, f64, [f64; 2]); 2] = [
        ((&graph).into(), 0.2, [35.0 / 16.0, 15.0 / 8.0]),
        ((&digraph).into(), 0.25, [4.0 / 3.0, 5.0 / 3.0]),
    ];

    for (links, alpha, exact) in cases {
        let options = katz::Options {
            alpha,
            ..katz::Options::default()
        };
        let found = katz::solve(links, &options).unwrap();
        assert!(
            largest_difference(&found.scores, &exact) <= VECTOR_TOLERANCE,
            "{:?}",
            found.scores
        );
        assert!(largest_difference(&brute_force::katz(links, &options).unwrap(), &exact) <= 1e-12);
    }
}

#[test]
fn an_alpha_below_one_over_the_largest_eigenvalue_converges_without_a_guarantee() {
    // The star's largest in-degree is 3 and its largest eigenvalue √3. With α = 1/2,
    // centre c and leaves l, c = 3l/2 + 1 and l = c/2 + 1, so c = 10 and l = 6.
    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    let options = katz::Options {
        alpha: 0.5,
        ..katz::Options::default()
    };

    let found = katz::solve((&star).into(), &options).unwrap();
    assert!(largest_difference(&found.scores, &[10.0, 6.0, 6.0, 6.0]) <= VECTOR_TOLERANCE * 10.0);
    assert_eq!(found.error_bound, None);
    assert_eq!(Links::from(&star).check_katz(&options, &found), Ok(()));
}

#[test]
fn an_alpha_above_one_over_the_largest_eigenvalue_does_not_converge() {
    // α √3 > 1 on the star, so the iterates grow without bound.
    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    let options = katz::Options {
        alpha: 0.6,
        ..katz::Options::default()
    };

    let error = katz::solve((&star).into(), &options).unwrap_err();
    assert!(
        matches!(error, KatzError::NotConverged { iterations: 1000, .. }),
        "{error}"
    );
}

#[test]
fn a_graph_without_arcs_converges_for_every_alpha() {
    let isolated = Graph::from_edges(3, &[], &[]).unwrap();
    let empty = Graph::from_edges(0, &[], &[]).unwrap();
    let options = katz::Options {
        alpha: 1e6,
        beta: 2.0,
        ..katz::Options::default()
    };

    let found = katz::solve((&isolated).into(), &options).unwrap();
    let expected = Katz {
        scores: vec![2.0; 3],
        iterations: 0,
        residual: 0.0,
        error_bound: Some(0.0),
    };
    assert_eq!(found, expected);
    assert_eq!(katz::solve((&empty).into(), &options).unwrap(), Katz::default());
}

#[test]
fn a_negative_or_non_finite_alpha_or_beta_is_an_error() {
    let links = Graph::from_edges(2, &[0], &[1]).unwrap();
    let solve = |options: katz::Options| katz::solve((&links).into(), &options).unwrap_err();

    for alpha in [-0.1, f64::NAN, f64::INFINITY] {
        let options = katz::Options {
            alpha,
            ..katz::Options::default()
        };
        assert!(matches!(solve(options), KatzError::Alpha { .. }), "{alpha}");
        assert!(matches!(
            brute_force::katz((&links).into(), &options),
            Err(KatzError::Alpha { .. })
        ));
    }
    for beta in [f64::NAN, f64::NEG_INFINITY] {
        let options = katz::Options {
            beta,
            ..katz::Options::default()
        };
        assert!(matches!(solve(options), KatzError::Beta { .. }), "{beta}");
    }
    let options = katz::Options {
        tolerance: -1e-12,
        ..katz::Options::default()
    };
    assert!(matches!(solve(options), KatzError::Tolerance { .. }));
}

#[test]
fn the_checker_rejects_a_perturbed_vector_and_a_wrong_bound() {
    let digraph = Digraph::from_edges(4, &[0, 1, 2, 3, 0, 2], &[1, 2, 3, 0, 2, 2]).unwrap();
    let options = katz::Options {
        alpha: 0.3,
        ..katz::Options::default()
    };
    let found = katz::solve((&digraph).into(), &options).unwrap();
    let check = |result: &Katz| Links::from(&digraph).check_katz(&options, result);
    assert_eq!(check(&found), Ok(()));

    let mut perturbed = found.clone();
    perturbed.scores[1] += 1e-6;
    assert!(matches!(
        check(&perturbed),
        Err(KatzViolation::ResidualAboveClaim { .. })
    ));

    let mut missing = found.clone();
    missing.error_bound = None;
    assert!(matches!(
        check(&missing),
        Err(KatzViolation::BoundBelowResidual { error_bound: None, .. })
    ));

    // With α = 1/2 the largest in-degree of 3 gives no guarantee, so no bound holds.
    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    let options = katz::Options {
        alpha: 0.5,
        ..katz::Options::default()
    };
    let mut unfounded = katz::solve((&star).into(), &options).unwrap();
    unfounded.error_bound = Some(1.0);
    assert!(matches!(
        Links::from(&star).check_katz(&options, &unfounded),
        Err(KatzViolation::BoundWithoutGuarantee { .. })
    ));
}
