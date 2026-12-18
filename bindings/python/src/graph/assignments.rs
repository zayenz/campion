//! Forced-pair costs, bottleneck assignment and k-best assignment, which
//! `campion.graph` reaches through the `campion._campion.graph` module.
//!
//! A forced cost crosses as `None` where Rust's is infinite, so a pair that no complete
//! assignment can use stays apart from a finite but expensive one.

use campion_core::Cost;
use campion_graph::assignment::{
    self, AssignmentError, AssignmentOutcome, AssignmentWorkspace, DenseAssignmentWorkspace, DenseInstance, Instance,
};
use campion_graph::{NodeId, Sides};
use pyo3::IntoPyObjectExt;
use pyo3::buffer::PyUntypedBuffer;
use pyo3::exceptions::{PyOverflowError, PyTypeError, PyValueError};
use pyo3::prelude::*;

use super::{
    Costs, Graph, HallViolator, ID_RANGE, edge_array, native_buffer, node_array, read_costs, read_sides, value_error,
};

/// Solves the assignment of `graph` without the GIL and returns, per edge, the least
/// cost of a complete assignment that uses it, or `None` if none can.
#[pyfunction]
pub(crate) fn forced_pair_costs(
    py: Python<'_>,
    graph: &Graph,
    is_right: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let sides = read_sides(graph, is_right)?;
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => solve_forced_per_edge(py, graph, &sides, &costs),
        Costs::Float64(costs) => solve_forced_per_edge(py, graph, &sides, &costs),
    }
}

fn solve_forced_per_edge<'py, C>(py: Python<'py>, graph: &Graph, sides: &Sides, costs: &[C]) -> PyResult<Py<PyAny>>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let forced = py
        .detach(|| {
            let instance = Instance::new(&graph.0, sides, costs)?;
            let mut workspace = AssignmentWorkspace::new();
            workspace.solve(&instance);
            workspace.compute_forced_costs(&instance);
            Ok::<_, AssignmentError>(finite_or_none(workspace.forced_costs()))
        })
        .map_err(value_error)?;
    forced.into_py_any(py)
}

/// Solves the assignment of a cost matrix without the GIL and returns, per row and
/// column, the least cost of a complete assignment that uses that pair, or `None` if
/// none can.
#[pyfunction]
pub(crate) fn dense_forced_pair_costs(py: Python<'_>, costs: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let CostMatrix { rows, columns, costs } = read_cost_matrix(costs)?;
    match costs {
        Costs::Int64(costs) => solve_forced_per_pair(py, rows, columns, &costs),
        Costs::Float64(costs) => solve_forced_per_pair(py, rows, columns, &costs),
    }
}

fn solve_forced_per_pair<'py, C>(py: Python<'py>, rows: u32, columns: u32, costs: &[C]) -> PyResult<Py<PyAny>>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let forced = py
        .detach(|| {
            let instance = DenseInstance::new(rows, columns, costs)?;
            let mut workspace = DenseAssignmentWorkspace::new();
            workspace.solve(&instance);
            workspace.compute_forced_costs(&instance);
            Ok::<_, AssignmentError>(finite_or_none(workspace.forced_costs()))
        })
        .map_err(value_error)?;
    let width = columns as usize;
    let matrix: Vec<Vec<Option<C>>> = (0..rows as usize)
        .map(|row| forced[row * width..][..width].to_vec())
        .collect();
    matrix.into_py_any(py)
}

/// Returns each cost, or `None` for an infinite one.
fn finite_or_none<C: Cost>(costs: &[C]) -> Vec<Option<C>> {
    costs
        .iter()
        .map(|&cost| (!cost.is_infinite()).then_some(cost))
        .collect()
}

/// A cost matrix in row-major order.
struct CostMatrix {
    rows: u32,
    columns: u32,
    costs: Costs,
}

