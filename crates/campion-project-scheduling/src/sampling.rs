//! Seeded sampling over activity lists for the classical resource-constrained
//! project scheduling problem (RCPSP), PS|prec|Cmax: regret-based biased random
//! sampling with the serial scheme, after Kolisch, Serial and parallel
//! resource-constrained project scheduling methods revisited: Theory and
//! computation, EJOR 90 (1996), with each sampled schedule improved by double
//! justification.
//!
//! [`solve`] starts from the schedule of [`forward_backward::solve`]. It then
//! draws activity lists at random, biased by a priority [`Rule`], decodes each
//! with the [serial scheme](crate::serial_sgs), justifies each decoded
//! schedule as [`forward_backward`] does, and keeps the shortest schedule
//! found. Its schedule is never longer than the forward-backward schedule, and
//! the same seed and budget give the same report.
//!
//! ```
//! use campion_core::{Limits, SolutionChecker};
//! use campion_project_scheduling::{Project, forward_backward, sampling};
//!
//! let mut builder = Project::builder();
//! let crane = builder.add_resource(2)?;
//! let lift = builder.add_activity(1)?;
//! let place = builder.add_activity(1)?;
//! let weld = builder.add_activity(3)?;
//! builder.set_demand(lift, crane, 1)?;
//! builder.set_demand(place, crane, 2)?;
//! builder.set_demand(weld, crane, 1)?;
//! builder.add_precedence(lift, place, 1)?;
//! let project = builder.build()?;
//!
//! let options = sampling::Options { seed: 7, ..sampling::Options::default() };
//! let report = sampling::solve(&project, options, Limits::default())?;
//! let solution = report.outcome.solution().unwrap();
//! assert!(solution.cost() <= forward_backward::solve(&project)?.makespan);
//! assert_eq!(project.check(solution), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The biased rule
//!
//! Each list is built one position at a time from the eligible activities,
//! those whose predecessors are all listed. Under the rule, activity j has a
//! key v(j), smaller for a higher priority, as [`serial_sgs`] uses. Let worst
//! be the largest key among the eligible activities. Activity j is drawn with
//! probability proportional to its regret plus one, (worst − v(j)) + 1, so the
//! lowest-priority activity keeps a small chance. One draw is taken at every
//! position, even when one activity is eligible. Hartmann and Kolisch, EJOR
//! 127 (2000), section 2.2, give the regret form |v(j) − worst| + ε with
//! ε > 0, and report that Kolisch (1996) sampled with the serial scheme under
//! LFT, the default here. The constant ε = 1 and the exponent 1 on the weight
//! are Campion's choice; the values in Kolisch (1996) are unverified.
//!
//! # The budget
//!
//! The work unit is one serial decode: one sampled list, or one direction of a
//! double justification. The budget is the smaller of
//! [`Options::max_schedules`] and [`Limits::nodes`], and the report's node
//! count is the number of decodes made, never more than the budget. Before
//! each decode the search checks the budget and the time limit.
//!
//! The forward-backward start runs outside the budget, and a time limit does
//! not stop it. It makes the eight passes of [`multipass`](crate::multipass)
//! and then two decodes per justification round, of which there are at least
//! two. A budget of 0 returns the start's schedule. A budget of 1 decodes one
//! sampled list; 2 justifies it to the right as well, and the right step's
//! schedule, mirrored into forward time, is a candidate too.
//!
//! The search improves every sampled schedule, not only promising ones: each
//! round decodes a list and then justifies it until justification stops
//! shortening it, it reaches the lower bound, or the budget runs out.
//!
//! # Outcomes and errors
//!
//! The report draws the conclusions of [`Heuristic`](crate::Heuristic) from
//! max(LB0, LB1) of [`lower_bounds`](crate::lower_bounds). A bound above the
//! deadline makes the project infeasible before any decode, with 0 nodes. The
//! search stops as soon as its schedule meets the bound, which makes it
//! optimal. A schedule that misses the deadline leaves the outcome unknown, and
//! any other schedule is feasible, with the bound.
//!
//! [`solve`] accepts classical RCPSP only and returns the [`SgsError`] of
//! [`forward_backward::solve`].

