//! e-means, a mini-batch k-means method with exponential moving averages (solver
//! `clustering.e_means`, experimental).
//!
//! From initial centres chosen by a [`Seeding`], it trains on shuffled batches of points
//! for a budget of epochs, moving each centroid towards the mean of its batch points by
//! a step that falls along a cosine schedule. Clusters that fall out of use are revived
//! by splitting busy ones. At the end, each centroid becomes the mean of the points it
//! took in the closing pass, and one full assignment pass labels every point with its
//! nearest centroid:
//!
//! ```
//! use campion_clustering::experimental::e_means::{self, BatchSize, Epochs, PeakStep};
//! use campion_clustering::kmeans::Instance;
//! use campion_clustering::kmeans::seeding::Seeding;
//! use campion_clustering::Points;
//! use campion_core::{Limits, SolutionChecker};
//!
//! let points = Points::new(vec![0.0_f32, 1.0, 9.0, 10.0, 11.0], 5, 1)?;
//! let instance = Instance::new(points.view(), 2)?;
//! let options = e_means::Options {
//!     seeding: Seeding::Uniform,
//!     seed: 0,
//!     epochs: Epochs::new(2.5)?,
//!     batch_size: Some(BatchSize::new(2)?),
//!     peak_step: Some(PeakStep::new(0.5)?),
//! };
//! let run = e_means::solve(&instance, options, Limits::default())?;
//!
//! let clustering = run.report.outcome.solution().unwrap();
//! assert_eq!(instance.check(clustering), Ok(()));
//! // Passes of 5, 2 and 5 rows, in batches of 2: 3 + 1 + 3 batches.
//! assert_eq!(run.schedule.batches, 7);
//! assert_eq!(run.training.rows, 12);
//! assert_eq!(run.final_pass.rows, 5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Rules
//!
//! These follow Faiss's reference code, `contrib/e_means`, which refits the constants of
//! Bessa et al., "e-means: outperforming k-means (in one-tenth the epochs)", arXiv
//! 2611.09501, 2026. Where the paper and the code differ, this follows the code. The
//! seeding and the random draws are the crate's, so results do not match Faiss's bit
//! for bit.
//!
//! - **Passes.** A budget of T epochs, ⌊T⌋ whole and a fraction, gives a partial pass of
//!   (T − ⌊T⌋) · n rows, rounded to the nearest integer with halves to even. With no
//!   whole epoch, that pass is the only one. Otherwise ⌊T⌋ − 1 full passes come first,
//!   then the partial pass if it has rows, then a closing full pass. So T = 2.5 trains on
//!   n, n/2 and n rows, and a budget whose rows round to zero trains on none. Each pass
//!   takes the first rows of a fresh random order of all points, from a partial
//!   Fisher-Yates shuffle.
//! - **Batches.** A pass goes in batches of B rows, the last one partial. Every point of
//!   a batch is matched to its nearest centroid of lowest index, all against the
//!   centroids as the batch found them.
//! - **Update.** Each cluster has a usage count N_j, which starts at 2^−16. For a batch
//!   with step α, every count decays by 1 − α, unless α = 1. A cluster that took
//!   n_j > 0 points with sum s_j then gets the count N_j + α · n_j, or n_j when α = 1,
//!   and its centroid moves to c_j + w · (s_j/n_j − c_j) with w = α · n_j / N_j for the
//!   new count, or to s_j/n_j exactly when w = 1. The arithmetic is in `f64`, rounded to
//!   the coordinate type.
//! - **Schedule.** Batch t of M in all, counted from zero across passes, has the step
//!   α₀ · (0.1 + 0.9 · ½ · (1 + cos(π · min(t, M) / max(1, M)))), which falls from α₀ to
//!   about 0.1 · α₀.
//! - **Scaling laws.** Without an explicit batch size, B comes from the quality law,
//!   0.00439175 · k^0.134749 · n^0.876473 · T^0.813344, in up to 16 dimensions, and from
//!   the throughput law, eight times that, above. Each is rounded to the power of two
//!   nearest in ratio, values up to 1 to 1 and the geometric midpoint up, so 5.8 gives 8.
//!   The throughput law is capped at n/2 rounded the same way, the quality law at
//!   ⌊n/2⌋, and both are clamped to [1, n]. An explicit B is used as min(B, n). Without
//!   an explicit peak step, α₀ = 0.8244 · k^−0.4617 · B^0.9003 · n^−0.4498 · T^−0.1057,
//!   clamped to [10^−4, 1]. The laws were fitted on large 96-dimensional data, so small
//!   problems should set both.
//! - **Revival.** In more than two dimensions, after every fifth batch, clusters whose
//!   count is below 0.1 times the mean count are unused. The other clusters with a
//!   positive count are donors, drawn without replacement with chances proportional to
//!   their counts. The i-th donor drawn splits into the i-th lowest-indexed unused
//!   cluster, for as many splits as there are unused clusters or donors, whichever is
//!   fewer. With s = +1 on even and −1 on odd axes and δ = 10^−4, the donor's centroid c
//!   becomes c · (1 − δ · s) and the target's c · (1 + δ · s); if the two coincide, the
//!   target's first coordinate moves up one unit in the last place. Each gets half the
//!   donor's count.
//! - **Finalisation.** The closing pass, the last one, sums the points each cluster
//!   takes, before each update. After training, each cluster that took points becomes
//!   their mean, and one that took none keeps its moving-average centroid.
//! - **Labels.** A final full assignment pass gives each point the nearest finalised
//!   centroid of lowest index. A cluster may be empty.
//!
//! The shuffles and the revival draws come from the crate's generator, each seeded by
//! the seed with its bits flipped by its own fixed mask, so that they and the seeding
//! draw from different streams. Matching and sums run on the shared assignment kernel,
//! so the `parallel` feature gives the same bits as the serial build.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;
use std::num::NonZeroUsize;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_random::SplitMix64;

