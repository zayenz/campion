//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_clique::Problem;
//! use campion_clique::runner::BruteForce;
//! use campion_core::Limits;
//!
//! let adapter = BruteForce { problem: Problem::MinVertexCover };
//! let record = campion_runner::run(&adapter, Path::new("instance.dimacs"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! [`BruteForce`] runs the oracle on any of the three problems, [`MaxClique`] runs
//! [`max_clique::solve`], [`MaxIndependentSet`] runs [`independent_set::solve`] and
//! [`MinVertexCover`] runs [`vertex_cover::solve`]. [`BranchAndReduce`] runs the experimental
//! [`branch_and_reduce::solve`], also for a minimum vertex cover. With the `proof` feature,
//! `ProvedMaxClique` runs `proof::solve` and writes the OPB model and the VeriPB proof to
//! two files.
//!
//! The adapters read graphs with [`formats::read_graph`]. A DIMACS `p edge` or `p col` file
//! and a PACE 2019 vertex cover `.gr` file, whose line says `p td`, are read by their `p`
//! line, whatever the file's extension, and the edges' costs are ignored. A file without a
//! `p` line is read in the collection layout that its extension names. The runner still
//! needs an extension to exist, so generated instances use `.dimacs`. The problem is in
//! the record's solver configuration, as `max-clique`, `max-independent-set` or
//! `min-vertex-cover`.
//!
//! The certificate is the solution's nodes in ascending order, counting from zero, so file
//! node 1 is node 0. The cost is their number, the problem's objective value, which a
//! clique and an independent set maximise. The adapters honour [`Limits`], and a solve
//! that a limit stops is feasible or unknown. [`MaxClique`] then records the bound of its
//! colouring, whose witness is each node's colour, counting from zero.
//! [`MaxIndependentSet`], [`MinVertexCover`] and [`BranchAndReduce`] record a bound whose
//! witness is the cliques of its [`DoubleCliqueCover`], each as a list of nodes counting
//! from zero. The oracle records no bound. A graph that the solver refuses is an error, which the runner reports
//! as a failed solve.

use std::collections::BTreeMap;
#[cfg(feature = "proof")]
use std::path::PathBuf;

use campion_core::{Bound, Direction, Limits, Outcome, Report};
use campion_graph::formats;
use campion_graph::{Graph, NodeId};
use campion_runner::{Adapter, FamilyError, SolverInfo};

use crate::clique_cover::DoubleCliqueCover;
use crate::independent_set::SetReport;
use crate::max_clique::CliqueReport;
use crate::model::{Instance, Problem};
use crate::{branch_and_reduce, brute_force, independent_set, max_clique, vertex_cover};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "clique.branch_and_reduce",
    "clique.brute_force",
    "clique.max_clique",
    "clique.max_independent_set",
    "clique.min_vertex_cover",
];

/// Runs [`brute_force::solve`] on graph files.
#[derive(Debug, Clone, Copy)]
pub struct BruteForce {
    /// The problem to solve. The default is [`Problem::MaxClique`].
    pub problem: Problem,
}

impl Default for BruteForce {
    fn default() -> Self {
        Self {
            problem: Problem::MaxClique,
        }
    }
}

impl Adapter for BruteForce {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = ();

    fn direction(&self) -> Direction {
        self.problem.direction()
    }

    fn solver(&self) -> SolverInfo {
        solver_info("clique.brute_force", self.problem)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the sets examined.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>>, FamilyError> {
        let report = brute_force::solve(&Instance::new(graph, self.problem), limits)?;
        Ok(with_node_indices(report))
    }
}

/// Runs [`max_clique::solve`] on graph files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaxClique;

impl Adapter for MaxClique {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<Vec<u32>>;

    fn direction(&self) -> Direction {
        Problem::MaxClique.direction()
    }

    fn solver(&self) -> SolverInfo {
        solver_info("clique.max_clique", Problem::MaxClique)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the search nodes.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>, Self::Witness>, FamilyError> {
        Ok(with_colours(max_clique::solve(graph, limits)))
    }
}

/// Runs [`independent_set::solve`] on graph files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MaxIndependentSet;

impl Adapter for MaxIndependentSet {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<Vec<Vec<usize>>>;

    fn direction(&self) -> Direction {
        Problem::MaxIndependentSet.direction()
    }

    fn solver(&self) -> SolverInfo {
        solver_info("clique.max_independent_set", Problem::MaxIndependentSet)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the search nodes of the component searches;
    /// the kernel runs outside it.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>, Self::Witness>, FamilyError> {
        Ok(with_cover_indices(independent_set::solve(graph, limits)?))
    }
}

/// Runs [`vertex_cover::solve`] on graph files.
#[derive(Debug, Clone, Copy, Default)]
pub struct MinVertexCover;

impl Adapter for MinVertexCover {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<Vec<Vec<usize>>>;

    fn direction(&self) -> Direction {
        Problem::MinVertexCover.direction()
    }

