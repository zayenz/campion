//! Runs `campion clique solve` on `p edge`, `p col` and PACE `p td` files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

/// Two triangles joined by an edge, as `crates/campion-clique/tests/runner.rs` describes.
fn two_triangles() -> PathBuf {
    fixture("../campion-clique/tests/fixtures/two-triangles.dimacs")
}

/// The same graph in the colouring layout, with a `p col` line.
fn two_triangles_col() -> PathBuf {
    fixture("../campion-clique/tests/fixtures/two-triangles.col")
}

/// The same graph in the PACE 2019 vertex cover layout, with a `p td` line.
fn two_triangles_gr() -> PathBuf {
    fixture("../campion-clique/tests/fixtures/two-triangles.gr")
}

fn solve(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clique", "solve"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn solve_finds_a_maximum_clique_by_default() {
    let output = solve(&two_triangles(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 3 4 5\n");
}

#[test]
fn solve_reads_col_and_vertex_cover_files() {
    for instance in [two_triangles_col(), two_triangles_gr()] {
        let output = solve(&instance, &["--problem", "min-vertex-cover"]);

        assert_eq!(output.status.code(), Some(0), "{}", instance.display());
        assert_eq!(text(&output.stdout), "status: Optimal\ncost: 4\nassignment: 1 2 4 5\n");
    }
}

#[test]
fn solve_takes_each_problem() {
    let cases = [
        ("max-clique", "cost: 3\nassignment: 0 1 2\n"),
        ("max-independent-set", "cost: 2\nassignment: 0 3\n"),
        ("min-vertex-cover", "cost: 4\nassignment: 0 1 3 4\n"),
    ];
    for (problem, summary) in cases {
        let output = solve(&two_triangles(), &["--problem", problem, "--algorithm", "brute-force"]);

        assert_eq!(output.status.code(), Some(0), "{problem}");
        assert_eq!(text(&output.stdout), format!("status: Optimal\n{summary}"));
    }
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = solve(
        &two_triangles(),
        &[
            "--problem",
            "min-vertex-cover",
            "--algorithm",
            "brute-force",
            "--time-limit",
            "60",
            "--json",
        ],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clique.brute_force");
    assert_eq!(record["solver"]["configuration"]["problem"], "min-vertex-cover");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["certificate"], json!([0, 1, 3, 4]));
}

// The tests in `bindings/python/tests/test_clique.py` and `bindings/cpp/tests/clique.cpp`
// expect the same sets from Python and C++ for the branch-and-bound tests on two-triangles
// and the Petersen graph.
#[test]
fn branch_and_bound_finds_a_maximum_clique() {
    let output = solve(&two_triangles(), &["--algorithm", "branch-and-bound", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clique.max_clique");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["certificate"], json!([3, 4, 5]));
}

#[test]
fn branch_and_bound_solves_independent_set_and_vertex_cover() {
    let cases = [
        ("max-independent-set", "clique.max_independent_set", json!([0, 3])),
        ("min-vertex-cover", "clique.min_vertex_cover", json!([1, 2, 4, 5])),
    ];
    for (problem, id, certificate) in cases {
        let output = solve(
            &two_triangles(),
            &["--algorithm", "branch-and-bound", "--problem", problem, "--json"],
        );

        assert_eq!(output.status.code(), Some(0), "{problem}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], id);
        assert_eq!(record["status"], "optimal");
        assert_eq!(record["solution"]["certificate"], certificate);
    }
}

/// The Petersen graph, which the kernel leaves whole and whose colouring bound leaves a
/// search.
#[test]
fn branch_and_bound_searches_the_petersen_graph() {
    let cases = [
        ("max-clique", json!([0, 1])),
        ("max-independent-set", json!([0, 2, 8, 9])),
        ("min-vertex-cover", json!([1, 3, 4, 5, 6, 7])),
    ];
    for (problem, certificate) in cases {
        let output = solve(
            &fixture("../campion-clique/tests/fixtures/petersen.dimacs"),
            &["--algorithm", "branch-and-bound", "--problem", problem, "--json"],
        );

        assert_eq!(output.status.code(), Some(0), "{problem}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["status"], "optimal", "{problem}");
        assert_eq!(record["solution"]["certificate"], certificate, "{problem}");
    }
}

#[test]
fn a_graph_too_large_for_brute_force_cannot_be_solved() {
    let graph = fixture("tests/fixtures/thirty-three-nodes.dimacs");
    assert!(solve(&graph, &[]).status.success());
    let output = solve(&graph, &["--algorithm", "brute-force"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(
        error
            .trim_end()
            .ends_with("33 nodes are more than the 32 that brute force takes"),
        "{error}"
    );
}

fn output(name: &str) -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join(name)
}

#[test]
fn proof_options_write_the_model_and_a_proof_of_the_optimum() {
    let (opb, proof) = (output("clique-two-triangles.opb"), output("clique-two-triangles.pbp"));

    let output = solve(
        &two_triangles(),
        &[
            "--algorithm",
            "branch-and-bound",
            "--opb",
            opb.to_str().unwrap(),
            "--proof",
            proof.to_str().unwrap(),
        ],
    );

    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stdout).starts_with("status: Optimal\ncost: 3\n"));
    assert!(
        std::fs::read_to_string(&opb)
            .unwrap()
            .starts_with("* #variable= 6 #constraint=")
    );
    let proof = std::fs::read_to_string(&proof).unwrap();
    let conclusion = proof.lines().find(|line| line.starts_with("conclusion ")).unwrap();
    assert!(
        conclusion.starts_with("conclusion BOUNDS -3 : ") && conclusion.ends_with(" -3 ;"),
        "{proof}"
    );
}

#[test]
fn only_branch_and_bound_writes_proofs() {
    let (opb, proof) = (output("clique-brute-force.opb"), output("clique-brute-force.pbp"));

    let output = solve(
        &two_triangles(),
        &[
            "--algorithm",
            "brute-force",
            "--opb",
            opb.to_str().unwrap(),
            "--proof",
            proof.to_str().unwrap(),
        ],
    );

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("only branch-and-bound writes proofs"));
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn only_max_clique_writes_proofs() {
    let (opb, proof) = (output("clique-cover.opb"), output("clique-cover.pbp"));

    let output = solve(
        &two_triangles(),
        &[
            "--algorithm",
            "branch-and-bound",
            "--problem",
            "min-vertex-cover",
            "--opb",
            opb.to_str().unwrap(),
            "--proof",
            proof.to_str().unwrap(),
        ],
    );

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert!(text(&output.stderr).contains("only max-clique writes proofs"));
    assert!(!opb.exists() && !proof.exists());
}

#[test]
fn the_model_and_the_proof_need_different_files() {
    let path = output("clique-same.out");
    let _ = std::fs::remove_file(&path);

    let output = solve(
        &two_triangles(),
        &[
            "--algorithm",
            "branch-and-bound",
            "--opb",
            path.to_str().unwrap(),
            "--proof",
            path.to_str().unwrap(),
        ],
    );

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(
        text(&output.stderr).contains("need different files"),
        "{}",
        text(&output.stderr)
    );
    assert!(!path.exists());
}