use crate::kmeans::kernel::{self, ClusterSums};
use crate::kmeans::seeding::{Seeding, initial_centres};
use crate::kmeans::{Clustering, FinalPass, Instance, NumericRangeError, partition_sse};
use crate::points::Coordinate;
use crate::random::index_below;

use ema::Ema;
use schedule::Plan;

mod ema;
mod schedule;

/// Flips the bits of the seed for the shuffles of the passes.
const SHUFFLE_STREAM: u64 = 0x656d_7368_7566_666c;

/// Flips the bits of the seed for the donor draws of revival.
const REVIVAL_STREAM: u64 = 0x656d_7265_7669_7665;

/// Revival runs after every this many batches.
const REVIVAL_INTERVAL: u64 = 5;

/// Revival runs only for points in more dimensions than this, as in the reference code.
const MAX_DIMENSION_WITHOUT_REVIVAL: usize = 2;

/// The configuration of [`solve`]. There is no default, since the epoch budget has none.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// How to choose the initial centres. The reference code draws them uniformly.
    pub seeding: Seeding,
    /// The seed of the seeding, the shuffles and the revival draws.
    pub seed: u64,
    /// The training budget, in passes over the points.
    pub epochs: Epochs,
    /// The points in each batch, or `None` for the batch-size laws.
    pub batch_size: Option<BatchSize>,
    /// The step of the first batch, or `None` for the step law.
    pub peak_step: Option<PeakStep>,
}

/// What [`solve`] found and how much work it took.
#[derive(Debug, Clone, PartialEq)]
pub struct Run<T> {
    /// The clustering: the labels of the final pass and the finalised centroids. Its
    /// statistics count completed training batches as nodes, and the elapsed time covers
    /// the whole solve, the final pass included.
    pub report: Report<f64, Clustering<T>>,
    /// The batch size, peak step and number of batches that training planned.
    pub schedule: Schedule,
    /// The work of the training batches that ran.
    pub training: Training,
    /// The work of the final assignment pass.
    pub final_pass: FinalPass,
}

