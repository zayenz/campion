//! The adapters through `campion-runner`, on `p sp` files with hand-computed distances, and
//! on `p ratio` files with hand-computed ratios.
//!
//! In `tiny-sp.dimacs` the first node reaches node 2 directly, and node 3 more cheaply
//! through node 2 and the lighter of two parallel arcs, so its distances are 0, 2, 3 and
//! infinity, which sum to 5. From node 3, the zero arc back to the first node gives 0, 2,
//! 0 and infinity, which sum to 2. In `negative-sp.dimacs` the distances are 0, −1, 1 and
//! infinity, which sum to 0, and `negative-cycle-sp.dimacs` has a negative cycle.
//!
//! `dag-sp.dimacs` has no cycle. Its shortest distances are 0, −1, 1, 0 and infinity,
//! which sum to 0, and its longest lengths 0, 5, 1, 6 and none, which sum to 12. The
//! other files have cycles, so they have no topological order.
//!
//! Between every pair of nodes of `negative-sp.dimacs`, the distances are, row by row,
//! 0, −1, 1, ∞; ∞, 0, ∞, ∞; ∞, −2, 0, ∞; and 1, 0, 2, 0, whose finite entries sum to 1.
//!
//! In `tiny-sp.dimacs` the shortest path from the first node to node 3 takes edges 0 and
//! 3, counting from zero, at distance 3, and node 4 is unreachable.
//!
//! Its simple paths from the first node to node 3 take edges 0 and 3 at length 3, edges 0
//! and 2 at length 5, and edge 1 at length 9, which sum to 17.
//!
//! The least mean cycle of `tiny-sp.dimacs` takes edges 0, 3 and 4, of weight 3 over three
//! arcs, and that of `negative-cycle-sp.dimacs` edges 1 and 2, of weight −1 over two.
//!
//! The least ratio cycle of `tiny-ratio.dimacs` takes edges 0 and 1, of weight 2 over time
//! 3, `zero-time-ratio.dimacs` has a cycle of zero total time, and `dag-ratio.dimacs` none.

use std::path::{Path, PathBuf};

use campion_core::{Limits, Status};
use campion_graph::formats::sp;
use campion_graph::{Digraph, NodeId};
use campion_path_search::runner::{
    AStar, BellmanFord, Bidirectional, BruteForce, ContractionHierarchy, DagPaths, Dijkstra, FloydWarshall, Johnson,
    MinMeanCycle, MinRatioCycle, Yen,
};
use campion_runner::{Adapter, CostValue, RecordedSolution, run};

const BYTES: &[u8] = include_bytes!("fixtures/tiny-sp.dimacs");

fn fixture() -> PathBuf {
    named_fixture("tiny-sp")
}

fn named_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("tests/fixtures/{name}.dimacs"))
}

fn solution<const N: usize>(distances: [Option<i64>; N], cost: i64) -> Option<RecordedSolution<Vec<CostValue>>> {
    let certificate = distances
        .into_iter()
        .map(|distance| distance.map_or(CostValue::Infinite, |distance| CostValue::Integer(distance.into())))
        .collect();
    Some(RecordedSolution {
        cost: CostValue::Integer(cost.into()),
        certificate,
    })
}

#[test]
fn every_adapter_finds_the_known_distances() {
    let dijkstra = run(&Dijkstra::default(), &fixture(), Limits::default()).unwrap();
    let bellman_ford = run(&BellmanFord::default(), &fixture(), Limits::default()).unwrap();
    let brute_force = run(&BruteForce::default(), &fixture(), Limits::default()).unwrap();

    for (record, id) in [
        (&dijkstra, "path-search.dijkstra"),
        (&bellman_ford, "path-search.bellman_ford"),
        (&brute_force, "path-search.brute_force"),
    ] {
        assert_eq!(record.solver.id, id);
        assert_eq!(record.solver.configuration["source"], "1");
        assert_eq!(record.costs.digits, 0);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.bound, Some(CostValue::Integer(5)));
        assert_eq!(record.statistics.nodes, 0);
        assert_eq!(record.solution, solution([Some(0), Some(2), Some(3), None], 5));
    }
}

