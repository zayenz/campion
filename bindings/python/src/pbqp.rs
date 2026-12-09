//! The `campion._campion.pbqp` module, which `campion.pbqp` wraps.

use std::fs::{self, File};
use std::io::{self, BufWriter, Write};
use std::mem;
use std::num::{NonZeroU64, NonZeroUsize};
use std::ops::ControlFlow;
use std::path::{Path, PathBuf};
use std::time::Duration;

use campion_core::{Cost, Limits, Report, SolutionChecker};
use campion_pbqp::brute_force::{self, TooManyAssignments};
use campion_pbqp::exact::{self, Decision, Inputs, LocalSearchSeed};
use campion_pbqp::fusion;
use campion_pbqp::heuristic::{self, Config};
use campion_pbqp::proof::{self, ProofCost, ProofError};
use campion_pbqp::{Assignment, Instance, InstanceBuilder, Node, NodeId};
use pyo3::create_exception;
use pyo3::exceptions::PyValueError;
use pyo3::prelude::*;

create_exception!(campion.pbqp, BuildError, PyValueError, "The builder refused a graph.");
create_exception!(campion.pbqp, EmptyDomainError, BuildError, "A node has no options.");
create_exception!(
    campion.pbqp,
    InvalidCostError,
    BuildError,
    "A cost is NaN or negative infinity."
);
create_exception!(
    campion.pbqp,
    UnknownNodeError,
    BuildError,
    "A node id does not belong to this builder."
);
create_exception!(
    campion.pbqp,
    SelfEdgeError,
    BuildError,
    "An edge has the same node at both ends."
);
create_exception!(
    campion.pbqp,
    MatrixShapeError,
    BuildError,
    "A matrix does not fit the options of its edge's nodes."
);
create_exception!(
    campion.pbqp,
    OptionLabelCountError,
    BuildError,
    "A node has a different number of options and option labels."
);
create_exception!(
    campion.pbqp,
    CostRangeError,
    BuildError,
    "The finite costs are so large that a sum could reach infinity."
);
create_exception!(
    campion.pbqp,
    TooManyAssignmentsError,
    PyValueError,
    "The graph has too many assignments for the brute-force solver to enumerate."
);

fn build_error(error: campion_pbqp::BuildError) -> PyErr {
    use campion_pbqp::BuildError as Refusal;

    let message = error.to_string();
    match error {
        Refusal::EmptyDomain => EmptyDomainError::new_err(message),
        Refusal::InvalidCost => InvalidCostError::new_err(message),
        Refusal::UnknownNode(_) => UnknownNodeError::new_err(message),
        Refusal::SelfEdge(_) => SelfEdgeError::new_err(message),
        Refusal::MatrixShape { .. } => MatrixShapeError::new_err(message),
        Refusal::OptionLabelCount { .. } => OptionLabelCountError::new_err(message),
        Refusal::CostRange => CostRangeError::new_err(message),
        // Python cannot cause these: an array's shape gives the matrix size,
        // matrices are never addressed by id, and digits and lexicographic
        // costs are not exposed.
        Refusal::MatrixSize { .. }
        | Refusal::UnknownMatrix(_)
        | Refusal::Digits(_)
        | Refusal::ComponentRange { .. } => BuildError::new_err(message),
    }
}

fn too_many_assignments(error: TooManyAssignments) -> PyErr {
    TooManyAssignmentsError::new_err(error.to_string())
}

/// Returns the limits of a solve with at most `time_limit` seconds.
fn limits(time_limit: Option<f64>) -> PyResult<Limits> {
    let time = time_limit
        .map(Duration::try_from_secs_f64)
        .transpose()
        .map_err(|error| PyValueError::new_err(format!("invalid time limit: {error}")))?;
    Ok(Limits {
        time,
        ..Limits::default()
    })
}

/// Returns the limits of a solve with at most `time_limit` seconds and
/// `node_limit` search nodes.
fn limits_with_nodes(time_limit: Option<f64>, node_limit: Option<u64>) -> PyResult<Limits> {
    Ok(Limits {
        nodes: node_limit,
        ..limits(time_limit)?
    })
}

