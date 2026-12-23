use std::num::NonZeroU32;

use campion_core::Limits;
use campion_random::SplitMix64;
use rayon::ThreadPoolBuilder;

use super::*;
use crate::generators::{GaussianMixture, gaussian_mixture, uniform_points};
use crate::kmeans::Instance;
use crate::kmeans::seeding::{Seeding, initial_centres};
use crate::lloyd::{self, AssignmentStep, Budget, FullScan};
use crate::points::Points;
use crate::random::index_below;

#[test]
fn repair_gives_empty_clusters_the_farthest_spare_points_in_order() {
    // Cluster 0 holds points 0 to 2, cluster 1 is empty, cluster 2 holds only
    // point 3, the farthest, and cluster 3 is empty. Points 1 and 2 tie.
    let mut labels = vec![0, 0, 0, 2];
    let distances = [1.0, 4.0, 4.0, 9.0];
    assert!(repair_empty(&mut labels, &distances, &[3, 0, 1, 0]));
    // Point 3 is a singleton, so cluster 1 takes point 1, the lower of the tie,
    // and cluster 3 takes point 2. Point 1 is now alone and stays.
    assert_eq!(labels, [0, 1, 3, 2]);
}

#[test]
fn repair_leaves_labels_alone_without_empty_clusters() {
    let mut labels = vec![0, 1, 1];
    assert!(!repair_empty(&mut labels, &[0.0_f32, 1.0, 2.0], &[1, 2]));
    assert_eq!(labels, [0, 1, 1]);
}

/// The per-point scan that the assignment kernel replaced: the current label's distance
/// first, then the other labels in ascending order, each taken on a strictly smaller
/// distance.
fn reference_nearest<T: Coordinate>(point: &[T], centroids: &[T], current: usize) -> (usize, T) {
    let distance_to = |centroid: &[T]| {
        zip(point, centroid).fold(T::ZERO, |sum, (&first, &second)| {
            let difference = first - second;
            sum + difference * difference
        })
    };
    let dimension = point.len();
    let mut nearest = (
        current,
        distance_to(&centroids[current * dimension..(current + 1) * dimension]),
    );
    for (label, centroid) in centroids.chunks_exact(dimension).enumerate() {
        let distance = distance_to(centroid);
        if label != current && distance < nearest.1 {
            nearest = (label, distance);
        }
    }
    nearest
}

/// The reference's assignment pass, which [`assign`] must match bit for bit.
fn reference_assign<T: Coordinate>(
    points: PointsView<'_, T>,
    centroids: &[T],
    labels: &mut [usize],
) -> Result<Pass<T>, NumericRangeError> {
    let mut distances = Vec::with_capacity(labels.len());
    let mut labels_changed = false;
    for (point, label) in zip(points.coordinates().chunks_exact(points.dimension()), labels.iter_mut()) {
        let (nearest, distance) = reference_nearest(point, centroids, *label);
        if !distance.is_finite() {
            return Err(NumericRangeError);
        }
        labels_changed |= nearest != *label;
        *label = nearest;
        distances.push(distance);
    }
    let sums = ClusterSums::of_labels(points, labels, centroids.len() / points.dimension());
    Ok(Pass {
        distances,
        sums,
        labels_changed,
    })
}

/// Lloyd's assignment step by the reference scan.
struct ReferenceScan;

impl<T: Coordinate> AssignmentStep<T> for ReferenceScan {
    fn assign(
        &mut self,
        points: PointsView<'_, T>,
        centroids: &[T],
        labels: &mut [usize],
    ) -> Result<Pass<T>, NumericRangeError> {
        reference_assign(points, centroids, labels)
    }

    fn centroids_moved(&mut self, _labels: &[usize], _previous: &[T], _current: &[T], _was_repaired: bool) {}

    fn distance_count(&self) -> u64 {
        0
    }
}

/// Runs `run` on rayon pools of one and of three threads.
fn in_pools(run: impl Fn() + Send + Sync) {
    for threads in [1, 3] {
        ThreadPoolBuilder::new()
            .num_threads(threads)
            .build()
            .unwrap()
            .install(&run);
    }
}

fn bits<T: Coordinate>(values: &[T]) -> Vec<u64> {
    values.iter().map(|value| value.to_f64().to_bits()).collect()
}

/// Asserts that [`assign`] and the reference give the same labels, distances, sums and
/// change flag, or both fail, from the labels `start`.
fn assert_assign_matches_reference<T: Coordinate>(points: PointsView<'_, T>, centroids: &[T], start: &[usize]) {
    in_pools(|| {
        let (mut labels, mut expected_labels) = (start.to_vec(), start.to_vec());
        let pass = assign(points, centroids, &mut labels);
        let expected = reference_assign(points, centroids, &mut expected_labels);
        match (pass, expected) {
            (Ok(pass), Ok(expected)) => {
                assert_eq!(labels, expected_labels);
                assert_eq!(bits(&pass.distances), bits(&expected.distances));
                assert_eq!(pass.sums, expected.sums);
                assert_eq!(pass.labels_changed, expected.labels_changed);
            }
            (Err(NumericRangeError), Err(NumericRangeError)) => {}
            (pass, expected) => panic!("assign gave {:?}, the reference {:?}", pass.is_ok(), expected.is_ok()),
        }
    });
}