use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Statistics};
use campion_random::SplitMix64;

use crate::cpm;
use crate::forward_backward::{self, Justifier};
use crate::heuristic::{BoundEvidence, bound_evidence, schedule_outcome};
use crate::model::{ActivityId, Project, Schedule};
use crate::serial_sgs::{self, Rule, SgsError, SgsSchedule, check_classical, priority};

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The rule that biases the choice among the eligible activities.
    pub rule: Rule,
    /// The most serial decodes the search makes, as [the module](self)
    /// counts them.
    pub max_schedules: u64,
    /// The seed of the random draws.
    pub seed: u64,
}

impl Default for Options {
    /// Uses the LFT rule, 1,000 decodes, the budget of Hartmann and Kolisch's
    /// comparison, and seed 0.
    fn default() -> Self {
        Self {
            rule: Rule::Lft,
            max_schedules: 1000,
            seed: 0,
        }
    }
}

/// Samples schedules of `project` from the forward-backward schedule on, as
/// [the module](self) describes, until the budget or the time limit runs out
/// or a schedule meets the lower bound.
///
/// # Errors
///
/// An [`SgsError`] if the project is not classical RCPSP, or if the critical
/// path method refuses it for a reason other than a deadline below the
/// duration.
pub fn solve(project: &Project, options: Options, limits: Limits) -> Result<Report<i64, Schedule>, SgsError> {
    let start = Instant::now();
    check_classical(project)?;
    let mut budget = Budget::new(options.max_schedules, limits, start);
    let bound = match bound_evidence(project)? {
        BoundEvidence::DeadlineInfeasible => return Ok(budget.report(Outcome::Infeasible)),
        BoundEvidence::Bound(bound) => bound,
    };
    let mut best = forward_backward::solve(project)?;
    let mut sampler = Sampler::new(project, options)?;
    let mut workspace = serial_sgs::Workspace::new();
    let mut justifier = Justifier::new(project);
    while best.makespan > bound && budget.try_count_decode() {
        workspace.decode(project, sampler.sample())?;
        if workspace.makespan() < best.makespan {
            best = SgsSchedule {
                starts: workspace.starts().to_vec(),
                makespan: workspace.makespan(),
            };
        }
        if best.makespan <= bound {
            break;
        }
        let improved = justifier.improve(workspace.starts(), bound, || budget.try_count_decode())?;
        if let Some(improved) = improved.filter(|improved| improved.makespan < best.makespan) {
            best = improved;
        }
    }
    Ok(budget.report(schedule_outcome(project, best, bound)))
}

/// The decodes a solve has made, against the smaller of its two caps on them,
/// and its time limit.
struct Budget {
    limits: Limits,
    statistics: Statistics,
    start: Instant,
}

impl Budget {
    fn new(max_schedules: u64, limits: Limits, start: Instant) -> Self {
        let cap = limits.nodes.map_or(max_schedules, |nodes| nodes.min(max_schedules));
        Self {
            limits: Limits {
                time: limits.time,
                nodes: Some(cap),
            },
            statistics: Statistics::default(),
            start,
        }
    }

    /// Counts one more decode and returns true, or returns false if the
    /// budget or the time limit is already reached.
    fn try_count_decode(&mut self) -> bool {
        self.statistics.elapsed = self.start.elapsed();
        if self.limits.is_reached_by(&self.statistics) {
            return false;
        }
        self.statistics.nodes += 1;
        true
    }

    /// Returns the report of `outcome`, with the decodes counted and the time
    /// since the solve started.
    fn report(mut self, outcome: Outcome<i64, Schedule>) -> Report<i64, Schedule> {
        self.statistics.elapsed = self.start.elapsed();
        Report {
            outcome,
            statistics: self.statistics,
        }
    }
}

