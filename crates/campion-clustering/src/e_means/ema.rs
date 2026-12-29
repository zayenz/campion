//! The state that e-means trains: each cluster's centroid and usage count, the
//! exponential moving average update of both, and the revival of unused clusters.

use std::iter::zip;

use campion_random::SplitMix64;

use crate::kmeans::NumericRangeError;
use crate::kmeans::kernel::ClusterSums;
use crate::points::Coordinate;
use crate::random::open_unit_f64;

/// The usage count that every cluster starts with, 2^−16, as in the reference code.
const INITIAL_COUNT: f64 = 1.0 / 65_536.0;

/// The share τ of the mean usage count below which a cluster is unused.
const UNUSED_SHARE: f64 = 0.1;

/// The relative offset δ by which a split moves the donor and the target apart.
const SPLIT_OFFSET: f64 = 1e-4;

/// Each cluster's centroid and usage count N_j.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Ema<T> {
    /// k × d coordinates row-major.
    centroids: Vec<T>,
    /// The usage count of each cluster, which may underflow to zero.
    counts: Vec<f64>,
    dimension: usize,
}

impl<T: Coordinate> Ema<T> {
    /// Starts from `centroids`, k × d coordinates row-major for points in `dimension`
    /// dimensions, each with a usage count of 2^−16.
    pub(super) fn new(centroids: Vec<T>, dimension: usize) -> Self {
        let clusters = centroids.len() / dimension;
        Self {
            centroids,
            counts: vec![INITIAL_COUNT; clusters],
            dimension,
        }
    }

    /// Returns the centroids, k × d coordinates row-major.
    pub(super) fn centroids(&self) -> &[T] {
        &self.centroids
    }

    /// Returns the centroids and drops the counts.
    pub(super) fn into_centroids(self) -> Vec<T> {
        self.centroids
    }

    /// Moves the averages by a batch whose clusters sum to `batch`, with step α.
    ///
    /// Every count decays by 1 − α, unless α = 1. A cluster that took n_j > 0 points
    /// with sum s_j then gets the count N_j + α · n_j, or n_j when α = 1, and its
    /// centroid moves by w · (s_j/n_j − c_j) with w = α · n_j / N_j for the new count;
    /// when w = 1 the centroid becomes s_j/n_j exactly. The arithmetic is in `f64`,
    /// rounded to the coordinate type, and returns [`NumericRangeError`] if a centroid
    /// leaves its finite range.
    pub(super) fn update(&mut self, batch: &ClusterSums, step: f64) -> Result<(), NumericRangeError> {
        let is_full_step = step == 1.0;
        if !is_full_step {
            self.counts.iter_mut().for_each(|count| *count *= 1.0 - step);
        }
        let dimension = self.dimension;
        for (label, &size) in batch.sizes().iter().enumerate() {
            if size == 0 {
                continue;
            }
            let size = size as f64;
            let count = &mut self.counts[label];
            *count = if is_full_step { size } else { *count + step * size };
            let weight = step * size / *count;
            let centroid = &mut self.centroids[label * dimension..(label + 1) * dimension];
            for (coordinate, &sum) in zip(centroid, batch.sum(label)) {
                let mean = sum / size;
                let current = coordinate.to_f64();
                let moved = if weight == 1.0 {
                    mean
                } else {
                    current + weight * (mean - current)
                };
                *coordinate = finite(T::from_f64(moved))?;
            }
        }
        Ok(())
    }

    /// Splits used clusters into unused ones.
    ///
    /// A cluster is unused when its count is below τ = 0.1 times the mean count. The
    /// donors are the other clusters with a positive count, drawn from `random` without
    /// replacement with chances proportional to their counts, by Gumbel keys. The i-th
    /// donor drawn splits into the i-th lowest-indexed unused cluster, for as many splits
    /// as there are unused clusters or donors, whichever is fewer. Returns
    /// [`NumericRangeError`] if a split centroid leaves its finite range.
    pub(super) fn revive(&mut self, random: &mut SplitMix64) -> Result<(), NumericRangeError> {
        let clusters = self.counts.len();
        let threshold = UNUSED_SHARE * self.counts.iter().sum::<f64>() / clusters as f64;
        let (unused, used): (Vec<usize>, Vec<usize>) = (0..clusters).partition(|&label| self.counts[label] < threshold);
        if unused.is_empty() {
            return Ok(());
        }
        let donors = self.drawn_donors(&used, random);
        for (&donor, &target) in zip(&donors, &unused) {
            self.split(donor, target)?;
        }
        Ok(())
    }

