//! Runs `campion clustering kmeans` and `campion clustering linkage` on points files, and
//! `campion clustering kmedoids`, `campion clustering kcenter` and
//! `campion clustering dbscan` on p-median and points files. The binding tests,
//! `bindings/python/tests/test_clustering.py` and `bindings/cpp/tests/clustering.cpp`, assert
//! the same results for the points fixtures.

use std::path::{Path, PathBuf};
use std::process::{self, Command, Output};
use std::{env, fs};

use campion_clustering::formats::{read_pmed, read_points};
use campion_clustering::kmeans::{Clustering, Instance};
use campion_clustering::linkage::{self, Dendrogram, Merge};
use campion_clustering::{Dissimilarity, Distance, dbscan, kcenter, kmedoids};
use campion_core::SolutionChecker;
use serde_json::{Value, json};

const ERROR_EXIT: i32 = 1;
const USAGE_EXIT: i32 = 2;

/// Two pairs of points, one around (0, 0.5) and one around (10, 10.5).
fn two_pairs() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clustering/tests/fixtures/two-pairs.points")
}

/// The same points as an `.fvecs` file of `f32` vectors.
fn two_pairs_fvecs() -> PathBuf {
    two_pairs().with_extension("fvecs")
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
        json!({ "clusters": "2", "rows": "all", "seeding": "greedy-k-means++", "max_iterations": "300" })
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
fn kmeans_reads_fvecs_files_and_their_first_rows() {
    let output = kmeans(&two_pairs_fvecs(), &["-k", "2", "--seed", "1"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 1\nlabels: 0 0 1 1\ncentroids: 0 0.5; 10 10.5\n"
    );

    let output = kmeans(&two_pairs_fvecs(), &["-k", "2", "--rows", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["configuration"]["rows"], "3");
    assert_eq!(record["solution"]["certificate"]["labels"], json!([0, 0, 1]));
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
fn lloyd_and_hamerly_start_from_initial_centres() {
    for algorithm in ["lloyd", "hamerly"] {
        let output = kmeans(
            &two_pairs(),
            &["-k", "2", "--algorithm", algorithm, "--initial-centres", "3,0"],
        );

        assert_eq!(output.status.code(), Some(0));
        assert_eq!(
            text(&output.stdout),
            "status: Feasible\ncost: 1\nlabels: 1 1 0 0\ncentroids: 10 10.5; 0 0.5\n"
        );
    }
}

#[test]
fn brute_force_proves_the_clustering_optimal() {
    let output = kmeans(&two_pairs(), &["-k", "2", "--algorithm", "brute-force", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.brute_force");
    assert_eq!(record["status"], "optimal");
    assert_eq!(record["solution"]["cost"], 1.0);
    assert_eq!(record["solution"]["certificate"]["labels"], json!([0, 0, 1, 1]));
}

#[test]
fn kmeans_1d_proves_the_optimum_of_points_on_a_line() {
    let line = two_pairs().with_file_name("line.points");

    let output = kmeans(&line, &["-k", "2", "--algorithm", "kmeans-1d"]);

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
        (
            two_pairs(),
            vec!["-k", "2", "--initial-centres", "0,1,2"],
            "3 initial centres for 2 clusters",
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
    let cases: [&[&str]; 9] = [
        &["-k", "0"],
        &["-k", "2", "--algorithm", "brute-force", "--seed", "1"],
        &["-k", "2", "--algorithm", "brute-force", "--seeding", "uniform"],
        &["-k", "2", "--algorithm", "brute-force", "--max-iterations", "5"],
        &["-k", "2", "--algorithm", "kmeans-1d", "--seed", "1"],
        &["-k", "2", "--batch-size", "2"],
        &["-k", "2", "--algorithm", "minibatch", "--batch-size", "0"],
        &["-k", "2", "--algorithm", "minibatch", "--initial-centres", "0,2"],
        &["-k", "2", "--initial-centres", "0,2", "--seed", "1"],
    ];
    for options in cases {
        let output = kmeans(&two_pairs(), options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
    }
}

/// Four nodes whose best two medians, 0 and 2, cost 2. BUILD starts from 1 and 0, at
/// cost 3, so FasterPAM swaps once.
fn repeated_edge() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../campion-clustering/tests/fixtures/repeated-edge.pmed")
}

fn kmedoids(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clustering", "kmedoids"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn kmedoids_prints_the_medoids_and_labels_of_a_pmed_file() {
    let output = kmedoids(&repeated_edge(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 2\nmedoids: 2 0\nlabels: 1 0 0 0\n"
    );
}

#[test]
fn the_kmedoids_record_holds_labels_that_pass_the_checker() {
    let output = kmedoids(
        &repeated_edge(),
        &["-k", "3", "--initialisation", "random", "--seed", "2", "--json"],
    );

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.fasterpam");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "clusters": "3", "initialisation": "random", "max_iterations": "100" })
    );
    assert_eq!(record["solver"]["seed"], 2);

    let pmed = read_pmed(&fs::read(repeated_edge()).unwrap()).unwrap();
    let instance = kmedoids::Instance::new(&pmed.dissimilarity, 3).unwrap();
    let clustering = kmedoids::Clustering {
        medoids: serde_json::from_value(record["solution"]["certificate"]["medoids"].clone()).unwrap(),
        labels: serde_json::from_value(record["solution"]["certificate"]["labels"].clone()).unwrap(),
    };
    assert_eq!(
        instance.recompute_cost(&clustering),
        Ok(record["solution"]["cost"].as_i64().unwrap())
    );
}

#[test]
fn kmedoids_clusters_a_points_file_by_euclidean_distance() {
    let output = kmedoids(&two_pairs(), &["-k", "2"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 2\nmedoids: 1 2\nlabels: 0 0 1 1\n"
    );
}

#[test]
fn kmedoids_usage_errors_and_failed_solves() {
    let usage_cases: [(&Path, &[&str], &str); 3] = [
        (&two_pairs(), &[], "a points file needs -k"),
        (
            &repeated_edge(),
            &["--seed", "1"],
            "--seed applies only to --initialisation random",
        ),
        (
            &repeated_edge(),
            &["--initialisation", "pam"],
            "'pam' is not an initialisation",
        ),
    ];
    for (instance, options, message) in usage_cases {
        let output = kmedoids(instance, options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
        assert!(text(&output.stderr).contains(message), "{}", text(&output.stderr));
    }

    let output = kmedoids(&repeated_edge(), &["-k", "5"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(text(&output.stderr).contains("5 clusters are more than the 4 objects"));
}

fn kcenter(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clustering", "kcenter"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn kcenter_prints_the_centres_labels_and_lower_bound_of_a_pmed_file() {
    let output = kcenter(&repeated_edge(), &[]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 2\ncentres: 0 3\nlabels: 0 1 1 1\nlower bound: 1\n"
    );
}

#[test]
fn the_kcenter_record_holds_a_clustering_and_bound_that_pass_the_checkers() {
    let output = kcenter(&repeated_edge(), &["-k", "3", "--seed", "2", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.gonzalez");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "clusters": "3", "start": "random" })
    );
    assert_eq!(record["solver"]["seed"], 2);

    let pmed = read_pmed(&fs::read(repeated_edge()).unwrap()).unwrap();
    let instance = kcenter::Instance::new(&pmed.dissimilarity, 3).unwrap();
    let clustering = kcenter::Clustering {
        centres: serde_json::from_value(record["solution"]["certificate"]["centres"].clone()).unwrap(),
        labels: serde_json::from_value(record["solution"]["certificate"]["labels"].clone()).unwrap(),
    };
    assert_eq!(
        instance.recompute_cost(&clustering),
        Ok(record["solution"]["cost"].as_i64().unwrap())
    );
    let bound = campion_core::Bound {
        value: record["bound"].as_i64().unwrap(),
        witness: kcenter::Separation {
            objects: serde_json::from_value(record["witness"]["objects"].clone()).unwrap(),
            distance: record["witness"]["distance"].as_i64().unwrap(),
        },
    };
    assert_eq!(instance.check_bound(&bound), Ok(()));
}

#[test]
fn kcenter_clusters_a_points_file_by_euclidean_distance() {
    let output = kcenter(&two_pairs(), &["-k", "2", "--start", "3"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\ncost: 1\ncentres: 3 0\nlabels: 1 1 0 0\nlower bound: 0.5\n"
    );
}

#[test]
fn kcenter_usage_errors_and_failed_solves() {
    let usage_cases: [(&Path, &[&str], &str); 2] = [
        (&two_pairs(), &[], "a points file needs -k"),
        (
            &repeated_edge(),
            &["--start", "1", "--seed", "1"],
            "cannot be used with",
        ),
    ];
    for (instance, options, message) in usage_cases {
        let output = kcenter(instance, options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
        assert!(text(&output.stderr).contains(message), "{}", text(&output.stderr));
    }

    let output = kcenter(&repeated_edge(), &["--start", "4"]);

    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(text(&output.stderr).contains("the start object 4 is not among the 4 objects"));
}

fn dbscan(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clustering", "dbscan"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn dbscan_prints_the_labels_and_noise_count_of_a_pmed_file() {
    let output = dbscan(&repeated_edge(), &["--eps", "1.5", "--min-points", "2"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 1\nlabels: noise 0 0 0\n"
    );
}

#[test]
fn dbscan_clusters_a_points_file_by_euclidean_distance() {
    let output = dbscan(&two_pairs(), &["--eps", "1", "--min-points", "2"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(text(&output.stdout), "status: Feasible\nsummary: 0\nlabels: 0 0 1 1\n");
}

#[test]
fn the_dbscan_record_holds_labels_that_pass_the_checker() {
    let output = dbscan(&two_pairs(), &["--eps", "1", "--min-points", "3", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.dbscan");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "eps": "1", "min_points": "3" })
    );
    assert_eq!(
        record["solution"]["certificate"]["labels"],
        json!([null, null, null, null])
    );

    let points = read_points(&fs::read(two_pairs()).unwrap()).unwrap();
    let matrix = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
    let instance = dbscan::Instance::new(&matrix, 1.0, 3).unwrap();
    let clustering = dbscan::Clustering {
        labels: serde_json::from_value(record["solution"]["certificate"]["labels"].clone()).unwrap(),
    };
    assert_eq!(
        instance.recompute_cost(&clustering),
        Ok(record["solution"]["cost"].as_i64().unwrap())
    );
}

#[test]
fn dbscan_usage_errors() {
    let cases: [&[&str]; 3] = [
        &["--min-points", "2"],
        &["--eps", "1", "--min-points", "0"],
        &["--eps", "NaN", "--min-points", "2"],
    ];
    for options in cases {
        let output = dbscan(&two_pairs(), options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
    }
}

fn linkage(instance: &Path, options: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_campion"))
        .args(["clustering", "linkage"])
        .arg(instance)
        .args(options)
        .output()
        .unwrap()
}

#[test]
fn linkage_prints_the_merges_and_the_cut() {
    let output = linkage(&two_pairs(), &["--method", "ward", "-k", "2"]);

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        "status: Feasible\nsummary: 22\nmerges: 0 1 1 2; 2 3 1 2; 4 5 20 4\nlabels: 0 0 1 1\n"
    );
}

#[test]
fn the_linkage_record_holds_a_dendrogram_that_passes_the_checker() {
    let output = linkage(&two_pairs(), &["--method", "complete", "--json"]);

    assert_eq!(output.status.code(), Some(0));
    let record: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(record["solver"]["id"], "clustering.linkage");
    assert_eq!(
        record["solver"]["configuration"],
        json!({ "method": "complete", "clusters": "none" })
    );
    assert_eq!(record["solution"]["certificate"]["labels"], Value::Null);

    let merges = record["solution"]["certificate"]["dendrogram"]["merges"]
        .as_array()
        .unwrap()
        .iter()
        .map(|merge| Merge {
            first: merge["first"].as_u64().unwrap() as usize,
            second: merge["second"].as_u64().unwrap() as usize,
            height: merge["height"].as_f64().unwrap(),
            size: merge["size"].as_u64().unwrap() as usize,
        })
        .collect();
    let points = read_points(&fs::read(two_pairs()).unwrap()).unwrap();
    let matrix = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
    let instance = linkage::Instance::complete(&matrix).unwrap();
    assert_eq!(
        instance.recompute_cost(&Dendrogram { merges }),
        Ok(record["solution"]["cost"].as_f64().unwrap())
    );
}

#[test]
fn linkage_usage_errors_and_failed_solves() {
    let cases: [&[&str]; 3] = [
        &["-k", "2"],
        &["--method", "median"],
        &["--method", "single", "-k", "0"],
    ];
    for options in cases {
        let output = linkage(&two_pairs(), options);

        assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
        assert_eq!(text(&output.stdout), "");
    }

    let output = linkage(&two_pairs(), &["--method", "single", "-k", "5"]);
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(text(&output.stderr).contains("5 clusters are more than the 4 objects"));
    let output = linkage(&repeated_edge(), &["--method", "single"]);
    assert_eq!(output.status.code(), Some(ERROR_EXIT));
    assert!(text(&output.stderr).contains("not p-median files"));
}

/// `--algorithm e-means`, which needs the `clustering-experimental` feature.
#[cfg(feature = "clustering-experimental")]
mod e_means {
    use super::*;

    const EXPLICIT: [&str; 10] = [
        "-k",
        "2",
        "--algorithm",
        "e-means",
        "--epochs",
        "3",
        "--batch-size",
        "2",
        "--peak-step",
        "0.5",
    ];

    #[test]
    fn e_means_reports_its_training_apart_from_the_final_pass() {
        let output = kmeans(&two_pairs(), &EXPLICIT);

        assert_eq!(output.status.code(), Some(0));
        // Three passes of two batches of two points.
        assert_eq!(
            text(&output.stdout),
            "status: Feasible\ncost: 1\nlabels: 1 1 0 0\ncentroids: 10 10.5; 0 0.5\n\
             training: 6 batches, 12 rows, 3 epochs\nfinal pass: 4 rows\n"
        );
    }

    #[test]
    fn the_json_record_holds_the_schedule_and_labels_that_pass_the_checker() {
        let output = kmeans(&two_pairs(), &[&EXPLICIT[..], &["--seed", "4", "--json"]].concat());

        assert_eq!(output.status.code(), Some(0));
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        assert_eq!(record["solver"]["id"], "clustering.e_means");
        assert_eq!(
            record["solver"]["configuration"],
            json!({
                "clusters": "2",
                "rows": "all",
                "seeding": "uniform",
                "epochs": "3",
                "batch_size": "2",
                "peak_step": "0.5"
            })
        );
        assert_eq!(record["solver"]["seed"], 4);
        assert_eq!(record["statistics"]["nodes"], 6);
        let certificate = &record["solution"]["certificate"];
        assert_eq!(
            certificate["schedule"],
            json!({ "batch_size": 2, "peak_step": 0.5, "batches": 6 })
        );
        assert_eq!(
            certificate["training"],
            json!({ "batches": 6, "rows": 12, "epochs": 3.0 })
        );
        assert_eq!(certificate["final_pass"], json!({ "rows": 4 }));

        let points = read_points(&fs::read(two_pairs()).unwrap()).unwrap();
        let instance = Instance::new(points.view(), 2).unwrap();
        let labels: Vec<usize> = serde_json::from_value(certificate["labels"].clone()).unwrap();
        let clustering = Clustering {
            labels,
            centroids: vec![0.0; 4],
        };
        assert_eq!(
            instance.recompute_cost(&clustering),
            Ok(record["solution"]["cost"].as_f64().unwrap())
        );
    }

    #[test]
    fn the_scaling_laws_choose_what_the_options_leave_out() {
        let output = kmeans(
            &two_pairs(),
            &["-k", "2", "--algorithm", "e-means", "--epochs", "1", "--json"],
        );

        assert_eq!(output.status.code(), Some(0));
        let record: Value = serde_json::from_slice(&output.stdout).unwrap();
        let configuration = &record["solver"]["configuration"];
        assert_eq!(configuration["batch_size"], "auto");
        assert_eq!(configuration["peak_step"], "auto");
        // The quality law gives a batch of one point for four points in two dimensions.
        let schedule = &record["solution"]["certificate"]["schedule"];
        assert_eq!(schedule["batch_size"], 1);
        assert_eq!(schedule["batches"], 4);
        let peak_step = schedule["peak_step"].as_f64().unwrap();
        assert!(peak_step > 0.0 && peak_step <= 1.0, "{peak_step}");
    }

    #[test]
    fn a_budget_of_no_rows_still_labels_every_point() {
        // 0.1 · 4 = 0.4 rows round to 0, so the labels come from the seeds.
        let options = ["-k", "2", "--algorithm", "e-means", "--epochs", "0.1"];
        let output = kmeans(&two_pairs(), &options);

        assert_eq!(output.status.code(), Some(0));
        let stdout = text(&output.stdout);
        assert!(stdout.starts_with("status: Feasible\n"), "{stdout}");
        assert!(
            stdout.ends_with("training: 0 batches, 0 rows, 0 epochs\nfinal pass: 4 rows\n"),
            "{stdout}"
        );
    }

    #[test]
    fn options_out_of_range_or_for_another_algorithm_are_usage_errors() {
        let cases: [(&[&str], &str); 6] = [
            (
                &["--epochs", "0"],
                "the epoch budget 0 is not a finite number above zero",
            ),
            (&["--epochs", "1", "--peak-step", "1.5"], "the peak step 1.5 is not"),
            (&["--epochs", "1", "--batch-size", "0"], "--batch-size"),
            (&[], "e-means needs --epochs"),
            (
                &["--epochs", "1", "--max-iterations", "5"],
                "--max-iterations does not apply",
            ),
            (&["--epochs", "abc"], "'abc' is not a number"),
        ];
        for (options, message) in cases {
            let options = [&["-k", "2", "--algorithm", "e-means"], options].concat();
            let output = kmeans(&two_pairs(), &options);

            assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
            assert_eq!(text(&output.stdout), "");
            assert!(text(&output.stderr).contains(message), "{}", text(&output.stderr));
        }

        for options in [["-k", "2", "--epochs", "1"], ["-k", "2", "--peak-step", "0.5"]] {
            let output = kmeans(&two_pairs(), &options);

            assert_eq!(output.status.code(), Some(USAGE_EXIT), "{options:?}");
            assert!(text(&output.stderr).contains("apply only to e-means"));
        }
    }
}
