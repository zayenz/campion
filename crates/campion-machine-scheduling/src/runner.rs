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

use std::collections::BTreeMap;

use campion_core::{Limits, Outcome, Report, Solution};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

use crate::formats::machine;
use crate::{Instance, Schedule, brute_force};

/// Runs [`brute_force::solve`] on native machine-scheduling files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<Placement>;

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "machine.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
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

/// Where and when a job of a non-preemptive schedule runs, in a run record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Placement {
    /// The machine, counting from zero.
    pub machine: usize,
    /// The job's start.
    pub start: i64,
}

/// Replaces the schedule of the outcome's solution, which has one piece per
/// job in job order, by its placements.
fn placements_outcome(outcome: Outcome<i64, Schedule>) -> Outcome<i64, Vec<Placement>> {
    let with_placements = |solution: Solution<i64, Schedule>| {
        let placements = solution
            .assignment()
            .iter()
            .map(|piece| Placement {
                machine: piece.machine.index(),
                start: piece.start,
            })
            .collect();
        Solution::new(placements, solution.cost()).expect("the cost was finite already")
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