    fn solver(&self) -> SolverInfo {
        solver_info("clique.min_vertex_cover", Problem::MinVertexCover)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the search nodes of the component searches;
    /// the kernel runs outside it.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>, Self::Witness>, FamilyError> {
        Ok(with_cover_indices(vertex_cover::solve(graph, limits)?))
    }
}

/// Runs [`branch_and_reduce::solve`] on graph files.
#[derive(Debug, Clone, Copy, Default)]
pub struct BranchAndReduce;

impl Adapter for BranchAndReduce {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<Vec<Vec<usize>>>;

    fn direction(&self) -> Direction {
        Problem::MinVertexCover.direction()
    }

    fn solver(&self) -> SolverInfo {
        solver_info("clique.branch_and_reduce", Problem::MinVertexCover)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the branches and the clique-search nodes.
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>, Self::Witness>, FamilyError> {
        Ok(with_cover_indices(branch_and_reduce::solve(graph, limits)?))
    }
}

/// Runs [`proof::solve`](crate::proof::solve) on graph files for
/// [`Problem::MaxClique`], and writes the OPB model to `opb` and the VeriPB proof to
/// `proof`. Its solver id is that of [`MaxClique`], which runs the same solve.
///
/// The two paths must name different files. The solver writes temporary
/// files and replaces the destinations only after both writes succeed.
#[cfg(feature = "proof")]
#[derive(Debug, Clone)]
pub struct ProvedMaxClique {
    pub opb: PathBuf,
    pub proof: PathBuf,
}

#[cfg(feature = "proof")]
impl Adapter for ProvedMaxClique {
    type Instance = Graph;
    type Cost = i64;
    type Assignment = Vec<usize>;
    type Witness = Option<Vec<u32>>;

    fn direction(&self) -> Direction {
        Problem::MaxClique.direction()
    }

    fn solver(&self) -> SolverInfo {
        MaxClique.solver()
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<Graph, FamilyError> {
        Ok(formats::read_graph(format, bytes)?)
    }

    fn digits(&self, _graph: &Graph) -> u32 {
        0
    }

    /// Accepts a node limit, which caps the search nodes, as for [`MaxClique`].
    fn check_limits(&self, _limits: Limits) -> Result<(), String> {
        Ok(())
    }

    fn solve(&self, graph: &Graph, limits: Limits) -> Result<Report<i64, Vec<usize>, Self::Witness>, FamilyError> {
        let instance = Instance::new(graph, Problem::MaxClique);
        let report = campion_proof::write_files(&self.opb, &self.proof, |opb, proof| {
            crate::proof::solve(&instance, limits, opb, proof)
        })?;
        Ok(with_colours(report))
    }
}

fn solver_info(id: &str, problem: Problem) -> SolverInfo {
    let problem = match problem {
        Problem::MaxClique => "max-clique",
        Problem::MaxIndependentSet => "max-independent-set",
        Problem::MinVertexCover => "min-vertex-cover",
    };
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::from([("problem".to_owned(), problem.to_owned())]),
        seed: None,
    }
}

/// Replaces each node of the report's solution by its index, which the record keeps.
fn with_node_indices<W>(report: Report<i64, Vec<NodeId>, W>) -> Report<i64, Vec<usize>, W> {
    Report {
        outcome: report.outcome.map_assignment(|nodes| indices(&nodes)),
        statistics: report.statistics,
    }
}

/// Replaces each node of the report's solution by its index and its witness's colouring by
/// each node's colour, which the record keeps.
fn with_colours(report: CliqueReport) -> Report<i64, Vec<usize>, Option<Vec<u32>>> {
    with_node_indices(map_witness(report, |colouring| {
        colouring.map(|colouring| colouring.colours)
    }))
}

/// Replaces each node of the report's solution and of its witness's cliques by its index,
/// which the record keeps.
fn with_cover_indices(report: SetReport) -> Report<i64, Vec<usize>, Option<Vec<Vec<usize>>>> {
    with_node_indices(map_witness(report, |cover: Option<DoubleCliqueCover>| {
        cover.map(|cover| cover.cliques.iter().map(|clique| indices(clique)).collect())
    }))
}

/// Converts the report's witness, wherever the outcome has one, with `convert`.
fn map_witness<A, W, V>(report: Report<i64, A, W>, convert: impl Fn(W) -> V) -> Report<i64, A, V> {
    let converted = |bound: Option<Bound<i64, W>>| {
        bound.map(|Bound { value, witness }| Bound {
            value,
            witness: convert(witness),
        })
    };
    let outcome = match report.outcome {
        Outcome::Optimal { solution, witness } => Outcome::Optimal {
            solution,
            witness: convert(witness),
        },
        Outcome::Feasible { solution, bound } => Outcome::Feasible {
            solution,
            bound: converted(bound),
        },
        Outcome::Infeasible => Outcome::Infeasible,
        Outcome::Unknown { bound } => Outcome::Unknown {
            bound: converted(bound),
        },
    };
    Report {
        outcome,
        statistics: report.statistics,
    }
}

fn indices(nodes: &[NodeId]) -> Vec<usize> {
    nodes.iter().map(|node| node.index()).collect()
}
