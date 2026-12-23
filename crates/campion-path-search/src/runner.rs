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
//! [`DagPaths`] finds longest paths instead when `longest` is set. Its certificate then
//! holds each node's length, still with `"inf"` for a node the source cannot reach, which
//! the library gives as `None`. No longest length is infinite, so the mark is unambiguous.
//! Its cost is the sum of the lengths that are not `None`.
//!
//! [`FloydWarshall`] and [`Johnson`] find the distances between every pair of nodes. Their
//! certificate is the row-major n × n matrix of distances: the distance from node s to node
//! t, counting from zero, at s · n + t, with `"inf"` where s cannot reach t. Their cost is
//! the sum of the finite entries, so the pairs whose target the source cannot reach are left
//! out and each node adds zero for itself. They take no source. An n × n matrix that does
//! not fit in memory is an error, and so are weights out of the
//! [all-pairs range](crate::all_pairs#range), which is stricter than the single-source one.
//!
//! [`ContractionHierarchy`] finds one shortest path, from a source to a target, through a
//! [contraction hierarchy](crate::contraction_hierarchy). Its certificate is the path's
//! edge ids, counting from zero in file order, from the source to the target, and its cost
//! is the one distance. An unreachable target makes the instance infeasible, so a manifest
//! keeps its targets reachable. Its source and target are in the record's solver
//! configuration, numbered from one, with `last` for the default target, the file's last
//! node. A source or target the file does not have, a negative weight and weights out of
//! range are errors. Its elapsed time includes preprocessing, which dominates it, so it
//! does not measure a query.
//!
//! [`AStar`] and [`Bidirectional`] find one shortest path from a source to a target by
//! [A* search](crate::astar) and by [bidirectional Dijkstra](crate::bidirectional), with
//! the certificate, cost, configuration, defaults and errors of [`ContractionHierarchy`]
//! and no preprocessing. A file has no heuristic, so [`AStar`] uses the zero heuristic,
//! which its configuration names as `heuristic` `zero`, and is then Dijkstra's algorithm
//! stopped at the target.
//!
//! [`Yen`] finds the k shortest simple paths from a source to a target by
//! [Yen's algorithm](crate::yen), with the configuration, defaults and errors of
//! [`ContractionHierarchy`] and no preprocessing. k is 10 by default, since a manifest has
//! no solver parameters, and the configuration holds it as `k`. The certificate lists each
//! path in [order](crate::yen#order), as its number of edges and then its edge ids,
//! counting from zero in file order, so the paths 0 3 and 1 give 2 0 3 1 1. The cost is
//! the sum of the lengths, a summary, and its overflow is an error. Fewer than k paths are
//! a complete result too, and an unreachable target makes the instance infeasible.
//!
//! [`MinMeanCycle`] finds a cycle of least mean weight. Its certificate is the cycle's edge
//! ids, counting from zero in file order, from its start back to it. The library keeps the
//! exact rational mean, which the run record cannot, so its `digits` is 6 and its cost is
//! the mean rounded half-to-even to six decimal digits: round(mean × 10⁶) as an `i64`. So
//! a cycle of 128 arcs and weight 1 records 7812 and one of weight 3 records 23438. A
//! scaled mean that does not fit in an `i64`, or lands on `i64::MAX`, which is infinity,
//! is an error, and so are weights out of the [scaled range](crate::min_mean_cycle#range).
//! A digraph with no cycle is infeasible, and the run record has no place for the
//! topological order that the library returns. It takes no source.
//!
//! [`MinRatioCycle`] finds a cycle of least weight over transit time, and reads Campion's
//! `p ratio` files, which [`formats`] describes, instead of `p sp`. Its
//! certificate and cost are those of [`MinMeanCycle`], with the ratio in place of the mean.
//! Weights and times out of the [scaled range](crate::min_ratio_cycle#range), a cycle of
//! zero total time and a ratio that does not fit once scaled are errors, and a digraph with
//! no cycle is infeasible. It takes no source either.
//!
//! These algorithms run to completion: a time limit does not stop them, and the runner
//! refuses a node limit. The outcome is optimal,
//! with distances infinite or not, unless the source reaches a cycle of negative total
//! weight, or, for [`DagPaths`], the graph has any cycle, or, for [`FloydWarshall`] and
//! [`Johnson`], the graph has a negative cycle anywhere. Every adapter but [`Dijkstra`] then
//! reports the instance infeasible, because the run record has no place for the cycle,
//! which the library returns. The source of a single-source adapter is in the record's
//! solver configuration, numbered from one as in the file, and so is the mode of
//! [`DagPaths`], `shortest` or `longest`. The run record has no place for the parents either. No adapter
//! counts search nodes, so `statistics.nodes` is zero.
//!
//! The adapters whose cost is a sum of distances or lengths, [`Dijkstra`], [`BellmanFord`],
//! [`DagPaths`], [`BruteForce`], [`FloydWarshall`], [`Johnson`] and [`Yen`], declare the
//! [`CostRole::Summary`] role. Their records show an optimal outcome as feasible, without
//! a bound, and an infeasible one as infeasible.

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::formats::sp;
use campion_graph::{EdgeId, NodeId};
use campion_runner::{Adapter, CostRole, CostValue, FamilyError, RecordedCost, SolverInfo};

