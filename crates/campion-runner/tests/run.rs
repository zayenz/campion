//! The runner through its public API, with a stub adapter: the JSON schema of
//! the record, and how files open and fail to open.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use campion_core::{Bound, Cost, Direction, HeapLex, Lex, Limits, Outcome, Report, Solution, Statistics, StopReason};
use campion_runner::{
    Adapter, CostRole, CostValue, Evidence, FamilyError, RecordedCost, RefusalRecord, RunError, RunRecord, Solved,
    SolverInfo, Trace, TracePoint, open, run,
};
use serde::Serialize;
use serde_json::{Value, json};

const NOTE_SHA256: &str = "a3bbdff3261ca1df96d2bb91a0a7e3d62a6973a3190e51d85e5545d7bae8a0f5";

/// An adapter that takes any file and answers with a fixed direction, cost
/// role, report, trace, stop reason and evidence, or refuses every node limit
/// or every solve.
struct Stub<C, W = ()> {
    solver: SolverInfo,
    direction: Direction,
    cost_role: CostRole,
    digits: u32,
    report: Report<C, Vec<usize>, W>,
    trace: Option<Trace>,
    stop: Option<StopReason>,
    evidence: Option<Evidence>,
    refuses_node_limits: bool,
    refuses_to_solve: bool,
}

impl<C: RecordedCost, W: Serialize + Clone> Adapter for Stub<C, W> {
    type Instance = ();
    type Cost = C;
    type Assignment = Vec<usize>;
    type Witness = W;

    fn direction(&self) -> Direction {
        self.direction
    }

    fn cost_role(&self) -> CostRole {
        self.cost_role
    }

    fn solver(&self) -> SolverInfo {
        self.solver.clone()
    }

    fn read(&self, _format: &str, _bytes: &[u8]) -> Result<(), FamilyError> {
        Ok(())
    }

    fn digits(&self, _instance: &()) -> u32 {
        self.digits
    }

    fn check_limits(&self, limits: Limits) -> Result<(), String> {
        if self.refuses_node_limits && limits.nodes.is_some() {
            return Err("the stub takes no node limit".to_owned());
        }
        Ok(())
    }

    fn solve(&self, _instance: &(), _limits: Limits) -> Result<Report<C, Vec<usize>, W>, FamilyError> {
        if self.refuses_to_solve {
            return Err("the stub refuses every instance".into());
        }
        Ok(self.report.clone())
    }

    fn solve_recorded(&self, instance: &(), limits: Limits) -> Result<Solved<C, Vec<usize>, W>, FamilyError> {
        Ok(Solved {
            report: self.solve(instance, limits)?,
            trace: self.trace.clone(),
            stop: self.stop,
            evidence: self.evidence.clone(),
        })
    }
}

fn stub<C, W>(outcome: Outcome<C, Vec<usize>, W>) -> Stub<C, W> {
    Stub {
        solver: SolverInfo {
            id: "stub".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        },
        direction: Direction::Minimise,
        cost_role: CostRole::Objective,
        digits: 0,
        report: Report {
            outcome,
            statistics: Statistics {
                nodes: 12,
                elapsed: Duration::from_millis(1500),
            },
        },
        trace: None,
        stop: None,
        evidence: None,
        refuses_node_limits: false,
        refuses_to_solve: false,
    }
}

fn infeasible() -> Stub<i64> {
    stub(Outcome::Infeasible)
}

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn recorded<C: RecordedCost, W: Serialize + Clone>(adapter: &Stub<C, W>) -> RunRecord<Vec<usize>, W> {
    run(adapter, &fixture("note.txt"), Limits::default()).unwrap()
}

