//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_shop_scheduling::runner::BruteForce;
//!
//! let record = campion_runner::run(&BruteForce, Path::new("instance.shop"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read Taillard's layouts when the file's extension is
//! `.taillard`, the OR-Library and JSPLIB job-shop layout when it is
//! `.jobshop`, and Campion's native shop format otherwise. They read one
//! instance, and a file with several is an error. Times are `i64`, so results
//! are exact.
//!
//! An adapter records the makespan as its cost and the selection as its
//! [`SelectionCertificate`], which fixes the semi-active schedule.
//!
//! [`BruteForce`] honours [`Limits`] and counts each complete acyclic
//! selection it evaluates as a node. An instance with too many selections to
//! enumerate is an error, which the runner reports as a failed solve.
//!
//! [`Johnson`] runs to completion, visits no nodes and always proves its
//! schedule optimal: a time limit does not stop it, and the runner refuses a
//! node limit. An instance outside F2‖Cmax is a
//! [`ClassError`](crate::ClassError), which the runner reports as a failed
//! solve.
//!
//! [`Neh`] runs to completion and visits no nodes in the same way. Its
//! schedule is optimal when its makespan equals [`makespan_lower_bound`],
//! and feasible with that bound otherwise. An instance other than a flow shop
//! is a [`ClassError`](crate::ClassError).
//!
//! [`GifflerThompson`] runs to completion under its dispatching rule, which
//! its configuration records as `rule`, and visits no nodes: a time limit does
//! not stop it, and the runner refuses a node limit. It reports its schedule
//! as feasible with its lower bound, or optimal when the makespan meets the
//! bound. An open shop is a [`ClassError`](crate::ClassError).
//!
//! [`ShiftingBottleneck`] honours [`Limits`] and counts each node of
//! Carlier's branch and bound as a node, over every one-machine solve. It
//! starts from Giffler and Thompson's schedule, so every limit leaves a
//! feasible schedule, and its run record gives the reason it stopped. An open
//! shop is a [`ClassError`](crate::ClassError).
//!
//! [`TabuSearch`] honours [`Limits`] and counts each tabu iteration as a
//! node. Its configuration records `tenure` and `max_iterations`, and the
//! record's `stop` says whether a limit or the search itself ended the run.
//! It reports its best schedule as [`GifflerThompson`] reports its own. An
//! open shop is a [`ClassError`](crate::ClassError).

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Bound, Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, Solved, SolverInfo};
use serde::Serialize;

use crate::formats::{jobshop, shop, taillard};
use crate::giffler_thompson::{self, Rule};
use crate::{
    Instance, OperationId, Selection, brute_force, johnson, makespan_lower_bound, neh, shifting_bottleneck, tabu_search,
};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "shop.brute_force",
    "shop.johnson",
    "shop.neh",
    "shop.giffler_thompson",
    "shop.shifting_bottleneck",
    "shop.tabu_search",
];

/// Runs [`brute_force::solve`] on shop files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("shop.brute_force")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the complete acyclic selections
    /// evaluated.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        let report = brute_force::solve(instance, limits)?;
        Ok(Report {
            outcome: report
                .outcome
                .map_assignment(|selection| SelectionCertificate::from(&selection)),
            statistics: report.statistics,
        })
    }
}

/// Runs [`johnson::solve`] on shop files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Johnson;

impl Adapter for Johnson {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("shop.johnson")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        let start = Instant::now();
        let schedule = johnson::solve(instance)?;
        let solution = Solution::new(SelectionCertificate::from(&schedule.selection), schedule.makespan)
            .expect("a makespan is finite");
        Ok(Report {
            outcome: Outcome::Optimal { solution, witness: () },
            statistics: Statistics {
                elapsed: start.elapsed(),
                ..Statistics::default()
            },
        })
    }
}

/// Runs [`neh::solve`] on shop files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Neh;

impl Adapter for Neh {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("shop.neh")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        let start = Instant::now();
        let schedule = neh::solve(instance)?;
        let bound = makespan_lower_bound(instance);
        let solution = Solution::new(SelectionCertificate::from(&schedule.selection), schedule.makespan)
            .expect("a makespan is finite");
        // A heuristic's schedule is proven optimal only when it meets a valid
        // lower bound.
        let outcome = if schedule.makespan == bound {
            Outcome::Optimal { solution, witness: () }
        } else {
            Outcome::Feasible {
                solution,
                bound: Some(Bound::from(bound)),
            }
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                elapsed: start.elapsed(),
                ..Statistics::default()
            },
        })
    }
}

