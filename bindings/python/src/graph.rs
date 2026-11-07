//! The `campion._campion.graph` module, which `campion.graph` wraps.
//!
//! Ids and costs cross as plain arrays. Inputs are copied, so a solve can run
//! without the GIL while other Python threads change the caller's arrays.

use std::fmt::Display;
use std::sync::Arc;

use campion_core::Cost;
use campion_graph::cut::{self, CutOutcome};
use campion_graph::cut_tree;
use campion_graph::flow::{self, FlowOutcome};
use campion_graph::{NodeId, spanning};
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

/// Reads one node id or count, which must be an integer that fits in 32 bits.
fn read_u32(value: &Bound<'_, PyAny>) -> PyResult<u32> {
    value.extract().map_err(|error| id_range_error(value.py(), error))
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
    let Some(dimensions) = dimensions(values) else {
        return Ok(());
    };
    match dimensions {
        1 => Ok(()),
        dimensions => Err(PyValueError::new_err(format!(
            "expected an array with 1 dimension, not {dimensions}"
        ))),
    }
}

/// Returns the number of dimensions of an array, or `None` for a value that is
/// not one.
///
/// PyO3 refuses a buffer without a shape, which is how NumPy shares a
/// zero-dimensional array, so such an array is asked for its `ndim` instead.
fn dimensions(values: &Bound<'_, PyAny>) -> Option<usize> {
    match PyUntypedBuffer::get(values) {
        Ok(buffer) => Some(buffer.dimensions()),
        Err(_) => values.getattr("ndim").ok()?.extract().ok(),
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

/// One cost per edge, a weight or a capacity. The dtype of the caller's array
/// chooses the cost type.
enum Costs {
    Int64(Vec<i64>),
    Float64(Vec<f64>),
}

/// Reads costs, whose role `name` gives in the error for another dtype.
fn read_costs(values: &Bound<'_, PyAny>, name: &str) -> PyResult<Costs> {
    let py = values.py();
    check_one_dimension(values)?;
    if let Some(buffer) = native_buffer::<i64>(values) {
        return buffer.to_vec(py).map(Costs::Int64);
    }
    if let Some(buffer) = native_buffer::<f64>(values) {
        return buffer.to_vec(py).map(Costs::Float64);
    }
    Err(PyTypeError::new_err(format!(
        "{name} must have dtype int64 or float64, in the machine's byte order"
    )))
}

/// An element of a NumPy array that this module returns.
trait ArrayElement: Copy {
    /// The NumPy dtype, in the machine's byte order.
    const DTYPE: &'static str;

    fn append_bytes(self, bytes: &mut Vec<u8>);
}

impl ArrayElement for i64 {
    const DTYPE: &'static str = "int64";

    fn append_bytes(self, bytes: &mut Vec<u8>) {
        bytes.extend(self.to_ne_bytes());
    }
}

impl ArrayElement for f64 {
    const DTYPE: &'static str = "float64";

    fn append_bytes(self, bytes: &mut Vec<u8>) {
        bytes.extend(self.to_ne_bytes());
    }
}

impl ArrayElement for bool {
    const DTYPE: &'static str = "bool";

    fn append_bytes(self, bytes: &mut Vec<u8>) {
        bytes.push(u8::from(self));
    }
}

/// Returns `values` as a read-only NumPy array, with no Python object per element.
fn numpy_array<'py, T: ArrayElement>(py: Python<'py>, values: impl IntoIterator<Item = T>) -> PyResult<Py<PyAny>> {
    let mut bytes = Vec::new();
    values.into_iter().for_each(|value| value.append_bytes(&mut bytes));
    let array = py
        .import("numpy")?
        .call_method1("frombuffer", (PyBytes::new(py, &bytes), T::DTYPE))?;
    Ok(array.unbind())
}

/// Returns ids as a read-only NumPy `int64` array.
fn id_array(py: Python<'_>, ids: impl Iterator<Item = usize>) -> PyResult<Py<PyAny>> {
    numpy_array(py, ids.map(|id| id as i64))
}

/// An undirected multigraph, which never changes once it is built.
#[pyclass(frozen, module = "campion.graph")]
struct Graph(Arc<campion_graph::Graph>);

#[pymethods]
impl Graph {
    #[new]
    fn new(node_count: &Bound<'_, PyAny>, sources: &Bound<'_, PyAny>, targets: &Bound<'_, PyAny>) -> PyResult<Self> {
        let graph = campion_graph::Graph::from_edges(
            read_u32(node_count)?,
            &read_node_ids(sources)?,
            &read_node_ids(targets)?,
        );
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

/// A directed multigraph, which never changes once it is built. Each edge runs
/// from its source to its target.
#[pyclass(frozen, module = "campion.graph")]
struct Digraph(Arc<campion_graph::Digraph>);

#[pymethods]
impl Digraph {
    #[new]
    fn new(node_count: &Bound<'_, PyAny>, sources: &Bound<'_, PyAny>, targets: &Bound<'_, PyAny>) -> PyResult<Self> {
        let graph = campion_graph::Digraph::from_edges(
            read_u32(node_count)?,
            &read_node_ids(sources)?,
            &read_node_ids(targets)?,
        );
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
    Ok(Forest {
        edges: id_array(py, forest.edges.iter().map(|edge| edge.index()))?,
        weight: forest.weight.into_py_any(py)?,
    })
}

/// Runs Kruskal's algorithm without the GIL.
#[pyfunction]
fn minimum_spanning_forest(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<Forest> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_forest(py, graph, &weights),
        Costs::Float64(weights) => solve_forest(py, graph, &weights),
    }
}

/// A maximum flow, with the two closest minimum cuts that certify it.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct MaximumFlow {
    flows: Py<PyAny>,
    value: Py<PyAny>,
    closest_to_source: Py<PyAny>,
    closest_to_sink: Py<PyAny>,
    is_cut_unique: bool,
    phases: u32,
}

/// The arcs of a path of infinite capacity from the source to the sink, which
/// every s-t cut crosses.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct InfinitePath {
    arcs: Py<PyAny>,
}

/// Either kind of graph, which a flow accepts.
#[derive(FromPyObject)]
enum Network<'py> {
    Directed(Bound<'py, Digraph>),
    Undirected(Bound<'py, Graph>),
}

fn solve_flow<'py, C>(
    py: Python<'py>,
    network: &Network<'_>,
    capacities: &[C],
    source: NodeId,
    sink: NodeId,
) -> PyResult<Py<PyAny>>
where
    C: Cost + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    let instance = match network {
        Network::Directed(graph) => flow::Instance::directed(&graph.get().0, capacities, source, sink),
        Network::Undirected(graph) => flow::Instance::undirected(&graph.get().0, capacities, source, sink),
    }
    .map_err(value_error)?;
    match py.detach(|| flow::maximum_flow(&instance)) {
        FlowOutcome::Optimal(found) => MaximumFlow {
            flows: numpy_array(py, found.flows)?,
            value: found.value.into_py_any(py)?,
            closest_to_source: numpy_array(py, found.closest_to_source)?,
            closest_to_sink: numpy_array(py, found.closest_to_sink)?,
            is_cut_unique: found.is_cut_unique,
            phases: found.phases,
        }
        .into_py_any(py),
        FlowOutcome::Infeasible { path } => InfinitePath {
            arcs: id_array(py, path.iter().map(|arc| arc.index()))?,
        }
        .into_py_any(py),
    }
}

