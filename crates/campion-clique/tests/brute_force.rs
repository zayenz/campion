//! The oracle `campion_clique::brute_force`, on hand-checked graphs, against the
//! relations between the three problems on generated graphs, and under limits.
//!
//! A clique of a graph is an independent set of its complement, and a set is independent
//! exactly when the nodes outside it are a vertex cover, so on every graph the largest
//! clique of the complement, the largest independent set and the node count less the
//! smallest cover agree.

use campion_clique::brute_force::{BruteForceError, MAX_NODES, solve};
use campion_clique::generators::gnp;
use campion_clique::{Instance, Problem};
use campion_core::{Limits, Outcome, Status};
use campion_graph::{Graph, NodeId};
use campion_testkit::{property_config, proven_optimum, shuffled};
use proptest::prelude::*;

const PROBLEMS: [Problem; 3] = [Problem::MaxClique, Problem::MaxIndependentSet, Problem::MinVertexCover];

fn optimum(graph: &Graph, problem: Problem) -> i64 {
    let instance = Instance::new(graph, problem);
    let report = solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap()
}

fn optimal_nodes(graph: &Graph, problem: Problem) -> Vec<NodeId> {
    match solve(&Instance::new(graph, problem), Limits::default())
        .unwrap()
        .outcome
    {
        Outcome::Optimal(solution) => solution.assignment().clone(),
        outcome => panic!("a complete solve ended with {:?}", outcome.status()),
    }
}

fn nodes(ids: &[u32]) -> Vec<NodeId> {
    ids.iter().copied().map(NodeId::new).collect()
}

/// Returns the graph whose edges join exactly the distinct nodes that `graph` leaves
/// apart.
fn complement(graph: &Graph) -> Graph {
    let count = graph.node_count();
    let is_adjacent = |first: u32, second: u32| graph.neighbours(NodeId::new(first)).contains(&NodeId::new(second));
    let (sources, targets): (Vec<u32>, Vec<u32>) = (1..count)
        .flat_map(|higher| (0..higher).map(move |lower| (lower, higher)))
        .filter(|&(lower, higher)| !is_adjacent(lower, higher))
        .unzip();
    Graph::from_edges(count, &sources, &targets).unwrap()
}

/// Returns `graph` with node i renamed to `order[i]`.
fn renamed(graph: &Graph, order: &[usize]) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = graph
        .edges()
        .iter()
        .map(|&[first, second]| (order[first.index()] as u32, order[second.index()] as u32))
        .unzip();
    Graph::from_edges(graph.node_count(), &sources, &targets).unwrap()
}

#[test]
fn two_joined_triangles_have_their_hand_checked_optima() {
    // Triangles 0, 1, 2 and 3, 4, 5, joined by the edge 2-3, with a self-loop on node 0
    // and an edge parallel to 0-1.
    let graph = Graph::from_edges(6, &[0, 1, 2, 2, 3, 4, 5, 0, 1], &[1, 2, 0, 3, 4, 5, 3, 0, 0]).unwrap();

    assert_eq!(optimal_nodes(&graph, Problem::MaxClique), nodes(&[0, 1, 2]));
    assert_eq!(optimal_nodes(&graph, Problem::MaxIndependentSet), nodes(&[0, 3]));
    assert_eq!(optimal_nodes(&graph, Problem::MinVertexCover), nodes(&[0, 1, 3, 4]));
}

#[test]
fn a_graph_with_no_nodes_has_empty_solutions() {
    let graph = Graph::from_edges(0, &[], &[]).unwrap();

    for problem in PROBLEMS {
        assert_eq!(optimal_nodes(&graph, problem), nodes(&[]));
    }
}

#[test]
fn the_three_problems_agree_on_generated_graphs() {
    for nodes in [1, 5, 9, 12] {
        for edge_percent in [0, 10, 30, 50, 70, 90, 100] {
            let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent)).unwrap();
            let independence = optimum(&graph, Problem::MaxIndependentSet);

            assert_eq!(optimum(&complement(&graph), Problem::MaxClique), independence);
            assert_eq!(
                i64::from(nodes) - optimum(&graph, Problem::MinVertexCover),
                independence
            );
        }
    }
}

#[test]
fn a_node_limit_stops_with_the_best_set_so_far() {
    let graph = gnp(10, 50, 7).unwrap();
    // The first four sets are {}, {0}, {1} and {0, 1}.
    let limits = Limits {
        nodes: Some(4),
        ..Limits::default()
    };

    for problem in [Problem::MaxClique, Problem::MaxIndependentSet] {
        let report = solve(&Instance::new(&graph, problem), limits).unwrap();

        assert_eq!(report.outcome.status(), Status::Feasible);
        assert_eq!(report.outcome.lower_bound(), None);
        assert_eq!(report.statistics.nodes, 4);
    }
}

#[test]
fn a_limit_before_any_cover_leaves_the_outcome_unknown() {
    let graph = gnp(10, 50, 7).unwrap();
    let limits = Limits {
        nodes: Some(4),
        ..Limits::default()
    };

    let report = solve(&Instance::new(&graph, Problem::MinVertexCover), limits).unwrap();

    assert_eq!(report.outcome, Outcome::Unknown { lower_bound: None });
}

#[test]
fn a_node_limit_of_every_set_still_proves_the_optimum() {
    let graph = gnp(6, 50, 7).unwrap();
    let limits = Limits {
        nodes: Some(1 << 6),
        ..Limits::default()
    };

    let report = solve(&Instance::new(&graph, Problem::MaxClique), limits).unwrap();

    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(report.statistics.nodes, 1 << 6);
}

#[test]
fn a_zero_time_limit_stops_before_the_first_set() {
    let graph = gnp(6, 50, 7).unwrap();
    let limits = Limits {
        time: Some(std::time::Duration::ZERO),
        ..Limits::default()
    };

    let report = solve(&Instance::new(&graph, Problem::MaxClique), limits).unwrap();

    assert_eq!(report.outcome, Outcome::Unknown { lower_bound: None });
    assert_eq!(report.statistics.nodes, 0);
}

#[test]
fn too_many_nodes_are_refused() {
    let graph = gnp(MAX_NODES + 1, 0, 1).unwrap();

    assert_eq!(
        solve(&Instance::new(&graph, Problem::MaxClique), Limits::default()),
        Err(BruteForceError::TooManyNodes { nodes: MAX_NODES + 1 })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn renaming_the_nodes_keeps_every_optimum(
        nodes in 0_u32..10,
        edge_percent in 0_u32..=100,
        seed: u64,
        salt: u64,
    ) {
        let graph = gnp(nodes, edge_percent, seed).unwrap();
        let permuted = renamed(&graph, &shuffled(nodes as usize, salt));

        for problem in PROBLEMS {
            prop_assert_eq!(optimum(&permuted, problem), optimum(&graph, problem));
        }
    }
}
