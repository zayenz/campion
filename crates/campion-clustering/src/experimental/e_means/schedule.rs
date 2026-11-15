//! The training plan of e-means: the passes that an epoch budget gives, the batch size
//! and peak step that the options or the scaling laws give, and the step of each batch.
//!
//! The rules and constants are those of Faiss's reference code, as the
//! [module](super) describes.

use std::f64::consts::PI;
use std::iter;

use super::{Options, Schedule};

/// The fraction of the peak step that the cosine schedule falls to at its last batch.
const FINAL_STEP_FRACTION: f64 = 0.1;

/// The batch-size law that the automatic choice uses up to this dimension; above it,
/// the throughput law.
const QUALITY_LAW_MAX_DIMENSION: usize = 16;

/// The coefficients of the batch-size laws, which differ by a factor of eight.
const THROUGHPUT_COEFFICIENT: f64 = 0.035134;
const QUALITY_COEFFICIENT: f64 = 0.00439175;

/// The least and greatest peak step that the step law gives.
const MIN_PEAK_STEP: f64 = 1e-4;
const MAX_PEAK_STEP: f64 = 1.0;

/// What a training run does: its passes and its schedule.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Plan {
    pub(super) passes: Passes,
    pub(super) schedule: Schedule,
}

impl Plan {
    /// Plans the training of `clusters` clusters of `points` points in `dimension`
    /// dimensions under `options`.
    pub(super) fn new(points: usize, clusters: usize, dimension: usize, options: &Options) -> Self {
        let epochs = options.epochs.get();
        let passes = Passes::new(points, epochs);
        let batch_size = match options.batch_size {
            Some(batch_size) => batch_size.get().min(points),
            None if dimension <= QUALITY_LAW_MAX_DIMENSION => quality_batch_law(points, clusters, epochs),
            None => throughput_batch_law(points, clusters, epochs),
        };
        let peak_step = match options.peak_step {
            Some(peak_step) => peak_step.get(),
            None => peak_step_law(points, clusters, batch_size, epochs),
        };
        let schedule = Schedule {
            batch_size,
            peak_step,
            batches: passes.batches(batch_size),
        };
        Self { passes, schedule }
    }

    /// Returns the step of batch `batch`, counted from zero across passes: the peak step
    /// α₀ times 0.1 + 0.9 · ½ · (1 + cos(π · min(t, M) / max(1, M))) for M batches in
    /// all, which falls from α₀ at the first batch to about 0.1 · α₀ at the last.
    pub(super) fn step(&self, batch: u64) -> f64 {
        let Schedule { peak_step, batches, .. } = self.schedule;
        // π · t / M in this order, as the reference code computes it.
        let angle = PI * batch.min(batches) as f64 / batches.max(1) as f64;
        let cosine = 0.5 * (1.0 + angle.cos());
        peak_step * (FINAL_STEP_FRACTION + (1.0 - FINAL_STEP_FRACTION) * cosine)
    }
}

/// The passes over the points that an epoch budget gives.
///
/// A budget T of `whole` = ⌊T⌋ epochs and a fraction gives a partial pass of
/// (T − `whole`) · n rows, rounded to the nearest integer with halves to even. With no
/// whole epoch, that partial pass is the only one. Otherwise `whole` − 1 full passes come
/// first, then the partial pass, if it has rows, then a closing full pass. The passes are
/// counted rather than listed, so a huge budget takes no memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Passes {
    points: usize,
    /// The full passes before the partial pass.
    leading_full: usize,
    /// The rows of the partial pass, or zero if there is none.
    partial_rows: usize,
    /// Whether a full pass closes the run, as it does for a budget of an epoch or more.
    ends_full: bool,
}

