//! Hierarchical linkage and its checker: hand-computed dendrograms of points on a line,
//! each violation the checker reports, single linkage against a minimum spanning forest,
//! the flat cut, and generated inputs whose dendrograms the checker accepts for every
//! method.

use campion_clustering::generators::{GaussianMixture, gaussian_mixture, random_dissimilarity};
use campion_clustering::linkage::{
    self, CutError, Dendrogram, Height, Instance, InstanceError, Merge, Method, Violation,
};
use campion_clustering::{Dissimilarity, Distance, Points};
use campion_core::{CheckError, Outcome, Solution, SolutionChecker};
use campion_graph::Graph;
use campion_graph::spanning::minimum_spanning_forest;
use campion_testkit::property_config;
use proptest::prelude::*;

/// The distances between objects at `positions` on a line.
fn line(positions: &[i64]) -> Dissimilarity<i64> {
    let objects = positions.len();
    let entries: Vec<i64> = (0..objects * objects)
        .map(|index| (positions[index / objects] - positions[index % objects]).abs())
        .collect();
    Dissimilarity::from_square(&entries, objects).unwrap()
}

/// The `distance` matrix of points at `positions` on a line.
fn real_line(positions: &[f64], distance: Distance) -> Dissimilarity<f64> {
    let points = Points::new(positions.to_vec(), positions.len(), 1).unwrap();
    Dissimilarity::from_points(points.view(), distance).unwrap()
}

/// The matrix that `method` takes over points at `positions` on a line: their squared
/// distances for Ward and their distances otherwise.
fn line_for(method: Method, positions: &[f64]) -> Dissimilarity<f64> {
    let distance = match method {
        Method::Ward => Distance::SquaredEuclidean,
        Method::Single | Method::Complete | Method::Average => Distance::Euclidean,
    };
    real_line(positions, distance)
}

/// Returns the dendrogram that `solve` builds, which the checker must accept with the
/// reported cost.
fn dendrogram<C: Height>(instance: &Instance<'_, C>) -> Dendrogram<C> {
    let report = linkage::solve(instance);
    let solution = report.outcome.solution().unwrap();
    assert_eq!(instance.check(solution), Ok(()));
    solution.assignment().clone()
}

fn merge<C>(first: usize, second: usize, height: C, size: usize) -> Merge<C> {
    Merge {
        first,
        second,
        height,
        size,
    }
}

/// Points 0, 1, 10 and 10.5: the chain finds the merge of 0 and 1 before that of 10 and
/// 10.5, which is lower.
const OUT_OF_ORDER: [f64; 4] = [0.0, 1.0, 10.0, 10.5];

#[test]
fn method_names_parse_and_display() {
    for method in [Method::Single, Method::Complete, Method::Average, Method::Ward] {
        assert_eq!(method.to_string().parse(), Ok(method));
    }
    let error = "median".parse::<Method>().unwrap_err();
    assert_eq!(error.name, "median");
}

#[test]
fn an_instance_refuses_ward_without_squared_euclidean_distances_and_costs_out_of_range() {
    let euclidean = real_line(&[0.0, 2.0], Distance::Euclidean);
    assert_eq!(
        Instance::new(&euclidean, Method::Ward),
        Err(InstanceError::NotSquaredEuclidean)
    );
    let caller = Dissimilarity::from_square(&[0.0, 4.0, 4.0, 0.0], 2).unwrap();
    assert_eq!(
        Instance::new(&caller, Method::Ward),
        Err(InstanceError::NotSquaredEuclidean)
    );
    assert!(Instance::new(&caller.declare_squared_euclidean(), Method::Ward).is_ok());

    // Two heights of more than half of i64::MAX overflow their sum.
    let half = i64::MAX / 2 + 1;
    let large = Dissimilarity::from_square(&[0, half, half, half, 0, half, half, half, 0], 3).unwrap();
    assert_eq!(Instance::single(&large), Err(InstanceError::CostOutOfRange));
    assert_eq!(Instance::complete(&large), Err(InstanceError::CostOutOfRange));
    let fits = Dissimilarity::from_square(&[0, half, half, 0], 2).unwrap();
    assert!(Instance::single(&fits).is_ok());
    // Average sums n² entries in the checker.
    let huge = Dissimilarity::from_square(&[0.0, 1e308, 1e308, 0.0], 2).unwrap();
    assert!(Instance::new(&huge, Method::Single).is_ok());
    assert_eq!(
        Instance::new(&huge, Method::Average),
        Err(InstanceError::CostOutOfRange)
    );
}

