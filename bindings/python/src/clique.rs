//! The `campion._campion.clique` module, which `campion.clique` wraps.
//!
//! It takes the `Graph` of `campion._campion.graph` directly, and each solve runs without
//! the GIL.

use std::time::Duration;

use campion_clique as solvers;
use campion_clique::independent_set::ComponentTooLarge;
use campion_core::{Limits, Outcome, Report};
use campion_graph::NodeId;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::graph::{Graph, node_array, value_error};

/// How a solve ended. These solvers always keep a set of nodes, so a solve is never
/// infeasible or unknown.
#[pyclass(eq, frozen, module = "campion.clique")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Optimal,
    Feasible,
}

/// The effort a solve spent: search nodes, and elapsed time in seconds.
#[pyclass(frozen, get_all, module = "campion.clique")]
#[derive(Clone, Copy)]
struct Statistics {
    nodes: u64,
    elapsed: f64,
}

/// What a solve found: a set of nodes in ascending order, and whether the solve proved it
/// best.
#[pyclass(frozen, get_all, name = "Result", module = "campion.clique")]
struct SolveResult {
    status: Status,
    nodes: Py<PyAny>,
    statistics: Statistics,
}

impl SolveResult {
    fn new(py: Python<'_>, report: Report<i64, Vec<NodeId>>) -> PyResult<Self> {
        let Report { outcome, statistics } = report;
        let (status, solution) = match outcome {
            Outcome::Optimal(solution) => (Status::Optimal, solution),
            Outcome::Feasible { solution, .. } => (Status::Feasible, solution),
            Outcome::Infeasible | Outcome::Unknown { .. } => {
                unreachable!("the clique solvers always keep a set of nodes")
            }
        };
        Ok(Self {
            status,
            nodes: node_array(py, solution.assignment())?,
            statistics: Statistics {
                nodes: statistics.nodes,
                elapsed: statistics.elapsed.as_secs_f64(),
            },
        })
    }
}

/// Returns the limits of a solve with at most `time_limit` seconds and `node_limit` search
/// nodes.
fn limits(time_limit: Option<f64>, node_limit: Option<u64>) -> PyResult<Limits> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|error| PyValueError::new_err(format!("invalid time limit: {error}")))?;
    Ok(Limits {
        time,
        nodes: node_limit,
    })
}

/// Runs the maximum clique branch and bound without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, time_limit=None, node_limit=None))]
fn max_clique(
    py: Python<'_>,
    graph: &Graph,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> PyResult<SolveResult> {
    let limits = limits(time_limit, node_limit)?;
    SolveResult::new(py, py.detach(|| solvers::max_clique::solve(&graph.0, limits)))
}

/// `independent_set::solve` or `vertex_cover::solve`.
type ComponentSolver = fn(&campion_graph::Graph, Limits) -> Result<Report<i64, Vec<NodeId>>, ComponentTooLarge>;

/// Runs a solver that reduces the graph to components of a bounded size, without the GIL.
fn solve_components(
    py: Python<'_>,
    graph: &Graph,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
    solve: ComponentSolver,
) -> PyResult<SolveResult> {
    let limits = limits(time_limit, node_limit)?;
    let report = py.detach(|| solve(&graph.0, limits)).map_err(value_error)?;
    SolveResult::new(py, report)
}

/// Runs the maximum independent set solver without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, time_limit=None, node_limit=None))]
fn max_independent_set(
    py: Python<'_>,
    graph: &Graph,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> PyResult<SolveResult> {
    solve_components(py, graph, time_limit, node_limit, solvers::independent_set::solve)
}

/// Runs the minimum vertex cover solver without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, time_limit=None, node_limit=None))]
fn min_vertex_cover(
    py: Python<'_>,
    graph: &Graph,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> PyResult<SolveResult> {
    solve_components(py, graph, time_limit, node_limit, solvers::vertex_cover::solve)
}

#[pymodule(gil_used = false)]
pub mod clique {
    #[pymodule_export]
    use super::{SolveResult, Statistics, Status, max_clique, max_independent_set, min_vertex_cover};
}