impl Passes {
    /// Returns the passes of a budget of `epochs` epochs, which must be finite and above
    /// zero, over `points` points.
    pub(super) fn new(points: usize, epochs: f64) -> Self {
        let whole = epochs.floor();
        // Below `points`, or equal to it when the fraction rounds up to a whole pass.
        let partial_rows = ((epochs - whole) * points as f64).round_ties_even() as usize;
        // Saturates for a budget beyond `usize`, which no run finishes anyway.
        let whole = whole as usize;
        Self {
            points,
            leading_full: whole.saturating_sub(1),
            partial_rows,
            ends_full: whole > 0,
        }
    }

    /// Returns the rows of each pass, in order.
    pub(super) fn rows(self) -> impl Iterator<Item = usize> {
        iter::repeat_n(self.points, self.leading_full)
            .chain((self.partial_rows > 0).then_some(self.partial_rows))
            .chain(self.ends_full.then_some(self.points))
    }

    /// Returns the number of passes.
    pub(super) fn count(self) -> usize {
        let partial = usize::from(self.partial_rows > 0);
        let closing = usize::from(self.ends_full);
        self.leading_full.saturating_add(partial + closing)
    }

    /// Returns the number of batches of `batch_size` rows, at least one, in all passes,
    /// counting each pass's last partial batch.
    fn batches(self, batch_size: usize) -> u64 {
        let batches_of = |rows: usize| rows.div_ceil(batch_size) as u64;
        let full = batches_of(self.points);
        let leading = (self.leading_full as u64).saturating_mul(full);
        let closing = if self.ends_full { full } else { 0 };
        leading
            .saturating_add(batches_of(self.partial_rows))
            .saturating_add(closing)
    }
}

/// Returns the batch size of the throughput law for an epoch budget of `epochs`:
/// 0.035134 · k^0.134749 · n^0.876473 · T^0.813344, rounded to a power of two, capped at
/// n/2 rounded the same way, and clamped to [1, n].
fn throughput_batch_law(points: usize, clusters: usize, epochs: f64) -> usize {
    let raw = batch_law(THROUGHPUT_COEFFICIENT, points, clusters, epochs);
    let cap = round_to_power_of_two(points as f64 / 2.0);
    clamp_batch_size(round_to_power_of_two(raw).min(cap), points)
}

/// Returns the batch size of the quality law, the throughput law with an eighth of its
/// coefficient, rounded to a power of two, capped at ⌊n/2⌋ without rounding, and clamped
/// to [1, n].
fn quality_batch_law(points: usize, clusters: usize, epochs: f64) -> usize {
    let raw = batch_law(QUALITY_COEFFICIENT, points, clusters, epochs);
    let cap = (points / 2) as f64;
    clamp_batch_size(round_to_power_of_two(raw).min(cap), points)
}

/// Returns `coefficient` · k^0.134749 · n^0.876473 · T^0.813344, the batch-size laws'
/// value before rounding.
fn batch_law(coefficient: f64, points: usize, clusters: usize, epochs: f64) -> f64 {
    coefficient * (clusters as f64).powf(0.134749) * (points as f64).powf(0.876473) * epochs.powf(0.813344)
}

/// Returns `batch_size`, a whole number, as a size in [1, `points`].
fn clamp_batch_size(batch_size: f64, points: usize) -> usize {
    (batch_size as usize).clamp(1, points)
}

/// Returns the power of two nearest `value` in ratio: 1 for values up to 1, and
/// otherwise, with neighbouring powers low ≤ `value` < high, low if `value`/low is less
/// than high/`value`, and high if not, so the geometric midpoint goes up.
fn round_to_power_of_two(value: f64) -> f64 {
    if value <= 1.0 {
        return 1.0;
    }
    let mut low = 1.0;
    while low * 2.0 <= value {
        low *= 2.0;
    }
    let high = low * 2.0;
    if value / low < high / value { low } else { high }
}