/// Runs Dinitz's algorithm without the GIL.
#[pyfunction]
fn maximum_flow(
    py: Python<'_>,
    graph: Network<'_>,
    capacities: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
    sink: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(capacities, "capacities")?;
    let (source, sink) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(sink)?));
    match costs {
        Costs::Int64(capacities) => solve_flow(py, &graph, &capacities, source, sink),
        Costs::Float64(capacities) => solve_flow(py, &graph, &capacities, source, sink),
    }
}

/// A global minimum cut: per node, whether it is on the side without node 0, and
/// the cut's value.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct GlobalCut {
    side: Py<PyAny>,
    value: Py<PyAny>,
}

/// Infinite edges that form a spanning tree, so every cut crosses one.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct InfiniteEdges {
    edges: Py<PyAny>,
}

fn solve_global_cut<'py, C>(py: Python<'py>, graph: &Graph, weights: &[C]) -> PyResult<Py<PyAny>>
where
    C: Cost + Send + Sync + IntoPyObject<'py>,
{
    let instance = cut::Instance::new(&graph.0, weights).map_err(value_error)?;
    match py.detach(|| cut::global_minimum_cut(&instance)) {
        CutOutcome::Optimal(found) => GlobalCut {
            side: numpy_array(py, found.side)?,
            value: found.value.into_py_any(py)?,
        }
        .into_py_any(py),
        CutOutcome::Infeasible { edges } => InfiniteEdges {
            edges: id_array(py, edges.iter().map(|edge| edge.index()))?,
        }
        .into_py_any(py),
    }
}

