//! Runs `campion stable-matching two-sided` on Campion's stable matching files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;

fn stable_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-stable-matching/tests/fixtures/{name}.stable"))
}

fn two_sided(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["stable-matching", "two-sided"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn two_sided_prints_the_proposer_optimal_matching() {
    let output = two_sided(&stable_fixture("hospitals"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 6\nassignment: 1 1 2\n");
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = two_sided(&stable_fixture("hospitals"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "stable.gale_shapley");
    assert_eq!(record["status"], "optimal");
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
