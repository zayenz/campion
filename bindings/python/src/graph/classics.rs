//! Dominator trees, 2-SAT and Euler trails, which `campion.graph` reaches through the
//! `campion._campion.graph` module.
//!
//! 2-SAT literals cross as signed integers over variables counted from one, as a DIMACS
//! `p cnf` file writes them, so `-v` is the negation of variable `v`.

use campion_graph::euler::{self, EulerOutcome, Obstruction};
use campion_graph::two_sat::{self, Formula, FormulaError, Literal, Satisfiability};
use campion_graph::{ArcId, NodeId, dominators};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::prelude::*;

use super::{Digraph, Network, arc_array, node_array, numpy_array, read_u32, value_error};

/// Each node's immediate dominator, or -1 for the root and for nodes the root cannot
/// reach, a low-high order of the reachable nodes, and the sum of their depths in the
/// tree.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct DominatorTree {
    immediate_dominators: Py<PyAny>,
    low_high_order: Py<PyAny>,
    depth_sum: u64,
}

/// Runs Lengauer and Tarjan's algorithm and Georgiadis and Tarjan's low-high order
/// without the GIL.
#[pyfunction]
pub(crate) fn dominator_tree(py: Python<'_>, graph: &Digraph, root: &Bound<'_, PyAny>) -> PyResult<DominatorTree> {
    let root = NodeId::new(read_u32(root)?);
    let instance = dominators::Instance::new(&graph.0, root).map_err(value_error)?;
    let found = py.detach(|| dominators::dominator_tree(&instance));
    let parents = found
        .immediate_dominators
        .iter()
        .map(|dominator| dominator.map_or(-1, |node| node.index() as i64));
    Ok(DominatorTree {
        immediate_dominators: numpy_array(py, parents)?,
        low_high_order: node_array(py, &found.low_high_order)?,
        depth_sum: found.depth_sum,
    })
}

/// A closed walk of implications through a literal and its negation, which proves a
/// formula unsatisfiable. Clause `clauses[i]` holds the negation of `literals[i]` and
/// the next literal, wrapping round at the end.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct ImplicationCycle {
    literals: Py<PyAny>,
    clauses: Py<PyAny>,
}

/// Runs Aspvall, Plass and Tarjan's algorithm without the GIL. Returns a value per
/// variable, or an [`ImplicationCycle`].
#[pyfunction(name = "two_sat")]
pub(crate) fn solve_two_sat(
    py: Python<'_>,
    variable_count: &Bound<'_, PyAny>,
    clauses: &Bound<'_, PyAny>,
) -> PyResult<Py<PyAny>> {
    let formula = read_formula(read_u32(variable_count)?, clauses)?;
    match py.detach(|| two_sat::solve(&formula)) {
        Satisfiability::Satisfiable(assignment) => numpy_array(py, assignment),
        Satisfiability::Unsatisfiable(cycle) => ImplicationCycle {
            literals: numpy_array(py, cycle.steps.iter().map(|step| signed_literal(step.literal)))?,
            clauses: numpy_array(py, cycle.steps.iter().map(|step| step.clause as i64))?,
        }
        .into_py_any(py),
    }
}

/// Reads a sequence of clauses, each a sequence of one or two signed literals.
fn read_formula(variable_count: u32, clauses: &Bound<'_, PyAny>) -> PyResult<Formula> {
    // Checked first, because a `Literal` of a variable beyond the limit panics.
    if variable_count > two_sat::MAX_VARIABLES {
        return Err(value_error(FormulaError::TooManyVariables { variable_count }));
    }
    let clauses = clauses
        .try_iter()?
        .enumerate()
        .map(|(position, clause)| read_clause(&clause?, position, variable_count))
        .collect::<PyResult<_>>()?;
    Formula::new(variable_count, clauses).map_err(value_error)
}

/// Reads the clause at `position`, counted from zero. A clause of one literal `l` is
/// `l ∨ l`.
fn read_clause(clause: &Bound<'_, PyAny>, position: usize, variable_count: u32) -> PyResult<[Literal; 2]> {
    let literals: Vec<i64> = clause.extract().map_err(|error: PyErr| {
        if error.is_instance_of::<PyOverflowError>(clause.py()) {
            PyValueError::new_err(format!("clause {position} has a literal outside 64 bits"))
        } else {
            error
        }
    })?;
    let literals = literals
        .iter()
        .map(|&literal| read_literal(literal, position, variable_count))
        .collect::<PyResult<Vec<_>>>()?;
    match literals[..] {
        [only] => Ok([only, only]),
        [first, second] => Ok([first, second]),
        _ => Err(PyValueError::new_err(format!(
            "clause {position} has {} literals, but a 2-SAT clause has one or two",
            literals.len()
        ))),
    }
}

/// Reads a signed literal of the clause at `position`.
fn read_literal(literal: i64, position: usize, variable_count: u32) -> PyResult<Literal> {
    let variable = literal.unsigned_abs();
    if variable == 0 || variable > u64::from(variable_count) {
        return Err(PyValueError::new_err(format!(
            "clause {position} has literal {literal}, but the variables run from 1 to {variable_count}"
        )));
    }
    let variable = (variable - 1) as u32;
    Ok(if literal > 0 {
        Literal::positive(variable)
    } else {
        Literal::negative(variable)
    })
}

fn signed_literal(literal: Literal) -> i64 {
    let variable = i64::from(literal.variable()) + 1;
    if literal.is_negative() { -variable } else { variable }
}

/// A trail that uses every edge once, as its arcs in order, and whether it ends where
/// it starts.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct EulerTrail {
    arcs: Py<PyAny>,
    is_circuit: bool,
}

/// The unbalanced nodes, whose imbalance adds up to more than two, so no trail exists.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct Unbalanced {
    nodes: Py<PyAny>,
}

/// Two nodes that both have an edge but lie in different weakly connected components,
/// so no trail exists.
#[pyclass(frozen, get_all, module = "campion.graph")]
pub(crate) struct Disconnected {
    nodes: Py<PyAny>,
}

/// Runs Hierholzer's algorithm without the GIL. The graph is copied, because an
/// Euler instance owns its graph.
#[pyfunction]
pub(crate) fn euler_trail(py: Python<'_>, graph: Network<'_>) -> PyResult<Py<PyAny>> {
    let outcome = match graph {
        Network::Directed(graph) => {
            let graph = &graph.get().0;
            py.detach(|| euler::solve(&euler::Instance::Directed(graph.as_ref().clone())))
        }
        Network::Undirected(graph) => {
            let graph = &graph.get().0;
            py.detach(|| euler::solve(&euler::Instance::Undirected(graph.as_ref().clone())))
        }
    };
    let trail = |arcs: &[ArcId], is_circuit: bool| -> PyResult<Py<PyAny>> {
        EulerTrail {
            arcs: arc_array(py, arcs)?,
            is_circuit,
        }
        .into_py_any(py)
    };
    match outcome {
        EulerOutcome::Circuit(arcs) => trail(&arcs, true),
        EulerOutcome::Trail(arcs) => trail(&arcs, false),
        EulerOutcome::Obstruction(Obstruction::Unbalanced(nodes)) => Unbalanced {
            nodes: node_array(py, &nodes)?,
        }
        .into_py_any(py),
        EulerOutcome::Obstruction(Obstruction::Disconnected(nodes)) => Disconnected {
            nodes: node_array(py, &nodes)?,
        }
        .into_py_any(py),
    }
}