fn json_of<C: RecordedCost, W: Serialize + Clone>(adapter: &Stub<C, W>) -> Value {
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
        stop: Some(StopReason::NodeLimit),
        ..stub(Outcome::Feasible {
            solution: Solution::new(vec![1, 0], 1_750_000_i64).unwrap(),
            bound: Some(Bound::from(1_250_000)),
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
            "schema_version": 5,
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
            "direction": "minimise",
            "cost_role": "objective",
            "status": "feasible",
            "solution": { "cost": 1_750_000, "certificate": [1, 0] },
            "bound": 1_250_000,
            "witness": null,
            "evidence": null,
            "statistics": { "nodes": 12, "elapsed_seconds": 1.5 },
            "trace": null,
            "stop": { "reason": "node_limit" },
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
            "schema_version": 5,
            "instance": {
                "path": path.to_str().unwrap(),
                "format": "txt",
                "sha256": NOTE_SHA256,
            },
            "solver": { "id": "stub", "configuration": {}, "seed": null },
            "limits": { "time_seconds": null, "nodes": null },
            "costs": { "type": "i64", "digits": 0 },
            "direction": "minimise",
            "cost_role": "objective",
            "status": "infeasible",
            "solution": null,
            "bound": null,
            "witness": null,
            "evidence": null,
            "statistics": { "nodes": 12, "elapsed_seconds": 1.5 },
            "trace": null,
            "stop": null,
        })
    );
}

#[test]
fn every_stop_reason_has_its_name() {
    for (stop, reason) in [
        (StopReason::Completed, "completed"),
        (StopReason::TimeLimit, "time_limit"),
        (StopReason::NodeLimit, "node_limit"),
        (StopReason::External, "external_stop"),
    ] {
        let adapter = Stub {
            stop: Some(stop),
            ..infeasible()
        };
        assert_eq!(json_of(&adapter)["stop"], json!({ "reason": reason }));
    }
}

#[test]
fn refusal_before_reading_has_the_documented_schema() {
    let adapter = Stub {
        refuses_node_limits: true,
        ..infeasible()
    };
    let limits = Limits {
        time: None,
        nodes: Some(10),
    };
    // The limit is refused before the file is opened, so it need not exist.
    let path = fixture("missing.txt");

    let error = run(&adapter, &path, limits).unwrap_err();

    assert_eq!(error.kind(), "unsupported_option");
    assert_eq!(
        serde_json::to_value(RefusalRecord::new(&adapter, &path, limits, &error)).unwrap(),
        json!({
            "schema_version": 5,
            "instance": { "path": path.to_str().unwrap(), "format": "txt", "sha256": null },
            "solver": { "id": "stub", "configuration": {}, "seed": null },
            "limits": { "time_seconds": null, "nodes": 10 },
            "costs": null,
            "direction": "minimise",
            "cost_role": "objective",
            "status": null,
            "solution": null,
            "bound": null,
            "witness": null,
            "evidence": null,
            "statistics": null,
            "trace": null,
            "stop": {
                "reason": "refused",
                "kind": "unsupported_option",
                "message": format!("cannot solve {}: the stub takes no node limit", path.display()),
            },
        })
    );
}

#[test]
fn refusal_to_solve_keeps_the_identity_and_cost_scale_of_the_read_instance() {
    let adapter = Stub {
        refuses_to_solve: true,
        digits: 6,
        ..infeasible()
    };
    let path = fixture("note.txt");

    let error = run(&adapter, &path, Limits::default()).unwrap_err();
    let record = serde_json::to_value(RefusalRecord::new(&adapter, &path, Limits::default(), &error)).unwrap();

    assert_eq!(record["instance"]["sha256"], NOTE_SHA256);
    assert_eq!(record["costs"], json!({ "type": "i64", "digits": 6 }));
    assert_eq!(record["stop"]["kind"], "solve");
}

#[test]
fn trace_lists_solutions_and_bounds_with_their_times() {
    let point = |elapsed_seconds, cost| TracePoint { elapsed_seconds, cost };
    let adapter = Stub {
        trace: Some(Trace {
            solutions: vec![point(0.5, CostValue::Integer(9)), point(1.25, CostValue::Integer(7))],
            bounds: vec![point(0.25, CostValue::Integer(3)), point(1.5, CostValue::Infinite)],
        }),
        ..stub::<i64, ()>(Outcome::Unknown { bound: None })
    };

    assert_eq!(
        json_of(&adapter)["trace"],
        json!({
            "solutions": [
                { "elapsed_seconds": 0.5, "cost": 9 },
                { "elapsed_seconds": 1.25, "cost": 7 },
            ],
            "bounds": [
                { "elapsed_seconds": 0.25, "cost": 3 },
                { "elapsed_seconds": 1.5, "cost": "inf" },
            ],
        })
    );
}

