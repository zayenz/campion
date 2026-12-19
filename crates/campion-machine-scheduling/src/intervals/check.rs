use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};

use super::{IntervalId, IntervalInstance, WeightedPoint};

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

    /// Confirms that `selection` has the largest total weight of any
    /// selection, with `points` as the proof.
    ///
    /// The selection must pass [`check`](SolutionChecker::check), every point
    /// must have a non-negative weight, the points must weigh as much in all
    /// as the selection, and the points in each interval of the instance must
    /// weigh at least as much as the interval. Disjoint intervals hold
    /// disjoint points, so no selection weighs more than all the points.
    ///
    /// Reports the selection's violation first, then the first point in the
    /// given order with a negative weight, then a total that differs from the
    /// selection's weight, then the first interval in id order whose points
    /// weigh less than it.
    pub fn check_weighted_points(
        &self,
        selection: &[IntervalId],
        points: &[WeightedPoint],
    ) -> Result<(), SelectionViolation> {
        let value = self.recompute_cost(&selection.to_vec())?;
        if let Some(position) = points.iter().position(|point| point.weight < 0) {
            return Err(SelectionViolation::NegativePointWeight {
                position,
                weight: points[position].weight,
            });
        }
        let total: i128 = points.iter().map(|point| i128::from(point.weight)).sum();
        if total != i128::from(value) {
            return Err(SelectionViolation::PointTotal { total, value });
        }

        let mut points = points.to_vec();
        points.sort_unstable_by_key(|point| point.time);
        // weight_before[i] is the total weight of the first i points in time
        // order. It is at most the total, which fits in an i64.
        let weight_before: Vec<i64> = std::iter::once(0)
            .chain(points.iter().scan(0, |total, point| {
                *total += point.weight;
                Some(*total)
            }))
            .collect();
        let covered = |id: IntervalId| {
            let interval = self.interval(id);
            let first = points.partition_point(|point| point.time < interval.start);
            let past = points.partition_point(|point| point.time < interval.end);
            weight_before[past] - weight_before[first]
        };
        let undercovered = (0..self.interval_count())
            .map(IntervalId)
            .find(|&id| covered(id) < self.interval(id).weight);
        match undercovered {
            Some(interval) => Err(SelectionViolation::Undercovered {
                interval,
                covered: covered(interval),
            }),
            None => Ok(()),
        }
    }
}

/// The reason a selection is not a solution of an [`IntervalInstance`], or not
/// proven to have the most intervals or the largest total weight.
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
    /// The weighted point at `position` has a negative weight.
    NegativePointWeight { position: usize, weight: i64 },
    /// The weighted points weigh `total` in all, not the selection's `value`.
    PointTotal { total: i128, value: i64 },
    /// The weighted points in the interval weigh `covered`, less than the
    /// interval's own weight.
    Undercovered { interval: IntervalId, covered: i64 },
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
            Self::NegativePointWeight { position, weight } => write!(
                formatter,
                "the point at position {position} has the negative weight {weight}"
            ),
            Self::PointTotal { total, value } => write!(
                formatter,
                "the points weigh {total} in all, but the selection weighs {value}"
            ),
            Self::Undercovered { interval, covered } => write!(
                formatter,
                "the points in interval {} weigh {covered}, less than the interval",
                interval.index()
            ),
        }
    }
}

impl Error for SelectionViolation {}