/// Returns the peak step of the step law for `batch_size`, the resolved batch size:
/// 0.8244 · k^−0.4617 · B^0.9003 · n^−0.4498 · T^−0.1057, clamped to [10^−4, 1].
fn peak_step_law(points: usize, clusters: usize, batch_size: usize, epochs: f64) -> f64 {
    let raw = 0.8244
        * (clusters as f64).powf(-0.4617)
        * (batch_size as f64).powf(0.9003)
        * (points as f64).powf(-0.4498)
        * epochs.powf(-0.1057);
    raw.clamp(MIN_PEAK_STEP, MAX_PEAK_STEP)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::experimental::e_means::{BatchSize, Epochs, PeakStep};
    use crate::kmeans::seeding::Seeding;

    fn pass_rows(points: usize, epochs: f64) -> Vec<usize> {
        Passes::new(points, epochs).rows().collect()
    }

    fn options(epochs: f64, batch_size: Option<usize>, peak_step: Option<f64>) -> Options {
        Options {
            seeding: Seeding::Uniform,
            seed: 0,
            epochs: Epochs::new(epochs).unwrap(),
            batch_size: batch_size.map(|size| BatchSize::new(size).unwrap()),
            peak_step: peak_step.map(|step| PeakStep::new(step).unwrap()),
        }
    }

    fn assert_close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() <= 1e-12 * expected.abs(),
            "{actual} is not {expected}"
        );
    }

    #[test]
    fn a_fractional_budget_puts_its_partial_pass_before_the_closing_full_pass() {
        // T = 2.5 over 10 points: one full pass, 0.5 · 10 = 5 rows, then a full pass.
        assert_eq!(pass_rows(10, 2.5), [10, 5, 10]);
        // T = 1.25: no leading pass, 2.5 rows rounded to the even 2, then a full pass.
        assert_eq!(pass_rows(10, 1.25), [2, 10]);
        // A whole budget has only full passes.
        assert_eq!(pass_rows(10, 3.0), [10, 10, 10]);
        assert_eq!(Passes::new(10, 2.5).count(), 3);
    }

    #[test]
    fn a_budget_below_one_epoch_is_one_partial_pass() {
        // n = 5 and T = 0.5 give 2.5 rows, which round to the even 2.
        assert_eq!(pass_rows(5, 0.5), [2]);
        // 0.75 · 10 = 7.5 rounds to the even 8.
        assert_eq!(pass_rows(10, 0.75), [8]);
        // 0.99 · 10 = 9.9 rounds to a whole pass.
        assert_eq!(pass_rows(10, 0.99), [10]);
    }

    #[test]
    fn a_budget_whose_rows_round_to_zero_has_no_pass() {
        // 0.1 · 5 = 0.5 rounds to the even 0, and 0.1 · 4 = 0.4 to 0.
        assert!(pass_rows(5, 0.1).is_empty());
        assert!(pass_rows(4, 0.1).is_empty());
        assert_eq!(Passes::new(5, 0.1).count(), 0);
        let plan = Plan::new(5, 2, 3, &options(0.1, Some(2), Some(0.5)));
        assert_eq!(plan.schedule.batches, 0);
    }

    #[test]
    fn the_step_falls_from_the_peak_by_a_half_cosine() {
        // T = 2 over 10 points in batches of 3: two passes of ⌈10/3⌉ = 4 batches, M = 8.
        let plan = Plan::new(10, 2, 3, &options(2.0, Some(3), Some(0.5)));
        assert_eq!(plan.schedule.batches, 8);
        // t = 0: cos 0 = 1, so the step is α₀ = 0.5.
        assert_eq!(plan.step(0), 0.5);
        // t = M/2 = 4: cos(π/2) = 0, so 0.5 · (0.1 + 0.45) = 0.275.
        assert_close(plan.step(4), 0.275);
        // t = M − 1 = 7: cos(7π/8) = −0.92387953, so ½ · (1 + cos) = 0.03806023 and the
        // step is 0.5 · (0.1 + 0.9 · 0.03806023) = 0.06712711.
        assert_close(plan.step(7), 0.067127105184960);
    }

    #[test]
    fn a_power_of_two_rounding_splits_at_the_geometric_midpoint() {
        // 5.8/4 = 1.45 is not below 8/5.8 = 1.38, so 5.8 goes up to 8.
        assert_eq!(round_to_power_of_two(5.8), 8.0);
        // 5.6/4 = 1.4 is below 8/5.6 = 1.43, so 5.6 goes down to 4.
        assert_eq!(round_to_power_of_two(5.6), 4.0);
        assert_eq!(round_to_power_of_two(8.0), 8.0);
        assert_eq!(round_to_power_of_two(1.0), 1.0);
        assert_eq!(round_to_power_of_two(0.3), 1.0);
    }

    #[test]
    fn the_throughput_law_rounds_and_caps_at_half_the_points_rounded() {
        // k = 256, n = 10^5, T = 1: 0.035134 · 2.11 · 24 108 ≈ 1789, which rounds up to
        // 2048, far below the cap of 50 000 rounded.
        assert_eq!(throughput_batch_law(100_000, 256, 1.0), 2048);
        // k = 2, n = 10, T = 100: ≈ 12.3 rounds up to 16, over the cap of 5 rounded to 4.
        assert_eq!(throughput_batch_law(10, 2, 100.0), 4);
        // n = 1: ≈ 0.035 rounds to 1, and the cap 0.5 rounds to 1.
        assert_eq!(throughput_batch_law(1, 1, 1.0), 1);
    }

    #[test]
    fn the_quality_law_rounds_and_caps_at_half_the_points_unrounded() {
        // An eighth of the throughput law: ≈ 223.6 rounds to 256.
        assert_eq!(quality_batch_law(100_000, 256, 1.0), 256);
        // k = 2, n = 10, T = 1000: ≈ 10.0 rounds to 8, over the cap ⌊10/2⌋ = 5.
        assert_eq!(quality_batch_law(10, 2, 1000.0), 5);
        // n = 1: ≈ 0.0044 rounds to 1, the cap ⌊1/2⌋ = 0 takes it to 0, and the clamp
        // to [1, n] back to 1.
        assert_eq!(quality_batch_law(1, 1, 1.0), 1);
    }

    #[test]
    fn the_automatic_batch_size_takes_the_quality_law_up_to_16_dimensions() {
        let automatic = options(1.0, None, None);
        assert_eq!(Plan::new(100_000, 256, 16, &automatic).schedule.batch_size, 256);
        assert_eq!(Plan::new(100_000, 256, 17, &automatic).schedule.batch_size, 2048);
        // An explicit batch size is used as it is, up to the number of points.
        assert_eq!(Plan::new(10, 2, 3, &options(1.0, Some(3), None)).schedule.batch_size, 3);
        assert_eq!(
            Plan::new(10, 2, 3, &options(1.0, Some(50), None)).schedule.batch_size,
            10
        );
    }

    #[test]
    fn the_step_law_is_clamped_at_both_ends() {
        // k = 256, B = 1024, n = 10^5, T = 1: 0.8244 · 256^−0.4617 · 1024^0.9003 ·
        // 10^5^−0.4498 ≈ 0.184258.
        assert_close(peak_step_law(100_000, 256, 1024, 1.0), 0.18425812270546055);
        // k = 1 and B = n = 10^5 give ≈ 147, clamped to 1.
        assert_eq!(peak_step_law(100_000, 1, 100_000, 1.0), 1.0);
        // k = 2^16, B = 1, n = 10^8, T = 100 give ≈ 7.6 · 10^−7, clamped to 10^−4.
        assert_eq!(peak_step_law(100_000_000, 65_536, 1, 100.0), 1e-4);
        // The law takes the resolved batch size, here 2048 from the throughput law.
        let plan = Plan::new(100_000, 256, 17, &options(1.0, None, None));
        assert_close(plan.schedule.peak_step, peak_step_law(100_000, 256, 2048, 1.0));
    }
}
