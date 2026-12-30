//! The brute-force solver through `campion-runner`, on a `.pbqp` file with a
//! hand-computed optimum, its compressed copies and a fixture of every other
//! supported format, and the traces that the other adapters record.

use std::fs;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use campion_core::{Limits, Solution, SolutionChecker, Status};
use campion_pbqp::Instance;
use campion_pbqp::exact::{self, Certificate, Config, Rejection};
use campion_pbqp::formats::pbqp;
use campion_pbqp::runner::{BruteForce, Exact, Heuristic, ParallelExact, Portfolio, ProvedExact, RootWitness};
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
    assert_eq!(record.bound, Some(CostValue::Integer(COST.into())));
    assert_eq!(record.statistics.nodes, 4);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(COST.into()),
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

/// Writes the complete graph on four nodes, to which no reduction applies,
/// and returns its path. Each node pays -1 for option 0, which takes the
/// offset to -4, and each edge 3 when its ends agree. Nothing raises c₀ at
/// the root, so the root bound is the offset, below the optimum of 4. The
/// file is written once, since tests that run in parallel read it.
fn k4_negative_unary() -> PathBuf {
    static PATH: OnceLock<PathBuf> = OnceLock::new();
    PATH.get_or_init(write_k4_negative_unary).clone()
}

fn write_k4_negative_unary() -> PathBuf {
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
    path
}