use crate::all_pairs::{self, AllPairsError};
use crate::astar::AStarWorkspace;
use crate::bellman_ford::{self, ShortestPathsOutcome};
use crate::bidirectional::BidirectionalWorkspace;
use crate::brute_force::{self, BruteForceError};
use crate::contraction_hierarchy::{self, QueryWorkspace};
use crate::formats::{self, TimedDigraph};
use crate::min_mean_cycle::{self, MinMeanCycleOutcome};
use crate::min_ratio_cycle::{self, MinRatioCycleOutcome};
use crate::single_source::{Instance, distance_sum};
use crate::yen::{self, SimplePath};
use crate::{dag_paths, dijkstra, floyd_warshall, johnson};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "path-search.dijkstra",
    "path-search.bellman_ford",
    "path-search.dag_paths",
    "path-search.brute_force",
    "path-search.floyd_warshall",
    "path-search.johnson",
    "path-search.contraction_hierarchy",
    "path-search.astar",
    "path-search.bidirectional",
    "path-search.yen",
    "path-search.min_mean_cycle",
    "path-search.min_ratio_cycle",
];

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
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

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
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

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

/// Runs [`dag_paths::shortest_paths`] or [`dag_paths::longest_paths`] on `p sp` files.
/// Its id is the same in both modes, and the record's solver configuration holds the mode.
#[derive(Debug, Clone, Copy)]
pub struct DagPaths {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
    /// Whether to find longest paths rather than shortest. The default is shortest.
    pub longest: bool,
}

impl Default for DagPaths {
    fn default() -> Self {
        Self {
            source: NodeId::new(0),
            longest: false,
        }
    }
}

