//! Seeded project generators, shared by tests and benchmarks.
//!
//! [`precedence_only`] draws an acyclic network of minimum lags of either
//! sign, [`maximum_lags`] adds maximum lags to such a network so that the
//! project stays feasible, and [`resource_constrained`] draws a classical
//! RCPSP project, whose lags are all at least the duration of their first
//! activity. No generator sets a deadline.
//!
//! The same parameters and seed give the same project on every platform and in
//! every release, because the generators carry their own small random number
//! generator rather than depend on a library's stream.
//!
//! ```
//! use campion_project_scheduling::generators::{Network, precedence_only};
//!
//! let parameters = Network {
//!     activities: 8,
//!     max_duration: 5,
//!     arc_percent: 30,
//!     max_lag_offset: 2,
//! };
//! let project = precedence_only(&parameters, 42)?;
//! assert_eq!(project.activity_count(), 8);
//! assert_eq!(project, precedence_only(&parameters, 42)?);
//! # Ok::<(), campion_project_scheduling::BuildError>(())
//! ```

use crate::builder::{BuildError, ProjectBuilder};
use crate::model::{ActivityId, Precedence, Project};

/// The parameters of [`precedence_only`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    /// The number of activities.
    pub activities: usize,
    /// The longest duration. Each activity draws its duration from zero to this.
    pub max_duration: u32,
    /// The chance, in percent, that a pair of activities has an arc.
    pub arc_percent: u32,
    /// The largest distance of a lag from the duration of its first activity,
    /// in either direction.
    pub max_lag_offset: u32,
}

/// Generates a project of minimum lags without resources.
///
/// Each pair of activities i < j gets an arc from i to j with chance
/// `arc_percent`, whose lag is the duration of i plus an offset drawn between
/// `-max_lag_offset` and `max_lag_offset`. The arcs all run from lower to
/// higher ids, so the network has no cycle.
///
/// Returns the builder's error if the times are too large to add up safely.
pub fn precedence_only(parameters: &Network, seed: u64) -> Result<Project, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let mut builder = Project::builder();
    add_network(&mut builder, &mut random, parameters)?;
    builder.build()
}

/// The parameters of [`maximum_lags`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MaximumLags {
    /// The network of minimum lags.
    pub network: Network,
    /// The chance, in percent, that a pair of activities has a maximum lag.
    pub maximum_lag_percent: u32,
    /// The largest slack a maximum lag leaves in the earliest schedule.
    pub max_slack: u32,
}

/// Generates a project of minimum and maximum lags without resources.
///
/// It draws the network of [`precedence_only`] and its earliest starts S. Each
/// pair of activities i < j then gets a maximum lag from i to j with chance
/// `maximum_lag_percent`, of S_j - S_i plus a slack drawn from zero to
/// `max_slack`. The earliest starts meet every maximum lag, so the project is
/// always feasible, although its lags form cycles.
///
/// Returns the builder's error if the times are too large to add up safely.
pub fn maximum_lags(parameters: &MaximumLags, seed: u64) -> Result<Project, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let mut builder = Project::builder();
    let arcs = add_network(&mut builder, &mut random, &parameters.network)?;
    let starts = earliest_starts(parameters.network.activities, &arcs);
    for to in 0..starts.len() {
        for from in 0..to {
            if random.is_chosen(parameters.maximum_lag_percent) {
                let max_lag = starts[to] - starts[from] + random.up_to(parameters.max_slack);
                builder.add_maximum_lag(ActivityId(from), ActivityId(to), max_lag)?;
            }
        }
    }
    builder.build()
}

/// The parameters of [`resource_constrained`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceConstrained {
    /// The number of activities.
    pub activities: usize,
    /// The longest duration. Each activity draws its duration from zero to this.
    pub max_duration: u32,
    /// The chance, in percent, that a pair of activities has an arc.
    pub arc_percent: u32,
    /// The largest amount by which a lag exceeds the duration of its first
    /// activity.
    pub max_extra_lag: u32,
    /// The number of renewable resources.
    pub resources: usize,
    /// The largest capacity. Each resource draws its capacity from zero to this.
    pub max_capacity: u32,
    /// The chance, in percent, that an activity demands a resource.
    pub demand_percent: u32,
}