/// Draws precedence-feasible activity lists by the biased rule of [the
/// module](self), reusing its buffers from list to list.
struct Sampler {
    /// Each activity's key under the rule, smaller for a higher priority.
    keys: Vec<i64>,
    successors: Vec<Vec<usize>>,
    predecessor_counts: Vec<usize>,
    unlisted_predecessors: Vec<usize>,
    /// The activities whose predecessors are all listed, in increasing id
    /// order.
    eligible: Vec<usize>,
    list: Vec<ActivityId>,
    random: SplitMix64,
}

impl Sampler {
    fn new(project: &Project, options: Options) -> Result<Self, SgsError> {
        let analysis = cpm::solve(project).map_err(SgsError::Cpm)?;
        let successors = priority::successor_lists(project);
        let mut predecessor_counts = vec![0; successors.len()];
        for &next in successors.iter().flatten() {
            predecessor_counts[next] += 1;
        }
        Ok(Self {
            keys: priority::priority_keys(project, options.rule, &analysis, &successors),
            successors,
            predecessor_counts,
            unlisted_predecessors: Vec::new(),
            eligible: Vec::new(),
            list: Vec::new(),
            random: SplitMix64::new(options.seed),
        })
    }

    /// Returns a new random list, in which every activity comes after its
    /// predecessors. The precedences form no cycle, which the critical path
    /// analysis in [`Sampler::new`] proved.
    fn sample(&mut self) -> &[ActivityId] {
        self.list.clear();
        self.unlisted_predecessors.clone_from(&self.predecessor_counts);
        self.eligible.clear();
        self.eligible
            .extend((0..self.keys.len()).filter(|&activity| self.predecessor_counts[activity] == 0));
        while !self.eligible.is_empty() {
            let position = self.biased_position();
            let activity = self.eligible.remove(position);
            self.list.push(ActivityId(activity));
            for &next in &self.successors[activity] {
                self.unlisted_predecessors[next] -= 1;
                if self.unlisted_predecessors[next] == 0 {
                    let position = self.eligible.partition_point(|&other| other < next);
                    self.eligible.insert(position, next);
                }
            }
        }
        &self.list
    }

    /// Draws a position in the eligible activities, each with probability
    /// proportional to its regret plus one. The weights are summed in `u128`,
    /// since n regrets of up to 2^64 each can pass `u64`.
    fn biased_position(&mut self) -> usize {
        let keys = &self.keys;
        let worst = self
            .eligible
            .iter()
            .map(|&activity| keys[activity])
            .max()
            .expect("an activity is eligible");
        let weight = |activity: usize| i128::from(worst).abs_diff(i128::from(keys[activity])) + 1;
        let total: u128 = self.eligible.iter().map(|&activity| weight(activity)).sum();
        let mut draw = draw_below(&mut self.random, total);
        for (position, &activity) in self.eligible.iter().enumerate() {
            let activity_weight = weight(activity);
            if draw < activity_weight {
                return position;
            }
            draw -= activity_weight;
        }
        unreachable!("the draw is below the sum of the weights")
    }
}

/// Returns a value below `bound`, which must not be zero, without bias:
/// [`SplitMix64::below`] when `bound` fits in `u64`, and otherwise a draw of
/// two numbers of the stream, rejected under 2^128 mod `bound`.
fn draw_below(random: &mut SplitMix64, bound: u128) -> u128 {
    if let Ok(bound) = u64::try_from(bound) {
        return u128::from(random.below(bound));
    }
    let first_accepted = bound.wrapping_neg() % bound;
    loop {
        let draw = (u128::from(random.next_u64()) << 64) | u128::from(random.next_u64());
        if draw >= first_accepted {
            return draw % bound;
        }
    }
}