/// The training that the options and the scaling laws planned.
#[derive(Debug, Clone, Copy, PartialEq)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Schedule {
    /// The points in each batch, B.
    pub batch_size: usize,
    /// The step of the first batch, α₀.
    pub peak_step: f64,
    /// The batches over all passes, M.
    pub batches: u64,
}

/// The work of the training batches, which a seed repeats exactly when no time limit
/// stops them.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct Training {
    /// The training batches completed.
    pub batches: u64,
    /// The points those batches took.
    pub rows: u64,
    /// The rows as passes over the points, rows / n.
    pub epochs: f64,
}

/// Runs e-means on `instance` and reports its clustering as feasible, with the finalised
/// centroids as its centroids.
///
/// Training runs every planned batch, unless `limits.time` is up before one starts, so
/// an expired limit gives no batch at all and labels from the seeds. If the limit stops
/// the closing pass, finalisation uses the points that pass took so far, and if it stops
/// an earlier pass, the moving-average centroids stay as they are. The final
/// assignment pass runs after training whatever the limits, and does not count towards
/// them. `limits.nodes` does not apply.
///
/// The cost is the partition SSE of the labels, as the checker computes it, so the two
/// agree exactly. Returns [`NumericRangeError`] if the arithmetic leaves its finite
/// range, as [`kmeans`](crate::kmeans#numeric-range) describes.
pub fn solve<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: Options,
    limits: Limits,
) -> Result<Run<T>, NumericRangeError> {
    let start = Instant::now();
    let is_out_of_time = || limits.time.is_some_and(|time| start.elapsed() >= time);
    run(instance, &options, start, is_out_of_time)
}

/// Runs [`solve`] from `start`, stopping training before the first batch for which
/// `should_stop` returns true.
fn run<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: &Options,
    start: Instant,
    should_stop: impl FnMut() -> bool,
) -> Result<Run<T>, NumericRangeError> {
    let points = instance.points();
    let Trained {
        centroids,
        schedule,
        training,
    } = train(instance, options, should_stop)?;

    let mut labels = vec![0; points.point_count()];
    kernel::assign(points, &centroids, &mut labels)?;
    let final_pass = FinalPass { rows: labels.len() };
    let cost = partition_sse(points, &labels, instance.clusters())?;
    let solution = Solution::new(Clustering { labels, centroids }, cost).ok_or(NumericRangeError)?;
    let statistics = Statistics {
        nodes: training.batches,
        elapsed: start.elapsed(),
    };
    Ok(Run {
        report: Report {
            outcome: Outcome::Feasible {
                solution,
                lower_bound: None,
            },
            statistics,
        },
        schedule,
        training,
        final_pass,
    })
}

/// The outcome of training: the finalised centroids, the plan and the work done.
struct Trained<T> {
    /// k × d coordinates row-major.
    centroids: Vec<T>,
    schedule: Schedule,
    training: Training,
}

