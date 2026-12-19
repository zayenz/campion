//! Eigenvector centrality against the dense Jacobi oracle on connected multigraphs and
//! bipartite graphs, its errors and iteration limit, relabelling, and its check against
//! tampered results.

use campion_graph::{Digraph, Graph, NodeId};
use campion_network::brute_force;
use campion_network::eigenvector::{self, Eigenvector, EigenvectorError, EigenvectorViolation};
use campion_network::pagerank::Links;
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// How far, in the largest entry, the solve may be from the oracle's centrality. The
/// solve stops at a residual of 1e-12 λ, so its error is about that over the gap below
/// λ, which these small graphs keep well above 1e-3 λ.
const VECTOR_TOLERANCE: f64 = 1e-9;

/// How far the reported residual may be from a recomputation, and the norm from one,
/// for the rounding of either computation.
const ROUNDING: f64 = 1e-12;

/// A connected multigraph on up to `max_nodes` nodes: a random spanning tree and extra
/// edges, with self-loops and parallel edges likely.
fn connected_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (1..=max_nodes).prop_flat_map(|nodes| {
        let tree: Vec<_> = (1..nodes)
            .map(|node| (0..node).prop_map(move |parent| (parent, node)))
            .collect();
        let extra = prop::collection::vec((0..nodes, 0..nodes), 0..=2 * nodes as usize);
        (Just(nodes), tree, extra).prop_map(|(nodes, mut pairs, extra)| {
            pairs.extend(extra);
            (nodes, pairs)
        })
    })
}

/// A connected bipartite multigraph on 2 to `max_nodes` nodes, with even nodes on one
/// side and odd ones on the other: a random spanning tree and extra edges, with parallel
/// edges likely.
fn connected_bipartite_pairs(max_nodes: u32) -> impl Strategy<Value = (u32, Pairs)> {
    (2..=max_nodes).prop_flat_map(|nodes| {
        // Node v joins one of v - 1, v - 3, ..., which are on the other side.
        let tree: Vec<_> = (1..nodes)
            .map(|node| (0..node.div_ceil(2)).prop_map(move |step| (node - 1 - 2 * step, node)))
            .collect();
        let crossing = (0..nodes.div_ceil(2), 0..nodes / 2).prop_map(|(even, odd)| (2 * even, 2 * odd + 1));
        let extra = prop::collection::vec(crossing, 0..=nodes as usize);
        (Just(nodes), tree, extra).prop_map(|(nodes, mut pairs, extra)| {
            pairs.extend(extra);
            (nodes, pairs)
        })
    })
}

