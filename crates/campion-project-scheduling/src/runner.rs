//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_project_scheduling::runner::Cpm;
//!
//! let record = campion_runner::run(&Cpm, Path::new("instance.project"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! [`Cpm`] reads Campion's native project format, whatever the file's
//! extension. [`Stn`] reads RCPSP/max files in the ProGen/max layout when the
//! extension is `.sch`, and the native format otherwise. The runner still
//! needs an extension to exist, so generated instances use `.project`. Times
//! are `i64`, so results are exact.
//!
//! [`Cpm`] records the project duration as its cost and the earliest starts,
//! in activity order, as its certificate. They meet every lag and the deadline,
//! but not the resources, which the critical path method ignores. The run
//! record has no place for the latest starts, the slacks or the critical path.
//! A deadline below the duration makes the project infeasible. A cyclic lag
//! network, or times beyond the range of the search, are errors, which the
//! runner reports as failed solves.
//!
//! [`Stn`] records the sum of the earliest starts as its cost, a summary, so its
//! record is feasible without a bound, and an [`StnCertificate`] of the earliest starts, with the minimal network when
//! `minimal_network` is set. The earliest starts meet every lag and the
//! deadline, but not the resources. Its id is the same in both modes, and the
//! record's solver configuration holds `minimal_network`, `true` or `false`.
//! A cycle of lags with a positive total, or a deadline below the earliest
//! duration, makes the project infeasible, and the run record has no place for
//! the cycle, which the library returns. Times beyond the range of the searches
//! and a start sum that overflows are errors.
//!
//! [`SerialSgs`] reads PSPLIB single-mode files when the extension is `.sm`,
//! and the native format otherwise. It records the makespan of the serial
//! scheme's schedule under its priority rule as its cost, and the starts, in
//! activity order, as its certificate. A schedule meeting max(LB0, LB1) of
//! [`lower_bounds`] is optimal. A deadline below that bound proves infeasibility.
//! Otherwise a schedule within the deadline is feasible and a missed deadline
//! leaves the outcome unknown. The configuration records the rule, such as
//! `lft`. A project that is not classical RCPSP, a cycle of
//! precedences and times beyond the range of the critical path method are
//! errors.
//!
//! [`ParallelSgs`] does the same with the parallel scheme, [`Multipass`]
//! with the best schedule of [`multipass::solve`], and [`ForwardBackward`]
//! with that schedule improved by [`forward_backward::solve`]. Multipass and
//! forward-backward have no configuration, and the run record has no place for
//! the scheme and rule of multipass's best pass, which the library returns.
//!
//! [`Sampling`] reads the same formats as [`SerialSgs`] and records the
//! makespan of [`sampling::solve`] as its cost, with the same evidence. Its
//! configuration records the rule and `max_schedules`, and the record's seed
//! the seed. It counts each serial decode as a search node, and a node limit
//! caps the decodes, as `max_schedules` does. A time limit stops the sampling,
//! and the schedule found by then is reported as usual.
//!
//! [`BruteForce`] reads the same formats as [`SerialSgs`], and records the
//! least makespan of [`brute_force::solve`] as its cost and the starts, in
//! activity order, as its certificate. It honours [`Limits`], counts each activity list it decodes
//! as a search node, and reports a schedule found before a limit stopped it as
//! feasible. A deadline below the least makespan makes the project infeasible.
//! A project above the oracle's size, one that is not classical RCPSP, a cycle
//! of precedences and times beyond the range of the critical path method are
//! errors.
//!
//! The other algorithms run to completion and count no work, so
//! `statistics.nodes` is zero: a time limit does not stop them, and the runner
//! refuses a node limit.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};
use serde::Serialize;

use crate::brute_force;
use crate::cpm::{self, CpmError};
use crate::formats::{project, psplib, rcpsp_max};
use crate::sampling;
use crate::serial_sgs::Rule;
use crate::stn::{self, Consistency, MinimalNetwork, Options, StnError};
use crate::{Heuristic, Project};
#[cfg(doc)]
use crate::{forward_backward, lower_bounds, multipass, parallel_sgs, serial_sgs};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "project.cpm",
    "project.stn",
    "project.serial_sgs",
    "project.parallel_sgs",
    "project.multipass",
    "project.forward_backward",
    "project.sampling",
    "project.brute_force",
];

/// Runs [`cpm::solve`] on native project files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Cpm;

impl Adapter for Cpm {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.cpm".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        Ok(project::read(bytes)?)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let outcome = match cpm::solve(project) {
            Ok(analysis) => Outcome::Optimal {
                solution: Solution::new(analysis.earliest_starts, analysis.duration)
                    .expect("a project duration is finite"),
                witness: (),
            },
            Err(CpmError::DeadlineBelowDuration { .. }) => Outcome::Infeasible,
            Err(error) => return Err(error.into()),
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Runs [`stn::solve`] on native project and RCPSP/max files. Its id is the
/// same with and without the minimal network.
#[derive(Debug, Clone, Copy, Default)]
pub struct Stn {
    /// Whether to find the minimal network too. The default is not to.
    pub minimal_network: bool,
}

/// The certificate of [`Stn`] in a run record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StnCertificate {
    /// Each activity's earliest start, in activity order.
    pub earliest_starts: Vec<i64>,
    /// The minimal network's lags, one row per activity: the lag from activity
    /// i to activity j is entry j of row i, or `None` if no path of lags joins
    /// them. It is left out of the record when it was not asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub minimal_network: Option<Vec<Vec<Option<i64>>>>,
}

