//! The `campion._campion.machine_scheduling` module, which `campion.machine_scheduling`
//! wraps.
//!
//! An instance is built once, through `InstanceBuilder` or a reader, and each solve runs
//! without the GIL. Schedules and other per-job values cross back as read-only NumPy
//! `int64` arrays.

use std::fmt::Display;
use std::mem;

use campion_core::{Outcome, Report};
use campion_machine_scheduling as solvers;
use campion_machine_scheduling::formats::{intervals as interval_format, machine as machine_format};
use campion_machine_scheduling::intervals::{Interval, IntervalId};
use campion_machine_scheduling::unary::{CarlierWorkspace, JpsWorkspace};
use campion_machine_scheduling::{JobId, MachineId, Machines, Objective, Piece, Step};
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

use crate::clique::limits;
use crate::graph::{id_array, numpy_array, value_error};

/// The objectives under the names that the native file format gives them.
const OBJECTIVE_NAMES: [(Objective, &str); 7] = [
    (Objective::Makespan, "cmax"),
    (Objective::MaxLateness, "lmax"),
    (Objective::WeightedCompletion, "sum-wc"),
    (Objective::LateJobs, "sum-u"),
    (Objective::WeightedLateJobs, "sum-wu"),
    (Objective::WeightedTardiness, "sum-wt"),
    (Objective::MaxCost, "fmax"),
];

/// Returns the objective that `name` names.
fn read_objective(name: &str) -> PyResult<Objective> {
    OBJECTIVE_NAMES
        .into_iter()
        .find(|&(_, named)| named == name)
        .map(|(objective, _)| objective)
        .ok_or_else(|| PyValueError::new_err(format!("unknown objective: {name:?}")))
}

fn objective_name(objective: Objective) -> &'static str {
    let (_, name) = OBJECTIVE_NAMES
        .into_iter()
        .find(|&(named, _)| named == objective)
        .expect("every objective has a name");
    name
}

/// Collects the jobs, release dates, due dates, weights, step costs and precedences of an
/// instance on fixed machines with a fixed objective, checking each as it arrives. Job
/// ids count up from zero in the order of addition.
#[pyclass(module = "campion.machine_scheduling")]
struct InstanceBuilder {
    machines: Machines,
    objective: Objective,
    builder: solvers::InstanceBuilder,
}

impl InstanceBuilder {
    fn new(machines: Machines, objective: &str) -> PyResult<Self> {
        let objective = read_objective(objective)?;
        Ok(Self {
            builder: solvers::Instance::builder(machines.clone(), objective),
            machines,
            objective,
        })
    }
}

#[pymethods]
impl InstanceBuilder {
    #[staticmethod]
    fn single(objective: &str) -> PyResult<Self> {
        Self::new(Machines::Single, objective)
    }

    #[staticmethod]
    fn identical(count: usize, objective: &str) -> PyResult<Self> {
        Self::new(Machines::Identical { count }, objective)
    }

    #[staticmethod]
    fn uniform(speeds: Vec<i64>, objective: &str) -> PyResult<Self> {
        Self::new(Machines::Uniform { speeds }, objective)
    }

    #[staticmethod]
    fn unrelated(count: usize, objective: &str) -> PyResult<Self> {
        Self::new(Machines::Unrelated { count }, objective)
    }

    fn add_job(&mut self, processing_time: i64) -> PyResult<usize> {
        let job = self.builder.add_job(processing_time).map_err(value_error)?;
        Ok(job.index())
    }

    fn add_unrelated_job(&mut self, processing_times: Vec<i64>) -> PyResult<usize> {
        let job = self.builder.add_unrelated_job(&processing_times).map_err(value_error)?;
        Ok(job.index())
    }

    fn set_release_date(&mut self, job: usize, release_date: i64) -> PyResult<()> {
        self.builder
            .set_release_date(JobId::new(job), release_date)
            .map_err(value_error)
    }

    fn set_due_date(&mut self, job: usize, due_date: i64) -> PyResult<()> {
        self.builder
            .set_due_date(JobId::new(job), due_date)
            .map_err(value_error)
    }

    fn set_weight(&mut self, job: usize, weight: i64) -> PyResult<()> {
        self.builder.set_weight(JobId::new(job), weight).map_err(value_error)
    }