/// Generates a classical RCPSP project.
///
/// The arcs follow [`precedence_only`], except that each lag is the duration
/// of its first activity plus an extra drawn from zero to `max_extra_lag`, so
/// that no activity starts before its predecessors finish. Each activity
/// demands each resource with chance `demand_percent`, an amount from one to
/// the resource's capacity.
///
/// Returns the builder's error if the times are too large to add up safely.
pub fn resource_constrained(parameters: &ResourceConstrained, seed: u64) -> Result<Project, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let mut builder = Project::builder();
    add_activities_and_arcs(
        &mut builder,
        &mut random,
        parameters.activities,
        parameters.max_duration,
        parameters.arc_percent,
        |random| random.up_to(parameters.max_extra_lag),
    )?;

    let mut capacities = Vec::with_capacity(parameters.resources);
    for _ in 0..parameters.resources {
        let capacity = random.up_to(parameters.max_capacity);
        capacities.push((builder.add_resource(capacity)?, capacity));
    }
    for activity in (0..parameters.activities).map(ActivityId) {
        for &(resource, capacity) in &capacities {
            if capacity > 0 && random.is_chosen(parameters.demand_percent) {
                let demand = 1 + random.below(capacity as u64) as i64;
                builder.set_demand(activity, resource, demand)?;
            }
        }
    }
    builder.build()
}

/// Adds the activities and arcs of [`precedence_only`] and returns the arcs.
fn add_network(
    builder: &mut ProjectBuilder,
    random: &mut SplitMix64,
    parameters: &Network,
) -> Result<Vec<Precedence>, BuildError> {
    add_activities_and_arcs(
        builder,
        random,
        parameters.activities,
        parameters.max_duration,
        parameters.arc_percent,
        |random| random.magnitude_up_to(parameters.max_lag_offset),
    )
}

/// Adds `activities` activities with durations from zero to `max_duration`,
/// and with chance `arc_percent` an arc for each pair i < j whose lag is the
/// duration of i plus `draw_offset`. Returns the arcs in order of their `to`
/// activity, which lists every arc into an activity before any arc out of it.
fn add_activities_and_arcs(
    builder: &mut ProjectBuilder,
    random: &mut SplitMix64,
    activities: usize,
    max_duration: u32,
    arc_percent: u32,
    mut draw_offset: impl FnMut(&mut SplitMix64) -> i64,
) -> Result<Vec<Precedence>, BuildError> {
    let durations: Vec<i64> = (0..activities).map(|_| random.up_to(max_duration)).collect();
    for &duration in &durations {
        builder.add_activity(duration)?;
    }

    let mut arcs = Vec::new();
    for to in 0..durations.len() {
        for (from, &from_duration) in durations[..to].iter().enumerate() {
            if random.is_chosen(arc_percent) {
                let lag = from_duration + draw_offset(random);
                let arc = Precedence {
                    from: ActivityId(from),
                    to: ActivityId(to),
                    lag,
                };
                builder.add_precedence(arc.from, arc.to, arc.lag)?;
                arcs.push(arc);
            }
        }
    }
    Ok(arcs)
}

/// Returns the earliest starts of an acyclic network whose arcs come in the
/// order of [`add_activities_and_arcs`].
fn earliest_starts(activities: usize, arcs: &[Precedence]) -> Vec<i64> {
    let mut starts = vec![0; activities];
    for arc in arcs {
        starts[arc.to.0] = starts[arc.to.0].max(starts[arc.from.0] + arc.lag);
    }
    starts
}

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Returns a value below `bound`. The modulo bias is far too small to
    /// matter for the bounds that generators use.
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn is_chosen(&mut self, percent: u32) -> bool {
        self.below(100) < u64::from(percent)
    }

    /// Returns a value from zero to `max`.
    fn up_to(&mut self, max: u32) -> i64 {
        self.below(u64::from(max) + 1) as i64
    }

    /// Returns a value from `-max` to `max`.
    fn magnitude_up_to(&mut self, max: u32) -> i64 {
        let max = i64::from(max);
        self.below(2 * max as u64 + 1) as i64 - max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitmix64_matches_the_reference_stream() {
        let mut random = SplitMix64 { state: 1234567 };
        assert_eq!(random.next(), 6457827717110365317);
        assert_eq!(random.next(), 3203168211198807973);
    }
}
