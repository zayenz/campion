//! The `campion._campion.stable_matching` module, which `campion.stable_matching` wraps.
//!
//! Instances are built once from Python lists, and each solve runs without the GIL. A
//! matching crosses back as one partner per agent, with -1 for none.

use campion_stable_matching as solvers;
use campion_stable_matching::AgentId;
use campion_stable_matching::check::Pair;
use campion_stable_matching::formats::{self, Instance};
use campion_stable_matching::optimal::Objective;
use campion_stable_matching::roommates::RoommatesOutcome;
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::{PyOverflowError, PyValueError};
use pyo3::prelude::*;

use crate::graph::{numpy_array, value_error};

/// The partner of an unmatched agent in a partners array.
const UNMATCHED: i64 = -1;

/// Reports an integer that its type cannot hold as a `ValueError` with `message`, like
/// any other value that the model refuses.
fn range_error(py: Python<'_>, error: PyErr, message: &str) -> PyErr {
    if error.is_instance_of::<PyOverflowError>(py) {
        PyValueError::new_err(message.to_owned())
    } else {
        error
    }
}

/// Reads one list of agent ids per agent.
fn read_lists(lists: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<AgentId>>> {
    let ids: Vec<Vec<u32>> = lists
        .extract()
        .map_err(|error| range_error(lists.py(), error, "agent ids must fit in 32 bits"))?;
    Ok(ids
        .into_iter()
        .map(|list| list.into_iter().map(AgentId::new).collect())
        .collect())
}

/// Reads one row of weights per agent, aligned with its list.
fn read_weights(weights: &Bound<'_, PyAny>) -> PyResult<Vec<Vec<i64>>> {
    weights
        .extract()
        .map_err(|error| range_error(weights.py(), error, "weights must fit in 64 bits"))
}

/// Returns each agent's roommate as a read-only NumPy `int64` array, with -1 for an
/// unmatched agent.
fn roommate_array(
    py: Python<'_>,
    agent_count: u32,
    pairs: impl IntoIterator<Item = [AgentId; 2]>,
) -> PyResult<Py<PyAny>> {
    let mut roommates = vec![UNMATCHED; agent_count as usize];
    for [first, second] in pairs {
        roommates[first.index()] = second.index() as i64;
        roommates[second.index()] = first.index() as i64;
    }
    numpy_array(py, roommates)
}

/// Returns each proposer's receiver as a read-only NumPy `int64` array, with -1 for an
/// unmatched proposer.
fn receiver_array(
    py: Python<'_>,
    instance: &campion_stable_matching::TwoSided,
    matching: &[Pair],
) -> PyResult<Py<PyAny>> {
    let mut receivers = vec![UNMATCHED; instance.proposer_count() as usize];
    for pair in matching {
        receivers[pair.proposer.index()] = pair.receiver.index() as i64;
    }
    numpy_array(py, receivers)
}

/// A two-sided instance: stable marriage, or hospitals/residents when some receiver has a
/// capacity above one. It never changes once it is built.
#[pyclass(frozen, module = "campion.stable_matching")]
struct TwoSided(campion_stable_matching::TwoSided);

#[pymethods]
impl TwoSided {
    #[new]
    #[pyo3(signature = (proposer_lists, receiver_lists, capacities = None, weights = None))]
    fn new(
        proposer_lists: &Bound<'_, PyAny>,
        receiver_lists: &Bound<'_, PyAny>,
        capacities: Option<&Bound<'_, PyAny>>,
        weights: Option<&Bound<'_, PyAny>>,
    ) -> PyResult<Self> {
        let proposer_lists = read_lists(proposer_lists)?;
        let receiver_lists = read_lists(receiver_lists)?;
        let capacities = match capacities {
            Some(capacities) => capacities
                .extract()
                .map_err(|error| range_error(capacities.py(), error, "capacities must fit in 32 bits"))?,
            None => vec![1; receiver_lists.len()],
        };
        let mut instance =
            campion_stable_matching::TwoSided::new(proposer_lists, receiver_lists, capacities).map_err(value_error)?;
        if let Some(weights) = weights {
            instance = instance.with_weights(read_weights(weights)?).map_err(value_error)?;
        }
        Ok(Self(instance))
    }

    #[getter]
    fn proposer_count(&self) -> u32 {
        self.0.proposer_count()
    }

    #[getter]
    fn receiver_count(&self) -> u32 {
        self.0.receiver_count()
    }
}

/// A stable roommates instance, where one set of agents rank each other. It never changes
/// once it is built.
#[pyclass(frozen, module = "campion.stable_matching")]
struct Roommates(campion_stable_matching::Roommates);

#[pymethods]
impl Roommates {
    #[new]
    #[pyo3(signature = (lists, weights = None))]
    fn new(lists: &Bound<'_, PyAny>, weights: Option<&Bound<'_, PyAny>>) -> PyResult<Self> {
        let mut instance = campion_stable_matching::Roommates::new(read_lists(lists)?).map_err(value_error)?;
        if let Some(weights) = weights {
            instance = instance.with_weights(read_weights(weights)?).map_err(value_error)?;
        }
        Ok(Self(instance))
    }

    #[getter]
    fn agent_count(&self) -> u32 {
        self.0.agent_count()
    }
}

/// A stable partition that proves that a roommates instance has no stable matching: each
/// party lists its agents in cyclic order, at least one party is odd, and agents in no
/// party are alone.
#[pyclass(frozen, get_all, module = "campion.stable_matching")]
struct StablePartition {
    parties: Vec<Vec<usize>>,
}

/// A stable marriage of least cost: each proposer's receiver, or -1, and the cost under
/// the objective.
#[pyclass(frozen, get_all, module = "campion.stable_matching")]
struct OptimalMatching {
    receivers: Py<PyAny>,
    cost: i64,
}

/// Reads an instance in Campion's stable matching format from the file's bytes.
#[pyfunction]
fn read(py: Python<'_>, input: &[u8]) -> PyResult<Py<PyAny>> {
    match formats::read(input).map_err(value_error)? {
        Instance::TwoSided(instance) => TwoSided(instance).into_py_any(py),
        Instance::Roommates(instance) => Roommates(instance).into_py_any(py),
    }
}

/// Finds the proposer-optimal stable matching by Gale and Shapley's deferred acceptance,
/// without the GIL.
#[pyfunction]
fn gale_shapley(py: Python<'_>, instance: &TwoSided) -> PyResult<Py<PyAny>> {
    let matching = py.detach(|| solvers::gale_shapley::stable_matching(&instance.0));
    receiver_array(py, &instance.0, &matching)
}

/// Finds a stable roommates matching, or a stable partition that proves that none exists,
/// by Irving's algorithm, without the GIL.
#[pyfunction]
fn irving(py: Python<'_>, instance: &Roommates) -> PyResult<Py<PyAny>> {
    match py.detach(|| solvers::roommates::stable_matching(&instance.0)) {
        RoommatesOutcome::Stable(pairs) => roommate_array(py, instance.0.agent_count(), pairs),
        RoommatesOutcome::Infeasible { parties } => StablePartition {
            parties: parties
                .iter()
                .map(|party| party.iter().map(|agent| agent.index()).collect())
                .collect(),
        }
        .into_py_any(py),
    }
}

/// Returns the objective that `objective` names.
fn read_objective(objective: &str) -> PyResult<Objective> {
    match objective {
        "egalitarian" => Ok(Objective::Egalitarian),
        "weight" => Ok(Objective::Weight),
        _ => Err(PyValueError::new_err(format!("unknown objective: {objective:?}"))),
    }
}

/// Finds an egalitarian or minimum-weight stable marriage from the rotation poset by a
/// minimum cut, without the GIL.
#[pyfunction]
fn optimal(py: Python<'_>, instance: &TwoSided, objective: &str) -> PyResult<OptimalMatching> {
    let objective = read_objective(objective)?;
    let found = py
        .detach(|| solvers::optimal::stable_matching(&instance.0, objective))
        .map_err(value_error)?;
    Ok(OptimalMatching {
        receivers: receiver_array(py, &instance.0, &found.matching)?,
        cost: found.cost,
    })
}

#[pymodule(gil_used = false)]
pub mod stable_matching {
    #[pymodule_export]
    use super::{OptimalMatching, Roommates, StablePartition, TwoSided, gale_shapley, irving, optimal, read};
}