#[test]
fn a_single_object_has_no_merges() {
    let matrix = line(&[5]);
    let instance = Instance::single(&matrix).unwrap();
    assert_eq!(dendrogram(&instance).merges, []);
    assert_eq!(dendrogram(&instance).cut(1), Ok(vec![0]));
}

#[test]
fn ward_on_two_points_has_their_distance_as_height() {
    let squared = real_line(&[0.0, 2.0], Distance::SquaredEuclidean);
    let declared = Dissimilarity::from_square(&[0.0, 4.0, 4.0, 0.0], 2)
        .unwrap()
        .declare_squared_euclidean();
    for matrix in [&squared, &declared] {
        let instance = Instance::new(matrix, Method::Ward).unwrap();
        assert_eq!(dendrogram(&instance).merges, [merge(0, 1, 2.0, 2)]);
    }
}

#[test]
fn merges_found_out_of_order_are_sorted_and_renumbered() {
    let expected_last = [
        (Method::Single, 9.0),
        (Method::Complete, 10.5),
        // The mean of 10, 10.5, 9 and 9.5.
        (Method::Average, 9.75),
        // sqrt(2·ΔSSE) = sqrt(2 · (2·2/4) · (0.5 − 10.25)²).
        (Method::Ward, 190.125_f64.sqrt()),
    ];
    for (method, last) in expected_last {
        let matrix = line_for(method, &OUT_OF_ORDER);
        let instance = Instance::new(&matrix, method).unwrap();
        let merges = dendrogram(&instance).merges;

        assert_eq!(merges[..2], [merge(2, 3, 0.5, 2), merge(0, 1, 1.0, 2)], "{method}");
        assert_eq!(
            (merges[2].first, merges[2].second, merges[2].size),
            (4, 5, 4),
            "{method}"
        );
        assert!(
            (merges[2].height - last).abs() <= 1e-12 * last,
            "{method}: {}",
            merges[2].height
        );
    }
}

#[test]
fn single_linkage_is_optimal_and_the_others_are_feasible_without_a_bound() {
    for method in [Method::Single, Method::Complete, Method::Average, Method::Ward] {
        let matrix = line_for(method, &OUT_OF_ORDER);
        let report = linkage::solve(&Instance::new(&matrix, method).unwrap());
        assert_eq!(report.statistics.nodes, 3);
        match report.outcome {
            Outcome::Optimal { .. } => assert_eq!(method, Method::Single),
            Outcome::Feasible { bound, .. } => {
                assert_ne!(method, Method::Single);
                assert_eq!(bound, None);
            }
            _ => panic!("{method} reported neither a solution nor a bound"),
        }
    }
}

#[test]
fn the_checker_accepts_either_choice_among_tied_pairs() {
    // Complete linkage on 0, 2, 4 and 7: 0–2 and 2–4 tie at 2, and the choice changes
    // the later heights.
    let matrix = line(&[0, 2, 4, 7]);
    let instance = Instance::complete(&matrix).unwrap();
    let first_pair = Dendrogram {
        merges: vec![merge(0, 1, 2, 2), merge(2, 3, 3, 2), merge(4, 5, 7, 4)],
    };
    let second_pair = Dendrogram {
        merges: vec![merge(1, 2, 2, 2), merge(0, 4, 4, 3), merge(3, 5, 7, 4)],
    };
    assert_eq!(instance.recompute_cost(&first_pair), Ok(12));
    assert_eq!(instance.recompute_cost(&second_pair), Ok(13));
    // Either child order passes.
    let swapped = Dendrogram {
        merges: vec![merge(1, 0, 2, 2), merge(3, 2, 3, 2), merge(5, 4, 7, 4)],
    };
    assert_eq!(instance.recompute_cost(&swapped), Ok(12));
}

