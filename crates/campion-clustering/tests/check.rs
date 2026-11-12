//! The k-means checker: partition SSE from labels and points, and its rejections.

use campion_clustering::Points;
use campion_clustering::kmeans::{Clustering, Instance, Violation};
use campion_core::{CheckError, Solution, SolutionChecker};

/// Points (0, 0), (2, 0), (0, 4) and (10, 10). Clusters {0, 1, 2} and {3} have means
/// (2/3, 4/3) and (10, 10). The first cluster's squared deviations sum to
/// (4 + 16 + 4) / 9 = 8/3 on x and (16 + 16 + 64) / 9 = 32/3 on y, so the SSE is 40/3.
const COORDINATES: [f64; 8] = [0.0, 0.0, 2.0, 0.0, 0.0, 4.0, 10.0, 10.0];

fn clustering<T>(labels: Vec<usize>, centroids: Vec<T>) -> Clustering<T> {
    Clustering { labels, centroids }
}

#[test]
fn the_cost_is_the_partition_sse_in_both_coordinate_types() {
    let points = Points::new(COORDINATES.to_vec(), 4, 2).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let cost = instance
        .recompute_cost(&clustering(vec![0, 0, 0, 1], vec![0.0; 4]))
        .unwrap();
    assert!((cost - 40.0 / 3.0).abs() < 1e-12);

    let single = COORDINATES.map(|coordinate| coordinate as f32);
    let points = Points::new(single.to_vec(), 4, 2).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let single_cost = instance
        .recompute_cost(&clustering(vec![0, 0, 0, 1], vec![0.0; 4]))
        .unwrap();
    assert_eq!(single_cost, cost);
}

#[test]
fn an_empty_cluster_contributes_nothing() {
    let points = Points::new(COORDINATES.to_vec(), 4, 2).unwrap();
    let instance = Instance::new(points.view(), 3).unwrap();
    let with_empty = clustering(vec![0, 0, 0, 2], vec![0.0; 6]);
    let two = Instance::new(points.view(), 2).unwrap();
    assert_eq!(
        instance.recompute_cost(&with_empty),
        two.recompute_cost(&clustering(vec![0, 0, 0, 1], vec![0.0; 4]))
    );
}

#[test]
fn the_checker_rejects_a_wrong_cost() {
    let points = Points::new(vec![0.0, 2.0, 10.0], 3, 1).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let claimed = Solution::new(clustering(vec![0, 0, 1], vec![1.0, 10.0]), 1.0).unwrap();
    assert_eq!(
        instance.check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 1.0,
            recomputed: 2.0
        })
    );
    let correct = Solution::new(clustering(vec![0, 0, 1], vec![1.0, 10.0]), 2.0).unwrap();
    assert_eq!(instance.check(&correct), Ok(()));
}

#[test]
fn the_checker_rejects_malformed_clusterings() {
    let points = Points::new(vec![0.0_f32, 2.0, 10.0], 3, 1).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    assert_eq!(
        instance.recompute_cost(&clustering(vec![0, 1], vec![0.0; 2])),
        Err(Violation::WrongLabelCount { expected: 3, actual: 2 })
    );
    assert_eq!(
        instance.recompute_cost(&clustering(vec![0, 2, 1], vec![0.0; 2])),
        Err(Violation::LabelOutOfRange { point: 1, label: 2 })
    );
    assert_eq!(
        instance.recompute_cost(&clustering(vec![0, 0, 1], vec![0.0; 3])),
        Err(Violation::WrongCentroidLength { expected: 2, actual: 3 })
    );
}

#[test]
fn the_checker_reports_an_sse_beyond_f64() {
    let points = Points::new(vec![-1e154, 1e154, -1e154, 1e154], 4, 1).unwrap();
    let instance = Instance::new(points.view(), 1).unwrap();
    assert_eq!(
        instance.recompute_cost(&clustering(vec![0; 4], vec![0.0])),
        Err(Violation::CostOutOfRange)
    );
}
