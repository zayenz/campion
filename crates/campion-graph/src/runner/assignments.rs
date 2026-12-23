//! The adapters of assignments.

use std::iter;
use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::assignment::{self, AssignmentOutcome, CostedAssignment};
use crate::formats::asn;

/// Runs [`assignment::minimum_assignment`] on `p asn` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct ShortestAugmentingPath;

impl Adapter for ShortestAugmentingPath {
    type Instance = asn::Assignment;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.assignment")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<asn::Assignment, FamilyError> {
        Ok(asn::read(bytes)?)
    }

    fn digits(&self, _instance: &asn::Assignment) -> u32 {
        0
    }

    fn solve(&self, instance: &asn::Assignment, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let outcome = assignment::minimum_assignment(&instance.graph, &instance.sides, &instance.costs)?;
        let elapsed = start.elapsed();
        Ok(match outcome {
            AssignmentOutcome::Optimal(found) => {
                let ids = found.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, found.cost, elapsed)
            }
            AssignmentOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Runs [`assignment::bottleneck_assignment`] on `p asn` files, and records the
/// bottleneck as the cost.
#[derive(Debug, Clone, Copy, Default)]
pub struct BottleneckThreshold;

impl Adapter for BottleneckThreshold {
    type Instance = asn::Assignment;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn solver(&self) -> SolverInfo {
        solver_info("graph.bottleneck_assignment")
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<asn::Assignment, FamilyError> {
        Ok(asn::read(bytes)?)
    }

    fn digits(&self, _instance: &asn::Assignment) -> u32 {
        0
    }

    fn solve(&self, instance: &asn::Assignment, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let outcome = assignment::bottleneck_assignment(&instance.graph, &instance.sides, &instance.costs)?;
        let elapsed = start.elapsed();
        Ok(match outcome {
            AssignmentOutcome::Optimal(found) => {
                let ids = found.edges.iter().map(|edge| edge.index()).collect();
                optimal_report(ids, found.bottleneck, elapsed)
            }
            AssignmentOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Runs [`assignment::k_best_assignments`] on `p asn` files, and records the sum of the
/// costs as the cost.
#[derive(Debug, Clone, Copy)]
pub struct Murty {
    /// How many assignments to find, k. The default is [`Murty::DEFAULT_K`].
    pub k: usize,
}

impl Murty {
    /// The number of assignments to find when the caller gives none, as a manifest
    /// cannot.
    pub const DEFAULT_K: usize = 10;
}

impl Default for Murty {
    fn default() -> Self {
        Self { k: Self::DEFAULT_K }
    }
}

impl Adapter for Murty {
    type Instance = asn::Assignment;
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
        let mut solver = solver_info("graph.k_best_assignment");
        solver.configuration.insert("k".to_owned(), self.k.to_string());
        solver
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<asn::Assignment, FamilyError> {
        Ok(asn::read(bytes)?)
    }

    fn digits(&self, _instance: &asn::Assignment) -> u32 {
        0
    }

    fn solve(&self, instance: &asn::Assignment, _limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let start = Instant::now();
        let outcome = assignment::k_best_assignments(&instance.graph, &instance.sides, &instance.costs, self.k)?;
        let elapsed = start.elapsed();
        Ok(match outcome {
            AssignmentOutcome::Optimal(found) => optimal_report(listed_edges(&found), cost_sum(&found)?, elapsed),
            AssignmentOutcome::Infeasible { .. } => infeasible_report(elapsed),
        })
    }
}

/// Returns each assignment's edge count and then its edge ids, one after another.
fn listed_edges(assignments: &[CostedAssignment<i64>]) -> Vec<usize> {
    assignments
        .iter()
        .flat_map(|assignment| {
            let ids = assignment.edges.iter().map(|edge| edge.index());
            iter::once(assignment.edges.len()).chain(ids)
        })
        .collect()
}

/// Returns the sum of the costs, or an error if it overflows or reaches `i64::MAX`,
/// which is infinity.
fn cost_sum(assignments: &[CostedAssignment<i64>]) -> Result<i64, FamilyError> {
    let sum = assignments
        .iter()
        .try_fold(0_i64, |sum, assignment| sum.checked_add(assignment.cost))
        .filter(|&sum| sum != i64::MAX)
        .ok_or("the sum of the assignment costs overflows i64")?;
    Ok(sum)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A valid instance can hold assignments of nearly 2⁵⁹ each, so a long enough list
    /// overflows its sum, which this checks without building one.
    #[test]
    fn a_sum_of_costs_beyond_a_finite_cost_is_an_error() {
        let costed = |cost| CostedAssignment {
            edges: Vec::new(),
            cost,
        };

        assert_eq!(cost_sum(&[costed(-4), costed(9)]).unwrap(), 5);
        assert!(cost_sum(&[costed(i64::MAX - 1), costed(1)]).is_err());
        assert!(cost_sum(&[costed(i64::MAX - 1), costed(2)]).is_err());
    }
}