    /// Gives `job` a step cost function of (time, cost) breakpoints.
    fn set_step_cost(&mut self, job: usize, steps: Vec<(i64, i64)>) -> PyResult<()> {
        let steps: Vec<Step> = steps.into_iter().map(|(time, cost)| Step { time, cost }).collect();
        self.builder.set_step_cost(JobId::new(job), &steps).map_err(value_error)
    }

    /// Adds "`after` starts no earlier than `before` completes".
    fn add_precedence(&mut self, before: usize, after: usize) -> PyResult<()> {
        self.builder
            .add_precedence(JobId::new(before), JobId::new(after))
            .map_err(value_error)
    }

    fn allow_preemption(&mut self) {
        self.builder.allow_preemption();
    }

    /// Returns the instance and leaves this builder without jobs on the same machines
    /// and objective, even on failure.
    fn build(&mut self) -> PyResult<Instance> {
        let empty = solvers::Instance::builder(self.machines.clone(), self.objective);
        let builder = mem::replace(&mut self.builder, empty);
        builder.build().map(Instance).map_err(value_error)
    }
}

/// A checked machine-scheduling instance. It never changes once it is built.
#[pyclass(frozen, eq, module = "campion.machine_scheduling")]
#[derive(PartialEq)]
struct Instance(solvers::Instance);

#[pymethods]
impl Instance {
    #[getter]
    fn job_count(&self) -> usize {
        self.0.job_count()
    }

    #[getter]
    fn machine_count(&self) -> usize {
        self.0.machine_count()
    }

    #[getter]
    fn objective(&self) -> &'static str {
        objective_name(self.0.objective())
    }
}

/// Reads an instance in Campion's native machine-scheduling format from the file's bytes.
#[pyfunction]
fn read_machine(input: &[u8]) -> PyResult<Instance> {
    machine_format::read(input).map(Instance).map_err(value_error)
}

/// The pieces of a schedule, one per entry of the four arrays: `machines` works on
/// `jobs` over [`starts`, `ends`).
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct Schedule {
    jobs: Py<PyAny>,
    machines: Py<PyAny>,
    starts: Py<PyAny>,
    ends: Py<PyAny>,
}

impl Schedule {
    fn new(py: Python<'_>, pieces: &[Piece]) -> PyResult<Py<Self>> {
        let schedule = Self {
            jobs: id_array(py, pieces.iter().map(|piece| piece.job.index()))?,
            machines: id_array(py, pieces.iter().map(|piece| piece.machine.index()))?,
            starts: numpy_array(py, pieces.iter().map(|piece| piece.start))?,
            ends: numpy_array(py, pieces.iter().map(|piece| piece.end))?,
        };
        Py::new(py, schedule)
    }
}

fn job_array(py: Python<'_>, jobs: &[JobId]) -> PyResult<Py<PyAny>> {
    id_array(py, jobs.iter().map(|job| job.index()))
}

/// A single-machine schedule that runs the jobs back to back from 0 in `order`, and its
/// objective value.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct Sequence {
    order: Py<PyAny>,
    schedule: Py<Schedule>,
    value: i64,
}

impl Sequence {
    fn new(py: Python<'_>, sequence: solvers::Sequence) -> PyResult<Self> {
        Ok(Self {
            order: job_array(py, &sequence.order)?,
            schedule: Schedule::new(py, &sequence.schedule)?,
            value: sequence.value,
        })
    }
}

/// Runs a single-machine sequencing rule without the GIL.
fn solve_sequencing<E: Display + Send>(
    py: Python<'_>,
    instance: &Instance,
    rule: fn(&solvers::Instance) -> Result<solvers::Sequence, E>,
) -> PyResult<Sequence> {
    let found = py.detach(|| rule(&instance.0)).map_err(value_error)?;
    Sequence::new(py, found)
}

#[pyfunction]
fn smith(py: Python<'_>, instance: &Instance) -> PyResult<Sequence> {
    solve_sequencing(py, instance, solvers::smith::solve)
}

#[pyfunction]
fn edd(py: Python<'_>, instance: &Instance) -> PyResult<Sequence> {
    solve_sequencing(py, instance, solvers::edd::solve)
}

