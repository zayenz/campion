//! Runs `campion path-search shortest-paths`, `campion path-search dag-paths`,
//! `campion path-search all-pairs`, `campion path-search hierarchy`,
//! `campion path-search point-to-point`, `campion path-search yen`,
//! `campion path-search min-mean-cycle` and `campion path-search min-ratio-cycle` on
//! instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;
const INFEASIBLE_EXIT: i32 = 3;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    path_search_fixture("tiny-sp")
}

fn path_search_fixture(name: &str) -> PathBuf {
    fixture(&format!("../campion-path-search/tests/fixtures/{name}.dimacs"))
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
        "status: Feasible\nsummary: 5\nassignment: 0 2 3 inf\n"
    );
}

#[test]
fn a_source_counts_nodes_from_one() {
    let output = shortest_paths(&tiny(), &["--source", "3"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 2\nassignment: 0 2 0 inf\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = shortest_paths(&tiny(), &["--source", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.dijkstra");
    assert_eq!(record["solver"]["configuration"]["source"], "3");
    assert_eq!(record["status"], "feasible");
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

#[test]
fn bellman_ford_takes_negative_weights() {
    let output = shortest_paths(&path_search_fixture("negative-sp"), &["--algorithm", "bellman-ford"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 0\nassignment: 0 -1 1 inf\n"
    );
}

#[test]
fn bellman_ford_agrees_with_dijkstra_and_names_itself_in_the_record() {
    let output = shortest_paths(&tiny(), &["--algorithm", "bellman-ford", "--source", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.bellman_ford");
    assert_eq!(record["solver"]["configuration"]["source"], "3");
    assert_eq!(record["solution"]["certificate"], json!([0, 2, 0, "inf"]));
}

#[test]
fn a_negative_cycle_is_infeasible() {
    let output = shortest_paths(
        &path_search_fixture("negative-cycle-sp"),
        &["--algorithm", "bellman-ford"],
    );

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn bellman_ford_refuses_weights_out_of_range() {
    let cases = [
        ("overflow-sp", "the weights could overflow the cost type"),
        ("overflow-sum-sp", "the sum of the distances overflows i64"),
    ];
    for (name, reason) in cases {
        let path = fixture(&format!("tests/fixtures/{name}.dimacs"));
        let output = shortest_paths(&path, &["--algorithm", "bellman-ford"]);
        assert_fails_with(&output, "error: cannot solve");
        assert!(text(&output.stderr).trim_end().ends_with(reason), "{name}");
    }
}

fn dag_paths(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "dag-paths"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn dag_paths_find_shortest_paths_by_default() {
    let output = dag_paths(&path_search_fixture("dag-sp"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 0\nassignment: 0 -1 1 0 inf\n"
    );
}

#[test]
fn the_longest_option_finds_longest_paths() {
    let output = dag_paths(&path_search_fixture("dag-sp"), &["--longest"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 12\nassignment: 0 5 1 6 inf\n"
    );
}

#[test]
fn dag_paths_name_their_mode_in_the_record() {
    let output = dag_paths(
        &path_search_fixture("dag-sp"),
        &["--longest", "--source", "5", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.dag_paths");
    assert_eq!(record["solver"]["configuration"]["mode"], "longest");
    assert_eq!(record["solver"]["configuration"]["source"], "5");
    assert_eq!(record["solution"]["certificate"], json!([1, 6, 2, 7, 0]));
}

#[test]
fn a_cycle_is_infeasible_for_dag_paths() {
    let output = dag_paths(&tiny(), &["--longest"]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn longest_paths_refuse_weights_out_of_range() {
    let cases = [
        ("overflow-sp", "the weights could overflow the cost type"),
        ("overflow-sum-sp", "the sum of the distances overflows i64"),
    ];
    for (name, reason) in cases {
        let path = fixture(&format!("tests/fixtures/{name}.dimacs"));
        let output = dag_paths(&path, &["--longest"]);
        assert_fails_with(&output, "error: cannot solve");
        assert!(text(&output.stderr).trim_end().ends_with(reason), "{name}");
    }
}

fn all_pairs(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "all-pairs"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn all_pairs_print_the_distance_matrix_with_either_algorithm() {
    let expected = "status: Feasible\nsummary: 1\nassignment: 0 -1 1 inf inf 0 inf inf inf -2 0 inf 1 0 2 0\n";
    for options in [&[][..], &["--algorithm", "johnson"], &["--algorithm", "floyd-warshall"]] {
        let output = all_pairs(&path_search_fixture("negative-sp"), options);

        assert_eq!(output.status.code(), Some(0), "{options:?}");
        assert_eq!(text(&output.stdout), expected, "{options:?}");
    }
}

#[test]
fn all_pairs_name_their_algorithm_in_the_record() {
    let cases = [
        ("johnson", "path-search.johnson"),
        ("floyd-warshall", "path-search.floyd_warshall"),
    ];
    for (algorithm, id) in cases {
        let output = all_pairs(&tiny(), &["--algorithm", algorithm, "--json"]);

        assert_eq!(output.status.code(), Some(0));
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], id);
        // Nothing reaches node 4 from the first node.
        assert_eq!(record["solution"]["certificate"][3], "inf");
    }
}

#[test]
fn a_negative_cycle_is_infeasible_for_all_pairs() {
    for algorithm in ["johnson", "floyd-warshall"] {
        let output = all_pairs(&path_search_fixture("negative-cycle-sp"), &["--algorithm", algorithm]);

        assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT), "{algorithm}");
        assert_eq!(text(&output.stdout), "status: Infeasible\n");
    }
}

#[test]
fn all_pairs_refuse_weights_out_of_range() {
    let path = fixture("tests/fixtures/overflow-sp.dimacs");
    let output = all_pairs(&path, &[]);

    assert_fails_with(&output, "error: cannot solve");
    assert!(
        text(&output.stderr)
            .trim_end()
            .ends_with("the weights could overflow the cost type")
    );
}

fn hierarchy(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "hierarchy"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_hierarchy_finds_the_last_node_unreachable_by_default() {
    let output = hierarchy(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn the_hierarchy_prints_the_distance_and_the_edges_of_the_path() {
    let output = hierarchy(&tiny(), &["--target", "3"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 0 3\n");
}

#[test]
fn the_hierarchy_names_its_source_and_target_in_the_record() {
    let output = hierarchy(&tiny(), &["--source", "2", "--target", "1", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.contraction_hierarchy");
    assert_eq!(record["solver"]["configuration"]["source"], "2");
    assert_eq!(record["solver"]["configuration"]["target"], "1");
    assert_eq!(record["solution"]["cost"], 1);
    assert_eq!(record["solution"]["certificate"], json!([3, 4]));
}

#[test]
fn a_hierarchy_target_of_zero_is_a_usage_error() {
    assert_eq!(hierarchy(&tiny(), &["--target", "0"]).status.code(), Some(USAGE_EXIT));
}

#[test]
fn a_hierarchy_target_beyond_the_file_a_negative_weight_and_overflow_cannot_be_solved() {
    let cases = [
        (tiny(), "--target", "9", "the graph has 4 nodes and no node 8"),
        (
            path_search_fixture("negative-sp"),
            "--source",
            "1",
            "edge 2 has a negative weight",
        ),
        (
            fixture("tests/fixtures/overflow-sp.dimacs"),
            "--source",
            "1",
            "the weights could overflow the cost type",
        ),
    ];
    for (instance, option, value, reason) in cases {
        let output = hierarchy(&instance, &[option, value]);
        assert_fails_with(&output, "error: cannot solve");
        assert!(text(&output.stderr).trim_end().ends_with(reason), "{reason}");
    }
}

fn point_to_point(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "point-to-point"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn point_to_point_prints_the_distance_and_the_edges_with_either_algorithm() {
    for algorithm in ["bidirectional", "astar"] {
        let output = point_to_point(&tiny(), &["--target", "3", "--algorithm", algorithm]);

        assert_eq!(output.status.code(), Some(0), "{algorithm}");
        assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 0 3\n");
    }
}

#[test]
fn point_to_point_finds_the_last_node_unreachable_by_default() {
    let output = point_to_point(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn astar_names_its_zero_heuristic_in_the_record() {
    let output = point_to_point(
        &tiny(),
        &["--source", "2", "--target", "1", "--algorithm", "astar", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.astar");
    assert_eq!(record["solver"]["configuration"]["heuristic"], "zero");
    assert_eq!(record["solver"]["configuration"]["source"], "2");
    assert_eq!(record["solver"]["configuration"]["target"], "1");
    assert_eq!(record["solution"]["cost"], 1);
    assert_eq!(record["solution"]["certificate"], json!([3, 4]));
}

#[test]
fn bidirectional_is_the_default_point_to_point_algorithm() {
    let output = point_to_point(&tiny(), &["--target", "3", "--json"]);

    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.bidirectional");
}

#[test]
fn a_point_to_point_target_beyond_the_file_and_a_negative_weight_cannot_be_solved() {
    let cases = [
        (tiny(), "--target", "9", "the graph has 4 nodes and no target 8"),
        (
            path_search_fixture("negative-sp"),
            "--source",
            "1",
            "edge 2 has a negative weight",
        ),
    ];
    for algorithm in ["bidirectional", "astar"] {
        for (instance, option, value, reason) in &cases {
            let output = point_to_point(instance, &[option, value, "--algorithm", algorithm]);
            assert_fails_with(&output, "error: cannot solve");
            assert!(
                text(&output.stderr).trim_end().ends_with(reason),
                "{algorithm}: {reason}"
            );
        }
    }
}

fn yen(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "yen"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn yen_prints_the_paths_and_the_sum_of_their_lengths() {
    let output = yen(&tiny(), &["--target", "3", "-k", "2"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 8\nassignment: 2 0 3 2 0 2\n"
    );
}

#[test]
fn yen_records_its_default_k_and_finds_the_last_node_unreachable() {
    let output = yen(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.yen");
    assert_eq!(record["solver"]["configuration"]["k"], "10");
    assert_eq!(record["solver"]["configuration"]["target"], "last");
}

#[test]
fn a_yen_target_beyond_the_file_and_a_negative_weight_cannot_be_solved() {
    let cases = [
        (tiny(), "the graph has 4 nodes and no target 8"),
        (path_search_fixture("negative-sp"), "edge 2 has a negative weight"),
    ];
    for (instance, reason) in &cases {
        let output = yen(instance, &["--target", "9"]);
        assert_fails_with(&output, "error: cannot solve");
        assert!(text(&output.stderr).trim_end().ends_with(reason), "{reason}");
    }
}

fn min_mean_cycle(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "min-mean-cycle"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_min_mean_cycle_prints_the_mean_to_six_digits_and_the_edges() {
    let output = min_mean_cycle(&path_search_fixture("negative-cycle-sp"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: -0.500000\nassignment: 1 2\n"
    );
}

#[test]
fn the_min_mean_cycle_records_six_digits() {
    let output = min_mean_cycle(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.min_mean_cycle");
    assert_eq!(record["costs"]["digits"], 6);
    assert_eq!(record["solution"]["cost"], 1_000_000);
    assert_eq!(record["solution"]["certificate"], json!([0, 3, 4]));
}

#[test]
fn a_digraph_with_no_cycle_has_no_min_mean_cycle() {
    let output = min_mean_cycle(&path_search_fixture("dag-sp"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn the_min_mean_cycle_refuses_weights_out_of_range() {
    let output = min_mean_cycle(&fixture("tests/fixtures/overflow-sp.dimacs"), &[]);

    assert_fails_with(&output, "error: cannot solve");
    assert!(
        text(&output.stderr)
            .trim_end()
            .ends_with("the weights could overflow the cost type")
    );
}

fn min_ratio_cycle(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["path-search", "min-ratio-cycle"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_min_ratio_cycle_records_the_ratio_to_six_digits() {
    let output = min_ratio_cycle(&path_search_fixture("tiny-ratio"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "path-search.min_ratio_cycle");
    assert_eq!(record["costs"]["digits"], 6);
    assert_eq!(record["solution"]["cost"], 666_667);
    assert_eq!(record["solution"]["certificate"], json!([0, 1]));
}

#[test]
fn a_digraph_with_no_cycle_has_no_min_ratio_cycle() {
    let output = min_ratio_cycle(&path_search_fixture("dag-ratio"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn the_min_ratio_cycle_refuses_a_cycle_of_zero_total_time() {
    let output = min_ratio_cycle(&path_search_fixture("zero-time-ratio"), &[]);

    assert_fails_with(&output, "error: cannot solve");
    assert!(
        text(&output.stderr)
            .trim_end()
            .ends_with("a cycle of 2 edges through node 1 takes zero total time")
    );
}
