//! Runs `campion project cpm` on native project files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const INFEASIBLE_EXIT: i32 = 3;

fn project_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-project-scheduling/tests/fixtures/{name}.project"))
}

fn cpm(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["project", "cpm"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn cpm_prints_the_duration_and_earliest_starts() {
    let output = cpm(&project_fixture("textbook"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 9\nassignment: 0 0 3 3 7 6\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = cpm(&project_fixture("textbook"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "project.cpm");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 9);
    assert_eq!(record["solution"]["certificate"], json!([0, 0, 3, 3, 7, 6]));
}

#[test]
fn a_missed_deadline_exits_as_infeasible() {
    let output = cpm(&project_fixture("late-deadline"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_cyclic_network_is_an_error_that_points_to_stn() {
    let output = cpm(&project_fixture("cyclic"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("stn"), "{error}");
}
