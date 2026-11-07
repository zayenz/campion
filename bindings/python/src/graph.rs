//! The `campion._campion.graph` module, which `campion.graph` wraps.
//!
//! Ids and weights cross as plain arrays. Inputs are copied, so a solve can run
//! without the GIL while other Python threads change the caller's arrays.

use std::fmt::Display;
use std::sync::Arc;

use campion_core::Cost;
use campion_graph::spanning;
use pyo3::IntoPyObjectExt;
use pyo3::buffer::{Element, PyBuffer, PyUntypedBuffer};
use pyo3::exceptions::{PyOverflowError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

const ID_RANGE: &str = "node ids and counts must fit in 32 bits";

fn value_error(error: impl Display) -> PyErr {
    PyValueError::new_err(error.to_string())
}

/// Reports an integer that does not fit in 32 bits as a `ValueError`, like any
/// other id that is out of range.
fn id_range_error(py: Python<'_>, error: PyErr) -> PyErr {
    if error.is_instance_of::<PyOverflowError>(py) {
        PyValueError::new_err(ID_RANGE)
    } else {
        error
    }
}

/// Returns `values` as a buffer of `T`, if it is one in the machine's byte order.
///
/// `PyBuffer` alone would misread a big-endian array on a little-endian machine,
/// because PyO3 0.30 takes the format prefix `>` to mean little-endian. NumPy
/// writes no prefix for the machine's own order, so refusing `>` is right on
/// either kind of machine.
fn native_buffer<T: Element>(values: &Bound<'_, PyAny>) -> Option<PyBuffer<T>> {
    let buffer = PyBuffer::get(values).ok()?;
    (!buffer.format().to_bytes().starts_with(b">")).then_some(buffer)
}

/// Refuses an array that is not one-dimensional, whatever its element type.
fn check_one_dimension(values: &Bound<'_, PyAny>) -> PyResult<()> {
    let Ok(buffer) = PyUntypedBuffer::get(values) else {
        return Ok(());
    };
    match buffer.dimensions() {
        1 => Ok(()),
        dimensions => Err(PyValueError::new_err(format!(
            "expected an array with 1 dimension, not {dimensions}"
        ))),
    }
}

/// Reads node ids. The usual array types are read directly, and any other
/// sequence of integers one element at a time. Other values are not cast.
fn read_node_ids(values: &Bound<'_, PyAny>) -> PyResult<Vec<u32>> {
    let py = values.py();
    check_one_dimension(values)?;
    if let Some(buffer) = native_buffer::<u32>(values) {
        return buffer.to_vec(py);
    }
    if let Some(buffer) = native_buffer::<i64>(values) {
        let ids = buffer.to_vec(py)?.into_iter().map(u32::try_from);
        return ids
            .collect::<Result<_, _>>()
            .map_err(|_| PyValueError::new_err(ID_RANGE));
    }
    values.extract().map_err(|error| id_range_error(py, error))
}

/// One weight per edge. The dtype of the caller's array chooses the cost type.
enum Weights {
    Int64(Vec<i64>),
    Float64(Vec<f64>),
}

fn read_weights(values: &Bound<'_, PyAny>) -> PyResult<Weights> {
    let py = values.py();
    check_one_dimension(values)?;
    if let Some(buffer) = native_buffer::<i64>(values) {
        return buffer.to_vec(py).map(Weights::Int64);
    }
    if let Some(buffer) = native_buffer::<f64>(values) {
        return buffer.to_vec(py).map(Weights::Float64);
    }
    Err(PyTypeError::new_err(
        "weights must have dtype int64 or float64, in the machine's byte order",
    ))
}

/// Returns `ids` as a read-only NumPy `int64` array, with no Python object per id.
fn id_array<'py>(py: Python<'py>, ids: impl Iterator<Item = i64>) -> PyResult<Bound<'py, PyAny>> {
    let bytes: Vec<u8> = ids.flat_map(i64::to_ne_bytes).collect();
    py.import("numpy")?
        .call_method1("frombuffer", (PyBytes::new(py, &bytes), "int64"))
}

/// An undirected multigraph, which never changes once it is built.
#[pyclass(frozen, module = "campion.graph")]
struct Graph(Arc<campion_graph::Graph>);

#[pymethods]
impl Graph {
    #[new]
    fn new(node_count: &Bound<'_, PyAny>, sources: &Bound<'_, PyAny>, targets: &Bound<'_, PyAny>) -> PyResult<Self> {
        let count = node_count
            .extract()
            .map_err(|error| id_range_error(node_count.py(), error))?;
        let graph = campion_graph::Graph::from_edges(count, &read_node_ids(sources)?, &read_node_ids(targets)?);
        graph.map(|graph| Self(Arc::new(graph))).map_err(value_error)
    }

    #[getter]
    fn node_count(&self) -> u32 {
        self.0.node_count()
    }

    #[getter]
    fn edge_count(&self) -> u32 {
        self.0.edge_count()
    }
}

/// A minimum spanning forest: its edge ids in ascending order and their total
/// weight.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Forest {
    edges: Py<PyAny>,
    weight: Py<PyAny>,
}

fn solve_forest<'py, C>(py: Python<'py>, graph: &Graph, weights: &[C]) -> PyResult<Forest>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let forest = py
        .detach(|| spanning::minimum_spanning_forest(&graph.0, weights))
        .map_err(value_error)?;
    let edges = forest.edges.iter().map(|edge| edge.index() as i64);
    Ok(Forest {
        edges: id_array(py, edges)?.unbind(),
        weight: forest.weight.into_py_any(py)?,
    })
}

/// Runs Kruskal's algorithm without the GIL.
#[pyfunction]
fn minimum_spanning_forest(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<Forest> {
    match read_weights(weights)? {
        Weights::Int64(weights) => solve_forest(py, graph, &weights),
        Weights::Float64(weights) => solve_forest(py, graph, &weights),
    }
}

#[pymodule(gil_used = false)]
pub mod graph {
    #[pymodule_export]
    const INF: i64 = <i64 as super::Cost>::INFINITY;

    #[pymodule_export]
    use super::{Forest, Graph, minimum_spanning_forest};
}