#[pyfunction]
fn moore_hodgson(py: Python<'_>, instance: &Instance) -> PyResult<Sequence> {
    solve_sequencing(py, instance, solvers::moore_hodgson::solve)
}

#[pyfunction]
fn lawler_moore(py: Python<'_>, instance: &Instance) -> PyResult<Sequence> {
    solve_sequencing(py, instance, solvers::lawler_moore::solve)
}

#[pyfunction]
fn lawler(py: Python<'_>, instance: &Instance) -> PyResult<Sequence> {
    solve_sequencing(py, instance, solvers::lawler::solve)
}

/// A schedule on parallel machines that its algorithm proves optimal, and its objective
/// value.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct ParallelSchedule {
    schedule: Py<Schedule>,
    value: i64,
}

impl ParallelSchedule {
    fn new(py: Python<'_>, schedule: &[Piece], value: i64) -> PyResult<Self> {
        Ok(Self {
            schedule: Schedule::new(py, schedule)?,
            value,
        })
    }
}

#[pyfunction]
fn mcnaughton(py: Python<'_>, instance: &Instance) -> PyResult<ParallelSchedule> {
    let found = py
        .detach(|| solvers::mcnaughton::solve(&instance.0))
        .map_err(value_error)?;
    ParallelSchedule::new(py, &found.schedule, found.value)
}

#[pyfunction]
fn spt(py: Python<'_>, instance: &Instance) -> PyResult<ParallelSchedule> {
    let found = py.detach(|| solvers::spt::solve(&instance.0)).map_err(value_error)?;
    ParallelSchedule::new(py, &found.schedule, found.value)
}

#[pyfunction]
fn assignment(py: Python<'_>, instance: &Instance) -> PyResult<ParallelSchedule> {
    let found = py
        .detach(|| solvers::assignment::solve(&instance.0))
        .map_err(value_error)?;
    ParallelSchedule::new(py, &found.schedule, found.value)
}

/// A heuristic schedule on identical machines, its objective value, and a lower bound on
/// the optimum.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct Approximation {
    schedule: Py<Schedule>,
    value: i64,
    lower_bound: i64,
}

/// Runs an identical-machine heuristic without the GIL.
fn solve_heuristic(
    py: Python<'_>,
    instance: &Instance,
    heuristic: fn(&solvers::Instance) -> Result<solvers::Approximation, solvers::ClassError>,
) -> PyResult<Approximation> {
    let found = py.detach(|| heuristic(&instance.0)).map_err(value_error)?;
    Ok(Approximation {
        schedule: Schedule::new(py, &found.schedule)?,
        value: found.value,
        lower_bound: found.lower_bound,
    })
}

#[pyfunction]
fn list_scheduling(py: Python<'_>, instance: &Instance) -> PyResult<Approximation> {
    solve_heuristic(py, instance, solvers::list::solve)
}

#[pyfunction]
fn lpt(py: Python<'_>, instance: &Instance) -> PyResult<Approximation> {
    solve_heuristic(py, instance, solvers::lpt::solve)
}

/// Jackson's preemptive schedule, its maximum lateness, and the witness Ω, whose bound
/// min r(Ω) + p(Ω) − max d(Ω) equals that lateness.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct PreemptiveSchedule {
    schedule: Py<Schedule>,
    value: i64,
    witness: Py<PyAny>,
}

impl PreemptiveSchedule {
    fn new(py: Python<'_>, schedule: &[Piece], value: i64, witness: &[JobId]) -> PyResult<Self> {
        Ok(Self {
            schedule: Schedule::new(py, schedule)?,
            value,
            witness: job_array(py, witness)?,
        })
    }
}

#[pyfunction]
fn jps(py: Python<'_>, instance: &Instance) -> PyResult<PreemptiveSchedule> {
    let found = py.detach(|| solvers::jps::solve(&instance.0)).map_err(value_error)?;
    PreemptiveSchedule::new(py, &found.schedule, found.value, &found.witness)
}