impl Adapter for DagPaths {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let mut solver = solver_info("path-search.dag_paths", self.source);
        let mode = if self.longest { "longest" } else { "shortest" };
        solver.configuration.insert("mode".to_owned(), mode.to_owned());
        solver
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_report(file, self.source, |instance| {
            if !self.longest {
                return Ok(dag_paths::shortest_paths(instance).ok().map(|paths| paths.distances));
            }
            // Infinity marks a node the source cannot reach, as in a shortest-path result.
            let lengths = dag_paths::longest_paths(instance).ok().map(|paths| {
                paths
                    .lengths
                    .into_iter()
                    .map(|length| length.unwrap_or(i64::MAX))
                    .collect()
            });
            Ok(lengths)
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
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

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

/// Runs [`floyd_warshall::shortest_paths`] on `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct FloydWarshall;

impl Adapter for FloydWarshall {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        sourceless_solver_info("path-search.floyd_warshall")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_all_pairs_report(file, floyd_warshall::shortest_paths)
    }
}

/// Runs [`johnson::shortest_paths`] on `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Johnson;

impl Adapter for Johnson {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<CostValue>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        sourceless_solver_info("path-search.johnson")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
        timed_all_pairs_report(file, johnson::shortest_paths)
    }
}

/// Runs a query of [`contraction_hierarchy`] on `p sp` files, after building the hierarchy.
#[derive(Debug, Clone, Copy)]
pub struct ContractionHierarchy {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
    /// The target, counting nodes from zero, or `None` for the file's last node, which is
    /// the default.
    pub target: Option<NodeId>,
}

impl Default for ContractionHierarchy {
    fn default() -> Self {
        Self {
            source: NodeId::new(0),
            target: None,
        }
    }
}

impl Adapter for ContractionHierarchy {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        point_to_point_solver_info("path-search.contraction_hierarchy", self.source, self.target)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let hierarchy = contraction_hierarchy::ContractionHierarchy::build(&file.graph, &file.weights)?;
        let mut workspace = QueryWorkspace::new();
        workspace.query(&hierarchy, self.source, self.target.unwrap_or(last_node(file)))?;
        let outcome = route_outcome(workspace.distance(), workspace.path());
        Ok(Report {
            outcome,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Runs an [`astar`](crate::astar) query on `p sp` files, with the zero heuristic, because a file has no
/// heuristic to give. It is then Dijkstra's algorithm stopped at the target.
#[derive(Debug, Clone, Copy)]
pub struct AStar {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
    /// The target, counting nodes from zero, or `None` for the file's last node, which is
    /// the default.
    pub target: Option<NodeId>,
}

impl Default for AStar {
    fn default() -> Self {
        Self {
            source: NodeId::new(0),
            target: None,
        }
    }
}

impl Adapter for AStar {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let mut solver = point_to_point_solver_info("path-search.astar", self.source, self.target);
        solver.configuration.insert("heuristic".to_owned(), "zero".to_owned());
        solver
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = Instance::directed(&file.graph, &file.weights, self.source)?;
        let heuristic = vec![0; file.graph.node_count() as usize];
        let mut workspace = AStarWorkspace::new();
        workspace.query(&instance, self.target.unwrap_or(last_node(file)), &heuristic)?;
        Ok(Report {
            outcome: route_outcome(workspace.distance(), workspace.path()),
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Runs a [`bidirectional`](crate::bidirectional) query on `p sp` files.
#[derive(Debug, Clone, Copy)]
pub struct Bidirectional {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
    /// The target, counting nodes from zero, or `None` for the file's last node, which is
    /// the default.
    pub target: Option<NodeId>,
}

impl Default for Bidirectional {
    fn default() -> Self {
        Self {
            source: NodeId::new(0),
            target: None,
        }
    }
}

impl Adapter for Bidirectional {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        point_to_point_solver_info("path-search.bidirectional", self.source, self.target)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = Instance::directed(&file.graph, &file.weights, self.source)?;
        let mut workspace = BidirectionalWorkspace::new();
        workspace.query(&instance, self.target.unwrap_or(last_node(file)))?;
        Ok(Report {
            outcome: route_outcome(workspace.distance(), workspace.path()),
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Returns the solver of a query between two nodes, with its source and target in the
/// configuration, numbered from one, and `last` for the default target.
fn point_to_point_solver_info(id: &str, source: NodeId, target: Option<NodeId>) -> SolverInfo {
    let mut solver = solver_info(id, source);
    let target = target.map_or_else(|| "last".to_owned(), |target| (target.index() + 1).to_string());
    solver.configuration.insert("target".to_owned(), target);
    solver
}

/// Returns the file's last node, the default target, or node 0 for a file with no node,
/// which the query then refuses.
fn last_node(file: &sp::WeightedDigraph) -> NodeId {
    NodeId::new(file.graph.node_count().saturating_sub(1))
}

/// Returns the answer to a query between two nodes as a proven optimum, whose certificate
/// is the path's edge ids and whose cost is the distance, or as infeasible if the target is
/// unreachable.
fn route_outcome(distance: Option<i64>, path: &[EdgeId]) -> Outcome<i64, Vec<usize>> {
    match distance {
        Some(distance) => {
            let edges = path.iter().map(|edge| edge.index()).collect();
            Outcome::Optimal {
                solution: Solution::new(edges, distance).expect("a distance is finite"),
                witness: (),
            }
        }
        None => Outcome::Infeasible,
    }
}

/// Runs [`yen::shortest_simple_paths`] on `p sp` files.
#[derive(Debug, Clone, Copy)]
pub struct Yen {
    /// The source, counting nodes from zero. The default is the file's first node.
    pub source: NodeId,
    /// The target, counting nodes from zero, or `None` for the file's last node, which is
    /// the default.
    pub target: Option<NodeId>,
    /// How many paths to find, k. The default is [`Yen::DEFAULT_K`].
    pub k: usize,
}

impl Yen {
    /// The number of paths to find when the caller gives none, as a manifest cannot.
    pub const DEFAULT_K: usize = 10;
}

impl Default for Yen {
    fn default() -> Self {
        Self {
            source: NodeId::new(0),
            target: None,
            k: Self::DEFAULT_K,
        }
    }
}

impl Adapter for Yen {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let mut solver = point_to_point_solver_info("path-search.yen", self.source, self.target);
        solver.configuration.insert("k".to_owned(), self.k.to_string());
        solver
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        0
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = Instance::directed(&file.graph, &file.weights, self.source)?;
        let paths = yen::shortest_simple_paths(&instance, self.target.unwrap_or(last_node(file)), self.k)?;
        Ok(Report {
            outcome: simple_paths_outcome(&paths)?,
            statistics: Statistics {
                nodes: 0,
                elapsed: start.elapsed(),
            },
        })
    }
}

/// Returns `paths` as a proven optimum, whose certificate lists each path's edge count
/// and then its edge ids, and whose cost is the sum of their lengths, or as infeasible if
/// there is none.
fn simple_paths_outcome(paths: &[SimplePath]) -> Result<Outcome<i64, Vec<usize>>, FamilyError> {
    if paths.is_empty() {
        return Ok(Outcome::Infeasible);
    }
    let overflow = "the sum of the path lengths overflows i64";
    let sum = paths
        .iter()
        .try_fold(0_i64, |sum, path| sum.checked_add(path.length))
        .filter(|&sum| sum != i64::MAX)
        .ok_or(overflow)?;
    let certificate = paths
        .iter()
        .flat_map(|path| {
            let edges = path.edges.iter().map(|edge| edge.index());
            std::iter::once(path.edges.len()).chain(edges)
        })
        .collect();
    Ok(Outcome::Optimal {
        solution: Solution::new(certificate, sum).expect("the sum is finite"),
        witness: (),
    })
}

/// The decimal digits of a recorded mean or ratio.
const CYCLE_DIGITS: u32 = 6;

/// Runs [`min_mean_cycle::solve`] on `p sp` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MinMeanCycle;

impl Adapter for MinMeanCycle {
    type Instance = sp::WeightedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        sourceless_solver_info("path-search.min_mean_cycle")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<sp::WeightedDigraph, FamilyError> {
        Ok(sp::read(bytes)?)
    }

    fn digits(&self, _file: &sp::WeightedDigraph) -> u32 {
        CYCLE_DIGITS
    }

    fn solve(&self, file: &sp::WeightedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = min_mean_cycle::Instance::new(&file.graph, &file.weights)?;
        let outcome = match min_mean_cycle::solve(&instance) {
            MinMeanCycleOutcome::Optimal(found) => {
                let mean = found.mean;
                let cost = rounded_quotient(mean.weight(), i64::from(mean.arcs()), CYCLE_DIGITS)
                    .ok_or("the mean, scaled to six decimal digits, overflows i64")?;
                let edges = found.cycle.edges.iter().map(|edge| edge.index()).collect();
                Outcome::Optimal {
                    solution: Solution::new(edges, cost).expect("a rounded mean is finite"),
                    witness: (),
                }
            }
            MinMeanCycleOutcome::Infeasible { .. } => Outcome::Infeasible,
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

/// Runs [`min_ratio_cycle::solve`] on `p ratio` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MinRatioCycle;

impl Adapter for MinRatioCycle {
    type Instance = TimedDigraph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        sourceless_solver_info("path-search.min_ratio_cycle")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<TimedDigraph, FamilyError> {
        Ok(formats::read(bytes)?)
    }

    fn digits(&self, _file: &TimedDigraph) -> u32 {
        CYCLE_DIGITS
    }

    fn solve(&self, file: &TimedDigraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let instance = min_ratio_cycle::Instance::new(&file.graph, &file.weights, &file.times)?;
        let outcome = match min_ratio_cycle::solve(&instance) {
            MinRatioCycleOutcome::Optimal(found) => {
                let ratio = found.ratio;
                let cost = rounded_quotient(ratio.weight(), ratio.time(), CYCLE_DIGITS)
                    .ok_or("the ratio, scaled to six decimal digits, overflows i64")?;
                let edges = found.cycle.edges.iter().map(|edge| edge.index()).collect();
                Outcome::Optimal {
                    solution: Solution::new(edges, cost).expect("a rounded ratio is finite"),
                    witness: (),
                }
            }
            MinRatioCycleOutcome::Infeasible { .. } => Outcome::Infeasible,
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

/// Returns `weight` / `divisor` × 10^`digits` rounded half-to-even, or `None` if that does
/// not fit in an `i64` or is `i64::MAX`, which is infinity. `divisor` must be positive.
fn rounded_quotient(weight: i64, divisor: i64, digits: u32) -> Option<i64> {
    let scaled = i128::from(weight) * 10_i128.pow(digits);
    let divisor = i128::from(divisor);
    let (floor, remainder) = (scaled.div_euclid(divisor), scaled.rem_euclid(divisor));
    let rounded = match (2 * remainder).cmp(&divisor) {
        Ordering::Less => floor,
        Ordering::Equal => floor + floor.rem_euclid(2),
        Ordering::Greater => floor + 1,
    };
    i64::try_from(rounded).ok().filter(|&cost| cost != i64::MAX)
}

fn sourceless_solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Builds the all-pairs instance and solves it with `solve`. It reports the distance matrix
/// as a proven optimum whose cost is the sum of its finite entries, or the instance as
/// infeasible. All of it counts towards the solve's time.
fn timed_all_pairs_report(
    file: &sp::WeightedDigraph,
    solve: impl FnOnce(&all_pairs::Instance<'_, i64>) -> Result<all_pairs::ShortestPathsOutcome<i64>, AllPairsError>,
) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
    let start = Instant::now();
    let instance = all_pairs::Instance::directed(&file.graph, &file.weights)?;
    let outcome = match solve(&instance)? {
        all_pairs::ShortestPathsOutcome::Optimal(paths) => optimal_distances(paths.distances)?,
        all_pairs::ShortestPathsOutcome::Infeasible { .. } => Outcome::Infeasible,
    };
    Ok(Report {
        outcome,
        statistics: Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        },
    })
}

/// Returns `distances` as a proven optimum whose cost is the sum of the finite ones.
fn optimal_distances(distances: Vec<i64>) -> Result<Outcome<i64, Vec<CostValue>>, FamilyError> {
    let sum = distance_sum(&distances).ok_or("the sum of the distances overflows i64")?;
    let certificate = distances.into_iter().map(RecordedCost::to_value).collect();
    Ok(Outcome::Optimal {
        solution: Solution::new(certificate, sum).expect("distance_sum is finite"),
        witness: (),
    })
}

fn solver_info(id: &str, source: NodeId) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([("source".to_owned(), (source.index() + 1).to_string())]),
        seed: None,
    }
}

/// Builds the instance and finds its distances with `distances`, which returns `None` if
/// the source reaches a negative cycle, or for [`DagPaths`] the graph has a cycle. It
/// reports the distances as a proven optimum whose cost is the sum of the finite ones, or
/// the instance as infeasible. All of it counts towards the
/// solve's time.
fn timed_report(
    file: &sp::WeightedDigraph,
    source: NodeId,
    distances: impl FnOnce(&Instance<'_, i64>) -> Result<Option<Vec<i64>>, FamilyError>,
) -> Result<Report<i64, Vec<CostValue>>, FamilyError> {
    let start = Instant::now();
    let instance = Instance::directed(&file.graph, &file.weights, source)?;
    let outcome = match distances(&instance)? {
        Some(distances) => optimal_distances(distances)?,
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
