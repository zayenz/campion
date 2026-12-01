//! Dissimilarity matrices: building from points and from a caller's matrix, the typed
//! refusals, and which matrices are known to be metrics.

use campion_clustering::generators::uniform_points;
use campion_clustering::{Coordinate, Dissimilarity, DissimilarityError, Distance, Points, PointsView};

/// The distance between two points computed directly, in `f64`.
fn direct_distance<T: Coordinate>(first: &[T], second: &[T], distance: Distance) -> f64 {
    let mut squared = 0.0;
    for (a, b) in first.iter().zip(second) {
        let difference = a.to_f64() - b.to_f64();
        squared += difference * difference;
    }
    match distance {
        Distance::Euclidean => squared.sqrt(),
        Distance::SquaredEuclidean => squared,
    }
}

fn assert_matches_direct_distances<T: Coordinate>(points: PointsView<'_, T>) {
    let n = points.point_count();
    for distance in [Distance::Euclidean, Distance::SquaredEuclidean] {
        let unrounded = Dissimilarity::from_points(points, distance).unwrap();
        let rounded = Dissimilarity::from_points_rounded(points, distance).unwrap();
        assert_eq!(unrounded.object_count(), n);
        assert_eq!(rounded.object_count(), n);
        for first in 0..n {
            for second in 0..n {
                let expected = direct_distance(points.point(first), points.point(second), distance);
                let context = format!("{distance:?} ({first}, {second})");
                assert_eq!(
                    unrounded.dissimilarity(first, second).to_bits(),
                    expected.to_bits(),
                    "{context}"
                );
                assert_eq!(
                    rounded.dissimilarity(first, second),
                    expected.round() as i64,
                    "{context}"
                );
            }
        }
    }
}

#[test]
fn a_matrix_built_from_points_holds_their_distances() {
    assert_matches_direct_distances(uniform_points::<f64>(17, 3, -50.0..50.0, 5).unwrap().view());
    assert_matches_direct_distances(uniform_points::<f32>(17, 3, -50.0..50.0, 6).unwrap().view());
    let single = Points::new(vec![1.0, 2.0], 1, 2).unwrap();
    assert_matches_direct_distances(single.view());
}

#[test]
fn only_unrounded_euclidean_distances_are_metric() {
    let points = uniform_points::<f64>(5, 2, 0.0..10.0, 1).unwrap();
    let is_metric = |matrix: Result<Dissimilarity<f64>, _>| matrix.unwrap().is_metric();
    let is_rounded_metric = |matrix: Result<Dissimilarity<i64>, _>| matrix.unwrap().is_metric();
    assert!(is_metric(Dissimilarity::from_points(
        points.view(),
        Distance::Euclidean
    )));
    assert!(!is_metric(Dissimilarity::from_points(
        points.view(),
        Distance::SquaredEuclidean
    )));
    for distance in [Distance::Euclidean, Distance::SquaredEuclidean] {
        assert!(!is_rounded_metric(Dissimilarity::from_points_rounded(
            points.view(),
            distance
        )));
    }
}

#[test]
fn only_squared_euclidean_distances_from_points_or_declared_are_squared_euclidean() {
    let points = uniform_points::<f64>(5, 2, 0.0..10.0, 1).unwrap();
    let squared = Dissimilarity::from_points(points.view(), Distance::SquaredEuclidean).unwrap();
    assert!(squared.is_squared_euclidean());
    let euclidean = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
    assert!(!euclidean.is_squared_euclidean());
    // Declaring a matrix metric leaves it squared Euclidean, and the other way round.
    assert!(squared.declare_metric().is_squared_euclidean());
    let declared = euclidean.declare_squared_euclidean();
    assert!(declared.is_squared_euclidean() && declared.is_metric());

    let caller = Dissimilarity::from_square(&[0.0, 4.0, 4.0, 0.0], 2).unwrap();
    assert!(!caller.is_squared_euclidean());
    assert!(caller.declare_squared_euclidean().is_squared_euclidean());
}

#[test]
fn rounding_that_breaks_the_triangle_inequality_is_not_flagged() {
    let points = Points::new(vec![0.0, 1.4, 2.8], 3, 1).unwrap();
    let rounded = Dissimilarity::from_points_rounded(points.view(), Distance::Euclidean).unwrap();
    let pairs = [(0, 1), (1, 2), (0, 2)].map(|(first, second)| rounded.dissimilarity(first, second));
    assert_eq!(pairs, [1, 1, 3]);
    assert!(!rounded.is_metric());
    assert!(rounded.declare_metric().is_metric());
}

#[test]
fn a_caller_matrix_is_symmetric_and_metric_only_when_declared() {
    let entries = [0_i64, 3, 4, 3, 0, 5, 4, 5, 0];
    let matrix = Dissimilarity::from_square(&entries, 3).unwrap();
    assert_eq!(matrix.object_count(), 3);
    for first in 0..3 {
        for second in 0..3 {
            assert_eq!(matrix.dissimilarity(first, second), entries[first * 3 + second]);
        }
    }
    assert!(!matrix.is_metric());
    assert!(matrix.declare_metric().is_metric());
    assert!(
        !Dissimilarity::from_square(&[0.0, 1.5, 1.5, 0.0], 2)
            .unwrap()
            .is_metric()
    );
}

#[test]
fn a_caller_matrix_with_a_problem_is_refused_with_its_entry() {
    let refusal = |entries: &[i64], objects| Dissimilarity::from_square(entries, objects).unwrap_err();
    assert_eq!(refusal(&[], 0), DissimilarityError::NoObjects);
    assert_eq!(
        refusal(&[0, 1, 1], 2),
        DissimilarityError::LengthMismatch {
            expected: Some(4),
            actual: 3
        }
    );
    assert_eq!(
        refusal(&[0, 1, 2, 0], 2),
        DissimilarityError::Asymmetric { row: 1, column: 0 }
    );
    assert_eq!(
        refusal(&[0, 1, 1, 1, 7, 1, 1, 1, 0], 3),
        DissimilarityError::NonZeroDiagonal { object: 1 }
    );
    assert_eq!(
        refusal(&[0, -1, -1, 0], 2),
        DissimilarityError::Negative { row: 0, column: 1 }
    );
    assert_eq!(
        refusal(&[0, i64::MAX, i64::MAX, 0], 2),
        DissimilarityError::NotFinite { row: 0, column: 1 }
    );
    assert_eq!(
        Dissimilarity::from_square(&[0.0, f64::NAN, f64::NAN, 0.0], 2),
        Err(DissimilarityError::NotFinite { row: 0, column: 1 })
    );
}

#[test]
fn a_distance_out_of_the_cost_range_is_refused_with_its_pair() {
    let overflowing = Points::new(vec![0.0, 1.0, 1e200], 3, 1).unwrap();
    assert_eq!(
        Dissimilarity::from_points(overflowing.view(), Distance::SquaredEuclidean),
        Err(DissimilarityError::DistanceOutOfRange { first: 0, second: 2 })
    );
    let beyond_i64 = Points::new(vec![0.0, 1.0, 1e19], 3, 1).unwrap();
    assert!(Dissimilarity::from_points(beyond_i64.view(), Distance::Euclidean).is_ok());
    assert_eq!(
        Dissimilarity::from_points_rounded(beyond_i64.view(), Distance::Euclidean),
        Err(DissimilarityError::DistanceOutOfRange { first: 0, second: 2 })
    );
}
