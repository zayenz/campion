//! The `campion._campion.project_scheduling` module, which `campion.project_scheduling` wraps.
//!
//! A project is built once, through `ProjectBuilder` or a reader, and each solve runs
//! without the GIL. Per-activity values cross back as read-only NumPy `int64` arrays.

use std::mem;

use campion_core::Cost;
use campion_project_scheduling as solvers;
use campion_project_scheduling::formats::{project, psplib, rcpsp_max};
use campion_project_scheduling::serial_sgs::{Rule, SgsError};
use campion_project_scheduling::stn::{Consistency, MinimalNetwork};
use campion_project_scheduling::{ActivityId, PrecedenceId, ResourceId};
use pyo3::IntoPyObjectExt;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::graph::{id_array, numpy_array, value_error};

/// The implied lag of a pair that no path of lags joins, below every lag.
const NO_LAG: i64 = -<i64 as Cost>::INFINITY;

/// Collects the resources, activities, demands, precedences and deadline of a project,
/// checking each as it arrives. Ids count up from zero in the order of addition.
#[pyclass(module = "campion.project_scheduling")]
struct ProjectBuilder(solvers::ProjectBuilder);

#[pymethods]
impl ProjectBuilder {
    #[new]
    fn new() -> Self {
        Self(solvers::Project::builder())
    }

    fn add_resource(&mut self, capacity: i64) -> PyResult<usize> {
        let resource = self.0.add_resource(capacity).map_err(value_error)?;
        Ok(resource.index())
    }

    fn add_activity(&mut self, duration: i64) -> PyResult<usize> {
        let activity = self.0.add_activity(duration).map_err(value_error)?;
        Ok(activity.index())
    }

    fn set_demand(&mut self, activity: usize, resource: usize, demand: i64) -> PyResult<()> {
        self.0
            .set_demand(ActivityId::new(activity), ResourceId::new(resource), demand)
            .map_err(value_error)
    }

    /// Adds "`second` starts at least `lag` after `first` starts".
    fn add_precedence(&mut self, first: usize, second: usize, lag: i64) -> PyResult<usize> {
        let precedence = self
            .0
            .add_precedence(ActivityId::new(first), ActivityId::new(second), lag)
            .map_err(value_error)?;
        Ok(precedence.index())
    }

    /// Adds "`second` starts at most `max_lag` after `first` starts".
    fn add_maximum_lag(&mut self, first: usize, second: usize, max_lag: i64) -> PyResult<usize> {
        let precedence = self
            .0
            .add_maximum_lag(ActivityId::new(first), ActivityId::new(second), max_lag)
            .map_err(value_error)?;
        Ok(precedence.index())
    }

    fn set_deadline(&mut self, deadline: i64) -> PyResult<()> {
        self.0.set_deadline(deadline).map_err(value_error)
    }

    /// Returns the project and leaves this builder empty, even on failure.
    fn build(&mut self) -> PyResult<Project> {
        let builder = mem::replace(&mut self.0, solvers::Project::builder());
        builder.build().map(Project).map_err(value_error)
    }
}

/// A checked project. It never changes once it is built.
#[pyclass(frozen, eq, module = "campion.project_scheduling")]
#[derive(PartialEq)]
struct Project(solvers::Project);

#[pymethods]
impl Project {
    #[getter]
    fn activity_count(&self) -> usize {
        self.0.activity_count()
    }

    #[getter]
    fn precedence_count(&self) -> usize {
        self.0.precedences().len()
    }

    #[getter]
    fn resource_count(&self) -> usize {
        self.0.resource_count()
    }

    #[getter]
    fn deadline(&self) -> Option<i64> {
        self.0.deadline()
    }
}

/// Reads a project in Campion's native project format from the file's bytes.
#[pyfunction]
fn read_project(input: &[u8]) -> PyResult<Project> {
    project::read(input).map(Project).map_err(value_error)
}

/// Reads a PSPLIB single-mode `.sm` file from its bytes.
#[pyfunction]
fn read_psplib(input: &[u8]) -> PyResult<Project> {
    psplib::read(input).map(Project).map_err(value_error)
}