/// Runs [`giffler_thompson::solve`] on shop files. Its id is the same for
/// every rule.
#[derive(Debug, Clone, Copy, Default)]
pub struct GifflerThompson {
    /// The dispatching rule, [`Rule::Mwkr`] by default.
    pub rule: Rule,
}

impl Adapter for GifflerThompson {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            configuration: BTreeMap::from([("rule".to_owned(), self.rule.name().to_owned())]),
            ..solver_info("shop.giffler_thompson")
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        let start = Instant::now();
        let schedule = giffler_thompson::solve(instance, self.rule)?;
        Ok(Report {
            outcome: schedule
                .into_outcome()
                .map_assignment(|selection| SelectionCertificate::from(&selection)),
            statistics: Statistics {
                elapsed: start.elapsed(),
                ..Statistics::default()
            },
        })
    }
}

/// Runs [`shifting_bottleneck::solve`] on shop files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShiftingBottleneck;

impl Adapter for ShiftingBottleneck {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("shop.shifting_bottleneck")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the nodes of Carlier's branch and
    /// bound over every one-machine solve.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        Ok(self.solve_recorded(instance, limits)?.report)
    }

    fn solve_recorded(
        &self,
        instance: &Instance,
        limits: Limits,
    ) -> Result<Solved<i64, SelectionCertificate>, FamilyError> {
        let run = shifting_bottleneck::solve(instance, limits)?;
        Ok(Solved {
            report: Report {
                outcome: run
                    .report
                    .outcome
                    .map_assignment(|selection| SelectionCertificate::from(&selection)),
                statistics: run.report.statistics,
            },
            trace: None,
            stop: Some(run.stop),
            evidence: None,
        })
    }
}

/// Runs [`tabu_search::solve`] on shop files.
#[derive(Debug, Clone, Copy, Default)]
pub struct TabuSearch {
    /// The search's settings, [`tabu_search::Options::default`] by default.
    pub options: tabu_search::Options,
}

impl Adapter for TabuSearch {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = SelectionCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let tabu_search::Options { tenure, max_iterations } = self.options;
        SolverInfo {
            configuration: BTreeMap::from([
                ("tenure".to_owned(), tenure.to_string()),
                ("max_iterations".to_owned(), max_iterations.to_string()),
            ]),
            ..solver_info("shop.tabu_search")
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        read_instance(format, bytes)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the tabu iterations.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, instance: &Instance, limits: Limits) -> Result<Report<i64, SelectionCertificate>, FamilyError> {
        Ok(self.solve_recorded(instance, limits)?.report)
    }

    fn solve_recorded(
        &self,
        instance: &Instance,
        limits: Limits,
    ) -> Result<Solved<i64, SelectionCertificate>, FamilyError> {
        let run = tabu_search::solve(instance, self.options, limits)?;
        Ok(Solved {
            report: Report {
                outcome: run
                    .report
                    .outcome
                    .map_assignment(|selection| SelectionCertificate::from(&selection)),
                statistics: run.report.statistics,
            },
            trace: None,
            stop: Some(run.stop),
            evidence: None,
        })
    }
}

/// A [`Selection`] in a run record, with operations as their ids.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SelectionCertificate {
    /// One order per machine, in machine id order.
    pub machine_orders: Vec<Vec<usize>>,
    /// In an open shop, one order per job, in job id order. It is left out of
    /// the record in a flow or job shop, where the routes fix the job orders.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub job_orders: Option<Vec<Vec<usize>>>,
}

impl From<&Selection> for SelectionCertificate {
    fn from(selection: &Selection) -> Self {
        let ids = |orders: &Vec<Vec<OperationId>>| -> Vec<Vec<usize>> {
            orders
                .iter()
                .map(|order| order.iter().map(|operation| operation.index()).collect())
                .collect()
        };
        Self {
            machine_orders: ids(&selection.machine_orders),
            job_orders: selection.job_orders.as_ref().map(ids),
        }
    }
}

fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Reads one instance: a Taillard file when the format is `taillard`, a
/// job-shop file when it is `jobshop`, and a native shop file otherwise.
fn read_instance(format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
    match format {
        "taillard" => Ok(taillard::read(bytes)?),
        "jobshop" => Ok(jobshop::read(bytes)?),
        _ => Ok(shop::read(bytes)?),
    }
}
