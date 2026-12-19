//! HITS hubs and authorities against the dense Jacobi oracle on graphs and digraphs with
//! self-loops and parallel edges, the uniqueness policy, its errors and iteration limit,
//! the checker, and relabelling.

use campion_graph::{Digraph, Graph};
use campion_network::brute_force;
use campion_network::hits::{self, Hits, HitsError, HitsViolation, Side};
use campion_network::pagerank::Links;
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

type Pairs = Vec<(u32, u32)>;

/// How far, in the largest entry, the solve may be from the oracle's vectors when the gap
/// below λ is at least `SEPARATED` λ. The solve stops at a residual of 1e-12 λ, so its
/// error is about that over the gap.
const VECTOR_TOLERANCE: f64 = 1e-9;

/// The gap below λ, relative to λ, from which the solve must converge in the steps of
/// `patient`.
const SEPARATED: f64 = 1e-3;

/// How far the reported residuals may be from a recomputation, and the sums from one,
/// relative to λ or one, for the rounding of either computation.
const ROUNDING: f64 = 1e-12;

/// The default options with room for 100,000 steps. A heavy parallel edge can make a graph
/// nearly bipartite, which leaves the two largest eigenvalues of AᵀA within 0.2% of each
/// other and takes the solve past the default limit of 10,000 steps. The error falls by
/// the ratio of the two per step, so a relative gap of `SEPARATED` needs about 28,000
/// steps.
fn patient() -> hits::Options {
    hits::Options {
        max_iterations: 100_000,
        ..hits::Options::default()
    }
}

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

/// Asserts that the solve gives the oracle's vectors within `VECTOR_TOLERANCE`, or the
/// oracle's error, and that a result sums to one with residuals that match a recomputation
/// and pass the checker. Below a relative gap of `SEPARATED` the solve may also stop
/// unconverged, but never report a converged result that is further away than its
/// residual over the gap allows.
fn assert_agrees_with_oracle(links: Links<'_>) -> Result<(), TestCaseError> {
    let found = hits::solve(links, &patient());
    let oracle = brute_force::hits(links);
    let (found, oracle) = match (found, oracle) {
        (Ok(found), Ok(oracle)) => (found, oracle),
        (Err(error), Err(expected)) => {
            prop_assert_eq!(error, expected);
            return Ok(());
        }
        (Err(HitsError::NotConverged { .. }), Ok(oracle)) if oracle.gap < SEPARATED * oracle.eigenvalue => {
            return Ok(());
        }
        (found, oracle) => {
            return Err(TestCaseError::fail(format!("{found:?} is not {oracle:?}")));
        }
    };
    let separated = oracle.gap >= SEPARATED * oracle.eigenvalue;
    let tolerance = if separated {
        VECTOR_TOLERANCE
    } else {
        2.0 * found.authority_residual.max(found.hub_residual) / oracle.gap + ROUNDING
    };
    for (side, ours, theirs) in [
        ("hubs", &found.hubs, &oracle.hubs),
        ("authorities", &found.authorities, &oracle.authorities),
    ] {
        let difference = largest_difference(ours, theirs);
        prop_assert!(
            difference <= tolerance,
            "{side} {ours:?} is {difference} from {theirs:?}"
        );
        if !ours.is_empty() {
            prop_assert!((ours.iter().sum::<f64>() - 1.0).abs() <= ROUNDING);
        }
    }
    let scale = oracle.eigenvalue.max(1.0);
    prop_assert!((found.eigenvalue - oracle.eigenvalue).abs() <= VECTOR_TOLERANCE * scale);
    let recomputed = brute_force::hits_residuals(links, &found.hubs, &found.authorities, found.eigenvalue);
    prop_assert!((found.hub_residual - recomputed.hub).abs() <= ROUNDING * scale);
    prop_assert!((found.authority_residual - recomputed.authority).abs() <= ROUNDING * scale);
    prop_assert_eq!(links.check_hits(&found), Ok(()));
    Ok(())
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn hits_agrees_with_the_dense_oracle((nodes, pairs, directed) in any_pairs(10)) {
        assert_agrees_with_oracle(Instance::new(nodes, &pairs, directed).links())?;
    }

    /// The exact vectors permute with the nodes, and each solve is within
    /// `VECTOR_TOLERANCE` of them, so the two solves are within twice that.
    #[test]
    fn relabelling_nodes_permutes_the_hubs_and_authorities_within_tolerance(
        (nodes, pairs, directed) in any_pairs(12),
        salt in any::<u64>(),
    ) {
        let new_ids = shuffled(nodes as usize, salt);
        let options = patient();
        let original = hits::solve(Instance::new(nodes, &pairs, directed).links(), &options);
        let moved = hits::solve(Instance::new(nodes, &relabelled(&pairs, &new_ids), directed).links(), &options);
        let (original, moved) = match (original, moved) {
            (Ok(original), Ok(moved)) => (original, moved),
            // Two nearly tied eigenvalues may stop either solve at the limit.
            (Err(HitsError::NotConverged { .. }), _) | (_, Err(HitsError::NotConverged { .. })) => return Ok(()),
            (Err(error), Err(moved_error)) => {
                prop_assert_eq!(error, moved_error);
                return Ok(());
            }
            (original, moved) => return Err(TestCaseError::fail(format!("{original:?} but {moved:?}"))),
        };

        for (ours, theirs) in [(&original.hubs, &moved.hubs), (&original.authorities, &moved.authorities)] {
            let permuted: Vec<f64> = new_ids.iter().map(|&new_id| theirs[new_id]).collect();
            prop_assert!(largest_difference(ours, &permuted) <= 2.0 * VECTOR_TOLERANCE);
        }
    }
}

