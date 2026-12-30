//! The `campion._campion.graph` module, which `campion.graph` wraps.
//!
//! Ids and costs cross as plain arrays. Inputs are copied, so a solve can run
//! without the GIL while other Python threads change the caller's arrays.

use std::fmt::Display;
use std::sync::Arc;

use campion_core::{Cost, HalvableCost};
use campion_graph::arborescence::{self, ArborescenceOutcome};
use campion_graph::assignment::{self, AssignmentOutcome};
use campion_graph::cut::{self, CutOutcome};
use campion_graph::cut_tree;
use campion_graph::flow::{self, FlowOutcome};
use campion_graph::matching::{self, PerfectMatchingOutcome};
use campion_graph::{ArcId, EdgeId, NodeId, Sides, View, scc, spanning};
use pyo3::IntoPyObjectExt;
use pyo3::buffer::{Element, PyBuffer, PyUntypedBuffer};
use pyo3::exceptions::{PyOverflowError, PyTypeError, PyValueError};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

mod assignments;
mod circulation;
mod classics;
mod cliques;
mod edge_colouring;
mod measures;
mod parameters;
mod planarity;

const ID_RANGE: &str = "node ids and counts must fit in 32 bits";

pub(crate) fn value_error(error: impl Display) -> PyErr {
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
pub(crate) fn read_u32(value: &Bound<'_, PyAny>) -> PyResult<u32> {
    value.extract().map_err(|error| id_range_error(value.py(), error))
}

/// Reads a count such as `k` or a limit, named `name` in the error for a negative one.
pub(crate) fn read_count(value: &Bound<'_, PyAny>, name: &str) -> PyResult<usize> {
    value.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyOverflowError>(value.py()) {
            PyValueError::new_err(format!("{name} must be a non-negative integer"))
        } else {
            error
        }
    })
}

/// Returns `values` as a buffer of `T`, if it is one in the machine's byte order.
///
/// `PyBuffer` alone would misread a big-endian array on a little-endian machine,
/// because PyO3 0.30 takes the format prefix `>` to mean little-endian. NumPy
/// writes no prefix for the machine's own order, so refusing `>` is right on
/// either kind of machine.
pub(crate) fn native_buffer<T: Element>(values: &Bound<'_, PyAny>) -> Option<PyBuffer<T>> {
    let buffer = PyBuffer::get(values).ok()?;
    (!buffer.format().to_bytes().starts_with(b">")).then_some(buffer)
}

