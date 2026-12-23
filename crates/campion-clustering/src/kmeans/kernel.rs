//! The assignment step and cluster sums that the k-means algorithms share.
//!
//! Points are taken in chunks of [`CHUNK_POINTS`], a size that does not depend on the
//! number of threads. Each chunk sums its clusters' coordinates in `f64`, and the
//! chunks' sums are added in chunk order. With the `parallel` feature, [`map_chunks`]
//! shares the chunks out between rayon's threads, and the sums are still added in chunk
//! order, so a parallel run gives the same bits as a serial one. The building of
//! [`Dissimilarity`](crate::Dissimilarity) matrices from points uses [`map_chunks`] too,
//! with a row of the matrix as a chunk.
//!
//! [`assign`] and [`nearest_labels`] compare a chunk's points with the centroids tile
//! by tile, where a tile is as many centroids as fit in [`TILE_BYTES`], so that a tile
//! stays in the level-one cache while every point of the chunk meets it. Within a
//! tile, a point meets [`BLOCK_CENTROIDS`] centroids at once, one per vector lane, from
//! a copy of the centroids stored block by block and dimension by dimension. Each lane
//! adds the squares of the coordinate differences from zero in ascending dimension
//! order, as [`squared_distance`] does. The centroids after the last full block, fewer
//! than a block, are then compared one at a time by [`squared_distance`]. The labels
//! are compared in ascending order, so the tiling changes neither a distance's bits nor
//! the tie rule.

use std::array;
use std::convert::Infallible;
use std::iter::zip;
use std::ops::Range;

use super::NumericRangeError;
use crate::points::{Coordinate, PointsView};

/// The number of points in each chunk of a reduction.
pub(crate) const CHUNK_POINTS: usize = 1024;

/// Applies `map` to each of `chunks` and passes the results to `take` in chunk order,
/// stopping at the first error that `take` returns.
///
/// With the `parallel` feature, and more than one thread in rayon's current pool, the
/// chunks are mapped on that pool in groups of one chunk per thread, so that at most a
/// group's results are held at a time. Otherwise they are mapped in order on this
/// thread, which is how a pool of one thread runs the serial kernel exactly.
pub(crate) fn map_chunks<C: Send, R: Send, E>(
    chunks: impl IntoIterator<Item = C>,
    map: impl Fn(C) -> R + Sync,
    mut take: impl FnMut(R) -> Result<(), E>,
) -> Result<(), E> {
    #[cfg(feature = "parallel")]
    if rayon::current_num_threads() > 1 {
        return map_chunk_groups(chunks, map, take);
    }
    chunks.into_iter().try_for_each(|chunk| take(map(chunk)))
}

/// Runs [`map_chunks`] on rayon's current pool.
#[cfg(feature = "parallel")]
fn map_chunk_groups<C: Send, R: Send, E>(
    chunks: impl IntoIterator<Item = C>,
    map: impl Fn(C) -> R + Sync,
    mut take: impl FnMut(R) -> Result<(), E>,
) -> Result<(), E> {
    use rayon::iter::{IntoParallelIterator, ParallelIterator};

    let threads = rayon::current_num_threads();
    let mut chunks = chunks.into_iter();
    loop {
        let group: Vec<C> = chunks.by_ref().take(threads).collect();
        if group.is_empty() {
            return Ok(());
        }
        let results: Vec<R> = group.into_par_iter().map(&map).collect();
        results.into_iter().try_for_each(&mut take)?;
    }
}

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
    let mut distances = vec![T::ZERO; labels.len()];
    let mut labels_changed = false;
    let mut sums = ClusterSums::zero(clusters, dimension);
    let blocks = CentroidBlocks::new(centroids, dimension);
    let points_and_labels = zip(
        points.coordinates().chunks(CHUNK_POINTS * dimension),
        labels.chunks_mut(CHUNK_POINTS),
    );
    map_chunks(
        zip(points_and_labels, distances.chunks_mut(CHUNK_POINTS)),
        |((chunk, labels), distances)| assign_chunk(chunk, &blocks, labels, distances),
        |chunk_pass| {
            let chunk_pass = chunk_pass?;
            labels_changed |= chunk_pass.labels_changed;
            sums.add(&chunk_pass.sums);
            Ok(())
        },
    )?;
    Ok(Pass {
        distances,
        sums,
        labels_changed,
    })
}

