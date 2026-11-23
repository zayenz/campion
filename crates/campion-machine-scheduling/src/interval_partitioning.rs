//! The greedy algorithm for interval partitioning: every interval on a
//! machine, with as few machines as possible, and a point that lies in that
//! many intervals to prove the number optimal.
//!
//! ```
//! use campion_machine_scheduling::MachineId;
//! use campion_machine_scheduling::interval_partitioning;
//! use campion_machine_scheduling::intervals::{Interval, IntervalInstance};
//!
//! let instance = IntervalInstance::new(vec![
//!     Interval { start: 0, end: 3, weight: 1 },
//!     Interval { start: 2, end: 5, weight: 1 },
//!     Interval { start: 3, end: 6, weight: 1 },
//! ])?;
//! let partition = interval_partitioning::solve(&instance);
//! let machines = [0, 1, 0].map(MachineId::new);
//! assert_eq!(partition.machines, machines);
//! assert_eq!(partition.machine_count, 2);
//! // The first two intervals both hold the time 2.
//! assert_eq!(partition.point, Some(2));
//! assert_eq!(instance.check_minimum_partition(&partition.machines, partition.point), Ok(2));
//! # Ok::<(), campion_machine_scheduling::intervals::IntervalError>(())
//! ```

use std::cmp::Reverse;
use std::collections::BinaryHeap;

use crate::MachineId;
use crate::intervals::{IntervalId, IntervalInstance};

/// An assignment of every interval to a machine, with the fewest machines,
/// and the point that proves that no assignment has fewer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IntervalPartition {
    /// The machine of each interval, in interval id order. The machines are
    /// numbered from 0 in the order in which they are first needed.
    pub machines: Vec<MachineId>,
    /// The number of machines, 0 for an instance without intervals.
    pub machine_count: usize,
    /// A time that lies in `machine_count` intervals, or `None` for an
    /// instance without intervals.
    pub point: Option<i64>,
}

/// Assigns every interval to a machine, so that no two intervals on a machine
/// overlap, with as few machines as possible. The weights play no part.
///
/// The algorithm takes the intervals in non-decreasing order of start, ties
/// broken by id. It puts each one on the machine that became free first, if
/// that machine is free by the interval's start, and on a new machine
/// otherwise. A heap of machines by the end of their last interval makes it
/// take O(n log n) time for n intervals.
///
/// The point is the start of the interval that opened the last machine. Every
/// other machine's last interval then started no later and ended after it, so
/// the point lies in as many intervals as there are machines.
pub fn solve(instance: &IntervalInstance) -> IntervalPartition {
    let mut ids: Vec<IntervalId> = (0..instance.interval_count()).map(IntervalId::new).collect();
    ids.sort_by_key(|&id| (instance.interval(id).start, id));

    let mut machines = vec![MachineId::new(0); instance.interval_count()];
    let mut machine_count = 0;
    let mut point = None;
    // Each machine in use, by the end of its last interval, earliest first.
    let mut free_from: BinaryHeap<Reverse<(i64, usize)>> = BinaryHeap::new();
    for id in ids {
        let interval = instance.interval(id);
        let machine = match free_from.peek() {
            Some(&Reverse((end, machine))) if end <= interval.start => {
                free_from.pop();
                machine
            }
            _ => {
                point = Some(interval.start);
                machine_count += 1;
                machine_count - 1
            }
        };
        machines[id.index()] = MachineId::new(machine);
        free_from.push(Reverse((interval.end, machine)));
    }
    IntervalPartition {
        machines,
        machine_count,
        point,
    }
}
