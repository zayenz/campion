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
//! [`Smith`], [`Edd`], [`MooreHodgson`], [`LawlerMoore`] and [`Lawler`] ignore
//! [`Limits`], visit no nodes and always prove their schedule optimal. An
//! instance outside a rule's class is a [`ClassError`](crate::ClassError),
//! and one whose table is too large for [`LawlerMoore`] a
//! [`LawlerMooreError`](lawler_moore::LawlerMooreError). The runner reports
//! either as a failed solve.

use std::collections::BTreeMap;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

use crate::formats::machine;
use crate::{Instance, Schedule, Sequence, brute_force, edd, lawler, lawler_moore, moore_hodgson, smith};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "machine.brute_force",
    "machine.smith",
    "machine.edd",
    "machine.moore_hodgson",
    "machine.lawler_moore",
    "machine.lawler",
];

/// Runs [`brute_force::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;

    fn solver(&self) -> SolverInfo {
        solver_info("machine.brute_force")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        Ok(machine::read(bytes)?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, Vec<Placement>>, FamilyError> {
        let report = brute_force::solve(instance, limits)?;
        Ok(Report {
            outcome: placements_outcome(report.outcome),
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
    let start = Instant::now();
    let sequence = rule(instance)?;
    let solution = Solution::new(placements(&sequence.schedule), sequence.value).expect("the cost is finite");
    Ok(Report {
        outcome: Outcome::Optimal(solution),
        statistics: Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        },
    })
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

/// Replaces the schedule of the outcome's solution, which has one piece per
/// job in job order, by its placements.
fn placements_outcome(outcome: Outcome<i64, Schedule>) -> Outcome<i64, Vec<Placement>> {
    let with_placements = |solution: Solution<i64, Schedule>| {
        Solution::new(placements(solution.assignment()), solution.cost()).expect("the cost was finite already")
    };
    match outcome {
        Outcome::Optimal(solution) => Outcome::Optimal(with_placements(solution)),
        Outcome::Feasible { solution, lower_bound } => Outcome::Feasible {
            solution: with_placements(solution),
            lower_bound,
        },
        Outcome::Infeasible => Outcome::Infeasible,
        Outcome::Unknown { lower_bound } => Outcome::Unknown { lower_bound },
    }
}