#[test]
fn evidence_keeps_its_kind_with_or_without_its_payload() {
    let with_payload = |payload| Stub {
        evidence: Some(Evidence {
            kind: "unbounded_cycle",
            payload,
        }),
        ..stub::<i64, ()>(Outcome::Unknown { bound: None })
    };

    assert_eq!(
        json_of(&with_payload(None))["evidence"],
        json!({ "kind": "unbounded_cycle", "payload": null })
    );
    let cycle = json!({ "flows": [0, 1], "cycle": [1] });
    assert_eq!(
        json_of(&with_payload(Some(cycle.clone())))["evidence"],
        json!({ "kind": "unbounded_cycle", "payload": cycle })
    );
}

#[test]
fn unknown_without_a_bound_has_no_solution_or_bound() {
    let record = json_of(&stub::<i64, ()>(Outcome::Unknown { bound: None }));
    assert_eq!(record["status"], "unknown");
    assert_eq!(record["solution"], Value::Null);
    assert_eq!(record["bound"], Value::Null);
}

#[test]
fn optimal_cost_is_its_own_bound() {
    let solution = Solution::new(vec![0], 7_i64).unwrap();
    let record = json_of(&stub(Outcome::Optimal { solution, witness: () }));
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 7);
}

/// The colouring that bounds a stub's maximised clique from above.
#[derive(Debug, Clone, PartialEq, Serialize)]
struct Colouring {
    colours: Vec<usize>,
}

#[test]
fn record_keeps_the_direction_and_the_witness_of_its_bound() {
    let colouring = Colouring { colours: vec![0, 1, 0] };
    let feasible = Stub {
        direction: Direction::Maximise,
        ..stub(Outcome::Feasible {
            solution: Solution::new(vec![0, 1], 2_i64).unwrap(),
            bound: Some(Bound {
                value: 3,
                witness: colouring.clone(),
            }),
        })
    };
    let record = json_of(&feasible);
    assert_eq!(record["schema_version"], 5);
    assert_eq!(record["direction"], "maximise");
    assert_eq!(record["bound"], 3);
    assert_eq!(record["witness"], json!({ "colours": [0, 1, 0] }));

    let optimal = Stub {
        direction: Direction::Maximise,
        ..stub(Outcome::Optimal {
            solution: Solution::new(vec![0, 1], 2_i64).unwrap(),
            witness: colouring,
        })
    };
    let record = json_of(&optimal);
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 2);
    assert_eq!(record["witness"], json!({ "colours": [0, 1, 0] }));
}

#[test]
fn summary_is_never_optimal_and_keeps_no_bound_or_witness() {
    let summary = Stub {
        cost_role: CostRole::Summary,
        ..stub(Outcome::Optimal {
            solution: Solution::new(vec![0, 1], 2_i64).unwrap(),
            witness: Colouring { colours: vec![0, 1, 0] },
        })
    };
    let record = json_of(&summary);
    assert_eq!(record["cost_role"], "summary");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"], json!({ "cost": 2, "certificate": [0, 1] }));
    assert_eq!(record["bound"], Value::Null);
    assert_eq!(record["witness"], Value::Null);
}

#[test]
fn refusal_keeps_the_cost_role() {
    let adapter = Stub {
        cost_role: CostRole::Summary,
        refuses_node_limits: true,
        ..infeasible()
    };
    let limits = Limits {
        time: None,
        nodes: Some(10),
    };
    let path = fixture("missing.txt");

    let error = run(&adapter, &path, limits).unwrap_err();
    let record = serde_json::to_value(RefusalRecord::new(&adapter, &path, limits, &error)).unwrap();

    assert_eq!(record["cost_role"], "summary");
}

#[test]
fn infinite_bound_is_the_string_inf_in_both_cost_types() {
    let exact = json_of(&stub(Outcome::Unknown {
        bound: Some(Bound::from(i64::MAX)),
    }));
    assert_eq!(exact["costs"]["type"], "i64");
    assert_eq!(exact["bound"], "inf");

    let float = json_of(&stub(Outcome::Unknown {
        bound: Some(Bound::from(f64::INFINITY)),
    }));
    assert_eq!(float["costs"]["type"], "f64");
    assert_eq!(float["bound"], "inf");
}

