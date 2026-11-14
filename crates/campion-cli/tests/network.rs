//! Runs `campion network diameter` on instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;

fn network_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-network/tests/fixtures/{name}"))
}

fn diameter(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "diameter"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// Asserts that `output` is a failure with an error message that contains `part`.
fn assert_fails_with(output: &Output, part: &str) {
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: ") && error.contains(part), "{error}");
}

#[test]
fn the_diameter_of_an_edge_list_counts_edges() {
    let output = diameter("cycle-with-pendant.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 4\nassignment: 1 6\n");
}

#[test]
fn the_diameter_ignores_weights_parallel_edges_and_self_loops() {
    let output = diameter("multigraph-path.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 3 0\n");
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = diameter("multigraph-path.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "network.diameter");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 3);
    assert_eq!(record["solution"]["certificate"], json!([3, 0]));
}

#[test]
fn a_graph_without_a_diameter_is_an_error() {
    assert_fails_with(&diameter("disconnected.txt", &[]), "not connected");
    assert_fails_with(&diameter("empty.dimacs", &[]), "no node");
}
