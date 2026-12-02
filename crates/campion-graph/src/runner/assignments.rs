//! The adapters of assignments.

use std::time::Instant;

use campion_core::{Direction, Limits, Report};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use super::{infeasible_report, optimal_report, solver_info};
use crate::assignment::{self, AssignmentOutcome};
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
