//! The brute-force solver through `campion-runner`, on a `.pbqp` file with a
//! hand-computed optimum, its compressed copies and a fixture of every other
//! supported format, and the traces that the other adapters record.

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use campion_core::{Limits, Solution, SolutionChecker, Status};
use campion_pbqp::Instance;
use campion_pbqp::exact;
use campion_pbqp::formats::pbqp;
use campion_pbqp::runner::{BruteForce, Exact, Heuristic, ParallelExact, Portfolio, ProvedExact};
use campion_runner::{Adapter, CostValue, RecordedSolution, RunError, RunRecord, run};

const COST: i64 = 1_750_000;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn run_exact(name: &str) -> RunRecord<Vec<usize>> {
    run(&BruteForce::<i64>::default(), &fixture(name), Limits::default()).unwrap()
}

#[test]
fn plain_run_finds_the_known_optimum() {
    let record = run_exact("tiny.pbqp");

    assert_eq!(record.instance.format, "pbqp");
    assert_eq!(record.solver.id, "pbqp.brute_force");
    assert_eq!(record.solver.seed, None);
    assert_eq!(record.costs.cost_type, "i64");
    assert_eq!(record.costs.digits, 6);
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.bound, Some(CostValue::Integer(COST)));
    assert_eq!(record.statistics.nodes, 4);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(COST),
            certificate: vec![1, 1],
        })
    );
}

#[test]
fn checker_accepts_the_certificate() {
    let record = run_exact("tiny.pbqp");
    let instance: Instance<i64> = pbqp::read(&fs::read(fixture("tiny.pbqp")).unwrap()).unwrap();

    let claimed = Solution::new(record.solution.unwrap().certificate, COST).unwrap();

    assert_eq!(instance.check(&claimed), Ok(()));
}

#[test]
fn compressed_copies_give_the_same_result() {
    let plain = run_exact("tiny.pbqp");
    for name in ["tiny.pbqp.gz", "tiny.pbqp.xz", "tiny.pbqp.zst"] {
        let record = run_exact(name);
        assert_eq!(record.instance.format, plain.instance.format, "{name}");
        assert_eq!(record.instance.sha256, plain.instance.sha256, "{name}");
        assert_eq!(record.status, plain.status, "{name}");
        assert_eq!(record.solution, plain.solution, "{name}");
        assert_eq!(record.bound, plain.bound, "{name}");
        assert_eq!(record.statistics.nodes, plain.statistics.nodes, "{name}");
    }
}

#[test]
fn f64_run_records_the_real_cost() {
    let record = run(&BruteForce::<f64>::default(), &fixture("tiny.pbqp"), Limits::default()).unwrap();

    assert_eq!(record.costs.cost_type, "f64");
    assert_eq!(record.costs.digits, 0);
    assert_eq!(record.solution.unwrap().cost, CostValue::Float(1.75));
}

#[test]
fn node_limit_reaches_the_record() {
    let limits = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let record = run(&BruteForce::<i64>::default(), &fixture("tiny.pbqp"), limits).unwrap();

    assert_eq!(record.limits, limits);
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.statistics.nodes, 1);
}

#[test]
fn too_many_assignments_is_an_error_without_a_record() {
    let mut builder = Instance::<i64>::builder();
    for _ in 0..31 {
        builder.add_node(vec![0, 1]).unwrap();
    }
    let instance = builder.build().unwrap();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("too-many-assignments.pbqp");
    let mut file = Vec::new();
    pbqp::write(&instance, &mut file).unwrap();
    fs::write(&path, file).unwrap();

    let error = run(&BruteForce::<i64>::default(), &path, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Solve { .. }), "{error:?}");
    assert!(error.to_string().contains("assignments to enumerate"), "{error}");
}

#[test]
fn heuristic_run_after_an_rn_step_records_its_root_bound() {
    // No reduction applies to the complete graph on four nodes, so RN steps
    // decide it. Each node pays -1 for option 0, which takes the offset to -4,
    // and each edge 3 when its ends agree. Nothing raises c₀ before the first
    // RN step, so the root bound is the offset, below the optimum of 4.
    let mut builder = Instance::<i64>::builder();
    let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![-1, 0]).unwrap()).collect();
    let agree = builder.add_matrix(2, 2, vec![3, 0, 0, 3]).unwrap();
    for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
        builder.add_edge(nodes[first], nodes[second], agree).unwrap();
    }
    let instance = builder.build().unwrap();
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join("k4-negative-unary.pbqp");
    let mut file = Vec::new();
    pbqp::write(&instance, &mut file).unwrap();
    fs::write(&path, file).unwrap();

    let record = run(&Heuristic::<i64>::RN_LLVM, &path, Limits::default()).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert!(record.statistics.nodes > 0);
    assert_eq!(record.bound, Some(CostValue::Integer(-4)));
    assert_traced(&record);
    let trace = record.trace.as_ref().unwrap();
    assert_eq!(trace.bounds.last().map(|point| point.cost), record.bound);
}