#[test]
fn self_loops_and_parallel_edges_each_count_as_a_link() {
    // As a digraph, 0 -> 0 and twice 0 -> 1: A = [[1, 2], [0, 0]], so AᵀA = [[1, 2], [2, 4]]
    // has λ = 5 with authorities (1/3, 2/3), and AAᵀ = [[5, 0], [0, 0]] hubs (1, 0).
    let digraph = Digraph::from_edges(2, &[0, 0, 0], &[0, 1, 1]).unwrap();
    // As a graph with a self-loop on 0 and a doubled edge, A = [[1, 2], [2, 0]] has the
    // largest eigenvalue μ = (1 + √17) / 2 and the eigenvector (μ, 2), and AᵀA = A².
    let graph = Graph::from_edges(2, &[0, 0, 1], &[0, 1, 0]).unwrap();
    let largest = (1.0 + 17_f64.sqrt()) / 2.0;
    let symmetric = [largest / (largest + 2.0), 2.0 / (largest + 2.0)];
    let cases: [(Links<'_>, f64, [f64; 2], [f64; 2]); 2] = [
        ((&digraph).into(), 5.0, [1.0, 0.0], [1.0 / 3.0, 2.0 / 3.0]),
        ((&graph).into(), largest * largest, symmetric, symmetric),
    ];

    for (links, eigenvalue, hubs, authorities) in cases {
        let found = hits::solve(links, &hits::Options::default()).unwrap();
        assert!(
            largest_difference(&found.hubs, &hubs) <= VECTOR_TOLERANCE,
            "{:?}",
            found.hubs
        );
        assert!(
            largest_difference(&found.authorities, &authorities) <= VECTOR_TOLERANCE,
            "{:?}",
            found.authorities
        );
        assert!((found.eigenvalue - eigenvalue).abs() <= VECTOR_TOLERANCE * eigenvalue);
    }
}

#[test]
fn a_disconnected_digraph_with_a_simple_eigenvalue_scores_only_its_principal_block() {
    // The block of 0 -> 1, 0 -> 2 and 3 -> 2 has λ = (3 + √5) / 2, and 4 -> 5 has λ = 1.
    let digraph = Digraph::from_edges(6, &[0, 0, 3, 4], &[1, 2, 2, 5]).unwrap();

    let found = hits::solve((&digraph).into(), &hits::Options::default()).unwrap();
    assert!((found.eigenvalue - (3.0 + 5_f64.sqrt()) / 2.0).abs() <= VECTOR_TOLERANCE);
    assert_eq!((found.hubs[4], found.authorities[5]), (0.0, 0.0));
    assert!(found.hubs[0] > found.hubs[3] && found.authorities[2] > found.authorities[1]);
}

#[test]
fn tied_blocks_have_no_unique_hubs_and_authorities() {
    // A star is bipartite, so its centre and its leaves form two blocks with λ = 3.
    let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3]).unwrap();
    // Two separate arcs are two blocks with λ = 1.
    let arcs = Digraph::from_edges(4, &[0, 2], &[1, 3]).unwrap();
    // One node linking to two separate pairs of nodes with doubled arcs ties too: each
    // block has λ = 8.
    let doubled = Digraph::from_edges(6, &[0, 0, 0, 0, 1, 1, 1, 1], &[2, 2, 3, 3, 4, 4, 5, 5]).unwrap();

    for links in [(&star).into(), (&arcs).into(), (&doubled).into()] {
        assert_eq!(hits::solve(links, &hits::Options::default()), Err(HitsError::NotUnique));
        assert_eq!(brute_force::hits(links), Err(HitsError::NotUnique));
    }
}