#[test]
fn the_checker_rejects_each_violation() {
    // Single linkage on 0, 1, 10 and 12.
    let matrix = line(&[0, 1, 10, 12]);
    let instance = Instance::single(&matrix).unwrap();
    let valid = [merge(0, 1, 1, 2), merge(2, 3, 2, 2), merge(4, 5, 9, 4)];
    let violation = |changed: &[(usize, Merge<i64>)]| {
        let mut merges = valid.to_vec();
        for &(step, replacement) in changed {
            merges[step] = replacement;
        }
        instance.recompute_cost(&Dendrogram { merges }).unwrap_err()
    };

    assert_eq!(instance.recompute_cost(&Dendrogram { merges: valid.to_vec() }), Ok(12));
    assert_eq!(
        instance.recompute_cost(&Dendrogram {
            merges: valid[..2].to_vec()
        }),
        Err(Violation::WrongMergeCount { expected: 3, actual: 2 })
    );
    assert_eq!(
        violation(&[(0, merge(2, 3, 2, 2)), (1, merge(0, 1, 1, 2))]),
        Violation::NotClosest {
            step: 0,
            first: 0,
            second: 1
        }
    );
    assert_eq!(
        violation(&[(0, merge(0, 1, 2, 2))]),
        Violation::WrongHeight {
            step: 0,
            claimed: 2,
            recomputed: 1
        }
    );
    assert_eq!(
        violation(&[(0, merge(0, 4, 1, 2))]),
        Violation::InvalidChild { step: 0, child: 4 }
    );
    assert_eq!(
        violation(&[(1, merge(0, 3, 2, 2))]),
        Violation::ReusedChild { step: 1, child: 0 }
    );
    assert_eq!(
        violation(&[(0, merge(1, 1, 0, 2))]),
        Violation::ReusedChild { step: 0, child: 1 }
    );
    assert_eq!(
        violation(&[(0, merge(0, 1, 1, 3))]),
        Violation::WrongSize {
            step: 0,
            expected: 2,
            actual: 3
        }
    );

    let wrong_cost = Solution::new(Dendrogram { merges: valid.to_vec() }, 11).unwrap();
    assert_eq!(
        instance.check(&wrong_cost),
        Err(CheckError::WrongCost {
            claimed: 11,
            recomputed: 12
        })
    );
}

#[test]
fn average_and_ward_heights_match_within_the_tolerance() {
    let squared = real_line(&[0.0, 2.0], Distance::SquaredEuclidean);
    let instance = Instance::new(&squared, Method::Ward).unwrap();
    let with_height = |height: f64| Dendrogram {
        merges: vec![merge(0, 1, height, 2)],
    };
    assert!(instance.recompute_cost(&with_height(2.0 * (1.0 + 1e-12))).is_ok());
    assert!(matches!(
        instance.recompute_cost(&with_height(2.0 * (1.0 + 1e-6))),
        Err(Violation::WrongHeight { .. })
    ));
    assert!(matches!(
        instance.recompute_cost(&with_height(-2.0)),
        Err(Violation::WrongHeight { .. })
    ));

    let euclidean = real_line(&[0.0, 2.0], Distance::Euclidean);
    let instance = Instance::new(&euclidean, Method::Average).unwrap();
    assert!(instance.recompute_cost(&with_height(2.0 * (1.0 - 1e-12))).is_ok());
    assert!(matches!(
        instance.recompute_cost(&with_height(f64::NAN)),
        Err(Violation::WrongHeight { .. })
    ));
}