#[test]
fn the_source_counts_from_one_in_the_configuration() {
    let source = NodeId::new(2);
    let dijkstra = run(&Dijkstra { source }, &fixture(), Limits::default()).unwrap();
    let bellman_ford = run(&BellmanFord { source }, &fixture(), Limits::default()).unwrap();
    let brute_force = run(&BruteForce { source }, &fixture(), Limits::default()).unwrap();

    for record in [dijkstra, bellman_ford, brute_force] {
        assert_eq!(record.solver.configuration["source"], "3");
        assert_eq!(record.solution, solution([Some(0), Some(2), Some(0), None], 2));
    }
}

#[test]
fn reading_ignores_the_format() {
    let expected = sp::read(BYTES).unwrap();
    for format in ["dimacs", "sp", "txt"] {
        assert_eq!(Dijkstra::default().read(format, BYTES).unwrap(), expected);
        assert_eq!(BellmanFord::default().read(format, BYTES).unwrap(), expected);
        assert_eq!(BruteForce::default().read(format, BYTES).unwrap(), expected);
    }
}

#[test]
fn bellman_ford_and_the_oracle_take_negative_weights_that_dijkstra_refuses() {
    let path = named_fixture("negative-sp");
    let bellman_ford = run(&BellmanFord::default(), &path, Limits::default()).unwrap();
    let brute_force = run(&BruteForce::default(), &path, Limits::default()).unwrap();

    for record in [bellman_ford, brute_force] {
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.solution, solution([Some(0), Some(-1), Some(1), None], 0));
    }
    let refused = run(&Dijkstra::default(), &path, Limits::default()).unwrap_err();
    assert!(
        refused.to_string().ends_with("edge 2 has a negative weight"),
        "{refused}"
    );
}

#[test]
fn a_negative_cycle_is_infeasible() {
    let path = named_fixture("negative-cycle-sp");
    let bellman_ford = run(&BellmanFord::default(), &path, Limits::default()).unwrap();
    let brute_force = run(&BruteForce::default(), &path, Limits::default()).unwrap();

    for record in [bellman_ford, brute_force] {
        assert_eq!(record.status, Status::Infeasible);
        assert_eq!(record.solution, None);
        assert_eq!(record.bound, None);
    }
}

#[test]
fn dag_paths_find_shortest_and_longest_paths() {
    let path = named_fixture("dag-sp");
    let shortest = run(&DagPaths::default(), &path, Limits::default()).unwrap();
    let longest = DagPaths {
        longest: true,
        ..DagPaths::default()
    };
    let longest = run(&longest, &path, Limits::default()).unwrap();

    assert_eq!(shortest.solver.id, "path-search.dag_paths");
    assert_eq!(shortest.solver.configuration["mode"], "shortest");
    assert_eq!(shortest.status, Status::Optimal);
    assert_eq!(
        shortest.solution,
        solution([Some(0), Some(-1), Some(1), Some(0), None], 0)
    );
    assert_eq!(longest.solver.id, "path-search.dag_paths");
    assert_eq!(longest.solver.configuration["mode"], "longest");
    assert_eq!(longest.solver.configuration["source"], "1");
    assert_eq!(longest.status, Status::Optimal);
    assert_eq!(
        longest.solution,
        solution([Some(0), Some(5), Some(1), Some(6), None], 12)
    );
}

#[test]
fn dag_paths_agree_with_bellman_ford_from_another_source() {
    let path = named_fixture("dag-sp");
    let source = NodeId::new(4);
    let shortest = run(&DagPaths { source, longest: false }, &path, Limits::default()).unwrap();
    let bellman_ford = run(&BellmanFord { source }, &path, Limits::default()).unwrap();

    assert_eq!(shortest.solver.configuration["source"], "5");
    assert_eq!(shortest.solution, bellman_ford.solution);
}

#[test]
fn a_cycle_is_infeasible_for_dag_paths() {
    for (name, longest) in [("tiny-sp", false), ("tiny-sp", true), ("negative-cycle-sp", false)] {
        let adapter = DagPaths {
            longest,
            ..DagPaths::default()
        };
        let record = run(&adapter, &named_fixture(name), Limits::default()).unwrap();

        assert_eq!(record.status, Status::Infeasible, "{name}");
        assert_eq!(record.solution, None);
    }
}

