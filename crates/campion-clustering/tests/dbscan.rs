//! DBSCAN and its checker: constructed instances whose labels follow from the
//! definitions, each violation the checker reports, and generated Gaussian mixtures with
//! uniform noise and random matrices, whose labellings the checker accepts. The
//! point-based path over 2-D points gives the labels of the matrix path.

use campion_clustering::dbscan::{
    self, Clustering, Instance, InstanceError, PlaneInstance, PlaneInstanceError, Violation,
};
use campion_clustering::generators::{GaussianMixture, noisy_gaussian_mixture, random_dissimilarity, uniform_points};
use campion_clustering::{Coordinate, Dissimilarity, Distance, Points, PointsView};
use campion_core::{CheckError, Cost, Outcome, Solution, SolutionChecker};
use campion_testkit::{property_config, shuffled};
use proptest::prelude::*;

/// The distances between objects at `positions` on a line.
fn line(positions: &[i64]) -> Dissimilarity<i64> {
    let objects = positions.len();
    let entries: Vec<i64> = (0..objects * objects)
        .map(|index| (positions[index / objects] - positions[index % objects]).abs())
        .collect();
    Dissimilarity::from_square(&entries, objects).unwrap()
}

/// Returns DBSCAN's labels, which the checker must accept with the reported cost, and
/// which the outcome must report as optimal.
fn labels<C: Cost + Copy>(instance: &Instance<'_, C>) -> Vec<Option<usize>> {
    let Outcome::Optimal { solution, .. } = dbscan::solve(instance).outcome else {
        panic!("DBSCAN reported another outcome than optimal");
    };
    assert_eq!(instance.check(&solution), Ok(()));
    solution.assignment().labels.clone()
}

/// Objects at −4, −3, −2, 0, 2, 3 and 4. With eps 2 and min_points 4, only −2 and 2 are
/// core objects, two apart from 0 and four apart from each other, so they form two
/// clusters, and the border object at 0 is within reach of both.
fn two_clusters_sharing_a_border() -> Dissimilarity<i64> {
    line(&[-4, -3, -2, 0, 2, 3, 4])
}

#[test]
fn an_instance_needs_a_valid_eps_and_min_points() {
    let matrix = line(&[0, 1]);
    assert_eq!(Instance::new(&matrix, -1, 2), Err(InstanceError::InvalidEps));
    assert_eq!(Instance::new(&matrix, 1, 0), Err(InstanceError::NoMinPoints));
    let real = Dissimilarity::from_square(&[0.0, 1.0, 1.0, 0.0], 2).unwrap();
    assert_eq!(Instance::new(&real, f64::NAN, 2), Err(InstanceError::InvalidEps));
    assert!(Instance::new(&matrix, 0, 1).is_ok());
    assert!(Instance::new(&matrix, i64::INFINITY, 1).is_ok());
}

#[test]
fn far_apart_objects_are_all_noise() {
    let matrix = line(&[0, 10, 20]);
    let instance = Instance::new(&matrix, 1, 2).unwrap();
    assert_eq!(labels(&instance), [None, None, None]);
    assert_eq!(dbscan::solve(&instance).outcome.bound(), Some(3));
}

#[test]
fn a_dense_chain_is_one_cluster() {
    let matrix = line(&[0, 1, 2, 3]);
    let instance = Instance::new(&matrix, 1, 2).unwrap();
    assert_eq!(labels(&instance), [Some(0); 4]);
}

#[test]
fn a_pair_at_exactly_eps_are_neighbours() {
    let matrix = line(&[0, 5]);
    let at_eps = Instance::new(&matrix, 5, 2).unwrap();
    assert_eq!(labels(&at_eps), [Some(0), Some(0)]);
    let below = Instance::new(&matrix, 4, 2).unwrap();
    assert_eq!(labels(&below), [None, None]);

    let real = Dissimilarity::from_square(&[0.0, 0.5, 0.5, 0.0], 2).unwrap();
    let at_eps = Instance::new(&real, 0.5, 2).unwrap();
    assert_eq!(labels(&at_eps), [Some(0), Some(0)]);
}

#[test]
fn an_object_counts_itself_towards_min_points() {
    // Objects 0 and 1 each have one other neighbour, which with themselves makes two.
    let matrix = line(&[0, 1, 10]);
    let instance = Instance::new(&matrix, 1, 2).unwrap();
    assert_eq!(labels(&instance), [Some(0), Some(0), None]);
    // With min_points 1 every object is a core object, alone or not.
    let alone = Instance::new(&matrix, 1, 1).unwrap();
    assert_eq!(labels(&alone), [Some(0), Some(0), Some(1)]);
}

