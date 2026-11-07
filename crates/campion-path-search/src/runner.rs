//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_path_search::runner::Dijkstra;
//!
//! let record = campion_runner::run(&Dijkstra::default(), Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read DIMACS `p sp` files, whatever the file's extension. The runner still
//! needs an extension to exist, so generated instances use `.dimacs`. Costs are `i64`, so
//! results are exact.
//!
//! The certificate is each node's distance from the source, in file order, and `"inf"`
//! for a node the source cannot reach. The cost is the sum of the finite distances, which
//! is a summary, because the problem has no single objective. A negative weight, weights
//! out of [range](crate::dijkstra#range), a sum of distances that overflows and a source
//! the file does not have are errors, which the runner reports as failed solves.
//!
//! These algorithms run to completion, so they ignore [`Limits`], and their outcome is
//! always optimal: distances always exist, infinite or not. The source is in the record's
//! solver configuration, numbered from one as in the file. The run record has no place for
//! the parents, which the library returns. Neither adapter counts search nodes, so
//! `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_graph::NodeId;
use campion_graph::formats::sp;
use campion_runner::{Adapter, CostValue, FamilyError, RecordedCost, SolverInfo};

use crate::brute_force;
use crate::dijkstra::{Instance, distance_sum, shortest_paths};

/// Runs [`shortest_paths`] on `p sp` files.
#[derive(Debug, Clone, Copy)]
pub struct Dijkstra {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
}

impl Default for Dijkstra {
    fn default() -> Self {
        Self { source: NodeId::new(0) }
    }
}

impl Adapter for Dijkstra {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;

    fn solver(&self) -> SolverInfo {
        solver_info("path-search.dijkstra", self.source)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_report(file, self.source, |instance| Ok(shortest_paths(instance).distances))
    }
}

/// Runs [`brute_force::shortest_distances`] on `p sp` files.
#[derive(Debug, Clone, Copy)]
pub struct BruteForce {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
}

impl Default for BruteForce {
    fn default() -> Self {
        Self { source: NodeId::new(0) }
    }
}

impl Adapter for BruteForce {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;

    fn solver(&self) -> SolverInfo {
        solver_info("path-search.brute_force", self.source)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_report(file, self.source, |instance| {
            Ok(brute_force::shortest_distances(instance)?)
        })
    }
}

fn solver_info(id: &str, source: NodeId) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([("source".to_owned(), (source.index() + 1).to_string())]),
        seed: None,
    }
}

/// Builds the instance and finds its distances with `distances`, and reports them as a
/// proven optimum whose cost is their sum. All of it counts towards the solve's time.
fn timed_report(
    file: &sp::WeightedDigraph,
    source: NodeId,
    distances: impl FnOnce(&Instance<'_, i64>) -> Result<Vec<i64>, FamilyError>,
) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
    let start = Instant::now();
    let instance = Instance::directed(&file.graph, &file.weights, source)?;
    let distances = distances(&instance)?;
    let sum = distance_sum(&distances).ok_or("the sum of the distances overflows i64")?;
    let elapsed = start.elapsed();
    let certificate = distances.into_iter().map(RecordedCost::to_value).collect();
    let solution = Solution::new(certificate, sum).expect("distance_sum is finite");
    Ok(Report {
        outcome: Outcome::Optimal(solution),
        statistics: Statistics { nodes: 0, elapsed },
    })
}