    /// Returns the clusters of `candidates` with a positive count, in the order of a
    /// draw without replacement with chances proportional to their counts.
    ///
    /// Each gets the Gumbel key ln N_j − ln(−ln u) for a uniform u in (0, 1), drawn in
    /// the order of `candidates`, and the largest key comes first, the lower index on
    /// ties.
    fn drawn_donors(&self, candidates: &[usize], random: &mut SplitMix64) -> Vec<usize> {
        let mut keyed: Vec<(f64, usize)> = candidates
            .iter()
            .filter(|&&label| self.counts[label] > 0.0)
            .map(|&label| {
                let gumbel = -(-open_unit_f64(random).ln()).ln();
                (self.counts[label].ln() + gumbel, label)
            })
            .collect();
        keyed.sort_by(|(first_key, first), (second_key, second)| {
            second_key.total_cmp(first_key).then(first.cmp(second))
        });
        keyed.into_iter().map(|(_, label)| label).collect()
    }

    /// Splits the cluster `donor` into `target`, whose centroid and count it replaces.
    ///
    /// With s = +1 on even and −1 on odd axes, counted from zero, the donor's centroid c
    /// becomes c · (1 − δ · s) and the target's c · (1 + δ · s), for δ = 10^−4. If the two
    /// still coincide, as for a zero centroid, the target's first coordinate moves up by
    /// one unit in the last place. Each gets half the donor's count.
    fn split(&mut self, donor: usize, target: usize) -> Result<(), NumericRangeError> {
        let dimension = self.dimension;
        let source = &self.centroids[donor * dimension..(donor + 1) * dimension];
        let shifted = |direction: f64| -> Result<Vec<T>, NumericRangeError> {
            let shift = |(axis, coordinate): (usize, &T)| {
                let sign = if axis % 2 == 0 { 1.0 } else { -1.0 };
                finite(T::from_f64(
                    coordinate.to_f64() * (1.0 + direction * SPLIT_OFFSET * sign),
                ))
            };
            source.iter().enumerate().map(shift).collect()
        };
        let donor_centroid = shifted(-1.0)?;
        let mut target_centroid = shifted(1.0)?;
        if donor_centroid == target_centroid {
            target_centroid[0] = target_centroid[0].next_up();
        }
        self.centroids[donor * dimension..(donor + 1) * dimension].copy_from_slice(&donor_centroid);
        self.centroids[target * dimension..(target + 1) * dimension].copy_from_slice(&target_centroid);
        let half = self.counts[donor] / 2.0;
        self.counts[donor] = half;
        self.counts[target] = half;
        Ok(())
    }
}