#[test]
fn a_border_object_goes_to_the_first_cluster_and_either_passes() {
    let matrix = two_clusters_sharing_a_border();
    let instance = Instance::new(&matrix, 2, 4).unwrap();
    let first = [Some(0), Some(0), Some(0), Some(0), Some(1), Some(1), Some(1)];
    assert_eq!(labels(&instance), first);

    let mut second = first;
    second[3] = Some(1);
    let clustering = Clustering {
        labels: second.to_vec(),
    };
    assert_eq!(instance.recompute_cost(&clustering), Ok(0));
    // The clusters may be numbered in either order.
    let renumbered = first.map(|label| label.map(|label| 1 - label));
    let clustering = Clustering {
        labels: renumbered.to_vec(),
    };
    assert_eq!(instance.recompute_cost(&clustering), Ok(0));
}

#[test]
fn the_checker_rejects_a_wrong_noise_count() {
    let matrix = line(&[0, 1, 10]);
    let instance = Instance::new(&matrix, 1, 2).unwrap();
    let clustering = Clustering {
        labels: vec![Some(0), Some(0), None],
    };
    assert_eq!(
        instance.check(&Solution::new(clustering, 0).unwrap()),
        Err(CheckError::WrongCost {
            claimed: 0,
            recomputed: 1
        })
    );
}

#[test]
fn the_checker_reports_each_violation() {
    let shared = two_clusters_sharing_a_border();
    let shared = Instance::new(&shared, 2, 4).unwrap();
    let chain = line(&[0, 1, 2, 3]);
    let chain = Instance::new(&chain, 1, 2).unwrap();
    let valid = [Some(0), Some(0), Some(0), Some(0), Some(1), Some(1), Some(1)];
    let with = |object: usize, label: Option<usize>| {
        let mut labels = valid.to_vec();
        labels[object] = label;
        labels
    };
    let cases = [
        (
            shared,
            vec![Some(0); 6],
            Violation::WrongLabelCount { expected: 7, actual: 6 },
        ),
        (shared, with(2, None), Violation::CoreNoise { object: 2 }),
        (
            chain,
            vec![Some(0), Some(0), Some(1), Some(1)],
            Violation::SplitCluster { first: 0, second: 2 },
        ),
        (
            shared,
            vec![Some(0); 7],
            Violation::MergedClusters { first: 2, second: 4 },
        ),
        (
            shared,
            with(4, Some(2)),
            Violation::LabelOutOfRange { object: 4, label: 2 },
        ),
        (shared, with(0, None), Violation::NoiseNearCore { object: 0, core: 2 }),
        (
            shared,
            with(0, Some(1)),
            Violation::BorderTooFar { object: 0, label: 1 },
        ),
    ];
    for (instance, labels, violation) in cases {
        let clustering = Clustering { labels };
        assert_eq!(instance.recompute_cost(&clustering), Err(violation), "{clustering:?}");
    }
}

#[test]
fn dbscan_finds_the_clusters_and_noise_of_gaussian_mixtures() {
    for seed in 0..5 {
        let mixture = GaussianMixture {
            points: 300,
            dimension: 2,
            clusters: 3,
            centre_range: 100.0,
            deviation: 2.0,
            seed,
        };
        let points = noisy_gaussian_mixture::<f64>(&mixture, 30).unwrap();
        let matrix = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
        let instance = Instance::new(&matrix, 3.0, 5).unwrap();

        let labels = labels(&instance);
        let clusters = labels.iter().flatten().max().map_or(0, |&last| last + 1);
        assert!((1..=3).contains(&clusters), "seed {seed}: {clusters} clusters");
        // The mixture's points are dense, and most of the scattered noise is not.
        assert!(labels[..300].iter().filter(|label| label.is_none()).count() < 15);
        assert!(labels[300..].iter().filter(|label| label.is_none()).count() > 15);
    }
}

/// Returns the labels of the point-based and the matrix-based DBSCAN of `points`, with
/// `eps` the radius of both, after confirming that each checker accepts its result.
fn plane_and_matrix_labels<T: Coordinate>(
    points: PointsView<'_, T>,
    eps: f64,
    min_points: usize,
) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    let plane = PlaneInstance::new(points, eps, min_points).unwrap();
    let report = dbscan::solve_plane(&plane);
    let solution = report.outcome.solution().unwrap();
    assert_eq!(plane.check(solution), Ok(()));
    let matrix = Dissimilarity::from_points(points, Distance::Euclidean).unwrap();
    let matrix_labels = labels(&Instance::new(&matrix, eps, min_points).unwrap());
    (solution.assignment().labels.clone(), matrix_labels)
}

#[test]
fn the_plane_path_labels_gaussian_mixtures_as_the_matrix_does() {
    for seed in 0..3 {
        let mixture = GaussianMixture {
            points: 400,
            dimension: 2,
            clusters: 4,
            centre_range: 50.0,
            deviation: 3.0,
            seed,
        };
        let wide = noisy_gaussian_mixture::<f64>(&mixture, 80).unwrap();
        let narrow = noisy_gaussian_mixture::<f32>(&mixture, 80).unwrap();
        for (eps, min_points) in [(0.5, 2), (1.5, 4), (3.0, 5), (6.0, 12)] {
            let (plane, matrix) = plane_and_matrix_labels(wide.view(), eps, min_points);
            assert_eq!(plane, matrix, "f64, seed {seed}, eps {eps}, min_points {min_points}");
            let (plane, matrix) = plane_and_matrix_labels(narrow.view(), eps, min_points);
            assert_eq!(plane, matrix, "f32, seed {seed}, eps {eps}, min_points {min_points}");
        }
    }
}

