//! Hamerly's accelerated k-means (solver `clustering.hamerly`).
//!
//! It gives exactly the iterates of [Lloyd's algorithm](crate::lloyd), with the same
//! seeding, rules, options and limits, but skips most point-centroid distances. Each
//! point keeps an upper bound on its distance to its own centroid and a lower bound on
//! its distance to every other, and each centroid the distance to its nearest other
//! centroid. When the bounds show that a point keeps its cluster, its distances are not
//! computed:
//!
//! ```
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::{Points, hamerly, lloyd};
//! use campion_core::{Limits, SolutionChecker};
//!
//! let points = Points::new(vec![0.0_f32, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
//! let instance = Instance::new(points.view(), 2)?;
//! let report = hamerly::solve(&instance, hamerly::Options::default(), Limits::default())?;
//! let lloyd = lloyd::solve(&instance, lloyd::Options::default(), Limits::default())?;
//!
//! let clustering = report.outcome.solution().unwrap();
//! assert_eq!(clustering, lloyd.outcome.solution().unwrap());
//! assert_eq!(instance.check(clustering), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rounding
//!
//! Lloyd compares squared distances rounded to the coordinate type, so a bound on the
//! exact distances could keep a point whose rounded distances Lloyd would order the
//! other way. The bounds therefore allow for the rounding error of every distance and
//! every bound update, and a point is skipped only when its own centroid stays nearer
//! after the worst rounding. Otherwise its distances are computed as Lloyd computes
//! them. Near ties, and points so close together that their squared distances lose
//! precision, are always recomputed.
//!
//! Bounds are updated after each iteration by the distance each centroid moved. When
//! the empty-cluster repair moves points, every bound is reset and the next iteration
//! compares every point with every centroid, as the first does.

use std::iter::zip;
use std::marker::PhantomData;
use std::num::NonZeroU32;

use campion_core::{Limits, Report};

use crate::kmeans::kernel::{self, CHUNK_POINTS, ClusterSums, Pass, squared_distance};
use crate::kmeans::seeding::{Centres, initial_centres};
use crate::kmeans::{Clustering, Instance, NumericRangeError};
use crate::lloyd::{self, AssignmentStep, Budget};
use crate::points::{Coordinate, PointsView};

/// The configuration of [`solve`], which is Lloyd's.
pub use crate::lloyd::Options;

/// Runs Hamerly's algorithm on `instance` and reports the clustering that
/// [`lloyd::solve`] reports with the same options and limits, as feasible.
///
/// Statistics, limits and errors are as for [`lloyd::solve`]: the nodes are the
/// completed iterations, and the iterations are the same.
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: Options,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    let budget = Budget::starting_now(options.max_iterations, limits);
    let centres = initial_centres(instance, options.seeding, options.seed)?;
    lloyd::iterate(instance, &centres, budget, &mut BoundedScan::new(instance.points()))
}

/// Runs Hamerly's algorithm on `instance` from the caller's initial `centres` and reports
/// the clustering that [`lloyd::solve_from`] reports with the same arguments.
///
/// # Panics
///
/// If `centres` were chosen for an instance with another number of points or clusters.
pub fn solve_from<T: Coordinate>(
    instance: &Instance<'_, T>,
    centres: &Centres,
    max_iterations: Option<NonZeroU32>,
    limits: Limits,
) -> Result<Report<f64, Clustering<T>>, NumericRangeError> {
    assert!(centres.fits(instance), "the centres were chosen for another instance");
    let budget = Budget::starting_now(max_iterations, limits);
    let mut step = BoundedScan::new(instance.points());
    lloyd::iterate(instance, centres.indices(), budget, &mut step)
}

/// Hamerly's assignment step: Lloyd's, skipping the points that the bounds show keep
/// their cluster.
struct BoundedScan<T> {
    bounds: Vec<Bounds>,
    dimension: usize,
    slack: Slack<T>,
    distance_count: u64,
}

/// What a point's distances are known to be, in `f64`. Neither bound is NaN.
#[derive(Debug, Clone, Copy)]
struct Bounds {
    /// At least the exact distance to the centroid of the point's cluster.
    upper: f64,
    /// At most the exact distance to any other centroid.
    lower: f64,
}

impl Bounds {
    /// Bounds that show nothing, so the point is compared with every centroid.
    const UNKNOWN: Self = Self {
        upper: f64::INFINITY,
        lower: 0.0,
    };
}

impl<T: Coordinate> BoundedScan<T> {
    fn new(points: PointsView<'_, T>) -> Self {
        Self {
            bounds: vec![Bounds::UNKNOWN; points.point_count()],
            dimension: points.dimension(),
            slack: Slack::new(points.dimension()),
            distance_count: 0,
        }
    }