/// Reads an RCPSP/max file in the ProGen/max layout from its bytes.
#[pyfunction]
fn read_rcpsp_max(input: &[u8]) -> PyResult<Project> {
    rcpsp_max::read(input).map(Project).map_err(value_error)
}

/// Returns precedence ids as a read-only NumPy `int64` array.
fn precedence_array(py: Python<'_>, precedences: &[PrecedenceId]) -> PyResult<Py<PyAny>> {
    id_array(py, precedences.iter().map(|precedence| precedence.index()))
}

/// A chain of tight lags from `first`, whose length is the project duration.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct CriticalPath {
    first: usize,
    precedences: Py<PyAny>,
}

/// The critical path method's analysis: the duration, each activity's earliest and
/// latest start and slack, and a critical path, or `None` without activities.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct CpmAnalysis {
    duration: i64,
    earliest_starts: Py<PyAny>,
    latest_starts: Py<PyAny>,
    slacks: Py<PyAny>,
    critical_path: Option<Py<CriticalPath>>,
}

/// Analyses the lag network of an acyclic project by the critical path method, without
/// the GIL.
#[pyfunction]
fn cpm(py: Python<'_>, project: &Project) -> PyResult<CpmAnalysis> {
    let analysis = py.detach(|| solvers::cpm::solve(&project.0)).map_err(value_error)?;
    let critical_path = match analysis.critical_path {
        Some(path) => Some(Py::new(
            py,
            CriticalPath {
                first: path.first.index(),
                precedences: precedence_array(py, &path.precedences)?,
            },
        )?),
        None => None,
    };
    Ok(CpmAnalysis {
        duration: analysis.duration,
        earliest_starts: numpy_array(py, analysis.earliest_starts)?,
        latest_starts: numpy_array(py, analysis.latest_starts)?,
        slacks: numpy_array(py, analysis.slacks)?,
        critical_path,
    })
}

/// The earliest starts of a consistent lag network, their sum, and the minimal network
/// if it was asked for.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct StnAnalysis {
    earliest_starts: Py<PyAny>,
    start_sum: i64,
    minimal_network: Option<Py<PyAny>>,
}

/// A cycle of precedences whose lags have a positive total, which proves that no
/// schedule meets every lag.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct PositiveCycle {
    precedences: Py<PyAny>,
}

/// Returns the n × n implied lags of `network` as a read-only two-dimensional NumPy
/// `int64` array, with `NO_LAG` where no path of lags joins a pair.
fn network_array(py: Python<'_>, network: &MinimalNetwork, activities: usize) -> PyResult<Py<PyAny>> {
    let lags = network.lags.iter().map(|lag| lag.unwrap_or(NO_LAG));
    let matrix = numpy_array(py, lags)?
        .bind(py)
        .call_method1("reshape", (activities, activities))?;
    Ok(matrix.unbind())
}

/// Decides whether the lags of a project admit a schedule, as a simple temporal network,
/// without the GIL.
#[pyfunction]
fn stn(py: Python<'_>, project: &Project, minimal_network: bool) -> PyResult<Py<PyAny>> {
    let options = solvers::stn::Options { minimal_network };
    let consistency = py
        .detach(|| solvers::stn::solve(&project.0, options))
        .map_err(value_error)?;
    match consistency {
        Consistency::Consistent(analysis) => StnAnalysis {
            earliest_starts: numpy_array(py, analysis.earliest_starts)?,
            start_sum: analysis.start_sum,
            minimal_network: analysis
                .minimal_network
                .map(|network| network_array(py, &network, project.0.activity_count()))
                .transpose()?,
        }
        .into_py_any(py),
        Consistency::Inconsistent { cycle } => PositiveCycle {
            precedences: precedence_array(py, &cycle)?,
        }
        .into_py_any(py),
    }
}

/// A heuristic's schedule of a classical RCPSP project: each activity's start, the
/// makespan, and max(LB0, LB1), a lower bound on every schedule's makespan.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct SgsSchedule {
    starts: Py<PyAny>,
    makespan: i64,
    lower_bound: i64,
}

