//! Runs `campion clustering kmeans` on points files.

use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::{env, fs};

use campion_clustering::formats::read_points;
use campion_clustering::kmeans::{Clustering, Instance};
use campion_core::SolutionChecker;
use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;

/// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
fn two_pairs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clustering/tests/fixtures/two-pairs.points")
}

fn kmeans(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clustering", "kmeans"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> &str {
    std::str::from_utf8(bytes).unwrap()
}

#[test]
fn kmeans_prints_the_labels_and_centroids_of_lloyd() {
    let output = kmeans(&two_pairs(), &["-k", "2", "--seed", "1"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 1\nlabels: 0 0 1 1\ncentroids: 0 0.5; 10 10.5\n"
    );
}

#[test]
fn the_json_record_holds_labels_that_pass_the_checker() {
    let output = kmeans(&two_pairs(), &["-k", "2", "--seed", "1", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.lloyd");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "clusters": "2", "seeding": "greedy-k-means++", "max_iterations": "300" })
    );
    assert_eq!(record["solver"]["seed"], 1);
    assert_eq!(record["status"], "feasible");
    // The bench test `lloyd_entries_record_what_the_command_line_does` expects the same.
    assert_eq!(
        record["solution"],
        json!({ "cost": 1.0, "certificate": { "labels": [0, 0, 1, 1], "centroids": [[0.0, 0.5], [10.0, 10.5]] } })
    );

    let points = read_points(&fs::read(two_pairs()).unwrap()).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let labels: Vec<usize> = serde_json::from_value(record["solution"]["certificate"]["labels"].clone()).unwrap();
    let clustering = Clustering {
        labels,
        centroids: vec![0.0; 4],
    };
    assert_eq!(instance.recompute_cost(&clustering), Ok(1.0));
}

#[test]
fn hamerly_prints_what_lloyd_prints() {
    let lloyd = kmeans(&two_pairs(), &["-k", "2", "--seed", "1", "--json"]);
    let hamerly = kmeans(
        &two_pairs(),
        &["-k", "2", "--seed", "1", "--algorithm", "hamerly", "--json"],
    );

    assert_eq!(hamerly.status.code(), Some(0));
    let lloyd: Value = serde_json::from_slice(&lloyd.stdout).unwrap();
    let hamerly: Value = serde_json::from_slice(&hamerly.stdout).unwrap();
    assert_eq!(hamerly["solver"]["id"], "clustering.hamerly");
    assert_eq!(hamerly["solver"]["configuration"], lloyd["solver"]["configuration"]);
    assert_eq!(hamerly["solution"], lloyd["solution"]);
}

#[test]
fn brute_force_proves_the_clustering_optimal() {
    let output = kmeans(&two_pairs(), &["-k", "2", "--algorithm", "brute-force", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.brute_force");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 1.0);
}

#[test]
fn kmeans_1d_proves_the_optimum_of_points_on_a_line() {
    let line = env::temp_dir().join(format!("campion-cli-line-{}.points", process::id()));
    fs::write(&line, "9\n0\n3\n5\n").unwrap();

    let output = kmeans(&line, &["-k", "2", "--algorithm", "kmeans-1d"]);

    fs::remove_file(line).unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Optimal\ncost: 12.5\nlabels: 1 0 0 1\ncentroids: 1.5; 7\n"
    );
}

#[test]
fn minibatch_reports_its_training_apart_from_the_final_pass() {
    let options = [
        "-k",
        "2",
        "--seed",
        "1",
        "--algorithm",
        "minibatch",
        "--batch-size",
        "2",
        "--max-iterations",
        "3",
    ];
    let output = kmeans(&two_pairs(), &options);

    assert_eq!(output.status.code(), Some(0));
    // The trained centroids are not the clusters' means, which give the cost.
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 1\nlabels: 0 0 1 1\ncentroids: 0 1; 10 10.500000000000002\n\
         training: 3 batches, 6 rows\nfinal pass: 4 rows\n"
    );
}

#[test]
fn a_file_that_cannot_be_read_or_solved_is_an_error() {
    let not_points =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clique/tests/fixtures/two-triangles.dimacs");
    let thirteen_points = env::temp_dir().join(format!("campion-cli-thirteen-{}.points", process::id()));
    fs::write(&thirteen_points, "0\n".repeat(13)).unwrap();

    let cases = [
        (not_points, vec!["-k", "2"], "expected float"),
        (two_pairs(), vec!["-k", "5"], "5 clusters are more than the 4 points"),
        (
            thirteen_points.clone(),
            vec!["-k", "2", "--algorithm", "brute-force"],
            "13 points are more than the 12",
        ),
        (
            two_pairs(),
            vec!["-k", "2", "--algorithm", "kmeans-1d"],
            "the points have 2 dimensions, but exact k-means takes one",
        ),
    ];
    for (instance, options, message) in cases {
        let output = kmeans(&instance, &options);

        assert_eq!(output.status.code(), Some(ERROR_EXIT), "{message}");
        assert_eq!(text(&output.stdout), "");
        assert!(text(&output.stderr).contains(message), "{}", text(&output.stderr));
    }
    fs::remove_file(thirteen_points).unwrap();
}

#[test]
fn zero_clusters_or_an_option_the_algorithm_does_not_take_is_a_usage_error() {
    let cases: [&[&str]; 7] = [
        &["-k", "0"],
        &["-k", "2", "--algorithm", "brute-force", "--seed", "1"],
        &["-k", "2", "--algorithm", "brute-force", "--seeding", "uniform"],
        &["-k", "2", "--algorithm", "brute-force", "--max-iterations", "5"],
        &["-k", "2", "--algorithm", "kmeans-1d", "--seed", "1"],
        &["-k", "2", "--batch-size", "2"],
        &["-k", "2", "--algorithm", "minibatch", "--batch-size", "0"],
    ];
    for options in cases {
        let output = kmeans(&two_pairs(), options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
    }
}
