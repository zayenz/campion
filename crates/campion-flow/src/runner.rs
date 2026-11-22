//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! [`Ssp`] runs successive shortest paths and [`NetworkSimplex`] the network simplex
//! method, and [`BruteForce`] the oracle. [`ChinesePostman`] solves the Chinese postman
//! problem:
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_flow::runner::{NetworkSimplex, Ssp};
//!
//! let record = campion_runner::run(&Ssp, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! let record = campion_runner::run(&NetworkSimplex, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read DIMACS `p min` files, whatever the file's extension, and build a
//! [`Network`] from them, so a file that [`Network::new`] refuses is a read error. The
//! runner still needs an extension to exist, so generated instances use `.dimacs`. Costs
//! are `i64`, so results are exact.
//!
//! The certificate is each edge's flow, in file order, and the cost is the flow's total
//! cost. An infeasible network is reported infeasible. An unbounded network is an error,
//! [`Unbounded`], which the runner reports as a failed solve, because
//! [`Status`](campion_core::Status) has no place for it and the run record none for its
//! cycle. So is a total cost that overflows `i64`.
//!
//! [`ChinesePostman`] reads DIMACS `p edge` files as graphs and `p sp` files as digraphs,
//! whatever the file's extension, as [`formats::read`] tells them apart by their `p` line,
//! and a negative weight is a read error. Its certificate is the walk, as arc ids: `2e`
//! traverses edge `e` in file order from its first end to its second, and `2e + 1` back.
//! Its cost is the walk's weight. Edges that are not all in one component, strongly
//! connected on a digraph, are reported infeasible, and weights out of range are an error,
//! [`Overflow`](chinese_postman::Overflow).
//!
//! These algorithms run to completion, so they ignore [`Limits`], and they count no
//! search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::time::Instant;

use campion_core::{Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::formats::{self, min};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::chinese_postman::{self, PostmanOutcome};
use crate::network::{FlowOutcome, Network};
use crate::{brute_force, network_simplex, ssp};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "flow.ssp",
    "flow.network_simplex",
    "flow.brute_force",
    "flow.chinese_postman",
];

/// Runs [`ssp::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ssp;

impl Adapter for Ssp {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.ssp".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Network<i64>, FamilyError> {
        Ok(Network::try_from(min::read(bytes)?)?)
    }

    fn digits(&self, _network: &Network<i64>) -> u32 {
        0
    }

    fn solve(&self, network: &Network<i64>, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        timed_report(network, || Ok(ssp::solve(network)?))
    }
}

/// Runs [`network_simplex::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct NetworkSimplex;

impl Adapter for NetworkSimplex {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.network_simplex".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Network<i64>, FamilyError> {
        Ok(Network::try_from(min::read(bytes)?)?)
    }

    fn digits(&self, _network: &Network<i64>) -> u32 {
        0
    }

    fn solve(&self, network: &Network<i64>, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        timed_report(network, || Ok(network_simplex::solve(network)))
    }
}

/// Runs [`brute_force::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.brute_force".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Network<i64>, FamilyError> {
        Ok(Network::try_from(min::read(bytes)?)?)
    }

    fn digits(&self, _network: &Network<i64>) -> u32 {
        0
    }

    fn solve(&self, network: &Network<i64>, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        timed_report(network, || Ok(brute_force::solve(network)?))
    }
}

/// Runs [`chinese_postman::solve`] on `p edge` and `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ChinesePostman;

impl Adapter for ChinesePostman {
    type Instance = chinese_postman::Instance;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.chinese_postman".to_owned(),
            configuration: BTreeMap::new(),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<chinese_postman::Instance, FamilyError> {
        match formats::read(bytes)? {
            formats::Instance::Edge(file) => Ok(chinese_postman::Instance::undirected(file.graph, file.weights)?),
            formats::Instance::ShortestPath(file) => Ok(chinese_postman::Instance::directed(file.graph, file.weights)?),
            _ => Err("expected a `p edge` or `p sp` file".into()),
        }
    }

    fn digits(&self, _instance: &chinese_postman::Instance) -> u32 {
        0
    }

    fn solve(
        &self,
        instance: &chinese_postman::Instance,
        _limits: Limits,
    ) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let outcome = match chinese_postman::solve(instance)? {
            PostmanOutcome::Optimal(tour) => {
                let weight = instance.check_tour(&tour)?;
                let walk = tour.walk.iter().map(|arc| arc.index() as u32).collect();
                Outcome::Optimal {
                    solution: Solution::new(walk, weight).expect("a checked weight is finite"),
                    witness: (),
                }
            }
            PostmanOutcome::Infeasible(_) => Outcome::Infeasible,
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

/// Times `solve` on `network` and reports its outcome as the run record keeps it.
fn timed_report(
    network: &Network<i64>,
    solve: impl FnOnce() -> Result<FlowOutcome<i64>, FamilyError>,
) -> Result<Report<i64, Vec<i64>>, FamilyError> {
    let start = Instant::now();
    let outcome = recorded_outcome(network, solve()?)?;
    Ok(Report {
        outcome,
        statistics: Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        },
    })
}

/// Returns a solve's outcome as the run record keeps it, as [the module](self) describes.
fn recorded_outcome(network: &Network<i64>, outcome: FlowOutcome<i64>) -> Result<Outcome<i64, Vec<i64>>, FamilyError> {
    match outcome {
        FlowOutcome::Optimal(optimal) => {
            let cost = network.check_flow(&optimal.flows)?;
            let solution = Solution::new(optimal.flows, cost).expect("a checked cost is finite");
            Ok(Outcome::Optimal { solution, witness: () })
        }
        FlowOutcome::Infeasible(_) => Ok(Outcome::Infeasible),
        FlowOutcome::Unbounded(_) => Err(Unbounded.into()),
    }
}

/// The error of an adapter whose network has a cost with no lower bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unbounded;

impl Display for Unbounded {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "unbounded: the network's cost has no lower bound")
    }
}

impl Error for Unbounded {}