fn graph(nodes: u32, pairs: &[(u32, u32)]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
    Graph::from_edges(nodes, &sources, &targets).unwrap()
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

/// Asserts that the solve converges within `VECTOR_TOLERANCE` of the oracle, to a
/// positive unit vector whose reported residual matches a recomputation, and that the
/// check confirms it.
fn assert_agrees_with_oracle(graph: &Graph) -> Result<(), TestCaseError> {
    let found = eigenvector::solve(graph.into(), &eigenvector::Options::default())?;
    let checked = Links::from(graph).check_eigenvector(&found)?;
    prop_assert!((checked - found.residual).abs() <= ROUNDING * found.eigenvalue.max(1.0));
    let oracle = brute_force::eigenvector(graph.into())?;
    prop_assert!(found.converged);
    let difference = largest_difference(&found.scores, &oracle.vector);
    prop_assert!(
        difference <= VECTOR_TOLERANCE,
        "{:?} is {difference} from {:?}",
        found.scores,
        oracle.vector
    );
    prop_assert!(found.scores.iter().all(|&score| score > 0.0));
    let norm = found.scores.iter().map(|score| score * score).sum::<f64>().sqrt();
    prop_assert!((norm - 1.0).abs() <= ROUNDING);
    prop_assert!((found.eigenvalue - oracle.eigenvalue).abs() <= VECTOR_TOLERANCE * oracle.eigenvalue.max(1.0));
    let recomputed = brute_force::eigenvector_residual(graph.into(), &found.scores, found.eigenvalue);
    prop_assert!((found.residual - recomputed).abs() <= ROUNDING * found.eigenvalue.max(1.0));
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn eigenvector_of_a_connected_multigraph_is_the_oracles((nodes, pairs) in connected_pairs(10)) {
        assert_agrees_with_oracle(&graph(nodes, &pairs))?;
    }

    #[test]
    fn eigenvector_of_a_bipartite_graph_is_the_oracles((nodes, pairs) in connected_bipartite_pairs(10)) {
        assert_agrees_with_oracle(&graph(nodes, &pairs))?;
    }

    /// The exact centrality permutes with the nodes, and each solve is within
    /// `VECTOR_TOLERANCE` of it, so the two solves are within twice that.
    #[test]
    fn relabelling_nodes_permutes_the_centrality_within_tolerance(
        (nodes, pairs) in connected_pairs(12),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let options = eigenvector::Options::default();
        let solve = |pairs: &[(u32, u32)]| eigenvector::solve((&graph(nodes, pairs)).into(), &options).unwrap();
        let original = solve(&pairs);
        let moved = solve(&relabelled(&pairs, &new_ids));

        let permuted: Vec<f64> = new_ids.iter().map(|&new_id| moved.scores[new_id]).collect();
        prop_assert!(largest_difference(&original.scores, &permuted) <= 2.0 * VECTOR_TOLERANCE);
    }
}

#[test]
fn a_star_converges_although_it_is_bipartite() {
    // Power iteration on A alone alternates between the centre and the leaves here.
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);

    let found = eigenvector::solve((&star).into(), &eigenvector::Options::default()).unwrap();
    assert!(found.converged);
    let exact = [
        0.5_f64.sqrt(),
        6_f64.sqrt().recip(),
        6_f64.sqrt().recip(),
        6_f64.sqrt().recip(),
    ];
    assert!(largest_difference(&found.scores, &exact) <= VECTOR_TOLERANCE);
    assert!((found.eigenvalue - 3_f64.sqrt()).abs() <= VECTOR_TOLERANCE);
}

#[test]
fn self_loops_and_parallel_edges_each_count_as_a_link() {
    // A = [[1, 2], [2, 0]], with a self-loop on node 0 and a doubled edge, has the largest
    // eigenvalue (1 + √17) / 2 and the eigenvector (λ, 2), normalised.
    let links = graph(2, &[(0, 0), (0, 1), (1, 0)]);

    let found = eigenvector::solve((&links).into(), &eigenvector::Options::default()).unwrap();
    let eigenvalue = (1.0 + 17_f64.sqrt()) / 2.0;
    let norm = (eigenvalue * eigenvalue + 4.0).sqrt();
    assert!(largest_difference(&found.scores, &[eigenvalue / norm, 2.0 / norm]) <= VECTOR_TOLERANCE);
    assert!((found.eigenvalue - eigenvalue).abs() <= VECTOR_TOLERANCE);
}

#[test]
fn a_single_node_has_centrality_one() {
    for pairs in [&[][..], &[(0, 0), (0, 0)]] {
        let found = eigenvector::solve((&graph(1, pairs)).into(), &eigenvector::Options::default()).unwrap();
        let expected = Eigenvector {
            scores: vec![1.0],
            eigenvalue: pairs.len() as f64,
            residual: 0.0,
            iterations: 0,
            converged: true,
        };
        assert_eq!(found, expected);
    }
}

#[test]
fn only_a_connected_graph_has_an_eigenvector_centrality() {
    let options = eigenvector::Options::default();
    let solve = |links| eigenvector::solve(links, &options).unwrap_err();
    let disconnected = graph(4, &[(0, 1), (2, 3)]);
    let empty = graph(0, &[]);
    let digraph = Digraph::from_edges(2, &[0, 1], &[1, 0]).unwrap();

    assert_eq!(solve((&disconnected).into()), EigenvectorError::Disconnected);
    assert_eq!(solve((&empty).into()), EigenvectorError::Empty);
    assert_eq!(solve((&digraph).into()), EigenvectorError::Directed);
    assert_eq!(
        brute_force::eigenvector((&disconnected).into()),
        Err(EigenvectorError::Disconnected)
    );
    assert_eq!(brute_force::eigenvector((&empty).into()), Err(EigenvectorError::Empty));
    assert_eq!(
        brute_force::eigenvector((&digraph).into()),
        Err(EigenvectorError::Directed)
    );
}