#[test]
fn heuristic_run_after_an_rn_step_records_its_root_bound() {
    let record = run(&Heuristic::<i64>::RN_LLVM, &k4_negative_unary(), Limits::default()).unwrap();

    assert_eq!(record.status, Status::Feasible);
    assert!(record.statistics.nodes > 0);
    assert_eq!(record.bound, Some(CostValue::Integer(-4)));
    assert_traced(&record);
    let trace = record.trace.as_ref().unwrap();
    assert_eq!(trace.bounds.last().map(|point| point.cost.clone()), record.bound);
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
        ("tiny.h5", "h5"),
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
        let cost = i64::try_from(cost).unwrap();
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
fn assert_traced<W>(record: &RunRecord<Vec<usize>, W>) {
    let trace = record.trace.as_ref().expect("the adapter records a trace");
    let cost = |point: &campion_runner::TracePoint| match point.cost {
        CostValue::Integer(cost) => cost,
        ref other => panic!("{other:?}"),
    };
    let solutions: Vec<i128> = trace.solutions.iter().map(cost).collect();
    let bounds: Vec<i128> = trace.bounds.iter().map(cost).collect();
    assert!(solutions.is_sorted_by(|a, b| a > b), "{solutions:?}");
    assert!(bounds.is_sorted_by(|a, b| a < b), "{bounds:?}");
    for points in [&trace.solutions, &trace.bounds] {
        assert!(
            points.is_sorted_by(|a, b| a.elapsed_seconds <= b.elapsed_seconds),
            "{points:?}"
        );
    }
    assert_eq!(
        trace.solutions.last().map(|point| point.cost.clone()),
        record.solution.as_ref().map(|solution| solution.cost.clone())
    );
}

#[test]
fn exact_and_heuristic_runs_record_their_trace() {
    let path = fixture("tiny.pbqp");
    let limits = Limits::default();
    let two = NonZeroUsize::new(2).unwrap();
    let files = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let proved = ProvedExact::new(
        Exact::<i64>::new(Config::DFS_BAB),
        files.join("traced.opb"),
        files.join("traced.pbp"),
    );
    let exact = [
        run(&Exact::<i64>::new(Config::DFS_BAB), &path, limits).unwrap(),
        run(&proved, &path, limits).unwrap(),
        run(&Exact::<i64>::new(Config::HBFS_WDEG_EDAC), &path, limits).unwrap(),
        run(&ParallelExact::<i64>::new(Config::PHBFS_WDEG_EDAC, two), &path, limits).unwrap(),
        run(&Portfolio::<i64>::new(exact::Portfolio::default(), two), &path, limits).unwrap(),
        run(&Portfolio::<i64>::primal(NonZeroUsize::new(4).unwrap()), &path, limits).unwrap(),
    ];
    for record in &exact {
        assert_eq!(record.status, Status::Optimal, "{}", record.solver.id);
        assert_traced(record);
    }
    let heuristic = run(&Heuristic::<i64>::RN_LLVM, &path, limits).unwrap();
    assert_eq!(heuristic.status, Status::Optimal);
    assert_traced(&heuristic);
    let primal = &exact[5].solver;
    assert_eq!(primal.id, "pbqp.portfolio_primal");
    assert_eq!(primal.configuration["workers"], exact::Portfolio::primal().to_string());
}

#[test]
fn an_exact_run_records_the_root_bound_that_its_witness_proves() {
    let path = k4_negative_unary();
    let files = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let proved = ProvedExact::new(
        Exact::<i64>::new(Config::DFS_BAB),
        files.join("witness.opb"),
        files.join("witness.pbp"),
    );
    let records = [
        run(&Exact::<i64>::new(Config::DFS_BAB), &path, Limits::default()).unwrap(),
        run(&proved, &path, Limits::default()).unwrap(),
    ];
    for record in records {
        // Search raised the bound to the optimum, beyond the root's.
        assert_eq!(record.status, Status::Optimal, "{}", record.solver.id);
        assert_eq!(record.bound, Some(CostValue::Integer(4)), "{}", record.solver.id);
        let witness = record
            .witness
            .clone()
            .flatten()
            .expect("a stable root has a certificate");
        assert_eq!(witness.root_bound, CostValue::Integer(-4), "{}", record.solver.id);
        let json = serde_json::to_value(&record).unwrap();
        assert_eq!(
            json["witness"],
            serde_json::json!({ "root_bound": -4 }),
            "{}",
            record.solver.id
        );
    }

    let heuristic = run(&Heuristic::<i64>::RN_LLVM, &path, Limits::default()).unwrap();
    assert_eq!(
        serde_json::to_value(&heuristic).unwrap()["witness"],
        serde_json::Value::Null
    );
}

/// Returns the certificate that the JSON of `record` keeps, read back.
fn stored_certificate<A: serde::Serialize>(record: &RunRecord<A, Option<RootWitness>>) -> serde_json::Value {
    serde_json::to_value(record).unwrap()["witness"]["certificate"].clone()
}

#[test]
fn an_exact_run_that_records_its_certificate_keeps_one_that_checks_against_the_instance() {
    let path = k4_negative_unary();
    let instance = pbqp::read::<i64>(&fs::read(&path).unwrap()).unwrap();
    let files = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let threads = NonZeroUsize::new(2).unwrap();
    let records = [
        run(
            &Exact::<i64>::new(Config::DFS_BAB).record_certificate(true),
            &path,
            Limits::default(),
        )
        .unwrap(),
        run(
            &ProvedExact::new(
                Exact::<i64>::new(Config::DFS_BAB).record_certificate(true),
                files.join("stored.opb"),
                files.join("stored.pbp"),
            ),
            &path,
            Limits::default(),
        )
        .unwrap(),
        run(
            &ParallelExact::<i64>::new(Config::PHBFS_WDEG_EDAC, threads).record_certificate(true),
            &path,
            Limits::default(),
        )
        .unwrap(),
        run(
            &Portfolio::<i64>::new(exact::Portfolio::default(), threads).record_certificate(true),
            &path,
            Limits::default(),
        )
        .unwrap(),
    ];
    for record in records {
        let id = record.solver.id.clone();
        assert_eq!(record.solver.configuration["record_certificate"], "true", "{id}");
        let root_bound = record.witness.as_ref().unwrap().as_ref().unwrap().root_bound.clone();
        let certificate: Certificate = serde_json::from_value(stored_certificate(&record)).unwrap();
        assert_eq!(certificate.check(&instance), Ok(()), "{id}");
        assert_eq!(
            CostValue::Integer((certificate.bound() + instance.offset()).into()),
            root_bound,
            "{id}"
        );
    }
}

#[test]
fn an_exact_run_keeps_no_certificate_by_default() {
    let record = run(
        &Exact::<i64>::new(Config::DFS_BAB).record_certificate(false),
        &k4_negative_unary(),
        Limits::default(),
    )
    .unwrap();

    assert!(!record.solver.configuration.contains_key("record_certificate"));
    assert_eq!(record.witness.flatten().unwrap().certificate, None);
}

#[test]
fn a_tampered_stored_certificate_is_rejected() {
    let path = k4_negative_unary();
    let instance = pbqp::read::<i64>(&fs::read(&path).unwrap()).unwrap();
    let record = run(
        &Exact::<i64>::new(Config::DFS_BAB).record_certificate(true),
        &path,
        Limits::default(),
    )
    .unwrap();
    let stored = stored_certificate(&record);
    let check = |stored: serde_json::Value| serde_json::from_value::<Certificate>(stored).unwrap().check(&instance);

    let mut raised = stored.clone();
    raised["bound"] = (raised["bound"].as_i64().unwrap() + 1).into();
    assert_eq!(check(raised), Err(Rejection::Bound));

    let mut shifted = stored.clone();
    shifted["projected"][0] = (shifted["projected"][0].as_i64().unwrap() + 1).into();
    shifted["bound"] = (shifted["bound"].as_i64().unwrap() + 1).into();
    assert!(check(shifted).is_err());

    let mut truncated = stored;
    truncated["domains"][0].as_array_mut().unwrap().pop();
    assert_eq!(check(truncated), Err(Rejection::Shape));
}