/// Runs Jackson's preemptive schedule on per-job times without the GIL.
#[pyfunction]
fn jps_times(
    py: Python<'_>,
    release_dates: Vec<i64>,
    processing_times: Vec<i64>,
    due_dates: Vec<i64>,
) -> PyResult<PreemptiveSchedule> {
    let mut workspace = JpsWorkspace::new();
    py.detach(|| workspace.solve(&release_dates, &processing_times, &due_dates))
        .map_err(value_error)?;
    let value = workspace.max_lateness().unwrap_or(0);
    PreemptiveSchedule::new(py, workspace.schedule(), value, workspace.witness())
}

/// Whether a search proved its schedule optimal or stopped at a limit with a feasible one.
#[pyclass(eq, frozen, module = "campion.machine_scheduling")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Optimal,
    Feasible,
}

/// The effort a solve spent: search nodes, and elapsed time in seconds.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
#[derive(Clone, Copy)]
struct Statistics {
    nodes: u64,
    elapsed: f64,
}

impl From<campion_core::Statistics> for Statistics {
    fn from(statistics: campion_core::Statistics) -> Self {
        Self {
            nodes: statistics.nodes,
            elapsed: statistics.elapsed.as_secs_f64(),
        }
    }
}

/// The best schedule of Carlier's branch and bound, its value, a lower bound on the
/// least value, whether the search proved the schedule optimal, and the search's effort.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct CarlierSchedule {
    status: Status,
    schedule: Py<Schedule>,
    value: i64,
    lower_bound: i64,
    statistics: Statistics,
}

#[pyfunction]
#[pyo3(signature = (instance, time_limit=None, node_limit=None))]
fn carlier(
    py: Python<'_>,
    instance: &Instance,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> PyResult<CarlierSchedule> {
    let limits = limits(time_limit, node_limit)?;
    let Report { outcome, statistics } = py
        .detach(|| solvers::carlier::solve(&instance.0, limits))
        .map_err(value_error)?;
    let lower_bound = outcome.bound().expect("Carlier bounds every schedule it keeps");
    let (status, solution) = match outcome {
        Outcome::Optimal { solution, .. } => (Status::Optimal, solution),
        Outcome::Feasible { solution, .. } => (Status::Feasible, solution),
        Outcome::Infeasible | Outcome::Unknown { .. } => {
            unreachable!("Carlier always keeps a schedule")
        }
    };
    Ok(CarlierSchedule {
        status,
        schedule: Schedule::new(py, solution.assignment())?,
        value: solution.cost(),
        lower_bound,
        statistics: statistics.into(),
    })
}

/// Runs Carlier's branch and bound on per-job heads, processing times and tails without
/// the GIL.
#[pyfunction]
#[pyo3(signature = (heads, processing_times, tails, time_limit=None, node_limit=None))]
fn carlier_times(
    py: Python<'_>,
    heads: Vec<i64>,
    processing_times: Vec<i64>,
    tails: Vec<i64>,
    time_limit: Option<f64>,
    node_limit: Option<u64>,
) -> PyResult<CarlierSchedule> {
    let limits = limits(time_limit, node_limit)?;
    let mut workspace = CarlierWorkspace::new();
    py.detach(|| workspace.solve(&heads, &processing_times, &tails, limits))
        .map_err(value_error)?;
    let schedule: Vec<Piece> = workspace
        .starts()
        .iter()
        .zip(&processing_times)
        .enumerate()
        .map(|(job, (&start, &processing_time))| Piece {
            machine: MachineId::new(0),
            job: JobId::new(job),
            start,
            end: start + processing_time,
        })
        .collect();
    let status = if workspace.is_optimal() {
        Status::Optimal
    } else {
        Status::Feasible
    };
    Ok(CarlierSchedule {
        status,
        schedule: Schedule::new(py, &schedule)?,
        value: workspace.makespan().unwrap_or(0),
        lower_bound: workspace.lower_bound().unwrap_or(0),
        statistics: workspace.statistics().into(),
    })
}

/// Collects the half-open intervals [start, end) of a fixed-interval instance, with their
/// weights. Interval ids count up from zero in the order of addition. `build` checks
/// them.
#[pyclass(module = "campion.machine_scheduling")]
struct IntervalInstanceBuilder(Vec<Interval>);

#[pymethods]
impl IntervalInstanceBuilder {
    #[new]
    fn new() -> Self {
        Self(Vec::new())
    }

    #[pyo3(signature = (start, end, weight=1))]
    fn add_interval(&mut self, start: i64, end: i64, weight: i64) -> usize {
        self.0.push(Interval { start, end, weight });
        self.0.len() - 1
    }

    /// Returns the instance and leaves this builder empty, even on failure.
    fn build(&mut self) -> PyResult<IntervalInstance> {
        let intervals = mem::take(&mut self.0);
        solvers::intervals::IntervalInstance::new(intervals)
            .map(IntervalInstance)
            .map_err(value_error)
    }
}

/// A checked fixed-interval instance. It never changes once it is built.
#[pyclass(frozen, eq, module = "campion.machine_scheduling")]
#[derive(PartialEq)]
struct IntervalInstance(solvers::intervals::IntervalInstance);

#[pymethods]
impl IntervalInstance {
    #[getter]
    fn interval_count(&self) -> usize {
        self.0.interval_count()
    }
}

/// Reads an instance in Campion's native fixed-interval format from the file's bytes.
#[pyfunction]
fn read_intervals(input: &[u8]) -> PyResult<IntervalInstance> {
    interval_format::read(input).map(IntervalInstance).map_err(value_error)
}

fn interval_array(py: Python<'_>, intervals: &[IntervalId]) -> PyResult<Py<PyAny>> {
    id_array(py, intervals.iter().map(|interval| interval.index()))
}

/// The most pairwise disjoint intervals, and one stabbing point per selected interval,
/// which every interval of the instance holds one of.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct ActivitySelection {
    intervals: Py<PyAny>,
    points: Py<PyAny>,
}

