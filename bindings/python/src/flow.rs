//! The `campion._campion.flow` module, which `campion.flow` wraps.
//!
//! It takes the `Graph` and `Digraph` of `campion._campion.graph` directly. Each solve
//! builds and checks its network from copies of the caller's arrays, as there, so it runs
//! without the GIL.

use std::iter::zip;
use std::sync::{Mutex, MutexGuard};

use campion_flow::bipartite::{self, CostOverflow, Link, Outcome, Quota};
use campion_flow::chinese_postman::{Instance, PostmanOutcome};
use campion_flow::ssp::{Rounding, SspWorkspace as Workspace};
use campion_flow::{FlowCost, FlowOutcome};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyTypeError, PyValueError};
use pyo3::prelude::*;

use crate::graph::{
    ArrayElement, Costs, Digraph, Network as AnyGraph, arc_array, edge_array, id_array, numpy_array, read_costs,
    read_int64, read_node_ids, read_u32, value_error,
};

/// A cost type that a flow solve takes from Python and gives back.
trait PyFlowCost: FlowCost + ArrayElement + Send + Sync + for<'py> IntoPyObject<'py> {}

impl<C: FlowCost + ArrayElement + Send + Sync + for<'py> IntoPyObject<'py>> PyFlowCost for C {}

/// A network of the cost type that the dtype of its costs chose.
enum Network {
    Int64(campion_flow::Network<i64>),
    Float64(campion_flow::Network<f64>),
}

/// Builds and checks the network of a solve. `lower_bounds` of `None` puts every lower
/// bound at zero.
fn read_network(
    graph: &Digraph,
    supplies: &Bound<'_, PyAny>,
    capacities: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
    lower_bounds: Option<&Bound<'_, PyAny>>,
) -> PyResult<Network> {
    let edges = graph.0.edge_count();
    let supplies = read_int64(supplies, "a network", "supplies")?;
    let capacities = read_int64(capacities, "a network", "capacities")?;
    check_per_edge(edges, capacities.len(), "capacities")?;
    let lower_bounds = match lower_bounds {
        Some(values) => read_int64(values, "a network", "lower bounds")?,
        None => vec![0; capacities.len()],
    };
    check_per_edge(edges, lower_bounds.len(), "lower bounds")?;
    let amounts = Amounts {
        supplies,
        lower_bounds,
        capacities,
    };
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => build_network(graph, amounts, costs).map(Network::Int64),
        Costs::Float64(costs) => build_network(graph, amounts, costs).map(Network::Float64),
    }
}

/// The amounts of a network, whatever its cost type: a supply per node, and a lower bound
/// and a capacity per edge.
struct Amounts {
    supplies: Vec<i64>,
    lower_bounds: Vec<i64>,
    capacities: Vec<i64>,
}

/// Refuses `count` values of a per-edge array `name` that do not match the graph's edges.
fn check_per_edge(edges: u32, count: usize, name: &str) -> PyResult<()> {
    if count == edges as usize {
        Ok(())
    } else {
        Err(PyValueError::new_err(format!(
            "the graph has {edges} edges but {count} {name}"
        )))
    }
}

fn build_network<C: FlowCost>(graph: &Digraph, amounts: Amounts, costs: Vec<C>) -> PyResult<campion_flow::Network<C>> {
    check_per_edge(graph.0.edge_count(), costs.len(), "costs")?;
    let arcs = zip(zip(amounts.lower_bounds, amounts.capacities), costs)
        .map(|((lower, capacity), cost)| campion_flow::Arc { lower, capacity, cost })
        .collect();
    campion_flow::Network::new((*graph.0).clone(), amounts.supplies, arcs).map_err(value_error)
}

/// An optimal flow: each edge's flow, each node's potential, under which no residual arc
/// has a negative reduced cost, and the flow's total cost.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct OptimalFlow {
    flows: Py<PyAny>,
    potentials: Py<PyAny>,
    cost: Py<PyAny>,
}

impl OptimalFlow {
    fn new<C: PyFlowCost>(py: Python<'_>, optimal: campion_flow::OptimalFlow<C>, cost: C) -> PyResult<Self> {
        Ok(Self {
            flows: numpy_array(py, optimal.flows)?,
            potentials: numpy_array(py, optimal.potentials)?,
            cost: cost.into_py_any(py)?,
        })
    }
}

/// A set of nodes, `True` per node inside, whose net demand exceeds what can enter it.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct InfeasibleCut {
    inside: Py<PyAny>,
}

impl InfeasibleCut {
    fn new(py: Python<'_>, cut: campion_flow::InfeasibleCut) -> PyResult<Self> {
        Ok(Self {
            inside: numpy_array(py, cut.inside)?,
        })
    }
}

