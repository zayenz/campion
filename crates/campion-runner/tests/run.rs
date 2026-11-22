//! The runner through its public API, with a stub adapter: the JSON schema of
//! the record, and how files open and fail to open.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{
    Adapter, CostValue, FamilyError, RecordedCost, RunError, RunRecord, SolverInfo, Trace, TracePoint, TracedReport,
    run,
};
use serde_json::{Value, json};

const NOTE_SHA256: &str = "a3bbdff3261ca1df96d2bb91a0a7e3d62a6973a3190e51d85e5545d7bae8a0f5";

/// An adapter that takes any file and answers with a fixed report and trace.
struct Stub<C> {
    solver: SolverInfo,
    digits: u32,
    report: Report<C, Vec<usize>>,
    trace: Option<Trace>,
}

impl<C: RecordedCost> Adapter for Stub<C> {
    type Instance = ();
    type Cost = C;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        self.solver.clone()
    }

    fn read(&self, _format: &str, _bytes: &[u8]) -> Result<(), FamilyError> {
        Ok(())
    }

    fn digits(&self, _instance: &()) -> u32 {
        self.digits
    }

    fn solve(&self, _instance: &(), _limits: Limits) -> Result<Report<C, Vec<usize>>, FamilyError> {
        Ok(self.report.clone())
    }

    fn solve_traced(&self, _instance: &(), _limits: Limits) -> Result<TracedReport<C, Vec<usize>>, FamilyError> {
        Ok((self.report.clone(), self.trace.clone()))
    }
}

fn stub<C>(outcome: Outcome<C, Vec<usize>>) -> Stub<C> {
    Stub {
        solver: SolverInfo {
            id: "stub".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        },
        digits: 0,
        report: Report {
            outcome,
            statistics: Statistics {
                nodes: 12,
                elapsed: Duration::from_millis(1500),
            },
        },
        trace: None,
    }
}

fn infeasible() -> Stub<i64> {
    stub(Outcome::Infeasible)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn recorded<C: RecordedCost>(adapter: &Stub<C>) -> RunRecord<Vec<usize>> {
    run(adapter, &fixture("note.txt"), Limits::default()).unwrap()
}

fn json_of<C: RecordedCost>(adapter: &Stub<C>) -> Value {
    serde_json::to_value(recorded(adapter)).unwrap()
}

/// Writes a copy of the fixture with one bit flipped in its middle.
fn damaged_copy(name: &str) -> PathBuf {
    let mut bytes = fs::read(fixture(name)).unwrap();
    let middle = bytes.len() / 2;
    bytes[middle] ^= 1;
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("damaged-{name}"));
    fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn record_has_the_documented_schema() {
    let mut configuration = BTreeMap::new();
    configuration.insert("branching".to_owned(), "first".to_owned());
    let adapter = Stub {
        solver: SolverInfo {
            id: "stub".to_owned(),
            configuration,
            seed: Some(42),
        },
        digits: 6,
        ..stub(Outcome::Feasible {
            solution: Solution::new(vec![1, 0], 1_750_000_i64).unwrap(),
            lower_bound: Some(1_250_000),
        })
    };
    let limits = Limits {
        time: Some(Duration::from_millis(2500)),
        nodes: Some(100),
    };
    let path = fixture("note.txt");

    let record = run(&adapter, &path, limits).unwrap();

    assert_eq!(
        serde_json::to_value(record).unwrap(),
        json!({
            "schema_version": 1,
            "instance": {
                "path": path.to_str().unwrap(),
                "format": "txt",
                "sha256": NOTE_SHA256,
            },
            "solver": {
                "id": "stub",
                "configuration": { "branching": "first" },
                "seed": 42,
            },
            "limits": { "time_seconds": 2.5, "nodes": 100 },
            "costs": { "type": "i64", "digits": 6 },
            "status": "feasible",
            "solution": { "cost": 1_750_000, "certificate": [1, 0] },
            "lower_bound": 1_250_000,
            "statistics": { "nodes": 12, "elapsed_seconds": 1.5 },
            "trace": null,
        })
    );
}

#[test]
fn missing_values_are_null_and_keep_their_keys() {
    let path = fixture("note.txt");
    let record = run(&infeasible(), &path, Limits::default()).unwrap();

    assert_eq!(
        serde_json::to_value(record).unwrap(),
        json!({
            "schema_version": 1,
            "instance": {
                "path": path.to_str().unwrap(),
                "format": "txt",
                "sha256": NOTE_SHA256,
            },
            "solver": { "id": "stub", "configuration": {}, "seed": null },
            "limits": { "time_seconds": null, "nodes": null },
            "costs": { "type": "i64", "digits": 0 },
            "status": "infeasible",
            "solution": null,
            "lower_bound": null,
            "statistics": { "nodes": 12, "elapsed_seconds": 1.5 },
            "trace": null,
        })
    );
}

#[test]
fn trace_lists_solutions_and_bounds_with_their_times() {
    let point = |elapsed_seconds, cost| TracePoint { elapsed_seconds, cost };
    let adapter = Stub {
        trace: Some(Trace {
            solutions: vec![point(0.5, CostValue::Integer(9)), point(1.25, CostValue::Integer(7))],
            lower_bounds: vec![point(0.25, CostValue::Integer(3)), point(1.5, CostValue::Infinite)],
        }),
        ..stub::<i64>(Outcome::Unknown { lower_bound: None })
    };

    assert_eq!(
        json_of(&adapter)["trace"],
        json!({
            "solutions": [
                { "elapsed_seconds": 0.5, "cost": 9 },
                { "elapsed_seconds": 1.25, "cost": 7 },
            ],
            "lower_bounds": [
                { "elapsed_seconds": 0.25, "cost": 3 },
                { "elapsed_seconds": 1.5, "cost": "inf" },
            ],
        })
    );
}

#[test]
fn unknown_without_a_bound_has_no_solution_or_bound() {
    let record = json_of(&stub::<i64>(Outcome::Unknown { lower_bound: None }));
    assert_eq!(record["status"], "unknown");
    assert_eq!(record["solution"], Value::Null);
    assert_eq!(record["lower_bound"], Value::Null);
}

#[test]
fn optimal_cost_is_its_own_bound() {
    let solution = Solution::new(vec![0], 7_i64).unwrap();
    let record = json_of(&stub(Outcome::Optimal(solution)));
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["lower_bound"], 7);
}

