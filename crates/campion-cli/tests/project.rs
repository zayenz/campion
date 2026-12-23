//! Runs `campion project cpm`, `campion project stn` and `campion project rcpsp` on native
//! project, RCPSP/max and PSPLIB files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-project-scheduling/tests/fixtures/{name}"))
}

fn project(command: &str, instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["project", command])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn cpm(instance: &Path, options: &[&str]) -> Output {
    project("cpm", instance, options)
}

fn stn(instance: &Path, options: &[&str]) -> Output {
    project("stn", instance, options)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn cpm_prints_the_duration_and_earliest_starts() {
    let output = cpm(&fixture("textbook.project"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 9\nassignment: 0 0 3 3 7 6\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = cpm(&fixture("textbook.project"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.cpm");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 9);
    assert_eq!(record["solution"]["certificate"], json!([0, 0, 3, 3, 7, 6]));
}

#[test]
fn a_missed_deadline_exits_as_infeasible() {
    let output = cpm(&fixture("late-deadline.project"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_cyclic_network_is_an_error_that_points_to_stn() {
    let output = cpm(&fixture("cyclic.project"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("stn"), "{error}");
}

#[test]
fn stn_prints_the_start_sum_and_earliest_starts() {
    let output = stn(&fixture("cyclic.project"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Feasible\nsummary: 2\nassignment: 0 2\n");
}

#[test]
fn stn_prints_the_minimal_network_on_request() {
    let output = stn(&fixture("small.sch"), &["--minimal-network"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 19\nassignment: 0 0 4 6 9\nminimal network: 0 0 4 6 9; -inf 0 4 6 9; \
         -inf -6 0 2 5; -inf -inf -inf 0 3; -inf -inf -inf -inf 0\n"
    );
}

#[test]
fn stn_reads_rcpsp_max_files_without_the_minimal_network() {
    let output = stn(&fixture("small.sch"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.stn");
    assert_eq!(record["solution"]["cost"], 19);
    assert_eq!(
        record["solution"]["certificate"],
        json!({ "earliest_starts": [0, 0, 4, 6, 9] })
    );
}

#[test]
fn stn_json_holds_the_minimal_network_with_null_for_no_lag() {
    let output = stn(&fixture("textbook.project"), &["--minimal-network", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["configuration"]["minimal_network"], "true");
    let certificate = &record["solution"]["certificate"];
    assert_eq!(certificate["earliest_starts"], json!([0, 0, 3, 3, 7, 6]));
    assert_eq!(certificate["minimal_network"][0], json!([0, null, 3, 3, 7, 6]));
}

#[test]
fn a_positive_cycle_of_lags_exits_as_infeasible() {
    let output = stn(&fixture("inconsistent.project"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn rcpsp_prints_the_serial_schemes_schedule_under_lft_by_default() {
    let output = project("rcpsp", &fixture("rcpsp.project"), &["--algorithm", "serial-sgs"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 8\nassignment: 2 0 5 7\nlower bound: 6\n"
    );
}

#[test]
fn rcpsp_records_the_chosen_rule() {
    let output = project("rcpsp", &fixture("rcpsp.project"), &["--rule", "mts", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.serial_sgs");
    assert_eq!(record["solver"]["configuration"]["rule"], "mts");
    assert_eq!(record["status"], "feasible");
}

#[test]
fn rcpsp_reads_psplib_files() {
    let output = project("rcpsp", &fixture("small.sm"), &["--algorithm", "multipass"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 9\nassignment: 0 2 0 6 2 9\nlower bound: 7\n"
    );
}

#[test]
fn rcpsp_refuses_a_maximum_lag() {
    let output = project("rcpsp", &fixture("maximum-lag.project"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.contains("classical RCPSP"), "{error}");
}

#[test]
fn rcpsp_runs_the_parallel_scheme() {
    let output = project("rcpsp", &fixture("rcpsp.project"), &["--algorithm", "parallel-sgs"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 8\nassignment: 2 0 5 7\nlower bound: 6\n"
    );
}

#[test]
fn rcpsp_runs_multipass() {
    let output = project(
        "rcpsp",
        &fixture("rcpsp.project"),
        &["--algorithm", "multipass", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.multipass");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 8);
}

#[test]
fn rcpsp_runs_forward_backward() {
    let output = project(
        "rcpsp",
        &fixture("rcpsp.project"),
        &["--algorithm", "forward-backward", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.forward_backward");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 8);
    assert_eq!(record["bound"], 6);
}

#[test]
fn rcpsp_runs_sampling_with_its_seed_and_budget() {
    let output = project(
        "rcpsp",
        &fixture("rcpsp.project"),
        &[
            "--algorithm",
            "sampling",
            "--seed",
            "1",
            "--max-schedules",
            "10",
            "--json",
        ],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.sampling");
    assert_eq!(record["solver"]["seed"], 1);
    assert_eq!(record["solver"]["configuration"]["max_schedules"], "10");
    assert!(record["statistics"]["nodes"].as_u64().unwrap() <= 10);
}
