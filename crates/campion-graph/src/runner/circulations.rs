//! The adapter of feasible circulations.

use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::circulation::{self, CirculationOutcome, Instance};
use crate::formats::min;

/// Runs [`circulation::solve`] on `p min` files, ignoring their costs.
#[derive(Debug, Clone, Copy, Default)]
pub struct Circulation;

impl Adapter for Circulation {
    type Instance = Instance;
    type Cost = i64;
    type Assignment = Vec<i64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.circulation")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Instance, FamilyError> {
        let network = min::read(bytes)?;
        Ok(Instance::new(
            network.graph,
            network.supplies,
            network.lower_bounds,
            network.capacities,
        )?)
    }

    fn digits(&self, _instance: &Instance) -> u32 {
        0
    }

    fn solve(&self, instance: &Instance, _limits: Limits) -> Result<Report<i64, Vec<i64>>, FamilyError> {
        let start = Instant::now();
        let outcome = circulation::solve(instance);
        let elapsed = start.elapsed();
        Ok(match outcome {
            CirculationOutcome::Feasible { flows } => optimal_report(flows, 0, elapsed),
            CirculationOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}
