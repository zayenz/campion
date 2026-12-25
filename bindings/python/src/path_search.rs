//! The `campion._campion.path_search` module, which `campion.path_search` wraps.
//!
//! It takes the `Graph` and `Digraph` of `campion._campion.graph` directly. Weights are
//! copied, as there, so a solve runs without the GIL.

use std::sync::{Mutex, MutexGuard};

use campion_core::Cost;
use campion_graph::{EdgeId, NodeId};
use campion_path_search as solvers;
use campion_path_search::all_pairs::{self, AllPairsError};
use campion_path_search::astar::AStarWorkspace;
use campion_path_search::bidirectional::BidirectionalWorkspace;
use campion_path_search::contraction_hierarchy::{QueryWorkspace, UnknownNode};
use campion_path_search::min_mean_cycle::MinMeanCycleOutcome;
use campion_path_search::min_ratio_cycle::MinRatioCycleOutcome;
use campion_path_search::single_source::{self, Instance};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyMemoryError, PyOverflowError, PyValueError};
use pyo3::prelude::*;

use crate::graph::{
    ArrayElement, Costs, Digraph, Network, edge_array, node_array, numpy_array, read_costs, read_int64, read_u32,
    value_error,
};

/// A cost type that a path solve takes from Python and gives back.
trait PathCost: Cost + Copy + ArrayElement + Send + Sync + for<'py> IntoPyObject<'py> {
    /// The length of a node that no longest path reaches, which is below every length.
    const UNREACHED: Self;
}

impl PathCost for i64 {
    const UNREACHED: Self = -<i64 as Cost>::INFINITY;
}

impl PathCost for f64 {
    const UNREACHED: Self = f64::NEG_INFINITY;
}

/// Prepares a single-source solve on either kind of graph.
fn single_source_instance<'a, C: Cost + Copy>(
    graph: &'a Network<'_>,
    weights: &'a [C],
    source: NodeId,
) -> PyResult<Instance<'a, C>> {
    match graph {
        Network::Directed(graph) => Instance::directed(&graph.get().0, weights, source),
        Network::Undirected(graph) => Instance::undirected(&graph.get().0, weights, source),
    }
    .map_err(value_error)
}

/// Returns parent edges as a read-only NumPy `int64` array, with -1 for none.
fn parent_array(py: Python<'_>, parents: &[Option<EdgeId>]) -> PyResult<Py<PyAny>> {
    numpy_array(
        py,
        parents
            .iter()
            .map(|parent| parent.map_or(-1, |edge| edge.index() as i64)),
    )
}

/// Returns a row-major n × n matrix as a read-only two-dimensional NumPy array.
fn matrix_array<T: ArrayElement>(
    py: Python<'_>,
    values: impl IntoIterator<Item = T>,
    nodes: u32,
) -> PyResult<Py<PyAny>> {
    let width = nodes as usize;
    let matrix = numpy_array(py, values)?
        .bind(py)
        .call_method1("reshape", (width, width))?;
    Ok(matrix.unbind())
}

/// The shortest paths from a source: each node's distance, infinite if the source cannot
/// reach it, and the edge by which a shortest path enters it, or -1.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct ShortestPaths {
    distances: Py<PyAny>,
    parents: Py<PyAny>,
}

impl ShortestPaths {
    fn new<C: PathCost>(py: Python<'_>, paths: single_source::ShortestPaths<C>) -> PyResult<Self> {
        Ok(Self {
            distances: numpy_array(py, paths.distances)?,
            parents: parent_array(py, &paths.parents)?,
        })
    }
}

/// The longest paths from a source in a graph with no cycle: each node's length, negative
/// infinity if the source cannot reach it, and the edge by which a longest path enters it,
/// or -1.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct LongestPaths {
    lengths: Py<PyAny>,
    parents: Py<PyAny>,
}

/// A cycle of negative total weight, from `start` back to it along `edges`.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct NegativeCycle {
    start: usize,
    edges: Py<PyAny>,
}

impl NegativeCycle {
    fn new(py: Python<'_>, cycle: &single_source::NegativeCycle) -> PyResult<Self> {
        Ok(Self {
            start: cycle.start.index(),
            edges: edge_array(py, &cycle.edges)?,
        })
    }
}

/// A cycle of edges of finite weight, from `start` back to it along `edges`, which shows
/// that the graph has no topological order.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct Cycle {
    start: usize,
    edges: Py<PyAny>,
}

