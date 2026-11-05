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
//! Both adapters read DIMACS `p edge` files, whatever the file's extension. The
//! runner still needs an extension to exist, so generated instances use
//! `.dimacs`. Their certificate is the forest's edge ids in ascending order, and
//! they report the forest's weight as the cost.
//!
//! These algorithms run to completion, so they ignore [`Limits`] and their
//! outcome is always optimal. A spanning forest always exists, so it is never
//! infeasible. Neither counts search nodes, so `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::error::Error;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::brute_force;
use crate::formats::edge::{self, WeightedGraph};
use crate::spanning::{self, Forest};

/// Runs [`spanning::minimum_spanning_forest`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct Kruskal;

impl Adapter for Kruskal {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.kruskal")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        timed_report(|| spanning::minimum_spanning_forest(&instance.graph, &instance.weights))
    }
}

/// Runs [`brute_force::minimum_spanning_forest`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce;

impl Adapter for BruteForce {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("graph.brute_force")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _instance: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, instance: &WeightedGraph, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        timed_report(|| brute_force::minimum_spanning_forest(&instance.graph, &instance.weights))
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
    let solution = Solution::new(ids, forest.weight).expect("a forest's checked total is finite");
    Ok(Report {
        outcome: Outcome::Optimal(solution),
        statistics: Statistics { nodes: 0, elapsed },
    })
}