/// Runs Stoer and Wagner's algorithm without the GIL.
#[pyfunction]
fn global_minimum_cut(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_global_cut(py, graph, &weights),
        Costs::Float64(weights) => solve_global_cut(py, graph, &weights),
    }
}

/// A cut tree of either cost type.
enum Tree {
    Int64(cut_tree::CutTree<i64>),
    Float64(cut_tree::CutTree<f64>),
}

/// A cut tree, rooted at node 0. Entry `i` of the three arrays is the tree edge
/// above node `i + 1`.
#[pyclass(frozen, module = "campion.graph")]
struct CutTree {
    tree: Tree,
    #[pyo3(get)]
    children: Py<PyAny>,
    #[pyo3(get)]
    parents: Py<PyAny>,
    #[pyo3(get)]
    values: Py<PyAny>,
    #[pyo3(get)]
    total: Py<PyAny>,
}

#[pymethods]
impl CutTree {
    /// Returns the value of a minimum cut between two nodes, or `None` if they are
    /// one node or the tree does not hold them both.
    fn minimum_cut(
        &self,
        py: Python<'_>,
        first: &Bound<'_, PyAny>,
        second: &Bound<'_, PyAny>,
    ) -> PyResult<Option<Py<PyAny>>> {
        let (first, second) = (NodeId::new(read_u32(first)?), NodeId::new(read_u32(second)?));
        match &self.tree {
            Tree::Int64(tree) => tree.minimum_cut(first, second).map(|value| value.into_py_any(py)),
            Tree::Float64(tree) => tree.minimum_cut(first, second).map(|value| value.into_py_any(py)),
        }
        .transpose()
    }

    /// Returns, per node, whether it is in the subtree of `child`, or `None` if no
    /// tree edge has that child.
    fn side(&self, py: Python<'_>, child: &Bound<'_, PyAny>) -> PyResult<Option<Py<PyAny>>> {
        let child = NodeId::new(read_u32(child)?);
        let side = match &self.tree {
            Tree::Int64(tree) => tree.side(child),
            Tree::Float64(tree) => tree.side(child),
        };
        side.map(|side| numpy_array(py, side)).transpose()
    }
}

/// Solves for a cut tree, which `into_tree` keeps for the methods of [`CutTree`].
fn solve_cut_tree<'py, C>(
    py: Python<'py>,
    graph: &Graph,
    weights: &[C],
    into_tree: fn(cut_tree::CutTree<C>) -> Tree,
) -> PyResult<CutTree>
where
    C: Cost + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    let instance = cut_tree::Instance::new(&graph.0, weights).map_err(value_error)?;
    let found = py.detach(|| cut_tree::minimum_cut_tree(&instance));
    Ok(CutTree {
        children: id_array(py, found.edges.iter().map(|edge| edge.child.index()))?,
        parents: id_array(py, found.edges.iter().map(|edge| edge.parent.index()))?,
        values: numpy_array(py, found.edges.iter().map(|edge| edge.value))?,
        total: found.total.into_py_any(py)?,
        tree: into_tree(found),
    })
}

/// Runs Gusfield's algorithm without the GIL.
#[pyfunction]
fn minimum_cut_tree(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<CutTree> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_cut_tree(py, graph, &weights, Tree::Int64),
        Costs::Float64(weights) => solve_cut_tree(py, graph, &weights, Tree::Float64),
    }
}

#[pymodule(gil_used = false)]
pub mod graph {
    #[pymodule_export]
    const INF: i64 = <i64 as super::Cost>::INFINITY;

    #[pymodule_export]
    use super::{
        CutTree, Digraph, Forest, GlobalCut, Graph, InfiniteEdges, InfinitePath, MaximumFlow, global_minimum_cut,
        maximum_flow, minimum_cut_tree, minimum_spanning_forest,
    };
}