/// Reads a two-dimensional array of costs, whose dtype chooses the cost type as
/// [`read_costs`] does.
fn read_cost_matrix(values: &Bound<'_, PyAny>) -> PyResult<CostMatrix> {
    let py = values.py();
    if let Some(buffer) = native_buffer::<i64>(values) {
        let (rows, columns) = matrix_shape(&buffer)?;
        return Ok(CostMatrix {
            rows,
            columns,
            costs: Costs::Int64(buffer.to_vec(py)?),
        });
    }
    if let Some(buffer) = native_buffer::<f64>(values) {
        let (rows, columns) = matrix_shape(&buffer)?;
        return Ok(CostMatrix {
            rows,
            columns,
            costs: Costs::Float64(buffer.to_vec(py)?),
        });
    }
    Err(PyTypeError::new_err(
        "costs must have dtype int64 or float64, in the machine's byte order",
    ))
}

/// Returns the number of rows and columns of a matrix.
fn matrix_shape(buffer: &PyUntypedBuffer) -> PyResult<(u32, u32)> {
    let &[rows, columns] = buffer.shape() else {
        return Err(PyValueError::new_err(format!(
            "expected an array with 2 dimensions, not {}",
            buffer.dimensions()
        )));
    };
    let count = |length: usize| u32::try_from(length).map_err(|_| PyValueError::new_err(ID_RANGE));
    Ok((count(rows)?, count(columns)?))
}

/// An assignment of a graph whose largest pair cost is least, with the Hall set that
/// proves no assignment has a smaller one.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct BottleneckAssignment {
    edges: Py<PyAny>,
    bottleneck: Py<PyAny>,
    violator: Py<PyAny>,
}

/// Runs the threshold search of bottleneck assignment without the GIL.
#[pyfunction]
pub(crate) fn bottleneck_assignment(
    py: Python<'_>,
    graph: &Graph,
    is_right: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let sides = read_sides(graph, is_right)?;
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => solve_bottleneck(py, graph, &sides, &costs),
        Costs::Float64(costs) => solve_bottleneck(py, graph, &sides, &costs),
    }
}

fn solve_bottleneck<'py, C>(py: Python<'py>, graph: &Graph, sides: &Sides, costs: &[C]) -> PyResult<Py<PyAny>>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let outcome = py
        .detach(|| assignment::bottleneck_assignment(&graph.0, sides, costs))
        .map_err(value_error)?;
    match outcome {
        AssignmentOutcome::Optimal(found) => BottleneckAssignment {
            edges: edge_array(py, &found.edges)?,
            bottleneck: found.bottleneck.into_py_any(py)?,
            violator: node_array(py, &found.violator)?,
        }
        .into_py_any(py),
        AssignmentOutcome::Infeasible { violator } => hall_violator(py, &violator),
    }
}

/// One of the cheapest assignments of a graph, which `k_best_assignments` lists.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct CostedAssignment {
    edges: Py<PyAny>,
    cost: Py<PyAny>,
}

/// Runs Murty's partitioning without the GIL, and returns the `k` cheapest
/// assignments as a list.
#[pyfunction]
pub(crate) fn k_best_assignments(
    py: Python<'_>,
    graph: &Graph,
    is_right: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
    k: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let k: usize = k.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyOverflowError>(py) {
            PyValueError::new_err("k must be a non-negative integer")
        } else {
            error
        }
    })?;
    let sides = read_sides(graph, is_right)?;
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => solve_k_best(py, graph, &sides, &costs, k),
        Costs::Float64(costs) => solve_k_best(py, graph, &sides, &costs, k),
    }
}

fn solve_k_best<'py, C>(py: Python<'py>, graph: &Graph, sides: &Sides, costs: &[C], k: usize) -> PyResult<Py<PyAny>>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let outcome = py
        .detach(|| assignment::k_best_assignments(&graph.0, sides, costs, k))
        .map_err(value_error)?;
    match outcome {
        AssignmentOutcome::Optimal(found) => {
            let listed = found.into_iter().map(|assignment| {
                Py::new(
                    py,
                    CostedAssignment {
                        edges: edge_array(py, &assignment.edges)?,
                        cost: assignment.cost.into_py_any(py)?,
                    },
                )
            });
            listed.collect::<PyResult<Vec<_>>>()?.into_py_any(py)
        }
        AssignmentOutcome::Infeasible { violator } => hall_violator(py, &violator),
    }
}

fn hall_violator(py: Python<'_>, violator: &[NodeId]) -> PyResult<Py<PyAny>> {
    HallViolator {
        nodes: node_array(py, violator)?,
    }
    .into_py_any(py)
}