#[test]
fn other_formats_are_named_in_the_error() {
    let adapter = BruteForce::<i64>::default();
    let error = adapter.read("hdf5", b"").unwrap_err();
    assert!(error.to_string().contains("'hdf5'"), "{error}");
}

#[test]
fn every_format_solves_and_checks() {
    let adapter = BruteForce::<i64>::default();
    for (name, format) in [
        ("tiny.pbqp", "pbqp"),
        ("tiny.pbqpgraph", "pbqpgraph"),
        ("tiny-papa.json", "json"),
        ("tiny.wcsp", "wcsp"),
        ("tiny.cfn", "cfn"),
        ("tiny.uai", "uai"),
        ("tiny.dat", "dat"),
    ] {
        let record = run(&adapter, &fixture(name), Limits::default()).unwrap();
        assert_eq!(record.instance.format, format, "{name}");
        assert_eq!(record.status, Status::Optimal, "{name}");

        let instance = adapter.read(format, &fs::read(fixture(name)).unwrap()).unwrap();
        let solution = record.solution.unwrap();
        let CostValue::Integer(cost) = solution.cost else {
            panic!("{name}: {:?}", solution.cost);
        };
        let claimed = Solution::new(solution.certificate, cost).unwrap();
        assert_eq!(instance.check(&claimed), Ok(()), "{name}");
    }
}

#[test]
fn brute_force_records_no_trace() {
    assert_eq!(run_exact("tiny.pbqp").trace, None);
}

/// Checks that the record's trace ends with its solution, that the trace's
/// solution costs strictly fall and its bounds rise, and that the times of
/// each list never fall.
fn assert_traced(record: &RunRecord<Vec<usize>>) {
    let trace = record.trace.as_ref().expect("the adapter records a trace");
    let cost = |point: &campion_runner::TracePoint| match point.cost {
        CostValue::Integer(cost) => cost,
        other => panic!("{other:?}"),
    };
    let solutions: Vec<i64> = trace.solutions.iter().map(cost).collect();
    let bounds: Vec<i64> = trace.bounds.iter().map(cost).collect();
    assert!(solutions.is_sorted_by(|a, b| a > b), "{solutions:?}");
    assert!(bounds.is_sorted_by(|a, b| a < b), "{bounds:?}");
    for points in [&trace.solutions, &trace.bounds] {
        assert!(
            points.is_sorted_by(|a, b| a.elapsed_seconds <= b.elapsed_seconds),
            "{points:?}"
        );
    }
    assert_eq!(
        trace.solutions.last().map(|point| point.cost),
        record.solution.as_ref().map(|solution| solution.cost)
    );
}

#[test]
fn exact_and_heuristic_runs_record_their_trace() {
    let path = fixture("tiny.pbqp");
    let limits = Limits::default();
    let two = NonZeroUsize::new(2).unwrap();
    let files = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let proved = ProvedExact::new(Exact::DFS_BAB, files.join("traced.opb"), files.join("traced.pbp"));
    let records = [
        run(&Exact::<i64>::DFS_BAB, &path, limits).unwrap(),
        run(&proved, &path, limits).unwrap(),
        run(&Exact::<i64>::HBFS_WDEG_EDAC, &path, limits).unwrap(),
        run(&ParallelExact::<i64>::phbfs_wdeg_edac(two), &path, limits).unwrap(),
        run(&Portfolio::<i64>::new(exact::Portfolio::default(), two), &path, limits).unwrap(),
        run(&Heuristic::<i64>::RN_LLVM, &path, limits).unwrap(),
        run(&Portfolio::<i64>::primal(NonZeroUsize::new(4).unwrap()), &path, limits).unwrap(),
    ];
    for record in &records {
        assert_eq!(record.status, Status::Optimal, "{}", record.solver.id);
        assert_traced(record);
    }
    let primal = &records[6].solver;
    assert_eq!(primal.id, "pbqp.portfolio_primal");
    assert_eq!(primal.configuration["workers"], exact::Portfolio::primal().to_string());
}