/// Refuses an array that is not one-dimensional, whatever its element type.
pub(crate) fn check_one_dimension(values: &Bound<'_, PyAny>) -> PyResult<()> {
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
pub(crate) fn read_node_ids(values: &Bound<'_, PyAny>) -> PyResult<Vec<u32>> {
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
pub(crate) enum Costs {
    Int64(Vec<i64>),
    Float64(Vec<f64>),
}

/// Reads costs, whose role `name` gives in the error for another dtype.
pub(crate) fn read_costs(values: &Bound<'_, PyAny>, name: &str) -> PyResult<Costs> {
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

/// Reads the `name` values of a solver that takes `int64` only, such as a contraction
/// hierarchy's weights.
pub(crate) fn read_int64(values: &Bound<'_, PyAny>, solver: &str, name: &str) -> PyResult<Vec<i64>> {
    check_one_dimension(values)?;
    let buffer = native_buffer::<i64>(values).ok_or_else(|| {
        PyTypeError::new_err(format!(
            "{solver} takes {name} of dtype int64, in the machine's byte order"
        ))
    })?;
    buffer.to_vec(values.py())
}

/// An element of a NumPy array that this module returns.
pub(crate) trait ArrayElement: Copy {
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
pub(crate) fn numpy_array<'py, T: ArrayElement>(
    py: Python<'py>,
    values: impl IntoIterator<Item = T>,
) -> PyResult<Py<PyAny>> {
    let mut bytes = Vec::new();
    values.into_iter().for_each(|value| value.append_bytes(&mut bytes));
    let array = py
        .import("numpy")?
        .call_method1("frombuffer", (PyBytes::new(py, &bytes), T::DTYPE))?;
    Ok(array.unbind())
}

/// Returns ids as a read-only NumPy `int64` array.
pub(crate) fn id_array(py: Python<'_>, ids: impl Iterator<Item = usize>) -> PyResult<Py<PyAny>> {
    numpy_array(py, ids.map(|id| id as i64))
}

/// Returns where each of a run of groups starts in their concatenation, and where the
/// last ends, as a read-only NumPy `int64` array, from the length of each group.
pub(crate) fn offset_array(py: Python<'_>, lengths: impl Iterator<Item = usize>) -> PyResult<Py<PyAny>> {
    let ends = lengths.scan(0, |end, length| {
        *end += length;
        Some(*end)
    });
    id_array(py, std::iter::once(0).chain(ends))
}

pub(crate) fn edge_array(py: Python<'_>, edges: &[EdgeId]) -> PyResult<Py<PyAny>> {
    id_array(py, edges.iter().map(|edge| edge.index()))
}

pub(crate) fn node_array(py: Python<'_>, nodes: &[NodeId]) -> PyResult<Py<PyAny>> {
    id_array(py, nodes.iter().map(|node| node.index()))
}

pub(crate) fn arc_array(py: Python<'_>, arcs: &[ArcId]) -> PyResult<Py<PyAny>> {
    id_array(py, arcs.iter().map(|arc| arc.index()))
}

/// Returns mates as a read-only NumPy `int64` array of arc ids, with -1 for a free
/// node.
fn mate_array(py: Python<'_>, mates: &[Option<ArcId>]) -> PyResult<Py<PyAny>> {
    numpy_array(py, mates.iter().map(|mate| mate.map_or(-1, |arc| arc.index() as i64)))
}

/// An undirected multigraph, which never changes once it is built.
#[pyclass(frozen, module = "campion.graph")]
pub(crate) struct Graph(pub(crate) Arc<campion_graph::Graph>);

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
pub(crate) struct Digraph(pub(crate) Arc<campion_graph::Digraph>);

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
    C: Cost + Copy + Send + Sync + IntoPyObject<'py>,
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

/// Either kind of graph, for a solver that accepts both.
#[derive(FromPyObject)]
pub(crate) enum Network<'py> {
    Directed(Bound<'py, Digraph>),
    Undirected(Bound<'py, Graph>),
}

/// A maximum flow algorithm, as the `algorithm` argument names it.
#[derive(Clone, Copy)]
enum FlowAlgorithm {
    Dinic,
    PushRelabel(flow::Selection),
}

fn read_flow_algorithm(algorithm: &str) -> PyResult<FlowAlgorithm> {
    match algorithm {
        "dinic" => Ok(FlowAlgorithm::Dinic),
        "push_relabel" => Ok(FlowAlgorithm::PushRelabel(flow::Selection::HighestLabel)),
        "push_relabel_fifo" => Ok(FlowAlgorithm::PushRelabel(flow::Selection::Fifo)),
        _ => Err(PyValueError::new_err(format!(
            "unknown maximum flow algorithm: {algorithm:?}"
        ))),
    }
}

fn solve_flow<'py, C>(
    py: Python<'py>,
    network: &Network<'_>,
    capacities: &[C],
    source: NodeId,
    sink: NodeId,
    algorithm: FlowAlgorithm,
) -> PyResult<Py<PyAny>>
where
    C: Cost + Copy + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    let instance = match network {
        Network::Directed(graph) => flow::Instance::directed(&graph.get().0, capacities, source, sink),
        Network::Undirected(graph) => flow::Instance::undirected(&graph.get().0, capacities, source, sink),
    }
    .map_err(value_error)?;
    let outcome = py.detach(|| match algorithm {
        FlowAlgorithm::Dinic => flow::maximum_flow(&instance),
        FlowAlgorithm::PushRelabel(selection) => flow::push_relabel(&instance, selection),
    });
    match outcome {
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
            arcs: arc_array(py, &path)?,
        }
        .into_py_any(py),
    }
}

/// Runs Dinitz's algorithm, or push-relabel with either selection, without the GIL.
#[pyfunction]
fn maximum_flow(
    py: Python<'_>,
    graph: Network<'_>,
    capacities: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
    sink: &Bound<'_, PyAny>,
    algorithm: &str,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(capacities, "capacities")?;
    let (source, sink) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(sink)?));
    let algorithm = read_flow_algorithm(algorithm)?;
    match costs {
        Costs::Int64(capacities) => solve_flow(py, &graph, &capacities, source, sink, algorithm),
        Costs::Float64(capacities) => solve_flow(py, &graph, &capacities, source, sink, algorithm),
    }
}