/// Trains centroids on `instance` by the rules of the [module](self), stopping before
/// the first batch for which `should_stop` returns true, and finalises them.
fn train<T: Coordinate>(
    instance: &Instance<'_, T>,
    options: &Options,
    mut should_stop: impl FnMut() -> bool,
) -> Result<Trained<T>, NumericRangeError> {
    let points = instance.points();
    let (point_count, clusters, dimension) = (points.point_count(), instance.clusters(), points.dimension());
    let plan = Plan::new(point_count, clusters, dimension, options);
    let seeds = initial_centres(instance, options.seeding, options.seed)?
        .iter()
        .flat_map(|&centre| points.point(centre))
        .copied()
        .collect();
    let mut ema = Ema::new(seeds, dimension);
    let mut shuffles = SplitMix64::new(options.seed ^ SHUFFLE_STREAM);
    let mut revivals = SplitMix64::new(options.seed ^ REVIVAL_STREAM);
    let has_revival = dimension > MAX_DIMENSION_WITHOUT_REVIVAL;
    let mut order: Vec<usize> = (0..point_count).collect();
    let mut training = Training::default();
    // The sums of the closing pass, from its first batch on.
    let mut closing_sums: Option<ClusterSums> = None;
    let closing_pass = plan.passes.count().checked_sub(1);
    'passes: for (pass, rows) in plan.passes.rows().enumerate() {
        shuffle_prefix(&mut order, rows, &mut shuffles);
        if Some(pass) == closing_pass {
            closing_sums = Some(ClusterSums::zero(clusters, dimension));
        }
        for batch in order[..rows].chunks(plan.schedule.batch_size) {
            if should_stop() {
                break 'passes;
            }
            let labels = kernel::nearest_labels(points, batch, ema.centroids())?;
            let sums = ClusterSums::of_rows(points, batch, &labels, clusters);
            if let Some(closing_sums) = &mut closing_sums {
                closing_sums.add(&sums);
            }
            ema.update(&sums, plan.step(training.batches))?;
            training.batches += 1;
            training.rows += batch.len() as u64;
            if has_revival && training.batches % REVIVAL_INTERVAL == 0 {
                ema.revive(&mut revivals)?;
            }
        }
    }
    training.epochs = training.rows as f64 / point_count as f64;

    let mut centroids = ema.into_centroids();
    if let Some(closing_sums) = closing_sums {
        finalise(&mut centroids, &closing_sums)?;
    }
    Ok(Trained {
        centroids,
        schedule: plan.schedule,
        training,
    })
}

/// Puts a uniformly random choice of `rows` indices of `order`, in random order, at its
/// front, by a partial Fisher-Yates shuffle.
fn shuffle_prefix(order: &mut [usize], rows: usize, random: &mut SplitMix64) {
    for position in 0..rows {
        let pick = position + index_below(random, order.len() - position);
        order.swap(position, pick);
    }
}

/// Moves each of `centroids`, k × d coordinates row-major, whose cluster took points in
/// the closing pass, to the mean of those points, which `closing` sums. A centroid whose
/// cluster took none keeps its value. Returns [`NumericRangeError`] if a mean is not
/// finite in the coordinate type.
fn finalise<T: Coordinate>(centroids: &mut [T], closing: &ClusterSums) -> Result<(), NumericRangeError> {
    let dimension = centroids.len() / closing.sizes().len();
    for (label, (centroid, &size)) in zip(centroids.chunks_exact_mut(dimension), closing.sizes()).enumerate() {
        if size == 0 {
            continue;
        }
        for (coordinate, &sum) in zip(centroid, closing.sum(label)) {
            let mean = T::from_f64(sum / size as f64);
            if !mean.is_finite() {
                return Err(NumericRangeError);
            }
            *coordinate = mean;
        }
    }
    Ok(())
}

/// A training budget in epochs, passes over the points: finite and above zero, and
/// possibly fractional.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Epochs(f64);

impl Epochs {
    /// Returns the budget `value`, or [`OptionsError::Epochs`] if it is not a finite
    /// number above zero.
    pub fn new(value: f64) -> Result<Self, OptionsError> {
        if value.is_finite() && value > 0.0 {
            Ok(Self(value))
        } else {
            Err(OptionsError::Epochs { value })
        }
    }

    /// Returns the number of epochs.
    pub fn get(self) -> f64 {
        self.0
    }
}

/// A number of points per batch, at least one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BatchSize(NonZeroUsize);

impl BatchSize {
    /// Returns the batch size `value`, or [`OptionsError::ZeroBatchSize`] if it is zero.
    pub fn new(value: usize) -> Result<Self, OptionsError> {
        NonZeroUsize::new(value).map(Self).ok_or(OptionsError::ZeroBatchSize)
    }

    /// Returns the number of points.
    pub fn get(self) -> usize {
        self.0.get()
    }
}

impl From<NonZeroUsize> for BatchSize {
    fn from(value: NonZeroUsize) -> Self {
        Self(value)
    }
}

