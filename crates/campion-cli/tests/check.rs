//! Runs `campion pbqp check` on instances and assignments.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const ERROR_EXIT: i32 = 1;
const VIOLATION_EXIT: i32 = 3;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    fixture("../campion-pbqp/tests/fixtures/tiny.pbqp")
}

/// Brute force tries `0 0` and `0 1`, which node 0 forbids, before the
/// optimum `1 0`; the edge forbids `1 1`.
fn forbidden_first() -> PathBuf {
    fixture("tests/fixtures/forbidden-first.pbqp")
}

fn campion(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(arguments)
        .output()
        .unwrap()
}

fn check(instance: &Path, assignment: &str, options: &[&str]) -> Output {
    let instance = instance.to_str().unwrap();
    let mut arguments = vec!["pbqp", "check", instance, assignment];
    arguments.extend_from_slice(options);
    campion(&arguments)
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

/// Writes `bytes` to a file of the test target's temporary directory.
fn output_file(name: &str, bytes: &[u8]) -> PathBuf {
    let path = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::write(&path, bytes).unwrap();
    path
}

#[test]
fn check_accepts_the_summary_and_the_record_that_solve_prints() {
    let instance = tiny();
    let instance_path = instance.to_str().unwrap();
    for (name, options) in [("summary.txt", &[][..]), ("record.json", &["--json"][..])] {
        let mut arguments = vec!["pbqp", "solve", instance_path];
        arguments.extend_from_slice(options);
        let solved = campion(&arguments);
        assert_eq!(solved.status.code(), Some(0), "{}", text(&solved.stderr));
        let assignment = output_file(name, &solved.stdout);

        let output = check(&instance, assignment.to_str().unwrap(), &[]);

        assert_eq!(output.status.code(), Some(0), "{name}: {}", text(&output.stderr));
        assert_eq!(text(&output.stdout), "status: valid\ncost: 1.750000\n");
    }
}

#[test]
fn check_accepts_an_inline_assignment_in_each_form() {
    for assignment in ["1 1", "1,1", "[1, 1]"] {
        let output = check(&tiny(), assignment, &[]);

        assert_eq!(output.status.code(), Some(0), "{assignment}");
        assert_eq!(text(&output.stdout), "status: valid\ncost: 1.750000\n");
    }
}

#[test]
fn check_prints_costs_beyond_two_to_the_sixty_three_exactly() {
    let instance = fixture("../campion-pbqp/tests/fixtures/beyond-i64.pbqp");

    let output = check(&instance, "1 0", &["--cost-type", "i128"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "status: valid\ncost: 30000000000000000004\n");
}

#[test]
fn check_prints_a_lexicographic_cost_as_its_components() {
    let instance = fixture("../campion-pbqp/tests/fixtures/lex.pbqp");

    let output = check(&instance, "1 0 1", &["--cost-type", "lex"]);

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "status: valid\ncost: 0,0,7,0\n");

    let output = check(
        &fixture("tests/fixtures/nine-priorities.pbqp"),
        "1 1",
        &["--cost-type", "lex"],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stdout), "status: valid\ncost: 0,0,0,0,0,0,0,1,4\n");
}

#[test]
fn check_names_each_kind_of_violation() {
    for (assignment, kind) in [
        ("1", "wrong_length"),
        ("5 0", "out_of_domain"),
        ("0 0", "forbidden_option"),
        ("1 1", "forbidden_pair"),
    ] {
        let output = check(&forbidden_first(), assignment, &[]);

        assert_eq!(output.status.code(), Some(VIOLATION_EXIT), "{assignment}");
        let stdout = text(&output.stdout);
        assert!(
            stdout.starts_with(&format!("status: invalid\nviolation: {kind}\ndetail: ")),
            "{assignment}: {stdout}"
        );
    }
}

#[test]
fn an_unreadable_assignment_is_an_error() {
    let output = check(&tiny(), "x 1", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(output.stdout.is_empty());
    assert!(text(&output.stderr).starts_with("error: "));
}

#[test]
fn a_record_without_a_solution_is_an_error() {
    let solved = campion(&[
        "pbqp",
        "solve",
        forbidden_first().to_str().unwrap(),
        "--algorithm",
        "brute-force",
        "--node-limit",
        "1",
        "--json",
    ]);
    let record = output_file("no-solution.json", &solved.stdout);

    let output = check(&forbidden_first(), record.to_str().unwrap(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(output.stdout.is_empty());
}
