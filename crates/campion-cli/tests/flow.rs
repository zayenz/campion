//! Runs `campion flow min-cost` on `p min` files, and `campion flow chinese-postman` on
//! `p edge` and `p sp` files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;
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

#[test]
fn record_potentials_keeps_a_potential_per_node_as_the_witness() {
    for algorithm in ALGORITHMS {
        let plain = min_cost(&flow_fixture("tiny"), &["--algorithm", algorithm, "--json"]);
        let recording = min_cost(
            &flow_fixture("tiny"),
            &["--algorithm", algorithm, "--record-potentials", "--json"],
        );

        let plain: Value = serde_json::from_slice(&plain.stdout).unwrap();
        assert_eq!(plain["witness"], Value::Null, "{algorithm}");
        assert_eq!(recording.status.code(), Some(0), "{algorithm}");
        let recording: Value = serde_json::from_slice(&recording.stdout).unwrap();
        assert_eq!(
            recording["solver"]["configuration"]["record_potentials"], "true",
            "{algorithm}"
        );
        assert_eq!(recording["witness"].as_array().map(Vec::len), Some(3), "{algorithm}");
    }
}

#[test]
fn an_infeasible_network_exits_with_its_code() {
    for algorithm in ALGORITHMS {
        let output = min_cost(&flow_fixture("infeasible"), &["--algorithm", algorithm]);

        assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT), "{algorithm}");
        assert_eq!(text(&output.stdout), "status: Infeasible\n", "{algorithm}");
    }
}

/// An unbounded network fails as invalid input does: exit code 1, nothing on standard
/// output, even with `--json`, and one error line on standard error.
#[test]
fn an_unbounded_network_is_an_error_shaped_like_invalid_input() {
    let invalid = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/unbalanced-min.dimacs");
    let runs = ALGORITHMS
        .iter()
        .flat_map(|&algorithm| [vec!["--algorithm", algorithm], vec!["--algorithm", algorithm, "--json"]]);
    for options in runs {
        let unbounded = min_cost(&flow_fixture("unbounded"), &options);
        let refused = min_cost(&invalid, &options);

        for output in [&unbounded, &refused] {
            assert_eq!(output.status.code(), Some(ERROR_EXIT));
            assert_eq!(text(&output.stdout), "");
            assert_eq!(text(&output.stderr).lines().count(), 1);
        }
        let error = text(&unbounded.stderr);
        assert!(error.starts_with("error: cannot solve"), "{error}");
        assert!(error.contains("unbounded"), "{error}");
        assert!(text(&refused.stderr).starts_with("error: cannot read"));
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
