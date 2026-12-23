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

use std::collections::BTreeMap;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, FamilyError, SolverInfo};
use serde::Serialize;

use crate::formats::{jobshop, shop, taillard};
use crate::{Instance, OperationId, Selection, brute_force};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &["shop.brute_force"];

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
        SolverInfo {
            id: "shop.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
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

/// Reads one instance: a Taillard file when the format is `taillard`, a
/// job-shop file when it is `jobshop`, and a native shop file otherwise.
fn read_instance(format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
    match format {
        "taillard" => Ok(taillard::read(bytes)?),
        "jobshop" => Ok(jobshop::read(bytes)?),
        _ => Ok(shop::read(bytes)?),
    }
}
