//! The dynamic program for weighted interval scheduling: pairwise disjoint
//! intervals of the largest total weight, with weighted points that prove the
//! weight optimal.
//!
//! ```
//! use campion_machine_scheduling::weighted_intervals;
//! use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance, WeightedPoint};
//!
//! let instance = IntervalInstance::new(vec![
//!     Interval { start: 0, end: 3, weight: 2 },
//!     Interval { start: 2, end: 5, weight: 5 },
//!     Interval { start: 3, end: 6, weight: 2 },
//! ])?;
//! // The middle interval outweighs the two that it overlaps.
//! let selection = weighted_intervals::solve(&instance);
//! assert_eq!(selection.intervals, [IntervalId::new(1)]);
//! assert_eq!(selection.value, 5);
//! // Each interval holds points that weigh at least as much as it does, and
//! // the points weigh 5 in all, so no disjoint intervals weigh more.
//! let points = [WeightedPoint { time: 2, weight: 2 }, WeightedPoint { time: 4, weight: 3 }];
//! assert_eq!(selection.points, points);
//! assert_eq!(instance.check_weighted_points(&selection.intervals, &selection.points), Ok(()));
//! # Ok::<(), campion_machine_scheduling::intervals::IntervalError>(())
//! ```
//!
//! The `proof` feature adds the `proof` module, which also writes an OPB model
//! of the instance and a VeriPB proof of the selection's optimality.

#[cfg(feature = "proof")]
pub mod proof;

use crate::intervals::{IntervalId, IntervalInstance, WeightedPoint};

/// Pairwise disjoint intervals of the largest total weight, with the weighted
/// points that prove that no selection weighs more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSelection {
    /// The selected intervals, in increasing order of end.
    pub intervals: Vec<IntervalId>,
    /// Their total weight, or 0 when none is selected.
    pub value: i64,
    /// Points of positive weight, in increasing order of time, whose weights
    /// add up to `value`. The points in each interval of the instance weigh at
    /// least as much as the interval.
    pub points: Vec<WeightedPoint>,
}

/// Selects pairwise disjoint intervals of the largest total weight.
///
/// The program takes the intervals in non-decreasing order of end, ties broken
/// by id. The best weight of the first k is the larger of the best weight of
/// the first k − 1 and the weight of the k-th plus the best weight of those
/// that end by its start, which a binary search finds. It takes O(n log n)
/// time for n intervals.
///
/// The selection is traced back from the last interval, leaving out an
/// interval whenever that keeps the best weight, so it holds no interval of
/// weight 0. The instance's total weight fits in an `i64`, so no value
/// overflows.
///
/// The points are a dual solution. For each distinct end e, the point e − 1
/// weighs F(e) − F(e'), where F(e) is the best weight of the intervals that end
/// by e and e' is the previous distinct end; points of weight 0 are left out.
/// The points in an interval [s, e) are those of the ends in (s, e], which
/// weigh F(e) − F(s), at least the interval's weight by the recurrence.
pub fn solve(instance: &IntervalInstance) -> WeightedSelection {
    let order = instance.ids_by_end();
    let ends: Vec<i64> = order.iter().map(|&id| instance.interval(id).end).collect();
    // best[k] is the best weight of the first k intervals of the order, and
    // compatible[k] how many of the order end by the start of the k-th.
    let mut best = vec![0_i64; order.len() + 1];
    let mut compatible = vec![0; order.len()];
    for (k, &id) in order.iter().enumerate() {
        let interval = instance.interval(id);
        compatible[k] = ends[..k].partition_point(|&end| end <= interval.start);
        best[k + 1] = best[k].max(best[compatible[k]] + interval.weight);
    }

    let mut intervals = Vec::new();
    let mut k = order.len();
    while k > 0 {
        if best[k] == best[k - 1] {
            k -= 1;
        } else {
            intervals.push(order[k - 1]);
            k = compatible[k - 1];
        }
    }
    intervals.reverse();
    WeightedSelection {
        intervals,
        value: best[order.len()],
        points: weighted_points(&ends, &best),
    }
}

/// Returns the point before each distinct end with the gain in best weight
/// over the previous distinct end, leaving out gains of 0. `ends` are in
/// non-decreasing order and `best[k]` is the best weight of the first k.
fn weighted_points(ends: &[i64], best: &[i64]) -> Vec<WeightedPoint> {
    let mut points = Vec::new();
    let mut best_by_previous_end = 0;
    for (k, &end) in ends.iter().enumerate() {
        let is_last_with_end = ends.get(k + 1) != Some(&end);
        if !is_last_with_end {
            continue;
        }
        let weight = best[k + 1] - best_by_previous_end;
        if weight > 0 {
            points.push(WeightedPoint { time: end - 1, weight });
        }
        best_by_previous_end = best[k + 1];
    }
    points
}
