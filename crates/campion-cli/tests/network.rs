//! Runs `campion network diameter`, `campion network eccentricity`,
//! `campion network closeness`, `campion network betweenness`, `campion network pagerank`, `campion network eigenvector`, `campion network katz`, `campion network hits`,
//! `campion network louvain` and `campion network leiden` on instance files.

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;

fn network_fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("../campion-network/tests/fixtures/{name}"))
}

fn diameter(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "diameter"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

/// Asserts that `output` is a failure with an error message that contains `part`.
fn assert_fails_with(output: &Output, part: &str) {
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert_eq!(text(&output.stdout), "");
    let error = text(&output.stderr);
    assert!(error.starts_with("error: ") && error.contains(part), "{error}");
}

#[test]
fn the_diameter_of_an_edge_list_counts_edges() {
    let output = diameter("cycle-with-pendant.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\npair: 1 6\nsearches: 7\n"
    );
}

#[test]
fn the_diameter_ignores_weights_parallel_edges_and_self_loops() {
    let output = diameter("multigraph-path.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\npair: 3 0\nsearches: 6\n"
    );
}

#[test]
fn the_json_option_prints_the_run_record() {
    let output = diameter("multigraph-path.dimacs", &["--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "network.diameter");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 3);
    assert_eq!(
        record["solution"]["certificate"],
        json!({ "pair": [3, 0], "searches": 6 })
    );
}

#[test]
fn the_weighted_option_takes_the_lightest_parallel_edge() {
    let output = diameter("multigraph-path.dimacs", &["--weighted"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 9\npair: 3 0\nsearches: 6\n"
    );
    let record: Value =
        serde_json::from_slice(&diameter("multigraph-path.dimacs", &["--weighted", "--json"]).stdout).unwrap();
    assert_eq!(record["solver"]["configuration"]["weighted"], "true");
    assert_eq!(record["solution"]["cost"], 9);
}

#[test]
fn the_diameter_of_a_p_sp_file_follows_the_arcs() {
    let output = diameter("chorded-cycle.dimacs", &[]);
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 3\npair: 1 0\nsearches: 4\n"
    );

    let output = diameter("chorded-cycle.dimacs", &["--weighted"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 7\npair: 0 3\nsearches: 4\n"
    );
}

#[test]
fn a_graph_without_a_diameter_is_an_error() {
    assert_fails_with(&diameter("disconnected.txt", &[]), "not connected");
    assert_fails_with(&diameter("empty.dimacs", &[]), "no node");
    assert_fails_with(&diameter("linked-pages.dimacs", &[]), "not strongly connected");
}

#[test]
fn a_weight_that_is_not_positive_and_finite_is_an_error() {
    for (name, message) in [
        ("zero-weight.dimacs", "edge 1 has a weight that is not positive"),
        ("negative-weight.dimacs", "edge 0 has a weight that is not positive"),
        ("infinite-weight.dimacs", "edge 1 has an infinite weight"),
    ] {
        assert_fails_with(&diameter(name, &["--weighted"]), message);
    }
    assert_fails_with(&diameter("cycle-with-pendant.txt", &["--weighted"]), "carry no weights");
}

fn eccentricity(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "eccentricity"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_eccentricities_of_an_edge_list_count_edges() {
    let output = eccentricity("cycle-with-pendant.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 4\nassignment: 3 4 3 3 3 3 4\n"
    );
}

#[test]
fn the_weighted_option_sums_the_lightest_parallel_edges_into_eccentricities() {
    let output = eccentricity("multigraph-path.dimacs", &["--weighted"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Optimal\ncost: 9\nassignment: 9 6 7 9\n");
    let record: Value =
        serde_json::from_slice(&eccentricity("multigraph-path.dimacs", &["--weighted", "--json"]).stdout).unwrap();
    assert_eq!(record["solver"]["id"], "network.eccentricity");
    assert_eq!(record["solver"]["configuration"]["weighted"], "true");
    assert_eq!(record["solution"]["certificate"], json!([9, 6, 7, 9]));
}

#[test]
fn a_graph_without_eccentricities_is_an_error() {
    assert_fails_with(&eccentricity("disconnected.txt", &[]), "not connected");
    assert_fails_with(&eccentricity("empty.dimacs", &[]), "no node");
    assert_fails_with(&eccentricity("linked-pages.dimacs", &[]), "not strongly connected");
}

fn closeness(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "closeness"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_closeness_of_an_edge_list_is_exact() {
    let output = closeness("disconnected.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    let scores = vec![(1.0_f64 / 3.0).to_string(); 4].join(" ");
    assert_eq!(
        text(&output.stdout),
        format!("status: Feasible\nsummary: 4\nscores: {scores}\nexact: 1/3 1/3 1/3 1/3\n")
    );
}

#[test]
fn the_harmonic_and_weighted_options_choose_the_variant_and_the_distances() {
    let output = closeness("multigraph-path.dimacs", &["--weighted", "--harmonic"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).starts_with("status: Feasible\nsummary: 62\nscores: "));

    let output = closeness("multigraph-path.dimacs", &["--weighted", "--harmonic", "--json"]);
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "network.closeness");
    assert_eq!(record["solver"]["configuration"]["weighted"], "true");
    assert_eq!(record["solver"]["configuration"]["harmonic"], "true");
    assert_eq!(record["solution"]["certificate"]["variant"], "harmonic");
    // Node 1 is 3, 4 and 6 from the others, along the lightest parallel edge.
    let score = record["solution"]["certificate"]["scores"][1].as_f64().unwrap();
    assert!((score - (1.0 / 3.0 + 1.0 / 4.0 + 1.0 / 6.0)).abs() < 1e-15, "{score}");
}

#[test]
fn closeness_refuses_a_weight_that_is_not_positive_and_finite() {
    let output = closeness("infinite-weight.dimacs", &["--weighted"]);
    assert_fails_with(&output, "edge 1 has an infinite weight");
}

fn betweenness(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "betweenness"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn the_betweenness_of_an_edge_list_records_the_largest_with_three_digits() {
    let output = betweenness("cycle-with-pendant.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 7.000\nnodes: 2.5 2 2.5 3.5 7 3.5 0\n"
    );
}

#[test]
fn the_weighted_and_edges_options_choose_the_distances_and_add_the_edges() {
    let output = betweenness("multigraph-path.dimacs", &["--edges"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 2.000\nnodes: 0 2 2 0\nedges: 3 4 4 0 3\n"
    );

    let output = betweenness("multigraph-path.dimacs", &["--weighted", "--edges", "--json"]);
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "network.betweenness");
    assert_eq!(record["solver"]["configuration"]["weighted"], "true");
    assert_eq!(record["solver"]["configuration"]["edges"], "true");
    assert_eq!(record["costs"]["digits"], 3);
    assert_eq!(record["solution"]["cost"], 2000);
    // The heavy parallel edge 1-2 and the self-loop carry nothing.
    assert_eq!(
        record["solution"]["certificate"]["edges"],
        json!([3.0, 0.0, 4.0, 0.0, 3.0])
    );
}

#[test]
fn betweenness_refuses_a_weight_that_is_not_positive_and_finite() {
    let output = betweenness("negative-weight.dimacs", &["--weighted"]);
    assert_fails_with(&output, "edge 0 has a weight that is not positive");
}

fn pagerank(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "pagerank"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

/// Returns the run record that a successful `--json` run printed.
fn record(output: &Output) -> Value {
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

fn scores(record: &Value) -> Vec<f64> {
    let scores = record["solution"]["certificate"]["scores"].as_array().unwrap();
    scores.iter().map(|score| score.as_f64().unwrap()).collect()
}

#[test]
fn pagerank_prints_the_scores_with_their_residual() {
    let output = pagerank("linked-pages.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<&str> = text(&output.stdout).lines().collect();
    assert_eq!(lines[0], "status: Feasible");
    assert!(lines[1].starts_with("summary: "), "{}", lines[1]);
    assert_eq!(lines[2].split_whitespace().count(), 6, "{}", lines[2]);
    assert!(lines[3].starts_with("residual: ") && lines[4].starts_with("error bound: "));
    assert_eq!(lines[5], "converged: true");
}

#[test]
fn pagerank_takes_alpha_and_the_dangling_policy() {
    // With alpha 1/2 and uniform dangling, the pages' exact scores are 3/17, 4/17, 4/17,
    // 3/17 and 3/17.
    let output = pagerank(
        "linked-pages.dimacs",
        &["--alpha", "0.5", "--dangling", "uniform", "--json"],
    );

    let record = record(&output);
    assert_eq!(record["solver"]["id"], "network.pagerank");
    assert_eq!(record["solver"]["configuration"]["alpha"], "0.5");
    assert_eq!(record["cost_role"], "summary");
    assert_eq!(record["status"], "feasible");
    let bound = record["solution"]["certificate"]["error_bound"].as_f64().unwrap();
    let exact = [3.0, 4.0, 4.0, 3.0, 3.0].map(|count| count / 17.0);
    let error: f64 = scores(&record)
        .iter()
        .zip(exact)
        .map(|(score, exact)| (score - exact).abs())
        .sum();
    assert!(error <= bound + 1e-15, "{error} > {bound}");
}

#[test]
fn pagerank_reads_an_edge_list_as_a_graph() {
    // The six-cycle's pendant node 6 has one neighbour, so it scores lowest.
    let record = record(&pagerank("cycle-with-pendant.txt", &["--json"]));

    let scores = scores(&record);
    let lowest = (0..scores.len()).min_by(|&first, &second| scores[first].total_cmp(&scores[second]));
    assert_eq!(lowest, Some(6));
}

#[test]
fn pagerank_personalises_to_the_given_nodes() {
    let uniform = scores(&record(&pagerank("linked-pages.dimacs", &["--json"])));
    let personalised = scores(&record(&pagerank(
        "linked-pages.dimacs",
        &["--personalise", "4", "--json"],
    )));

    assert!(personalised[3] > uniform[3]);
    assert_fails_with(&pagerank("linked-pages.dimacs", &["--personalise", "6"]), "no node 6");
}

#[test]
fn an_alpha_outside_the_open_unit_interval_is_an_error() {
    for alpha in ["0", "1", "-0.5"] {
        let output = pagerank("linked-pages.dimacs", &[&format!("--alpha={alpha}")]);
        assert_fails_with(&output, "alpha must be strictly between 0 and 1");
    }
}

fn eigenvector(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "eigenvector"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn eigenvector_prints_the_centrality_with_its_eigenvalue_and_residual() {
    let output = eigenvector("star.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<&str> = text(&output.stdout).lines().collect();
    assert_eq!(lines[0], "status: Feasible");
    assert!(lines[1].starts_with("summary: "), "{}", lines[1]);
    assert_eq!(lines[2].split_whitespace().count(), 5, "{}", lines[2]);
    assert!(lines[3].starts_with("eigenvalue: ") && lines[4].starts_with("residual: "));
}

#[test]
fn eigenvector_of_a_star_is_exact_within_tolerance() {
    // The star's centre has centrality 1/√2 and each leaf 1/√6, with eigenvalue √3.
    let record = record(&eigenvector("star.txt", &["--json"]));

    assert_eq!(record["solver"]["id"], "network.eigenvector");
    assert_eq!(record["status"], "feasible");
    let exact = [
        0.5_f64.sqrt(),
        6_f64.sqrt().recip(),
        6_f64.sqrt().recip(),
        6_f64.sqrt().recip(),
    ];
    for (score, exact) in scores(&record).iter().zip(exact) {
        assert!((score - exact).abs() <= 1e-9, "{score} != {exact}");
    }
    let eigenvalue = record["solution"]["certificate"]["eigenvalue"].as_f64().unwrap();
    assert!((eigenvalue - 3_f64.sqrt()).abs() <= 1e-9);
}

#[test]
fn eigenvector_needs_a_connected_graph() {
    assert_fails_with(&eigenvector("disconnected.txt", &[]), "not connected");
    assert_fails_with(&eigenvector("empty.dimacs", &[]), "no node");
    assert_fails_with(&eigenvector("linked-pages.dimacs", &[]), "digraph");
}

fn katz(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "katz"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn katz_prints_the_centrality_with_its_residual_and_error_bound() {
    let output = katz("linked-pages.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<&str> = text(&output.stdout).lines().collect();
    assert_eq!(lines[0], "status: Feasible");
    assert!(lines[1].starts_with("summary: "), "{}", lines[1]);
    assert_eq!(lines[2].split_whitespace().count(), 6, "{}", lines[2]);
    assert!(lines[3].starts_with("residual: ") && lines[4].starts_with("error bound: "));
}

#[test]
fn katz_takes_alpha_and_beta() {
    // With alpha 1/2 and beta 2, the star's centre c and leaves l have c = 3l/2 + 2 and
    // l = c/2 + 2, so c = 20 and l = 12. Alpha times the largest in-degree, 3, is above 1,
    // so there is no error bound.
    let record = record(&katz("star.txt", &["--alpha", "0.5", "--beta", "2", "--json"]));

    assert_eq!(record["solver"]["id"], "network.katz");
    assert_eq!(record["solver"]["configuration"]["beta"], "2");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["solution"]["certificate"]["error_bound"], Value::Null);
    for (score, exact) in scores(&record).iter().zip([20.0, 12.0, 12.0, 12.0]) {
        assert!((score - exact).abs() <= 1e-9, "{score} != {exact}");
    }
}

#[test]
fn an_invalid_or_non_converging_katz_alpha_is_an_error() {
    assert_fails_with(
        &katz("star.txt", &["--alpha", "-0.5"]),
        "alpha must be finite and non-negative",
    );
    assert_fails_with(&katz("star.txt", &["--beta", "inf"]), "beta must be finite");
    assert_fails_with(&katz("star.txt", &["--alpha", "0.6"]), "did not converge");
}

fn hits(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "hits"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn hits_prints_the_hubs_and_authorities_with_their_residuals() {
    let output = hits("linked-pages.dimacs", &[]);

    assert_eq!(output.status.code(), Some(0));
    let lines: Vec<&str> = text(&output.stdout).lines().collect();
    assert_eq!(lines[0], "status: Feasible");
    assert!(lines[1].starts_with("summary: "), "{}", lines[1]);
    assert!(lines[2].starts_with("hubs: ") && lines[3].starts_with("authorities: "));
    assert_eq!(lines[2].split_whitespace().count(), 6, "{}", lines[2]);
    assert_eq!(lines[3].split_whitespace().count(), 6, "{}", lines[3]);
    assert!(lines[4].starts_with("eigenvalue: "));
    assert!(lines[5].starts_with("hub residual: ") && lines[6].starts_with("authority residual: "));
}

#[test]
fn hits_of_a_graph_gives_equal_hubs_and_authorities() {
    // The self-loop keeps the path from being bipartite, so its scores are unique.
    let record = record(&hits("multigraph-path.dimacs", &["--json"]));

    assert_eq!(record["solver"]["id"], "network.hits");
    assert_eq!(record["status"], "feasible");
    let certificate = &record["solution"]["certificate"];
    let vector = |name: &str| -> Vec<f64> {
        let scores = certificate[name].as_array().unwrap();
        scores.iter().map(|score| score.as_f64().unwrap()).collect()
    };
    let (hubs, authorities) = (vector("hubs"), vector("authorities"));
    assert!((hubs.iter().sum::<f64>() - 1.0).abs() <= 1e-12);
    for (hub, authority) in hubs.iter().zip(&authorities) {
        assert!((hub - authority).abs() <= 1e-9, "{hub} != {authority}");
    }
}

#[test]
fn hits_needs_unique_hubs_and_authorities() {
    assert_fails_with(&hits("star.txt", &[]), "not unique");
    assert_fails_with(&hits("disconnected.txt", &[]), "not unique");
}

fn louvain(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "louvain"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn louvain_prints_the_communities_and_the_scaled_modularity() {
    let output = louvain("two-triangles.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    // m = 7 and each triangle's degrees sum to 7, so 4m·ΣLc − Σdc² = 4·7·6 − 2·49.
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 70\nlabels: 0 0 0 1 1 1\nscale: 196\n"
    );
}

#[test]
fn louvain_records_its_resolution_and_seed() {
    let record = record(&louvain(
        "two-triangles.txt",
        &["--json", "--resolution", "0.5", "--seed", "3"],
    ));

    assert_eq!(record["solver"]["id"], "network.louvain");
    assert_eq!(record["solver"]["seed"], 3);
    assert_eq!(record["solver"]["configuration"]["resolution"], "1/2");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["costs"]["type"], "i128");
    let certificate = json!({ "labels": [0, 0, 0, 1, 1, 1], "scale": 2 * 4 * 7 * 7 });
    assert_eq!(record["solution"]["certificate"], certificate);
    // q·4m·ΣLc − p·Σdc² with p/q = 1/2.
    assert_eq!(record["solution"]["cost"], 2 * 4 * 7 * 6 - 2 * 49);
}

#[test]
fn louvain_refuses_a_bad_resolution_and_a_digraph() {
    assert_fails_with(&louvain("two-triangles.txt", &["--resolution", "-1/2"]), "negative");
    assert_fails_with(&louvain("chorded-cycle.dimacs", &[]), "undirected");
    let unparsed = louvain("two-triangles.txt", &["--resolution", "half"]);
    assert!(text(&unparsed.stderr).contains("not an integer, a fraction or a decimal"));
}

fn leiden(name: &str, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["network", "leiden"])
        .arg(network_fixture(name))
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn leiden_prints_the_communities_and_the_scaled_modularity() {
    let output = leiden("two-triangles.txt", &[]);

    assert_eq!(output.status.code(), Some(0));
    // m = 7 and each triangle's degrees sum to 7, so 4m·ΣLc − Σdc² = 4·7·6 − 2·49.
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 70\nlabels: 0 0 0 1 1 1\nscale: 196\n"
    );
}

#[test]
fn leiden_records_cpm_its_resolution_and_seed() {
    let record = record(&leiden(
        "two-triangles.txt",
        &["--json", "--cpm", "--resolution", "1/2", "--seed", "3"],
    ));

    assert_eq!(record["solver"]["id"], "network.leiden");
    assert_eq!(record["solver"]["seed"], 3);
    assert_eq!(record["solver"]["configuration"]["quality"], "cpm");
    assert_eq!(record["solver"]["configuration"]["resolution"], "1/2");
    assert_eq!(record["status"], "feasible");
    assert_eq!(record["costs"]["type"], "i128");
    // The CPM scale is q.
    let certificate = json!({ "labels": [0, 0, 0, 1, 1, 1], "scale": 2 });
    assert_eq!(record["solution"]["certificate"], certificate);
    // q·ΣLc − p·Σ nc(nc − 1)/2 with p/q = 1/2: each triangle holds 3 edges and 3 pairs.
    assert_eq!(record["solution"]["cost"], 2 * 6 - 6);
}

#[test]
fn leiden_refuses_a_bad_resolution_and_a_digraph() {
    assert_fails_with(&leiden("two-triangles.txt", &["--resolution", "-1/2"]), "negative");
    assert_fails_with(&leiden("chorded-cycle.dimacs", &[]), "undirected");
}
