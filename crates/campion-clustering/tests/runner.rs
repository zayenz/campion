//! The adapters through `campion-runner`, on `two-pairs.points`: two pairs of points, one
//! around (0, 0.5) and one around (10, 10.5), whose best clustering into two has SSE 1.

use std::path::{Path, PathBuf};

use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::lloyd;
use campion_clustering::runner::{BruteForce, Hamerly, KMeans1d, KMeansCertificate, Lloyd};
use campion_core::{Limits, Status};
use campion_runner::{CostValue, RecordedSolution, RunError, run};

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name)
}

fn two_pairs() -> PathBuf {
    fixture("two-pairs.points")
}

fn best_of_two_pairs() -> Option<RecordedSolution<KMeansCertificate>> {
    Some(RecordedSolution {
        cost: CostValue::Float(1.0),
        certificate: KMeansCertificate {
            labels: vec![0, 0, 1, 1],
            centroids: vec![vec![0.0, 0.5], vec![10.0, 10.5]],
        },
    })
}

#[test]
fn brute_force_proves_the_best_clustering_optimal() {
    let record = run(&BruteForce { clusters: 2 }, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.brute_force");
    assert_eq!(record.solver.configuration["clusters"], "2");
    assert_eq!(record.solver.seed, None);
    assert_eq!(record.costs.cost_type, "f64");
    assert_eq!(record.status, Status::Optimal);
    assert_eq!(record.solution, best_of_two_pairs());
    // The partitions of four points into two clusters.
    assert_eq!(record.statistics.nodes, 7);
}

#[test]
fn lloyd_finds_the_best_clustering_and_records_its_options() {
    let adapter = Lloyd {
        clusters: 2,
        options: lloyd::Options {
            seeding: Seeding::KMeansPlusPlus,
            seed: 3,
            max_iterations: None,
        },
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.lloyd");
    assert_eq!(record.solver.configuration["clusters"], "2");
    assert_eq!(record.solver.configuration["seeding"], "k-means++");
    assert_eq!(record.solver.configuration["max_iterations"], "none");
    assert_eq!(record.solver.seed, Some(3));
    assert_eq!(record.status, Status::Feasible);
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Float(1.0));
    let mut centroids = solution.certificate.centroids;
    centroids.sort_by(|a, b| a.partial_cmp(b).unwrap());
    assert_eq!(centroids, [[0.0, 0.5], [10.0, 10.5]]);
}

#[test]
fn hamerly_records_its_id_and_lloyds_result() {
    let options = lloyd::Options {
        seed: 1,
        ..lloyd::Options::default()
    };
    let lloyd = run(&Lloyd { clusters: 2, options }, &two_pairs(), Limits::default()).unwrap();
    let hamerly = Hamerly { clusters: 2, options };

    let record = run(&hamerly, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.hamerly");
    assert_eq!(record.solver.configuration, lloyd.solver.configuration);
    assert_eq!(record.solver.seed, Some(1));
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution, lloyd.solution);
}

#[test]
fn more_clusters_than_points_is_a_failed_solve() {
    let error = run(&BruteForce { clusters: 5 }, &two_pairs(), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn the_one_dimensional_solver_refuses_points_in_two_dimensions() {
    let error = run(&KMeans1d { clusters: 2 }, &two_pairs(), Limits::default()).unwrap_err();
    let RunError::Solve { source, .. } = &error else {
        panic!("expected a failed solve, got {error}");
    };
    assert_eq!(
        source.to_string(),
        "the points have 2 dimensions, but exact k-means takes one"
    );
}

#[test]
fn a_file_that_is_not_points_is_a_failed_read() {
    let this_file = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/runner.rs");

    let error = run(&BruteForce { clusters: 1 }, &this_file, Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}
