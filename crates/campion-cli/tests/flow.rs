//! Runs `campion flow min-cost` on `p min` files, and `campion flow chinese-postman` on
//! `p edge` and `p sp` files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;
const UNBOUNDED_EXIT: i32 = 5;
const ALGORITHMS: [&str; 2] = ["ssp", "network-simplex"];

fn flow_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-flow/tests/fixtures/{name}.dimacs"))
}

fn min_cost(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["flow", "min-cost"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn min_cost_prints_the_optimal_flow() {
    let output = min_cost(&flow_fixture("tiny"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 8\nassignment: 3 3 1\n");
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = min_cost(&flow_fixture("tiny"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "flow.ssp");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 8);
    assert_eq!(record["solution"]["certificate"], json!([3, 3, 1]));
}

#[test]
fn the_algorithm_option_runs_network_simplex() {
    let output = min_cost(&flow_fixture("tiny"), &["--algorithm", "network-simplex", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "flow.network_simplex");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 8);
    assert_eq!(record["solution"]["certificate"], json!([3, 3, 1]));
}

/// Runs `campion flow min-cost --json` with `options` and returns its exit code and run
/// record.
fn min_cost_record(instance: &Path, options: &[&str]) -> (Option<i32>, Value) {
    let output = min_cost(instance, &[options, &["--json"]].concat());
    (output.status.code(), serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn record_evidence_keeps_a_potential_per_node_as_the_witness() {
    for algorithm in ALGORITHMS {
        let (_, plain) = min_cost_record(&flow_fixture("tiny"), &["--algorithm", algorithm]);
        let (code, recording) =
            min_cost_record(&flow_fixture("tiny"), &["--algorithm", algorithm, "--record-evidence"]);

        assert_eq!(plain["witness"], Value::Null, "{algorithm}");
        assert_eq!(code, Some(0), "{algorithm}");
        assert_eq!(
            recording["solver"]["configuration"]["record_evidence"], "true",
            "{algorithm}"
        );
        assert_eq!(recording["witness"].as_array().map(Vec::len), Some(3), "{algorithm}");
        assert_eq!(recording["evidence"], Value::Null, "{algorithm}");
    }
}

#[test]
fn an_infeasible_network_exits_with_its_code() {
    for algorithm in ALGORITHMS {
        let output = min_cost(&flow_fixture("infeasible"), &["--algorithm", algorithm]);

        assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT), "{algorithm}");
        assert_eq!(
            text(&output.stdout),
            "status: Infeasible\nevidence: infeasible_cut\n",
            "{algorithm}"
        );
    }
}

#[test]
fn record_evidence_keeps_the_cut_of_an_infeasible_network() {
    for algorithm in ALGORITHMS {
        let (_, plain) = min_cost_record(&flow_fixture("infeasible"), &["--algorithm", algorithm]);
        let (code, recording) = min_cost_record(
            &flow_fixture("infeasible"),
            &["--algorithm", algorithm, "--record-evidence"],
        );

        assert_eq!(plain["status"], "infeasible", "{algorithm}");
        assert_eq!(plain["evidence"], json!({ "kind": "infeasible_cut", "payload": null }));
        assert_eq!(code, Some(INFEASIBLE_EXIT), "{algorithm}");
        assert_eq!(
            recording["evidence"],
            json!({ "kind": "infeasible_cut", "payload": { "inside": [false, true] } }),
            "{algorithm}"
        );
    }
}

/// An unbounded network has its own exit code, and its record says it is unbounded,
/// while a malformed file is still an error that the run could not read.
#[test]
fn an_unbounded_network_is_told_apart_from_malformed_input() {
    let malformed = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unbalanced-min.dimacs");
    for algorithm in ALGORITHMS {
        let options = ["--algorithm", algorithm];
        let summary = min_cost(&flow_fixture("unbounded"), &options);
        let (code, record) = min_cost_record(&flow_fixture("unbounded"), &options);
        let refused = min_cost(&malformed, &options);

        assert_eq!(summary.status.code(), Some(UNBOUNDED_EXIT), "{algorithm}");
        assert_eq!(
            text(&summary.stdout),
            "status: Unknown\nevidence: unbounded_cycle\n",
            "{algorithm}"
        );
        assert_eq!(code, Some(UNBOUNDED_EXIT), "{algorithm}");
        assert_eq!(record["status"], "unknown", "{algorithm}");
        assert_eq!(record["solution"], Value::Null, "{algorithm}");
        assert_eq!(
            record["evidence"],
            json!({ "kind": "unbounded_cycle", "payload": null })
        );
        assert_eq!(refused.status.code(), Some(ERROR_EXIT), "{algorithm}");
        assert_eq!(text(&refused.stdout), "", "{algorithm}");
        assert!(text(&refused.stderr).starts_with("error: cannot read"), "{algorithm}");
    }
}

#[test]
fn record_evidence_keeps_the_flow_and_cycle_of_an_unbounded_network() {
    for algorithm in ALGORITHMS {
        let (code, record) = min_cost_record(
            &flow_fixture("unbounded"),
            &["--algorithm", algorithm, "--record-evidence"],
        );

        assert_eq!(code, Some(UNBOUNDED_EXIT), "{algorithm}");
        let payload = &record["evidence"]["payload"];
        assert_eq!(record["evidence"]["kind"], "unbounded_cycle", "{algorithm}");
        assert_eq!(payload["flows"], json!([1, 0, 0]), "{algorithm}");
        let cycle = payload["cycle"].as_array().unwrap();
        assert!(
            cycle == &[json!(1), json!(2)] || cycle == &[json!(2), json!(1)],
            "{algorithm}: {cycle:?}"
        );
    }
}

fn chinese_postman(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["flow", "chinese-postman"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn chinese_postman_walks_a_graph_and_a_digraph() {
    for (name, weight) in [("postman-graph", 14), ("postman-digraph", 11)] {
        let output = chinese_postman(&flow_fixture(name), &["--json"]);

        assert_eq!(output.status.code(), Some(0), "{name}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], "flow.chinese_postman");
        assert_eq!(record["status"], "optimal");
        assert_eq!(record["solution"]["cost"], weight, "{name}");
    }
}

#[test]
fn chinese_postman_prints_the_walk_as_arcs() {
    let output = chinese_postman(&flow_fixture("postman-digraph"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 11\nassignment: 0 2 0 4 6\n"
    );
}

#[test]
fn chinese_postman_reports_edges_apart_as_infeasible() {
    let output = chinese_postman(&flow_fixture("postman-apart"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}
