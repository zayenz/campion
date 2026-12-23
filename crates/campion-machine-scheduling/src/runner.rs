//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_machine_scheduling::runner::BruteForce;
//!
//! let record = campion_runner::run(&BruteForce, Path::new("instance.machine"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read Campion's native machine-scheduling format, whatever the
//! file's extension. The runner still needs an extension to exist, so
//! generated instances use `.machine`. Times and costs are `i64`, so results
//! are exact.
//!
//! An adapter records the objective value as its cost, and as its certificate
//! one [`Placement`] per job, in job order: the machine that runs the job and
//! when it starts. The job completes after its duration on that machine, so
//! the certificate fixes the schedule.
//!
//! [`BruteForce`] honours [`Limits`] and counts each complete schedule it
//! tries as a node. A preemptive instance, and one with too many schedules to
//! enumerate, are errors, which the runner reports as failed solves.
//!
//! The rules run to completion and visit no nodes: a time limit does not stop
//! them, and the runner refuses a node limit. [`Smith`], [`Edd`],
//! [`MooreHodgson`], [`LawlerMoore`], [`Lawler`], [`McNaughton`] and [`Spt`]
//! always prove their schedule optimal. The heuristics [`List`] and [`Lpt`]
//! report their schedule as feasible, with the lower bound
//! max(p_max, ⌈Σp / m⌉). An instance outside a rule's class is a
//! [`ClassError`], and one whose table is too large for
//! [`LawlerMoore`] a [`LawlerMooreError`](lawler_moore::LawlerMooreError). The
//! runner reports either as a failed solve.
//!
//! [`McNaughton`] preempts, so its certificate is one [`Stretch`] per piece,
//! ordered by job, then start, in place of the placements.
//!
//! [`Jps`] also runs to completion, visits no nodes and always proves its
//! schedule optimal. Its certificate is one [`Stretch`] per piece, in time
//! order, and its witness the ids of the jobs in its set Ω, in increasing
//! order, whose bound min r(Ω) + p(Ω) − max d(Ω) equals the maximum lateness.
//! An instance outside its class is a [`ClassError`], which the runner reports
//! as a failed solve.
//!
//! [`Carlier`] honours [`Limits`] and counts each node of its branch and bound
//! that it evaluates. It proves its schedule optimal unless the limits stop
//! the search, when it reports the best schedule as feasible with a lower
//! bound below its maximum lateness. The root, which holds Schrage's
//! schedule, is always evaluated, so a zero node budget reports one node and
//! that schedule. An instance outside its class, or with
//! times too large for its search, is a
//! [`SolveError`](carlier::SolveError), which the runner reports as a failed
//! solve.
//!
//! [`SubsetDp`] honours [`Limits`] and counts each subset of jobs that it
//! evaluates as a node. It proves its schedule optimal unless the limits stop
//! it, when the outcome is unknown and the run record's status `unknown`. An
//! instance outside its class, or whose table would take more than
//! [`MAX_TABLE_BYTES`](subset_dp::MAX_TABLE_BYTES), is a
//! [`SubsetDpError`](subset_dp::SubsetDpError), which the runner reports as a
//! failed solve rather than a record, so a refusal cannot be mistaken for a
//! solve that the limits stopped.
//!
//! [`Assignment`] also runs to completion and visits no nodes. It proves its
//! schedule optimal with [`SlotPotentials`] as the run record's witness. An
//! instance outside its class, or too large or with costs too large for its
//! assignment, is an [`AssignmentError`](assignment::AssignmentError), which
//! the runner reports as a failed solve.
//!
//! [`ActivitySelection`] and [`WeightedIntervals`] read Campion's native
//! fixed-interval format instead, whatever the file's extension, and
//! generated instances use `.intervals`. They maximise, run to completion,
//! visit no nodes and always prove their selection optimal. Each records the
//! selection's total weight as its cost, and as its certificate the selected
//! interval ids in increasing order of end. [`ActivitySelection`] records its
//! stabbing points as the run record's witness, in the same order, and
//! [`WeightedIntervals`] its [`WeightedPoint`]s in increasing order of time.
//! [`ActivitySelection`] reports an instance with a weight other than 1 as a
//! [`NonUnitWeight`](activity_selection::NonUnitWeight), which the runner
//! reports as a failed solve.
//!
//! [`IntervalPartitioning`] reads the same format, minimises, runs to
//! completion, visits no nodes and always proves its partition optimal. It
//! records the number of machines as its cost, as its certificate the machine
//! of each interval in interval id order, and as its witness a time that lies
//! in as many intervals as there are machines, or `null` without intervals.

