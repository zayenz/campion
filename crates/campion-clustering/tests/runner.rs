//! The adapters through `campion-runner`, on `two-pairs.points` and its vector-file
//! copies: two pairs of points, one around (0, 0.5) and one around (10, 10.5), whose best
//! clustering into two has SSE 1; the k-medoids, k-center and DBSCAN adapters on
//! `repeated-edge.pmed` and `two-pairs.points`; and the linkage adapter on
//! `two-pairs.points`.

use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};

use campion_clustering::kmeans::seeding::Seeding;
use campion_clustering::kmedoids::{self, Initialisation};
use campion_clustering::linkage::{Merge, Method};
use campion_clustering::lloyd;
use campion_clustering::runner::{
    BruteForce, Dbscan, DbscanObjects, FasterPamPmed, FasterPamPoints, GonzalezPmed, GonzalezPoints, Hamerly, KMeans1d,
    KMeansCertificate, Linkage, Lloyd, TooFewRows,
};
use campion_clustering::{dbscan, fasterpam, gonzalez, kcenter};
use campion_core::{Limits, Status};
use campion_runner::{Adapter, CostValue, RecordedSolution, RunError, run};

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
    let record = run(
        &BruteForce {
            clusters: 2,
            rows: None,
        },
        &two_pairs(),
        Limits::default(),
    )
    .unwrap();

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
        rows: None,
        options: lloyd::Options {
            seeding: Seeding::KMeansPlusPlus,
            seed: 3,
            max_iterations: None,
        },
        initial_centres: None,
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.lloyd");
    assert_eq!(record.solver.configuration["clusters"], "2");
    assert_eq!(record.solver.configuration["seeding"], "k-means++");
    assert_eq!(record.solver.configuration["max_iterations"], "none");
    assert_eq!(record.solver.configuration["rows"], "all");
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
    let lloyd = run(
        &Lloyd {
            clusters: 2,
            rows: None,
            options,
            initial_centres: None,
        },
        &two_pairs(),
        Limits::default(),
    )
    .unwrap();
    let hamerly = Hamerly {
        clusters: 2,
        rows: None,
        options,
        initial_centres: None,
    };

    let record = run(&hamerly, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.hamerly");
    assert_eq!(record.solver.configuration, lloyd.solver.configuration);
    assert_eq!(record.solver.seed, Some(1));
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.solution, lloyd.solution);
}

#[test]
fn lloyd_and_hamerly_start_from_initial_centres() {
    let lloyd = Lloyd {
        clusters: 2,
        rows: None,
        options: lloyd::Options::default(),
        initial_centres: Some(vec![3, 0]),
    };
    let hamerly = Hamerly {
        clusters: 2,
        rows: None,
        options: lloyd::Options::default(),
        initial_centres: Some(vec![3, 0]),
    };

    for record in [
        run(&lloyd, &two_pairs(), Limits::default()).unwrap(),
        run(&hamerly, &two_pairs(), Limits::default()).unwrap(),
    ] {
        assert_eq!(record.solver.configuration["initial_centres"], "3 0");
        assert!(!record.solver.configuration.contains_key("seeding"));
        assert_eq!(record.solver.seed, None);
        let certificate = record.solution.unwrap().certificate;
        assert_eq!(certificate.labels, [1, 1, 0, 0]);
        assert_eq!(certificate.centroids, [[10.0, 10.5], [0.0, 0.5]]);
    }
}

#[test]
fn initial_centres_must_be_k_distinct_points() {
    for indices in [vec![0], vec![0, 4], vec![1, 1]] {
        let adapter = Lloyd {
            clusters: 2,
            rows: None,
            options: lloyd::Options::default(),
            initial_centres: Some(indices),
        };
        let error = run(&adapter, &two_pairs(), Limits::default()).unwrap_err();
        assert!(matches!(error, RunError::Solve { .. }), "{error}");
    }
}