fn solve_dijkstra<C: PathCost>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: &[C],
    source: NodeId,
) -> PyResult<ShortestPaths> {
    let instance = single_source_instance(graph, weights, source)?;
    let paths = py
        .detach(|| solvers::dijkstra::shortest_paths(&instance))
        .map_err(value_error)?;
    ShortestPaths::new(py, paths)
}

/// Runs Dijkstra's algorithm without the GIL.
#[pyfunction]
fn dijkstra(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
) -> PyResult<ShortestPaths> {
    let costs = read_costs(weights, "weights")?;
    let source = NodeId::new(read_u32(source)?);
    match costs {
        Costs::Int64(weights) => solve_dijkstra(py, &graph, &weights, source),
        Costs::Float64(weights) => solve_dijkstra(py, &graph, &weights, source),
    }
}

fn solve_bellman_ford<C: PathCost>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: &[C],
    source: NodeId,
) -> PyResult<Py<PyAny>> {
    let instance = single_source_instance(graph, weights, source)?;
    let outcome = py
        .detach(|| solvers::bellman_ford::shortest_paths(&instance))
        .map_err(value_error)?;
    match outcome {
        solvers::bellman_ford::ShortestPathsOutcome::Optimal(paths) => ShortestPaths::new(py, paths)?.into_py_any(py),
        solvers::bellman_ford::ShortestPathsOutcome::Infeasible { cycle } => {
            NegativeCycle::new(py, &cycle)?.into_py_any(py)
        }
    }
}

/// Runs the Bellman-Ford algorithm without the GIL.
#[pyfunction]
fn bellman_ford(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(weights, "weights")?;
    let source = NodeId::new(read_u32(source)?);
    match costs {
        Costs::Int64(weights) => solve_bellman_ford(py, &graph, &weights, source),
        Costs::Float64(weights) => solve_bellman_ford(py, &graph, &weights, source),
    }
}

fn cycle_object(py: Python<'_>, cycle: &single_source::Cycle) -> PyResult<Py<PyAny>> {
    Cycle {
        start: cycle.start.index(),
        edges: edge_array(py, &cycle.edges)?,
    }
    .into_py_any(py)
}

fn solve_dag_shortest<C: PathCost>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: &[C],
    source: NodeId,
) -> PyResult<Py<PyAny>> {
    let instance = single_source_instance(graph, weights, source)?;
    match py.detach(|| solvers::dag_paths::shortest_paths(&instance)) {
        Ok(paths) => ShortestPaths::new(py, paths)?.into_py_any(py),
        Err(cycle) => cycle_object(py, &cycle),
    }
}

/// Finds shortest paths in topological order without the GIL.
#[pyfunction]
fn dag_shortest_paths(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(weights, "weights")?;
    let source = NodeId::new(read_u32(source)?);
    match costs {
        Costs::Int64(weights) => solve_dag_shortest(py, &graph, &weights, source),
        Costs::Float64(weights) => solve_dag_shortest(py, &graph, &weights, source),
    }
}

fn solve_dag_longest<C: PathCost>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: &[C],
    source: NodeId,
) -> PyResult<Py<PyAny>> {
    let instance = single_source_instance(graph, weights, source)?;
    match py.detach(|| solvers::dag_paths::longest_paths(&instance)) {
        Ok(paths) => {
            let lengths = paths.lengths.iter().map(|length| length.unwrap_or(C::UNREACHED));
            LongestPaths {
                lengths: numpy_array(py, lengths)?,
                parents: parent_array(py, &paths.parents)?,
            }
            .into_py_any(py)
        }
        Err(cycle) => cycle_object(py, &cycle),
    }
}

/// Finds longest paths in topological order without the GIL.
#[pyfunction]
fn dag_longest_paths(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let costs = read_costs(weights, "weights")?;
    let source = NodeId::new(read_u32(source)?);
    match costs {
        Costs::Int64(weights) => solve_dag_longest(py, &graph, &weights, source),
        Costs::Float64(weights) => solve_dag_longest(py, &graph, &weights, source),
    }
}

/// The shortest paths between every pair of nodes, as n × n matrices indexed by source,
/// then target.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct AllPairsShortestPaths {
    distances: Py<PyAny>,
    parents: Py<PyAny>,
}