/// A global minimum cut: per node, whether it is on the side that the crossing
/// edges enter, and the cut's value.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct GlobalCut {
    side: Py<PyAny>,
    value: Py<PyAny>,
}

/// Infinite edges along which every node reaches every other, so every cut
/// crosses one.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct InfiniteEdges {
    edges: Py<PyAny>,
}

/// A global minimum cut algorithm, as the `algorithm` argument names it.
#[derive(Clone, Copy)]
enum CutAlgorithm {
    StoerWagner,
    HaoOrlin,
}

fn read_cut_algorithm(algorithm: &str) -> PyResult<CutAlgorithm> {
    match algorithm {
        "stoer_wagner" => Ok(CutAlgorithm::StoerWagner),
        "hao_orlin" => Ok(CutAlgorithm::HaoOrlin),
        _ => Err(PyValueError::new_err(format!(
            "unknown global minimum cut algorithm: {algorithm:?}"
        ))),
    }
}

fn solve_global_cut<'py, C>(
    py: Python<'py>,
    graph: &Network<'_>,
    weights: &[C],
    algorithm: CutAlgorithm,
) -> PyResult<Py<PyAny>>
where
    C: Cost + Copy + Send + Sync + IntoPyObject<'py>,
{
    let outcome = match (algorithm, graph) {
        (CutAlgorithm::StoerWagner, Network::Undirected(graph)) => {
            let instance = cut::Instance::new(&graph.get().0, weights).map_err(value_error)?;
            py.detach(|| cut::global_minimum_cut(&instance))
        }
        (CutAlgorithm::StoerWagner, Network::Directed(_)) => {
            return Err(PyTypeError::new_err(
                "Stoer-Wagner takes a Graph; Hao-Orlin also takes a Digraph",
            ));
        }
        (CutAlgorithm::HaoOrlin, Network::Undirected(graph)) => {
            let network = cut::Network::undirected(&graph.get().0, weights).map_err(value_error)?;
            py.detach(|| cut::hao_orlin(&network))
        }
        (CutAlgorithm::HaoOrlin, Network::Directed(graph)) => {
            let network = cut::Network::directed(&graph.get().0, weights).map_err(value_error)?;
            py.detach(|| cut::hao_orlin(&network))
        }
    };
    match outcome {
        CutOutcome::Optimal(found) => GlobalCut {
            side: numpy_array(py, found.side)?,
            value: found.value.into_py_any(py)?,
        }
        .into_py_any(py),
        CutOutcome::Infeasible { edges } => InfiniteEdges {
            edges: edge_array(py, &edges)?,
        }
        .into_py_any(py),
    }
}

