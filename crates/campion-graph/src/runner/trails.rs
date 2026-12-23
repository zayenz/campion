//! The adapter of Euler trails.

use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::euler::{self, EulerOutcome, Instance};
use crate::formats;

/// Runs [`euler::solve`] on `p edge` files as graphs and `p sp` files as digraphs.
#[derive(Debug, Clone, Copy, Default)]
pub struct Hierholzer;

impl Adapter for Hierholzer {
    type Instance = Instance;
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
        solver_info("graph.euler")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        match formats::read(bytes)? {
            formats::Instance::Edge(file) => Ok(Instance::Undirected(file.graph)),
            formats::Instance::ShortestPath(file) => Ok(Instance::Directed(file.graph)),
            _ => Err("expected a `p edge` or `p sp` file".into()),
        }
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<u32>>, FamilyError> {
        let start = Instant::now();
        let outcome = euler::solve(instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            EulerOutcome::Circuit(trail) | EulerOutcome::Trail(trail) => {
                let edge_count = trail.len() as i64;
                let arcs = trail.iter().map(|arc| arc.index() as u32).collect();
                optimal_report(arcs, edge_count, elapsed)
            }
            EulerOutcome::Obstruction(_) => infeasible_report(elapsed),
        })
    }
}