use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Bound, Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

use crate::formats::{intervals, machine};
use crate::intervals::{IntervalId, IntervalInstance, WeightedPoint};
use crate::{
    Approximation, ClassError, Instance, Schedule, Sequence, activity_selection, assignment, brute_force, carlier, edd,
    interval_partitioning, jps, lawler, lawler_moore, list, lpt, mcnaughton, moore_hodgson, smith, spt, subset_dp,
    weighted_intervals,
};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "machine.brute_force",
    "machine.smith",
    "machine.edd",
    "machine.moore_hodgson",
    "machine.lawler_moore",
    "machine.lawler",
    "machine.mcnaughton",
    "machine.jps",
    "machine.carlier",
    "machine.subset_dp",
    "machine.list",
    "machine.lpt",
    "machine.spt",
    "machine.assignment",
    "machine.activity_selection",
    "machine.weighted_intervals",
    "machine.interval_partitioning",
];

/// Runs [`brute_force::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.brute_force")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the complete schedules tried.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        let report = brute_force::solve(instance, limits)?;
        Ok(Report {
            // Brute force's schedule has one piece per job, in job order.
            outcome: report.outcome.map_assignment(|schedule| placements(&schedule)),
            statistics: report.statistics,
        })
    }
}

/// Runs [`smith::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Smith;

impl Adapter for Smith {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.smith")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(optimal_report(smith::solve, instance)?)
    }
}

/// Runs [`edd::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Edd;

impl Adapter for Edd {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.edd")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(optimal_report(edd::solve, instance)?)
    }
}

/// Runs [`moore_hodgson::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MooreHodgson;

impl Adapter for MooreHodgson {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.moore_hodgson")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(optimal_report(moore_hodgson::solve, instance)?)
    }
}

/// Runs [`lawler_moore::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct LawlerMoore;

impl Adapter for LawlerMoore {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.lawler_moore")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(optimal_report(lawler_moore::solve, instance)?)
    }
}

/// Runs [`lawler::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lawler;

impl Adapter for Lawler {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.lawler")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(optimal_report(lawler::solve, instance)?)
    }
}

/// Runs [`mcnaughton::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct McNaughton;

impl Adapter for McNaughton {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Stretch>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.mcnaughton")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Stretch>>, FamilyError> {
        Ok(timed_report(mcnaughton::solve, instance, |result| {
            optimal(stretches(&result.schedule), result.value)
        })?)
    }
}

/// Runs [`jps::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Jps;

impl Adapter for Jps {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Stretch>;
    type Witness = Vec<usize>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.jps")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &Instance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<Stretch>, Vec<usize>>, FamilyError> {
        Ok(timed_report(jps::solve, instance, |result| Outcome::Optimal {
            solution: Solution::new(stretches(&result.schedule), result.value).expect("the cost is finite"),
            witness: result.witness.iter().map(|job| job.index()).collect(),
        })?)
    }
}

/// Runs [`carlier::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Carlier;

impl Adapter for Carlier {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.carlier")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the evaluated nodes of the branch and bound;
    /// the root is always evaluated.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        let report = carlier::solve(instance, limits)?;
        Ok(Report {
            // Carlier's schedule has one piece per job, in job order.
            outcome: report.outcome.map_assignment(|schedule| placements(&schedule)),
            statistics: report.statistics,
        })
    }
}

/// Runs [`subset_dp::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct SubsetDp;