/// Returns the heuristic configuration that `config` names.
fn heuristic_config(config: &str) -> PyResult<Config> {
    match config {
        "rn_llvm" => Ok(Config::RN_LLVM),
        "rn_early_llvm" => Ok(Config::RN_EARLY_LLVM),
        "rn_early_ratio" => Ok(Config::RN_EARLY_RATIO),
        _ => Err(PyValueError::new_err(format!("unknown config: {config:?}"))),
    }
}

/// Returns the exact configuration that `config` names.
fn exact_config(config: &str) -> PyResult<exact::Config> {
    match config {
        "dfs_bab" => Ok(exact::Config::DFS_BAB),
        "dfs_bab_wdeg_edac" => Ok(exact::Config::DFS_BAB_WDEG_EDAC),
        "dfs_bab_wdeg_edac_alt" => Ok(exact::Config::DFS_BAB_WDEG_EDAC_ALT),
        "dfs_bab_wdeg_edac_ls" => Ok(exact::Config::DFS_BAB_WDEG_EDAC_LS),
        "phbfs_wdeg_edac" => Ok(exact::Config::PHBFS_WDEG_EDAC),
        _ => Err(PyValueError::new_err(format!("unknown config: {config:?}"))),
    }
}

/// Returns the exact configuration `config` names, with its local-search
/// seed limited to `local_search_moves` moves if they are given. Only a
/// configuration with a local-search seed takes them.
fn exact_config_with_moves(config: &str, local_search_moves: Option<u64>) -> PyResult<exact::Config> {
    let named = exact_config(config)?;
    let Some(moves) = local_search_moves else {
        return Ok(named);
    };
    let Some(seed) = named.local_search else {
        return Err(PyValueError::new_err(format!(
            "config {config:?} has no local-search seed"
        )));
    };
    let moves =
        NonZeroU64::new(moves).ok_or_else(|| PyValueError::new_err("the local search needs at least one move"))?;
    Ok(exact::Config {
        local_search: Some(LocalSearchSeed { moves, ..seed }),
        ..named
    })
}

/// Returns the most threads of an exact solve: `threads`, which must be
/// positive, or one if it is not given.
fn exact_threads(threads: Option<usize>) -> PyResult<NonZeroUsize> {
    threads.map_or(Ok(NonZeroUsize::MIN), |threads| {
        NonZeroUsize::new(threads).ok_or_else(|| PyValueError::new_err("the solve needs at least one thread"))
    })
}

/// An assumption of an exact solve: `node` takes `option`.
#[pyclass(eq, frozen, get_all, from_py_object, module = "campion.pbqp")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Assign {
    node: usize,
    option: usize,
}

#[pymethods]
impl Assign {
    #[new]
    fn new(node: usize, option: usize) -> Self {
        Self { node, option }
    }

    fn __repr__(&self) -> String {
        format!("Assign(node={}, option={})", self.node, self.option)
    }
}

/// An assumption of an exact solve: `node` does not take `option`.
#[pyclass(eq, frozen, get_all, from_py_object, module = "campion.pbqp")]
#[derive(Clone, Copy, PartialEq, Eq)]
struct Remove {
    node: usize,
    option: usize,
}

#[pymethods]
impl Remove {
    #[new]
    fn new(node: usize, option: usize) -> Self {
        Self { node, option }
    }

    fn __repr__(&self) -> String {
        format!("Remove(node={}, option={})", self.node, self.option)
    }
}

/// An `Assign` or a `Remove` from Python.
#[derive(FromPyObject)]
enum Assumption {
    Assign(Assign),
    Remove(Remove),
}

impl From<Assumption> for Decision {
    fn from(assumption: Assumption) -> Self {
        match assumption {
            Assumption::Assign(Assign { node, option }) => Decision::Assign {
                node: NodeId::new(node),
                option,
            },
            Assumption::Remove(Remove { node, option }) => Decision::Remove {
                node: NodeId::new(node),
                option,
            },
        }
    }
}

/// Calls Python's `on_solution` and `on_bound` from a solve that runs without
/// the GIL, taking the GIL for each call. The first exception stops the
/// solve and is kept for the caller to raise.
struct Callbacks {
    on_solution: Option<Py<PyAny>>,
    on_bound: Option<Py<PyAny>>,
    error: Option<PyErr>,
}

