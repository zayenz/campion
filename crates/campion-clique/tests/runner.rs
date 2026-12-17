//! The adapter through `campion-runner`, on graph files with hand-checked optima.
//!
//! `two-triangles.dimacs` holds the triangles 1, 2, 3 and 4, 5, 6 of the file, joined by
//! the edge 3-4, with a self-loop and a parallel edge with a cost. Counting nodes from zero,
//! the largest cliques are 0, 1, 2 and 3, 4, 5, the first of them 0, 1, 2. The first
//! largest independent set is 0, 3 and the first smallest vertex cover 0, 1, 3, 4.
//! `two-triangles.col` and `two-triangles.gr` hold the same graph with `p col` and `p td`
//! lines.

use std::path::{Path, PathBuf};

use campion_clique::Problem;
use campion_clique::runner::{BranchAndReduce, BruteForce, MaxClique, MaxIndependentSet, MinVertexCover};
use campion_core::{Limits, Status};
use campion_runner::{Adapter, CostValue, RecordedSolution, run};

fn fixture() -> PathBuf {
    fixture_named("two-triangles.dimacs")
}

fn fixture_named(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn solution(nodes: &[usize]) -> Option<RecordedSolution<Vec<usize>>> {
    Some(RecordedSolution {
        cost: CostValue::Integer(nodes.len() as i128),
        certificate: nodes.to_vec(),
    })
}

#[test]
fn brute_force_solves_each_problem() {
    let cases = [
        (Problem::MaxClique, "max-clique", vec![0, 1, 2]),
        (Problem::MaxIndependentSet, "max-independent-set", vec![0, 3]),
        (Problem::MinVertexCover, "min-vertex-cover", vec![0, 1, 3, 4]),
    ];
    for (problem, name, nodes) in cases {
        let record = run(&BruteForce { problem }, &fixture(), Limits::default()).unwrap();

        assert_eq!(record.solver.id, "clique.brute_force");
        assert_eq!(record.solver.configuration["problem"], name);
        assert_eq!(record.status, Status::Optimal);
        assert_eq!(record.solution, solution(&nodes));
        assert_eq!(record.statistics.nodes, 1 << 6);
    }
}

#[test]
fn brute_force_honours_a_node_limit() {
    let limits = Limits {
        nodes: Some(2),
        ..Limits::default()
    };

    let record = run(&BruteForce::default(), &fixture(), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution, solution(&[0]));
    assert_eq!(record.bound, None);
}

#[test]
fn max_clique_finds_a_largest_clique() {
    let record = run(&MaxClique, &fixture(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clique.max_clique");
    assert_eq!(record.solver.configuration["problem"], "max-clique");
    assert_eq!(record.status, Status::Optimal);
    let triangles = [solution(&[0, 1, 2]), solution(&[3, 4, 5])];
    assert!(triangles.contains(&record.solution), "{:?}", record.solution);
}

#[test]
fn the_kernel_solvers_find_a_largest_independent_set_and_a_smallest_cover() {
    let independent = run(&MaxIndependentSet, &fixture(), Limits::default()).unwrap();
    let cover = run(&MinVertexCover, &fixture(), Limits::default()).unwrap();

    assert_eq!(independent.solver.id, "clique.max_independent_set");
    assert_eq!(independent.solver.configuration["problem"], "max-independent-set");
    assert_eq!(independent.status, Status::Optimal);
    assert_eq!(independent.solution, solution(&[0, 3]));
    assert_eq!(cover.solver.id, "clique.min_vertex_cover");
    assert_eq!(cover.solver.configuration["problem"], "min-vertex-cover");
    assert_eq!(cover.status, Status::Optimal);
    assert_eq!(cover.solution, solution(&[1, 2, 4, 5]));
}

#[test]
fn a_stopped_kernel_solver_records_its_bound_and_witness() {
    // The kernel leaves the Petersen graph whole. It has a perfect matching and no
    // triangle, so its independent sets have at most 5 of its 10 nodes.
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let independent = run(&MaxIndependentSet, &fixture_named("petersen.dimacs"), limits).unwrap();
    let cover = run(&MinVertexCover, &fixture_named("petersen.dimacs"), limits).unwrap();

    for (record, bound) in [(&independent, 5), (&cover, 5)] {
        assert_eq!(record.status, Status::Feasible);
        assert_eq!(record.bound, Some(CostValue::Integer(bound)));
        let cliques = record
            .witness
            .clone()
            .flatten()
            .expect("a stopped solve records a witness");
        let covered = cliques.iter().flatten().count();
        assert!(covered >= 2 * 10, "{cliques:?}");
    }
}

#[test]
fn branch_and_reduce_records_a_smallest_cover_and_a_stopped_solve_its_witness() {
    let finished = run(&BranchAndReduce, &fixture(), Limits::default()).unwrap();
    // The edges of two disjoint 5-cycles cover the Petersen graph twice. Each cycle holds at
    // most 2 nodes of an independent set, so a vertex cover has at least 6 of the 10 nodes.
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let stopped = run(&BranchAndReduce, &fixture_named("petersen.dimacs"), limits).unwrap();

    assert_eq!(finished.solver.id, "clique.branch_and_reduce");
    assert_eq!(finished.solver.configuration["problem"], "min-vertex-cover");
    assert_eq!(finished.status, Status::Optimal);
    assert_eq!(finished.solution.unwrap().cost, CostValue::Integer(4));
    assert_eq!(stopped.status, Status::Feasible);
    assert_eq!(stopped.bound, Some(CostValue::Integer(6)));
    assert!(stopped.witness.flatten().is_some());
}

#[test]
fn a_stopped_max_clique_records_its_colouring_bound() {
    // The Petersen graph has no triangle and needs three colours.
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };

    let record = run(&MaxClique, &fixture_named("petersen.dimacs"), limits).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, Some(CostValue::Integer(3)));
    let colours = record.witness.flatten().expect("a stopped solve records a witness");
    assert_eq!(colours.len(), 10);
    assert!(colours.iter().all(|&colour| colour < 3), "{colours:?}");
}

#[test]
fn brute_force_defaults_to_maximum_clique() {
    assert_eq!(BruteForce::default().solver().configuration["problem"], "max-clique");
}

#[test]
fn col_and_vertex_cover_files_read_by_their_p_line() {
    let expected = run(&BruteForce::default(), &fixture(), Limits::default()).unwrap();
    for name in ["two-triangles.col", "two-triangles.gr"] {
        let record = run(&BruteForce::default(), &fixture_named(name), Limits::default()).unwrap();

        assert_eq!(record.status, Status::Optimal, "{name}");
        assert_eq!(record.solution, expected.solution, "{name}");
    }
}
