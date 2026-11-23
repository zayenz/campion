//! The solvers `campion_clique::independent_set` and `campion_clique::vertex_cover` against
//! the oracle on generated graphs, under renamed nodes, under node and time limits that
//! span several components, with the bounds and witnesses of stopped solves and of the
//! bounds without a search, and on components above the vertex limit.

use std::time::{Duration, Instant};

use campion_clique::clique_cover::{CoverViolation, DoubleCliqueCover};
use campion_clique::generators::gnp;
use campion_clique::independent_set::{ComponentTooLarge, MAX_COMPONENT_NODES, SetReport};
use campion_clique::{Instance, Problem, Violation, brute_force, independent_set, kernel, vertex_cover};
use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_graph::{Graph, NodeId};
use campion_testkit::{assert_claims_hold, property_config, proven_optimum, shuffled};
use proptest::prelude::*;

type Solver = fn(&Graph, Limits) -> Result<SetReport, ComponentTooLarge>;

const SOLVERS: [(Problem, Solver); 2] = [
    (Problem::MaxIndependentSet, independent_set::solve),
    (Problem::MinVertexCover, vertex_cover::solve),
];

fn optimum(problem: Problem, solver: Solver, graph: &Graph) -> i64 {
    let report = solver(graph, Limits::default()).unwrap();
    proven_optimum(&Instance::new(graph, problem), &report.outcome).unwrap()
}