impl Adapter for SubsetDp {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.subset_dp")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the subsets of jobs evaluated.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        let report = subset_dp::solve(instance, limits)?;
        Ok(Report {
            // The program's schedule has one piece per job, in job order.
            outcome: report.outcome.map_assignment(|schedule| placements(&schedule)),
            statistics: report.statistics,
        })
    }
}

/// Runs [`list::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct List;

impl Adapter for List {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.list")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(approximate_report(list::solve, instance)?)
    }
}

/// Runs [`lpt::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Lpt;

impl Adapter for Lpt {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.lpt")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(approximate_report(lpt::solve, instance)?)
    }
}

/// Runs [`spt::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Spt;

impl Adapter for Spt {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.spt")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        Ok(timed_report(spt::solve, instance, |result| {
            optimal(placements(&result.schedule), result.value)
        })?)
    }
}

/// Runs [`assignment::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Assignment;

impl Adapter for Assignment {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;
    type Witness = SlotPotentials;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.assignment")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &Instance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<Placement>, SlotPotentials>, FamilyError> {
        Ok(timed_report(assignment::solve, instance, |result| Outcome::Optimal {
            solution: Solution::new(placements(&result.schedule), result.value).expect("the cost is finite"),
            witness: SlotPotentials {
                jobs: result.certificate.row_potentials,
                slots: result.certificate.column_potentials,
            },
        })?)
    }
}

/// Runs [`activity_selection::solve`] on native fixed-interval files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ActivitySelection;

impl Adapter for ActivitySelection {
    type Instance = IntervalInstance;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Vec<i64>;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.activity_selection")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<IntervalInstance, FamilyError> {
        Ok(intervals::read(bytes)?)
    }

    fn digits(&self, _instance: &IntervalInstance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &IntervalInstance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<usize>, Vec<i64>>, FamilyError> {
        Ok(timed_report(activity_selection::solve, instance, |selection| {
            let count = i64::try_from(selection.intervals.len()).expect("a count of intervals fits in an i64");
            Outcome::Optimal {
                solution: Solution::new(indices(&selection.intervals), count).expect("the cost is finite"),
                witness: selection.points,
            }
        })?)
    }
}

/// Runs [`weighted_intervals::solve`] on native fixed-interval files.
#[derive(Debug, Clone, Copy, Default)]
pub struct WeightedIntervals;

impl Adapter for WeightedIntervals {
    type Instance = IntervalInstance;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Vec<WeightedPoint>;

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.weighted_intervals")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<IntervalInstance, FamilyError> {
        Ok(intervals::read(bytes)?)
    }

    fn digits(&self, _instance: &IntervalInstance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &IntervalInstance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<usize>, Vec<WeightedPoint>>, FamilyError> {
        let solve = |instance: &IntervalInstance| {
            let selection = weighted_intervals::solve(instance);
            if selection.value == i64::MAX {
                return Err(FamilyError::from(
                    "the selected weight equals i64::MAX, reserved for infinity",
                ));
            }
            Ok(selection)
        };
        timed_report(solve, instance, |selection| Outcome::Optimal {
            solution: Solution::new(indices(&selection.intervals), selection.value).expect("the cost is finite"),
            witness: selection.points,
        })
    }
}

/// Runs [`interval_partitioning::solve`] on native fixed-interval files.
#[derive(Debug, Clone, Copy, Default)]
pub struct IntervalPartitioning;

impl Adapter for IntervalPartitioning {
    type Instance = IntervalInstance;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<i64>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("machine.interval_partitioning")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<IntervalInstance, FamilyError> {
        Ok(intervals::read(bytes)?)
    }

