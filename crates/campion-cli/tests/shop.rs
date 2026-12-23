//! Runs `campion shop solve` on shop files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-shop-scheduling/tests/fixtures/{name}"))
}

fn solve(instance: &Path, algorithm: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["shop", "solve"])
        .arg(instance)
        .args(["--algorithm", algorithm])
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn johnson_prints_the_makespan_and_the_machine_orders() {
    let output = solve(&fixture("two-machines.shop"), "johnson", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 12\nmachine orders: 4 0 2; 5 1 3\n"
    );
}

#[test]
fn johnson_prints_the_run_record_as_json() {
    let output = solve(&fixture("two-machines.shop"), "johnson", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "shop.johnson");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 12);
    assert_eq!(
        record["solution"]["certificate"],
        json!({ "machine_orders": [[4, 0, 2], [5, 1, 3]] })
    );
}

#[test]
fn brute_force_agrees_with_johnson() {
    let output = solve(&fixture("two-machines.shop"), "brute-force", &[]);

    assert_eq!(output.status.code(), Some(0));
    let summary = text(&output.stdout);
    assert!(summary.starts_with("status: Optimal\ncost: 12\n"), "{summary}");
}

#[test]
fn johnson_refuses_a_job_shop_with_its_class_error() {
    let output = solve(&fixture("three-routes.shop"), "johnson", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(
        error.contains("the algorithm needs a flow shop, not a job shop"),
        "{error}"
    );
}

#[test]
fn a_file_with_two_instances_is_an_error() {
    let output = solve(&fixture("two-flow-shops.taillard"), "johnson", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
    assert!(error.contains("the file holds 2 instances, not one"), "{error}");
}

#[test]
fn neh_prints_its_schedule_with_the_lower_bound() {
    let output = solve(&fixture("three-machines.shop"), "neh", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 15\nmachine orders: 3 6 0; 4 7 1; 5 8 2\nlower bound: 10\n"
    );
}

#[test]
fn neh_refuses_a_job_shop_with_its_class_error() {
    let output = solve(&fixture("three-routes.shop"), "neh", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(
        error.contains("the algorithm needs a flow shop, not a job shop"),
        "{error}"
    );
}