/// Runs Stoer and Wagner's algorithm, or Hao and Orlin's, without the GIL.
#[pyfunction]
fn global_minimum_cut(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    algorithm: &str,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(weights, "weights")?;
    let algorithm = read_cut_algorithm(algorithm)?;
    match costs {
        Costs::Int64(weights) => solve_global_cut(py, &graph, &weights, algorithm),
        Costs::Float64(weights) => solve_global_cut(py, &graph, &weights, algorithm),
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
    C: Cost + Copy + ArrayElement + Send + Sync + IntoPyObject<'py>,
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

/// Reads a side per node, `true` for the right side, and checks it against `graph`.
/// Each element must be a `bool` or a NumPy `bool`, and other values are not cast.
fn read_sides(graph: &Graph, is_right: &Bound<'_, PyAny>) -> PyResult<Sides> {
    check_one_dimension(is_right)?;
    Sides::new(&graph.0, is_right.extract()?).map_err(value_error)
}

/// A maximum matching of a bipartite graph, with the König cover that proves it.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct BipartiteMatching {
    mates: Py<PyAny>,
    edges: Py<PyAny>,
    cover: Py<PyAny>,
}

/// Runs Hopcroft-Karp without the GIL.
#[pyfunction]
fn maximum_bipartite_matching(
    py: Python<'_>,
    graph: &Graph,
    is_right: &Bound<'_, PyAny>,
) -> PyResult<BipartiteMatching> {
    let sides = read_sides(graph, is_right)?;
    let found = py
        .detach(|| matching::maximum_bipartite_matching(&graph.0, &sides))
        .map_err(value_error)?;
    Ok(BipartiteMatching {
        mates: mate_array(py, &found.mates)?,
        edges: edge_array(py, &found.edges)?,
        cover: node_array(py, &found.cover)?,
    })
}

/// A maximum matching of a general graph, with the Gallai-Edmonds set that proves it.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct GeneralMatching {
    mates: Py<PyAny>,
    edges: Py<PyAny>,
    barrier: Py<PyAny>,
}

/// Runs Edmonds' algorithm without the GIL.
#[pyfunction]
fn maximum_matching(py: Python<'_>, graph: &Graph) -> PyResult<GeneralMatching> {
    let found = py.detach(|| matching::maximum_matching(&graph.0));
    Ok(GeneralMatching {
        mates: mate_array(py, &found.mates)?,
        edges: edge_array(py, &found.edges)?,
        barrier: node_array(py, &found.barrier)?,
    })
}

/// A least-cost assignment, with the potentials that prove it.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Assignment {
    edges: Py<PyAny>,
    potentials: Py<PyAny>,
    cost: Py<PyAny>,
    scans: u64,
}

/// Nodes of the smaller side with fewer neighbours than members, so no assignment
/// covers that side.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct HallViolator {
    nodes: Py<PyAny>,
}

fn solve_assignment<'py, C>(py: Python<'py>, graph: &Graph, sides: &Sides, costs: &[C]) -> PyResult<Py<PyAny>>
where
    C: Cost + Copy + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    let outcome = py
        .detach(|| assignment::minimum_assignment(&graph.0, sides, costs))
        .map_err(value_error)?;
    match outcome {
        AssignmentOutcome::Optimal(found) => Assignment {
            edges: edge_array(py, &found.edges)?,
            potentials: numpy_array(py, found.potentials)?,
            cost: found.cost.into_py_any(py)?,
            scans: found.scans,
        }
        .into_py_any(py),
        AssignmentOutcome::Infeasible { violator } => HallViolator {
            nodes: node_array(py, &violator)?,
        }
        .into_py_any(py),
    }
}

/// Runs the shortest augmenting path assignment without the GIL.
#[pyfunction]
fn minimum_assignment(
    py: Python<'_>,
    graph: &Graph,
    is_right: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let sides = read_sides(graph, is_right)?;
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => solve_assignment(py, graph, &sides, &costs),
        Costs::Float64(costs) => solve_assignment(py, graph, &sides, &costs),
    }
}

