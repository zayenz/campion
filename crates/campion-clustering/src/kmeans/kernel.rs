//! The assignment step and cluster sums that the k-means algorithms share.
//!
//! Points are taken in chunks of [`CHUNK_POINTS`], a size that does not depend on the
//! number of threads. Each chunk sums its clusters' coordinates in `f64`, and the
//! chunks' sums are added in chunk order. A parallel build can then share the chunks
//! out between threads and still give the same bits as this serial one.

use std::iter::zip;

use super::NumericRangeError;
use crate::points::{Coordinate, PointsView};

/// The number of points in each chunk of a reduction.
pub(crate) const CHUNK_POINTS: usize = 1024;

/// What an assignment step found.
pub(crate) struct Pass<T> {
    /// Each point's squared distance to the centroid of its new label, which
    /// [`repair_empty`] reads. A step may leave it empty when every cluster has a member,
    /// since repair then reads none.
    pub(crate) distances: Vec<T>,
    /// The cluster sums of the new labels.
    pub(crate) sums: ClusterSums,
    /// Whether any point's label changed.
    pub(crate) labels_changed: bool,
}

/// Moves each point in `labels` to its nearest centroid among `centroids`, k × d
/// coordinates row-major, and sums the new clusters.
///
/// A point keeps its current label while that centroid is among the nearest, and
/// otherwise takes the nearest centroid of lowest index. Labels that all start at zero
/// therefore give each point the nearest centroid of lowest index. Returns
/// [`NumericRangeError`] if a point's nearest squared distance is not finite.
pub(crate) fn assign<T: Coordinate>(
    points: PointsView<'_, T>,
    centroids: &[T],
    labels: &mut [usize],
) -> Result<Pass<T>, NumericRangeError> {
    let dimension = points.dimension();
    let clusters = centroids.len() / dimension;
    let mut distances = Vec::with_capacity(labels.len());
    let mut labels_changed = false;
    let mut sums = ClusterSums::zero(clusters, dimension);
    let chunks = points.coordinates().chunks(CHUNK_POINTS * dimension);
    for (chunk, chunk_labels) in zip(chunks, labels.chunks_mut(CHUNK_POINTS)) {
        for (point, label) in zip(chunk.chunks_exact(dimension), chunk_labels.iter_mut()) {
            let nearest = nearest_centroid(point, centroids, *label);
            if !nearest.distance.is_finite() {
                return Err(NumericRangeError);
            }
            labels_changed |= nearest.label != *label;
            *label = nearest.label;
            distances.push(nearest.distance);
        }
        sums.add(&ClusterSums::of_chunk(chunk, chunk_labels, clusters, dimension));
    }
    Ok(Pass {
        distances,
        sums,
        labels_changed,
    })
}

/// Gives each empty cluster a point, and returns whether it moved any.
///
/// `sizes` are the clusters' sizes under `labels`, and `distances` each point's squared
/// distance to the centroid of its cluster. Empty clusters take their point in index
/// order. Each takes the point with the largest distance, the lowest index first on
/// ties, among the points whose cluster has more than one member. A point already moved
/// is alone in its new cluster, so it does not move again, and no cluster that had
/// members is left empty.
///
/// There must be no more clusters than points, so that some cluster always has a
/// member to spare.
pub(crate) fn repair_empty<T: Coordinate>(labels: &mut [usize], distances: &[T], sizes: &[usize]) -> bool {
    let mut sizes = sizes.to_vec();
    let mut moved = false;
    for empty in 0..sizes.len() {
        if sizes[empty] > 0 {
            continue;
        }
        let mut farthest: Option<usize> = None;
        for (point, &label) in labels.iter().enumerate() {
            let is_spare = sizes[label] > 1;
            if is_spare && farthest.is_none_or(|farthest| distances[point] > distances[farthest]) {
                farthest = Some(point);
            }
        }
        let point = farthest.expect("with no more clusters than points, an empty cluster leaves one with two");
        sizes[labels[point]] -= 1;
        sizes[empty] = 1;
        labels[point] = empty;
        moved = true;
    }
    moved
}

/// Each cluster's coordinate sums in `f64` and its number of members.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ClusterSums {
    /// k × d sums, row-major.
    sums: Vec<f64>,
    sizes: Vec<usize>,
}