#[test]
fn large_i64_cost_is_written_exactly() {
    let cost = i64::MAX - 1;
    let solution = Solution::new(vec![0], cost).unwrap();
    let text = serde_json::to_string(&recorded(&stub(Outcome::Optimal { solution, witness: () }))).unwrap();
    assert!(text.contains(r#""cost":9223372036854775806,"#), "{text}");
}

#[test]
fn i128_cost_beyond_i64_is_written_exactly() {
    let cost = 10_i128.pow(25);
    let solution = Solution::new(vec![0], cost).unwrap();
    let text = serde_json::to_string(&recorded(&stub(Outcome::Optimal { solution, witness: () }))).unwrap();
    assert!(text.contains(r#""type":"i128""#), "{text}");
    assert!(text.contains(r#""cost":10000000000000000000000000,"#), "{text}");
}

#[test]
fn f64_cost_is_a_json_number() {
    let solution = Solution::new(vec![0], 1.75_f64).unwrap();
    let record = json_of(&stub(Outcome::Optimal { solution, witness: () }));
    assert_eq!(record["costs"], json!({ "type": "f64", "digits": 0 }));
    assert_eq!(record["solution"]["cost"], 1.75);
}

#[test]
fn lex_costs_are_arrays_of_their_components() {
    let solution = Solution::new(vec![0], Lex::new([0, 3, -2, 0])).unwrap();
    let record = json_of(&stub(Outcome::Feasible {
        solution,
        bound: Some(Bound::from(Lex::new([0, 1, i64::MAX, 0]))),
    }));
    assert_eq!(record["costs"], json!({ "type": "lex", "digits": 0 }));
    assert_eq!(record["solution"]["cost"], json!([0, 3, -2, 0]));
    assert_eq!(record["bound"], json!([0, 1, i64::MAX, 0]));

    let unbounded = json_of(&stub(Outcome::Unknown {
        bound: Some(Bound::from(Lex::<2>::new([i64::MAX, 0]))),
    }));
    assert_eq!(unbounded["bound"], "inf");
}

#[test]
fn heap_lex_costs_are_recorded_as_lex_costs() {
    let solution = Solution::new(vec![0], HeapLex::new(vec![0, 3, -2])).unwrap();
    let record = json_of(&stub(Outcome::Feasible {
        solution,
        bound: Some(Bound::from(HeapLex::ZERO)),
    }));
    assert_eq!(record["costs"], json!({ "type": "lex", "digits": 0 }));
    assert_eq!(record["solution"]["cost"], json!([0, 3, -2]));
    // A zero without a width is one component.
    assert_eq!(record["bound"], json!([0]));

    let unbounded = json_of(&stub(Outcome::Unknown {
        bound: Some(Bound::from(HeapLex::INFINITY)),
    }));
    assert_eq!(unbounded["bound"], "inf");
}

#[test]
fn open_gives_the_decompressed_bytes_and_the_format() {
    let plain = open(&fixture("note.txt")).unwrap();
    let compressed = open(&fixture("note.txt.zst")).unwrap();
    assert_eq!(compressed, plain);
    assert_eq!(plain.format, "txt");
    assert_eq!(plain.bytes, fs::read(fixture("note.txt")).unwrap());
}

#[test]
#[should_panic(expected = "solver bug: NaN is not a valid cost")]
fn nan_bound_is_a_solver_bug() {
    recorded(&stub::<f64, ()>(Outcome::Unknown {
        bound: Some(Bound::from(f64::NAN)),
    }));
}

#[test]
#[should_panic(expected = "solver bug: -inf is not a valid cost")]
fn negative_infinite_bound_is_a_solver_bug() {
    recorded(&stub::<f64, ()>(Outcome::Unknown {
        bound: Some(Bound::from(f64::NEG_INFINITY)),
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
    let record = serde_json::to_value(RefusalRecord::new(
        &infeasible(),
        &fixture("missing.txt"),
        Limits::default(),
        &error,
    ))
    .unwrap();
    assert_eq!(record["stop"]["kind"], "open");
    assert_eq!(record["instance"]["sha256"], Value::Null);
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