/// Returns `coordinate` if it is finite.
fn finite<T: Coordinate>(coordinate: T) -> Result<T, NumericRangeError> {
    if coordinate.is_finite() {
        Ok(coordinate)
    } else {
        Err(NumericRangeError)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Points;

    fn assert_close(actual: &[f64], expected: &[f64]) {
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in zip(actual, expected) {
            assert!((actual - expected).abs() <= 1e-12, "{actual} is not {expected}");
        }
    }

    #[test]
    fn an_update_decays_every_count_and_moves_the_touched_centroids() {
        // One-dimensional centroids 0, 10 and 20, with counts 2, 4 and 1.
        let mut ema = Ema {
            centroids: vec![0.0, 10.0, 20.0],
            counts: vec![2.0, 4.0, 1.0],
            dimension: 1,
        };
        // Points 2 and 4 go to cluster 0 and point 12 to cluster 1.
        let points = Points::new(vec![2.0, 4.0, 12.0], 3, 1).unwrap();
        let batch = ClusterSums::of_rows(points.view(), &[0, 1, 2], &[0, 0, 1], 3);

        ema.update(&batch, 0.5).unwrap();

        // Every count halves: 1, 2 and 0.5. Cluster 0 adds 0.5 · 2 to get 2, so
        // w = 1/2 and its centroid moves halfway from 0 to the mean 3. Cluster 1 adds
        // 0.5 · 1 to get 2.5, so w = 1/5 and its centroid moves from 10 a fifth of the
        // way to 12. Cluster 2 took no point and keeps its centroid.
        assert_close(&ema.counts, &[2.0, 2.5, 0.5]);
        assert_close(&ema.centroids, &[1.5, 10.4, 20.0]);
    }

    #[test]
    fn a_full_step_replaces_the_touched_counts_and_centroids() {
        let mut ema = Ema {
            centroids: vec![0.0, 10.0],
            counts: vec![2.0, 4.0],
            dimension: 1,
        };
        let points = Points::new(vec![2.0, 4.0], 2, 1).unwrap();
        let batch = ClusterSums::of_rows(points.view(), &[0, 1], &[0, 0], 2);

        ema.update(&batch, 1.0).unwrap();

        // No decay: cluster 0's count becomes 2 and its centroid the mean 3 exactly, and
        // cluster 1 keeps both.
        assert_eq!(ema.counts, [2.0, 4.0]);
        assert_eq!(ema.centroids, [3.0, 10.0]);
    }

    #[test]
    fn revival_splits_the_donor_into_the_lowest_indexed_unused_cluster() {
        let mut ema = Ema {
            centroids: vec![
                7.0, 7.0, 7.0, //
                2.0, 4.0, -8.0, //
                5.0, 5.0, 5.0, //
                6.0, 6.0, 6.0,
            ],
            counts: vec![1e-4, 10.0, 0.0, 1e-4],
            dimension: 3,
        };

        ema.revive(&mut SplitMix64::new(0)).unwrap();

        // The mean count is about 2.5, so clusters 0, 2 and 3, below 0.25, are unused.
        // Cluster 1 is the only donor, since cluster 2's count is zero, so it splits once,
        // into cluster 0. With s = (+1, −1, +1) and δ = 10^−4, the donor becomes
        // (2 · 0.9999, 4 · 1.0001, −8 · 0.9999) and the target
        // (2 · 1.0001, 4 · 0.9999, −8 · 1.0001), and each takes half the count 10.
        assert_close(
            &ema.centroids,
            &[
                2.0002, 3.9996, -8.0008, //
                1.9998, 4.0004, -7.9992, //
                5.0, 5.0, 5.0, //
                6.0, 6.0, 6.0,
            ],
        );
        assert_eq!(ema.counts, [5.0, 5.0, 0.0, 1e-4]);
    }

    #[test]
    fn a_split_of_a_zero_centroid_moves_the_target_one_unit_in_the_last_place() {
        let mut ema = Ema {
            centroids: vec![0.0_f32, 0.0, 0.0, 1.0, 1.0, 1.0],
            counts: vec![8.0, 0.0],
            dimension: 3,
        };

        ema.revive(&mut SplitMix64::new(0)).unwrap();

        // Both halves of a zero centroid are zero, so the target's first coordinate
        // becomes the least positive f32.
        assert_eq!(ema.centroids, [0.0, 0.0, 0.0, f32::from_bits(1), 0.0, 0.0]);
        assert_eq!(ema.counts, [4.0, 4.0]);
    }

    #[test]
    fn revival_leaves_clusters_alone_when_none_is_unused() {
        let mut ema = Ema {
            centroids: vec![0.0, 1.0],
            counts: vec![1.0, 3.0],
            dimension: 1,
        };
        let before = ema.clone();

        ema.revive(&mut SplitMix64::new(0)).unwrap();

        assert_eq!(ema, before);
    }
}