/// The duals of a weighted matching, with the dtype of its weights.
/// `doubled_nodes` holds twice the dual of each node. Blossom `i` holds the nodes
/// `blossom_nodes[blossom_offsets[i]:blossom_offsets[i + 1]]`, those of the
/// blossoms inside it included, and its dual, which is not doubled, is
/// `blossom_duals[i]`.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Duals {
    doubled_nodes: Py<PyAny>,
    blossom_nodes: Py<PyAny>,
    blossom_offsets: Py<PyAny>,
    blossom_duals: Py<PyAny>,
}

impl Duals {
    fn new<C: ArrayElement>(py: Python<'_>, duals: matching::Duals<C>) -> PyResult<Self> {
        let blossoms = &duals.blossoms;
        let nodes = blossoms.iter().flat_map(|blossom| &blossom.nodes);
        Ok(Self {
            doubled_nodes: numpy_array(py, duals.doubled_nodes)?,
            blossom_nodes: id_array(py, nodes.map(|node| node.index()))?,
            blossom_offsets: offset_array(py, blossoms.iter().map(|blossom| blossom.nodes.len()))?,
            blossom_duals: numpy_array(py, blossoms.iter().map(|blossom| blossom.dual))?,
        })
    }
}

/// A matching of a weighted solve, with its duals.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct WeightedMatching {
    mates: Py<PyAny>,
    edges: Py<PyAny>,
    weight: Py<PyAny>,
    duals: Py<Duals>,
}

impl WeightedMatching {
    fn new<'py, C>(py: Python<'py>, found: matching::WeightedMatching<C>) -> PyResult<Self>
    where
        C: ArrayElement + IntoPyObject<'py>,
    {
        Ok(Self {
            mates: mate_array(py, &found.mates)?,
            edges: edge_array(py, &found.edges)?,
            weight: found.weight.into_py_any(py)?,
            duals: Py::new(py, Duals::new(py, found.duals)?)?,
        })
    }
}

/// A heaviest matching among the largest, with the Gallai-Edmonds set of the finite
/// edges, which proves its size.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct LargestWeightedMatching {
    matching: Py<WeightedMatching>,
    barrier: Py<PyAny>,
}

/// The Gallai-Edmonds set of the finite edges, which proves that no perfect matching
/// exists.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Barrier {
    nodes: Py<PyAny>,
}

/// Refuses a graph too large for the weighted blossom, which panics in Rust because
/// a blossom needs an id that fits in a `u32`.
fn check_blossom_ids(graph: &Graph) -> PyResult<()> {
    if graph.0.node_count() < 1 << 31 {
        Ok(())
    } else {
        Err(PyValueError::new_err(
            "the weighted blossom needs a graph of under 2**31 nodes",
        ))
    }
}

fn solve_maximum_weight<'py, C>(py: Python<'py>, graph: &Graph, weights: &[C]) -> PyResult<WeightedMatching>
where
    C: HalvableCost + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    check_blossom_ids(graph)?;
    let found = py
        .detach(|| matching::maximum_weight_matching(&graph.0, weights))
        .map_err(value_error)?;
    WeightedMatching::new(py, found)
}

/// Runs the weighted blossom for a matching of greatest weight, without the GIL.
#[pyfunction]
fn maximum_weight_matching(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<WeightedMatching> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_maximum_weight(py, graph, &weights),
        Costs::Float64(weights) => solve_maximum_weight(py, graph, &weights),
    }
}

fn solve_maximum_cardinality<'py, C>(py: Python<'py>, graph: &Graph, weights: &[C]) -> PyResult<LargestWeightedMatching>
where
    C: HalvableCost + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    check_blossom_ids(graph)?;
    let found = py
        .detach(|| matching::maximum_cardinality_matching(&graph.0, weights))
        .map_err(value_error)?;
    Ok(LargestWeightedMatching {
        matching: Py::new(py, WeightedMatching::new(py, found.matching)?)?,
        barrier: node_array(py, &found.barrier)?,
    })
}

