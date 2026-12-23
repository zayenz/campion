//! The adapter of 2-SAT.

use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::formats::cnf;
use crate::two_sat::{self, Formula, Satisfiability};

/// Runs [`two_sat::solve`] on `p cnf` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct AspvallPlassTarjan;

impl Adapter for AspvallPlassTarjan {
    type Instance = Formula;
    type Cost = i64;
    type Assignment = Vec<bool>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.two_sat")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<Formula, FamilyError> {
        Ok(cnf::read(bytes)?)
    }

    fn digits(&self, _instance: &Formula) -> u32 {
        0
    }

    fn solve(&self, formula: &Formula, _limits: Limits) -> Result<Report<i64, Vec<bool>>, FamilyError> {
        let start = Instant::now();
        let satisfiability = two_sat::solve(formula);
        let elapsed = start.elapsed();
        Ok(match satisfiability {
            Satisfiability::Satisfiable(assignment) => optimal_report(assignment, 0, elapsed),
            Satisfiability::Unsatisfiable(_) => infeasible_report(elapsed),
        })
    }
}