#[test]
fn the_tolerance_must_not_be_negative() {
    let links = graph(2, &[(0, 1)]);
    for tolerance in [-1e-12, f64::NAN] {
        let options = eigenvector::Options {
            tolerance,
            ..eigenvector::Options::default()
        };
        let error = eigenvector::solve((&links).into(), &options).unwrap_err();
        assert!(
            matches!(error, EigenvectorError::Tolerance { .. }),
            "{tolerance}: {error}"
        );
    }
}

#[test]
fn the_iteration_limit_returns_the_centrality_with_its_residual_unconverged() {
    // A path of eight nodes, with a small gap below its largest eigenvalue.
    let path = graph(8, &[(0, 1), (1, 2), (2, 3), (3, 4), (4, 5), (5, 6), (6, 7)]);
    let options = eigenvector::Options {
        max_iterations: 3,
        ..eigenvector::Options::default()
    };

    let found = eigenvector::solve((&path).into(), &options).unwrap();
    assert_eq!((found.iterations, found.converged), (3, false));
    assert!(found.residual > options.tolerance * found.eigenvalue);
    let recomputed = brute_force::eigenvector_residual((&path).into(), &found.scores, found.eigenvalue);
    assert!((found.residual - recomputed).abs() <= ROUNDING);
    let checked = Links::from(&path).check_eigenvector(&found).unwrap();
    assert!((found.residual - checked).abs() <= ROUNDING);
}

#[test]
fn the_check_refuses_a_tampered_score_eigenvalue_or_residual() {
    let star = graph(4, &[(0, 1), (0, 2), (0, 3)]);
    let links = Links::from(&star);
    let found = eigenvector::solve(links, &eigenvector::Options::default()).unwrap();
    let tampered = |tamper: fn(&mut Eigenvector)| {
        let mut result = found.clone();
        tamper(&mut result);
        links.check_eigenvector(&result)
    };

    assert!(links.check_eigenvector(&found).is_ok());
    assert_eq!(
        tampered(|result| result.scores[2] = 0.0),
        Err(EigenvectorViolation::Score { node: NodeId::new(2) })
    );
    assert!(matches!(
        tampered(|result| result.scores[1] *= 1.001),
        Err(EigenvectorViolation::Norm { .. })
    ));
    // Swapping the centre with a leaf keeps the norm and moves the Rayleigh quotient.
    assert!(matches!(
        tampered(|result| result.scores.swap(0, 1)),
        Err(EigenvectorViolation::EigenvalueMismatch { .. })
    ));
    assert!(matches!(
        tampered(|result| result.eigenvalue += 1e-9),
        Err(EigenvectorViolation::EigenvalueMismatch { .. })
    ));
    assert!(matches!(
        tampered(|result| result.residual += 1e-9),
        Err(EigenvectorViolation::ResidualMismatch { .. })
    ));
    assert!(matches!(
        tampered(|result| result.residual = f64::NAN),
        Err(EigenvectorViolation::ResidualMismatch { .. })
    ));
    assert_eq!(
        tampered(|result| result.scores.push(0.5)),
        Err(EigenvectorViolation::Length { nodes: 4, length: 5 })
    );
}

#[test]
fn the_check_requires_a_connected_graph() {
    let result = Eigenvector {
        scores: vec![0.5; 4],
        ..Eigenvector::default()
    };
    let disconnected = graph(4, &[(0, 1), (2, 3)]);
    let empty = graph(0, &[]);
    let digraph = Digraph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0]).unwrap();
    let check = |links: Links<'_>| links.check_eigenvector(&result);

    let no_centrality = EigenvectorViolation::NoCentrality;
    assert_eq!(
        check((&disconnected).into()),
        Err(no_centrality(EigenvectorError::Disconnected))
    );
    assert_eq!(check((&empty).into()), Err(no_centrality(EigenvectorError::Empty)));
    assert_eq!(check((&digraph).into()), Err(no_centrality(EigenvectorError::Directed)));
}