/// What an assignment step found in one chunk.
struct ChunkPass {
    sums: ClusterSums,
    labels_changed: bool,
}

/// Runs [`assign`] on one chunk of points, writing each point's squared distance to its
/// new centroid in `distances`, and sums the chunk's clusters.
fn assign_chunk<T: Coordinate>(
    chunk: &[T],
    centroids: &CentroidBlocks<'_, T>,
    labels: &mut [usize],
    distances: &mut [T],
) -> Result<ChunkPass, NumericRangeError> {
    let labels_changed = move_to_nearest(chunk, centroids, labels, distances)?;
    Ok(ChunkPass {
        sums: ClusterSums::of_chunk(chunk, labels, centroids.clusters, centroids.dimension),
        labels_changed,
    })
}

/// Returns the label of the nearest centroid among `centroids`, k × d coordinates
/// row-major, to each point of `rows`, the lowest index first on ties. Returns
/// [`NumericRangeError`] if a point's nearest squared distance is not finite.
pub(crate) fn nearest_labels<T: Coordinate>(
    points: PointsView<'_, T>,
    rows: &[usize],
    centroids: &[T],
) -> Result<Vec<usize>, NumericRangeError> {
    let blocks = CentroidBlocks::new(centroids, points.dimension());
    let mut labels = vec![0; rows.len()];
    map_chunks(
        zip(rows.chunks(CHUNK_POINTS), labels.chunks_mut(CHUNK_POINTS)),
        |(rows, labels)| {
            let chunk: Vec<T> = rows.iter().flat_map(|&row| points.point(row)).copied().collect();
            let mut distances = vec![T::ZERO; rows.len()];
            move_to_nearest(&chunk, &blocks, labels, &mut distances).map(|_| ())
        },
        |chunk| chunk,
    )?;
    Ok(labels)
}

/// The number of centroids whose distances to a point [`block_distances`] computes at
/// once, one per vector lane: two 128-bit vector registers in `f32` and four in `f64`.
const BLOCK_CENTROIDS: usize = 8;

/// The bytes of centroid coordinates in a tile, which [`move_to_nearest`] compares with
/// every point of a chunk before it takes the next tile. The level-one data cache holds
/// 32 to 48 KiB on current x86 cores and 64 to 128 KiB on Apple's M1.
const TILE_BYTES: usize = 32 * 1024;

/// The centroids of an assignment: a copy of each full block of [`BLOCK_CENTROIDS`]
/// centroids, stored dimension by dimension, and the remaining centroids, fewer than a
/// block, as they were.
///
/// Element i of a block holds coordinate i of each of the block's centroids. The
/// remainder stays out of the blocks so that no lane computes a padding distance; at
/// k = 2, six of eight lanes would.
struct CentroidBlocks<'a, T> {
    /// The blocks' elements, `dimension` per block, block by block.
    coordinates: Vec<[T; BLOCK_CENTROIDS]>,
    /// The centroids after the last full block, row-major.
    remainder_rows: &'a [T],
    clusters: usize,
    dimension: usize,
}

/// A block of [`CentroidBlocks`].
struct Block<'a, T> {
    /// The labels of the block's centroids.
    labels: Range<usize>,
    /// The block's elements, dimension by dimension.
    coordinates: &'a [[T; BLOCK_CENTROIDS]],
}

impl<'a, T: Coordinate> CentroidBlocks<'a, T> {
    /// Copies the full blocks of `centroids`, k × `dimension` coordinates row-major.
    fn new(centroids: &'a [T], dimension: usize) -> Self {
        let clusters = centroids.len() / dimension;
        let blocked_len = clusters / BLOCK_CENTROIDS * BLOCK_CENTROIDS * dimension;
        let (blocked, remainder_rows) = centroids.split_at(blocked_len);
        let mut coordinates = Vec::with_capacity(blocked.len() / BLOCK_CENTROIDS);
        for block in blocked.chunks_exact(BLOCK_CENTROIDS * dimension) {
            coordinates.extend((0..dimension).map(|i| array::from_fn(|lane| block[lane * dimension + i])));
        }
        Self {
            coordinates,
            remainder_rows,
            clusters,
            dimension,
        }
    }

