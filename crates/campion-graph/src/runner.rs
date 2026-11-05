//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_graph::runner::Kruskal;
//!
//! let record = campion_runner::run(&Kruskal, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! The adapters read DIMACS `p edge` files, whatever the file's extension. The
//! runner still needs an extension to exist, so generated instances use
//! `.dimacs`. Their certificate is the chosen edge ids in ascending order, as the
//! file numbers them.
//!
//! The forest adapters report the forest's weight as the cost. [`HopcroftKarp`]
//! reports the matching's size, the problem's objective value, although the
//! problem maximises. An edge with an infinite cost is absent from a matching and
//! other finite costs have no effect, so a file can be bipartite only once its
//! infinite edges are gone. A graph with an odd cycle is an error, which the
//! runner reports as a failed solve.
//!
//! These algorithms run to completion, so they ignore [`Limits`] and their
//! outcome is always optimal. A spanning forest and an empty matching always
//! exist, so it is never infeasible. None counts search nodes, so
//! `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::error::Error;
use std::time::{Duration, Instant};

use campion_core::{Cost, Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::formats::edge::{self, WeightedGraph};
use crate::spanning::{self, Forest};
use crate::{EdgeId, Graph, brute_force, matching, two_colour};

/// Defines an adapter that reads `p edge` files and solves them with `$solve`.
macro_rules! forest_adapter {
    ($(#[$documentation:meta])* $name:ident, $id:literal, $solve:path) => {
        $(#[$documentation])*
        #[derive(Debug, Clone, Copy, Default)]
        pub struct $name;

        impl Adapter for $name {
            type Instance = WeightedGraph;
            type Cost = i64;
            type Assignment = Vec<usize>;

            fn solver(&self) -> SolverInfo {
                solver_info($id)
            }

            fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
                Ok(edge::read(bytes)?)
            }

            fn digits(&self, _instance: &WeightedGraph) -> u32 {
                0
            }

            fn solve(&self, instance: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
                timed_report(|| $solve(&instance.graph, &instance.weights))
            }
        }
    };
}

forest_adapter!(
    /// Runs [`spanning::minimum_spanning_forest`] on `p edge` files.
    Kruskal,
    "graph.kruskal",
    spanning::minimum_spanning_forest
);

forest_adapter!(
    /// Runs [`spanning::filter_kruskal`] on `p edge` files.
    FilterKruskal,
    "graph.filter_kruskal",
    spanning::filter_kruskal
);

forest_adapter!(
    /// Runs [`spanning::prim`] on `p edge` files.
    Prim,
    "graph.prim",
    spanning::prim
);

forest_adapter!(
    /// Runs [`brute_force::minimum_spanning_forest`] on `p edge` files.
    BruteForce,
    "graph.brute_force",
    brute_force::minimum_spanning_forest
);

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
        let ids: Vec<usize> = matching
            .edges
            .iter()
            .map(|edge| instance.file_edges[edge.index()].index())
            .collect();
        let size = ids.len() as i64;
        Ok(optimal_report(ids, size, elapsed))
    }
}

fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Times `solve` and reports its forest as a proven optimum.
fn timed_report<E: Error + Send + Sync + 'static>(
    solve: impl FnOnce() -> Result<Forest<i64>, E>,
) -> Result<Report<i64, Vec<usize>>, FamilyError> {
    let start = Instant::now();
    let forest = solve()?;
    let elapsed = start.elapsed();
    let ids = forest.edges.iter().map(|edge| edge.index()).collect();
    Ok(optimal_report(ids, forest.weight, elapsed))
}

/// Reports `ids` as a proven optimum of the finite `cost`, from an algorithm that
/// counts no search nodes.
fn optimal_report(ids: Vec<usize>, cost: i64, elapsed: Duration) -> Report<i64, Vec<usize>> {
    let solution = Solution::new(ids, cost).expect("a checked total or a matching's size is finite");
    Report {
        outcome: Outcome::Optimal(solution),
        statistics: Statistics { nodes: 0, elapsed },
    }
}
