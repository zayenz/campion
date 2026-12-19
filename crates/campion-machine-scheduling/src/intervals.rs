//! The fixed-interval model: intervals with fixed starts and ends, of which a
//! solver selects pairwise disjoint ones or which it partitions over machines.
//!
//! An interval is the half-open [start, end) of integer times, so two
//! intervals that only share an endpoint, such as [1, 3) and [3, 5), are
//! disjoint, and a point t lies in [start, end) when start ≤ t < end. Every
//! interval is non-empty, starts at 0 or later and has a non-negative weight.
//!
//! A selection is a set of pairwise disjoint intervals, and its value is its
//! total weight. [`IntervalInstance`] implements
//! [`SolutionChecker`](campion_core::SolutionChecker), which recomputes the
//! value of a selection from the instance alone, and
//! [`IntervalInstance::check_maximum_selection`] confirms that a selection has
//! the most intervals with a set of stabbing points.
//! [`IntervalInstance::check_weighted_points`] confirms that a selection has
//! the largest total weight with points that carry weights.
//! [`IntervalInstance::check_minimum_partition`] confirms that an assignment
//! of the intervals to machines keeps each machine's intervals disjoint and
//! uses the fewest machines, with a point that lies in that many intervals:
//!
//! ```
//! use campion_core::{Solution, SolutionChecker};
//! use campion_machine_scheduling::MachineId;
//! use campion_machine_scheduling::intervals::{Interval, IntervalId, IntervalInstance};
//!
//! let instance = IntervalInstance::new(vec![
//!     Interval { start: 0, end: 3, weight: 1 },
//!     Interval { start: 2, end: 5, weight: 1 },
//!     Interval { start: 3, end: 6, weight: 1 },
//! ])?;
//! let selection = vec![IntervalId::new(0), IntervalId::new(2)];
//! assert_eq!(instance.check(&Solution::new(selection.clone(), 2).unwrap()), Ok(()));
//! // The points 2 and 5 stab every interval, so no three are disjoint.
//! assert_eq!(instance.check_maximum_selection(&selection, &[2, 5]), Ok(()));
//! // Two machines suffice, and two intervals hold the time 2.
//! let machines = [0, 1, 0].map(MachineId::new);
//! assert_eq!(instance.check_minimum_partition(&machines, Some(2)), Ok(2));
//! # Ok::<(), campion_machine_scheduling::intervals::IntervalError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

mod check;
mod partition;

pub use check::SelectionViolation;
pub use partition::PartitionViolation;

/// Identifies an interval. Interval ids count up from zero in the order of the
/// intervals in the instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct IntervalId(usize);

impl IntervalId {
    /// Creates the id of the interval at `index`, whether or not that interval
    /// exists.
    pub const fn new(index: usize) -> Self {
        Self(index)
    }

    /// Returns the position of the interval in the instance.
    pub fn index(self) -> usize {
        self.0
    }
}

/// The half-open interval [start, end) of times, with a weight.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Interval {
    pub start: i64,
    pub end: i64,
    pub weight: i64,
}

impl Interval {
    /// Returns whether the interval holds the time `point`.
    pub fn contains(self, point: i64) -> bool {
        self.start <= point && point < self.end
    }
}

/// A time with a non-negative weight, part of the proof that a selection has
/// the largest total weight. A disjoint set of intervals holds each point at
/// most once, so when the points in every interval weigh at least as much as
/// the interval, no disjoint set weighs more than all the points.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "runner", derive(serde::Serialize))]
pub struct WeightedPoint {
    pub time: i64,
    pub weight: i64,
}

/// A checked fixed-interval instance.
///
/// The read methods panic if an id does not belong to the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalInstance {
    intervals: Vec<Interval>,
}

impl IntervalInstance {
    /// Checks the intervals and makes an instance of them, in their given
    /// order.
    ///
    /// Returns the first problem found, checking the intervals in order and
    /// then their total weight, which must fit in an `i64` so that no
    /// selection's value can overflow.
    pub fn new(intervals: Vec<Interval>) -> Result<Self, IntervalError> {
        for (index, &interval) in intervals.iter().enumerate() {
            check_interval(IntervalId(index), interval)?;
        }
        let total_weight = intervals
            .iter()
            .try_fold(0_i64, |total, interval| total.checked_add(interval.weight));
        if total_weight.is_none() {
            return Err(IntervalError::WeightRange);
        }
        Ok(Self { intervals })
    }

    /// Returns the intervals in id order.
    pub fn intervals(&self) -> &[Interval] {
        &self.intervals
    }

    /// Returns the interval `id`.
    pub fn interval(&self, id: IntervalId) -> Interval {
        self.intervals[id.0]
    }

    pub fn interval_count(&self) -> usize {
        self.intervals.len()
    }

    /// Returns the ids of the intervals in non-decreasing order of end, ties
    /// broken by id.
    pub(crate) fn ids_by_end(&self) -> Vec<IntervalId> {
        let mut ids: Vec<IntervalId> = (0..self.interval_count()).map(IntervalId).collect();
        ids.sort_by_key(|&id| (self.interval(id).end, id));
        ids
    }
}

fn check_interval(id: IntervalId, Interval { start, end, weight }: Interval) -> Result<(), IntervalError> {
    if start < 0 {
        return Err(IntervalError::NegativeStart { interval: id, start });
    }
    if end <= start {
        return Err(IntervalError::Empty {
            interval: id,
            start,
            end,
        });
    }
    if weight < 0 {
        return Err(IntervalError::NegativeWeight { interval: id, weight });
    }
    Ok(())
}

/// The reason intervals do not make an [`IntervalInstance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IntervalError {
    /// An interval starts before time 0.
    NegativeStart { interval: IntervalId, start: i64 },
    /// An interval ends no later than it starts, so it holds no time.
    Empty { interval: IntervalId, start: i64, end: i64 },
    /// An interval has a negative weight.
    NegativeWeight { interval: IntervalId, weight: i64 },
    /// The weights add up to more than `i64::MAX`.
    WeightRange,
}

impl IntervalError {
    /// Returns the interval at fault, or `None` for a problem with the
    /// intervals as a whole.
    pub fn interval(self) -> Option<IntervalId> {
        match self {
            Self::NegativeStart { interval, .. }
            | Self::Empty { interval, .. }
            | Self::NegativeWeight { interval, .. } => Some(interval),
            Self::WeightRange => None,
        }
    }
}

impl Display for IntervalError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeStart { interval, start } => write!(
                formatter,
                "interval {} has the negative start {start}",
                interval.index()
            ),
            Self::Empty { interval, start, end } => write!(
                formatter,
                "interval {} ends at {end}, no later than its start {start}",
                interval.index()
            ),
            Self::NegativeWeight { interval, weight } => write!(
                formatter,
                "interval {} has the negative weight {weight}",
                interval.index()
            ),
            Self::WeightRange => write!(formatter, "the weights add up to more than {}", i64::MAX),
        }
    }
}

impl Error for IntervalError {}