impl SgsSchedule {
    fn new(py: Python<'_>, schedule: solvers::serial_sgs::SgsSchedule, lower_bound: i64) -> PyResult<Self> {
        Ok(Self {
            starts: numpy_array(py, schedule.starts)?,
            makespan: schedule.makespan,
            lower_bound,
        })
    }
}

/// The best schedule of multipass, as `SgsSchedule` has it, with the scheme and rule of
/// the pass that built it.
#[pyclass(frozen, get_all, module = "campion.project_scheduling")]
struct MultipassSchedule {
    starts: Py<PyAny>,
    makespan: i64,
    lower_bound: i64,
    scheme: &'static str,
    rule: &'static str,
}

/// Returns the priority rule that `name` names.
fn read_rule(name: &str) -> PyResult<Rule> {
    Rule::ALL
        .into_iter()
        .find(|rule| rule.name() == name)
        .ok_or_else(|| PyValueError::new_err(format!("unknown rule: {name:?}")))
}

/// Runs an RCPSP heuristic without the GIL and returns its result with max(LB0, LB1).
fn solve_heuristic<T: Send>(
    py: Python<'_>,
    project: &Project,
    heuristic: impl FnOnce(&solvers::Project) -> Result<T, SgsError> + Send,
) -> PyResult<(T, i64)> {
    py.detach(|| -> Result<(T, i64), SgsError> {
        let found = heuristic(&project.0)?;
        let lower_bound = solvers::lower_bounds::lower_bound(&project.0)
            .expect("the heuristic's own critical path analysis of the project succeeded");
        Ok((found, lower_bound))
    })
    .map_err(value_error)
}

/// Schedules a classical RCPSP project by the serial scheme under `rule`, without the GIL.
#[pyfunction]
fn serial_sgs(py: Python<'_>, project: &Project, rule: &str) -> PyResult<SgsSchedule> {
    let rule = read_rule(rule)?;
    let (schedule, lower_bound) = solve_heuristic(py, project, |project| solvers::serial_sgs::solve(project, rule))?;
    SgsSchedule::new(py, schedule, lower_bound)
}

/// Schedules a classical RCPSP project by the parallel scheme under `rule`, without the
/// GIL.
#[pyfunction]
fn parallel_sgs(py: Python<'_>, project: &Project, rule: &str) -> PyResult<SgsSchedule> {
    let rule = read_rule(rule)?;
    let (schedule, lower_bound) = solve_heuristic(py, project, |project| solvers::parallel_sgs::solve(project, rule))?;
    SgsSchedule::new(py, schedule, lower_bound)
}

/// Keeps the best schedule of both schemes under every rule, without the GIL.
#[pyfunction]
fn multipass(py: Python<'_>, project: &Project) -> PyResult<MultipassSchedule> {
    let (best, lower_bound) = solve_heuristic(py, project, solvers::multipass::solve)?;
    Ok(MultipassSchedule {
        starts: numpy_array(py, best.schedule.starts)?,
        makespan: best.schedule.makespan,
        lower_bound,
        scheme: best.scheme.name(),
        rule: best.rule.name(),
    })
}

/// Improves the multipass schedule by forward-backward justification, without the GIL.
#[pyfunction]
fn forward_backward(py: Python<'_>, project: &Project) -> PyResult<SgsSchedule> {
    let (schedule, lower_bound) = solve_heuristic(py, project, solvers::forward_backward::solve)?;
    SgsSchedule::new(py, schedule, lower_bound)
}

#[pymodule(gil_used = false)]
pub mod project_scheduling {
    #[pymodule_export]
    use super::{
        CpmAnalysis, CriticalPath, MultipassSchedule, PositiveCycle, Project, ProjectBuilder, SgsSchedule, StnAnalysis,
        cpm, forward_backward, multipass, parallel_sgs, read_project, read_psplib, read_rcpsp_max, serial_sgs, stn,
    };
}