#[pyfunction]
fn activity_selection(py: Python<'_>, instance: &IntervalInstance) -> PyResult<ActivitySelection> {
    let selection = py
        .detach(|| solvers::activity_selection::solve(&instance.0))
        .map_err(value_error)?;
    Ok(ActivitySelection {
        intervals: interval_array(py, &selection.intervals)?,
        points: numpy_array(py, selection.points)?,
    })
}

/// Pairwise disjoint intervals of the largest total weight, that weight, and weighted
/// points whose weights add up to it.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct WeightedSelection {
    intervals: Py<PyAny>,
    value: i64,
    point_times: Py<PyAny>,
    point_weights: Py<PyAny>,
}

#[pyfunction]
fn weighted_intervals(py: Python<'_>, instance: &IntervalInstance) -> PyResult<WeightedSelection> {
    let selection = py.detach(|| solvers::weighted_intervals::solve(&instance.0));
    Ok(WeightedSelection {
        intervals: interval_array(py, &selection.intervals)?,
        value: selection.value,
        point_times: numpy_array(py, selection.points.iter().map(|point| point.time))?,
        point_weights: numpy_array(py, selection.points.iter().map(|point| point.weight))?,
    })
}

/// The machine of each interval, the number of machines, and a time that lies in that
/// many intervals.
#[pyclass(frozen, get_all, module = "campion.machine_scheduling")]
struct IntervalPartition {
    machines: Py<PyAny>,
    machine_count: usize,
    point: Option<i64>,
}

#[pyfunction]
fn interval_partitioning(py: Python<'_>, instance: &IntervalInstance) -> PyResult<IntervalPartition> {
    let partition = py.detach(|| solvers::interval_partitioning::solve(&instance.0));
    Ok(IntervalPartition {
        machines: id_array(py, partition.machines.iter().map(|machine| machine.index()))?,
        machine_count: partition.machine_count,
        point: partition.point,
    })
}

#[pymodule(gil_used = false)]
pub mod machine_scheduling {
    #[pymodule_export]
    use super::{
        ActivitySelection, Approximation, CarlierSchedule, Instance, InstanceBuilder, IntervalInstance,
        IntervalInstanceBuilder, IntervalPartition, ParallelSchedule, PreemptiveSchedule, Schedule, Sequence,
        Statistics, Status, WeightedSelection, activity_selection, assignment, carlier, carlier_times, edd,
        interval_partitioning, jps, jps_times, lawler, lawler_moore, list_scheduling, lpt, mcnaughton, moore_hodgson,
        read_intervals, read_machine, smith, spt, weighted_intervals,
    };
}
