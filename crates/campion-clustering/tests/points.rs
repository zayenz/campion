//! Validation of point sets and k-means instances, and solving from a borrowed buffer.

use campion_clustering::kmeans::{Instance, InstanceError};
use campion_clustering::{Points, PointsError, PointsView, lloyd};
use campion_core::Limits;

fn rejection<T: campion_clustering::Coordinate>(coordinates: &[T], points: usize, dimension: usize) -> PointsError {
    let borrowed = PointsView::new(coordinates, points, dimension).unwrap_err();
    let owned = Points::new(coordinates.to_vec(), points, dimension).unwrap_err();
    assert_eq!(borrowed, owned);
    borrowed
}

#[test]
fn points_reject_coordinates_that_are_not_finite() {
    for bad in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let coordinates = [0.0, 1.0, 2.0, bad, 4.0, 5.0];
        assert_eq!(
            rejection(&coordinates, 3, 2),
            PointsError::NonFiniteCoordinate { point: 1, axis: 1 }
        );
    }
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        assert_eq!(
            rejection(&[bad], 1, 1),
            PointsError::NonFiniteCoordinate { point: 0, axis: 0 }
        );
    }
}

#[test]
fn points_reject_empty_shapes_and_wrong_lengths() {
    assert_eq!(rejection::<f64>(&[], 0, 2), PointsError::NoPoints);
    assert_eq!(rejection::<f32>(&[], 2, 0), PointsError::NoDimensions);
    assert_eq!(
        rejection(&[1.0_f64; 5], 3, 2),
        PointsError::LengthMismatch {
            expected: Some(6),
            actual: 5
        }
    );
    assert_eq!(
        rejection(&[1.0_f32; 2], usize::MAX, 2),
        PointsError::LengthMismatch {
            expected: None,
            actual: 2
        }
    );
}

#[test]
fn a_view_gives_the_shape_and_points() {
    let points = Points::new(vec![1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0], 2, 3).unwrap();
    let view = points.view();
    assert_eq!(view.point_count(), 2);
    assert_eq!(view.dimension(), 3);
    assert_eq!(view.point(1), &[4.0, 5.0, 6.0]);
    assert_eq!(view.coordinates().len(), 6);
}

#[test]
fn instances_need_between_one_cluster_and_one_per_point() {
    let points = Points::new(vec![0.0, 1.0, 2.0], 3, 1).unwrap();
    assert_eq!(Instance::new(points.view(), 0), Err(InstanceError::NoClusters));
    assert_eq!(
        Instance::new(points.view(), 4),
        Err(InstanceError::MoreClustersThanPoints { clusters: 4, points: 3 })
    );
    assert_eq!(Instance::new(points.view(), 3).unwrap().clusters(), 3);
}

#[test]
fn a_borrowed_buffer_solves_as_owned_points_do() {
    let coordinates = [0.5, 1.0, 1.5, 0.0, 8.0, 9.0, 9.5, 8.5, 4.0, 4.5, 20.0, 21.0];
    let owned = Points::new(coordinates.to_vec(), 6, 2).unwrap();
    let borrowed = PointsView::new(&coordinates, 6, 2).unwrap();
    let solve = |view| {
        let instance = Instance::new(view, 3).unwrap();
        lloyd::solve(&instance, lloyd::Options::default(), Limits::default())
            .unwrap()
            .outcome
    };
    assert_eq!(solve(borrowed), solve(owned.view()));
}