/// An all-pairs solver of the crate, Floyd-Warshall or Johnson.
type AllPairsSolver<C> = fn(&all_pairs::Instance<'_, C>) -> Result<all_pairs::ShortestPathsOutcome<C>, AllPairsError>;

/// Reports a matrix that does not fit in memory as a `MemoryError`, and rounding as a
/// `ValueError`.
fn all_pairs_error(error: AllPairsError) -> PyErr {
    match error {
        AllPairsError::TooLarge { .. } => PyMemoryError::new_err(error.to_string()),
        AllPairsError::Rounding => value_error(error),
    }
}

fn solve_all_pairs<C: PathCost>(
    py: Python<'_>,
    graph: &Network<'_>,
    weights: &[C],
    solve: AllPairsSolver<C>,
) -> PyResult<Py<PyAny>> {
    let instance = match graph {
        Network::Directed(graph) => all_pairs::Instance::directed(&graph.get().0, weights),
        Network::Undirected(graph) => all_pairs::Instance::undirected(&graph.get().0, weights),
    }
    .map_err(value_error)?;
    let outcome = py.detach(|| solve(&instance)).map_err(all_pairs_error)?;
    match outcome {
        all_pairs::ShortestPathsOutcome::Optimal(paths) => {
            let nodes = instance.node_count();
            let parents = paths
                .parents
                .iter()
                .map(|parent| parent.map_or(-1, |edge| edge.index() as i64));
            AllPairsShortestPaths {
                distances: matrix_array(py, paths.distances, nodes)?,
                parents: matrix_array(py, parents, nodes)?,
            }
            .into_py_any(py)
        }
        all_pairs::ShortestPathsOutcome::Infeasible { cycle } => NegativeCycle::new(py, &cycle)?.into_py_any(py),
    }
}

/// Runs the Floyd-Warshall algorithm without the GIL.
#[pyfunction]
fn floyd_warshall(py: Python<'_>, graph: Network<'_>, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_all_pairs(py, &graph, &weights, solvers::floyd_warshall::shortest_paths),
        Costs::Float64(weights) => solve_all_pairs(py, &graph, &weights, solvers::floyd_warshall::shortest_paths),
    }
}

/// Runs Johnson's algorithm without the GIL.
#[pyfunction]
fn johnson(py: Python<'_>, graph: Network<'_>, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    match read_costs(weights, "weights")? {
        Costs::Int64(weights) => solve_all_pairs(py, &graph, &weights, solvers::johnson::shortest_paths),
        Costs::Float64(weights) => solve_all_pairs(py, &graph, &weights, solvers::johnson::shortest_paths),
    }
}

/// A shortest path between two nodes: its distance and its edges, from the source to the
/// target.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct Route {
    distance: i64,
    edges: Py<PyAny>,
}

impl Route {
    fn new(py: Python<'_>, distance: i64, edges: &[EdgeId]) -> PyResult<Self> {
        Ok(Self {
            distance,
            edges: edge_array(py, edges)?,
        })
    }
}

/// A digraph preprocessed once for fast shortest-path queries between two nodes.
///
/// The hierarchy keeps one query workspace, so queries reuse its buffers. A query holds it
/// for its whole search, so queries from several threads run one at a time.
#[pyclass(frozen, module = "campion.path_search")]
struct ContractionHierarchy {
    hierarchy: solvers::contraction_hierarchy::ContractionHierarchy,
    workspace: Mutex<QueryWorkspace>,
}

impl ContractionHierarchy {
    /// Takes the query workspace, or a fresh one if a panic interrupted the last query and
    /// may have left it inconsistent.
    fn lock_workspace(&self) -> MutexGuard<'_, QueryWorkspace> {
        self.workspace.lock().unwrap_or_else(|poisoned| {
            self.workspace.clear_poison();
            let mut workspace = poisoned.into_inner();
            *workspace = QueryWorkspace::new();
            workspace
        })
    }
}

#[pymethods]
impl ContractionHierarchy {
    /// Builds the hierarchy without the GIL.
    #[new]
    fn new(py: Python<'_>, graph: &Digraph, weights: &Bound<'_, PyAny>) -> PyResult<Self> {
        let weights = read_int64(weights, "a contraction hierarchy", "weights")?;
        let hierarchy = py
            .detach(|| solvers::contraction_hierarchy::ContractionHierarchy::build(&graph.0, &weights))
            .map_err(value_error)?;
        Ok(Self {
            hierarchy,
            workspace: Mutex::new(QueryWorkspace::new()),
        })
    }

