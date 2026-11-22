//! The dynamic program for weighted interval scheduling: pairwise disjoint
//! intervals of the largest total weight.
//!
//! ```
//! use campion_machine_scheduling::weighted_intervals;
//! use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance};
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
//! # Ok::<(), campion_machine_scheduling::intervals::IntervalError>(())
//! ```

use crate::intervals::{IntervalId, IntervalInstance};

/// Pairwise disjoint intervals of the largest total weight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedSelection {
    /// The selected intervals, in increasing order of end.
    pub intervals: Vec<IntervalId>,
    /// Their total weight, or 0 when none is selected.
    pub value: i64,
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
    }
}
