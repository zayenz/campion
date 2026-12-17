//! Building blocks for renewable resources of fixed capacity, which a solver
//! embeds in its own loop.
//!
//! A [`Profile`] is the timetable of one resource: the load that a set of
//! placed activities puts on it at each time. It answers whether another
//! activity fits at a given start and where it fits first, and it is a
//! caller-owned workspace: once its buffer has grown to the number of
//! placements, [`reset`](Profile::reset) and the same placements again
//! allocate nothing. Its results are a function of the
//! placements alone, whatever their order.
//!
//! The profile only records and answers. Rules that narrow the time windows of
//! activities, such as time-table edge finding, belong to a constraint solver
//! instead.
//!
//! ```
//! use campion_project_scheduling::cumulative::Profile;
//!
//! let mut profile = Profile::new(2);
//! profile.add(0, 4, 1);
//! profile.add(2, 3, 1);
//! assert_eq!(profile.load_at(3), 2);
//! // An activity of duration 2 and demand 1 fits first where the load drops.
//! assert_eq!(profile.earliest_fit(0, 2, 1), Some(0));
//! assert_eq!(profile.earliest_fit(1, 2, 1), Some(4));
//! assert_eq!(profile.earliest_fit(0, 1, 3), None);
//! assert!(profile.fits(4, 2, 1));
//! assert!(!profile.fits(1, 2, 1));
//! ```

/// The load that placed activities put on one renewable resource over time.
///
/// An activity placed at start S with duration p holds its demand over the
/// half-open interval [S, S + p), as in [`Project`](crate::Project). Times may
/// be negative, demands must not be, and every finish must stay below
/// `i64::MAX`. The profile does not check placements against the capacity, so
/// a caller may overload it on purpose.
#[derive(Debug, Clone, Default)]
pub struct Profile {
    capacity: i64,
    /// The times at which the load changes, in increasing order. The load is
    /// `steps[k].load` from `steps[k].time` up to the next step's time. It is
    /// zero before the first step and from the last one on, whose load is
    /// always zero.
    steps: Vec<Step>,
}

/// A time at which the load of a [`Profile`] changes, and the load from then.
#[derive(Debug, Clone, Copy)]
struct Step {
    time: i64,
    load: i64,
}

impl Profile {
    /// Creates an empty profile of a resource with `capacity` units.
    pub fn new(capacity: i64) -> Self {
        Self {
            capacity,
            steps: Vec::new(),
        }
    }

    /// Empties the profile and gives it `capacity`, keeping its buffer.
    pub fn reset(&mut self, capacity: i64) {
        self.capacity = capacity;
        self.steps.clear();
    }

    /// Returns how many units of the resource exist.
    pub fn capacity(&self) -> i64 {
        self.capacity
    }

    /// Returns the load at `time`.
    pub fn load_at(&self, time: i64) -> i64 {
        let started = self.steps.partition_point(|step| step.time <= time);
        started.checked_sub(1).map_or(0, |index| self.steps[index].load)
    }

    /// Places an activity that holds `demand` units from `start` for
    /// `duration`. An activity of duration zero holds nothing.
    /// Panics if an accumulated load exceeds the range of `i64`.
    pub fn add(&mut self, start: i64, duration: i64, demand: i64) {
        if duration == 0 || demand == 0 {
            return;
        }
        let first = self.insert_step(start);
        let finish = self.insert_step(start + duration);
        for step in &mut self.steps[first..finish] {
            step.load = step.load.checked_add(demand).expect("the load must fit in i64");
        }
    }

    /// Returns the earliest start from `from` on at which an activity of
    /// `duration` and `demand` keeps the load within the capacity throughout,
    /// or `None` if `demand` is above the capacity. An activity of duration
    /// zero or demand zero fits at `from`.
    ///
    /// The search runs over the steps from `from` on, so it takes time linear
    /// in their number.
    pub fn earliest_fit(&self, from: i64, duration: i64, demand: i64) -> Option<i64> {
        if demand > self.capacity {
            return None;
        }
        if duration == 0 || demand == 0 {
            return Some(from);
        }
        let mut start = from;
        // The step in force at `from`, or the first step if `from` comes before it.
        let first = self.steps.partition_point(|step| step.time <= from).saturating_sub(1);
        for (index, step) in self.steps.iter().enumerate().skip(first) {
            if step.time >= start + duration {
                break;
            }
            if step.load > self.capacity - demand {
                // The last step has load zero, so an overloaded step has a next one.
                start = self.steps[index + 1].time;
            }
        }
        Some(start)
    }

    /// Returns whether an activity of `duration` and `demand` that starts at
    /// `start` keeps the load within the capacity throughout. An activity of
    /// duration zero or demand zero fits wherever its demand is within the
    /// capacity.
    ///
    /// The check runs over the steps from `start` to the activity's finish, so
    /// it takes time linear in their number.
    pub fn fits(&self, start: i64, duration: i64, demand: i64) -> bool {
        if demand > self.capacity {
            return false;
        }
        if duration == 0 || demand == 0 {
            return true;
        }
        let first = self.steps.partition_point(|step| step.time <= start).saturating_sub(1);
        self.steps[first..]
            .iter()
            .take_while(|step| step.time < start + duration)
            .all(|step| step.load <= self.capacity - demand)
    }

    /// Returns the index of the step at `time`, inserting one with the load in
    /// force there if the load does not already change at `time`.
    fn insert_step(&mut self, time: i64) -> usize {
        let index = self.steps.partition_point(|step| step.time < time);
        if self.steps.get(index).is_some_and(|step| step.time == time) {
            return index;
        }
        let load = index.checked_sub(1).map_or(0, |before| self.steps[before].load);
        self.steps.insert(index, Step { time, load });
        index
    }
}
