//! The seeding methods: determinism, distinct centres on repeated coordinates, and the
//! preference of k-means++ for far points.

use std::collections::BTreeSet;

use campion_clustering::Points;
use campion_clustering::generators::uniform_points;
use campion_clustering::kmeans::Instance;
use campion_clustering::kmeans::seeding::{Seeding, initial_centres};

const SEEDINGS: [Seeding; 3] = [Seeding::Uniform, Seeding::KMeansPlusPlus, Seeding::GreedyKMeansPlusPlus];

/// Asserts that every seeding gives `clusters` distinct indices of `points`, the same
/// for a seed, over many seeds.
fn assert_distinct_and_repeatable(points: &Points<f64>, clusters: usize) {
    let instance = Instance::new(points.view(), clusters).unwrap();
    for seeding in SEEDINGS {
        for seed in 0..50 {
            let centres = initial_centres(&instance, seeding, seed).unwrap();
            let distinct: BTreeSet<usize> = centres.iter().copied().collect();
            assert_eq!(distinct.len(), clusters, "{seeding:?} with seed {seed}");
            assert!(distinct.iter().all(|&centre| centre < points.view().point_count()));
            assert_eq!(centres, initial_centres(&instance, seeding, seed).unwrap());
        }
    }
}

#[test]
fn each_seeding_picks_k_distinct_points_for_a_seed() {
    let points = uniform_points::<f64>(10, 3, -1.0..1.0, 5).unwrap();
    for clusters in [1, 4, 10] {
        assert_distinct_and_repeatable(&points, clusters);
    }
}

#[test]
fn repeated_coordinates_still_give_distinct_centres() {
    // Three distinct positions among eight points: once every position holds a centre,
    // every weight is zero.
    let duplicates = Points::new(vec![0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 5.0, 5.0], 8, 1).unwrap();
    assert_distinct_and_repeatable(&duplicates, 5);
    let identical = Points::new(vec![2.5; 12], 6, 2).unwrap();
    assert_distinct_and_repeatable(&identical, 6);
}

#[test]
fn k_means_plus_plus_prefers_far_points() {
    // Points 0 and 1 are close together and point 2 is far from both.
    let points = Points::new(vec![0.0, 1.0, 100.0], 3, 1).unwrap();
    let instance = Instance::new(points.view(), 2).unwrap();
    let (mut far, mut near) = (0, 0);
    for seed in 0..1000 {
        let centres = initial_centres(&instance, Seeding::KMeansPlusPlus, seed).unwrap();
        match centres[..] {
            [0 | 1, 2] => far += 1,
            [0, 1] | [1, 0] => near += 1,
            _ => {}
        }
    }
    // A near point is picked second with a chance of about 1 in 10,000.
    assert!(far > 500, "far {far}");
    assert!(near < 10, "near {near}");
}

#[test]
fn each_seeding_reads_back_from_its_name() {
    for seeding in SEEDINGS {
        assert_eq!(seeding.to_string().parse(), Ok(seeding));
    }
    let error = "kmeans++".parse::<Seeding>().unwrap_err();
    assert_eq!(error.name, "kmeans++");
}