    #[getter]
    fn node_count(&self) -> u32 {
        self.hierarchy.node_count()
    }

    #[getter]
    fn shortcut_count(&self) -> usize {
        self.hierarchy.shortcut_count()
    }

    /// Returns a shortest path from `source` to `target`, or `None` if `source` cannot
    /// reach `target`. It searches without the GIL.
    fn query(&self, py: Python<'_>, source: &Bound<'_, PyAny>, target: &Bound<'_, PyAny>) -> PyResult<Option<Route>> {
        let (source, target) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(target)?));
        let found = py
            .detach(|| {
                let mut workspace = self.lock_workspace();
                workspace.query(&self.hierarchy, source, target)?;
                Ok::<_, UnknownNode>(
                    workspace
                        .distance()
                        .map(|distance| (distance, workspace.path().to_vec())),
                )
            })
            .map_err(value_error)?;
        found
            .map(|(distance, edges)| Route::new(py, distance, &edges))
            .transpose()
    }
}

/// Finds a shortest path from `source` to `target` by A* search, guided by `heuristic`,
/// without the GIL.
#[pyfunction]
fn astar(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
    heuristic: &Bound<'_, PyAny>,
) -> PyResult<Option<Route>> {
    let weights = read_int64(weights, "A* search", "weights")?;
    let heuristic = read_int64(heuristic, "A* search", "a heuristic")?;
    let (source, target) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(target)?));
    let instance = single_source_instance(&graph, &weights, source)?;
    let mut workspace = AStarWorkspace::new();
    py.detach(|| workspace.query(&instance, target, &heuristic))
        .map_err(value_error)?;
    workspace
        .distance()
        .map(|distance| Route::new(py, distance, workspace.path()))
        .transpose()
}

/// Finds a shortest path from `source` to `target` by bidirectional Dijkstra without the
/// GIL.
#[pyfunction]
fn bidirectional_dijkstra(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
) -> PyResult<Option<Route>> {
    let weights = read_int64(weights, "bidirectional Dijkstra", "weights")?;
    let (source, target) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(target)?));
    let instance = single_source_instance(&graph, &weights, source)?;
    let mut workspace = BidirectionalWorkspace::new();
    py.detach(|| workspace.query(&instance, target)).map_err(value_error)?;
    workspace
        .distance()
        .map(|distance| Route::new(py, distance, workspace.path()))
        .transpose()
}

/// A simple path between two nodes that Yen's algorithm found: its length and its edges,
/// from the source to the target.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct SimplePath {
    length: i64,
    edges: Py<PyAny>,
}

/// Finds the first `k` simple paths from `source` to `target` by Yen's algorithm without
/// the GIL.
#[pyfunction]
fn yen(
    py: Python<'_>,
    graph: Network<'_>,
    weights: &Bound<'_, PyAny>,
    source: &Bound<'_, PyAny>,
    target: &Bound<'_, PyAny>,
    k: &Bound<'_, PyAny>,
) -> PyResult<Vec<SimplePath>> {
    let weights = read_int64(weights, "Yen's algorithm", "weights")?;
    let (source, target) = (NodeId::new(read_u32(source)?), NodeId::new(read_u32(target)?));
    let count = k.extract::<usize>().map_err(|error| {
        if error.is_instance_of::<PyOverflowError>(py) {
            PyValueError::new_err("k must be a count of zero or more")
        } else {
            error
        }
    })?;
    let instance = single_source_instance(&graph, &weights, source)?;
    let paths = py
        .detach(|| solvers::yen::shortest_simple_paths(&instance, target, count))
        .map_err(value_error)?;
    paths
        .iter()
        .map(|path| {
            Ok(SimplePath {
                length: path.length,
                edges: edge_array(py, &path.edges)?,
            })
        })
        .collect()
}

/// A cycle of least mean: `mean`, a `Fraction`, is its `weight` over its number of `arcs`,
/// it runs from `start` back to it along `edges`, and `potentials` holds each node's
/// potential, which proves that no cycle has a lower mean.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct MeanCycle {
    mean: Py<PyAny>,
    weight: i64,
    arcs: u32,
    start: usize,
    edges: Py<PyAny>,
    potentials: Py<PyAny>,
}