/// Points with integer coordinates in [−3, 3], so that many distances tie exactly.
fn integer_points<T: Coordinate>(points: usize, dimension: usize, seed: u64) -> Points<T> {
    let uniform = uniform_points::<T>(points, dimension, -3.0..3.0, seed).unwrap();
    let rounded = uniform
        .view()
        .coordinates()
        .iter()
        .map(|x| T::from_f64(x.to_f64().round()));
    Points::new(rounded.collect(), points, dimension).unwrap()
}

fn random_indices(count: usize, bound: usize, random: &mut SplitMix64) -> Vec<usize> {
    (0..count).map(|_| index_below(random, bound)).collect()
}

fn centroids_at<T: Coordinate>(points: PointsView<'_, T>, rows: &[usize]) -> Vec<T> {
    rows.iter().flat_map(|&row| points.point(row)).copied().collect()
}

fn assert_matches_reference_on_ties<T: Coordinate>() {
    let mut random = SplitMix64::new(7);
    for dimension in [1, 2, 7, 128] {
        for clusters in [3, 17, 70, 300] {
            let points = integer_points::<T>(2500, dimension, 11);
            let centroids = centroids_at(points.view(), &random_indices(clusters, 2500, &mut random));
            let start = random_indices(2500, clusters, &mut random);
            assert_assign_matches_reference(points.view(), &centroids, &start);

            let rows = random_indices(1500, 2500, &mut random);
            let expected: Vec<usize> = rows
                .iter()
                .map(|&row| reference_nearest(points.view().point(row), &centroids, 0).0)
                .collect();
            in_pools(|| assert_eq!(nearest_labels(points.view(), &rows, &centroids).unwrap(), expected));
        }
    }
}

#[test]
fn assignment_matches_the_per_point_scan_in_f32() {
    assert_matches_reference_on_ties::<f32>();
}

#[test]
fn assignment_matches_the_per_point_scan_in_f64() {
    assert_matches_reference_on_ties::<f64>();
}

#[test]
fn ties_keep_the_current_label_or_take_the_lowest_across_tiles() {
    // At d = 128 a tile holds 64 centroids in f32 and 32 in f64, so labels 5 and 100,
    // which coincide, lie in different tiles. Every other centroid is farther.
    fn check<T: Coordinate>() {
        let dimension = 128;
        let mut centroids: Vec<T> = (0..120 * dimension)
            .map(|i| T::from_f64(10.0 + (i / dimension) as f64))
            .collect();
        for label in [5, 100] {
            centroids[label * dimension..(label + 1) * dimension].fill(T::ZERO);
        }
        let coordinates = vec![T::ZERO; 2 * dimension];
        let points = PointsView::new(&coordinates, 2, dimension).unwrap();
        let mut labels = vec![0, 100];
        let pass = assign(points, &centroids, &mut labels).unwrap();
        assert_eq!(labels, [5, 100]);
        assert!(pass.labels_changed);
    }
    check::<f32>();
    check::<f64>();
}

#[test]
fn overflowing_distances_match_the_reference() {
    let coordinates = [3e38_f32, 3e38, 3e38, -3e38];
    let points = PointsView::new(&coordinates, 2, 2).unwrap();
    // Every distance overflows.
    let far = [-3e38_f32, -3e38, -3e38, 3e38];
    assert!(assign(points, &far, &mut [0, 0]).is_err());
    assert_assign_matches_reference(points, &far, &[0, 1]);
    // Each point's current centroid is infinitely far and another is at distance zero.
    let near = [-3e38_f32, -3e38, 3e38, 3e38, 3e38, -3e38];
    let mut labels = [0, 0];
    assign(points, &near, &mut labels).unwrap();
    assert_eq!(labels, [1, 2]);
    assert_assign_matches_reference(points, &near, &[0, 0]);
}

#[test]
fn a_nan_centroid_follows_the_reference() {
    // Points cannot hold NaN, and the algorithms check their centroids, so this guards
    // the tie rule alone.
    let points = integer_points::<f64>(40, 3, 5);
    // Label 3 lies in the first block of eight, and labels 8 to 11 after it.
    let mut centroids = centroids_at(points.view(), &(0..12).collect::<Vec<_>>());
    centroids[9..12].fill(f64::NAN);
    let start: Vec<usize> = (0..40).map(|point| point % 3).collect();
    assert_assign_matches_reference(points.view(), &centroids, &start);
    // A point whose current centroid is NaN keeps it, so both fail.
    assert_assign_matches_reference(points.view(), &centroids, &[3; 40]);
}

#[test]
fn lloyd_iterates_match_the_per_point_scan() {
    fn check<T: Coordinate>() {
        let mixture = GaussianMixture {
            points: 2000,
            dimension: 128,
            clusters: 100,
            centre_range: 100.0,
            deviation: 10.0,
            seed: 3,
        };
        let points = gaussian_mixture::<T>(&mixture).unwrap();
        let instance = Instance::new(points.view(), 100).unwrap();
        let centres = initial_centres(&instance, Seeding::Uniform, 1).unwrap();
        let budget = || Budget::starting_now(NonZeroU32::new(10), Limits::default());
        let expected = lloyd::iterate(&instance, &centres, budget(), &mut ReferenceScan).unwrap();
        in_pools(|| {
            let tiled = lloyd::iterate(&instance, &centres, budget(), &mut FullScan::default()).unwrap();
            assert_eq!(tiled.outcome, expected.outcome);
            assert_eq!(tiled.statistics.nodes, expected.statistics.nodes);
        });
        assert!(expected.statistics.nodes > 2, "too few iterations to compare");
    }
    check::<f32>();
    check::<f64>();
}
