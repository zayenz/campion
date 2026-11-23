//! The k-center model: instance errors, the checker's violations and the checker of a
//! separation's lower bound.

use campion_clustering::Dissimilarity;
use campion_clustering::kcenter::{BoundViolation, Clustering, HalfUp, Instance, InstanceError, Separation, Violation};
use campion_core::{Bound, CheckError, Solution, SolutionChecker};

/// The distances between objects at 0, 1, 2 and 9 on a line, which are a metric.
fn line() -> Dissimilarity<i64> {
    #[rustfmt::skip]
    let entries = [
        0, 1, 2, 9,
        1, 0, 1, 8,
        2, 1, 0, 7,
        9, 8, 7, 0,
    ];
    Dissimilarity::from_square(&entries, 4).unwrap().declare_metric()
}

fn bound(value: i64, objects: Vec<usize>, distance: i64) -> Bound<i64, Separation<i64>> {
    Bound {
        value,
        witness: Separation { objects, distance },
    }
}

#[test]
fn an_instance_needs_clusters_within_the_objects() {
    let matrix = line();
    assert_eq!(Instance::new(&matrix, 0), Err(InstanceError::NoClusters));
    assert_eq!(
        Instance::new(&matrix, 5),
        Err(InstanceError::MoreClustersThanObjects {
            clusters: 5,
            objects: 4
        })
    );
    assert!(Instance::new(&matrix, 4).is_ok());
}

#[test]
fn the_checker_recomputes_the_radius_and_accepts_any_nearest_centre() {
    // Object 1 is at distance 1 from both centres, so either label passes.
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    for labels in [vec![0, 0, 1, 1], vec![0, 1, 1, 1]] {
        let clustering = Clustering {
            centres: vec![0, 2],
            labels,
        };
        assert_eq!(instance.recompute_cost(&clustering), Ok(7));
    }
}

#[test]
fn the_checker_rejects_a_wrong_radius() {
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    let clustering = Clustering {
        centres: vec![1, 3],
        labels: vec![0, 0, 0, 1],
    };
    let claimed = Solution::new(clustering, 2).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 2,
            recomputed: 1
        })
    );
}

#[test]
fn the_checker_reports_each_violation() {
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    let cases = [
        (
            vec![0],
            vec![0; 4],
            Violation::WrongCentreCount { expected: 2, actual: 1 },
        ),
        (vec![0, 4], vec![0; 4], Violation::CentreOutOfRange { centre: 4 }),
        (vec![2, 2], vec![0; 4], Violation::RepeatedCentre { centre: 2 }),
        (
            vec![0, 3],
            vec![0; 3],
            Violation::WrongLabelCount { expected: 4, actual: 3 },
        ),
        (
            vec![0, 3],
            vec![0, 0, 2, 1],
            Violation::LabelOutOfRange { object: 2, label: 2 },
        ),
        (vec![0, 3], vec![0, 0, 0, 0], Violation::NotNearest { object: 3 }),
    ];
    for (centres, labels, violation) in cases {
        let clustering = Clustering { centres, labels };
        assert_eq!(instance.recompute_cost(&clustering), Err(violation));
    }
}

#[test]
fn a_separation_certifies_half_its_distance_rounded_up() {
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    // Objects 0, 2 and 3 are pairwise at least 2 apart.
    assert_eq!(instance.check_bound(&bound(1, vec![0, 3, 2], 2)), Ok(()));
    // Objects 0, 1 and 3 are pairwise at least 1 apart, which certifies ⌈1/2⌉ = 1.
    assert_eq!(instance.check_bound(&bound(1, vec![0, 3, 1], 1)), Ok(()));
    // A weaker bound passes too.
    assert_eq!(instance.check_bound(&bound(0, vec![0, 3, 2], 2)), Ok(()));
    assert_eq!(
        instance.check_bound(&bound(2, vec![0, 3, 2], 2)),
        Err(BoundViolation::AboveHalfDistance)
    );
}

#[test]
fn the_bound_checker_rejects_objects_closer_than_claimed() {
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    assert_eq!(
        instance.check_bound(&bound(2, vec![0, 3, 2], 3)),
        Err(BoundViolation::TooClose { first: 0, second: 2 })
    );
}

#[test]
fn the_bound_checker_reports_each_malformed_separation() {
    let matrix = line();
    let instance = Instance::new(&matrix, 2).unwrap();
    let cases = [
        (vec![0, 3], BoundViolation::WrongObjectCount { expected: 3, actual: 2 }),
        (vec![0, 3, 4], BoundViolation::ObjectOutOfRange { object: 4 }),
        (vec![0, 3, 0], BoundViolation::RepeatedObject { object: 0 }),
    ];
    for (objects, violation) in cases {
        assert_eq!(instance.check_bound(&bound(0, objects, 0)), Err(violation));
    }

    let floats = Dissimilarity::from_square(&[0.0, 1.0, 1.0, 0.0], 2)
        .unwrap()
        .declare_metric();
    let instance = Instance::new(&floats, 1).unwrap();
    let nan = Bound {
        value: 0.0,
        witness: Separation {
            objects: vec![0, 1],
            distance: f64::NAN,
        },
    };
    assert_eq!(instance.check_bound(&nan), Err(BoundViolation::InvalidDistance));
}

#[test]
fn a_matrix_not_known_to_be_metric_certifies_nothing() {
    // 1 + 1 < 100, so the triangle inequality fails.
    let matrix = Dissimilarity::from_square(&[0, 1, 100, 1, 0, 1, 100, 1, 0], 3).unwrap();
    let instance = Instance::new(&matrix, 1).unwrap();
    assert_eq!(
        instance.check_bound(&bound(0, vec![0, 2], 100)),
        Err(BoundViolation::NotMetric)
    );
}

#[test]
fn half_up_rounds_integers_up_and_keeps_infinity() {
    assert_eq!([0_i64, 1, 2, 3].map(HalfUp::half_up), [0, 1, 1, 2]);
    assert_eq!(i64::MAX.half_up(), i64::MAX);
    assert_eq!((i64::MAX - 1).half_up(), i64::MAX / 2);
    assert_eq!(3.0_f64.half_up(), 1.5);
}