/// A feasible flow per edge and a cycle of infinite edges of negative total cost, in
/// cycle order.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct UnboundedCycle {
    flows: Py<PyAny>,
    cycle: Py<PyAny>,
}

/// Returns the Python object of a solve's outcome, with the total cost of an optimal flow.
fn outcome_object<C: PyFlowCost>(
    py: Python<'_>,
    network: &campion_flow::Network<C>,
    outcome: FlowOutcome<C>,
) -> PyResult<Py<PyAny>> {
    match outcome {
        FlowOutcome::Optimal(optimal) => {
            let cost = network.check_flow(&optimal.flows).map_err(value_error)?;
            OptimalFlow::new(py, optimal, cost)?.into_py_any(py)
        }
        FlowOutcome::Infeasible(cut) => InfeasibleCut::new(py, cut)?.into_py_any(py),
        FlowOutcome::Unbounded(unbounded) => UnboundedCycle {
            flows: numpy_array(py, unbounded.flows)?,
            cycle: edge_array(py, &unbounded.cycle)?,
        }
        .into_py_any(py),
    }
}

fn solve_ssp<C: PyFlowCost>(py: Python<'_>, network: &campion_flow::Network<C>) -> PyResult<Py<PyAny>> {
    let outcome = py.detach(|| campion_flow::ssp::solve(network)).map_err(value_error)?;
    outcome_object(py, network, outcome)
}

/// Runs successive shortest paths without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, supplies, capacities, costs, lower_bounds = None))]
fn ssp(
    py: Python<'_>,
    graph: &Digraph,
    supplies: &Bound<'_, PyAny>,
    capacities: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
    lower_bounds: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    match read_network(graph, supplies, capacities, costs, lower_bounds)? {
        Network::Int64(network) => solve_ssp(py, &network),
        Network::Float64(network) => solve_ssp(py, &network),
    }
}

/// Runs network simplex without the GIL.
#[pyfunction]
#[pyo3(signature = (graph, supplies, capacities, costs, lower_bounds = None))]
fn network_simplex(
    py: Python<'_>,
    graph: &Digraph,
    supplies: &Bound<'_, PyAny>,
    capacities: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
    lower_bounds: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let Network::Int64(network) = read_network(graph, supplies, capacities, costs, lower_bounds)? else {
        return Err(PyTypeError::new_err(
            "network simplex takes costs of dtype int64, in the machine's byte order",
        ));
    };
    let outcome = py.detach(|| campion_flow::network_simplex::solve(&network));
    outcome_object(py, &network, outcome)
}

/// The workspaces of an [`SspWorkspace`], one per cost type, each with the potentials of
/// its last solve.
#[derive(Default)]
struct Workspaces {
    int64: Workspace<i64>,
    float64: Workspace<f64>,
}

/// The buffers and potentials of successive shortest paths, kept between solves.
///
/// A solve holds the workspace for its whole run, so solves from several threads run one
/// at a time.
#[pyclass(frozen, module = "campion.flow")]
struct SspWorkspace {
    workspaces: Mutex<Workspaces>,
}

impl SspWorkspace {
    /// Takes the workspaces, or fresh ones if a panic interrupted the last solve and may
    /// have left them inconsistent.
    fn lock(&self) -> MutexGuard<'_, Workspaces> {
        self.workspaces.lock().unwrap_or_else(|poisoned| {
            self.workspaces.clear_poison();
            let mut workspaces = poisoned.into_inner();
            *workspaces = Workspaces::default();
            workspaces
        })
    }
}

/// Solves `network` in `workspace`, from its held potentials if `warm`, and copies out
/// the outcome.
fn solve_in<C: FlowCost>(
    workspace: &mut Workspace<C>,
    network: &campion_flow::Network<C>,
    warm: bool,
) -> Result<FlowOutcome<C>, Rounding> {
    let outcome = if warm {
        workspace.solve_warm(network)?
    } else {
        workspace.solve(network)?
    };
    Ok(outcome.to_outcome())
}

#[pymethods]
impl SspWorkspace {
    #[new]
    fn new() -> Self {
        Self {
            workspaces: Mutex::new(Workspaces::default()),
        }
    }

