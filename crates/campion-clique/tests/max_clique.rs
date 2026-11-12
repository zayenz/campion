//! The solver `campion_clique::max_clique` against the oracle on generated graphs, under
//! renamed nodes, and under node and time limits.

use std::time::Duration;

use campion_clique::generators::gnp;
use campion_clique::max_clique::solve;
use campion_clique::{Instance, Problem, brute_force};
use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_graph::Graph;
use campion_testkit::{property_config, proven_optimum, shuffled};
use proptest::prelude::*;

fn optimum(graph: &Graph) -> i64 {
    let report = solve(graph, Limits::default());
    proven_optimum(&Instance::new(graph, Problem::MaxClique), &report.outcome).unwrap()
}

fn oracle_optimum(graph: &Graph) -> i64 {
    let instance = Instance::new(graph, Problem::MaxClique);
    let report = brute_force::solve(&instance, Limits::default()).unwrap();
    proven_optimum(&instance, &report.outcome).unwrap()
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

/// A dense graph whose initial bound leaves a search of many nodes.
fn hard_graph() -> Graph {
    gnp(80, 80, 5).unwrap()
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

#[test]
fn it_agrees_with_the_oracle_on_generated_graphs() {
    for nodes in 1..=16 {
        for edge_percent in [0, 10, 30, 50, 70, 90, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();

                assert_eq!(optimum(&graph), oracle_optimum(&graph), "{nodes} {edge_percent} {seed}");
            }
        }
    }
}

#[test]
fn the_initial_bound_settles_graphs_without_edges() {
    for (nodes, size) in [(0, 0), (5, 1)] {
        let graph = gnp(nodes, 0, 1).unwrap();

        let report = solve(&graph, Limits::default());

        assert_eq!(
            proven_optimum(&Instance::new(&graph, Problem::MaxClique), &report.outcome),
            Some(size)
        );
        assert_eq!(report.statistics.nodes, 0);
    }
}

#[test]
fn a_node_limit_stops_at_the_same_point_on_every_run() {
    let graph = hard_graph();
    let instance = Instance::new(&graph, Problem::MaxClique);
    let limit = 50;
    let unlimited = solve(&graph, Limits::default());
    assert!(unlimited.statistics.nodes > limit);

    let first = solve(&graph, node_limit(limit));
    let second = solve(&graph, node_limit(limit));

    assert_eq!(first.outcome, second.outcome);
    assert_eq!(first.statistics.nodes, limit);
    assert_eq!(second.statistics.nodes, limit);
    assert_eq!(first.outcome.status(), Status::Feasible);
    assert_eq!(first.outcome.lower_bound(), None);
    assert_eq!(instance.check(first.outcome.solution().unwrap()), Ok(()));
}

#[test]
fn a_node_limit_of_the_whole_search_still_proves_the_optimum() {
    let graph = hard_graph();
    let unlimited = solve(&graph, Limits::default());

    let limited = solve(&graph, node_limit(unlimited.statistics.nodes));

    assert_eq!(limited.outcome.status(), Status::Optimal);
    assert_eq!(limited.outcome, unlimited.outcome);
}

#[test]
fn a_zero_time_limit_stops_with_the_greedy_clique() {
    let graph = hard_graph();
    let limits = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };

    let report = solve(&graph, limits);

    let Outcome::Feasible { solution, lower_bound } = &report.outcome else {
        panic!("a stopped solve ended with {:?}", report.outcome.status());
    };
    assert_eq!(*lower_bound, None);
    assert_eq!(Instance::new(&graph, Problem::MaxClique).check(solution), Ok(()));
    assert_eq!(report.statistics.nodes, 0);
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn renaming_the_nodes_keeps_the_optimum(
        nodes in 0_u32..40,
        edge_percent in 0_u32..=100,
        seed: u64,
        salt: u64,
    ) {
        let graph = gnp(nodes, edge_percent, seed).unwrap();
        let permuted = renamed(&graph, &shuffled(nodes as usize, salt));

        prop_assert_eq!(optimum(&permuted), optimum(&graph));
    }
}
