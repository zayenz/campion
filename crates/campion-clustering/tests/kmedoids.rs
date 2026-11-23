//! The k-medoids model: instance errors, the checker's violations and BUILD's choices.

use campion_clustering::kmedoids::{Clustering, Initialisation, Instance, InstanceError, Violation, initial_medoids};
use campion_clustering::{Dissimilarity, Distance, Points};
use campion_core::{CheckError, Solution, SolutionChecker};

/// The distances between objects at `positions` on a line.
fn line(positions: &[f64]) -> Dissimilarity<i64> {
    let points = Points::new(positions.to_vec(), positions.len(), 1).unwrap();
    Dissimilarity::from_points_rounded(points.view(), Distance::Euclidean).unwrap()
}

#[test]
fn an_instance_needs_clusters_within_the_objects_and_costs_in_range() {
    let matrix = line(&[0.0, 1.0, 5.0]);
    assert_eq!(Instance::new(&matrix, 0), Err(InstanceError::NoClusters));
    assert_eq!(
        Instance::new(&matrix, 4),
        Err(InstanceError::MoreClustersThanObjects {
            clusters: 4,
            objects: 3
        })
    );
    assert!(Instance::new(&matrix, 3).is_ok());

    // Twice the sum of the largest dissimilarities, 4 · 2^61, leaves i64.
    let large = 1_i64 << 61;
    let far = Dissimilarity::from_square(&[0, large, large, 0], 2).unwrap();
    assert_eq!(Instance::new(&far, 1), Err(InstanceError::CostOutOfRange));
    let near = Dissimilarity::from_square(&[0, large - 1, large - 1, 0], 2).unwrap();
    assert!(Instance::new(&near, 1).is_ok());
}

#[test]
fn the_checker_recomputes_the_cost_and_accepts_any_nearest_medoid() {
    // Object 1 is at distance 1 from both medoids, so either label passes.
    let matrix = line(&[0.0, 1.0, 2.0, 9.0]);
    let instance = Instance::new(&matrix, 2).unwrap();
    for labels in [vec![0, 0, 1, 1], vec![0, 1, 1, 1]] {
        let clustering = Clustering {
            medoids: vec![0, 2],
            labels,
        };
        assert_eq!(instance.recompute_cost(&clustering), Ok(8));
    }
}

#[test]
fn the_checker_rejects_a_wrong_cost() {
    let matrix = line(&[0.0, 1.0, 2.0, 9.0]);
    let instance = Instance::new(&matrix, 2).unwrap();
    let clustering = Clustering {
        medoids: vec![1, 3],
        labels: vec![0, 0, 0, 1],
    };
    let claimed = Solution::new(clustering, 1).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 1,
            recomputed: 2
        })
    );
}

#[test]
fn the_checker_rejects_invalid_medoids_and_labels() {
    let matrix = line(&[0.0, 1.0, 2.0, 9.0]);
    let instance = Instance::new(&matrix, 2).unwrap();
    let cases = [
        (
            vec![1],
            vec![0, 0, 0, 0],
            Violation::WrongMedoidCount { expected: 2, actual: 1 },
        ),
        (vec![1, 4], vec![0, 0, 0, 1], Violation::MedoidOutOfRange { medoid: 4 }),
        (vec![1, 1], vec![0, 0, 0, 1], Violation::RepeatedMedoid { medoid: 1 }),
        (
            vec![1, 3],
            vec![0, 0, 0],
            Violation::WrongLabelCount { expected: 4, actual: 3 },
        ),
        (
            vec![1, 3],
            vec![0, 0, 2, 1],
            Violation::LabelOutOfRange { object: 2, label: 2 },
        ),
        (vec![1, 3], vec![0, 0, 1, 1], Violation::NotNearest { object: 2 }),
    ];
    for (medoids, labels, violation) in cases {
        let clustering = Clustering { medoids, labels };
        assert_eq!(instance.recompute_cost(&clustering), Err(violation));
    }
}

#[test]
fn build_takes_the_central_object_and_then_the_largest_reduction() {
    // Totals 24, 21, 20, 28 and 31 make object 2 first. Adding object 3 or object 4
    // then lowers the total by 16 each, so the lower index, 3, comes next.
    let matrix = line(&[0.0, 1.0, 2.0, 10.0, 11.0]);
    let instance = Instance::new(&matrix, 2).unwrap();
    assert_eq!(initial_medoids(&instance, Initialisation::Build, 0), [2, 3]);
    // BUILD ignores the seed.
    assert_eq!(initial_medoids(&instance, Initialisation::Build, 9), [2, 3]);
}

#[test]
fn random_initialisation_draws_distinct_objects_for_a_seed() {
    let matrix = line(&[0.0, 1.0, 2.0, 10.0, 11.0, 15.0, 20.0]);
    let instance = Instance::new(&matrix, 4).unwrap();
    for seed in 0..50 {
        let mut medoids = initial_medoids(&instance, Initialisation::Random, seed);
        assert_eq!(medoids, initial_medoids(&instance, Initialisation::Random, seed));
        medoids.sort_unstable();
        medoids.dedup();
        assert_eq!(medoids.len(), 4);
        assert!(medoids.iter().all(|&medoid| medoid < 7));
    }
}