impl Adapter for Stn {
    type Instance = Project;
    type Cost = i64;
    type Assignment = StnCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.stn".to_owned(),
            configuration: BTreeMap::from([("minimal_network".to_owned(), self.minimal_network.to_string())]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        match format {
            "sch" => Ok(rcpsp_max::read(bytes)?),
            _ => Ok(project::read(bytes)?),
        }
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, StnCertificate>, FamilyError> {
        let start = Instant::now();
        let options = Options {
            minimal_network: self.minimal_network,
        };
        let outcome = match stn::solve(project, options) {
            Ok(Consistency::Consistent(analysis)) => {
                let certificate = StnCertificate {
                    minimal_network: analysis
                        .minimal_network
                        .map(|network| network_rows(&network, project.activity_count())),
                    earliest_starts: analysis.earliest_starts,
                };
                Outcome::Optimal {
                    solution: Solution::new(certificate, analysis.start_sum).expect("a start sum is finite"),
                    witness: (),
                }
            }
            Ok(Consistency::Inconsistent { .. }) | Err(StnError::DeadlineBelowDuration { .. }) => Outcome::Infeasible,
            Err(error) => return Err(error.into()),
        };
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Runs [`serial_sgs::solve`] on native project and PSPLIB `.sm` files. Its id
/// is the same for every rule.
#[derive(Debug, Clone, Copy)]
pub struct SerialSgs {
    /// The priority rule that orders the activities.
    pub rule: Rule,
}

impl Default for SerialSgs {
    /// Uses the latest finish time rule.
    fn default() -> Self {
        Self { rule: Rule::Lft }
    }
}

impl Adapter for SerialSgs {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.serial_sgs".to_owned(),
            configuration: BTreeMap::from([("rule".to_owned(), self.rule.name().to_owned())]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(Heuristic::Serial(self.rule).solve(project)?)
    }
}

/// Runs [`parallel_sgs::solve`] on native project and PSPLIB `.sm` files. Its
/// id is the same for every rule.
#[derive(Debug, Clone, Copy)]
pub struct ParallelSgs {
    /// The priority rule that orders the activities.
    pub rule: Rule,
}

impl Default for ParallelSgs {
    /// Uses the latest finish time rule.
    fn default() -> Self {
        Self { rule: Rule::Lft }
    }
}

impl Adapter for ParallelSgs {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.parallel_sgs".to_owned(),
            configuration: BTreeMap::from([("rule".to_owned(), self.rule.name().to_owned())]),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(Heuristic::Parallel(self.rule).solve(project)?)
    }
}

/// Runs [`multipass::solve`] on native project and PSPLIB `.sm` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Multipass;

impl Adapter for Multipass {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.multipass".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(Heuristic::Multipass.solve(project)?)
    }
}

/// Runs [`forward_backward::solve`] on native project and PSPLIB `.sm` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ForwardBackward;

impl Adapter for ForwardBackward {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.forward_backward".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    fn solve(&self, project: &Project, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(Heuristic::ForwardBackward.solve(project)?)
    }
}

/// Runs [`sampling::solve`] on native project and PSPLIB `.sm` files. Its id
/// is the same for every rule, budget and seed.
#[derive(Debug, Clone, Copy, Default)]
pub struct Sampling {
    /// The rule, budget and seed of the search.
    pub options: sampling::Options,
}

impl Adapter for Sampling {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.sampling".to_owned(),
            configuration: BTreeMap::from([
                ("rule".to_owned(), self.options.rule.name().to_owned()),
                ("max_schedules".to_owned(), self.options.max_schedules.to_string()),
            ]),
            seed: Some(self.options.seed),
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the decoded schedules.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, project: &Project, limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(sampling::solve(project, self.options, limits)?)
    }
}

/// Runs [`brute_force::solve`] on native project and PSPLIB `.sm` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Project;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "project.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
        read_rcpsp(format, bytes)
    }

    fn digits(&self, _project: &Project) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the activity lists decoded.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, project: &Project, limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        Ok(brute_force::solve(project, limits)?)
    }
}

/// Reads a classical RCPSP file: a PSPLIB single-mode file when the format is
/// `sm`, and a native project file otherwise.
fn read_rcpsp(format: &str, bytes: &[u8]) -> Result<Project, FamilyError> {
    match format {
        "sm" => Ok(psplib::read(bytes)?),
        _ => Ok(project::read(bytes)?),
    }
}

/// Splits the n × n lags of `network` into one row per activity.
fn network_rows(network: &MinimalNetwork, activities: usize) -> Vec<Vec<Option<i64>>> {
    if activities == 0 {
        return Vec::new();
    }
    network
        .lags
        .chunks_exact(activities)
        .map(<[Option<i64>]>::to_vec)
        .collect()
}
