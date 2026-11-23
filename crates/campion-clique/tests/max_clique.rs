//! The solver `campion_clique::max_clique` against the oracle on generated graphs, under
//! renamed nodes, and under node and time limits, with the bounds and colouring witnesses
//! of stopped solves and of the bound without a search.

use std::time::Duration;

use campion_clique::generators::gnp;
use campion_clique::max_clique::{CliqueReport, bound, solve};
use campion_clique::{Instance, Problem, brute_force};
use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_graph::Graph;
use campion_graph::colouring::{self, Violation};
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

/// Returns the bound that the colouring witness of `report` proves on `graph`, once the
/// colouring check accepts it.
fn proven_bound(graph: &Graph, report: &CliqueReport) -> i64 {
    let colouring = report
        .outcome
        .witness()
        .and_then(Option::as_ref)
        .expect("the bound has a colouring witness");
    let check = colouring::Instance::new(graph).check_colouring(&colouring.colours, colouring.colour_count);
    assert_eq!(check, Ok(()));
    i64::from(colouring.colour_count)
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
    assert_eq!(instance.check(first.outcome.solution().unwrap()), Ok(()));
}

#[test]
fn a_stopped_solve_bounds_its_clique_with_a_colouring_that_the_check_confirms() {
    let graph = hard_graph();

    let report = solve(&graph, node_limit(50));

    let Outcome::Feasible {
        solution,
        bound: Some(bound),
    } = &report.outcome
    else {
        panic!("a stopped solve has a bound, not {:?}", report.outcome);
    };
    assert!(bound.value >= solution.cost(), "{} < {}", bound.value, solution.cost());
    assert_eq!(bound.value, proven_bound(&graph, &report));

    // Giving a node the colour of a neighbour breaks the colouring.
    let mut tampered = bound.witness.clone().unwrap();
    let [first, second] = graph.edges()[0];
    tampered.colours[first.index()] = tampered.colours[second.index()];
    let check = colouring::Instance::new(&graph).check_colouring(&tampered.colours, tampered.colour_count);
    assert!(matches!(check, Err(Violation::SameColour { .. })), "{check:?}");
}

#[test]
fn a_stopped_solve_bounds_the_oracle_optimum_on_generated_graphs() {
    for nodes in 1..=12 {
        for edge_percent in [10, 30, 50, 70, 90] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                for limit in [0, 1, 3] {
                    let report = solve(&graph, node_limit(limit));

                    let bound = report.outcome.bound().unwrap();
                    assert!(bound >= oracle_optimum(&graph), "{nodes} {edge_percent} {seed} {limit}");
                    if report.outcome.status() == Status::Feasible {
                        assert_eq!(
                            bound,
                            proven_bound(&graph, &report),
                            "{nodes} {edge_percent} {seed} {limit}"
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn the_bound_without_a_search_bounds_the_oracle_optimum_with_a_colouring() {
    for nodes in 0..=12 {
        for edge_percent in [0, 10, 30, 50, 70, 90, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();

                let bound = bound(&graph);

                let colouring = &bound.witness;
                let check =
                    colouring::Instance::new(&graph).check_colouring(&colouring.colours, colouring.colour_count);
                assert_eq!(check, Ok(()), "{nodes} {edge_percent} {seed}");
                assert_eq!(bound.value, i64::from(colouring.colour_count));
                assert!(bound.value >= oracle_optimum(&graph), "{nodes} {edge_percent} {seed}");
            }
        }
    }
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

    let Outcome::Feasible { solution, .. } = &report.outcome else {
        panic!("a stopped solve ended with {:?}", report.outcome.status());
    };
    assert_eq!(report.outcome.bound(), Some(proven_bound(&graph, &report)));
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
