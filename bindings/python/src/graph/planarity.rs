//! Planarity testing, which `campion.graph` reaches through the `campion._campion.graph`
//! module.

use campion_graph::planarity::{self as solver, KuratowskiGraph, PlanarityOutcome};
use pyo3::IntoPyObjectExt;
use pyo3::prelude::*;

use super::{Graph, arc_array, edge_array};

/// A drawing in the plane without crossings: the arcs leaving each node in clockwise
/// order, node after node, and the number of faces.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct Embedding {
    rotation: Py<PyAny>,
    face_count: u32,
}

/// The edges, in ascending order, of a subdivision of K5 or K3,3, and which of the two it
/// is, as run records name it.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct KuratowskiSubdivision {
    graph: &'static str,
    edges: Py<PyAny>,
}

/// Runs the left-right test, and on a graph that is not planar extracts the subdivision,
/// without the GIL.
#[pyfunction]
pub(crate) fn planarity(py: Python<'_>, graph: &Graph) -> PyResult<Py<PyAny>> {
    match py.detach(|| solver::solve(&graph.0)) {
        PlanarityOutcome::Planar(embedding) => Embedding {
            rotation: arc_array(py, &embedding.rotation)?,
            face_count: embedding.face_count,
        }
        .into_py_any(py),
        PlanarityOutcome::NonPlanar(subdivision) => KuratowskiSubdivision {
            graph: match subdivision.graph {
                KuratowskiGraph::K5 => "K5",
                KuratowskiGraph::K33 => "K3,3",
            },
            edges: edge_array(py, &subdivision.edges)?,
        }
        .into_py_any(py),
    }
}

/// Runs the left-right test alone, without the GIL.
#[pyfunction]
pub(crate) fn is_planar(py: Python<'_>, graph: &Graph) -> bool {
    py.detach(|| solver::is_planar(&graph.0))
}