#[test]
fn infinite_bound_is_the_string_inf_in_both_cost_types() {
    let exact = json_of(&stub(Outcome::Unknown {
        lower_bound: Some(i64::MAX),
    }));
    assert_eq!(exact["costs"]["type"], "i64");
    assert_eq!(exact["lower_bound"], "inf");

    let float = json_of(&stub(Outcome::Unknown {
        lower_bound: Some(f64::INFINITY),
    }));
    assert_eq!(float["costs"]["type"], "f64");
    assert_eq!(float["lower_bound"], "inf");
}

#[test]
fn large_i64_cost_is_written_exactly() {
    let cost = i64::MAX - 1;
    let solution = Solution::new(vec![0], cost).unwrap();
    let text = serde_json::to_string(&recorded(&stub(Outcome::Optimal(solution)))).unwrap();
    assert!(text.contains(r#""cost":9223372036854775806,"#), "{text}");
}

#[test]
fn f64_cost_is_a_json_number() {
    let solution = Solution::new(vec![0], 1.75_f64).unwrap();
    let record = json_of(&stub(Outcome::Optimal(solution)));
    assert_eq!(record["costs"], json!({ "type": "f64", "digits": 0 }));
    assert_eq!(record["solution"]["cost"], 1.75);
}

#[test]
#[should_panic(expected = "solver bug: NaN is not a valid cost")]
fn nan_bound_is_a_solver_bug() {
    recorded(&stub::<f64>(Outcome::Unknown {
        lower_bound: Some(f64::NAN),
    }));
}

#[test]
#[should_panic(expected = "solver bug: -inf is not a valid cost")]
fn negative_infinite_bound_is_a_solver_bug() {
    recorded(&stub::<f64>(Outcome::Unknown {
        lower_bound: Some(f64::NEG_INFINITY),
    }));
}

#[test]
fn compressed_copies_share_the_identity_of_the_plain_file() {
    for name in ["note.txt.gz", "note.txt.xz", "note.txt.zst"] {
        let record = run(&infeasible(), &fixture(name), Limits::default()).unwrap();
        assert_eq!(record.instance.format, "txt", "{name}");
        assert_eq!(record.instance.sha256, NOTE_SHA256, "{name}");
    }
}

#[test]
fn every_part_of_a_multi_part_file_is_read() {
    let plain = run(&infeasible(), &fixture("two-parts.txt"), Limits::default()).unwrap();
    for name in ["two-parts.txt.gz", "two-parts.txt.xz", "two-parts.txt.zst"] {
        let record = run(&infeasible(), &fixture(name), Limits::default()).unwrap();
        assert_eq!(record.instance.sha256, plain.instance.sha256, "{name}");
    }
}

#[test]
fn missing_file_cannot_be_opened() {
    let error = run(&infeasible(), &fixture("missing.txt"), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::Open { .. }), "{error:?}");
}

#[test]
fn damaged_files_fail_to_decompress() {
    for name in ["note.txt.gz", "note.txt.xz", "note.txt.zst"] {
        let error = run(&infeasible(), &damaged_copy(name), Limits::default()).unwrap_err();
        assert!(matches!(error, RunError::Decompress { .. }), "{name}: {error:?}");
    }
}

#[test]
fn plain_content_under_a_compression_suffix_fails_to_decompress() {
    for suffix in ["gz", "xz", "zst"] {
        let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("mislabelled.txt.{suffix}"));
        fs::copy(fixture("note.txt"), &path).unwrap();
        let error = run(&infeasible(), &path, Limits::default()).unwrap_err();
        assert!(matches!(error, RunError::Decompress { .. }), "{suffix}: {error:?}");
    }
}

#[test]
fn file_without_an_extension_has_no_format() {
    let error = run(&infeasible(), &fixture("no-extension"), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::UnknownFormat { .. }), "{error:?}");
}
