//! The adapters of matchings.

use std::collections::BTreeMap;
use std::time::{Duration, Instant};

use campion_core::{Cost, Direction, Limits, Report};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::formats::edge::{self, WeightedGraph};
use crate::matching::PerfectMatchingOutcome;
use crate::{EdgeId, Graph, matching, two_colour};

/// The edges of a `p edge` file with a finite cost, which are the ones a matching
/// may use.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiniteGraph {
    /// The file's nodes and its finite edges.
    pub graph: Graph,
    /// Per edge of `graph`, the file's id for it, in ascending order.
    pub file_edges: Vec<EdgeId>,
}

impl FiniteGraph {
    fn new(file: &WeightedGraph) -> Self {
        let file_edges: Vec<EdgeId> = (0..file.graph.edge_count())
            .map(EdgeId::new)
            .filter(|edge| !file.weights[edge.index()].is_infinite())
            .collect();
        let ends = file_edges.iter().map(|&edge| file.graph.ends(edge)).collect();
        Self {
            graph: Graph::from_ends(file.graph.node_count(), ends),
            file_edges,
        }
    }
}

/// Runs [`matching::maximum_bipartite_matching`] on `p edge` files, with sides from
/// [`two_colour`]. Colouring counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub struct HopcroftKarp;

impl Adapter for HopcroftKarp {
    type Instance = FiniteGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.hopcroft_karp")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<FiniteGraph, FamilyError> {
        Ok(FiniteGraph::new(&edge::read(bytes)?))
    }

    fn digits(&self, _instance: &FiniteGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &FiniteGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let sides = two_colour(&instance.graph)?;
        let matching = matching::maximum_bipartite_matching(&instance.graph, &sides)?;
        let elapsed = start.elapsed();
        Ok(matching_report(instance, &matching.edges, elapsed))
    }
}

/// Reports the matched `edges` by the file's ids, with their number as the cost.
fn matching_report(instance: &FiniteGraph, edges: &[EdgeId], elapsed: Duration) -> Report<i64, Vec<usize>> {
    let ids: Vec<usize> = edges
        .iter()
        .map(|edge| instance.file_edges[edge.index()].index())
        .collect();
    let size = ids.len() as i64;
    optimal_report(ids, size, elapsed)
}

/// Runs [`matching::maximum_matching`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Edmonds;

impl Adapter for Edmonds {
    type Instance = FiniteGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.edmonds")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<FiniteGraph, FamilyError> {
        Ok(FiniteGraph::new(&edge::read(bytes)?))
    }

    fn digits(&self, _instance: &FiniteGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &FiniteGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let matching = matching::maximum_matching(&instance.graph);
        let elapsed = start.elapsed();
        Ok(matching_report(instance, &matching.edges, elapsed))
    }
}

/// Runs the weighted blossom on `p edge` files, in one of its three modes. Its id is the
/// same in all, and the record's solver configuration holds the mode.
#[derive(Debug, Clone, Copy, Default)]
pub enum WeightedBlossom {
    /// Runs [`matching::maximum_weight_matching`].
    #[default]
    MaximumWeight,
    /// Runs [`matching::maximum_cardinality_matching`]. Finding the barrier that its
    /// result carries counts towards the solve's time.
    MaximumCardinality,
    /// Runs [`matching::minimum_weight_perfect_matching`].
    MinimumPerfect,
}

impl Adapter for WeightedBlossom {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        match self {
            Self::MaximumWeight | Self::MaximumCardinality => Direction::Maximise,
            Self::MinimumPerfect => Direction::Minimise,
        }
    }

    fn solver(&self) -> SolverInfo {
        let mode = match self {
            Self::MaximumWeight => "maximum_weight",
            Self::MaximumCardinality => "maximum_cardinality",
            Self::MinimumPerfect => "minimum_perfect",
        };
        SolverInfo {
            configuration: BTreeMap::from([("mode".to_owned(), mode.to_owned())]),
            ..solver_info("graph.weighted_blossom")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let found = match self {
            Self::MaximumWeight => Some(matching::maximum_weight_matching(&file.graph, &file.weights)?),
            Self::MaximumCardinality => {
                Some(matching::maximum_cardinality_matching(&file.graph, &file.weights)?.matching)
            }
            Self::MinimumPerfect => match matching::minimum_weight_perfect_matching(&file.graph, &file.weights)? {
                PerfectMatchingOutcome::Optimal(matching) => Some(matching),
                PerfectMatchingOutcome::Infeasible { .. } => None,
            },
        };
        let elapsed = start.elapsed();
        Ok(match found {
            Some(matching) => {
                let ids = matching.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, matching.weight, elapsed)
            }
            None => infeasible_report(elapsed),
        })
    }
}
