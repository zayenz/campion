//! Feasible circulations and b-flows, which `campion.graph` reaches through the
//! `campion._campion.graph` module.

use campion_graph::circulation::{self, CirculationOutcome, Instance};
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;

use super::{Digraph, node_array, numpy_array, read_int64, value_error};

const SOLVER: &str = "feasible_circulation";

/// The nodes of a barrier, in ascending order, whose requirement exceeds what the
/// edges entering them can bring in, so no flow meets the supplies.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct HoffmanBarrier {
    nodes: Py<PyAny>,
}

/// Finds a flow within the bounds that meets the supplies by one maximum flow,
/// without the GIL. Returns the flow per edge, or a [`HoffmanBarrier`]. Lower bounds
/// of `None` are all zero. The graph is copied, because an instance owns its graph.
#[pyfunction]
#[pyo3(signature = (graph, supplies, capacities, lower_bounds = None))]
pub(crate) fn feasible_circulation(
    py: Python<'_>,
    graph: &Digraph,
    supplies: &Bound<'_, PyAny>,
    capacities: &Bound<'_, PyAny>,
    lower_bounds: Option<&Bound<'_, PyAny>>,
) -> PyResult<Py<PyAny>> {
    let supplies = read_int64(supplies, SOLVER, "supplies")?;
    let upper_bounds = read_int64(capacities, SOLVER, "capacities")?;
    let lower_bounds = match lower_bounds {
        Some(values) => read_int64(values, SOLVER, "lower bounds")?,
        None => vec![0; graph.0.edge_count() as usize],
    };
    let instance =
        Instance::new(graph.0.as_ref().clone(), supplies, lower_bounds, upper_bounds).map_err(value_error)?;
    match py.detach(|| circulation::solve(&instance)) {
        CirculationOutcome::Feasible { flows } => numpy_array(py, flows),
        CirculationOutcome::Infeasible { barrier } => HoffmanBarrier {
            nodes: node_array(py, &barrier)?,
        }
        .into_py_any(py),
    }
}