/// Runs the weighted blossom for a heaviest matching among the largest, without the
/// GIL.
#[pyfunction]
fn maximum_cardinality_matching(
    py: Python<'_>,
    graph: &Graph,
    weights: &Bound<'_, PyAny>,
) -> PyResult<LargestWeightedMatching> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_maximum_cardinality(py, graph, &weights),
        Costs::Float64(weights) => solve_maximum_cardinality(py, graph, &weights),
    }
}

fn solve_minimum_perfect<'py, C>(py: Python<'py>, graph: &Graph, weights: &[C]) -> PyResult<Py<PyAny>>
where
    C: HalvableCost + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    check_blossom_ids(graph)?;
    let outcome = py
        .detach(|| matching::minimum_weight_perfect_matching(&graph.0, weights))
        .map_err(value_error)?;
    match outcome {
        PerfectMatchingOutcome::Optimal(found) => WeightedMatching::new(py, found)?.into_py_any(py),
        PerfectMatchingOutcome::Infeasible { barrier } => Barrier {
            nodes: node_array(py, &barrier)?,
        }
        .into_py_any(py),
    }
}

/// Runs the weighted blossom for a perfect matching of least weight, without the GIL.
#[pyfunction]
fn minimum_weight_perfect_matching(py: Python<'_>, graph: &Graph, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_minimum_perfect(py, graph, &weights),
        Costs::Float64(weights) => solve_minimum_perfect(py, graph, &weights),
    }
}

/// The strongly connected components of a digraph: their number, and each node's
/// component, numbered so that no edge runs from a higher label to a lower one.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct StrongComponents {
    count: u32,
    labels: Py<PyAny>,
}

/// Runs Tarjan's algorithm without the GIL.
#[pyfunction]
fn strongly_connected_components(py: Python<'_>, graph: &Digraph) -> PyResult<StrongComponents> {
    let found = py.detach(|| scc::strongly_connected_components(&graph.0));
    Ok(StrongComponents {
        count: found.count,
        labels: id_array(py, found.labels.iter().map(|&label| label as usize))?,
    })
}

/// A directed cycle with no repeated node and at least two edges: its forward arcs,
/// in order.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Cycle {
    arcs: Py<PyAny>,
}

/// Runs Tarjan's algorithm for a topological order, or a cycle, without the GIL.
#[pyfunction]
fn topological_order(py: Python<'_>, graph: &Digraph) -> PyResult<Py<PyAny>> {
    match py.detach(|| scc::topological_order(&graph.0)) {
        Ok(order) => node_array(py, &order),
        Err(cycle) => Cycle {
            arcs: arc_array(py, &cycle.arcs)?,
        }
        .into_py_any(py),
    }
}

/// A digraph with each strongly connected component contracted to a node.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Condensation {
    graph: Py<Digraph>,
    input_edges: Py<PyAny>,
    labels: Py<PyAny>,
}

/// Contracts the components of the whole graph without the GIL.
#[pyfunction]
fn condensation(py: Python<'_>, graph: &Digraph) -> PyResult<Condensation> {
    let found = py
        .detach(|| scc::condensation(&graph.0, View::ALL))
        .expect("a view of everything fits any graph");
    let labels = found
        .labels
        .iter()
        .map(|label| label.expect("a condensation of the whole graph labels every node") as usize);
    Ok(Condensation {
        labels: id_array(py, labels)?,
        input_edges: edge_array(py, &found.input_edges)?,
        graph: Py::new(py, Digraph(Arc::new(found.graph)))?,
    })
}

/// A minimum arborescence, with the duals that certify it. Set `i` of the duals is
/// node `i` alone for `i` below the node count, and a contracted set after that. Its
/// parent is `dual_parents[i]`, or -1 for none, and its value is `dual_values[i]`.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Arborescence {
    edges: Py<PyAny>,
    weight: Py<PyAny>,
    dual_parents: Py<PyAny>,
    dual_values: Py<PyAny>,
}