/// The step of the first batch, α₀: finite, above zero and at most one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeakStep(f64);

impl PeakStep {
    /// Returns the peak step `value`, or [`OptionsError::PeakStep`] if it is not a
    /// finite number in (0, 1].
    pub fn new(value: f64) -> Result<Self, OptionsError> {
        if value.is_finite() && value > 0.0 && value <= 1.0 {
            Ok(Self(value))
        } else {
            Err(OptionsError::PeakStep { value })
        }
    }

    /// Returns the step.
    pub fn get(self) -> f64 {
        self.0
    }
}

/// The reason a value is not a valid option of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum OptionsError {
    /// The epoch budget is not a finite number above zero.
    Epochs { value: f64 },
    /// The batch size is zero.
    ZeroBatchSize,
    /// The peak step is not a finite number in (0, 1].
    PeakStep { value: f64 },
}

impl Display for OptionsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Epochs { value } => {
                write!(formatter, "the epoch budget {value} is not a finite number above zero")
            }
            Self::ZeroBatchSize => write!(formatter, "the batch size is zero"),
            Self::PeakStep { value } => {
                write!(formatter, "the peak step {value} is not a finite number in (0, 1]")
            }
        }
    }
}

impl Error for OptionsError {}

#[cfg(test)]
mod tests {
    use campion_core::{SolutionChecker, Status};

    use super::*;
    use crate::Points;

    #[test]
    fn finalisation_takes_the_closing_means_and_keeps_empty_clusters_centroids() {
        // Moving-average centroids at 1.5, 5 and 9 on a line.
        let mut centroids = vec![1.5, 5.0, 9.0];
        // The closing pass gave points 0 and 2 to cluster 0 and point 10 to cluster 2,
        // and none to cluster 1.
        let points = Points::new(vec![0.0, 2.0, 10.0], 3, 1).unwrap();
        let closing = ClusterSums::of_rows(points.view(), &[0, 1, 2], &[0, 0, 2], 3);

        finalise(&mut centroids, &closing).unwrap();

        assert_eq!(centroids, [1.0, 5.0, 10.0]);
    }

    #[test]
    fn an_interruption_in_the_closing_pass_still_labels_every_point() {
        // Eight points in three dimensions, two epochs in batches of 3: passes of ⌈8/3⌉
        // = 3 batches each, so the closing pass starts with the fourth batch.
        let coordinates = vec![
            0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 1.0, 0.0, //
            9.0, 9.0, 9.0, 10.0, 9.0, 9.0, 9.0, 10.0, 9.0, 10.0, 10.0, 9.0,
        ];
        let points = Points::new(coordinates, 8, 3).unwrap();
        let instance = Instance::new(points.view(), 2).unwrap();
        let options = Options {
            seeding: Seeding::Uniform,
            seed: 3,
            epochs: Epochs::new(2.0).unwrap(),
            batch_size: Some(BatchSize::new(3).unwrap()),
            peak_step: Some(PeakStep::new(0.5).unwrap()),
        };
        // Stop before the fifth batch, after one batch of the closing pass.
        let mut checks = 0;
        let stop_before_fifth = || {
            checks += 1;
            checks == 5
        };

        let stopped = run(&instance, &options, Instant::now(), stop_before_fifth).unwrap();

        assert_eq!(stopped.report.outcome.status(), Status::Feasible);
        let clustering = stopped.report.outcome.solution().unwrap();
        assert_eq!(clustering.assignment().labels.len(), 8);
        assert_eq!(instance.check(clustering), Ok(()));
        assert_eq!(stopped.schedule.batches, 6);
        assert_eq!(
            stopped.training,
            Training {
                batches: 4,
                rows: 11,
                epochs: 11.0 / 8.0
            }
        );
        assert_eq!(stopped.report.statistics.nodes, 4);
        assert_eq!(stopped.final_pass, FinalPass { rows: 8 });
    }
}