fn oracle_optimum(problem: Problem, graph: &Graph) -> i64 {
    let instance = Instance::new(graph, problem);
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

/// Returns two disjoint copies of `graph`, the second numbered after the first.
fn two_copies(graph: &Graph) -> Graph {
    let offset = graph.node_count();
    let ends = || {
        graph
            .edges()
            .iter()
            .map(|&[first, second]| (first.index() as u32, second.index() as u32))
    };
    let (sources, targets): (Vec<u32>, Vec<u32>) = ends()
        .chain(ends().map(|(first, second)| (first + offset, second + offset)))
        .unzip();
    Graph::from_edges(2 * offset, &sources, &targets).unwrap()
}

/// Returns the edges of the prism of `rungs` rungs, numbered from `offset`: two cycles of
/// `rungs` nodes, `offset + i` and `offset + rungs + i`, joined node by node.
fn prism_edges(rungs: u32, offset: u32) -> impl Iterator<Item = (u32, u32)> {
    (0..rungs).flat_map(move |node| {
        let next = (node + 1) % rungs;
        [(node, next), (rungs + node, rungs + next), (node, rungs + node)]
            .map(|(first, second)| (offset + first, offset + second))
    })
}

/// The prism of `rungs` rungs, at least 4. It is 3-regular, without triangles or twins, and
/// every node has value 1/2 in the vertex cover relaxation, so the kernel leaves it whole.
fn prism(rungs: u32) -> Graph {
    let (sources, targets): (Vec<u32>, Vec<u32>) = prism_edges(rungs, 0).unzip();
    Graph::from_edges(2 * rungs, &sources, &targets).unwrap()
}

/// A graph that the kernel leaves whole and whose complement takes a search of many nodes.
fn open_graph() -> Graph {
    gnp(60, 15, 0).unwrap()
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

fn time_limit(time: Duration) -> Limits {
    Limits {
        time: Some(time),
        ..Limits::default()
    }
}

#[test]
fn both_solvers_agree_with_the_oracle_on_generated_graphs() {
    for nodes in 1..=16 {
        for edge_percent in [0, 10, 20, 30, 50, 70, 90, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                for (problem, solver) in SOLVERS {
                    assert_eq!(
                        optimum(problem, solver, &graph),
                        oracle_optimum(problem, &graph),
                        "{problem:?} {nodes} {edge_percent} {seed}"
                    );
                }
            }
        }
    }
}

#[test]
fn the_kernel_leaves_the_open_graph_whole() {
    let graph = open_graph();

    let kernel = kernel::reduce(&graph);

    assert_eq!(kernel.graph().node_count(), graph.node_count());
}

#[test]
fn the_kernel_leaves_a_prism_whole() {
    for rungs in [4, 5, 6, 7] {
        let graph = prism(rungs);

        let kernel = kernel::reduce(&graph);

        assert_eq!(kernel.graph().node_count(), graph.node_count(), "{rungs}");
    }
}

#[test]
fn a_node_limit_counts_the_nodes_of_every_component() {
    let one = open_graph();
    let graph = two_copies(&one);
    let per_copy = independent_set::solve(&one, Limits::default())
        .unwrap()
        .statistics
        .nodes;
    let whole = independent_set::solve(&graph, Limits::default()).unwrap();
    assert_eq!(whole.statistics.nodes, 2 * per_copy);
    // The first copy's search finishes, and the second stops part way.
    let limit = per_copy + per_copy / 2;

    for (problem, solver) in SOLVERS {
        let first = solver(&graph, node_limit(limit)).unwrap();
        let second = solver(&graph, node_limit(limit)).unwrap();

        assert_eq!(first.outcome, second.outcome, "{problem:?}");
        assert_eq!(first.statistics.nodes, limit, "{problem:?}");
        assert_eq!(second.statistics.nodes, limit, "{problem:?}");
        assert_eq!(first.outcome.status(), Status::Feasible, "{problem:?}");
        assert_eq!(
            first.outcome.bound(),
            Some(proven_bound(problem, &graph, &first.outcome)),
            "{problem:?}"
        );
        assert_eq!(
            Instance::new(&graph, problem).check(first.outcome.solution().unwrap()),
            Ok(())
        );
    }
}

#[test]
fn a_node_limit_of_the_whole_search_still_proves_the_optimum() {
    let graph = two_copies(&open_graph());
    let unlimited = independent_set::solve(&graph, Limits::default()).unwrap();

    let limited = independent_set::solve(&graph, node_limit(unlimited.statistics.nodes)).unwrap();

    assert_eq!(limited.outcome, unlimited.outcome);
    assert_eq!(limited.outcome.status(), Status::Optimal);
}

#[test]
fn a_zero_limit_stops_before_any_component() {
    let graph = two_copies(&open_graph());
    for limits in [node_limit(0), time_limit(Duration::ZERO)] {
        for (problem, solver) in SOLVERS {
            let report = solver(&graph, limits).unwrap();

            assert_eq!(report.outcome.status(), Status::Feasible, "{problem:?} {limits:?}");
            assert_eq!(report.statistics.nodes, 0);
            assert_eq!(
                Instance::new(&graph, problem).check(report.outcome.solution().unwrap()),
                Ok(())
            );
        }
    }
}

#[test]
fn a_graph_that_the_kernel_decides_is_optimal_under_any_limit() {
    // A tree: a path 0 to 4 with a branch 2-5 and 5-6.
    let graph = Graph::from_edges(7, &[0, 1, 2, 3, 2, 5], &[1, 2, 3, 4, 5, 6]).unwrap();

    for (problem, solver) in SOLVERS {
        let report = solver(&graph, time_limit(Duration::ZERO)).unwrap();

        assert_eq!(
            proven_optimum(&Instance::new(&graph, problem), &report.outcome),
            Some(oracle_optimum(problem, &graph))
        );
    }
}

/// Returns the bound that the witness of a stopped solve of `problem` proves on `graph`.
fn proven_bound(
    problem: Problem,
    graph: &Graph,
    outcome: &Outcome<i64, Vec<NodeId>, Option<DoubleCliqueCover>>,
) -> i64 {
    let Outcome::Feasible { bound: Some(bound), .. } = outcome else {
        panic!("a stopped solve has a bound, not {outcome:?}");
    };
    let cover = bound.witness.as_ref().expect("a stopped solve's bound has a witness");
    let independence_bound = i64::from(cover.check(graph).unwrap());
    match problem {
        Problem::MinVertexCover => i64::from(graph.node_count()) - independence_bound,
        _ => independence_bound,
    }
}

#[test]
fn a_stopped_solve_bounds_the_oracle_optimum_with_a_witness() {
    let mut stopped = 0;
    for nodes in 1..=16 {
        for edge_percent in [10, 20, 30, 50, 70, 90] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                for (problem, solver) in SOLVERS {
                    let report = solver(&graph, node_limit(0)).unwrap();
                    let instance = Instance::new(&graph, problem);

                    assert_claims_hold(&instance, &report.outcome, Some(oracle_optimum(problem, &graph)));
                    if report.outcome.status() == Status::Feasible {
                        stopped += 1;
                        assert_eq!(
                            report.outcome.bound(),
                            Some(proven_bound(problem, &graph, &report.outcome)),
                            "{problem:?} {nodes} {edge_percent} {seed}"
                        );
                    }
                }
            }
        }
    }
    assert!(stopped > 50, "{stopped}");
}

