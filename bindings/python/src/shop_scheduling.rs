//! The `campion._campion.shop_scheduling` module, which `campion.shop_scheduling` wraps.
//!
//! An instance is built once, through `InstanceBuilder` or a reader, and each solve runs
//! without the GIL. Schedules cross back as read-only NumPy `int64` arrays.

use std::mem;

use campion_shop_scheduling as solvers;
use campion_shop_scheduling::formats::{jobshop, shop as shop_format, taillard};
use campion_shop_scheduling::{ClassError, MachineId, OperationId, Selection, Shop, Visit};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;
use pyo3::types::PyTuple;

use crate::graph::{id_array, numpy_array, value_error};

/// The shop types under the names that the native file format gives them.
const SHOP_NAMES: [(Shop, &str); 3] = [(Shop::Flow, "flow"), (Shop::Job, "job"), (Shop::Open, "open")];

/// Returns the shop type that `name` names.
fn named_shop(name: &str) -> PyResult<Shop> {
    SHOP_NAMES
        .into_iter()
        .find(|&(_, named)| named == name)
        .map(|(shop, _)| shop)
        .ok_or_else(|| PyValueError::new_err(format!("unknown shop: {name:?}")))
}

fn shop_name(shop: Shop) -> &'static str {
    let (_, name) = SHOP_NAMES
        .into_iter()
        .find(|&(named, _)| named == shop)
        .expect("every shop has a name");
    name
}

/// Collects the jobs of a shop on a fixed number of machines, checking each job as it
/// arrives. Job and operation ids count up from zero in the order of addition.
#[pyclass(module = "campion.shop_scheduling")]
struct InstanceBuilder {
    shop: Shop,
    machine_count: usize,
    builder: solvers::InstanceBuilder,
}

#[pymethods]
impl InstanceBuilder {
    #[new]
    fn new(shop: &str, machine_count: usize) -> PyResult<Self> {
        let shop = named_shop(shop)?;
        Ok(Self {
            shop,
            machine_count,
            builder: solvers::Instance::builder(shop, machine_count),
        })
    }

    /// Adds a job that makes `visits`, (machine, processing time) pairs, one operation
    /// per visit, and returns its id.
    fn add_job(&mut self, visits: Vec<(usize, i64)>) -> PyResult<usize> {
        let visits: Vec<Visit> = visits
            .into_iter()
            .map(|(machine, processing_time)| Visit {
                machine: MachineId::new(machine),
                processing_time,
            })
            .collect();
        let job = self.builder.add_job(&visits).map_err(value_error)?;
        Ok(job.index())
    }

    /// Returns the instance and leaves this builder without jobs in the same shop on
    /// the same machines, even on failure.
    fn build(&mut self) -> PyResult<Instance> {
        let empty = solvers::Instance::builder(self.shop, self.machine_count);
        let builder = mem::replace(&mut self.builder, empty);
        builder.build().map(Instance).map_err(value_error)
    }
}

/// A checked shop-scheduling instance. It never changes once it is built.
#[pyclass(frozen, eq, module = "campion.shop_scheduling")]
#[derive(PartialEq)]
struct Instance(solvers::Instance);

#[pymethods]
impl Instance {
    #[getter]
    fn shop(&self) -> &'static str {
        shop_name(self.0.shop())
    }

    #[getter]
    fn machine_count(&self) -> usize {
        self.0.machine_count()
    }

    #[getter]
    fn job_count(&self) -> usize {
        self.0.job_count()
    }

    #[getter]
    fn operation_count(&self) -> usize {
        self.0.operation_count()
    }
}

/// Reads an instance in Campion's native shop format from the file's bytes.
#[pyfunction]
fn read_shop(input: &[u8]) -> PyResult<Instance> {
    shop_format::read(input).map(Instance).map_err(value_error)
}

/// Reads the only job shop of a file in the OR-Library and JSPLIB layout from its bytes.
#[pyfunction]
fn read_jobshop(input: &[u8]) -> PyResult<Instance> {
    jobshop::read(input).map(Instance).map_err(value_error)
}

/// Reads the only flow or job shop of a file in Taillard's layout from its bytes.
#[pyfunction]
fn read_taillard(input: &[u8]) -> PyResult<Instance> {
    taillard::read(input).map(Instance).map_err(value_error)
}

/// A schedule: the operations that each machine runs, in the order it runs them, each
/// operation's start, and the makespan.
#[pyclass(frozen, get_all, module = "campion.shop_scheduling")]
struct Schedule {
    machine_orders: Py<PyTuple>,
    starts: Py<PyAny>,
    makespan: i64,
}

impl Schedule {
    fn new(py: Python<'_>, selection: &Selection, starts: Vec<i64>, makespan: i64) -> PyResult<Py<Self>> {
        let machine_orders = selection
            .machine_orders
            .iter()
            .map(|order| operation_array(py, order))
            .collect::<PyResult<Vec<_>>>()?;
        let schedule = Self {
            machine_orders: PyTuple::new(py, machine_orders)?.unbind(),
            starts: numpy_array(py, starts)?,
            makespan,
        };
        Py::new(py, schedule)
    }
}

fn operation_array(py: Python<'_>, operations: &[OperationId]) -> PyResult<Py<PyAny>> {
    id_array(py, operations.iter().map(|operation| operation.index()))
}

/// A flow-shop schedule in which every machine runs the jobs in one `order`.
#[pyclass(frozen, get_all, module = "campion.shop_scheduling")]
struct PermutationSchedule {
    order: Py<PyAny>,
    schedule: Py<Schedule>,
}

/// Runs a permutation heuristic and computes the starts of its schedule, without the
/// GIL.
fn solve_permutation(
    py: Python<'_>,
    instance: &Instance,
    heuristic: fn(&solvers::Instance) -> Result<solvers::PermutationSchedule, ClassError>,
) -> PyResult<PermutationSchedule> {
    let (found, starts) = py
        .detach(|| {
            let found = heuristic(&instance.0)?;
            let starts = instance
                .0
                .start_times(&found.selection)
                .expect("a heuristic's selection is feasible");
            Ok::<_, ClassError>((found, starts))
        })
        .map_err(value_error)?;
    Ok(PermutationSchedule {
        order: id_array(py, found.order.iter().map(|job| job.index()))?,
        schedule: Schedule::new(py, &found.selection, starts, found.makespan)?,
    })
}

#[pyfunction]
fn johnson(py: Python<'_>, instance: &Instance) -> PyResult<PermutationSchedule> {
    solve_permutation(py, instance, solvers::johnson::solve)
}

#[pyfunction]
fn neh(py: Python<'_>, instance: &Instance) -> PyResult<PermutationSchedule> {
    solve_permutation(py, instance, solvers::neh::solve)
}

#[pyfunction]
fn makespan_lower_bound(instance: &Instance) -> i64 {
    solvers::makespan_lower_bound(&instance.0)
}

#[pymodule(gil_used = false)]
pub mod shop_scheduling {
    #[pymodule_export]
    use super::{
        Instance, InstanceBuilder, PermutationSchedule, Schedule, johnson, makespan_lower_bound, neh, read_jobshop,
        read_shop, read_taillard,
    };
}
