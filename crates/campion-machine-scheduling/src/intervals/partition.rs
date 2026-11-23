use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::{IntervalId, IntervalInstance};
use crate::MachineId;

impl IntervalInstance {
    /// Confirms that `machines`, the machine of each interval in id order,
    /// keeps the intervals on each machine disjoint and uses the fewest
    /// machines, with `point` as the proof, and returns the number of
    /// machines. This code shares nothing with the solver.
    ///
    /// The number of machines is one more than the largest machine number, or
    /// 0 without intervals. The point must lie in that many intervals, or be
    /// absent when there are none. The intervals that hold one point pairwise
    /// overlap, so each needs its own machine and no assignment uses fewer.
    ///
    /// Reports a wrong number of machines first, then the first overlap in
    /// order of machine, then start, ties broken by id, then a point that lies
    /// in too few intervals.
    pub fn check_minimum_partition(
        &self,
        machines: &[MachineId],
        point: Option<i64>,
    ) -> Result<usize, PartitionViolation> {
        if machines.len() != self.interval_count() {
            return Err(PartitionViolation::AssignmentLength {
                intervals: self.interval_count(),
                assigned: machines.len(),
            });
        }
        let machine_of = |id: IntervalId| machines[id.index()];
        let mut by_machine: Vec<IntervalId> = (0..self.interval_count()).map(IntervalId).collect();
        by_machine.sort_unstable_by_key(|&id| (machine_of(id), self.interval(id).start, id));
        for pair in by_machine.windows(2) {
            let (earlier, later) = (pair[0], pair[1]);
            if machine_of(earlier) == machine_of(later) && self.interval(later).start < self.interval(earlier).end {
                return Err(PartitionViolation::Overlap {
                    machine: machine_of(later),
                    earlier,
                    later,
                });
            }
        }

        let machine_count = machines.iter().map(|machine| machine.index() + 1).max().unwrap_or(0);
        let depth = point.map_or(0, |point| {
            self.intervals
                .iter()
                .filter(|interval| interval.contains(point))
                .count()
        });
        if depth < machine_count {
            return Err(PartitionViolation::ShallowPoint { depth, machine_count });
        }
        Ok(machine_count)
    }
}

/// The reason an assignment of intervals to machines is not a partition of an
/// [`IntervalInstance`], or not proven to use the fewest machines.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PartitionViolation {
    /// The assignment does not give exactly one machine per interval.
    AssignmentLength { intervals: usize, assigned: usize },
    /// Two intervals on `machine` overlap: `later` starts before `earlier`
    /// ends.
    Overlap {
        machine: MachineId,
        earlier: IntervalId,
        later: IntervalId,
    },
    /// The point lies in `depth` intervals, fewer than the `machine_count`
    /// machines. An absent point lies in none.
    ShallowPoint { depth: usize, machine_count: usize },
}

impl Display for PartitionViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::AssignmentLength { intervals, assigned } => write!(
                formatter,
                "the assignment gives {assigned} machines for {intervals} intervals"
            ),
            Self::Overlap {
                machine,
                earlier,
                later,
            } => write!(
                formatter,
                "interval {} starts on machine {} before interval {} ends there",
                later.index(),
                machine.index(),
                earlier.index()
            ),
            Self::ShallowPoint { depth, machine_count } => write!(
                formatter,
                "the point lies in {depth} intervals, fewer than the {machine_count} machines"
            ),
        }
    }
}

impl Error for PartitionViolation {}