    /// Returns, for each centroid, at most the exact distance to its nearest other
    /// centroid, or infinity if there is no other.
    fn separations(&self, centroids: &[T]) -> Vec<f64> {
        let dimension = self.dimension;
        let clusters = centroids.len() / dimension;
        let mut separations = vec![f64::INFINITY; clusters];
        for (first, first_centroid) in centroids.chunks_exact(dimension).enumerate() {
            for (second, second_centroid) in centroids.chunks_exact(dimension).enumerate().skip(first + 1) {
                let distance = self
                    .slack
                    .lower_distance(squared_distance(first_centroid, second_centroid));
                separations[first] = separations[first].min(distance);
                separations[second] = separations[second].min(distance);
            }
        }
        separations
    }
}

impl<T: Coordinate> AssignmentStep<T> for BoundedScan<T> {
    fn assign(
        &mut self,
        points: PointsView<'_, T>,
        centroids: &[T],
        labels: &mut [usize],
    ) -> Result<Pass<T>, NumericRangeError> {
        let dimension = points.dimension();
        let clusters = centroids.len() / dimension;
        let separations = self.separations(centroids);
        let slack = self.slack;
        let mut labels_changed = false;
        let points_and_bounds = zip(
            points.coordinates().chunks(CHUNK_POINTS * dimension),
            self.bounds.chunks_mut(CHUNK_POINTS),
        );
        kernel::map_chunks(
            zip(points_and_bounds, labels.chunks_mut(CHUNK_POINTS)),
            |((chunk, bounds), labels)| scan_chunk(chunk, bounds, labels, centroids, &separations, slack),
            |chunk_scan| {
                let chunk_scan = chunk_scan?;
                labels_changed |= chunk_scan.labels_changed;
                self.distance_count += chunk_scan.distance_count;
                Ok(())
            },
        )?;
        let sums = ClusterSums::of_labels(points, labels, clusters);
        let distances = if sums.sizes().contains(&0) {
            self.distance_count += labels.len() as u64;
            kernel::label_distances(points, centroids, labels)
        } else {
            Vec::new()
        };
        Ok(Pass {
            distances,
            sums,
            labels_changed,
        })
    }

    fn centroids_moved(&mut self, labels: &[usize], previous: &[T], current: &[T], was_repaired: bool) {
        if was_repaired {
            self.bounds.fill(Bounds::UNKNOWN);
            return;
        }
        let dimension = self.dimension;
        let moves: Vec<f64> = zip(previous.chunks_exact(dimension), current.chunks_exact(dimension))
            .map(|(previous, current)| self.slack.upper_distance(squared_distance(previous, current)))
            .collect();
        let farthest = Farthest::of(&moves);
        for (bounds, &label) in zip(&mut self.bounds, labels) {
            bounds.upper = self.slack.above(bounds.upper + moves[label]);
            bounds.lower = self.slack.below(bounds.lower - farthest.other_than(label));
        }
    }

    fn distance_count(&self) -> u64 {
        self.distance_count
    }
}

/// What [`scan_chunk`] found in one chunk.
struct ChunkScan {
    labels_changed: bool,
    distance_count: u64,
}

/// Runs Hamerly's assignment step on one chunk of points, with their bounds and labels:
/// each point that the bounds do not show keeps its cluster moves to its nearest
/// centroid by Lloyd's rule, and its bounds are tightened. `separations` are each
/// centroid's distances to its nearest other, as [`BoundedScan::separations`] gives them.
fn scan_chunk<T: Coordinate>(
    chunk: &[T],
    bounds: &mut [Bounds],
    labels: &mut [usize],
    centroids: &[T],
    separations: &[f64],
    slack: Slack<T>,
) -> Result<ChunkScan, NumericRangeError> {
    let dimension = chunk.len() / labels.len();
    let clusters = centroids.len() / dimension;
    let mut scan = ChunkScan {
        labels_changed: false,
        distance_count: 0,
    };
    for ((point, bounds), label) in zip(zip(chunk.chunks_exact(dimension), bounds), labels) {
        let others_beyond = bounds.lower.max(slack.below(separations[*label] - bounds.upper));
        if slack.is_kept(bounds.upper, others_beyond) {
            continue;
        }
        if others_beyond > 0.0 {
            let centroid = &centroids[*label * dimension..(*label + 1) * dimension];
            bounds.upper = slack.upper_distance(squared_distance(point, centroid));
            scan.distance_count += 1;
            if slack.is_kept(bounds.upper, others_beyond) {
                continue;
            }
        }
        let nearest = kernel::nearest_centroid(point, centroids, *label);
        scan.distance_count += clusters as u64;
        if !nearest.distance.is_finite() {
            return Err(NumericRangeError);
        }
        scan.labels_changed |= nearest.label != *label;
        *label = nearest.label;
        *bounds = Bounds {
            upper: slack.upper_distance(nearest.distance),
            lower: nearest
                .runner_up
                .map_or(f64::INFINITY, |runner_up| slack.lower_distance(runner_up)),
        };
    }
    Ok(scan)
}

/// The two largest centroid moves.
struct Farthest {
    /// The centroid that moved farthest, the first on ties.
    label: usize,
    distance: f64,
    /// The farthest move of any other centroid, or zero if there is none.
    runner_up: f64,
}