/// On a grid of step 0.1, many pairs lie at distances such as 0.1, 0.3 or 0.5 whose
/// `f64` value rounds either side of the same `eps`, so the point-based test must round
/// exactly as the matrix does to agree with it.
#[test]
fn the_plane_path_agrees_with_the_matrix_at_rounded_distances() {
    let side = 12;
    let coordinates: Vec<f64> = (0..side * side)
        .flat_map(|cell| [f64::from(cell % side) * 0.1, f64::from(cell / side) * 0.1])
        .collect();
    let grid = Points::new(coordinates, (side * side) as usize, 2).unwrap();
    for eps in [0.1, 0.2, 0.3, 0.5, 0.1_f64.hypot(0.2), 0.3_f64.hypot(0.4)] {
        for eps in [eps.next_down(), eps, eps.next_up()] {
            for min_points in [3, 5, 9] {
                let (plane, matrix) = plane_and_matrix_labels(grid.view(), eps, min_points);
                assert_eq!(plane, matrix, "eps {eps}, min_points {min_points}");
            }
        }
    }
}

#[test]
fn the_plane_path_labels_uniform_points_as_the_matrix_does() {
    let points = uniform_points::<f64>(500, 2, -1e6..1e6, 11).unwrap();
    for (eps, min_points) in [(0.0, 1), (5e4, 3), (1e5, 6), (f64::INFINITY, 2)] {
        let (plane, matrix) = plane_and_matrix_labels(points.view(), eps, min_points);
        assert_eq!(plane, matrix, "eps {eps}, min_points {min_points}");
    }
}

#[test]
fn a_plane_instance_needs_planar_points_in_range_and_valid_parameters() {
    let pair = Points::new(vec![0.0, 0.0, 1.0, 1.0], 2, 2).unwrap();
    assert_eq!(
        PlaneInstance::new(pair.view(), -1.0, 2).unwrap_err(),
        PlaneInstanceError::Parameter(InstanceError::InvalidEps)
    );
    assert_eq!(
        PlaneInstance::new(pair.view(), f64::NAN, 2).unwrap_err(),
        PlaneInstanceError::Parameter(InstanceError::InvalidEps)
    );
    assert_eq!(
        PlaneInstance::new(pair.view(), 1.0, 0).unwrap_err(),
        PlaneInstanceError::Parameter(InstanceError::NoMinPoints)
    );
    let line = Points::new(vec![0.0, 1.0, 2.0], 3, 1).unwrap();
    assert_eq!(
        PlaneInstance::new(line.view(), 1.0, 2).unwrap_err(),
        PlaneInstanceError::NotPlanar { dimension: 1 }
    );
    let tiny = Points::new(vec![0.0, 0.0, 1e-300, 0.0], 2, 2).unwrap();
    assert_eq!(
        PlaneInstance::new(tiny.view(), 1.0, 2).unwrap_err(),
        PlaneInstanceError::CoordinateOutOfRange { point: 1 }
    );
}

#[test]
fn the_plane_checker_rejects_a_noise_point_near_a_core_point() {
    // Three points within 1 of each other and one far away.
    let points = Points::new(vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 5.0, 5.0], 4, 2).unwrap();
    let instance = PlaneInstance::new(points.view(), 1.0, 2).unwrap();
    let clustering = Clustering {
        labels: vec![Some(0), Some(0), None, None],
    };
    assert_eq!(
        instance.recompute_cost(&clustering),
        Err(Violation::CoreNoise { object: 2 })
    );
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_checker_accepts_dbscan_on_random_matrices(
        objects in 1_usize..=12,
        eps in 0_i64..=20,
        min_points in 1_usize..=5,
        seed: u64,
    ) {
        let matrix = random_dissimilarity(objects, 20, seed).unwrap();
        let instance = Instance::new(&matrix, eps, min_points).unwrap();
        let report = dbscan::solve(&instance);
        prop_assert_eq!(instance.check(report.outcome.solution().unwrap()), Ok(()));
    }

    #[test]
    fn permuting_the_objects_keeps_the_noise_count(
        objects in 1_usize..=12,
        eps in 0_i64..=20,
        min_points in 1_usize..=5,
        seed: u64,
        salt: u64,
    ) {
        let matrix = random_dissimilarity(objects, 20, seed).unwrap();
        let order = shuffled(objects, salt);
        let permuted: Vec<i64> = (0..objects * objects)
            .map(|index| matrix.dissimilarity(order[index / objects], order[index % objects]))
            .collect();
        let permuted = Dissimilarity::from_square(&permuted, objects).unwrap();
        let noise = |matrix: &Dissimilarity<i64>| {
            let instance = Instance::new(matrix, eps, min_points).unwrap();
            dbscan::solve(&instance).outcome.bound()
        };
        prop_assert_eq!(noise(&matrix), noise(&permuted));
    }
}
