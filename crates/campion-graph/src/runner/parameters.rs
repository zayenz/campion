//! The adapters of cores, colourings, chordality and tree decompositions.

use std::collections::BTreeMap;
use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{bounded_report, infeasible_report, optimal_report, solver_info};
use crate::chordal;
use crate::formats;
use crate::formats::edge;
use crate::{Graph, colouring, degeneracy, edge_colouring, tree_decomposition};

/// Runs [`degeneracy::core_decomposition`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BatageljZaversnik;

impl Adapter for BatageljZaversnik {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.degeneracy")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let cores = degeneracy::core_decomposition(graph);
        let elapsed = start.elapsed();
        let order = cores.order.iter().map(|node| node.index() as u32);
        let certificate = cores.core_numbers.iter().copied().chain(order).collect();
        Ok(optimal_report(certificate, i64::from(cores.degeneracy), elapsed))
    }
}

/// Runs a greedy [`colouring`] heuristic on `p edge` files, and [`colouring::greedy_clique`]
/// for a lower bound. Its id is `graph.dsatur` whatever the heuristic, and the record's
/// solver configuration holds the heuristic. Finding the clique counts towards the
/// solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub enum GreedyColouring {
    /// Runs [`colouring::dsatur`].
    #[default]
    Dsatur,
    /// Runs [`colouring::largest_first`].
    LargestFirst,
    /// Runs [`colouring::smallest_last`].
    SmallestLast,
    /// Runs [`colouring::rlf`].
    Rlf,
}

impl Adapter for GreedyColouring {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        let heuristic = match self {
            Self::Dsatur => "dsatur",
            Self::LargestFirst => "largest_first",
            Self::SmallestLast => "smallest_last",
            Self::Rlf => "rlf",
        };
        SolverInfo {
            configuration: BTreeMap::from([("algorithm".to_owned(), heuristic.to_owned())]),
            ..solver_info("graph.dsatur")
        }
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let found = match self {
            Self::Dsatur => colouring::dsatur(graph),
            Self::LargestFirst => colouring::largest_first(graph),
            Self::SmallestLast => colouring::smallest_last(graph),
            Self::Rlf => colouring::rlf(graph),
        };
        let clique = colouring::greedy_clique(graph);
        let elapsed = start.elapsed();

        let lower_bound = clique.len() as i64;
        let colour_count = i64::from(found.colour_count);
        let clique_nodes = clique.iter().map(|node| node.index() as u32);
        let certificate = found.colours.into_iter().chain(clique_nodes).collect();
        Ok(bounded_report(certificate, colour_count, lower_bound, elapsed))
    }
}

/// Runs [`edge_colouring::colour_edges`], Misra and Gries's algorithm or, on a bipartite
/// graph, alternating paths, on the graph layouts that [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct MisraGries;

impl Adapter for MisraGries {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.edge_colouring")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let found = edge_colouring::colour_edges(graph)?;
        let elapsed = start.elapsed();

        // A self-loop has no colour.
        let certificate = found
            .colours
            .iter()
            .map(|colour| colour.map_or(-1, i64::from))
            .collect();
        let (colour_count, lower_bound) = (i64::from(found.colour_count), i64::from(found.maximum_degree));
        Ok(bounded_report(certificate, colour_count, lower_bound, elapsed))
    }
}

/// Runs [`chordal::recognise`], maximum cardinality search, on `p edge` files, and finds
/// a maximum clique of a chordal graph. Finding the clique counts towards the solve's
/// time.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaximumCardinalitySearch;

impl Adapter for MaximumCardinalitySearch {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.chordal")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(edge::read(bytes)?.graph)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let found = chordal::recognise(graph).map(|order| (order.maximum_clique(), order));
        let elapsed = start.elapsed();
        let Ok((clique, order)) = found else {
            return Ok(infeasible_report(elapsed));
        };
        let clique_size = clique.len() as i64;
        let certificate = order
            .order()
            .iter()
            .chain(&clique)
            .map(|node| node.index() as u32)
            .collect();
        Ok(optimal_report(certificate, clique_size, elapsed))
    }
}

/// Runs a greedy elimination heuristic of [`tree_decomposition`] on the graph layouts that
/// [`formats::read_graph`] reads, such as `p edge` and PACE `.gr` files, and reports the
/// larger of [`degeneracy::core_decomposition`] and [`tree_decomposition::minor_min_width`]
/// as a lower bound on the treewidth. Each heuristic has its own id. Finding the bounds
/// counts towards the solve's time.
#[derive(Debug, Clone, Copy, Default)]
pub enum GreedyElimination {
    /// Runs [`tree_decomposition::min_fill`], with the id `graph.min_fill`.
    #[default]
    MinFill,
    /// Runs [`tree_decomposition::min_degree`], with the id `graph.min_degree`.
    MinDegree,
}

impl GreedyElimination {
    /// Runs the heuristic on `graph`, as [`solve`](Adapter::solve) does.
    pub fn eliminate(self, graph: &Graph) -> tree_decomposition::Elimination {
        match self {
            Self::MinFill => tree_decomposition::min_fill(graph),
            Self::MinDegree => tree_decomposition::min_degree(graph),
        }
    }
}

impl Adapter for GreedyElimination {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u32>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info(match self {
            Self::MinFill => "graph.min_fill",
            Self::MinDegree => "graph.min_degree",
        })
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let elimination = self.eliminate(graph);
        let degeneracy = degeneracy::core_decomposition(graph).degeneracy;
        let lower_bound = degeneracy.max(tree_decomposition::minor_min_width(graph).bound);
        let elapsed = start.elapsed();

        let width = i64::from(elimination.decomposition.width());
        let certificate = elimination.order.iter().map(|node| node.index() as u32).collect();
        Ok(bounded_report(certificate, width, i64::from(lower_bound), elapsed))
    }
}