    /// Returns the blocks in label order, grouped in tiles of as many blocks as fit in
    /// [`TILE_BYTES`], or of one block when none fits.
    fn tiles(&self) -> impl Iterator<Item = impl Iterator<Item = Block<'_, T>> + Clone> {
        let dimension = self.dimension;
        let tile_blocks = (TILE_BYTES / (dimension * size_of::<[T; BLOCK_CENTROIDS]>())).max(1);
        let tiles = self.coordinates.chunks(tile_blocks * dimension).enumerate();
        tiles.map(move |(tile, coordinates)| {
            let blocks = coordinates.chunks_exact(dimension).enumerate();
            blocks.map(move |(block, coordinates)| {
                let first = (tile * tile_blocks + block) * BLOCK_CENTROIDS;
                Block {
                    labels: first..first + BLOCK_CENTROIDS,
                    coordinates,
                }
            })
        })
    }

    /// Returns the labels and coordinates of the centroids after the last full block.
    fn remainder(&self) -> impl Iterator<Item = (usize, &'a [T])> {
        let first = self.clusters - self.remainder_rows.len() / self.dimension;
        (first..).zip(self.remainder_rows.chunks_exact(self.dimension))
    }
}

/// A centroid and its squared distance to a point.
#[derive(Clone, Copy)]
struct Candidate<T> {
    label: usize,
    distance: T,
}

/// A point's scan of the centroids in ascending label order: the distance to its
/// current centroid, and the first other centroid of least distance, which is the
/// current one at an infinite distance until the scan meets another.
#[derive(Clone, Copy)]
struct Scan<T> {
    current: Candidate<T>,
    nearest_other: Candidate<T>,
}

impl<T: Coordinate> Scan<T> {
    fn new(current: usize) -> Self {
        let infinity = T::from_f64(f64::INFINITY);
        Self {
            current: Candidate {
                label: current,
                distance: infinity,
            },
            nearest_other: Candidate {
                label: current,
                distance: infinity,
            },
        }
    }

    /// Takes in the squared distance to the centroid `label`, the next in label order.
    fn meet(&mut self, label: usize, distance: T) {
        if label == self.current.label {
            self.current.distance = distance;
        } else if distance < self.nearest_other.distance {
            self.nearest_other = Candidate { label, distance };
        }
    }

    /// Returns the nearest centroid by the rule of [`assign`], once the scan has met
    /// every centroid.
    fn nearest(&self) -> Candidate<T> {
        if self.nearest_other.distance < self.current.distance {
            self.nearest_other
        } else {
            self.current
        }
    }
}

/// Moves each point of `chunk` to its nearest centroid among `centroids` by the rule of
/// [`assign`], and writes its squared distance to its new centroid in `distances`.
/// Returns whether any point moved, or [`NumericRangeError`] if a point's nearest
/// squared distance is not finite.
///
/// Each point meets the blocked centroids tile by tile and then the remainder, so it
/// meets the labels in ascending order. Its [`Scan`] keeps its distance to its current
/// label and the first other label of least distance, and the point moves only if that
/// distance is smaller. This is the rule of [`nearest_centroid`], which starts from the
/// current label and takes each other label on a strictly smaller distance: if the
/// least other distance is below the current one, that scan ends on the first label at
/// it, and otherwise nothing displaces the current label. A NaN distance never wins,
/// an infinite one never displaces the scan's infinite start, and no sum of squares
/// from +0 is −0.
fn move_to_nearest<T: Coordinate>(
    chunk: &[T],
    centroids: &CentroidBlocks<'_, T>,
    labels: &mut [usize],
    distances: &mut [T],
) -> Result<bool, NumericRangeError> {
    let points = chunk.chunks_exact(centroids.dimension);
    let mut scans: Vec<Scan<T>> = labels.iter().map(|&label| Scan::new(label)).collect();
    for tile in centroids.tiles() {
        for (point, scan) in zip(points.clone(), &mut scans) {
            for block in tile.clone() {
                for (label, distance) in zip(block.labels, block_distances(point, block.coordinates)) {
                    scan.meet(label, distance);
                }
            }
        }
    }
    for (point, scan) in zip(points, &mut scans) {
        for (label, centroid) in centroids.remainder() {
            scan.meet(label, squared_distance(point, centroid));
        }
    }
    let mut labels_changed = false;
    for ((label, distance), scan) in zip(zip(labels, distances), scans) {
        let nearest = scan.nearest();
        if !nearest.distance.is_finite() {
            return Err(NumericRangeError);
        }
        labels_changed |= nearest.label != *label;
        *label = nearest.label;
        *distance = nearest.distance;
    }
    Ok(labels_changed)
}