#[test]
fn single_linkage_heights_are_the_weights_of_a_minimum_spanning_forest() {
    for seed in 0..20 {
        let objects = 2 + seed as usize % 15;
        let matrix = random_dissimilarity(objects, 30, seed).unwrap();
        let instance = Instance::single(&matrix).unwrap();
        let heights: Vec<i64> = dendrogram(&instance).merges.iter().map(|merge| merge.height).collect();

        let pairs: Vec<(u32, u32)> = (0..objects as u32)
            .flat_map(|first| (first + 1..objects as u32).map(move |second| (first, second)))
            .collect();
        let (sources, targets): (Vec<u32>, Vec<u32>) = pairs.iter().copied().unzip();
        let graph = Graph::from_edges(objects as u32, &sources, &targets).unwrap();
        let weights: Vec<i64> = pairs
            .iter()
            .map(|&(first, second)| matrix.dissimilarity(first as usize, second as usize))
            .collect();
        let forest = minimum_spanning_forest(&graph, &weights).unwrap();
        let mut forest_weights: Vec<i64> = forest.edges.iter().map(|edge| weights[edge.index()]).collect();
        forest_weights.sort_unstable();

        assert_eq!(heights, forest_weights, "seed {seed}");
    }
}

#[test]
fn a_cut_applies_the_first_merges_and_labels_their_components() {
    let matrix = line_for(Method::Complete, &OUT_OF_ORDER);
    let tree = dendrogram(&Instance::new(&matrix, Method::Complete).unwrap());

    assert_eq!(tree.cut(4), Ok(vec![0, 1, 2, 3]));
    // The first merge joins 10 and 10.5, the second 0 and 1.
    assert_eq!(tree.cut(3), Ok(vec![0, 1, 2, 2]));
    assert_eq!(tree.cut(2), Ok(vec![0, 0, 1, 1]));
    assert_eq!(tree.cut(1), Ok(vec![0, 0, 0, 0]));
    assert_eq!(tree.cut(0), Err(CutError::NoClusters));
    assert_eq!(
        tree.cut(5),
        Err(CutError::TooManyClusters {
            clusters: 5,
            objects: 4
        })
    );
}

/// The points of a mixture of three Gaussians in two dimensions.
fn mixture(points: usize, seed: u64) -> Points<f64> {
    let mixture = GaussianMixture {
        points,
        dimension: 2,
        clusters: 3,
        centre_range: 10.0,
        deviation: 2.0,
        seed,
    };
    gaussian_mixture(&mixture).unwrap()
}

proptest! {
    #![proptest_config(property_config())]

    #[test]
    fn the_checker_accepts_every_method_on_gaussian_mixtures(points in 1_usize..=30, seed: u64) {
        let points = mixture(points, seed);
        let euclidean = Dissimilarity::from_points(points.view(), Distance::Euclidean).unwrap();
        let squared = Dissimilarity::from_points(points.view(), Distance::SquaredEuclidean).unwrap();
        let instances = [
            Instance::new(&euclidean, Method::Single).unwrap(),
            Instance::new(&euclidean, Method::Complete).unwrap(),
            Instance::new(&euclidean, Method::Average).unwrap(),
            Instance::new(&squared, Method::Ward).unwrap(),
        ];
        for instance in &instances {
            let report = linkage::solve(instance);
            prop_assert_eq!(instance.check(report.outcome.solution().unwrap()), Ok(()));
        }
    }

    #[test]
    fn the_checker_accepts_single_complete_and_average_on_random_matrices_with_ties(
        objects in 1_usize..=20,
        seed: u64,
    ) {
        let matrix = random_dissimilarity(objects, 10, seed).unwrap();
        for instance in [Instance::single(&matrix).unwrap(), Instance::complete(&matrix).unwrap()] {
            let report = linkage::solve(&instance);
            prop_assert_eq!(instance.check(report.outcome.solution().unwrap()), Ok(()));
        }
        let entries: Vec<f64> = (0..objects * objects)
            .map(|index| matrix.dissimilarity(index / objects, index % objects) as f64)
            .collect();
        let real = Dissimilarity::from_square(&entries, objects).unwrap();
        let instance = Instance::new(&real, Method::Average).unwrap();
        let report = linkage::solve(&instance);
        prop_assert_eq!(instance.check(report.outcome.solution().unwrap()), Ok(()));
    }
}
