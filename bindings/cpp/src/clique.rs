//! The `campion::clique` part of the bridge.
//!
//! Every solve takes the opaque `Graph` of `campion::graph`, and node ids cross as
//! `uint32_t` values. Each solve gives the set of nodes Rust computes, in ascending order,
//! with Rust's status, bound, direction and statistics. Proof logging stays in Rust and the command line.

use std::time::Duration;

use campion_clique::Problem;
use campion_clique::independent_set::ComponentTooLarge;
use campion_core::{Limits, Outcome, Report};
use campion_graph::NodeId;

impl From<ComponentTooLarge> for ffi::SolveError {
    fn from(_: ComponentTooLarge) -> Self {
        Self::ComponentTooLarge
    }
}

/// Returns the limits of a solve with at most `time_limit` seconds and `node_limit` search
/// nodes.
fn limits(time_limit: Option<f64>, node_limit: Option<u64>) -> Result<Limits, ffi::SolveError> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|_| ffi::SolveError::InvalidTimeLimit)?;
    Ok(Limits {
        time,
        nodes: node_limit,
    })
}

/// Returns what C++ reads of the report of a solver of `problem`.
fn outcome<W>(problem: Problem, report: Report<i64, Vec<NodeId>, W>) -> Box<ffi::Outcome> {
    let Report { outcome, statistics } = report;
    let bound = outcome.bound();
    let (status, solution) = match outcome {
        Outcome::Optimal { solution, .. } => (ffi::Status::Optimal, solution),
        Outcome::Feasible { solution, .. } => (ffi::Status::Feasible, solution),
        Outcome::Infeasible | Outcome::Unknown { .. } => {
            unreachable!("the clique solvers always keep a set of nodes")
        }
    };
    Box::new(ffi::Outcome {
        status,
        nodes: solution.assignment().iter().map(|node| node.index() as u32).collect(),
        bound,
        direction: problem.direction().into(),
        statistics: ffi::Statistics {
            nodes: statistics.nodes,
            elapsed: statistics.elapsed.as_secs_f64(),
        },
    })
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_clique_{0}"]
#[diplomat::attr(auto, namespace = "clique")]
pub mod ffi {
    // Diplomat would take the solver modules, imported by name, for duplicates of the
    // free functions below.
    use campion_clique::{self as solvers, Problem};

    use super::{limits, outcome};
    use crate::graph::ffi::Graph;
    use crate::guarded;

    /// How a solve ended. These solvers always keep a set of nodes, so a solve is never
    /// infeasible or unknown.
    pub enum Status {
        /// The solver proved that no set of nodes is better.
        Optimal,
        /// A time or node limit stopped the search, and the outcome holds the best set so
        /// far.
        Feasible,
    }

    /// Which way a solver's set size runs: up for maximum clique and independent set,
    /// down for minimum vertex cover.
    #[diplomat::enum_convert(campion_core::Direction)]
    pub enum Direction {
        /// Smaller sets are better.
        Minimise,
        /// Larger sets are better.
        Maximise,
    }

    /// Why a solve returned no outcome. A reached limit is an outcome and not an error.
    pub enum SolveError {
        /// The time limit is negative, not a number, or too large.
        InvalidTimeLimit,
        /// The kernel left a component with more nodes than the search takes. Only
        /// maximum independent set and minimum vertex cover refuse so.
        ComponentTooLarge,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// The effort a solve spent: search nodes, and elapsed time in seconds.
    pub struct Statistics {
        pub nodes: u64,
        pub elapsed: f64,
    }

    /// What a solve found: a set of nodes in ascending order, whether the solve proved it
    /// best, the proven bound on the best size in the problem's direction, if any, and that
    /// direction.
    #[diplomat::opaque]
    pub struct Outcome {
        pub(super) status: Status,
        pub(super) nodes: Vec<u32>,
        pub(super) bound: Option<i64>,
        pub(super) direction: Direction,
        pub(super) statistics: Statistics,
    }

    impl Outcome {
        pub fn status(&self) -> Status {
            self.status
        }

        pub fn nodes<'a>(&'a self) -> &'a [u32] {
            &self.nodes
        }

        /// Returns the proven bound on the best size: an upper bound when the problem
        /// maximises and a lower bound when it minimises. An optimal outcome's size is its
        /// own bound. A stopped maximum clique solve has the bound of its DSATUR colouring,
        /// and a stopped maximum independent set or minimum vertex cover solve has the
        /// bound of the linear relaxation or a clique partition.
        pub fn bound(&self) -> Option<i64> {
            self.bound
        }

        pub fn direction(&self) -> Direction {
            self.direction
        }

        pub fn statistics(&self) -> Statistics {
            let Statistics { nodes, elapsed } = self.statistics;
            Statistics { nodes, elapsed }
        }
    }

    /// Finds a maximum clique of `graph` within at most `time_limit` seconds and
    /// `node_limit` search nodes, or `std::nullopt` for no limit.
    pub fn max_clique(
        graph: &Graph,
        time_limit: Option<f64>,
        node_limit: Option<u64>,
    ) -> Result<Box<Outcome>, SolveError> {
        guarded(SolveError::Panic, || {
            let limits = limits(time_limit, node_limit)?;
            let report = solvers::max_clique::solve(&graph.0, limits);
            Ok(outcome(Problem::MaxClique, report))
        })
    }

    /// Finds a maximum independent set of `graph` under limits as `max_clique` takes them.
    pub fn max_independent_set(
        graph: &Graph,
        time_limit: Option<f64>,
        node_limit: Option<u64>,
    ) -> Result<Box<Outcome>, SolveError> {
        guarded(SolveError::Panic, || {
            let limits = limits(time_limit, node_limit)?;
            let report = solvers::independent_set::solve(&graph.0, limits)?;
            Ok(outcome(Problem::MaxIndependentSet, report))
        })
    }

    /// Finds a minimum vertex cover of `graph` under limits as `max_clique` takes them.
    pub fn min_vertex_cover(
        graph: &Graph,
        time_limit: Option<f64>,
        node_limit: Option<u64>,
    ) -> Result<Box<Outcome>, SolveError> {
        guarded(SolveError::Panic, || {
            let limits = limits(time_limit, node_limit)?;
            let report = solvers::vertex_cover::solve(&graph.0, limits)?;
            Ok(outcome(Problem::MinVertexCover, report))
        })
    }
}
