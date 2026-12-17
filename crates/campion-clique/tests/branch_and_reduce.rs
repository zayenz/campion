//! The solver `campion_clique::branch_and_reduce` against the oracle on small generated
//! graphs and against `campion_clique::vertex_cover` on larger ones, under renamed nodes
//! and under limits, with the bounds and witnesses of stopped solves, and around its limit
//! on the size of a component.

use std::time::Duration;

use campion_clique::branch_and_reduce::{ComponentTooLarge, MAX_COMPONENT_NODES, solve};
use campion_clique::generators::gnp;
use campion_clique::independent_set::SetReport;
use campion_clique::{Instance, Problem, brute_force, vertex_cover};
use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_graph::Graph;
use campion_testkit::{assert_claims_hold, property_config, proven_optimum, shuffled};
use proptest::prelude::*;

fn instance(graph: &Graph) -> Instance<'_> {
    Instance::new(graph, Problem::MinVertexCover)
}

fn optimum(graph: &Graph) -> i64 {
    let report = solve(graph, Limits::default()).unwrap();
    proven_optimum(&instance(graph), &report.outcome).unwrap()
}

fn oracle_optimum(graph: &Graph) -> i64 {
    let report = brute_force::solve(&instance(graph), Limits::default()).unwrap();
    proven_optimum(&instance(graph), &report.outcome).unwrap()
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

/// The small graphs that the oracle solves, with a description of each.
fn small_graphs() -> impl Iterator<Item = (Graph, String)> {
    (1..=16).flat_map(|nodes| {
        [0, 10, 20, 30, 50, 70, 90, 100]
            .into_iter()
            .flat_map(move |edge_percent| {
                (0..3).map(move |seed| {
                    let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                    (graph, format!("{nodes} {edge_percent} {seed}"))
                })
            })
    })
}

/// A graph of 56 nodes whose independent set of nodes 0 to 27 holds exactly half of them.
/// Other pairs of nodes are edges with a chance of 20 percent, and nodes 54 and 55 are
/// joined to all of 0 to 27.
///
/// The search branches on 54 and 55 first. Without them, the independent set holds more than
/// half the nodes that are left.
fn graph_with_a_half_independent_set(seed: u64) -> Graph {
    let (half, hubs) = (28, 54..56);
    let random = gnp(hubs.start, 20, seed).unwrap();
    let (sources, targets): (Vec<u32>, Vec<u32>) = random
        .edges()
        .iter()
        .map(|&[lower, higher]| (lower.index() as u32, higher.index() as u32))
        .filter(|&(_, higher)| higher >= half)
        .chain(hubs.clone().flat_map(|hub| (0..half).map(move |node| (node, hub))))
        .unzip();
    Graph::from_edges(hubs.end, &sources, &targets).unwrap()
}

/// The edges of the generalised Petersen graph of `rungs` rungs and `step`: a cycle of
/// nodes 0 to `rungs` - 1, node i joined to node `rungs` + i, and that one joined to node
/// `rungs` + (i + `step`) mod `rungs`. `step` must be below half of `rungs`, and then every
/// node has three neighbours.
fn petersen_edges(rungs: u32, step: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..rungs).flat_map(move |node| {
        [
            (node, (node + 1) % rungs),
            (node, rungs + node),
            (rungs + node, rungs + (node + step) % rungs),
        ]
    })
}

fn generalised_petersen(rungs: u32, step: u32) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = petersen_edges(rungs, step).unzip();
    Graph::from_edges(2 * rungs, &sources, &targets).unwrap()
}

/// The graph whose nodes are the edges of the Petersen graph, adjacent when they share an
/// end.
fn line_graph_of_petersen() -> Graph {
    let edges: Vec<(u32, u32)> = petersen_edges(5, 2).collect();
    let share_end = |first: (u32, u32), second: (u32, u32)| {
        first.0 == second.0 || first.0 == second.1 || first.1 == second.0 || first.1 == second.1
    };
    let (sources, targets): (Vec<u32>, Vec<u32>) = (0..edges.len())
        .flat_map(|higher| (0..higher).map(move |lower| (lower, higher)))
        .filter(|&(lower, higher)| share_end(edges[lower], edges[higher]))
        .map(|(lower, higher)| (lower as u32, higher as u32))
        .unzip();
    Graph::from_edges(edges.len() as u32, &sources, &targets).unwrap()
}

/// Asserts that a stopped solve of `graph` has the bound that its witness proves on
/// `graph`.
fn assert_witness_proves_bound(graph: &Graph, report: &SetReport, context: &str) {
    let Outcome::Feasible { bound: Some(bound), .. } = &report.outcome else {
        panic!("{context}: a stopped solve has a bound, not {:?}", report.outcome);
    };
    let cover = bound.witness.as_ref().expect("a stopped solve's bound has a witness");
    let independence_bound = i64::from(cover.check(graph).unwrap());
    assert_eq!(
        bound.value,
        i64::from(graph.node_count()) - independence_bound,
        "{context}"
    );
}