#[test]
fn the_bounds_without_a_search_bound_the_oracle_optimum_with_a_witness() {
    for nodes in 0..=16 {
        for edge_percent in [0, 10, 20, 30, 50, 70, 90, 100] {
            for seed in 0..3 {
                let graph = gnp(nodes, edge_percent, u64::from(nodes * 1000 + edge_percent) + seed).unwrap();
                let context = format!("{nodes} {edge_percent} {seed}");

                let independence = independent_set::bound(&graph);
                let cover = vertex_cover::bound(&graph);

                let proven_independence = i64::from(independence.witness.check(&graph).unwrap());
                assert_eq!(independence.value, proven_independence, "{context}");
                assert!(
                    independence.value >= oracle_optimum(Problem::MaxIndependentSet, &graph),
                    "{context}"
                );
                let proven_cover = i64::from(nodes) - i64::from(cover.witness.check(&graph).unwrap());
                assert_eq!(cover.value, proven_cover, "{context}");
                assert!(
                    cover.value <= oracle_optimum(Problem::MinVertexCover, &graph),
                    "{context}"
                );
            }
        }
    }
}

#[test]
fn a_stopped_solve_takes_the_tighter_bound_of_each_component() {
    // A prism of 5 rungs, without triangles, so that the relaxation proves 5 and a clique
    // partition no less, and a complete graph of 5 nodes, whose relaxation proves 2 and
    // whose clique partition 1.
    let (mut sources, mut targets): (Vec<u32>, Vec<u32>) = prism_edges(5, 0).unzip();
    for first in 10..15 {
        for second in first + 1..15 {
            sources.push(first);
            targets.push(second);
        }
    }
    let graph = Graph::from_edges(15, &sources, &targets).unwrap();

    let report = independent_set::solve(&graph, node_limit(0)).unwrap();

    assert_eq!(report.outcome.bound(), Some(6));
    assert_eq!(proven_bound(Problem::MaxIndependentSet, &graph, &report.outcome), 6);
}

#[test]
fn a_tampered_witness_is_rejected() {
    let graph = prism(5);
    let report = independent_set::solve(&graph, node_limit(0)).unwrap();
    let Outcome::Feasible { bound: Some(bound), .. } = report.outcome else {
        panic!("the kernel leaves a prism whole, so the stopped solve has a bound");
    };
    let cover = bound.witness.unwrap();

    let mut dropped = cover.clone();
    let removed = dropped.cliques.pop().unwrap();
    assert_eq!(
        dropped.check(&graph),
        Err(CoverViolation::Undercovered {
            node: *removed.iter().min().unwrap()
        })
    );

    // Nodes 0 and 2 of the prism are not adjacent.
    let mut widened = cover;
    widened.cliques[0] = vec![NodeId::new(0), NodeId::new(2)];
    assert_eq!(
        widened.check(&graph),
        Err(CoverViolation::NotClique {
            index: 0,
            violation: Violation::NotAdjacent {
                first: NodeId::new(0),
                second: NodeId::new(2)
            }
        })
    );
}

#[test]
fn a_component_above_the_vertex_limit_is_an_error() {
    let rungs = MAX_COMPONENT_NODES / 2 + 1;

    for (_, solver) in SOLVERS {
        assert_eq!(
            solver(&prism(rungs), Limits::default()),
            Err(ComponentTooLarge { nodes: 2 * rungs })
        );
    }
}

#[test]
fn the_vertex_limit_is_checked_before_any_complement() {
    // A small prism first, then a prism whose complement would take over 10⁹ bits.
    let small = 5;
    let large = 50_001;
    let (sources, targets): (Vec<u32>, Vec<u32>) = prism_edges(small, 0).chain(prism_edges(large, 2 * small)).unzip();
    let graph = Graph::from_edges(2 * (small + large), &sources, &targets).unwrap();
    let start = Instant::now();

    let result = independent_set::solve(&graph, Limits::default());

    assert_eq!(result, Err(ComponentTooLarge { nodes: 2 * large }));
    assert!(start.elapsed() < Duration::from_secs(10), "{:?}", start.elapsed());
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

        for (problem, solver) in SOLVERS {
            prop_assert_eq!(optimum(problem, solver, &permuted), optimum(problem, solver, &graph));
        }
    }
}