impl MeanCycle {
    fn new(py: Python<'_>, found: &solvers::min_mean_cycle::MeanCycle) -> PyResult<Self> {
        let (weight, arcs) = (found.mean.weight(), found.mean.arcs());
        Ok(Self {
            mean: fraction(py, weight, i64::from(arcs))?,
            weight,
            arcs,
            start: found.cycle.start.index(),
            edges: edge_array(py, &found.cycle.edges)?,
            potentials: numpy_array(py, found.potentials.iter().copied())?,
        })
    }
}

/// A cycle of least ratio: `ratio`, a `Fraction`, is its `weight` over its `time`, it runs
/// from `start` back to it along `edges`, and `potentials` holds each node's potential,
/// which proves that no cycle has a lower ratio.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct RatioCycle {
    ratio: Py<PyAny>,
    weight: i64,
    time: i64,
    start: usize,
    edges: Py<PyAny>,
    potentials: Py<PyAny>,
}

impl RatioCycle {
    fn new(py: Python<'_>, found: &solvers::min_ratio_cycle::RatioCycle) -> PyResult<Self> {
        let (weight, time) = (found.ratio.weight(), found.ratio.time());
        Ok(Self {
            ratio: fraction(py, weight, time)?,
            weight,
            time,
            start: found.cycle.start.index(),
            edges: edge_array(py, &found.cycle.edges)?,
            potentials: numpy_array(py, found.potentials.iter().copied())?,
        })
    }
}

/// A topological order of a digraph's nodes, which shows that its edges of finite weight
/// close no cycle.
#[pyclass(frozen, get_all, module = "campion.path_search")]
struct TopologicalOrder {
    nodes: Py<PyAny>,
}

impl TopologicalOrder {
    fn new(py: Python<'_>, order: &[NodeId]) -> PyResult<Self> {
        Ok(Self {
            nodes: node_array(py, order)?,
        })
    }
}

/// Returns `numerator / denominator` as a Python `fractions.Fraction`.
fn fraction(py: Python<'_>, numerator: i64, denominator: i64) -> PyResult<Py<PyAny>> {
    let fraction = py
        .import("fractions")?
        .getattr("Fraction")?
        .call1((numerator, denominator))?;
    Ok(fraction.unbind())
}

/// Finds a cycle of least mean by Howard's policy iteration without the GIL.
#[pyfunction]
fn min_mean_cycle(py: Python<'_>, graph: &Digraph, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let weights = read_int64(weights, "the minimum mean cycle", "weights")?;
    let instance = solvers::min_mean_cycle::Instance::new(&graph.0, &weights).map_err(value_error)?;
    match py.detach(|| solvers::min_mean_cycle::solve(&instance)) {
        MinMeanCycleOutcome::Optimal(found) => MeanCycle::new(py, &found)?.into_py_any(py),
        MinMeanCycleOutcome::Infeasible { order } => TopologicalOrder::new(py, &order)?.into_py_any(py),
    }
}

/// Finds a cycle of least ratio by Howard's policy iteration without the GIL.
#[pyfunction]
fn min_ratio_cycle(
    py: Python<'_>,
    graph: &Digraph,
    weights: &Bound<'_, PyAny>,
    times: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let weights = read_int64(weights, "the minimum ratio cycle", "weights")?;
    let times = read_int64(times, "the minimum ratio cycle", "times")?;
    let instance = solvers::min_ratio_cycle::Instance::new(&graph.0, &weights, &times).map_err(value_error)?;
    match py.detach(|| solvers::min_ratio_cycle::solve(&instance)) {
        MinRatioCycleOutcome::Optimal(found) => RatioCycle::new(py, &found)?.into_py_any(py),
        MinRatioCycleOutcome::Infeasible { order } => TopologicalOrder::new(py, &order)?.into_py_any(py),
    }
}

#[pymodule(gil_used = false)]
pub mod path_search {
    #[pymodule_export]
    use super::{
        AllPairsShortestPaths, ContractionHierarchy, Cycle, LongestPaths, MeanCycle, NegativeCycle, RatioCycle, Route,
        ShortestPaths, SimplePath, TopologicalOrder, astar, bellman_ford, bidirectional_dijkstra, dag_longest_paths,
        dag_shortest_paths, dijkstra, floyd_warshall, johnson, min_mean_cycle, min_ratio_cycle, yen,
    };
}