#[test]
fn the_solver_agrees_with_the_oracle_on_small_graphs() {
    for (graph, context) in small_graphs() {
        assert_eq!(optimum(&graph), oracle_optimum(&graph), "{context}");
    }
}

#[test]
fn a_stopped_solve_has_a_cover_and_a_proven_bound_of_the_input() {
    let mut stopped = 0;
    for (graph, context) in small_graphs() {
        let optimum = oracle_optimum(&graph);
        for nodes in [0, 1, 3] {
            let report = solve(&graph, node_limit(nodes)).unwrap();

            assert_claims_hold(&instance(&graph), &report.outcome, Some(optimum));
            if report.outcome.status() != Status::Optimal {
                stopped += 1;
                assert_witness_proves_bound(&graph, &report, &context);
            }
        }
    }
    assert!(stopped > 20, "{stopped}");
}

#[test]
fn the_solver_agrees_with_the_complement_solver_on_larger_graphs() {
    // The sparse graphs take branches and splits, and the dense ones a clique search.
    for (nodes, edge_percents) in [(40, [10, 15, 30, 60]), (60, [6, 8, 12, 50]), (90, [3, 4, 5, 40])] {
        for edge_percent in edge_percents {
            for seed in 0..5 {
                let graph = gnp(nodes, edge_percent, seed).unwrap();
                let expected = vertex_cover::solve(&graph, Limits::default()).unwrap();

                assert_eq!(
                    Some(optimum(&graph)),
                    proven_optimum(&instance(&graph), &expected.outcome),
                    "{nodes} {edge_percent} {seed}"
                );
            }
        }
    }
}

#[test]
fn the_solver_finds_sets_of_more_than_half_the_residual_nodes() {
    for seed in 0..40 {
        let graph = graph_with_a_half_independent_set(seed);
        let expected = vertex_cover::solve(&graph, Limits::default()).unwrap();

        assert_eq!(
            Some(optimum(&graph)),
            proven_optimum(&instance(&graph), &expected.outcome),
            "{seed}"
        );
    }
}

#[test]
fn overlapping_cliques_bound_the_line_graph_of_the_petersen_graph_exactly() {
    let graph = line_graph_of_petersen();

    let report = solve(&graph, node_limit(0)).unwrap();

    assert_eq!(oracle_optimum(&graph), 10);
    assert_eq!(report.outcome.bound(), Some(10));
    assert!(vertex_cover::bound(&graph).value < 10);
}

#[test]
fn a_node_limit_stops_at_the_same_point_on_every_run() {
    let graph = generalised_petersen(101, 10);

    let first = solve(&graph, node_limit(50)).unwrap();
    let second = solve(&graph, node_limit(50)).unwrap();

    assert_eq!(first.outcome.status(), Status::Feasible);
    assert_eq!(first.statistics.nodes, 50);
    assert_eq!(first.outcome, second.outcome);
    assert_witness_proves_bound(&graph, &first, "node limit 50");
}

#[test]
fn a_zero_time_limit_still_returns_a_cover() {
    let graph = generalised_petersen(101, 10);
    let limits = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };

    let report = solve(&graph, limits).unwrap();

    assert_eq!(report.outcome.status(), Status::Feasible);
    assert_eq!(report.statistics.nodes, 0);
    assert_eq!(instance(&graph).check(report.outcome.solution().unwrap()), Ok(()));
}

#[test]
fn a_component_above_the_limit_is_an_error_and_one_at_it_is_searched() {
    let rungs = MAX_COMPONENT_NODES / 2;
    let largest = generalised_petersen(rungs, 90);

    let report = solve(&largest, node_limit(100)).unwrap();
    let refused = solve(&generalised_petersen(rungs + 1, 90), Limits::default());

    assert_eq!(report.outcome.status(), Status::Feasible);
    assert_eq!(instance(&largest).check(report.outcome.solution().unwrap()), Ok(()));
    assert_eq!(refused, Err(ComponentTooLarge { nodes: 2 * (rungs + 1) }));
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
        let order = shuffled(nodes as usize, salt);
        let (sources, targets): (Vec<u32>, Vec<u32>) = graph
            .edges()
            .iter()
            .map(|&[first, second]| (order[first.index()] as u32, order[second.index()] as u32))
            .unzip();
        let renamed = Graph::from_edges(nodes, &sources, &targets).unwrap();

        prop_assert_eq!(optimum(&renamed), optimum(&graph));
    }
}