impl Callbacks {
    /// Continues the solve after a call that returned, or keeps the
    /// exception of one that raised and stops the solve.
    fn continue_unless_raised(&mut self, called: PyResult<Py<PyAny>>) -> ControlFlow<()> {
        match called {
            Ok(_) => ControlFlow::Continue(()),
            Err(raised) => {
                self.error = Some(raised);
                ControlFlow::Break(())
            }
        }
    }
}

impl<C: for<'py> IntoPyObject<'py>> exact::Observer<C> for Callbacks {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        let Some(callback) = &self.on_solution else {
            return ControlFlow::Continue(());
        };
        let called = Python::attach(|py| callback.call1(py, (cost, assignment)));
        self.continue_unless_raised(called)
    }

    fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
        let Some(callback) = &self.on_bound else {
            return ControlFlow::Continue(());
        };
        let called = Python::attach(|py| callback.call1(py, (bound,)));
        self.continue_unless_raised(called)
    }
}

fn exact_solve_error(error: exact::SolveError) -> PyErr {
    PyValueError::new_err(error.to_string())
}

fn proof_error(error: ProofError) -> PyErr {
    match error {
        ProofError::InexactCosts
        | ProofError::FoldRange
        | ProofError::FoldReach
        | ProofError::CoefficientRange
        | ProofError::Parallel { .. }
        | ProofError::ParallelSearch
        | ProofError::DeadEndElimination
        | ProofError::VirtualArcConsistency
        | ProofError::CliqueBound
        | ProofError::Substitution
        | ProofError::BucketElimination => PyValueError::new_err(error.to_string()),
        ProofError::Solve(error) => exact_solve_error(error),
        ProofError::Io(error) => error.into(),
    }
}

/// Runs the exact solve that writes the OPB model to `opb` and its proof to
/// `proof`. Each file is created or truncated only once writing begins.
fn solve_with_proof<C: ProofCost>(
    instance: &Instance<C>,
    config: exact::Config,
    inputs: &Inputs,
    opb: &Path,
    proof: &Path,
) -> Result<exact::Solved<C>, ProofError> {
    let mut opb = LazyFile::new(opb);
    let mut proof = LazyFile::new(proof);
    let solved = proof::solve_exact(instance, config, inputs, &mut opb, &mut proof)?;
    opb.flush()?;
    proof.flush()?;
    Ok(solved)
}

/// A file that is created, or truncated, only when the first bytes reach it,
/// so a solve that refuses its inputs leaves the destination untouched.
struct LazyFile<'a> {
    path: &'a Path,
    file: Option<BufWriter<File>>,
}

impl<'a> LazyFile<'a> {
    fn new(path: &'a Path) -> Self {
        Self { path, file: None }
    }
}

impl Write for LazyFile<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let file = match &mut self.file {
            Some(file) => file,
            None => self.file.insert(BufWriter::new(File::create(self.path)?)),
        };
        file.write(bytes)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.file.as_mut().map_or(Ok(()), Write::flush)
    }
}

/// Returns whether two paths name the same file: equal as written, or, when
/// both exist, after resolving links and relative parts.
fn same_destination(first: &Path, second: &Path) -> bool {
    first == second
        || matches!(
            (fs::canonicalize(first), fs::canonicalize(second)),
            (Ok(first), Ok(second)) if first == second
        )
}

/// How a solve ended.
#[pyclass(eq, frozen, module = "campion.pbqp")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Optimal,
    Feasible,
    Infeasible,
    Unknown,
}

impl From<campion_core::Status> for Status {
    fn from(status: campion_core::Status) -> Self {
        match status {
            campion_core::Status::Optimal => Self::Optimal,
            campion_core::Status::Feasible => Self::Feasible,
            campion_core::Status::Infeasible => Self::Infeasible,
            campion_core::Status::Unknown => Self::Unknown,
        }
    }
}

/// Which way a problem's objective runs. PBQP always minimises.
#[pyclass(eq, frozen, module = "campion.pbqp")]
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    Minimise,
    Maximise,
}

impl From<campion_core::Direction> for Direction {
    fn from(direction: campion_core::Direction) -> Self {
        match direction {
            campion_core::Direction::Minimise => Self::Minimise,
            campion_core::Direction::Maximise => Self::Maximise,
        }
    }
}

