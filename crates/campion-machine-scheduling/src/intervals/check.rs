use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use super::{IntervalId, IntervalInstance};

/// Recomputes the value of a selection, the total weight of its intervals,
/// from the instance alone. This code shares nothing with the solvers, so that
/// a mistake in a solver cannot hide here too.
///
/// The checks report the first violation: each id in selection order, then
/// the selected intervals in order of start, ties broken by id, for a repeat
/// or an overlap with the one before.
impl SolutionChecker for IntervalInstance {
    type Cost = i64;
    type Assignment = Vec<IntervalId>;
    type Violation = SelectionViolation;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn recompute_cost(&self, selection: &Vec<IntervalId>) -> Result<i64, SelectionViolation> {
        if let Some(position) = selection.iter().position(|id| id.0 >= self.interval_count()) {
            return Err(SelectionViolation::UnknownInterval { position });
        }
        let mut by_start = selection.clone();
        by_start.sort_unstable_by_key(|&id| (self.interval(id).start, id));
        for pair in by_start.windows(2) {
            let (earlier, later) = (pair[0], pair[1]);
            if earlier == later {
                return Err(SelectionViolation::RepeatedInterval { interval: later });
            }
            if self.interval(later).start < self.interval(earlier).end {
                return Err(SelectionViolation::Overlap { earlier, later });
            }
        }
        // The instance's total weight fits in an i64, so this sum does too.
        Ok(selection.iter().map(|&id| self.interval(id).weight).sum())
    }
}

impl IntervalInstance {
    /// Confirms that `selection` has the most pairwise disjoint intervals of
    /// any selection, whatever their weights, with `points` as the proof.
    ///
    /// The selection must pass [`check`](SolutionChecker::check), there must
    /// be exactly as many points as selected intervals, and every interval of
    /// the instance must hold a point. A point lies in at most one interval of
    /// a disjoint set, so no disjoint set has more intervals than there are
    /// points.
    ///
    /// Reports the selection's violation first, then a wrong number of points,
    /// then the first interval in id order that holds no point.
    pub fn check_maximum_selection(&self, selection: &[IntervalId], points: &[i64]) -> Result<(), SelectionViolation> {
        self.recompute_cost(&selection.to_vec())?;
        if points.len() != selection.len() {
            return Err(SelectionViolation::PointCount {
                selected: selection.len(),
                points: points.len(),
            });
        }
        let mut points = points.to_vec();
        points.sort_unstable();
        let is_stabbed = |id: IntervalId| {
            let interval = self.interval(id);
            let first_from_start = points.partition_point(|&point| point < interval.start);
            points
                .get(first_from_start)
                .is_some_and(|&point| interval.contains(point))
        };
        match (0..self.interval_count()).map(IntervalId).find(|&id| !is_stabbed(id)) {
            Some(interval) => Err(SelectionViolation::Unstabbed { interval }),
            None => Ok(()),
        }
    }
}

/// The reason a selection is not a solution of an [`IntervalInstance`], or not
/// proven to have the most intervals.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionViolation {
    /// The id at `position` in the selection names no interval of the
    /// instance.
    UnknownInterval { position: usize },
    /// The selection holds the interval more than once.
    RepeatedInterval { interval: IntervalId },
    /// Two selected intervals overlap: `later` starts before `earlier` ends.
    Overlap { earlier: IntervalId, later: IntervalId },
    /// The number of stabbing points differs from the number of selected
    /// intervals.
    PointCount { selected: usize, points: usize },
    /// No stabbing point lies in the interval.
    Unstabbed { interval: IntervalId },
}

impl Display for SelectionViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownInterval { position } => write!(
                formatter,
                "the id at position {position} of the selection names no interval"
            ),
            Self::RepeatedInterval { interval } => {
                write!(formatter, "interval {} is selected more than once", interval.index())
            }
            Self::Overlap { earlier, later } => write!(
                formatter,
                "the selected interval {} starts before the selected interval {} ends",
                later.index(),
                earlier.index()
            ),
            Self::PointCount { selected, points } => write!(
                formatter,
                "there are {points} stabbing points for {selected} selected intervals"
            ),
            Self::Unstabbed { interval } => {
                write!(formatter, "no stabbing point lies in interval {}", interval.index())
            }
        }
    }
}

impl Error for SelectionViolation {}
