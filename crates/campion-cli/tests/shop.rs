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
fn giffler_thompson_prints_a_feasible_schedule_with_its_lower_bound() {
    let output = solve(&fixture("three-routes.shop"), "giffler-thompson", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 8\nmachine orders: 0 4 8; 3 1 7; 6 2 5\nlower bound: 7\n"
    );
}

#[test]
fn giffler_thompson_records_its_rule() {
    let output = solve(
        &fixture("three-routes.shop"),
        "giffler-thompson",
        &["--rule", "spt", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "shop.giffler_thompson");
    assert_eq!(record["solver"]["configuration"], json!({ "rule": "spt" }));
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 9);
    assert_eq!(record["bound"], 7);
}

/// The start of 8 is optimal, but the lower bound is 7, so the search runs until its
/// iteration cap.
#[test]
fn tabu_search_prints_a_feasible_schedule_with_its_lower_bound() {
    let output = solve(&fixture("three-routes.shop"), "tabu-search", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 8\nmachine orders: 0 4 8; 3 1 7; 6 2 5\nlower bound: 7\n"
    );
}

#[test]
fn tabu_search_counts_iterations_against_the_node_limit() {
    let output = solve(
        &fixture("three-routes.shop"),
        "tabu-search",
        &["--node-limit", "5", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "shop.tabu_search");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "tenure": "8", "max_iterations": "10000" })
    );
    assert_eq!(record["statistics"]["nodes"], 5);
    assert_eq!(record["stop"], json!({ "reason": "node_limit" }));
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 8);
    // test_tabu_search_with_a_node_limit_matches_the_cli in
    // bindings/python/tests/test_shop_scheduling.py asserts the same schedule and nodes.
    assert_eq!(
        record["solution"]["certificate"],
        json!({ "machine_orders": [[0, 4, 8], [3, 1, 7], [6, 2, 5]] })
    );
    assert_eq!(record["bound"], 7);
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

#[test]
fn shifting_bottleneck_prints_a_schedule_it_proves_optimal() {
    let output = solve(&fixture("reoptimised.shop"), "shifting-bottleneck", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 15\nmachine orders: 0 4 7; 5 2 8; 3 6 1\n"
    );
}

#[test]
fn shifting_bottleneck_proves_the_giffler_thompson_schedule_optimal() {
    let output = solve(&fixture("three-routes.shop"), "shifting-bottleneck", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 8\nmachine orders: 0 4 8; 3 1 7; 6 2 5\n"
    );
}

#[test]
fn shifting_bottleneck_records_a_node_limit_stop() {
    let output = solve(
        &fixture("reoptimised.shop"),
        "shifting-bottleneck",
        &["--node-limit", "0", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "shop.shifting_bottleneck");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 16);
    assert_eq!(record["bound"], 12);
    assert_eq!(record["statistics"]["nodes"], 0);
    assert_eq!(record["stop"], json!({ "reason": "node_limit" }));
}
