//! Degeneracy, greedy colourings, chordal recognition and tree decompositions, which
//! `campion.graph` reaches through the `campion._campion.graph` module.

use campion_graph::tree_decomposition::{self as elimination, Elimination};
use campion_graph::{NodeId, chordal, colouring, degeneracy};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use super::{Graph, id_array, node_array, numpy_array, offset_array};

/// The core number of each node, a degeneracy order and the degeneracy.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct CoreDecomposition {
    core_numbers: Py<PyAny>,
    order: Py<PyAny>,
    degeneracy: u32,
}

/// Runs Batagelj and Zaversnik's peeling without the GIL.
#[pyfunction]
pub(crate) fn core_decomposition(py: Python<'_>, graph: &Graph) -> PyResult<CoreDecomposition> {
    let found = py.detach(|| degeneracy::core_decomposition(&graph.0));
    Ok(CoreDecomposition {
        core_numbers: id_array(py, found.core_numbers.iter().map(|&core| core as usize))?,
        order: node_array(py, &found.order)?,
        degeneracy: found.degeneracy,
    })
}

/// A proper colouring: each node's colour and the number of colours, with a clique
/// whose size is a lower bound on the number of colours any colouring needs.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct Colouring {
    colours: Py<PyAny>,
    colour_count: u32,
    clique: Py<PyAny>,
}

impl Colouring {
    fn new(py: Python<'_>, found: colouring::Colouring, clique: &[NodeId]) -> PyResult<Self> {
        Ok(Self {
            colours: id_array(py, found.colours.iter().map(|&colour| colour as usize))?,
            colour_count: found.colour_count,
            clique: node_array(py, clique)?,
        })
    }
}

/// Returns the colouring heuristic that `algorithm` names.
fn read_heuristic(algorithm: &str) -> PyResult<fn(&campion_graph::Graph) -> colouring::Colouring> {
    match algorithm {
        "dsatur" => Ok(colouring::dsatur),
        "largest_first" => Ok(colouring::largest_first),
        "smallest_last" => Ok(colouring::smallest_last),
        "rlf" => Ok(colouring::rlf),
        _ => Err(PyValueError::new_err(format!(
            "unknown colouring algorithm: {algorithm:?}"
        ))),
    }
}

/// Runs a greedy colouring heuristic and the greedy clique without the GIL.
#[pyfunction]
pub(crate) fn greedy_colouring(py: Python<'_>, graph: &Graph, algorithm: &str) -> PyResult<Colouring> {
    let colour = read_heuristic(algorithm)?;
    let (found, clique) = py.detach(|| (colour(&graph.0), colouring::greedy_clique(&graph.0)));
    Colouring::new(py, found, &clique)
}

/// A perfect elimination order of a chordal graph, with the optimal colouring, whose
/// clique is a maximum clique, and a maximum independent set that it gives.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct PerfectEliminationOrder {
    order: Py<PyAny>,
    colouring: Py<Colouring>,
    independent_set: Py<PyAny>,
}

/// A cycle of four or more nodes with no chord, in walking order.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct ChordlessCycle {
    nodes: Py<PyAny>,
}

/// Runs maximum cardinality search, and on a chordal graph the clique, colouring and
/// independent set of its order, without the GIL.
#[pyfunction]
pub(crate) fn recognise_chordal(py: Python<'_>, graph: &Graph) -> PyResult<Py<PyAny>> {
    let found = py.detach(|| {
        chordal::recognise(&graph.0).map(|order| {
            let clique = order.maximum_clique();
            let independent_set = order.maximum_independent_set();
            (order.colouring(), clique, independent_set, order)
        })
    });
    match found {
        Ok((colouring, clique, independent_set, order)) => PerfectEliminationOrder {
            order: node_array(py, order.order())?,
            colouring: Py::new(py, Colouring::new(py, colouring, &clique)?)?,
            independent_set: node_array(py, &independent_set)?,
        }
        .into_py_any(py),
        Err(cycle) => ChordlessCycle {
            nodes: node_array(py, &cycle.nodes)?,
        }
        .into_py_any(py),
    }
}

/// A tree decomposition from an elimination order. Bag `i` holds `order[i]` and its
/// later neighbours in the fill graph, which are
/// `bag_nodes[bag_offsets[i]:bag_offsets[i + 1]]`. Each row of `edges` joins two bags.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct TreeDecomposition {
    order: Py<PyAny>,
    bag_nodes: Py<PyAny>,
    bag_offsets: Py<PyAny>,
    edges: Py<PyAny>,
    width: u32,
}

/// Returns the elimination heuristic that `algorithm` names.
fn read_elimination(algorithm: &str) -> PyResult<fn(&campion_graph::Graph) -> Elimination> {
    match algorithm {
        "min_fill" => Ok(elimination::min_fill),
        "min_degree" => Ok(elimination::min_degree),
        _ => Err(PyValueError::new_err(format!(
            "unknown tree decomposition algorithm: {algorithm:?}"
        ))),
    }
}

/// Runs a greedy elimination heuristic without the GIL.
#[pyfunction]
pub(crate) fn tree_decomposition(py: Python<'_>, graph: &Graph, algorithm: &str) -> PyResult<TreeDecomposition> {
    let eliminate = read_elimination(algorithm)?;
    let found = py.detach(|| eliminate(&graph.0));
    let decomposition = &found.decomposition;
    let bags = &decomposition.bags;
    let nodes = bags.iter().flatten().map(|node| node.index());
    let ends = decomposition.edges.iter().flatten().map(|&bag| bag as i64);
    Ok(TreeDecomposition {
        order: node_array(py, &found.order)?,
        bag_nodes: id_array(py, nodes)?,
        bag_offsets: offset_array(py, bags.iter().map(Vec::len))?,
        edges: numpy_array(py, ends)?
            .bind(py)
            .call_method1("reshape", (-1, 2))?
            .unbind(),
        width: decomposition.width(),
    })
}