    /// Solves a network as `ssp` does, without the GIL, from the held potentials of the
    /// network's cost type if `warm`.
    #[pyo3(signature = (graph, supplies, capacities, costs, lower_bounds = None, *, warm))]
    #[allow(clippy::too_many_arguments)]
    fn solve(
        &self,
        py: Python<'_>,
        graph: &Digraph,
        supplies: &Bound<'_, PyAny>,
        capacities: &Bound<'_, PyAny>,
        costs: &Bound<'_, PyAny>,
        lower_bounds: Option<&Bound<'_, PyAny>>,
        warm: bool,
    ) -> PyResult<Py<PyAny>> {
        match read_network(graph, supplies, capacities, costs, lower_bounds)? {
            Network::Int64(network) => {
                let outcome = py.detach(|| solve_in(&mut self.lock().int64, &network, warm));
                outcome_object(py, &network, outcome.map_err(value_error)?)
            }
            Network::Float64(network) => {
                let outcome = py.detach(|| solve_in(&mut self.lock().float64, &network, warm));
                outcome_object(py, &network, outcome.map_err(value_error)?)
            }
        }
    }

    /// Replaces the held potentials of the cost type that their dtype chooses. It waits
    /// for a running solve without the GIL.
    fn set_potentials(&self, py: Python<'_>, potentials: &Bound<'_, PyAny>) -> PyResult<()> {
        let potentials = read_costs(potentials, "potentials")?;
        py.detach(|| match potentials {
            Costs::Int64(potentials) => self.lock().int64.set_potentials(&potentials),
            Costs::Float64(potentials) => self.lock().float64.set_potentials(&potentials),
        });
        Ok(())
    }
}

/// A shortest closed walk over every edge: its arcs in order and its total weight.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct Tour {
    walk: Py<PyAny>,
    weight: i64,
}

/// A set of nodes, `True` per node inside, that no edge leaves, with edges at it and away
/// from it.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct ClosedSet {
    inside: Py<PyAny>,
}

/// Finds a shortest closed walk over every edge without the GIL.
#[pyfunction]
fn chinese_postman(py: Python<'_>, graph: AnyGraph<'_>, weights: &Bound<'_, PyAny>) -> PyResult<Py<PyAny>> {
    let weights = read_int64(weights, "the Chinese postman", "weights")?;
    let instance = match graph {
        AnyGraph::Directed(graph) => Instance::directed((*graph.get().0).clone(), weights),
        AnyGraph::Undirected(graph) => Instance::undirected((*graph.get().0).clone(), weights),
    }
    .map_err(value_error)?;
    match py
        .detach(|| campion_flow::chinese_postman::solve(&instance))
        .map_err(value_error)?
    {
        PostmanOutcome::Optimal(tour) => Tour {
            walk: arc_array(py, &tour.walk)?,
            weight: tour.weight,
        }
        .into_py_any(py),
        PostmanOutcome::Infeasible(set) => ClosedSet {
            inside: numpy_array(py, set.inside)?,
        }
        .into_py_any(py),
    }
}

/// A solution of a transportation, b-matching or semi-assignment problem, its cost, and
/// the optimal flow of the problem's network that proves it.
#[pyclass(frozen, get_all, module = "campion.flow")]
struct BipartiteSolution {
    solution: Py<PyAny>,
    cost: Py<PyAny>,
    flow: Py<OptimalFlow>,
}

/// The links of a bipartite problem, of the cost type that the dtype of their costs chose.
enum Links {
    Int64(Vec<Link<i64>>),
    Float64(Vec<Link<f64>>),
}

/// Reads a link per position of `rows`, `columns` and `costs`.
fn read_links(rows: &Bound<'_, PyAny>, columns: &Bound<'_, PyAny>, costs: &Bound<'_, PyAny>) -> PyResult<Links> {
    let rows = read_node_ids(rows)?;
    let columns = read_node_ids(columns)?;
    match read_costs(costs, "costs")? {
        Costs::Int64(costs) => zip_links(&rows, &columns, costs).map(Links::Int64),
        Costs::Float64(costs) => zip_links(&rows, &columns, costs).map(Links::Float64),
    }
}

fn zip_links<C>(rows: &[u32], columns: &[u32], costs: Vec<C>) -> PyResult<Vec<Link<C>>> {
    if rows.len() != columns.len() || rows.len() != costs.len() {
        return Err(PyValueError::new_err(
            "rows, columns and costs must have one entry per link",
        ));
    }
    let links = zip(zip(rows, columns), costs).map(|((&row, &column), cost)| Link { row, column, cost });
    Ok(links.collect())
}