#[test]
fn more_clusters_than_points_is_a_failed_solve() {
    let error = run(
        &BruteForce {
            clusters: 5,
            rows: None,
        },
        &two_pairs(),
        Limits::default(),
    )
    .unwrap_err();
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn the_one_dimensional_solver_refuses_points_in_two_dimensions() {
    let error = run(
        &KMeans1d {
            clusters: 2,
            rows: None,
        },
        &two_pairs(),
        Limits::default(),
    )
    .unwrap_err();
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

    let error = run(
        &BruteForce {
            clusters: 1,
            rows: None,
        },
        &this_file,
        Limits::default(),
    )
    .unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn vector_files_give_the_result_of_the_points_file() {
    let options = lloyd::Options {
        seed: 1,
        ..lloyd::Options::default()
    };
    let adapter = Lloyd {
        clusters: 2,
        rows: None,
        options,
        initial_centres: None,
    };
    let text = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    for name in ["two-pairs.fvecs", "two-pairs.bvecs", "two-pairs.fbin"] {
        let record = run(&adapter, &fixture(name), Limits::default()).unwrap();
        assert_eq!(record.solution, text.solution, "{name}");
    }
}

#[test]
fn rows_limits_the_points_read_and_is_recorded() {
    let adapter = BruteForce {
        clusters: 2,
        rows: NonZeroUsize::new(3),
    };

    for name in ["two-pairs.points", "two-pairs.fvecs"] {
        let record = run(&adapter, &fixture(name), Limits::default()).unwrap();

        assert_eq!(record.solver.configuration["rows"], "3", "{name}");
        let solution = record.solution.unwrap();
        // (0, 0) and (0, 1) together, and (10, 10) alone.
        assert_eq!(solution.cost, CostValue::Float(0.5), "{name}");
        assert_eq!(solution.certificate.labels, [0, 0, 1], "{name}");
    }
}

#[test]
fn more_rows_than_points_is_a_failed_read() {
    let adapter = BruteForce {
        clusters: 2,
        rows: NonZeroUsize::new(5),
    };

    let error = run(&adapter, &fixture("two-pairs.fvecs"), Limits::default()).unwrap_err();

    let RunError::Read { source, .. } = &error else {
        panic!("expected a failed read, got {error}");
    };
    let expected = TooFewRows {
        requested: 5,
        available: 4,
    };
    assert_eq!(source.downcast_ref::<TooFewRows>(), Some(&expected));
}

/// Four nodes whose shortest distances make medians 0 and 2 the best pair, at cost 2.
/// BUILD starts from 1 and 0, at cost 3, so FasterPAM must swap once.
fn repeated_edge() -> PathBuf {
    fixture("repeated-edge.pmed")
}

#[test]
fn fasterpam_takes_k_from_a_pmed_file_and_records_its_options() {
    let adapter = FasterPamPmed {
        clusters: None,
        options: fasterpam::Options::default(),
    };

    let record = run(&adapter, &repeated_edge(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.fasterpam");
    assert_eq!(record.solver.configuration["clusters"], "file");
    assert_eq!(record.solver.configuration["initialisation"], "build");
    assert_eq!(record.solver.configuration["max_iterations"], "100");
    assert_eq!(record.solver.seed, None);
    assert_eq!(record.costs.cost_type, "i64");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate: kmedoids::Clustering {
                medoids: vec![2, 0],
                labels: vec![1, 0, 0, 0],
            },
        })
    );
}

#[test]
fn fasterpam_clusters_override_the_files_p_and_a_random_seed_is_recorded() {
    let adapter = FasterPamPmed {
        clusters: Some(3),
        options: fasterpam::Options {
            initialisation: Initialisation::Random,
            seed: 6,
            max_iterations: None,
        },
    };

    let record = run(&adapter, &repeated_edge(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["clusters"], "3");
    assert_eq!(record.solver.configuration["max_iterations"], "none");
    assert_eq!(record.solver.seed, Some(6));
    assert_eq!(record.solution.unwrap().certificate.medoids.len(), 3);
}

#[test]
fn fasterpam_reads_only_pmed_files_as_p_median_problems() {
    let adapter = FasterPamPmed {
        clusters: None,
        options: fasterpam::Options::default(),
    };

    let error = run(&adapter, &two_pairs(), Limits::default()).unwrap_err();

    assert!(matches!(error, RunError::Read { .. }), "{error}");
}

#[test]
fn fasterpam_clusters_points_by_their_euclidean_distances() {
    let adapter = FasterPamPoints {
        clusters: 2,
        options: fasterpam::Options::default(),
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["clusters"], "2");
    assert_eq!(record.costs.cost_type, "f64");
    let solution = record.solution.unwrap();
    // Each pair's medoid is at distance 1 from the other point.
    assert_eq!(solution.cost, CostValue::Float(2.0));
    let labels = solution.certificate.labels;
    assert_eq!(labels[0], labels[1]);
    assert_eq!(labels[2], labels[3]);
    assert_ne!(labels[0], labels[2]);

    let error = run(
        &FasterPamPoints {
            clusters: 5,
            options: fasterpam::Options::default(),
        },
        &two_pairs(),
        Limits::default(),
    )
    .unwrap_err();
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn gonzalez_records_its_radius_and_certified_bound_on_a_pmed_file() {
    let adapter = GonzalezPmed {
        clusters: None,
        options: gonzalez::Options::default(),
    };

    let record = run(&adapter, &repeated_edge(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.gonzalez");
    assert_eq!(record.solver.configuration["clusters"], "file");
    assert_eq!(record.solver.configuration["start"], "0");
    assert_eq!(record.solver.seed, None);
    assert_eq!(record.status, Status::Feasible);
    // Distances from node 1 are 5, 6 and 7, so node 4 is the second centre, and node 2,
    // 2 from it, is the next object.
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(2),
            certificate: kcenter::Clustering {
                centres: vec![0, 3],
                labels: vec![0, 1, 1, 1],
            },
        })
    );
    assert_eq!(record.bound, Some(CostValue::Integer(1)));
    assert_eq!(
        record.witness,
        Some(kcenter::Separation {
            objects: vec![0, 3, 1],
            distance: 2
        })
    );
}

#[test]
fn gonzalez_records_a_random_start_and_refuses_a_start_outside_the_objects() {
    let random = GonzalezPmed {
        clusters: Some(3),
        options: gonzalez::Options {
            start: gonzalez::Start::Random { seed: 5 },
        },
    };
    let record = run(&random, &repeated_edge(), Limits::default()).unwrap();
    assert_eq!(record.solver.configuration["clusters"], "3");
    assert_eq!(record.solver.configuration["start"], "random");
    assert_eq!(record.solver.seed, Some(5));

    let outside = GonzalezPmed {
        clusters: None,
        options: gonzalez::Options {
            start: gonzalez::Start::Object(4),
        },
    };
    let error = run(&outside, &repeated_edge(), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn gonzalez_clusters_points_by_their_euclidean_distances() {
    let adapter = GonzalezPoints {
        clusters: 2,
        options: gonzalez::Options::default(),
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.costs.cost_type, "f64");
    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Float(1.0));
    assert_eq!(solution.certificate.labels, [0, 0, 1, 1]);
    // Euclidean distances are a metric, so the radius 1 certifies 0.5.
    assert_eq!(record.bound, Some(CostValue::Float(0.5)));
}

#[test]
fn dbscan_records_its_labels_and_noise_count_on_a_pmed_file() {
    let adapter = Dbscan {
        eps: 1.5,
        min_points: 2,
    };

    let record = run(&adapter, &repeated_edge(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.dbscan");
    assert_eq!(record.solver.configuration["eps"], "1.5");
    assert_eq!(record.solver.configuration["min_points"], "2");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, None);
    assert_eq!(record.costs.cost_type, "i64");
    // Nodes 2, 3 and 4 are 1 apart, within eps's floor, and node 1 is 5 from node 2.
    assert_eq!(
        record.solution,
        Some(RecordedSolution {
            cost: CostValue::Integer(1),
            certificate: dbscan::Clustering {
                labels: vec![None, Some(0), Some(0), Some(0)],
            },
        })
    );
}

#[test]
fn dbscan_clusters_points_by_their_euclidean_distances() {
    let adapter = Dbscan {
        eps: 1.0,
        min_points: 2,
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    let solution = record.solution.unwrap();
    assert_eq!(solution.cost, CostValue::Integer(0));
    assert_eq!(solution.certificate.labels, [Some(0), Some(0), Some(1), Some(1)]);
}

#[test]
fn dbscan_reads_points_in_two_dimensions_for_the_r_tree_and_others_as_a_matrix() {
    let adapter = Dbscan {
        eps: 1.0,
        min_points: 2,
    };
    let plane = adapter.read("points", b"0 0\n0 1\n5 5\n").unwrap();
    assert!(matches!(plane, DbscanObjects::Plane(_)), "{plane:?}");
    let space = adapter.read("points", b"0 0 0\n0 1 0\n5 5 5\n").unwrap();
    assert!(matches!(space, DbscanObjects::Real(_)), "{space:?}");

    for objects in [plane, space] {
        let report = adapter.solve(&objects, Limits::default()).unwrap();
        let labels = &report.outcome.solution().unwrap().assignment().labels;
        assert_eq!(labels, &[Some(0), Some(0), None]);
    }
}

#[test]
fn dbscan_refuses_an_invalid_eps_or_min_points() {
    let invalid = [
        Dbscan {
            eps: f64::NAN,
            min_points: 2,
        },
        Dbscan {
            eps: -1.0,
            min_points: 2,
        },
        Dbscan {
            eps: 1.0,
            min_points: 0,
        },
    ];
    for adapter in invalid {
        for instance in [repeated_edge(), two_pairs()] {
            let error = run(&adapter, &instance, Limits::default()).unwrap_err();
            assert!(matches!(error, RunError::Solve { .. }), "{error}");
        }
    }
}

#[test]
fn linkage_records_its_dendrogram_and_cut_on_a_points_file() {
    let adapter = Linkage {
        method: Method::Ward,
        clusters: NonZeroUsize::new(2),
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.id, "clustering.linkage");
    assert_eq!(record.solver.configuration["method"], "ward");
    assert_eq!(record.solver.configuration["clusters"], "2");
    assert_eq!(record.solver.seed, None);
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.costs.cost_type, "f64");
    let solution = record.solution.unwrap();
    let merges = &solution.certificate.dendrogram.merges;
    // Each pair is 1 apart. The pairs' means are 200 apart squared, so 2·ΔSSE is
    // 2 · (2·2/4) · 200 = 400, and Ward joins the pairs at 20.
    assert_eq!(merges[..2], [merge(0, 1, 1.0, 2), merge(2, 3, 1.0, 2)]);
    assert_eq!((merges[2].first, merges[2].second, merges[2].size), (4, 5, 4));
    assert!((merges[2].height - 20.0).abs() < 1e-12);
    let CostValue::Float(cost) = solution.cost else {
        panic!("the cost is not a float");
    };
    assert!((cost - 22.0).abs() < 1e-12);
    assert_eq!(solution.certificate.labels, Some(vec![0, 0, 1, 1]));
}

#[test]
fn single_linkage_without_a_cut_is_a_feasible_summary() {
    let adapter = Linkage {
        method: Method::Single,
        clusters: None,
    };

    let record = run(&adapter, &two_pairs(), Limits::default()).unwrap();

    assert_eq!(record.solver.configuration["clusters"], "none");
    assert_eq!(record.status, Status::Feasible);
    assert_eq!(record.bound, None);
    let certificate = record.solution.unwrap().certificate;
    // The nearest points of the two pairs, (0, 1) and (10, 10), are sqrt(181) apart.
    assert_eq!(certificate.dendrogram.merges[2].height, 181.0_f64.sqrt());
    assert_eq!(certificate.labels, None);
}

#[test]
fn linkage_refuses_a_pmed_file_and_more_clusters_than_points() {
    let adapter = Linkage {
        method: Method::Single,
        clusters: None,
    };
    let error = run(&adapter, &repeated_edge(), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::Read { .. }), "{error}");

    let adapter = Linkage {
        method: Method::Complete,
        clusters: NonZeroUsize::new(5),
    };
    let error = run(&adapter, &two_pairs(), Limits::default()).unwrap_err();
    assert!(matches!(error, RunError::Solve { .. }), "{error}");
}

#[test]
fn linkage_refuses_a_node_limit_that_lloyd_counts_in_iterations() {
    let one_node = Limits {
        nodes: Some(1),
        ..Limits::default()
    };
    let linkage = Linkage {
        method: Method::Single,
        clusters: None,
    };
    let error = run(&linkage, &two_pairs(), one_node).unwrap_err();
    assert_eq!(error.kind(), "unsupported_option");
    assert!(
        error.to_string().contains("clustering.linkage runs to completion"),
        "{error}"
    );

    let lloyd = Lloyd {
        clusters: 2,
        rows: None,
        options: lloyd::Options::default(),
        initial_centres: None,
    };
    let record = run(&lloyd, &two_pairs(), one_node).unwrap();
    assert_eq!(record.limits, one_node);
    assert_eq!(record.statistics.nodes, 1);
}

fn merge(first: usize, second: usize, height: f64, size: usize) -> Merge<f64> {
    Merge {
        first,
        second,
        height,
        size,
    }
}