impl ClusterSums {
    /// Sums the clusters of `labels`, one per point and each below `clusters`, chunk by
    /// chunk as [`assign`] does, so that the same labels give the same bits.
    pub(crate) fn of_labels<T: Coordinate>(points: PointsView<'_, T>, labels: &[usize], clusters: usize) -> Self {
        let dimension = points.dimension();
        let mut sums = Self::zero(clusters, dimension);
        let chunks = points.coordinates().chunks(CHUNK_POINTS * dimension);
        for (chunk, chunk_labels) in zip(chunks, labels.chunks(CHUNK_POINTS)) {
            sums.add(&Self::of_chunk(chunk, chunk_labels, clusters, dimension));
        }
        sums
    }

    fn zero(clusters: usize, dimension: usize) -> Self {
        Self {
            sums: vec![0.0; clusters * dimension],
            sizes: vec![0; clusters],
        }
    }

    /// Sums one chunk's points in point order.
    fn of_chunk<T: Coordinate>(chunk: &[T], labels: &[usize], clusters: usize, dimension: usize) -> Self {
        let mut sums = Self::zero(clusters, dimension);
        for (point, &label) in zip(chunk.chunks_exact(dimension), labels) {
            sums.sizes[label] += 1;
            for (sum, coordinate) in zip(&mut sums.sums[label * dimension..], point) {
                *sum += coordinate.to_f64();
            }
        }
        sums
    }

    fn add(&mut self, other: &Self) {
        zip(&mut self.sums, &other.sums).for_each(|(sum, other)| *sum += other);
        zip(&mut self.sizes, &other.sizes).for_each(|(size, other)| *size += other);
    }

    /// Returns each cluster's number of members.
    pub(crate) fn sizes(&self) -> &[usize] {
        &self.sizes
    }

    /// Returns the clusters' means, k × d coordinates row-major, each divided in `f64`
    /// and rounded to `T`. Every cluster must have a member. Returns
    /// [`NumericRangeError`] if a mean is not finite in `T`.
    pub(crate) fn means<T: Coordinate>(&self) -> Result<Vec<T>, NumericRangeError> {
        debug_assert!(self.sizes.iter().all(|&size| size > 0), "an empty cluster has no mean");
        let dimension = self.sums.len() / self.sizes.len();
        let mut means = Vec::with_capacity(self.sums.len());
        for (sums, &size) in zip(self.sums.chunks_exact(dimension), &self.sizes) {
            for &sum in sums {
                let mean = T::from_f64(sum / size as f64);
                if !mean.is_finite() {
                    return Err(NumericRangeError);
                }
                means.push(mean);
            }
        }
        Ok(means)
    }
}

/// Returns the squared Euclidean distance between two points in their coordinate type,
/// which is infinite if it overflows.
pub(crate) fn squared_distance<T: Coordinate>(first: &[T], second: &[T]) -> T {
    zip(first, second).fold(T::ZERO, |sum, (&first, &second)| {
        let difference = first - second;
        sum + difference * difference
    })
}

/// Each point's squared distance to the centroid of its label, as [`Pass::distances`]
/// holds them.
pub(crate) fn label_distances<T: Coordinate>(points: PointsView<'_, T>, centroids: &[T], labels: &[usize]) -> Vec<T> {
    let dimension = points.dimension();
    zip(points.coordinates().chunks_exact(dimension), labels)
        .map(|(point, &label)| squared_distance(point, &centroids[label * dimension..(label + 1) * dimension]))
        .collect()
}

/// The nearest centroid to a point, and how near the others come.
pub(crate) struct Nearest<T> {
    /// The label of the nearest centroid.
    pub(crate) label: usize,
    /// The squared distance to that centroid.
    pub(crate) distance: T,
    /// The least squared distance to any other centroid, or `None` if there is no other.
    pub(crate) runner_up: Option<T>,
}

/// Returns the nearest centroid to `point`, with the tie rule of [`assign`], after
/// computing exactly one squared distance per centroid.
pub(crate) fn nearest_centroid<T: Coordinate>(point: &[T], centroids: &[T], current: usize) -> Nearest<T> {
    let dimension = point.len();
    let mut nearest = Nearest {
        label: current,
        distance: squared_distance(point, &centroids[current * dimension..(current + 1) * dimension]),
        runner_up: None,
    };
    for (label, centroid) in centroids.chunks_exact(dimension).enumerate() {
        if label == current {
            continue;
        }
        let distance = squared_distance(point, centroid);
        let displaced = if distance < nearest.distance {
            let displaced = nearest.distance;
            nearest.label = label;
            nearest.distance = distance;
            displaced
        } else {
            distance
        };
        if nearest.runner_up.is_none_or(|runner_up| displaced < runner_up) {
            nearest.runner_up = Some(displaced);
        }
    }
    nearest
}

#[cfg(test)]
mod tests {
    use super::*;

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
}