/// Returns the Python object of a builder's outcome, with `solution_array` converting its
/// solution.
fn bipartite_object<S, C: PyFlowCost>(
    py: Python<'_>,
    outcome: Result<Outcome<S, C>, CostOverflow>,
    solution_array: fn(Python<'_>, S) -> PyResult<Py<PyAny>>,
) -> PyResult<Py<PyAny>> {
    match outcome.map_err(value_error)? {
        Outcome::Optimal { solution, cost, flow } => BipartiteSolution {
            solution: solution_array(py, solution)?,
            cost: cost.into_py_any(py)?,
            flow: Py::new(py, OptimalFlow::new(py, flow, cost)?)?,
        }
        .into_py_any(py),
        Outcome::Infeasible(cut) => InfeasibleCut::new(py, cut)?.into_py_any(py),
    }
}

fn solve_transportation<C: PyFlowCost>(
    py: Python<'_>,
    supplies: &[i64],
    demands: &[i64],
    links: &[Link<C>],
) -> PyResult<Py<PyAny>> {
    let problem = bipartite::Transportation::new(supplies, demands, links).map_err(value_error)?;
    let outcome = py.detach(|| problem.solve());
    bipartite_object(py, outcome, numpy_array)
}

/// Builds a transportation problem and solves it without the GIL.
#[pyfunction]
fn transportation(
    py: Python<'_>,
    supplies: &Bound<'_, PyAny>,
    demands: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    columns: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let supplies = read_int64(supplies, "a transportation problem", "supplies")?;
    let demands = read_int64(demands, "a transportation problem", "demands")?;
    match read_links(rows, columns, costs)? {
        Links::Int64(links) => solve_transportation(py, &supplies, &demands, &links),
        Links::Float64(links) => solve_transportation(py, &supplies, &demands, &links),
    }
}

fn solve_b_matching<C: PyFlowCost>(
    py: Python<'_>,
    row_degrees: &[i64],
    column_degrees: &[i64],
    links: &[Link<C>],
) -> PyResult<Py<PyAny>> {
    let problem = bipartite::BMatching::new(row_degrees, column_degrees, links).map_err(value_error)?;
    let outcome = py.detach(|| problem.solve());
    bipartite_object(py, outcome, |py, chosen| id_array(py, chosen.into_iter()))
}

/// Builds a bipartite b-matching problem and solves it without the GIL.
#[pyfunction]
fn b_matching(
    py: Python<'_>,
    row_degrees: &Bound<'_, PyAny>,
    column_degrees: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    columns: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let row_degrees = read_int64(row_degrees, "a b-matching problem", "row degrees")?;
    let column_degrees = read_int64(column_degrees, "a b-matching problem", "column degrees")?;
    match read_links(rows, columns, costs)? {
        Links::Int64(links) => solve_b_matching(py, &row_degrees, &column_degrees, &links),
        Links::Float64(links) => solve_b_matching(py, &row_degrees, &column_degrees, &links),
    }
}

fn solve_semi_assignment<C: PyFlowCost>(
    py: Python<'_>,
    row_count: u32,
    quotas: &[Quota],
    links: &[Link<C>],
) -> PyResult<Py<PyAny>> {
    let problem = bipartite::SemiAssignment::new(row_count, quotas, links).map_err(value_error)?;
    let outcome = py.detach(|| problem.solve());
    bipartite_object(py, outcome, |py, columns| {
        id_array(py, columns.into_iter().map(|column| column as usize))
    })
}

/// Reads a quota per column from its lower and upper bounds.
fn read_quotas(lower_quotas: &Bound<'_, PyAny>, upper_quotas: &Bound<'_, PyAny>) -> PyResult<Vec<Quota>> {
    let lowers = read_int64(lower_quotas, "a semi-assignment problem", "lower quotas")?;
    let uppers = read_int64(upper_quotas, "a semi-assignment problem", "upper quotas")?;
    if lowers.len() != uppers.len() {
        return Err(PyValueError::new_err(
            "lower and upper quotas must have one entry per column",
        ));
    }
    Ok(zip(lowers, uppers)
        .map(|(lower, upper)| Quota { lower, upper })
        .collect())
}

/// Builds a semi-assignment problem and solves it without the GIL.
#[pyfunction]
fn semi_assignment(
    py: Python<'_>,
    row_count: &Bound<'_, PyAny>,
    lower_quotas: &Bound<'_, PyAny>,
    upper_quotas: &Bound<'_, PyAny>,
    rows: &Bound<'_, PyAny>,
    columns: &Bound<'_, PyAny>,
    costs: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let row_count = read_u32(row_count)?;
    let quotas = read_quotas(lower_quotas, upper_quotas)?;
    match read_links(rows, columns, costs)? {
        Links::Int64(links) => solve_semi_assignment(py, row_count, &quotas, &links),
        Links::Float64(links) => solve_semi_assignment(py, row_count, &quotas, &links),
    }
}

#[pymodule(gil_used = false)]
pub mod flow {
    #[pymodule_export]
    use super::{
        BipartiteSolution, ClosedSet, InfeasibleCut, OptimalFlow, SspWorkspace, Tour, UnboundedCycle, b_matching,
        chinese_postman, network_simplex, semi_assignment, ssp, transportation,
    };
}
