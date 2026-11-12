//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_clique::Problem;
//! use campion_clique::runner::BruteForce;
//! use campion_core::Limits;
//!
//! let adapter = BruteForce { problem: Problem::MinVertexCover };
//! let record = campion_runner::run(&adapter, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! [`BruteForce`] runs the oracle on any of the three problems, and [`MaxClique`] runs
//! [`max_clique::solve`].
//!
//! The adapters read DIMACS `p edge` files, whatever the file's extension, and ignore the
//! edges' costs. The runner still needs an extension to exist, so generated instances use
//! `.dimacs`. The problem is in the record's solver configuration, as `max-clique`,
//! `max-independent-set` or `min-vertex-cover`.
//!
//! The certificate is the solution's nodes in ascending order, counting from zero, so file
//! node 1 is node 0. The cost is their number, the problem's objective value, which a
//! clique and an independent set maximise. The adapters honour [`Limits`], and a solve
//! that a limit stops is feasible or unknown, with no bound. A graph that the solver
//! refuses is an error, which the runner reports as a failed solve.

use std::collections::BTreeMap;

use campion_core::{Limits, Outcome, Report, Solution};
use campion_graph::NodeId;
use campion_graph::formats::edge::{self, WeightedGraph};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::model::{Instance, Problem};
use crate::{brute_force, max_clique};

/// Runs [`brute_force::solve`] on `p edge` files.
#[derive(Debug, Clone, Copy)]
pub struct BruteForce {
    /// The problem to solve. The default is [`Problem::MaxClique`].
    pub problem: Problem,
}

impl Default for BruteForce {
    fn default() -> Self {
        Self {
            problem: Problem::MaxClique,
        }
    }
}

impl Adapter for BruteForce {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("clique.brute_force", self.problem)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _file: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let report = brute_force::solve(&Instance::new(&file.graph, self.problem), limits)?;
        Ok(with_node_indices(report))
    }
}

/// Runs [`max_clique::solve`] on `p edge` files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaxClique;

impl Adapter for MaxClique {
    type Instance = WeightedGraph;
    type Cost = i64;
    type Assignment = Vec<usize>;

    fn solver(&self) -> SolverInfo {
        solver_info("clique.max_clique", Problem::MaxClique)
    }

    fn read(&self, _format: &str, bytes: &[u8]) -> Result<WeightedGraph, FamilyError> {
        Ok(edge::read(bytes)?)
    }

    fn digits(&self, _file: &WeightedGraph) -> u32 {
        0
    }

    fn solve(&self, file: &WeightedGraph, limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        Ok(with_node_indices(max_clique::solve(&file.graph, limits)))
    }
}

fn solver_info(id: &str, problem: Problem) -> SolverInfo {
    let problem = match problem {
        Problem::MaxClique => "max-clique",
        Problem::MaxIndependentSet => "max-independent-set",
        Problem::MinVertexCover => "min-vertex-cover",
    };
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([("problem".to_owned(), problem.to_owned())]),
        seed: None,
    }
}

/// Replaces each node of the report's solution by its index, which the record keeps.
fn with_node_indices(report: Report<i64, Vec<NodeId>>) -> Report<i64, Vec<usize>> {
    let indexed = |solution: Solution<i64, Vec<NodeId>>| {
        let nodes = solution.assignment().iter().map(|node| node.index()).collect();
        Solution::new(nodes, solution.cost()).expect("the cost was already finite")
    };
    let outcome = match report.outcome {
        Outcome::Optimal(solution) => Outcome::Optimal(indexed(solution)),
        Outcome::Feasible { solution, lower_bound } => Outcome::Feasible {
            solution: indexed(solution),
            lower_bound,
        },
        Outcome::Infeasible => Outcome::Infeasible,
        Outcome::Unknown { lower_bound } => Outcome::Unknown { lower_bound },
    };
    Report {
        outcome,
        statistics: report.statistics,
    }
}