/// The effort a solve spent: search nodes, and elapsed time in seconds.
#[pyclass(frozen, get_all, module = "campion.pbqp")]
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

/// Generates the builder, graph and result classes of one cost type, because
/// a `#[pyclass]` cannot be generic.
macro_rules! bind_cost_type {
    ($cost:ty, $builder:ident, $graph:ident, $result:ident) => {
        /// Collects the nodes and edges of a graph.
        #[pyclass(module = "campion.pbqp")]
        struct $builder(InstanceBuilder<$cost>);

        #[pymethods]
        impl $builder {
            #[new]
            fn new() -> Self {
                Self(Instance::builder())
            }

            fn add_node(&mut self, costs: Vec<$cost>) -> PyResult<usize> {
                let node = self.0.add_node(costs).map_err(build_error)?;
                Ok(node.index())
            }

            /// Adds an edge whose `costs` are `rows` by `cols`, in row-major order.
            fn add_edge(
                &mut self,
                first: usize,
                second: usize,
                rows: usize,
                cols: usize,
                costs: Vec<$cost>,
            ) -> PyResult<usize> {
                let matrix = self.0.add_matrix(rows, cols, costs).map_err(build_error)?;
                let edge = self
                    .0
                    .add_edge(NodeId::new(first), NodeId::new(second), matrix)
                    .map_err(build_error)?;
                Ok(edge.index())
            }

            fn label_node(&mut self, node: usize, label: String) -> PyResult<()> {
                self.0.label_node(NodeId::new(node), label).map_err(build_error)
            }

            fn label_options(&mut self, node: usize, labels: Vec<String>) -> PyResult<()> {
                self.0
                    .label_options(NodeId::new(node), labels)
                    .map_err(build_error)
            }

            /// Returns the graph and leaves this builder empty, even on failure.
            fn build(&mut self) -> PyResult<$graph> {
                let builder = mem::replace(&mut self.0, Instance::builder());
                builder.build().map($graph).map_err(build_error)
            }
        }

        /// A checked graph.
        #[pyclass(frozen, module = "campion.pbqp")]
        struct $graph(Instance<$cost>);

        #[pymethods]
        impl $graph {
            #[getter]
            fn node_labels(&self) -> Vec<Option<&str>> {
                self.0.nodes().iter().map(Node::label).collect()
            }

            #[getter]
            fn option_labels(&self) -> Vec<Option<&[String]>> {
                self.0.nodes().iter().map(Node::option_labels).collect()
            }

            /// Runs the solver without the GIL, so other Python threads run
            /// during a solve, which can take minutes.
            #[pyo3(signature = (time_limit=None))]
            fn solve_brute_force(&self, py: Python<'_>, time_limit: Option<f64>) -> PyResult<$result> {
                let limits = limits(time_limit)?;
                let report = py
                    .detach(|| brute_force::solve(&self.0, limits))
                    .map_err(too_many_assignments)?;
                Ok($result::new(self.0.direction(), report))
            }

            /// Runs the heuristic configuration `config` names without the
            /// GIL. The heuristic takes no limits, so a valid `time_limit` has
            /// no effect.
            #[pyo3(signature = (config, time_limit=None))]
            fn solve_heuristic(&self, py: Python<'_>, config: &str, time_limit: Option<f64>) -> PyResult<$result> {
                let config = heuristic_config(config)?;
                limits(time_limit)?;
                let report = py.detach(|| heuristic::solve(&self.0, config));
                Ok($result::new(self.0.direction(), report))
            }

            /// Runs fusion, `pbqp.fusion`, seeded by `seed` and within the
            /// limits, without the GIL.
            #[pyo3(signature = (seed=0, time_limit=None, node_limit=None))]
            fn solve_fusion(
                &self,
                py: Python<'_>,
                seed: u64,
                time_limit: Option<f64>,
                node_limit: Option<u64>,
            ) -> PyResult<$result> {
                let limits = limits_with_nodes(time_limit, node_limit)?;
                let solved = py.detach(|| fusion::solve(&self.0, fusion::Config { seed }, limits));
                Ok($result::new(self.0.direction(), solved.report))
            }

            /// Runs the exact configuration `config` names without the GIL,
            /// which each callback takes back for its call. An exception in
            /// a callback stops the solve and is raised here. With `proof`,
            /// the paths of the OPB model and the proof, the solve writes both
            /// and takes no callbacks. `local_search_moves` replaces the
            /// move budget of a configuration with a local-search seed, and
            /// `threads` is the most threads the solve may use, one if it is
            /// not given; only a parallel configuration uses more. The
            /// callbacks run on the calling thread even then.
            #[pyo3(signature = (config, time_limit=None, assumptions=Vec::new(), warm_start=None, on_solution=None, on_bound=None, proof=None, local_search_moves=None, threads=None))]
            #[expect(clippy::too_many_arguments, reason = "the arguments are the keyword arguments of `solve`")]
            fn solve_exact(
                &self,
                py: Python<'_>,
                config: &str,
                time_limit: Option<f64>,
                assumptions: Vec<Assumption>,
                warm_start: Option<Assignment>,
                on_solution: Option<Py<PyAny>>,
                on_bound: Option<Py<PyAny>>,
                proof: Option<(PathBuf, PathBuf)>,
                local_search_moves: Option<u64>,
                threads: Option<usize>,
            ) -> PyResult<$result> {
                let config = exact_config_with_moves(config, local_search_moves)?;
                let inputs = Inputs {
                    assumptions: assumptions.into_iter().map(Decision::from).collect(),
                    warm_start,
                    limits: limits(time_limit)?,
                    threads: exact_threads(threads)?,
                    ..Inputs::default()
                };
                if let Some((opb, proof)) = proof {
                    if on_solution.is_some() || on_bound.is_some() {
                        return Err(PyValueError::new_err("a solve with a proof takes no callbacks"));
                    }
                    if same_destination(&opb, &proof) {
                        return Err(PyValueError::new_err("the model and the proof need different files"));
                    }
                    let solved = py
                        .detach(|| solve_with_proof(&self.0, config, &inputs, &opb, &proof))
                        .map_err(proof_error)?;
                    return Ok($result::new(self.0.direction(), solved.report));
                }
                let mut callbacks = Callbacks {
                    on_solution,
                    on_bound,
                    error: None,
                };
                let solved = py.detach(|| exact::solve_observed(&self.0, config, &inputs, &mut callbacks));
                if let Some(error) = callbacks.error {
                    return Err(error);
                }
                let report = solved.map_err(exact_solve_error)?.report;
                Ok($result::new(self.0.direction(), report))
            }
        }

        /// What a solve found, with the proven bound on the optimum in the
        /// problem's direction.
        #[pyclass(frozen, get_all, module = "campion.pbqp")]
        struct $result {
            status: Status,
            assignment: Option<Assignment>,
            cost: Option<$cost>,
            bound: Option<$cost>,
            direction: Direction,
            statistics: Statistics,
        }

        impl $result {
            /// Returns the result of `report`, without its witness, which
            /// Python does not expose.
            fn new<W>(direction: campion_core::Direction, report: Report<$cost, Assignment, W>) -> Self {
                let Report { outcome, statistics } = report;
                let solution = outcome.solution();
                Self {
                    status: outcome.status().into(),
                    assignment: solution.map(|solution| solution.assignment().clone()),
                    cost: solution.map(|solution| solution.cost()),
                    bound: outcome.bound(),
                    direction: direction.into(),
                    statistics: statistics.into(),
                }
            }
        }
    };
}

bind_cost_type!(i64, Int64GraphBuilder, Int64Graph, Int64Result);
bind_cost_type!(f64, Float64GraphBuilder, Float64Graph, Float64Result);

#[pymodule(gil_used = false)]
pub mod pbqp {
    #[pymodule_export]
    const INF: i64 = <i64 as super::Cost>::INFINITY;

    #[pymodule_export]
    use super::{
        Assign, BuildError, CostRangeError, Direction, EmptyDomainError, Float64Graph, Float64GraphBuilder,
        Float64Result, Int64Graph, Int64GraphBuilder, Int64Result, InvalidCostError, MatrixShapeError,
        OptionLabelCountError, Remove, SelfEdgeError, Statistics, Status, TooManyAssignmentsError, UnknownNodeError,
    };
}
