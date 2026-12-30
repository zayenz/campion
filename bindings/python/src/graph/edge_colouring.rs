//! Edge colouring, which `campion.graph` reaches through the `campion._campion.graph`
//! module.

use campion_graph::edge_colouring;
use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::{Graph, numpy_array};

create_exception!(
    campion.graph,
    ParallelEdgesError,
    PyValueError,
    "A graph to edge-colour has parallel edges and is not bipartite."
);

/// A proper edge colouring: each edge's colour, or -1 for a self-loop, the number of
/// colours, and the maximum degree, a lower bound on the number of colours any edge
/// colouring needs.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct EdgeColouring {
    colours: Py<PyAny>,
    colour_count: u32,
    maximum_degree: u32,
}

/// Colours the edges by alternating paths on a bipartite graph, and by Misra and Gries's
/// algorithm on any other, without the GIL.
#[pyfunction]
pub(crate) fn colour_edges(py: Python<'_>, graph: &Graph) -> PyResult<EdgeColouring> {
    let found = py
        .detach(|| edge_colouring::colour_edges(&graph.0))
        .map_err(|error| ParallelEdgesError::new_err(error.to_string()))?;
    let colours = found.colours.iter().map(|colour| colour.map_or(-1, i64::from));
    Ok(EdgeColouring {
        colours: numpy_array(py, colours)?,
        colour_count: found.colour_count,
        maximum_degree: found.maximum_degree,
    })
}
