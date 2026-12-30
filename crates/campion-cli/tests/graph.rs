//! Runs `campion graph spanning-forest`, `campion graph bipartite-matching`,
//! `campion graph matching`, `campion graph assignment`,
//! `campion graph bottleneck-assignment`, `campion graph k-best-assignment`,
//! `campion graph max-flow`,
//! `campion graph global-min-cut`, `campion graph cut-tree`, `campion graph scc`,
//! `campion graph arborescence`, `campion graph dominators`, `campion graph two-sat`,
//! `campion graph euler`, `campion graph circulation`, `campion graph statistics`,
//! `campion graph degeneracy`,
//! `campion graph colouring`, `campion graph triangles`, `campion graph k-truss`,
//! `campion graph maximal-cliques`, `campion graph edge-colouring`, `campion graph chordal`,
//! `campion graph planarity` and `campion graph tree-decomposition` on instance files.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use campion_graph::formats::{pace_gr, pace_td};
use campion_graph::tree_decomposition::Instance;
use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;
const INFEASIBLE_EXIT: i32 = 3;

fn fixture(path: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(path)
}

fn tiny() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-edge.dimacs")
}

fn tiny_bipartite() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-bipartite.dimacs")
}

fn tiny_blossom() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-blossom.dimacs")
}

fn tiny_weighted() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-weighted.dimacs")
}

fn tiny_perfect() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-perfect.dimacs")
}

fn tiny_no_perfect() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-no-perfect.dimacs")
}

fn tiny_assignment() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-asn.dimacs")
}

fn flow_network() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/flow-max.dimacs")
}

fn cut_graph() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/cut-edge.dimacs")
}

fn cut_digraph() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/cut-sp.dimacs")
}

fn graph_command(command: &str, instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["graph", command])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn spanning_forest(instance: &Path, options: &[&str]) -> Output {
    graph_command("spanning-forest", instance, options)
}

fn bipartite_matching(instance: &Path, options: &[&str]) -> Output {
    graph_command("bipartite-matching", instance, options)
}

fn general_matching(instance: &Path, options: &[&str]) -> Output {
    graph_command("matching", instance, options)
}

fn assignment(instance: &Path, options: &[&str]) -> Output {
    graph_command("assignment", instance, options)
}

fn bottleneck_assignment(instance: &Path, options: &[&str]) -> Output {
    graph_command("bottleneck-assignment", instance, options)
}

fn k_best_assignment(instance: &Path, options: &[&str]) -> Output {
    graph_command("k-best-assignment", instance, options)
}

fn max_flow(instance: &Path, options: &[&str]) -> Output {
    graph_command("max-flow", instance, options)
}

fn scc(instance: &Path, options: &[&str]) -> Output {
    graph_command("scc", instance, options)
}

fn degeneracy(instance: &Path, options: &[&str]) -> Output {
    graph_command("degeneracy", instance, options)
}

fn colouring(instance: &Path, options: &[&str]) -> Output {
    graph_command("colouring", instance, options)
}

fn triangles(instance: &Path, options: &[&str]) -> Output {
    graph_command("triangles", instance, options)
}

fn k_truss(instance: &Path, options: &[&str]) -> Output {
    graph_command("k-truss", instance, options)
}

fn maximal_cliques(instance: &Path, options: &[&str]) -> Output {
    graph_command("maximal-cliques", instance, options)
}

fn edge_colouring(instance: &Path, options: &[&str]) -> Output {
    graph_command("edge-colouring", instance, options)
}

fn chordal(instance: &Path, options: &[&str]) -> Output {
    graph_command("chordal", instance, options)
}

fn planarity(instance: &str, options: &[&str]) -> Output {
    graph_command(
        "planarity",
        &fixture(&format!("../campion-graph/tests/fixtures/{instance}")),
        options,
    )
}

fn tree_decomposition(instance: &Path, options: &[&str]) -> Output {
    graph_command("tree-decomposition", instance, options)
}

fn arborescence(instance: &Path, options: &[&str]) -> Output {
    graph_command("arborescence", instance, options)
}

fn dominators(instance: &Path, options: &[&str]) -> Output {
    graph_command("dominators", instance, options)
}

fn tiny_arborescence() -> PathBuf {
    fixture("../campion-graph/tests/fixtures/tiny-arborescence.dimacs")
}

fn global_min_cut(instance: &Path, options: &[&str]) -> Output {
    graph_command("global-min-cut", instance, options)
}

fn cut_tree(instance: &Path, options: &[&str]) -> Output {
    graph_command("cut-tree", instance, options)
}

fn statistics(instance: &Path, options: &[&str]) -> Output {
    graph_command("statistics", instance, options)
}

fn text(bytes: &[u8]) -> &str {
    str::from_utf8(bytes).unwrap()
}

#[test]
fn reports_the_status_cost_and_edges() {
    let output = spanning_forest(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: -2\nassignment: 1 3\n");
}

#[test]
fn json_option_prints_the_run_record() {
    let output = spanning_forest(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["schema_version"], 5);
    assert_eq!(record["solver"]["id"], "graph.kruskal");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["instance"]["format"], "dimacs");
    assert_eq!(record["costs"], json!({ "type": "i64", "digits": 0 }));
    assert_eq!(record["solution"], json!({ "cost": -2, "certificate": [1, 3] }));
}

