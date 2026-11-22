//! The greedy algorithm for activity selection: the most pairwise disjoint
//! intervals, with stabbing points that prove the number optimal.
//!
//! ```
//! use campion_machine_scheduling::activity_selection;
//! use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance};
//!
//! let instance = IntervalInstance::new(vec![
//!     Interval { start: 0, end: 3, weight: 1 },
//!     Interval { start: 2, end: 5, weight: 1 },
//!     Interval { start: 3, end: 6, weight: 1 },
//! ])?;
//! let selection = activity_selection::solve(&instance)?;
//! assert_eq!(selection.intervals, [IntervalId::new(0), IntervalId::new(2)]);
//! assert_eq!(selection.points, [2, 5]);
//! assert_eq!(instance.check_maximum_selection(&selection.intervals, &selection.points), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::intervals::{IntervalId, IntervalInstance};

/// The most pairwise disjoint intervals of an instance, with the points that
/// prove that no selection has more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivitySelection {
    /// The selected intervals, in increasing order of end.
    pub intervals: Vec<IntervalId>,
    /// One point per selected interval, the last time in it, in the same
    /// order. Every interval of the instance holds one of them.
    pub points: Vec<i64>,
}

/// Selects the most pairwise disjoint intervals.
///
/// The algorithm takes the intervals in non-decreasing order of end, ties
/// broken by id, and selects each one that starts no earlier than the last
/// selected one ends. It takes O(n log n) time for n intervals.
///
/// The point of each selected interval is its last time, end − 1. An interval
/// that is not selected starts before the end of the last interval selected
/// before it, which ends no later than it, so it holds that interval's point.
///
/// Returns [`NonUnitWeight`] for an instance with a weight other than 1, since
/// a selection's value is its total weight. Weighted instances belong to
/// [`weighted_intervals`](crate::weighted_intervals).
pub fn solve(instance: &IntervalInstance) -> Result<ActivitySelection, NonUnitWeight> {
    refuse_weights(instance)?;
    let mut selection = ActivitySelection {
        intervals: Vec::new(),
        points: Vec::new(),
    };
    let mut last_end = i64::MIN;
    for id in instance.ids_by_end() {
        let interval = instance.interval(id);
        if interval.start >= last_end {
            selection.intervals.push(id);
            selection.points.push(interval.end - 1);
            last_end = interval.end;
        }
    }
    Ok(selection)
}

fn refuse_weights(instance: &IntervalInstance) -> Result<(), NonUnitWeight> {
    let mut intervals = instance.intervals().iter().enumerate();
    match intervals.find(|(_, interval)| interval.weight != 1) {
        Some((index, interval)) => Err(NonUnitWeight {
            interval: IntervalId::new(index),
            weight: interval.weight,
        }),
        None => Ok(()),
    }
}

/// The refusal of an instance in which `interval` has a weight other than 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NonUnitWeight {
    pub interval: IntervalId,
    pub weight: i64,
}

impl Display for NonUnitWeight {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "interval {} has the weight {}, but activity selection needs every weight to be 1",
            self.interval.index(),
            self.weight
        )
    }
}

impl Error for NonUnitWeight {}