/// Every node that the root cannot reach along usable arcs.
#[pyclass(frozen, get_all, module = "campion.graph")]
struct Unreachable {
    nodes: Py<PyAny>,
}

fn solve_arborescence<'py, C>(py: Python<'py>, graph: &Digraph, weights: &[C], root: NodeId) -> PyResult<Py<PyAny>>
where
    C: Cost + Copy + ArrayElement + Send + Sync + IntoPyObject<'py>,
{
    let instance = arborescence::Instance::new(&graph.0, weights, root).map_err(value_error)?;
    match py.detach(|| arborescence::minimum_arborescence(&instance)) {
        ArborescenceOutcome::Optimal(found) => {
            let sets = &found.duals.sets;
            let parents = sets.iter().map(|set| set.parent.map_or(-1, |parent| parent as i64));
            Arborescence {
                edges: edge_array(py, &found.edges)?,
                weight: found.weight.into_py_any(py)?,
                dual_parents: numpy_array(py, parents)?,
                dual_values: numpy_array(py, sets.iter().map(|set| set.value))?,
            }
            .into_py_any(py)
        }
        ArborescenceOutcome::Infeasible { unreachable } => Unreachable {
            nodes: node_array(py, &unreachable)?,
        }
        .into_py_any(py),
    }
}

/// Runs Tarjan's minimum arborescence without the GIL.
#[pyfunction]
fn minimum_arborescence(
    py: Python<'_>,
    graph: &Digraph,
    weights: &Bound<'_, PyAny>,
    root: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(weights, "weights")?;
    let root = NodeId::new(read_u32(root)?);
    match costs {
        Costs::Int64(weights) => solve_arborescence(py, graph, &weights, root),
        Costs::Float64(weights) => solve_arborescence(py, graph, &weights, root),
    }
}

#[pymodule(gil_used = false)]
pub mod graph {
    #[pymodule_export]
    const INF: i64 = <i64 as super::Cost>::INFINITY;

    #[pymodule_export]
    use super::{
        Arborescence, Assignment, Barrier, BipartiteMatching, Condensation, CutTree, Cycle, Digraph, Duals, Forest,
        GeneralMatching, GlobalCut, Graph, HallViolator, InfiniteEdges, InfinitePath, LargestWeightedMatching,
        MaximumFlow, StrongComponents, Unreachable, WeightedMatching, condensation, global_minimum_cut,
        maximum_bipartite_matching, maximum_cardinality_matching, maximum_flow, maximum_matching,
        maximum_weight_matching, minimum_arborescence, minimum_assignment, minimum_cut_tree, minimum_spanning_forest,
        minimum_weight_perfect_matching, strongly_connected_components, topological_order,
    };

    #[pymodule_export]
    use super::assignments::{
        BottleneckAssignment, CostedAssignment, bottleneck_assignment, dense_forced_pair_costs, forced_pair_costs,
        k_best_assignments,
    };

    #[pymodule_export]
    use super::circulation::{HoffmanBarrier, feasible_circulation};

    #[pymodule_export]
    use super::classics::{
        Disconnected, DominatorTree, EulerTrail, ImplicationCycle, Unbalanced, dominator_tree, euler_trail,
        solve_two_sat,
    };

    #[pymodule_export]
    use super::cliques::maximal_cliques;

    #[pymodule_export]
    use super::edge_colouring::{EdgeColouring, ParallelEdgesError, colour_edges};

    #[pymodule_export]
    use super::measures::{
        Clustering, TriangleCounts, TrussDecomposition, clustering, triangle_counts, truss_decomposition,
    };

    #[pymodule_export]
    use super::parameters::{
        ChordlessCycle, Colouring, CoreDecomposition, PerfectEliminationOrder, TreeDecomposition, core_decomposition,
        greedy_colouring, recognise_chordal, tree_decomposition,
    };

    #[pymodule_export]
    use super::planarity::{Embedding, KuratowskiSubdivision, is_planar, planarity};
}
