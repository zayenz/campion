//! Maximal clique enumeration, which `campion.graph` reaches through the
//! `campion._campion.graph` module.
//!
//! The cliques are collected in Rust, and a limit stops the enumeration through its
//! callback, so no Python code runs inside it.

use std::ops::ControlFlow;

use campion_graph::NodeId;
use campion_graph::maximal_cliques::enumerate;
use pyo3::prelude::*;

use super::{Graph, node_array, read_count};

/// Enumerates the maximal cliques of `graph` without the GIL and returns each as a
/// read-only array of its nodes in ascending order, at most `limit` of them.
#[pyfunction]
#[pyo3(signature = (graph, limit))]
pub(crate) fn maximal_cliques(
    py: Python<'_>,
    graph: &Graph,
    limit: Option<&Bound<'_, PyAny>>,
) -> PyResult<Vec<Py<PyAny>>> {
    let limit = limit.map(|limit| read_count(limit, "limit")).transpose()?;
    let cliques = py.detach(|| collect_cliques(&graph.0, limit));
    cliques.iter().map(|clique| node_array(py, clique)).collect()
}

/// Returns the maximal cliques in the order the enumeration finds them, stopping once
/// it has `limit` of them.
fn collect_cliques(graph: &campion_graph::Graph, limit: Option<usize>) -> Vec<Vec<NodeId>> {
    let mut cliques = Vec::new();
    if limit == Some(0) {
        return cliques;
    }
    let _ = enumerate(graph, |clique| {
        cliques.push(clique.to_vec());
        if Some(cliques.len()) == limit {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    cliques
}