#[test]
fn all_pairs_adapters_find_the_distance_matrix() {
    let path = named_fixture("negative-sp");
    let floyd_warshall = run(&FloydWarshall, &path, Limits::default()).unwrap();
    let johnson = run(&Johnson, &path, Limits::default()).unwrap();

    for (record, id) in [
        (floyd_warshall, "path-search.floyd_warshall"),
        (johnson, "path-search.johnson"),
    ] {
        assert_eq!(record.solver.id, id);
        assert!(record.solver.configuration.is_empty());
        assert_eq!(record.status, Status::Optimal);
        #[rustfmt::skip]
        let expected = [
            Some(0), Some(-1), Some(1), None,
            None, Some(0), None, None,
            None, Some(-2), Some(0), None,
            Some(1), Some(0), Some(2), Some(0),
        ];
        assert_eq!(record.solution, solution(expected, 1), "{id}");
    }
}

#[test]
fn a_negative_cycle_is_infeasible_for_all_pairs() {
    let path = named_fixture("negative-cycle-sp");
    for record in [
        run(&FloydWarshall, &path, Limits::default()).unwrap(),
        run(&Johnson, &path, Limits::default()).unwrap(),
    ] {
        assert_eq!(record.status, Status::Infeasible);
        assert_eq!(record.solution, None);
    }
}

#[test]
fn the_hierarchy_finds_a_path_to_a_given_target() {
    let adapter = ContractionHierarchy {
        target: Some(NodeId::new(2)),
        ..ContractionHierarchy::default()
    };

    let record = run(&adapter, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "path-search.contraction_hierarchy");
    assert_eq!(record.solver.configuration["source"], "1");
    assert_eq!(record.solver.configuration["target"], "3");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(3),
            certificate: vec![0, 3],
        })
    );
}

#[test]
fn an_unreachable_default_target_is_infeasible_for_the_hierarchy() {
    let record = run(&ContractionHierarchy::default(), &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["source"], "1");
    assert_eq!(record.solver.configuration["target"], "last");
    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn the_hierarchy_refuses_a_negative_weight_and_an_unknown_target() {
    let negative = run(
        &ContractionHierarchy::default(),
        &named_fixture("negative-sp"),
        Limits::default(),
    )
    .unwrap_err();
    assert!(
        negative.to_string().ends_with("edge 2 has a negative weight"),
        "{negative}"
    );

    let adapter = ContractionHierarchy {
        target: Some(NodeId::new(8)),
        ..ContractionHierarchy::default()
    };
    let unknown = run(&adapter, &fixture(), Limits::default()).unwrap_err();
    assert!(
        unknown.to_string().ends_with("the graph has 4 nodes and no node 8"),
        "{unknown}"
    );
}

#[test]
fn astar_and_bidirectional_find_a_path_to_a_given_target() {
    let target = Some(NodeId::new(2));
    let astar = run(
        &AStar {
            target,
            ..AStar::default()
        },
        &fixture(),
        Limits::default(),
    )
    .unwrap();
    let bidirectional = run(
        &Bidirectional {
            target,
            ..Bidirectional::default()
        },
        &fixture(),
        Limits::default(),
    )
    .unwrap();

    assert_eq!(astar.solver.id, "path-search.astar");
    assert_eq!(astar.solver.configuration["heuristic"], "zero");
    assert_eq!(bidirectional.solver.id, "path-search.bidirectional");
    let path = Some(RecordedSolution {
        cost: CostValue::Integer(3),
        certificate: vec![0, 3],
    });
    for record in [astar, bidirectional] {
        assert_eq!(record.solver.configuration["source"], "1");
        assert_eq!(record.solver.configuration["target"], "3");
        assert_eq!(record.costs.digits, 0);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.solution, path);
    }
}

#[test]
fn an_unreachable_default_target_is_infeasible_for_astar_and_bidirectional() {
    let astar = run(&AStar::default(), &fixture(), Limits::default()).unwrap();
    let bidirectional = run(&Bidirectional::default(), &fixture(), Limits::default()).unwrap();

    for record in [astar, bidirectional] {
        assert_eq!(record.solver.configuration["target"], "last");
        assert_eq!(record.status, Status::Infeasible);
        assert_eq!(record.solution, None);
    }
}

