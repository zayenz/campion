//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_network::runner::Ifub;
//!
//! let record = campion_runner::run(&Ifub, Path::new("graph.txt"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read the undirected graph layouts of [`formats::read_graph`]: a `p` line
//! or a Matrix Market banner decides the layout, and otherwise the extension does. They
//! ignore any weights, and count the edges of the simple graph, as [`diameter`] does.
//!
//! [`Ifub`] finds the diameter by [`diameter::solve`]. Its certificate is the witness
//! pair, two nodes counted from zero whose distance is the diameter, and its cost is the
//! diameter, narrowed to `i64` by a checked conversion. [`BruteForce`] finds every distance
//! by [`DistanceMatrix::of`]. Its certificate is the row-major n × n matrix of distances,
//! the distance from node s to node t at s · n + t, and its cost is the diameter too.
//!
//! An empty or disconnected graph and a diameter that does not fit a finite `i64` are
//! errors, which the runner reports as failed solves. These algorithms run to
//! completion, so they ignore [`Limits`], and their outcome is optimal. Neither counts
//! search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::formats;
use campion_graph::{Graph, NodeId, SimpleGraph};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::brute_force::DistanceMatrix;
use crate::diameter;

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &["network.diameter", "network.brute_force"];

/// Runs [`diameter::solve`], iFUB from a 4-Sweep start, on the graph layouts that
/// [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct Ifub;

impl Adapter for Ifub {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("network.diameter")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let found = diameter::solve(&SimpleGraph::new(graph))?;
        let witness = found.witness.iter().map(|node| node.index()).collect();
        Ok(optimal_report(witness, finite_cost(found.length)?, start.elapsed()))
    }
}

/// Runs the oracle [`DistanceMatrix::of`], the Floyd-Warshall algorithm, on the graph
/// layouts that [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u64>;

    fn solver(&self) -> SolverInfo {
        solver_info("network.brute_force")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        let matrix = DistanceMatrix::of(graph);
        let length = matrix.diameter()?;
        let nodes = || (0..matrix.node_count()).map(NodeId::new);
        let distances = nodes()
            .flat_map(|from| nodes().map(move |to| (from, to)))
            .map(|(from, to)| matrix.distance(from, to).expect("a graph with a diameter is connected"))
            .collect();
        Ok(optimal_report(distances, finite_cost(length)?, start.elapsed()))
    }
}

fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Narrows a diameter to a finite `i64` cost, or returns an error if it does not fit.
fn finite_cost(length: u64) -> Result<i64, FamilyError> {
    i64::try_from(length)
        .ok()
        .filter(|cost| !cost.is_infinite())
        .ok_or_else(|| format!("the diameter {length} does not fit in a finite 64-bit cost").into())
}

/// Reports `certificate` as a proven optimum of the finite `cost`.
fn optimal_report<A>(certificate: A, cost: i64, elapsed: Duration) -> Report<i64, A> {
    Report {
        outcome: Outcome::Optimal(Solution::new(certificate, cost).expect("a narrowed diameter is finite")),
        statistics: Statistics { nodes: 0, elapsed },
    }
}
