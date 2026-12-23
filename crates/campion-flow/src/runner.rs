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
//! let record = campion_runner::run(&Ssp::default(), Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! let simplex = NetworkSimplex::default().record_evidence(true);
//! let record = campion_runner::run(&simplex, Path::new("instance.dimacs"), Limits::default())?;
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
//! cost. An infeasible network has the status `infeasible` and the record's `evidence`
//! has the kind [`INFEASIBLE_CUT`]. An unbounded network has the status `unknown`,
//! because it has no optimum and [`Status`](campion_core::Status) has no case for it,
//! and the evidence has the kind [`UNBOUNDED_CYCLE`], so that a reader tells it from a
//! solve that stopped without a proof. An optimal flow has no evidence. Before it
//! records an outcome, the adapter confirms the optimal flow with
//! [`Network::check_flow`], the cut with [`Network::check_infeasible`] and the flow and
//! cycle with [`Network::check_unbounded`]; a certificate that fails, or a total cost
//! that overflows `i64`, is a failed solve.
//!
//! By default the witness and the evidence's payload are `null`, so that a record does
//! not grow with the network. [`Ssp`] and [`NetworkSimplex`] made with
//! `record_evidence(true)`, which the `--record-evidence` flag of `campion flow
//! min-cost` selects, keep the proof of each outcome, and their solver configuration
//! has `record_evidence = "true"`:
//!
//! - An optimal flow keeps as its witness the potentials, one per node in node order.
//!   The flows and the potentials make an [`OptimalFlow`](crate::OptimalFlow) for
//!   [`Network::check_optimal`].
//! - An infeasible network keeps the payload `{ "inside": [false, true] }`, whether
//!   each node is in the cut, in node order: an [`InfeasibleCut`] for
//!   [`Network::check_infeasible`].
//! - An unbounded network keeps the payload `{ "cycle": [0, 1], "flows": [0, 0] }`, a
//!   feasible flow per edge in file order and the edge ids of a negative cycle of
//!   infinite edges in cycle order: an [`UnboundedCycle`] for
//!   [`Network::check_unbounded`]. The cycle alone proves nothing, because a network
//!   with such a cycle may still be infeasible.
//!
//! [`BruteForce`], the oracle, records the kind of evidence but never its payload.
//!
//! [`ChinesePostman`] reads DIMACS `p edge` files as graphs and `p sp` files as digraphs,
//! whatever the file's extension, as [`formats::read`] tells them apart by their `p` line,
//! and a negative weight is a read error. Its certificate is the walk, as arc ids: `2e`
//! traverses edge `e` in file order from its first end to its second, and `2e + 1` back.
//! Its cost is the walk's weight. Edges that are not all in one component, strongly
//! connected on a digraph, are reported infeasible, and weights out of range are an error,
//! [`Overflow`](chinese_postman::Overflow).
//!
//! These algorithms run to completion and count no work, so `statistics.nodes` is zero:
//! a time limit does not stop them, and the runner refuses a node limit.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::formats::{self, min};
use campion_runner::{Adapter, Evidence, FamilyError, RunRecord, Solved, SolverInfo};
use serde_json::json;

use crate::chinese_postman::{self, PostmanOutcome};
use crate::network::{FlowOutcome, InfeasibleCut, Network, UnboundedCycle};
use crate::{brute_force, network_simplex, ssp};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "flow.ssp",
    "flow.network_simplex",
    "flow.brute_force",
    "flow.chinese_postman",
];

/// The kind of the evidence of an infeasible network, whose payload is an
/// [`InfeasibleCut`]; see the [module documentation](self).
pub const INFEASIBLE_CUT: &str = "infeasible_cut";

/// The kind of the evidence of an unbounded network, whose payload is an
/// [`UnboundedCycle`]; see the [module documentation](self).
pub const UNBOUNDED_CYCLE: &str = "unbounded_cycle";

/// Returns whether `record`'s evidence proves its network unbounded, which its status,
/// `unknown`, does not say.
pub fn proves_unbounded<A, W>(record: &RunRecord<A, W>) -> bool {
    record
        .evidence
        .as_ref()
        .is_some_and(|evidence| evidence.kind == UNBOUNDED_CYCLE)
}

/// Runs [`ssp::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ssp {
    records_evidence: bool,
}

impl Ssp {
    /// Returns the adapter whose records keep the proof of each outcome if `record` is
    /// true; see the [module documentation](self).
    pub fn record_evidence(self, record: bool) -> Self {
        Self {
            records_evidence: record,
        }
    }
}

impl Adapter for Ssp {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = Option<Vec<i64>>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.ssp".to_owned(),
            configuration: solver_configuration(self.records_evidence),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Network<i64>, FamilyError> {
        Ok(Network::try_from(min::read(bytes)?)?)
    }

    fn digits(&self, _network: &Network<i64>) -> u32 {
        0
    }

    fn solve(&self, network: &Network<i64>, limits: Limits) -> Result<FlowReport, FamilyError> {
        Ok(self.solve_recorded(network, limits)?.report)
    }

    fn solve_recorded(&self, network: &Network<i64>, _limits: Limits) -> Result<FlowSolved, FamilyError> {
        timed_solve(network, self.records_evidence, || Ok(ssp::solve(network)?))
    }
}

