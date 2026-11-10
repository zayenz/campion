//! Runs the `campion` binary on instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    fixture("../campion-pbqp/tests/fixtures/tiny.pbqp")
}

fn solve(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["pbqp", "solve"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

#[test]
fn reports_the_status_and_real_cost() {
    let output = solve(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 1.750000\nassignment: 1 1\n"
    );
}

#[test]
fn json_option_prints_the_run_record() {
    let output = solve(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["schema_version"], 1);
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab_wdeg_edac");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["costs"], json!({ "type": "i64", "digits": 6 }));
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_brute_force() {
    let output = solve(&tiny(), &["--algorithm", "brute-force", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.brute_force");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_a_heuristic_configuration() {
    let output = solve(&tiny(), &["--algorithm", "rn-early-ratio", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.rn_early_ratio");
    // The reductions alone solve a tree, so the heuristic proves its optimum.
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn algorithm_option_runs_the_exact_solver() {
    let output = solve(&tiny(), &["--algorithm", "dfs-bab", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "pbqp.dfs_bab");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"], json!({ "cost": 1_750_000, "certificate": [1, 1] }));
}

#[test]
fn infeasible_instance_has_its_own_exit_code() {
    let path = fixture("tests/fixtures/infeasible.pbqp");

    let output = solve(&path, &[]);
    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");

    let output = solve(&path, &["--json"]);
    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["status"], "infeasible");
    assert_eq!(record["solution"], Value::Null);
}

#[test]
fn missing_file_is_an_error() {
    let path = fixture("tests/fixtures/missing.pbqp");

    let output = solve(&path, &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot open"), "{error}");
    assert!(error.contains("missing.pbqp"), "{error}");
}

#[test]
fn malformed_file_is_an_error() {
    let output = solve(&fixture("tests/fixtures/malformed.pbqp"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}