    fn digits(&self, _instance: &IntervalInstance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &IntervalInstance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<usize>, Option<i64>>, FamilyError> {
        let infallible = |instance: &IntervalInstance| Ok::<_, FamilyError>(interval_partitioning::solve(instance));
        timed_report(infallible, instance, |partition| {
            let count = i64::try_from(partition.machine_count).expect("a count of machines fits in an i64");
            let machines = partition.machines.iter().map(|machine| machine.index()).collect();
            Outcome::Optimal {
                solution: Solution::new(machines, count).expect("the cost is finite"),
                witness: partition.point,
            }
        })
    }
}

/// The potentials of [`Assignment`]'s job-to-slot assignment, in a run record,
/// which prove it optimal. The slots are numbered as
/// [`assignment::slot_costs`] numbers them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SlotPotentials {
    /// One potential per job, in job order.
    pub jobs: Vec<i64>,
    /// One potential per slot.
    pub slots: Vec<i64>,
}

/// Where and when a job of a non-preemptive schedule runs, in a run record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Placement {
    /// The machine, counting from zero.
    pub machine: usize,
    /// The job's start.
    pub start: i64,
}

/// Shows the placement as `start@machine`, for example `4@0`.
impl Display for Placement {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}@{}", self.start, self.machine)
    }
}

/// A stretch of time in which a machine works on a job of a preemptive
/// schedule, in a run record: the half-open interval [start, end).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Stretch {
    /// The job, counting from zero.
    pub job: usize,
    /// The machine, counting from zero.
    pub machine: usize,
    pub start: i64,
    pub end: i64,
}

/// Shows the stretch as `job:start-end@machine`, for example `1:3-4@0`.
impl Display for Stretch {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}:{}-{}@{}", self.job, self.start, self.end, self.machine)
    }
}

/// Describes the solver `id`, which has no configuration or seed.
fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Runs a sequencing rule, which proves its schedule optimal, and times it.
fn optimal_report<E>(
    rule: fn(&Instance) -> Result<Sequence, E>,
    instance: &Instance,
) -> Result<Report<i64, Vec<Placement>>, E> {
    timed_report(rule, instance, |sequence| {
        optimal(placements(&sequence.schedule), sequence.value)
    })
}

/// Runs a heuristic and times it. Its schedule is feasible, with its lower
/// bound.
fn approximate_report(
    rule: fn(&Instance) -> Result<Approximation, ClassError>,
    instance: &Instance,
) -> Result<Report<i64, Vec<Placement>>, ClassError> {
    timed_report(rule, instance, |approximation| Outcome::Feasible {
        solution: Solution::new(placements(&approximation.schedule), approximation.value).expect("the cost is finite"),
        bound: Some(Bound::from(approximation.lower_bound)),
    })
}

/// Runs `rule`, times it, and turns its result into an outcome with
/// `outcome`.
fn timed_report<I, T, A, W, E>(
    rule: impl FnOnce(&I) -> Result<T, E>,
    instance: &I,
    outcome: impl FnOnce(T) -> Outcome<i64, A, W>,
) -> Result<Report<i64, A, W>, E> {
    let start = Instant::now();
    let result = rule(instance)?;
    Ok(Report {
        outcome: outcome(result),
        statistics: Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        },
    })
}

/// Returns the outcome that proves `assignment` of cost `value` optimal.
fn optimal<A>(assignment: A, value: i64) -> Outcome<i64, A> {
    Outcome::Optimal {
        solution: Solution::new(assignment, value).expect("the cost is finite"),
        witness: (),
    }
}

/// Returns the placements of a schedule that has one piece per job, in job
/// order.
fn placements(schedule: &Schedule) -> Vec<Placement> {
    schedule
        .iter()
        .map(|piece| Placement {
            machine: piece.machine.index(),
            start: piece.start,
        })
        .collect()
}

/// Returns the positions of the intervals, in the given order.
fn indices(intervals: &[IntervalId]) -> Vec<usize> {
    intervals.iter().map(|interval| interval.index()).collect()
}

/// Returns one stretch per piece of a schedule, in schedule order.
fn stretches(schedule: &Schedule) -> Vec<Stretch> {
    schedule
        .iter()
        .map(|piece| Stretch {
            job: piece.job.index(),
            machine: piece.machine.index(),
            start: piece.start,
            end: piece.end,
        })
        .collect()
}
