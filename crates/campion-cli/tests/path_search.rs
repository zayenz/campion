//! Runs `campion path-search shortest-paths` on instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    fixture("../campion-path-search/tests/fixtures/tiny-sp.dimacs")
}

fn shortest_paths(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "shortest-paths"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// Asserts that `output` is a failure with an error message that starts with `prefix`.
fn assert_fails_with(output: &Output, prefix: &str) {
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with(prefix), "{error}");
}

#[test]
fn shortest_paths_start_from_the_first_node_by_default() {
    let output = shortest_paths(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 5\nassignment: 0 2 3 inf\n"
    );
}

#[test]
fn a_source_counts_nodes_from_one() {
    let output = shortest_paths(&tiny(), &["--source", "3"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 2\nassignment: 0 2 0 inf\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = shortest_paths(&tiny(), &["--source", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.dijkstra");
    assert_eq!(record["solver"]["configuration"]["source"], "3");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["certificate"], json!([0, 2, 0, "inf"]));
}

#[test]
fn a_source_of_zero_is_a_usage_error() {
    let output = shortest_paths(&tiny(), &["--source", "0"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

#[test]
fn a_source_beyond_the_file_cannot_be_solved() {
    assert_fails_with(&shortest_paths(&tiny(), &["--source", "5"]), "error: cannot solve");
}

#[test]
fn a_negative_weight_and_overflow_cannot_be_solved() {
    let cases = [
        ("negative-sp", "edge 0 has a negative weight"),
        ("overflow-sp", "the weights could overflow the cost type"),
        ("overflow-sum-sp", "the sum of the distances overflows i64"),
    ];
    for (name, reason) in cases {
        let output = shortest_paths(&fixture(&format!("tests/fixtures/{name}.dimacs")), &[]);
        assert_fails_with(&output, "error: cannot solve");
        assert!(text(&output.stderr).trim_end().ends_with(reason), "{name}");
    }
}

#[test]
fn a_file_of_another_form_cannot_be_read() {
    let output = shortest_paths(&fixture("../campion-graph/tests/fixtures/tiny-edge.dimacs"), &[]);

    assert_fails_with(&output, "error: cannot read");
}