/// Returns the squared distances from `point` to the centroids of a block, given
/// dimension by dimension, each computed exactly as [`squared_distance`] computes it.
fn block_distances<T: Coordinate>(point: &[T], block: &[[T; BLOCK_CENTROIDS]]) -> [T; BLOCK_CENTROIDS] {
    let mut sums = [T::ZERO; BLOCK_CENTROIDS];
    for (&coordinate, centroids) in zip(point, block) {
        for (sum, &centroid) in zip(&mut sums, centroids) {
            let difference = coordinate - centroid;
            *sum = *sum + difference * difference;
        }
    }
    sums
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
        let Ok(()) = map_chunks(
            zip(chunks, labels.chunks(CHUNK_POINTS)),
            |(chunk, labels)| Self::of_chunk(chunk, labels, clusters, dimension),
            |chunk_sums| -> Result<(), Infallible> {
                sums.add(&chunk_sums);
                Ok(())
            },
        );
        sums
    }

    /// Sums the points `rows` of `points`, with `labels` their clusters, each below
    /// `clusters`, in chunks of [`CHUNK_POINTS`] rows, so that the same rows and labels
    /// give the same bits whatever the threads.
    #[cfg(feature = "experimental")]
    pub(crate) fn of_rows<T: Coordinate>(
        points: PointsView<'_, T>,
        rows: &[usize],
        labels: &[usize],
        clusters: usize,
    ) -> Self {
        let dimension = points.dimension();
        let mut sums = Self::zero(clusters, dimension);
        let Ok(()) = map_chunks(
            zip(rows.chunks(CHUNK_POINTS), labels.chunks(CHUNK_POINTS)),
            |(rows, labels)| {
                let mut chunk_sums = Self::zero(clusters, dimension);
                for (&row, &label) in zip(rows, labels) {
                    chunk_sums.add_point(points.point(row), label);
                }
                chunk_sums
            },
            |chunk_sums| -> Result<(), Infallible> {
                sums.add(&chunk_sums);
                Ok(())
            },
        );
        sums
    }

    /// Returns sums of `clusters` empty clusters of points in `dimension` dimensions.
    pub(crate) fn zero(clusters: usize, dimension: usize) -> Self {
        Self {
            sums: vec![0.0; clusters * dimension],
            sizes: vec![0; clusters],
        }
    }

    /// Sums one chunk's points in point order.
    fn of_chunk<T: Coordinate>(chunk: &[T], labels: &[usize], clusters: usize, dimension: usize) -> Self {
        let mut sums = Self::zero(clusters, dimension);
        for (point, &label) in zip(chunk.chunks_exact(dimension), labels) {
            sums.add_point(point, label);
        }
        sums
    }

    /// Adds `point` to the cluster `label`.
    fn add_point<T: Coordinate>(&mut self, point: &[T], label: usize) {
        self.sizes[label] += 1;
        for (sum, coordinate) in zip(&mut self.sums[label * point.len()..], point) {
            *sum += coordinate.to_f64();
        }
    }

    /// Adds the sums and sizes of `other`, cluster by cluster.
    pub(crate) fn add(&mut self, other: &Self) {
        zip(&mut self.sums, &other.sums).for_each(|(sum, other)| *sum += other);
        zip(&mut self.sizes, &other.sizes).for_each(|(size, other)| *size += other);
    }

    /// Returns each cluster's number of members.
    pub(crate) fn sizes(&self) -> &[usize] {
        &self.sizes
    }

    /// Returns the coordinate sums of the cluster `label`.
    #[cfg(feature = "experimental")]
    pub(crate) fn sum(&self, label: usize) -> &[f64] {
        let dimension = self.sums.len() / self.sizes.len();
        &self.sums[label * dimension..(label + 1) * dimension]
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

/// The nearest centroid to a point, and how near the others come, as
/// [`nearest_centroid`] finds them.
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
///
/// Hamerly's rescans of single points use it, since they need the runner-up;
/// [`assign`] compares whole chunks of points with the centroids instead.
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
mod tests;
