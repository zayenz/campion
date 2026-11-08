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
//! is a summary, because the problem has no single objective. Weights out of
//! [range](crate::single_source#range), a sum of distances that overflows and a source the
//! file does not have are errors, which the runner reports as failed solves, and so is a
//! negative weight for [`Dijkstra`]. [`BellmanFord`] would report
//! [`Rounding`](crate::bellman_ford::Rounding) the same way, but only `f64` can give it.
//!
//! These algorithms run to completion, so they ignore [`Limits`]. The outcome is optimal,
//! with distances infinite or not, unless the source reaches a cycle of negative total
//! weight. [`BellmanFord`] and [`BruteForce`] then report the instance infeasible, because
//! the run record has no place for the cycle, which the library returns. The source is in
//! the record's solver configuration, numbered from one as in the file. The run record
//! has no place for the parents either. No adapter counts search nodes, so
//! `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_graph::NodeId;
use campion_graph::formats::sp;
use campion_runner::{Adapter, CostValue, FamilyError, RecordedCost, SolverInfo};

use crate::bellman_ford::{self, ShortestPathsOutcome};
use crate::brute_force::{self, BruteForceError};
use crate::dijkstra;
use crate::single_source::{Instance, distance_sum};

/// Runs [`dijkstra::shortest_paths`] on `p sp` files.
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
        timed_report(file, self.source, |instance| {
            Ok(Some(dijkstra::shortest_paths(instance)?.distances))
        })
    }
}

/// Runs [`bellman_ford::shortest_paths`] on `p sp` files.
#[derive(Debug, Clone, Copy)]
pub struct BellmanFord {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
}

impl Default for BellmanFord {
    fn default() -> Self {
        Self { source: NodeId::new(0) }
    }
}

impl Adapter for BellmanFord {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;

    fn solver(&self) -> SolverInfo {
        solver_info("path-search.bellman_ford", self.source)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_report(file, self.source, |instance| {
            match bellman_ford::shortest_paths(instance)? {
                ShortestPathsOutcome::Optimal(paths) => Ok(Some(paths.distances)),
                ShortestPathsOutcome::Infeasible { .. } => Ok(None),
            }
        })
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
            match brute_force::shortest_distances(instance) {
                Ok(distances) => Ok(Some(distances)),
                Err(BruteForceError::NegativeCycle) => Ok(None),
                Err(error) => Err(error.into()),
            }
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

/// Builds the instance and finds its distances with `distances`, which returns `None` if
/// the source reaches a negative cycle. It reports the distances as a proven optimum
/// whose cost is their sum, or the instance as infeasible. All of it counts towards the
/// solve's time.
fn timed_report(
    file: &sp::WeightedDigraph,
    source: NodeId,
    distances: impl FnOnce(&Instance<'_, i64>) -> Result<Option<Vec<i64>>, FamilyError>,
) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
    let start = Instant::now();
    let instance = Instance::directed(&file.graph, &file.weights, source)?;
    let outcome = match distances(&instance)? {
        Some(distances) => {
            let sum = distance_sum(&distances).ok_or("the sum of the distances overflows i64")?;
            let certificate = distances.into_iter().map(RecordedCost::to_value).collect();
            Outcome::Optimal(Solution::new(certificate, sum).expect("distance_sum is finite"))
        }
        None => Outcome::Infeasible,
    };
    Ok(Report {
        outcome,
        statistics: Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        },
    })
}
