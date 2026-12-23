//! Runs `campion stable-matching two-sided`, `roommates` and `optimal` on Campion's
//! stable matching files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;

fn stable_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-stable-matching/tests/fixtures/{name}.stable"))
}

fn stable_matching(command: &str, instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["stable-matching", command])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn two_sided(instance: &Path, options: &[&str]) -> Output {
    stable_matching("two-sided", instance, options)
}

fn roommates(instance: &Path) -> Output {
    stable_matching("roommates", instance, &[])
}

fn optimal(instance: &Path, options: &[&str]) -> Output {
    stable_matching("optimal", instance, options)
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn two_sided_prints_the_proposer_optimal_matching() {
    let output = two_sided(&stable_fixture("hospitals"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 6\nassignment: 1 1 2\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = two_sided(&stable_fixture("hospitals"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "stable.gale_shapley");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 6);
    assert_eq!(record["solution"]["certificate"], json!([1, 1, 2]));
}

#[test]
fn a_roommates_file_is_an_error() {
    let output = two_sided(&stable_fixture("roommates"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    assert!(text(&output.stderr).contains("not a roommates file"));
}

#[test]
fn roommates_prints_each_agents_partner() {
    let output = roommates(&stable_fixture("roommates"));

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 4\nassignment: 4 3 2 1\n"
    );
}

#[test]
fn roommates_without_a_stable_matching_are_infeasible() {
    let output = roommates(&stable_fixture("unstable-roommates"));

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn roommates_refuses_a_two_sided_file() {
    let output = roommates(&stable_fixture("hospitals"));

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    assert!(text(&output.stderr).contains("not a marriage or hospitals file"));
}

#[test]
fn optimal_prints_the_egalitarian_and_the_lightest_marriage() {
    let egalitarian = optimal(&stable_fixture("marriage"), &[]);
    let lightest = optimal(&stable_fixture("marriage"), &["--weighted"]);

    assert_eq!(egalitarian.status.code(), Some(0));
    assert_eq!(
        text(&egalitarian.stdout),
        "status: Optimal\ncost: 15\nassignment: 1 4 3 2\n"
    );
    assert_eq!(lightest.status.code(), Some(0));
    assert_eq!(
        text(&lightest.stdout),
        "status: Optimal\ncost: 8\nassignment: 1 4 2 3\n"
    );
}

#[test]
fn optimal_records_its_mode() {
    let output = optimal(&stable_fixture("marriage"), &["--weighted", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "stable.optimal");
    assert_eq!(record["solver"]["configuration"]["mode"], "weight");
    assert_eq!(record["solution"]["cost"], 8);
}

#[test]
fn optimal_refuses_a_roommates_file() {
    let output = optimal(&stable_fixture("roommates"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    assert!(text(&output.stderr).contains("not a roommates file"));
}
