//! The adapters of network measures.

use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{finite_cost, optimal_report, solver_info};
use crate::formats;
use crate::{Graph, SimpleGraph, maximal_cliques, triangles, truss};

/// Runs [`triangles::count`], the edge iterator, on the graph layouts that
/// [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct EdgeIterator;

impl Adapter for EdgeIterator {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.triangles")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        let counts = triangles::count(&SimpleGraph::new(graph));
        let elapsed = start.elapsed();
        Ok(optimal_report(counts.per_node, finite_cost(counts.total)?, elapsed))
    }
}

/// Runs [`truss::truss_decomposition`], Wang and Cheng's peeling, on the graph layouts
/// that [`formats::read_graph`] reads.
#[derive(Debug, Clone, Copy, Default)]
pub struct WangCheng;

impl Adapter for WangCheng {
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
        solver_info("graph.k_truss")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let decomposition = truss::truss_decomposition(&SimpleGraph::new(graph));
        let elapsed = start.elapsed();
        let truss_numbers = decomposition.truss_numbers.iter().map(|number| number.unwrap_or(0));
        let order = decomposition.order.iter().flatten().map(|node| node.index() as u32);
        let certificate = truss_numbers.chain(order).collect();
        Ok(optimal_report(certificate, i64::from(decomposition.max_truss), elapsed))
    }
}

/// Runs [`maximal_cliques::enumerate`], Bron and Kerbosch's search with Tomita's pivot in
/// a degeneracy order, on the graph layouts that [`formats::read_graph`] reads. It counts
/// the cliques by size as they arrive and keeps none of them.
#[derive(Debug, Clone, Copy, Default)]
pub struct BronKerbosch;

impl Adapter for BronKerbosch {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<u64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.maximal_cliques")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _instance: &Graph) -> u32 {
        0
    }

    fn solve(&self, graph: &Graph, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        // The number of maximal cliques of each size, indexed by the size.
        let mut counts_by_size: Vec<u64> = Vec::new();
        let flow = maximal_cliques::enumerate(graph, |clique| {
            if counts_by_size.len() <= clique.len() {
                counts_by_size.resize(clique.len() + 1, 0);
            }
            counts_by_size[clique.len()] += 1;
            ControlFlow::Continue(())
        });
        let elapsed = start.elapsed();
        debug_assert_eq!(flow, ControlFlow::Continue(()), "the visitor never stops");
        let total: u64 = counts_by_size.iter().sum();
        Ok(optimal_report(counts_by_size, finite_cost(total)?, elapsed))
    }
}
