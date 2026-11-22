//! Triangle counts, clustering and the k-truss decomposition, which `campion.graph`
//! reaches through the `campion._campion.graph` module.
//!
//! Each measure counts on the simple graph underneath either kind of graph. Exact
//! ratios cross as `fractions.Fraction`, whose integers have no fixed width, so no
//! `i128` part is rounded or narrowed.

use campion_graph::{Ratio, SimpleGraph, triangles, truss};
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use super::{Network, node_array, numpy_array};

/// Builds the simple graph underneath `network`, which forgets a `Digraph`'s
/// directions, and runs `measure` on it, both without the GIL.
fn measure_simple_graph<T: Send>(py: Python<'_>, network: &Network<'_>, measure: fn(&SimpleGraph) -> T) -> T {
    match network {
        Network::Directed(graph) => {
            let graph = &graph.get().0;
            py.detach(|| measure(&SimpleGraph::underlying(graph)))
        }
        Network::Undirected(graph) => {
            let graph = &graph.get().0;
            py.detach(|| measure(&SimpleGraph::new(graph)))
        }
    }
}

/// Returns `ratio` as an instance of `fraction`, the class `fractions.Fraction`.
fn to_fraction(fraction: &Bound<'_, PyAny>, ratio: Ratio) -> PyResult<Py<PyAny>> {
    Ok(fraction.call1((ratio.numerator(), ratio.denominator()))?.unbind())
}

/// The number of triangles that hold each node, and the number in the graph.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct TriangleCounts {
    per_node: Py<PyAny>,
    total: u64,
}

/// Runs the edge iterator without the GIL.
#[pyfunction]
pub(crate) fn triangle_counts(py: Python<'_>, graph: Network<'_>) -> PyResult<TriangleCounts> {
    let found = measure_simple_graph(py, &graph, triangles::count);
    Ok(TriangleCounts {
        // A node is in fewer than 2^63 triangles, so each count fits in an `int64`.
        per_node: numpy_array(py, found.per_node.iter().map(|&count| count as i64))?,
        total: found.total,
    })
}

/// Each node's local clustering and the transitivity as `Fraction`s, and the average
/// clustering as a `float`.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct Clustering {
    local: Py<PyTuple>,
    average: f64,
    transitivity: Py<PyAny>,
}

/// Runs the edge iterator for the clustering without the GIL.
#[pyfunction]
pub(crate) fn clustering(py: Python<'_>, graph: Network<'_>) -> PyResult<Clustering> {
    let found = measure_simple_graph(py, &graph, triangles::clustering);
    let fraction = py.import("fractions")?.getattr("Fraction")?;
    let local: Vec<Py<PyAny>> = found
        .local
        .iter()
        .map(|&ratio| to_fraction(&fraction, ratio))
        .collect::<PyResult<_>>()?;
    Ok(Clustering {
        local: PyTuple::new(py, local)?.unbind(),
        average: found.average,
        transitivity: to_fraction(&fraction, found.transitivity)?,
    })
}

/// Each edge's truss number, or -1 for a self-loop, the peeling order of the distinct
/// pairs, one row of two nodes each, and the largest truss number.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct TrussDecomposition {
    truss_numbers: Py<PyAny>,
    order: Py<PyAny>,
    max_truss: u32,
}

/// Runs Wang and Cheng's peeling without the GIL.
#[pyfunction]
pub(crate) fn truss_decomposition(py: Python<'_>, graph: Network<'_>) -> PyResult<TrussDecomposition> {
    let found = measure_simple_graph(py, &graph, truss::truss_decomposition);
    let truss_numbers = found.truss_numbers.iter().map(|number| number.map_or(-1, i64::from));
    Ok(TrussDecomposition {
        truss_numbers: numpy_array(py, truss_numbers)?,
        order: node_array(py, found.order.as_flattened())?
            .bind(py)
            .call_method1("reshape", (-1, 2))?
            .unbind(),
        max_truss: found.max_truss,
    })
}