impl Farthest {
    fn of(moves: &[f64]) -> Self {
        let mut farthest = Self {
            label: 0,
            distance: moves[0],
            runner_up: 0.0,
        };
        for (label, &distance) in moves.iter().enumerate().skip(1) {
            if distance > farthest.distance {
                farthest.runner_up = farthest.distance;
                farthest.label = label;
                farthest.distance = distance;
            } else {
                farthest.runner_up = farthest.runner_up.max(distance);
            }
        }
        farthest
    }

    /// Returns the farthest move of a centroid other than `label`.
    fn other_than(&self, label: usize) -> f64 {
        if label == self.label {
            self.runner_up
        } else {
            self.distance
        }
    }
}

/// The allowance for rounding error in the bounds, for coordinates of one type and
/// dimension.
///
/// A squared distance of d terms, rounded to the coordinate type with unit `ε`, lies
/// within a relative error of about (d + 2) ε of the exact value, plus an absolute error
/// of at most d times the smallest normal coordinate where terms underflow. The
/// relative allowance, (d + 8) ε, also covers each `f64` operation on a bound, since
/// `ε` is at least `f64::EPSILON`.
#[derive(Debug, Clone, Copy)]
struct Slack<T> {
    relative: f64,
    absolute: f64,
    coordinate: PhantomData<T>,
}

impl<T: Coordinate> Slack<T> {
    fn new(dimension: usize) -> Self {
        Self {
            relative: (dimension as f64 + 8.0) * T::EPSILON.to_f64(),
            absolute: dimension as f64 * T::MIN_POSITIVE.to_f64(),
            coordinate: PhantomData,
        }
    }

    /// Returns a value no less than `value` after the rounding of the operation that
    /// gave it.
    fn above(&self, value: f64) -> f64 {
        value * (1.0 + self.relative)
    }

    /// Returns a value no more than `value` after the rounding of the operation that
    /// gave it, and no less than zero, which a NaN also gives.
    fn below(&self, value: f64) -> f64 {
        (value * (1.0 - self.relative)).max(0.0)
    }

    /// Returns at least the exact distance whose rounded square is `squared`.
    fn upper_distance(&self, squared: T) -> f64 {
        self.above(self.above(squared.to_f64() + self.absolute).sqrt())
    }

    /// Returns at most the exact distance whose rounded square is `squared`, which is
    /// zero if the square overflowed.
    fn lower_distance(&self, squared: T) -> f64 {
        if !squared.is_finite() {
            return 0.0;
        }
        self.below(self.below(squared.to_f64() - self.absolute).sqrt())
    }

    /// Returns whether a point at most `upper` from its centroid and at least
    /// `others_beyond` from every other keeps its cluster under Lloyd's rule. Its rounded
    /// squared distance to its own centroid must then be finite and less than any other.
    fn is_kept(&self, upper: f64, others_beyond: f64) -> bool {
        let own_at_most = self.above(self.above(upper * upper) + self.absolute);
        let others_at_least = self.below(self.below(others_beyond * others_beyond) - self.absolute);
        // Twice the bound is finite in `T`, so the rounded square cannot overflow.
        own_at_most < others_at_least && T::from_f64(2.0 * own_at_most).is_finite()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::{GaussianMixture, gaussian_mixture};
    use crate::lloyd::FullScan;

    #[test]
    fn hamerly_computes_fewer_distances_than_lloyd() {
        let mixture = GaussianMixture {
            points: 4000,
            dimension: 4,
            clusters: 16,
            centre_range: 100.0,
            deviation: 10.0,
            seed: 3,
        };
        let points = gaussian_mixture::<f64>(&mixture).unwrap();
        let instance = Instance::new(points.view(), 16).unwrap();
        let options = Options::default();
        let centres = initial_centres(&instance, options.seeding, options.seed).unwrap();
        let budget = || Budget::starting_now(options.max_iterations, Limits::default());

        let mut full = FullScan::default();
        let lloyd = lloyd::iterate(&instance, &centres, budget(), &mut full).unwrap();
        let mut bounded = BoundedScan::new(points.view());
        let hamerly = lloyd::iterate(&instance, &centres, budget(), &mut bounded).unwrap();

        assert_eq!(hamerly.outcome, lloyd.outcome);
        assert!(lloyd.statistics.nodes > 2, "too few iterations to compare");
        let (hamerly, lloyd) = (
            AssignmentStep::<f64>::distance_count(&bounded),
            AssignmentStep::<f64>::distance_count(&full),
        );
        assert!(
            2 * hamerly < lloyd,
            "Hamerly computed {hamerly} distances and Lloyd {lloyd}"
        );
    }

    #[test]
    fn near_ties_are_not_kept() {
        let slack = Slack::<f32>::new(2);
        assert!(slack.is_kept(1.0, 1.01));
        assert!(!slack.is_kept(1.0, 1.0 + 1e-6));
        // Distances so small that their squares underflow are always recomputed.
        assert!(!slack.is_kept(1e-30, 2e-30));
        // A bound whose square overflows the coordinate type is not trusted.
        assert!(!slack.is_kept(1e20, 1e30));
        assert!(Slack::<f64>::new(2).is_kept(1e20, 1e30));
    }
}