#[test]
fn a_graph_without_arcs_has_no_unique_scores_and_an_empty_one_has_empty_scores() {
    let isolated = Graph::from_edges(3, &[], &[]).unwrap();
    let empty = Digraph::from_edges(0, &[], &[]).unwrap();

    assert_eq!(
        hits::solve((&isolated).into(), &hits::Options::default()),
        Err(HitsError::NoArcs)
    );
    assert_eq!(brute_force::hits((&isolated).into()), Err(HitsError::NoArcs));
    assert_eq!(
        hits::solve((&empty).into(), &hits::Options::default()),
        Ok(Hits::default())
    );
}

#[test]
fn the_tolerance_must_not_be_negative() {
    let links = Digraph::from_edges(2, &[0], &[1]).unwrap();
    for tolerance in [-1e-12, f64::NAN] {
        let options = hits::Options {
            tolerance,
            ..hits::Options::default()
        };
        let error = hits::solve((&links).into(), &options).unwrap_err();
        assert!(matches!(error, HitsError::Tolerance { .. }), "{tolerance}: {error}");
    }
}

#[test]
fn the_iteration_limit_is_an_error_and_never_a_converged_result() {
    // A path 0-1-2-3-4 with a chord 0-2, which is not bipartite.
    let path = Graph::from_edges(5, &[0, 1, 2, 3, 0], &[1, 2, 3, 4, 2]).unwrap();
    let options = hits::Options {
        max_iterations: 3,
        ..hits::Options::default()
    };

    let error = hits::solve((&path).into(), &options).unwrap_err();
    assert!(
        matches!(error, HitsError::NotConverged { iterations: 3, residual } if residual > 0.0),
        "{error}"
    );
    assert!(hits::solve((&path).into(), &hits::Options::default()).is_ok());
}

#[test]
fn the_checker_rejects_a_perturbed_vector_and_a_wrong_sum() {
    let digraph = Digraph::from_edges(5, &[0, 0, 1, 1, 1, 2, 4], &[2, 3, 2, 3, 4, 2, 4]).unwrap();
    let found = hits::solve((&digraph).into(), &hits::Options::default()).unwrap();
    let check = |result: &Hits| Links::from(&digraph).check_hits(result);
    assert_eq!(check(&found), Ok(()));

    let mut perturbed = found.clone();
    perturbed.authorities[2] += 1e-6;
    perturbed.authorities[3] -= 1e-6;
    assert!(matches!(
        check(&perturbed),
        Err(HitsViolation::ResidualAboveClaim {
            side: Side::Authorities,
            ..
        })
    ));

    let mut perturbed = found.clone();
    perturbed.hubs.swap(0, 1);
    assert!(matches!(
        check(&perturbed),
        Err(HitsViolation::ResidualAboveClaim { side: Side::Hubs, .. })
    ));

    let mut scaled = found.clone();
    scaled.hubs.iter_mut().for_each(|score| *score *= 2.0);
    assert!(matches!(
        check(&scaled),
        Err(HitsViolation::Sum { side: Side::Hubs, .. })
    ));

    let mut negative = found.clone();
    negative.authorities[0] = -0.0_f64.next_up();
    assert!(matches!(
        check(&negative),
        Err(HitsViolation::Score {
            side: Side::Authorities,
            ..
        })
    ));
}