#[test]
fn yen_lists_the_simple_paths_to_a_given_target_by_length() {
    let yen = Yen {
        target: Some(NodeId::new(2)),
        ..Yen::default()
    };
    let record = run(&yen, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "path-search.yen");
    assert_eq!(record.solver.configuration["source"], "1");
    assert_eq!(record.solver.configuration["target"], "3");
    assert_eq!(record.solver.configuration["k"], "10");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(17),
            certificate: vec![2, 0, 3, 2, 0, 2, 1, 1],
        })
    );

    let fewer = run(&Yen { k: 1, ..yen }, &fixture(), Limits::default()).unwrap();
    assert_eq!(
        fewer.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(3),
            certificate: vec![2, 0, 3],
        })
    );
}

#[test]
fn yen_finds_the_unreachable_default_target_infeasible() {
    let record = run(&Yen::default(), &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["target"], "last");
    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn the_min_mean_cycle_records_the_mean_to_six_digits() {
    for (name, cost, certificate) in [
        ("tiny-sp", 1_000_000, vec![0, 3, 4]),
        ("negative-cycle-sp", -500_000, vec![1, 2]),
    ] {
        let record = run(&MinMeanCycle, &named_fixture(name), Limits::default()).unwrap();

        assert_eq!(record.solver.id, "path-search.min_mean_cycle");
        assert!(record.solver.configuration.is_empty());
        assert_eq!(record.costs.digits, 6);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(
            record.solution,
            Some(RecordedSolution {
                cost: CostValue::Integer(cost),
                certificate
            }),
            "{name}"
        );
    }
}

#[test]
fn a_digraph_with_no_cycle_has_no_min_mean_cycle() {
    let record = run(&MinMeanCycle, &named_fixture("dag-sp"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

/// A cycle through `nodes` nodes whose first arc has weight `weight` and the rest zero.
fn cycle_file(nodes: u32, weight: i64) -> sp::WeightedDigraph {
    let sources: Vec<u32> = (0..nodes).collect();
    let targets: Vec<u32> = (0..nodes).map(|node| (node + 1) % nodes).collect();
    let mut weights = vec![0; nodes as usize];
    weights[0] = weight;
    sp::WeightedDigraph {
        graph: Digraph::from_edges(nodes, &sources, &targets).unwrap(),
        weights,
    }
}

#[test]
fn a_mean_exactly_halfway_rounds_to_even() {
    // 1 / 128 is 0.0078125 and 3 / 128 is 0.0234375, so their seventh digit is a 5.
    for (weight, cost) in [(1, 7812), (3, 23438), (-1, -7812), (-3, -23438)] {
        let file = cycle_file(128, weight);
        let report = MinMeanCycle.solve(&file, Limits::default()).unwrap();

        assert_eq!(MinMeanCycle.digits(&file), 6);
        assert_eq!(
            report.outcome.solution().map(|solution| solution.cost()),
            Some(cost),
            "{weight}"
        );
    }
}

#[test]
fn a_mean_too_large_for_six_digits_cannot_be_solved() {
    let error = MinMeanCycle
        .solve(&cycle_file(1, 1 << 59), Limits::default())
        .unwrap_err();

    assert_eq!(
        error.to_string(),
        "the mean, scaled to six decimal digits, overflows i64"
    );
}

#[test]
fn the_min_ratio_cycle_records_the_ratio_to_six_digits() {
    let record = run(&MinRatioCycle, &named_fixture("tiny-ratio"), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "path-search.min_ratio_cycle");
    assert!(record.solver.configuration.is_empty());
    assert_eq!(record.costs.digits, 6);
    assert_eq!(record.status, Status::Optimal);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(666_667));
    let mut edges = solution.certificate;
    edges.sort_unstable();
    assert_eq!(edges, [0, 1]);
}

#[test]
fn a_digraph_with_no_cycle_has_no_min_ratio_cycle() {
    let record = run(&MinRatioCycle, &named_fixture("dag-ratio"), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Infeasible);
    assert_eq!(record.solution, None);
}

#[test]
fn a_cycle_of_zero_total_time_cannot_be_solved() {
    let error = run(&MinRatioCycle, &named_fixture("zero-time-ratio"), Limits::default()).unwrap_err();

    assert!(
        error
            .to_string()
            .ends_with("a cycle of 2 edges through node 1 takes zero total time"),
        "{error}"
    );
}