#[test]
fn every_algorithm_returns_the_same_forest_under_its_own_id() {
    for (algorithm, id) in [
        ("kruskal", "graph.kruskal"),
        ("filter-kruskal", "graph.filter_kruskal"),
        ("prim", "graph.prim"),
    ] {
        let output = spanning_forest(&tiny(), &["--algorithm", algorithm, "--json"]);

        assert_eq!(output.status.code(), Some(0), "{algorithm}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], id);
        assert_eq!(record["solution"], json!({ "cost": -2, "certificate": [1, 3] }));
    }
}

#[test]
fn an_unknown_algorithm_is_a_usage_error() {
    let output = spanning_forest(&tiny(), &["--algorithm", "boruvka"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn a_total_that_overflows_is_an_error() {
    for algorithm in ["kruskal", "filter-kruskal", "prim"] {
        let output = spanning_forest(&fixture("tests/fixtures/overflow.dimacs"), &["--algorithm", algorithm]);

        assert_eq!(output.status.code(), Some(ERROR_EXIT));
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(error.starts_with("error: cannot solve"), "{error}");
        assert!(error.contains("overflows"), "{error}");
    }
}

#[test]
fn a_file_of_another_format_is_an_error() {
    let output = spanning_forest(&fixture("../campion-pbqp/tests/fixtures/tiny.pbqp"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

#[test]
fn a_matching_reports_its_size_and_edges() {
    let output = bipartite_matching(&tiny_bipartite(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 2\nassignment: 0 2\n");
}

#[test]
fn a_matching_json_option_prints_the_run_record() {
    let output = bipartite_matching(&tiny_bipartite(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.hopcroft_karp");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 2);
    assert_eq!(record["solution"], json!({ "cost": 2, "certificate": [0, 2] }));
}

#[test]
fn a_graph_that_is_not_bipartite_is_an_error() {
    let output = bipartite_matching(&fixture("tests/fixtures/triangle.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("odd cycle"), "{error}");
}

#[test]
fn an_unknown_matching_option_is_a_usage_error() {
    let output = bipartite_matching(&tiny_bipartite(), &["--algorithm", "kruskal"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn a_general_matching_reports_its_size_and_edges() {
    let output = general_matching(&tiny_blossom(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 3 5 6\n");
}

#[test]
fn a_general_matching_json_option_prints_the_run_record() {
    let output = general_matching(&tiny_blossom(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.edmonds");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 3);
    assert_eq!(record["solution"], json!({ "cost": 3, "certificate": [3, 5, 6] }));
}

#[test]
fn a_general_matching_solves_a_graph_that_is_not_bipartite() {
    let output = general_matching(&fixture("tests/fixtures/triangle.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("cost: 1\n"));
}

#[test]
fn an_unknown_general_matching_option_is_a_usage_error() {
    let output = general_matching(&tiny_blossom(), &["--algorithm", "kruskal"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn a_general_matching_of_an_unreadable_file_is_an_error() {
    let output = general_matching(&fixture("tests/fixtures/missing.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot open"), "{error}");
}

#[test]
fn a_weighted_matching_reports_its_weight_and_edges() {
    let output = general_matching(&tiny_weighted(), &["--weighted"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 10\nassignment: 2\n");
}

#[test]
fn a_weighted_matching_of_maximum_cardinality_trades_weight_for_size() {
    let output = general_matching(&tiny_weighted(), &["--weighted", "--max-cardinality"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 2\nassignment: 0 4\n");
}

#[test]
fn a_weighted_matching_json_option_prints_the_run_record() {
    let output = general_matching(&tiny_weighted(), &["--weighted", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.weighted_blossom");
    assert_eq!(record["solver"]["configuration"]["mode"], "maximum_weight");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 10);
    assert_eq!(record["solution"], json!({ "cost": 10, "certificate": [2] }));
}

#[test]
fn a_maximum_cardinality_json_option_records_the_mode() {
    let output = general_matching(&tiny_weighted(), &["--weighted", "--max-cardinality", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.weighted_blossom");
    assert_eq!(record["solver"]["configuration"]["mode"], "maximum_cardinality");
    assert_eq!(record["solution"], json!({ "cost": 2, "certificate": [0, 4] }));
}

#[test]
fn maximum_cardinality_needs_the_weighted_option() {
    let output = general_matching(&tiny_weighted(), &["--max-cardinality"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn a_weighted_matching_that_could_overflow_is_an_error() {
    for options in [&["--weighted"][..], &["--weighted", "--perfect"]] {
        let output = general_matching(&fixture("tests/fixtures/overflow.dimacs"), options);

        assert_eq!(output.status.code(), Some(ERROR_EXIT));
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(error.starts_with("error: cannot solve"), "{error}");
        assert!(error.contains("cost range"), "{error}");
    }
}

#[test]
fn a_perfect_matching_takes_the_lighter_edges() {
    let output = general_matching(&tiny_perfect(), &["--weighted", "--perfect"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 7\nassignment: 4 5\n");
}

#[test]
fn a_perfect_matching_json_option_records_the_mode() {
    let output = general_matching(&tiny_perfect(), &["--weighted", "--perfect", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.weighted_blossom");
    assert_eq!(record["solver"]["configuration"]["mode"], "minimum_perfect");
    assert_eq!(record["solution"], json!({ "cost": 7, "certificate": [4, 5] }));
}

#[test]
fn a_graph_with_no_perfect_matching_has_its_own_exit_code() {
    let output = general_matching(&tiny_no_perfect(), &["--weighted", "--perfect"]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn perfect_needs_the_weighted_option() {
    let output = general_matching(&tiny_perfect(), &["--perfect"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn perfect_and_maximum_cardinality_exclude_each_other() {
    let output = general_matching(&tiny_perfect(), &["--weighted", "--perfect", "--max-cardinality"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
    assert_eq!(text(&output.stdout), "");
}

#[test]
fn an_assignment_reports_its_cost_and_edges() {
    let output = assignment(&tiny_assignment(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 0 1\n");
}

#[test]
fn an_assignment_json_option_prints_the_run_record() {
    let output = assignment(&tiny_assignment(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.assignment");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["bound"], 3);
    assert_eq!(record["solution"], json!({ "cost": 3, "certificate": [0, 1] }));
}

#[test]
fn an_infeasible_assignment_has_its_own_exit_code() {
    let output = assignment(&fixture("tests/fixtures/infeasible-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn an_assignment_that_could_overflow_is_an_error() {
    let output = assignment(&fixture("tests/fixtures/overflow-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("overflow"), "{error}");
}

#[test]
fn an_assignment_of_a_file_of_another_format_is_an_error() {
    let output = assignment(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// The least-cost assignment of the fixture, edges 0 and 1, has a largest cost of 5.
#[test]
fn a_bottleneck_assignment_reports_its_largest_cost_and_edges() {
    let output = bottleneck_assignment(&fixture("../campion-graph/tests/fixtures/bottleneck-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 3\nassignment: 2 3\n");
}

#[test]
fn a_bottleneck_assignment_json_option_prints_its_id() {
    let output = bottleneck_assignment(
        &fixture("../campion-graph/tests/fixtures/bottleneck-asn.dimacs"),
        &["--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.bottleneck_assignment");
    assert_eq!(record["solution"], json!({ "cost": 3, "certificate": [2, 3] }));
}

#[test]
fn an_infeasible_bottleneck_assignment_has_its_own_exit_code() {
    let output = bottleneck_assignment(&fixture("tests/fixtures/infeasible-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

/// The fixture's assignments cost 3, 6 and 6, and the second differs from the first
/// only in a parallel arc.
#[test]
fn a_k_best_assignment_reports_the_sum_of_the_costs_and_every_assignment() {
    let output = k_best_assignment(&fixture("../campion-graph/tests/fixtures/k-best-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 15\nassignment: 2 0 2 2 1 2 2 3 4\n"
    );
}

#[test]
fn a_k_best_assignment_json_option_prints_its_id_and_k() {
    let output = k_best_assignment(
        &fixture("../campion-graph/tests/fixtures/k-best-asn.dimacs"),
        &["--json", "-k", "2"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.k_best_assignment");
    assert_eq!(record["solver"]["configuration"]["k"], "2");
    assert_eq!(
        record["solution"],
        json!({ "cost": 9, "certificate": [2, 0, 2, 2, 1, 2] })
    );
}

#[test]
fn a_k_best_assignment_needs_k_of_at_least_one() {
    let output = k_best_assignment(
        &fixture("../campion-graph/tests/fixtures/k-best-asn.dimacs"),
        &["--k", "0"],
    );

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

#[test]
fn an_infeasible_k_best_assignment_has_its_own_exit_code() {
    let output = k_best_assignment(&fixture("tests/fixtures/infeasible-asn.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_max_flow_reports_its_value_and_flows() {
    let output = max_flow(&flow_network(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 5\nassignment: 3 2 1 2 3\n"
    );
}

#[test]
fn a_max_flow_json_option_prints_the_run_record() {
    let output = max_flow(&flow_network(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.dinic");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["certificate"], json!([3, 2, 1, 2, 3]));
}

#[test]
fn an_infeasible_max_flow_has_its_own_exit_code() {
    let output = max_flow(&fixture("../campion-graph/tests/fixtures/tiny-max.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_max_flow_that_could_overflow_is_an_error() {
    let output = max_flow(&fixture("tests/fixtures/overflow-max.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("overflow"), "{error}");
}

/// The fixture's flow saturates every arc, so both algorithms report the same one.
#[test]
fn push_relabel_reports_dinics_value_and_flows_with_either_selection() {
    for options in [
        &["--algorithm", "push-relabel"][..],
        &["--algorithm", "push-relabel", "--fifo"],
    ] {
        let output = max_flow(&flow_network(), options);

        assert_eq!(output.status.code(), Some(0), "{options:?}");
        assert_eq!(
            text(&output.stdout),
            "status: Optimal\ncost: 5\nassignment: 3 2 1 2 3\n"
        );
    }
}

#[test]
fn a_push_relabel_json_option_prints_its_id_and_mode() {
    let output = max_flow(&flow_network(), &["--algorithm", "push-relabel", "--fifo", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.push_relabel");
    assert_eq!(record["solver"]["configuration"]["mode"], "fifo");
    assert_eq!(record["solution"]["cost"], 5);
}

#[test]
fn an_infeasible_push_relabel_has_its_own_exit_code() {
    let output = max_flow(
        &fixture("../campion-graph/tests/fixtures/tiny-max.dimacs"),
        &["--algorithm", "push-relabel"],
    );

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn fifo_without_push_relabel_is_refused() {
    for options in [&["--fifo"][..], &["--algorithm", "dinic", "--fifo"]] {
        let output = max_flow(&flow_network(), options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
        let error = text(&output.stderr);
        assert!(error.contains("--fifo applies only to push-relabel"), "{error}");
    }
}

#[test]
fn a_max_flow_of_a_file_of_another_format_is_an_error() {
    let output = max_flow(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

#[test]
fn a_global_min_cut_reports_its_value_and_side() {
    let output = global_min_cut(&cut_graph(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\nassignment: false false true true false false true true\n"
    );
}

#[test]
fn a_global_min_cut_json_option_prints_the_run_record() {
    let output = global_min_cut(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.stoer_wagner");
    assert_eq!(record["status"], "optimal");
    assert_eq!(
        record["solution"]["certificate"],
        json!([false, false, true, true, false, false, true, true])
    );
}

#[test]
fn an_infeasible_global_min_cut_has_its_own_exit_code() {
    let output = global_min_cut(&fixture("../campion-graph/tests/fixtures/infinite-edge.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_global_min_cut_that_could_overflow_is_an_error() {
    let output = global_min_cut(&fixture("tests/fixtures/overflow.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("overflow"), "{error}");
}

#[test]
fn a_global_min_cut_of_a_negative_weight_is_an_error() {
    let output = global_min_cut(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
}

#[test]
fn hao_orlin_reports_the_cut_of_a_digraph() {
    let output = global_min_cut(&cut_digraph(), &["--algorithm", "hao-orlin"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\nassignment: true true true false false false\n"
    );
}

#[test]
fn hao_orlin_json_option_prints_the_run_record() {
    let output = global_min_cut(&cut_digraph(), &["--algorithm", "hao-orlin", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.hao_orlin");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 4);
}

#[test]
fn hao_orlin_finds_stoer_and_wagners_value_on_a_graph() {
    let output = global_min_cut(&cut_graph(), &["--algorithm", "hao-orlin", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.hao_orlin");
    assert_eq!(record["solution"]["cost"], 4);
}

#[test]
fn stoer_wagner_is_the_default_and_refuses_a_digraph() {
    let output = global_min_cut(&cut_graph(), &["--algorithm", "stoer-wagner", "--json"]);
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.stoer_wagner");

    let output = global_min_cut(&cut_digraph(), &[]);
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
}

#[test]
fn a_cut_tree_reports_its_total_and_tree() {
    let output = cut_tree(&fixture("../campion-graph/tests/fixtures/two-triangles.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 41\nassignment: 0 10 0 10 2 1 3 10 3 10\n"
    );
}

#[test]
fn a_cut_tree_json_option_prints_the_run_record() {
    let output = cut_tree(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.cut_tree");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["certificate"].as_array().unwrap().len(), 14);
}

#[test]
fn a_cut_tree_of_an_infinite_weight_is_an_error() {
    let output = cut_tree(&fixture("../campion-graph/tests/fixtures/infinite-edge.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
}

#[test]
fn a_cut_tree_that_could_overflow_is_an_error() {
    let output = cut_tree(&fixture("tests/fixtures/overflow.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
    assert!(error.contains("overflow"), "{error}");
}

#[test]
fn a_cut_tree_of_a_negative_weight_is_an_error() {
    let output = cut_tree(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
}

#[test]
fn scc_reports_the_component_count_and_labels() {
    let output = scc(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 2\nassignment: 1 1 0\n"
    );
}

#[test]
fn an_scc_json_option_prints_the_run_record() {
    let output = scc(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.scc");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["certificate"], json!([1, 1, 0]));
}

#[test]
fn scc_refuses_a_file_of_another_form() {
    let output = scc(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// `tiny-edge.dimacs` is a triangle of nodes 0, 1 and 3, with a parallel edge, and node 2
/// with only a self-loop.
#[test]
fn degeneracy_reports_the_core_numbers_and_the_order() {
    let output = degeneracy(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 2\nassignment: 2 2 0 2 2 3 1 0\n"
    );
}

#[test]
fn a_degeneracy_json_option_prints_the_run_record() {
    let output = degeneracy(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.degeneracy");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["certificate"], json!([2, 2, 0, 2, 2, 3, 1, 0]));
}

#[test]
fn degeneracy_refuses_a_file_of_another_form() {
    let output = degeneracy(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// The triangle of `tiny-edge.dimacs` needs three colours, and isolated node 2 takes the
/// first. The triangle is also the greedy clique, which ends the assignment.
#[test]
fn colouring_runs_dsatur_by_default_and_proves_the_triangle_optimal() {
    let output = colouring(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\nassignment: 0 1 0 2 0 1 3\n"
    );
}

#[test]
fn a_colouring_algorithm_option_selects_each_heuristic() {
    for (algorithm, configuration) in [
        ("dsatur", "dsatur"),
        ("largest-first", "largest_first"),
        ("smallest-last", "smallest_last"),
        ("rlf", "rlf"),
    ] {
        let output = colouring(&tiny(), &["--algorithm", algorithm, "--json"]);

        assert_eq!(output.status.code(), Some(0), "{algorithm}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], "graph.dsatur");
        assert_eq!(record["solver"]["configuration"]["algorithm"], configuration);
        assert_eq!(record["status"], "optimal");
        assert_eq!(record["solution"]["cost"], 3);
        assert_eq!(record["bound"], 3);
    }
}

#[test]
fn colouring_refuses_a_file_of_another_form() {
    let output = colouring(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// `tiny-edge.dimacs` has one triangle, of nodes 0, 1 and 3, through a parallel edge. The
/// Python and C++ tests of `triangle_counts` expect the same counts.
#[test]
fn triangles_reports_the_count_and_each_node_s_triangles() {
    let output = triangles(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 1\nassignment: 1 1 0 1\n"
    );
}

#[test]
fn a_triangles_json_option_prints_the_run_record() {
    let output = triangles(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.triangles");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 4);
    assert_eq!(record["solution"]["certificate"], json!([1, 2, 1, 2, 2, 1, 2, 1]));
}

#[test]
fn triangles_refuses_a_file_of_another_form() {
    let output = triangles(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// The triangle of `tiny-edge.dimacs` is its 3-truss, and the self-loop at node 2 has no
/// truss number, which the certificate writes as 0. The peeling order follows, a pair
/// of nodes counted from zero for each pair: 1-3, 0-3 and 0-1.
#[test]
fn k_truss_reports_the_largest_truss_and_each_edge_s_number() {
    let output = k_truss(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 3\nassignment: 3 3 0 3 3 1 3 0 3 0 1\n"
    );
}

#[test]
fn a_k_truss_json_option_prints_the_run_record() {
    let output = k_truss(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.k_truss");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 3);
    // Four triangles hold every edge but 2-3 and 6-7, counting nodes from one. The
    // peeling order follows as pairs of nodes counted from zero, which the Python and C++
    // tests of `truss_decomposition` expect too.
    let certificate = record["solution"]["certificate"].as_array().unwrap();
    assert_eq!(
        certificate[..12],
        json!([3, 3, 2, 3, 3, 3, 3, 3, 3, 3, 2, 3]).as_array().unwrap()[..]
    );
    let order = json!([5, 6, 1, 2, 6, 7, 3, 6, 4, 5, 1, 4, 3, 7, 2, 6, 2, 3, 1, 5, 0, 4, 0, 1]);
    assert_eq!(certificate[12..], order.as_array().unwrap()[..]);
}

#[test]
fn k_truss_refuses_a_file_of_another_form() {
    let output = k_truss(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// `tiny-edge.dimacs` has two maximal cliques, the triangle of nodes 0, 1 and 3, through a
/// parallel edge, and node 2, which has only a self-loop.
#[test]
fn maximal_cliques_reports_the_count_and_the_cliques_of_each_size() {
    let output = maximal_cliques(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 2\nassignment: 0 1 0 1\n"
    );
}

/// Stoer and Wagner's graph has four triangles, and its edges 2-3 and 6-7, counting nodes
/// from one, are in none.
#[test]
fn a_maximal_cliques_json_option_prints_the_run_record() {
    let output = maximal_cliques(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.maximal_cliques");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 6);
    assert_eq!(record["solution"]["certificate"], json!([0, 0, 2, 4]));
}

/// The edges of `tiny-bipartite.dimacs`, whose infinite one counts here, have maximum degree
/// 3, and the fourth is a self-loop, which has no colour.
#[test]
fn edge_colouring_reports_the_colours() {
    let output = edge_colouring(&fixture("../campion-graph/tests/fixtures/tiny-bipartite.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\nassignment: 0 2 0 -1 1\n"
    );
}

/// Stoer and Wagner's graph has maximum degree 4, and its colouring takes one colour more.
#[test]
fn an_edge_colouring_json_option_prints_the_run_record() {
    let output = edge_colouring(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.edge_colouring");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["bound"], 4);
    assert_eq!(record["solution"]["cost"], 5);
    assert_eq!(
        record["solution"]["certificate"],
        json!([2, 0, 1, 3, 0, 4, 0, 1, 0, 1, 2, 3])
    );
}

/// `tiny-edge.dimacs` has a triangle with a parallel edge.
#[test]
fn edge_colouring_refuses_parallel_edges_beside_an_odd_cycle() {
    let output = edge_colouring(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(
        error.contains("edges 0 and 1 are parallel, and the graph is not bipartite"),
        "{error}"
    );
}

/// `tiny-edge.dimacs` is a triangle of nodes 0, 1 and 3, through a parallel edge, and node
/// 2 with a self-loop, so it is chordal. The elimination order fills the assignment's first
/// four entries, and the triangle follows.
#[test]
fn chordal_reports_the_order_and_the_largest_clique() {
    let output = chordal(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\nassignment: 2 1 3 0 0 1 3\n"
    );
}

/// Nodes 1, 2, 6 and 5 of `cut-edge.dimacs`, counting from zero, form a cycle with no
/// chord.
#[test]
fn a_graph_that_is_not_chordal_exits_as_infeasible() {
    let output = chordal(&cut_graph(), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn a_chordal_json_option_prints_the_run_record() {
    let output = chordal(&tiny(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.chordal");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 3);
}

#[test]
fn chordal_refuses_a_file_of_another_form() {
    let output = chordal(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// `tiny-edge.dimacs` is a triangle of nodes 0, 1 and 3, through a parallel edge, and node 2
/// with a self-loop. The assignment holds the arcs around each node, three around node 0.
#[test]
fn planarity_prints_the_faces_and_the_arcs_around_each_node() {
    let output = planarity("tiny-edge.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 4\nassignment: 0 3 8 2 1 7 4 5 9 6\n"
    );
}

#[test]
fn a_graph_that_is_not_planar_exits_as_infeasible() {
    let output = planarity("kuratowski-edge.dimacs", &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(
        text(&output.stdout),
        "status: Infeasible\nevidence: kuratowski_subdivision\n"
    );
}

/// The last two edges of the file are a parallel one and one to a node of degree one, and
/// every other edge is on a path between two of nodes 1 to 6.
#[test]
fn a_planarity_json_option_prints_the_record_with_the_subdivision() {
    let output = planarity("kuratowski-edge.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.planarity");
    assert_eq!(record["status"], "infeasible");
    assert_eq!(
        record["evidence"],
        json!({
            "kind": "kuratowski_subdivision",
            "payload": { "graph": "K3,3", "edges": [0, 1, 2, 3, 4, 5, 6, 7, 8, 9] }
        })
    );
}

#[test]
fn planarity_refuses_a_file_of_another_form() {
    let output = planarity("tiny-sp.dimacs", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

/// Each tiny fixture holds the graph of `tiny-edge.dimacs`, but the METIS files have
/// no self-loop, which does not change the triangles.
#[test]
fn triangles_reads_every_graph_layout() {
    for name in [
        "tiny-snap.txt",
        "tiny-konect.edges",
        "tiny-general.mtx",
        "tiny-symmetric.mtx",
        "tiny.graph",
        "tiny-weighted.metis",
    ] {
        let output = triangles(&fixture(&format!("../campion-graph/tests/fixtures/{name}")), &[]);

        assert_eq!(output.status.code(), Some(0), "{name}");
        assert_eq!(
            text(&output.stdout),
            "status: Feasible\nsummary: 1\nassignment: 1 1 0 1\n",
            "{name}"
        );
    }
}

#[test]
fn triangles_refuses_a_file_whose_layout_it_cannot_tell() {
    let output = triangles(&fixture("tests/fixtures/edge-list.dat"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.contains("cannot tell the layout of a `.dat` file"), "{error}");
}

/// The triangle of nodes 0, 1 and 3 in `tiny-edge.dimacs` needs no fill, so min-fill
/// eliminates the nodes by id, and its width 2 meets the degeneracy.
#[test]
fn tree_decomposition_runs_min_fill_by_default_and_proves_the_width_optimal() {
    let output = tree_decomposition(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 2\nassignment: 0 1 2 3\n");
}

#[test]
fn a_tree_decomposition_algorithm_option_selects_each_heuristic() {
    for (algorithm, id, order) in [
        ("min-fill", "graph.min_fill", [0, 1, 2, 3]),
        ("min-degree", "graph.min_degree", [2, 0, 1, 3]),
    ] {
        let output = tree_decomposition(&tiny(), &["--algorithm", algorithm, "--json"]);

        assert_eq!(output.status.code(), Some(0), "{algorithm}");
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], id);
        assert_eq!(record["status"], "optimal");
        assert_eq!(record["solution"], json!({ "cost": 2, "certificate": order }));
    }
}

#[test]
fn tree_decomposition_gives_a_pace_graph_the_width_of_its_dimacs_twin() {
    for algorithm in ["min-fill", "min-degree"] {
        let options = ["--algorithm", algorithm, "--json"];
        let pace = tree_decomposition(&fixture("../campion-graph/tests/fixtures/tiny.gr"), &options);
        let dimacs = tree_decomposition(&cut_graph(), &options);

        assert_eq!(pace.status.code(), Some(0), "{algorithm}");
        let pace: Value = serde_json::from_slice(&pace.stdout).unwrap();
        let dimacs: Value = serde_json::from_slice(&dimacs.stdout).unwrap();
        assert_eq!(pace["solution"]["cost"], 2, "{algorithm}");
        assert_eq!(pace["solution"], dimacs["solution"], "{algorithm}");
    }
}

#[test]
fn a_written_tree_decomposition_reads_back_valid_and_as_wide_as_reported() {
    let instance = fixture("../campion-graph/tests/fixtures/tiny.gr");
    let graph = pace_gr::read(&fs::read(&instance).unwrap()).unwrap();
    for algorithm in ["min-fill", "min-degree"] {
        let output = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("tiny-{algorithm}.td"));
        let options = ["--algorithm", algorithm, "--td", output.to_str().unwrap()];

        let run = tree_decomposition(&instance, &options);

        assert_eq!(run.status.code(), Some(0), "{algorithm}");
        assert!(text(&run.stdout).contains("cost: 2\n"), "{algorithm}");
        let read = pace_td::read(&fs::read(&output).unwrap()).unwrap();
        assert_eq!(read.node_count, 8);
        assert_eq!(read.decomposition.width(), 2);
        assert_eq!(
            Instance::new(&graph).check_tree_decomposition(&read.decomposition),
            Ok(())
        );
    }
}

#[test]
fn tree_decomposition_reports_a_td_file_it_cannot_write() {
    let missing = Path::new(env!("CARGO_TARGET_TMPDIR")).join("missing/tiny.td");

    let output = tree_decomposition(&tiny(), &["--td", missing.to_str().unwrap()]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot write"), "{error}");
    assert!(output.stdout.is_empty());
}

#[test]
fn tree_decomposition_refuses_a_file_of_another_form() {
    let output = tree_decomposition(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

#[test]
fn arborescence_starts_from_the_first_node_by_default() {
    let output = arborescence(&tiny_arborescence(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 13\nassignment: 0 2 3 5\n");
}

#[test]
fn an_arborescence_root_counts_nodes_from_one() {
    let output = arborescence(&tiny_arborescence(), &["--root", "3"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 9\nassignment: 2 3 5 8\n");
}

#[test]
fn an_arborescence_json_option_prints_the_run_record() {
    let output = arborescence(&tiny_arborescence(), &["--root", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.arborescence");
    assert_eq!(record["solver"]["configuration"]["root"], "3");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["certificate"], json!([2, 3, 5, 8]));
}

#[test]
fn an_unreachable_node_exits_as_infeasible() {
    let output = arborescence(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn an_arborescence_root_beyond_the_file_cannot_be_solved() {
    let output = arborescence(&tiny_arborescence(), &["--root", "6"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
}

#[test]
fn an_arborescence_root_of_zero_is_a_usage_error() {
    let output = arborescence(&tiny_arborescence(), &["--root", "0"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

#[test]
fn arborescence_refuses_a_file_of_another_form() {
    let output = arborescence(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

#[test]
fn statistics_ignore_loops_and_count_parallel_edges_once() {
    let output = statistics(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(0));
    let expected = "nodes: 4\nedges: 3\ndegrees: 2 2 0 2\nhistogram: 1 0 3\nminimum: 0\nmaximum: 2\n\
                    mean: 3/2\nassortativity: none\nclustering: 1 1 0 1\naverage clustering: 0.75\n\
                    transitivity: 1\n";
    assert_eq!(text(&output.stdout), expected);
}

#[test]
fn statistics_json_option_prints_exact_ratios() {
    let output = statistics(&cut_graph(), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let values: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(values["degrees"], json!([2, 4, 3, 3, 3, 3, 4, 2]));
    assert_eq!(values["histogram"], json!([0, 0, 2, 4, 2]));
    assert_eq!(
        values["mean"],
        json!({ "numerator": 3, "denominator": 1, "value": 3.0 })
    );
    let assortativity = json!({ "numerator": -7, "denominator": 17, "value": -7.0 / 17.0 });
    assert_eq!(values["assortativity"], assortativity);
    // serde_json parses a float to within a unit in the last place, so floats compare
    // within a tolerance.
    let close = |value: &Value, expected: f64| (value.as_f64().unwrap() - expected).abs() < 1e-15;
    // The Python and C++ tests of `clustering` expect the same exact ratios.
    let local = |ratio: &Value| (ratio["numerator"].clone(), ratio["denominator"].clone());
    let clustering: Vec<_> = values["clustering"].as_array().unwrap().iter().map(local).collect();
    let expected = [(1, 1), (1, 3), (1, 3), (2, 3), (2, 3), (1, 3), (1, 3), (1, 1)];
    assert_eq!(
        clustering,
        expected.map(|(numerator, denominator)| (json!(numerator), json!(denominator)))
    );
    assert!(close(&values["average_clustering"], 7.0 / 12.0));
    assert_eq!(values["transitivity"]["numerator"], 6);
    assert_eq!(values["transitivity"]["denominator"], 13);
    assert!(close(&values["transitivity"]["value"], 6.0 / 13.0));
}

/// From node 1 of `tiny-arborescence.dimacs`, every path passes through node 3, which
/// dominates nodes 2, 4 and 5. From node 3, node 1 is entered from node 4 alone.
#[test]
fn dominators_start_from_the_first_node_by_default() {
    let output = dominators(&tiny_arborescence(), &[]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = text(&output.stdout);
    assert!(
        stdout.starts_with("status: Feasible\nsummary: 7\nassignment: -1 2 0 2 2 0 "),
        "{stdout}"
    );
}

#[test]
fn a_dominators_root_counts_nodes_from_one() {
    let output = dominators(&tiny_arborescence(), &["--root", "3"]);

    assert_eq!(output.status.code(), Some(0));
    let stdout = text(&output.stdout);
    assert!(
        stdout.starts_with("status: Feasible\nsummary: 5\nassignment: 3 2 -1 2 2 2 "),
        "{stdout}"
    );
}

#[test]
fn a_dominators_json_option_prints_the_run_record() {
    let output = dominators(&fixture("../campion-graph/tests/fixtures/tiny-sp.dimacs"), &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.dominators");
    assert_eq!(record["solver"]["configuration"]["root"], "1");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 1);
    assert_eq!(record["solution"]["certificate"], json!([-1, 0, -1, 0, 1]));
}

#[test]
fn a_dominators_root_beyond_the_file_cannot_be_solved() {
    let output = dominators(&tiny_arborescence(), &["--root", "6"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot solve"), "{error}");
}

#[test]
fn a_dominators_root_of_zero_is_a_usage_error() {
    let output = dominators(&tiny_arborescence(), &["--root", "0"]);

    assert_eq!(output.status.code(), Some(USAGE_EXIT));
}

#[test]
fn dominators_refuse_a_file_of_another_form() {
    let output = dominators(&tiny(), &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

fn two_sat(instance: &str, options: &[&str]) -> Output {
    graph_command(
        "two-sat",
        &fixture(&format!("../campion-graph/tests/fixtures/{instance}")),
        options,
    )
}

/// `tiny-cnf.dimacs` forces x3 false with a unit clause, then x1 false and x2 true.
#[test]
fn two_sat_prints_the_only_satisfying_assignment() {
    let output = two_sat("tiny-cnf.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 0\nassignment: false true false\n"
    );
}

#[test]
fn a_two_sat_json_option_prints_the_run_record() {
    let output = two_sat("tiny-cnf.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.two_sat");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 0);
    assert_eq!(record["solution"]["certificate"], json!([false, true, false]));
}

#[test]
fn an_unsatisfiable_formula_is_infeasible() {
    let output = two_sat("unsatisfiable-cnf.dimacs", &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert!(text(&output.stdout).starts_with("status: Infeasible\n"));
}

#[test]
fn two_sat_refuses_a_clause_of_three_literals() {
    let output = two_sat("three-literal-cnf.dimacs", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
    assert!(error.contains("clause 2, `1 2 3 0`, has 3 literals"), "{error}");
}

fn euler(instance: &str, options: &[&str]) -> Output {
    graph_command(
        "euler",
        &fixture(&format!("../campion-graph/tests/fixtures/{instance}")),
        options,
    )
}

/// Nodes 3 and 4 of `two-triangles.dimacs` are odd, so the trail runs from node 3 round
/// both triangles to node 4. Arc `2e` traverses edge `e` forward and `2e + 1` back.
#[test]
fn euler_prints_a_trail_of_a_p_edge_graph() {
    let output = euler("two-triangles.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 7\nassignment: 4 0 2 12 6 8 10\n"
    );
}

#[test]
fn euler_prints_a_trail_of_a_p_sp_digraph_as_its_json_run_record() {
    let output = euler("tiny-euler-sp.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.euler");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 5);
    assert_eq!(record["solution"]["certificate"], json!([0, 8, 2, 4, 6]));
}

/// The self-loop on node 3 of `tiny-edge.dimacs` lies apart from the other edges.
#[test]
fn a_graph_without_an_euler_trail_is_infeasible() {
    let output = euler("tiny-edge.dimacs", &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert!(text(&output.stdout).starts_with("status: Infeasible\n"));
}

#[test]
fn euler_refuses_a_file_of_another_form() {
    let output = euler("tiny-max.dimacs", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
}

fn circulation(instance: &str, options: &[&str]) -> Output {
    graph_command(
        "circulation",
        &fixture(&format!("../campion-graph/tests/fixtures/{instance}")),
        options,
    )
}

/// `tiny-min.dimacs` sends 3 units from node 1 to node 3: 1 by way of node 2, which its
/// lower bound asks for, and 2 along the second parallel arc.
#[test]
fn circulation_prints_a_flow_within_the_bounds() {
    let output = circulation("tiny-min.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 0\nassignment: 1 1 0 2\n"
    );
}

#[test]
fn a_circulation_json_option_prints_the_run_record() {
    let output = circulation("tiny-min.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "graph.circulation");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["cost"], 0);
    assert_eq!(record["solution"]["certificate"], json!([1, 1, 0, 2]));
}

#[test]
fn a_circulation_shortfall_is_infeasible() {
    let output = circulation("infeasible-min.dimacs", &[]);

    assert_eq!(output.status.code(), Some(INFEASIBLE_EXIT));
    assert_eq!(text(&output.stdout), "status: Infeasible\n");
}

#[test]
fn circulation_refuses_supplies_that_do_not_sum_to_zero() {
    let output = circulation("unbalanced-min.dimacs", &[]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: cannot read"), "{error}");
    assert!(error.contains("the supplies sum to 1, not zero"), "{error}");
}