/// Runs [`network_simplex::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct NetworkSimplex {
    records_evidence: bool,
}

impl NetworkSimplex {
    /// Returns the adapter whose records keep the proof of each outcome if `record` is
    /// true; see the [module documentation](self).
    pub fn record_evidence(self, record: bool) -> Self {
        Self {
            records_evidence: record,
        }
    }
}

impl Adapter for NetworkSimplex {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = Option<Vec<i64>>;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            id: "flow.network_simplex".to_owned(),
            configuration: solver_configuration(self.records_evidence),
            seed: None,
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Network<i64>, FamilyError> {
        Ok(Network::try_from(min::read(bytes)?)?)
    }

    fn digits(&self, _network: &Network<i64>) -> u32 {
        0
    }

    fn solve(&self, network: &Network<i64>, limits: Limits) -> Result<FlowReport, FamilyError> {
        Ok(self.solve_recorded(network, limits)?.report)
    }

    fn solve_recorded(&self, network: &Network<i64>, _limits: Limits) -> Result<FlowSolved, FamilyError> {
        timed_solve(network, self.records_evidence, || Ok(network_simplex::solve(network)))
    }
}

/// Runs [`brute_force::solve`] on `p min` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Network<i64>;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = Option<Vec<i64>>;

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

    fn solve(&self, network: &Network<i64>, limits: Limits) -> Result<FlowReport, FamilyError> {
        Ok(self.solve_recorded(network, limits)?.report)
    }

    fn solve_recorded(&self, network: &Network<i64>, _limits: Limits) -> Result<FlowSolved, FamilyError> {
        timed_solve(network, false, || Ok(brute_force::solve(network)?))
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

/// The witness of a minimum-cost flow adapter: the potentials of an optimal run, if it
/// records them.
type Potentials = Option<Vec<i64>>;

/// The outcome of a minimum-cost flow adapter, as the run record keeps it.
type RecordedOutcome = Outcome<i64, Vec<i64>, Potentials>;

/// The report of a minimum-cost flow adapter.
type FlowReport = Report<i64, Vec<i64>, Potentials>;

/// The report of a minimum-cost flow adapter with its evidence.
type FlowSolved = Solved<i64, Vec<i64>, Potentials>;

/// Returns the solver configuration of a minimum-cost flow adapter, with
/// `record_evidence = "true"` if `records_evidence` says so.
fn solver_configuration(records_evidence: bool) -> BTreeMap<String, String> {
    let mut configuration = BTreeMap::new();
    if records_evidence {
        configuration.insert("record_evidence".to_owned(), "true".to_owned());
    }
    configuration
}

/// Times `solve` on `network` and returns its outcome and evidence as the run record
/// keeps them, with the proof of the outcome if `records_evidence` says so.
fn timed_solve(
    network: &Network<i64>,
    records_evidence: bool,
    solve: impl FnOnce() -> Result<FlowOutcome<i64>, FamilyError>,
) -> Result<FlowSolved, FamilyError> {
    let start = Instant::now();
    let (outcome, evidence) = recorded_outcome(network, solve()?, records_evidence)?;
    Ok(Solved {
        report: Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        },
        trace: None,
        stop: None,
        evidence,
    })
}

/// Checks a solve's outcome and returns it as the run record keeps it, with its
/// evidence, as [the module](self) describes.
fn recorded_outcome(
    network: &Network<i64>,
    outcome: FlowOutcome<i64>,
    records_evidence: bool,
) -> Result<(RecordedOutcome, Option<Evidence>), FamilyError> {
    match outcome {
        FlowOutcome::Optimal(optimal) => {
            let cost = network.check_flow(&optimal.flows)?;
            let solution = Solution::new(optimal.flows, cost).expect("a checked cost is finite");
            let witness = records_evidence.then_some(optimal.potentials);
            Ok((Outcome::Optimal { solution, witness }, None))
        }
        FlowOutcome::Infeasible(cut) => {
            network.check_infeasible(&cut)?;
            let evidence = Evidence {
                kind: INFEASIBLE_CUT,
                payload: records_evidence.then(|| cut_payload(&cut)),
            };
            Ok((Outcome::Infeasible, Some(evidence)))
        }
        FlowOutcome::Unbounded(unbounded) => {
            network.check_unbounded(&unbounded)?;
            let evidence = Evidence {
                kind: UNBOUNDED_CYCLE,
                payload: records_evidence.then(|| cycle_payload(&unbounded)),
            };
            Ok((Outcome::Unknown { bound: None }, Some(evidence)))
        }
    }
}

/// Returns the payload of [`INFEASIBLE_CUT`] evidence.
fn cut_payload(cut: &InfeasibleCut) -> serde_json::Value {
    json!({ "inside": cut.inside })
}

/// Returns the payload of [`UNBOUNDED_CYCLE`] evidence, with the cycle as edge ids.
fn cycle_payload(unbounded: &UnboundedCycle) -> serde_json::Value {
    let cycle: Vec<usize> = unbounded.cycle.iter().map(|edge| edge.index()).collect();
    json!({ "flows": unbounded.flows, "cycle": cycle })
}
