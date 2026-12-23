//! The `campion-runner` adapters of this crate, behind the `runner` feature.
//!
//! ```no_run
//! use std::path::Path;
//!
//! use campion_core::Limits;
//! use campion_network::runner::Ifub;
//!
//! let record = campion_runner::run(&Ifub::default(), Path::new("graph.txt"), Limits::default())?;
//! println!("{:?}", record.status);
//! # Ok::<(), campion_runner::RunError>(())
//! ```
//!
//! # Distances
//!
//! [`Ifub`], [`TakesKosters`], [`ClosenessSearch`], [`Brandes`] and [`BruteForce`] read a
//! [`DistanceFile`]: a DIMACS `p sp` file as a digraph, and the undirected graph layouts of [`formats::read_graph`] as a graph, where
//! a `p` line or a Matrix Market banner decides the layout, and otherwise the extension
//! does. Without `weighted` they ignore any weights, and count the edges of the simple
//! graph, as [`diameter`] does. With `weighted` they read them, a graph's through
//! [`formats::read_weighted_graph`], which refuses an edge list or a PACE file, and every
//! weight must be positive and finite, as [`distance`](crate::distance#weights) requires.
//!
//! [`Ifub`] finds the diameter by [`diameter::solve`]. Its certificate, a
//! [`DiameterCertificate`], holds the witness `pair`, two nodes counted from zero whose
//! distance, from the first to the second, is the diameter, and the number of `searches`
//! the solve ran: on a graph four for 4-Sweep, one from the centre and one from each node
//! of the bound log, as [`BoundLog::searches`](diameter::BoundLog::searches) counts them,
//! and on a digraph one from every node. Its cost is the diameter, narrowed to `i64` by a
//! checked conversion.
//! [`BruteForce`] finds every distance by [`DistanceMatrix::of`]. Its certificate is the
//! row-major n × n matrix of distances, the distance from node s to node t at s · n + t,
//! and its cost is the diameter too.
//!
//! [`TakesKosters`] finds every node's eccentricity by [`eccentricity::solve`]. Its
//! certificate is the eccentricity of each node, counted from zero, and its cost is the
//! diameter, the largest of them, narrowed to `i64` by a checked conversion. The radius,
//! the centre and the periphery follow from the certificate, and stay in the library's
//! [`Eccentricities`](crate::eccentricity::Eccentricities).
//!
//! [`ClosenessSearch`] finds every node's closeness and harmonic closeness by
//! [`closeness::solve`], and records one of them, as its `harmonic` setting chooses. Its
//! certificate, a [`ClosenessCertificate`], holds each node's score, counted from zero,
//! and for closeness each node's exact rational too. Its cost is the sum of every finite
//! distance from one node to another, over ordered pairs, narrowed to `i64` by a checked
//! conversion; the exact total stays in the library's
//! [`Closeness`](crate::closeness::Closeness). Any graph is accepted, connected or not,
//! and an empty graph gives no scores and a cost of 0.
//!
//! [`Brandes`] finds every node's and every edge's unnormalised betweenness by
//! [`betweenness::solve`], with exact path counts. Its certificate, a
//! [`BetweennessCertificate`], holds each node's betweenness, counted from zero, and with
//! its `edges` setting each edge's too, in input order. Its cost is the largest node
//! betweenness with three decimal digits: its `digits` is 3, so the cost is that value
//! times 1000, rounded, narrowed to `i64` by a checked conversion; the full values stay in
//! the library's [`Betweenness`](crate::betweenness::Betweenness). Any graph is accepted,
//! connected or not, and an empty graph gives no values and a cost of 0. A path count
//! beyond `u128` is an error.
//!
//! Each adapter's `weighted` setting is in the record's solver configuration. An empty
//! graph, a disconnected graph and a digraph that is not strongly connected are errors
//! for the diameter and the eccentricities, and a refused weight and a cost that does
//! not fit a finite `i64` for every distance adapter, which the runner reports as failed
//! solves. These algorithms run to completion. The diameter of [`Ifub`], [`TakesKosters`]
//! and [`BruteForce`] is an objective, and their outcome is optimal. The costs of
//! [`ClosenessSearch`] and [`Brandes`] are summaries, which declare the
//! [`CostRole::Summary`] role, so their records are feasible, without a bound. None
//! counts work, so `statistics.nodes` is zero: a time limit does not stop them, and the
//! runner refuses a node limit.
//!
//! # PageRank
//!
//! [`PowerIteration`] finds PageRank scores by [`pagerank::solve`], with its alpha, its
//! dangling policy and the nodes it personalises to. It reads a [`LinkFile`]: a DIMACS
//! `p sp` file as a digraph, and the layouts of [`formats::read_graph`] as a graph, which
//! counts as the digraph with both directions. It ignores any weights, and counts every
//! link, self-loops and parallel edges included, as [`pagerank`] does.
//!
//! Its certificate, a [`PageRankCertificate`], holds the scores, their residual and error
//! bound, and whether they converged. Its cost is the iteration count, narrowed to `i64` by
//! a checked conversion. The count is a summary, so the outcome is feasible whether the
//! scores converged or the iteration limit stopped them; the certificate tells the two
//! apart. A time limit does not stop it, the runner refuses a node limit, and
//! `statistics.nodes` is zero.
//!
//! # Eigenvector centrality
//!
//! [`ShiftedPowerIteration`] finds the eigenvector centrality by [`eigenvector::solve`],
//! with its default options. It reads a [`LinkFile`] as [`PowerIteration`] does, so a
//! DIMACS `p sp` file is a digraph, which the solve refuses. It ignores any weights, and
//! counts every link, self-loops and parallel edges included, as [`eigenvector`] does.
//!
//! Its certificate, an [`EigenvectorCertificate`], holds the centrality, its eigenvalue
//! and residual, and whether it converged. Its cost is the iteration count, narrowed to
//! `i64` by a checked conversion. The count is a summary, so the outcome is feasible
//! whether the centrality converged or the iteration limit stopped it; the certificate
//! tells the two apart. An empty or disconnected graph and a
//! digraph are errors, which the runner reports as failed solves. A time limit does not
//! stop it, the runner refuses a node limit, and `statistics.nodes` is zero.
//!
//! # Katz centrality
//!
//! [`KatzIteration`] finds the unnormalised Katz centrality by [`katz::solve`], with its
//! alpha and beta. It reads a [`LinkFile`] as [`PowerIteration`] does, ignores any
//! weights, and counts every link, self-loops and parallel edges included, as [`katz`]
//! does.
//!
//! Its certificate, a [`KatzCertificate`], holds the centrality, its residual and the
//! error bound, if alpha times the largest in-degree is below one. Its cost is the
//! iteration count, narrowed to `i64` by a checked conversion. The count is a summary, so
//! the outcome is feasible. Invalid options and an iteration that does not converge are
//! errors, which the runner reports as failed solves. A time limit does not stop it, the
//! runner refuses a node limit, and `statistics.nodes` is zero.
//!
//! # HITS
//!
//! [`HitsIteration`] finds HITS hubs and authorities by [`hits::solve`], with its default
//! options. It reads a [`LinkFile`] as [`PowerIteration`] does, ignores any weights, and
//! counts every link, self-loops and parallel edges included, as [`hits`] does.
//!
//! Its certificate, a [`HitsCertificate`], holds the hubs, the authorities, their
//! eigenvalue and both residuals. Its cost is the iteration count, narrowed to `i64` by a
//! checked conversion. The count is a summary, so the outcome is feasible. A graph whose
//! hubs and authorities are not unique, a graph with nodes but no arcs and an iteration
//! that does not converge are errors, which the runner reports as failed solves. A time
//! limit does not stop it, the runner refuses a node limit, and `statistics.nodes` is
//! zero.
//!
//! # Louvain communities
//!
//! [`Louvain`] finds communities by [`louvain::solve`], with its resolution and seed. It
//! reads a graph in the layouts of [`formats::read_graph`] and takes the simple graph
//! underneath, ignoring any weights, as an unweighted
//! [`modularity::Instance`] does. A DIMACS `p sp` file is a
//! digraph, which it refuses.
//!
//! Its certificate, a [`CommunityCertificate`], holds each node's community, counted from
//! zero, and the `scale` q·4m², for resolution p/q and m edges. Its cost is the exact
//! [`Quality`] of the communities as an `i128`: the modularity scaled by q·4m², so the
//! modularity is exactly the cost divided by the `scale`. The record's `costs.type` is
//! `i128`. An empty graph, and any graph without edges, costs 0 with scale 0, and its
//! modularity is 0. Louvain is a heuristic, so the outcome is feasible, with no bound. A
//! digraph and a negative resolution are errors, which the runner reports as failed
//! solves. It runs to completion: a time limit does not stop it, the runner refuses a
//! node limit, and `statistics.nodes` is zero.
//!
//! # Leiden communities
//!
//! [`Leiden`] finds connected communities by [`leiden::solve`], with its objective,
//! resolution and seed, and reads a graph as [`Louvain`] does, taking the simple graph
//! underneath and refusing a digraph.
//!
//! Its certificate is a [`CommunityCertificate`], as for [`Louvain`], and its cost is the
//! exact [`Quality`] of the communities as an `i128`: the modularity scaled by q·4m², for
//! resolution p/q and m edges, or the CPM quality scaled by q. The certificate's `scale`
//! is q·4m² or q, so the quality is exactly the cost divided by the `scale`. An empty
//! graph, and any graph without edges, costs 0; its modularity scale is 0 and its
//! modularity 0. The solver configuration records the `resolution` and the `quality`,
//! `modularity` or `cpm`. Leiden is a heuristic, so the outcome is feasible, with no
//! bound. A digraph and a negative resolution are errors, which the runner reports as
//! failed solves. It runs to completion: a time limit does not stop it, the runner
//! refuses a node limit, and `statistics.nodes` is zero.

use std::collections::BTreeMap;
use std::fmt::Display;
use std::time::{Duration, Instant};

use campion_core::{Cost, Direction, Limits, Outcome, Report, Solution, Statistics};
use campion_graph::formats::{self, edge::WeightedGraph, sp::WeightedDigraph};
use campion_graph::{Digraph, Graph, NodeId, Ratio};
use campion_runner::{Adapter, CostRole, FamilyError, SolverInfo};
use serde::Serialize;

use crate::betweenness;
use crate::brute_force::DistanceMatrix;
use crate::closeness;
use crate::diameter;
use crate::distance::{Instance, WeightError};
use crate::eccentricity;
use crate::eigenvector;
use crate::hits;
use crate::katz;
use crate::leiden::{self, Options as LeidenOptions};
use crate::louvain::{self, Options as LouvainOptions};
use crate::modularity::{self, Objective, Quality};
use crate::pagerank::{self, Dangling, Links};

/// Every solver id that the adapters of this module report. Each one needs an
/// entry in `algorithms.toml`, which `crates/campion/tests/registry.rs` checks.
pub const SOLVER_IDS: &[&str] = &[
    "network.diameter",
    "network.eccentricity",
    "network.closeness",
    "network.betweenness",
    "network.brute_force",
    "network.pagerank",
    "network.eigenvector",
    "network.katz",
    "network.hits",
    "network.louvain",
    "network.leiden",
];

/// A graph file as [`Ifub`], [`TakesKosters`], [`ClosenessSearch`], [`Brandes`] and
/// [`BruteForce`] read it, with its weights when they were asked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceFile {
    /// A DIMACS `p sp` file's digraph, or another file's graph.
    pub graph: LinkFile,
    /// One weight per edge, or `None` for a read without weights.
    pub weights: Option<Vec<i64>>,
}

impl DistanceFile {
    /// Reads a DIMACS `p sp` file as a digraph, and any other as a graph in `format`,
    /// with its weights if `weighted` is set.
    fn read(format: &str, bytes: &[u8], weighted: bool) -> Result<Self, FamilyError> {
        if !weighted {
            return Ok(Self {
                graph: LinkFile::read(format, bytes)?,
                weights: None,
            });
        }
        let (graph, weights) = if formats::dimacs_problem(bytes).as_deref() == Some("sp") {
            let WeightedDigraph { graph, weights } = formats::sp::read(bytes)?;
            (LinkFile::Digraph(graph), weights)
        } else {
            let WeightedGraph { graph, weights } = formats::read_weighted_graph(format, bytes)?;
            (LinkFile::Graph(graph), weights)
        };
        Ok(Self {
            graph,
            weights: Some(weights),
        })
    }

    /// Returns the distance instance of the file, checking any weights.
    pub fn instance(&self) -> Result<Instance<'_>, WeightError> {
        match (&self.graph, &self.weights) {
            (LinkFile::Graph(graph), None) => Ok(Instance::undirected(graph)),
            (LinkFile::Graph(graph), Some(weights)) => Instance::weighted_undirected(graph, weights),
            (LinkFile::Digraph(digraph), None) => Ok(Instance::directed(digraph)),
            (LinkFile::Digraph(digraph), Some(weights)) => Instance::weighted_directed(digraph, weights),
        }
    }
}

/// Runs [`diameter::solve`], iFUB from a 4-Sweep start on a graph and a search from every
/// node on a digraph, on a [`DistanceFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Ifub {
    /// Whether to read and use each edge's weight. The default is no weights.
    pub weighted: bool,
}

/// The certificate of [`Ifub`] in a run record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiameterCertificate {
    /// Two nodes, counted from zero, whose distance from the first to the second is the
    /// diameter.
    pub pair: [usize; 2],
    /// How many searches the solve ran: on a graph [`BoundLog::searches`](diameter::BoundLog::searches),
    /// and on a digraph one from every node.
    pub searches: u64,
}

impl Adapter for Ifub {
    type Instance = DistanceFile;
    type Cost = i64;
    type Assignment = DiameterCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        distance_solver_info("network.diameter", self.weighted)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DistanceFile, FamilyError> {
        DistanceFile::read(format, bytes, self.weighted)
    }

    fn digits(&self, _file: &DistanceFile) -> u32 {
        0
    }

    fn solve(&self, file: &DistanceFile, _limits: Limits) -> Result<Report<i64, DiameterCertificate>, FamilyError> {
        let start = Instant::now();
        let instance = file.instance()?;
        let found = diameter::solve(&instance)?;
        let searches = match &found.certificate {
            diameter::Certificate::Fringe(log) => log.searches(),
            diameter::Certificate::Exhaustive => u64::from(instance.node_count()),
        };
        let certificate = DiameterCertificate {
            pair: found.witness.map(NodeId::index),
            searches,
        };
        Ok(optimal_report(
            certificate,
            finite_cost(found.length, "diameter")?,
            start.elapsed(),
        ))
    }
}

/// Runs [`eccentricity::solve`], Takes-Kosters bounding on a graph and a search from
/// every node on a digraph, on a [`DistanceFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct TakesKosters {
    /// Whether to read and use each edge's weight. The default is no weights.
    pub weighted: bool,
}

impl Adapter for TakesKosters {
    type Instance = DistanceFile;
    type Cost = i64;
    type Assignment = Vec<u64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        distance_solver_info("network.eccentricity", self.weighted)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DistanceFile, FamilyError> {
        DistanceFile::read(format, bytes, self.weighted)
    }

    fn digits(&self, _file: &DistanceFile) -> u32 {
        0
    }

    fn solve(&self, file: &DistanceFile, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        let found = eccentricity::solve(&file.instance()?)?;
        let diameter = finite_cost(found.diameter()?, "diameter")?;
        Ok(optimal_report(found.as_slice().to_vec(), diameter, start.elapsed()))
    }
}

/// Runs [`closeness::solve`], a search from every node, on a [`DistanceFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ClosenessSearch {
    /// Whether to read and use each edge's weight. The default is no weights.
    pub weighted: bool,
    /// Whether to record the harmonic closeness rather than the closeness. The default is
    /// the closeness.
    pub harmonic: bool,
}

/// The certificate of [`ClosenessSearch`] in a run record, tagged by its `variant`.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "variant", rename_all = "snake_case")]
pub enum ClosenessCertificate {
    /// The closeness with the Wasserman-Faust correction.
    Closeness {
        /// Each node's closeness as the nearest `f64` to each part, divided.
        scores: Vec<f64>,
        /// Each node's exact closeness, written `n/d`, or `n` when it is an integer.
        exact: Vec<String>,
    },
    /// The harmonic closeness.
    Harmonic {
        /// Each node's harmonic closeness.
        scores: Vec<f64>,
    },
}

impl Adapter for ClosenessSearch {
    type Instance = DistanceFile;
    type Cost = i64;
    type Assignment = ClosenessCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let mut info = distance_solver_info("network.closeness", self.weighted);
        (info.configuration).insert("harmonic".to_owned(), self.harmonic.to_string());
        info
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DistanceFile, FamilyError> {
        DistanceFile::read(format, bytes, self.weighted)
    }

    fn digits(&self, _file: &DistanceFile) -> u32 {
        0
    }

    fn solve(&self, file: &DistanceFile, _limits: Limits) -> Result<Report<i64, ClosenessCertificate>, FamilyError> {
        let start = Instant::now();
        let found = closeness::solve(&file.instance()?);
        let cost = finite_cost(found.distance_total(), "distance total")?;
        let certificate = if self.harmonic {
            ClosenessCertificate::Harmonic {
                scores: found.harmonic().to_vec(),
            }
        } else {
            ClosenessCertificate::Closeness {
                scores: found.as_slice().iter().map(|value| value.to_f64()).collect(),
                exact: found.as_slice().iter().map(ToString::to_string).collect(),
            }
        };
        Ok(optimal_report(certificate, cost, start.elapsed()))
    }
}

/// Runs [`betweenness::solve`], Brandes' algorithm with exact path counts, on a
/// [`DistanceFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct Brandes {
    /// Whether to read and use each edge's weight. The default is no weights.
    pub weighted: bool,
    /// Whether to record each edge's betweenness as well as each node's. The default is
    /// the nodes' only.
    pub edges: bool,
}

/// The certificate of [`Brandes`] in a run record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BetweennessCertificate {
    /// Each node's unnormalised betweenness.
    pub nodes: Vec<f64>,
    /// Each edge's unnormalised betweenness, in input order, if it was asked for.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub edges: Option<Vec<f64>>,
}

/// The decimal digits of the recorded largest betweenness.
const BETWEENNESS_DIGITS: u32 = 3;

impl Adapter for Brandes {
    type Instance = DistanceFile;
    type Cost = i64;
    type Assignment = BetweennessCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let mut info = distance_solver_info("network.betweenness", self.weighted);
        (info.configuration).insert("edges".to_owned(), self.edges.to_string());
        info
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DistanceFile, FamilyError> {
        DistanceFile::read(format, bytes, self.weighted)
    }

    fn digits(&self, _file: &DistanceFile) -> u32 {
        BETWEENNESS_DIGITS
    }

    fn solve(&self, file: &DistanceFile, _limits: Limits) -> Result<Report<i64, BetweennessCertificate>, FamilyError> {
        let start = Instant::now();
        let found = betweenness::solve(&file.instance()?, &betweenness::Options::default())?;
        let cost = scaled_cost(found.maximum(), BETWEENNESS_DIGITS, "largest betweenness")?;
        let certificate = BetweennessCertificate {
            nodes: found.as_slice().to_vec(),
            edges: self.edges.then(|| found.edges().to_vec()),
        };
        Ok(optimal_report(certificate, cost, start.elapsed()))
    }
}

/// Runs the oracle [`DistanceMatrix::of`], the Floyd-Warshall algorithm, on a
/// [`DistanceFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct BruteForce {
    /// Whether to read and use each edge's weight. The default is no weights.
    pub weighted: bool,
}

impl Adapter for BruteForce {
    type Instance = DistanceFile;
    type Cost = i64;
    type Assignment = Vec<u64>;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        distance_solver_info("network.brute_force", self.weighted)
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<DistanceFile, FamilyError> {
        DistanceFile::read(format, bytes, self.weighted)
    }

    fn digits(&self, _file: &DistanceFile) -> u32 {
        0
    }

    fn solve(&self, file: &DistanceFile, _limits: Limits) -> Result<Report<i64, Vec<u64>>, FamilyError> {
        let start = Instant::now();
        let matrix = DistanceMatrix::of(&file.instance()?);
        let length = matrix.diameter()?;
        let nodes = || (0..matrix.node_count()).map(NodeId::new);
        let distances = nodes()
            .flat_map(|from| nodes().map(move |to| (from, to)))
            .map(|(from, to)| matrix.distance(from, to).expect("a graph with a diameter is connected"))
            .collect();
        Ok(optimal_report(
            distances,
            finite_cost(length, "diameter")?,
            start.elapsed(),
        ))
    }
}

/// Returns the solver fields of a distance adapter, with its `weighted` setting.
fn distance_solver_info(id: &str, weighted: bool) -> SolverInfo {
    SolverInfo {
        configuration: BTreeMap::from([("weighted".to_owned(), weighted.to_string())]),
        ..solver_info(id)
    }
}

/// Runs [`pagerank::solve`], power iteration, on a [`LinkFile`].
#[derive(Debug, Clone, PartialEq)]
pub struct PowerIteration {
    /// The probability of following a link rather than jumping. The default is 0.85.
    pub alpha: f64,
    /// Where a node without out-links sends its score. The default follows the
    /// personalisation, as NetworkX does.
    pub dangling: Dangling,
    /// The nodes that jumps go to, each with an equal share, counted once per listing.
    /// The default, no nodes, jumps to every node uniformly.
    pub personalised: Vec<NodeId>,
}

impl Default for PowerIteration {
    fn default() -> Self {
        Self {
            alpha: pagerank::Options::default().alpha,
            dangling: Dangling::default(),
            personalised: Vec::new(),
        }
    }
}

/// A graph file as [`PowerIteration`] reads it, and the graph of a [`DistanceFile`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkFile {
    /// A file in a layout of [`formats::read_graph`].
    Graph(Graph),
    /// A DIMACS `p sp` file.
    Digraph(Digraph),
}

impl LinkFile {
    /// Reads a DIMACS `p sp` file as a digraph, and any other as a graph in `format`.
    fn read(format: &str, bytes: &[u8]) -> Result<Self, FamilyError> {
        if formats::dimacs_problem(bytes).as_deref() == Some("sp") {
            return Ok(Self::Digraph(formats::sp::read(bytes)?.graph));
        }
        Ok(Self::Graph(formats::read_graph(format, bytes)?))
    }

    /// Returns the links that PageRank follows in the file's graph.
    pub fn links(&self) -> Links<'_> {
        match self {
            Self::Graph(graph) => graph.into(),
            Self::Digraph(digraph) => digraph.into(),
        }
    }
}

/// The certificate of [`PowerIteration`] in a run record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageRankCertificate {
    /// Each node's score, counted from zero.
    pub scores: Vec<f64>,
    /// The residual of the scores, ‖x − (αPᵀx + (1−α)v)‖₁.
    pub residual: f64,
    /// The residual divided by 1 − α, which bounds the scores' 1-norm error.
    pub error_bound: f64,
    /// Whether the residual met the tolerance before the iteration limit.
    pub converged: bool,
}

impl PowerIteration {
    /// Returns the personalisation vector of a graph of `nodes` nodes, or `None` for the
    /// uniform one, or an error if a personalised node is not in the graph.
    fn personalisation(&self, nodes: u32) -> Result<Option<Vec<f64>>, FamilyError> {
        if self.personalised.is_empty() {
            return Ok(None);
        }
        let mut weights = vec![0.0; nodes as usize];
        let share = 1.0 / self.personalised.len() as f64;
        for node in &self.personalised {
            let weight = weights
                .get_mut(node.index())
                .ok_or_else(|| format!("the graph has no node {} to personalise to", node.index() + 1))?;
            *weight += share;
        }
        Ok(Some(weights))
    }
}

impl Adapter for PowerIteration {
    type Instance = LinkFile;
    type Cost = i64;
    type Assignment = PageRankCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let dangling = match self.dangling {
            Dangling::Personalisation => "personalisation",
            Dangling::Uniform => "uniform",
        };
        let personalised: Vec<String> = self.personalised.iter().map(|node| node.index().to_string()).collect();
        let configuration = BTreeMap::from([
            ("alpha".to_owned(), self.alpha.to_string()),
            ("dangling".to_owned(), dangling.to_owned()),
            ("personalised".to_owned(), personalised.join(" ")),
        ]);
        SolverInfo {
            id: "network.pagerank".to_owned(),
            configuration,
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i64, PageRankCertificate>, FamilyError> {
        let start = Instant::now();
        let links = file.links();
        let personalisation = self.personalisation(links.node_count())?;
        let options = pagerank::Options {
            alpha: self.alpha,
            personalisation: personalisation.as_deref(),
            dangling: self.dangling,
            ..pagerank::Options::default()
        };
        let found = pagerank::solve(links, &options)?;
        let cost = finite_cost(found.iterations, "iteration count")?;
        let certificate = PageRankCertificate {
            scores: found.scores,
            residual: found.residual,
            error_bound: found.error_bound,
            converged: found.converged,
        };
        Ok(summary_report(certificate, cost, start.elapsed()))
    }
}

/// Runs [`eigenvector::solve`], power iteration on A + I, on a [`LinkFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct ShiftedPowerIteration;

/// The certificate of [`ShiftedPowerIteration`] in a run record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct EigenvectorCertificate {
    /// Each node's centrality, counted from zero.
    pub scores: Vec<f64>,
    /// The Rayleigh quotient λ of the centrality x.
    pub eigenvalue: f64,
    /// The residual ‖Ax − λx‖₂.
    pub residual: f64,
    /// Whether the residual met the tolerance before the iteration limit.
    pub converged: bool,
}

impl Adapter for ShiftedPowerIteration {
    type Instance = LinkFile;
    type Cost = i64;
    type Assignment = EigenvectorCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("network.eigenvector")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i64, EigenvectorCertificate>, FamilyError> {
        let start = Instant::now();
        let found = eigenvector::solve(file.links(), &eigenvector::Options::default())?;
        let cost = finite_cost(found.iterations, "iteration count")?;
        let certificate = EigenvectorCertificate {
            scores: found.scores,
            eigenvalue: found.eigenvalue,
            residual: found.residual,
            converged: found.converged,
        };
        Ok(summary_report(certificate, cost, start.elapsed()))
    }
}

/// Runs [`katz::solve`], fixed-point iteration, on a [`LinkFile`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct KatzIteration {
    /// The attenuation per link, finite and non-negative. The default is 0.1.
    pub alpha: f64,
    /// The base score of every node, finite. The default is 1.
    pub beta: f64,
}

impl Default for KatzIteration {
    fn default() -> Self {
        let options = katz::Options::default();
        Self {
            alpha: options.alpha,
            beta: options.beta,
        }
    }
}

/// The certificate of [`KatzIteration`] in a run record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct KatzCertificate {
    /// Each node's centrality, counted from zero.
    pub scores: Vec<f64>,
    /// The residual of the centrality x, ‖x − (αAᵀx + β1)‖∞.
    pub residual: f64,
    /// The residual divided by 1 − αd, for the largest in-degree d, which bounds the
    /// centrality's largest error when αd < 1, and otherwise `None`.
    pub error_bound: Option<f64>,
}

impl Adapter for KatzIteration {
    type Instance = LinkFile;
    type Cost = i64;
    type Assignment = KatzCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        let configuration = BTreeMap::from([
            ("alpha".to_owned(), self.alpha.to_string()),
            ("beta".to_owned(), self.beta.to_string()),
        ]);
        SolverInfo {
            id: "network.katz".to_owned(),
            configuration,
            seed: None,
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i64, KatzCertificate>, FamilyError> {
        let start = Instant::now();
        let options = katz::Options {
            alpha: self.alpha,
            beta: self.beta,
            ..katz::Options::default()
        };
        let found = katz::solve(file.links(), &options)?;
        let cost = finite_cost(found.iterations, "iteration count")?;
        let certificate = KatzCertificate {
            scores: found.scores,
            residual: found.residual,
            error_bound: found.error_bound,
        };
        Ok(summary_report(certificate, cost, start.elapsed()))
    }
}

/// Runs [`hits::solve`], power iteration on AᵀA, on a [`LinkFile`].
#[derive(Debug, Clone, Copy, Default)]
pub struct HitsIteration;

/// The certificate of [`HitsIteration`] in a run record.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HitsCertificate {
    /// Each node's hub score, counted from zero, summing to 1.
    pub hubs: Vec<f64>,
    /// Each node's authority score, counted from zero, summing to 1.
    pub authorities: Vec<f64>,
    /// The largest eigenvalue λ of AᵀA and AAᵀ, as the authorities' Rayleigh quotient.
    pub eigenvalue: f64,
    /// The residual ‖AAᵀh − λh‖₂ of the hubs h.
    pub hub_residual: f64,
    /// The residual ‖AᵀAa − λa‖₂ of the authorities a.
    pub authority_residual: f64,
}

impl Adapter for HitsIteration {
    type Instance = LinkFile;
    type Cost = i64;
    type Assignment = HitsCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn cost_role(&self) -> CostRole {
        CostRole::Summary
    }

    fn solver(&self) -> SolverInfo {
        solver_info("network.hits")
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i64, HitsCertificate>, FamilyError> {
        let start = Instant::now();
        let found = hits::solve(file.links(), &hits::Options::default())?;
        let cost = finite_cost(found.iterations, "iteration count")?;
        let certificate = HitsCertificate {
            hubs: found.hubs,
            authorities: found.authorities,
            eigenvalue: found.eigenvalue,
            hub_residual: found.hub_residual,
            authority_residual: found.authority_residual,
        };
        Ok(summary_report(certificate, cost, start.elapsed()))
    }
}

/// Runs [`louvain::solve`], local moving and aggregation, on a graph file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Louvain {
    /// The resolution γ, at least zero. The default is 1.
    pub resolution: Ratio,
    /// The seed of the visiting orders. The default is 0.
    pub seed: u64,
}

impl Default for Louvain {
    fn default() -> Self {
        let LouvainOptions { resolution, seed } = LouvainOptions::default();
        Self { resolution, seed }
    }
}

/// The certificate of [`Louvain`] and [`Leiden`] in a run record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CommunityCertificate {
    /// Each node's community, counted from zero.
    pub labels: Vec<usize>,
    /// The scale of the recorded cost, so that the quality is exactly cost / scale: q·4W²
    /// for modularity at resolution p/q, with W edges, and q for CPM. For modularity on a
    /// graph without edges it is 0, and so are the cost and the quality.
    pub scale: i128,
}

impl Adapter for Louvain {
    type Instance = LinkFile;
    type Cost = i128;
    type Assignment = CommunityCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        SolverInfo {
            configuration: BTreeMap::from([("resolution".to_owned(), self.resolution.to_string())]),
            seed: Some(self.seed),
            ..solver_info("network.louvain")
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i128, CommunityCertificate>, FamilyError> {
        let start = Instant::now();
        let instance = modularity::Instance::unweighted(file.links())?;
        let options = LouvainOptions {
            resolution: self.resolution,
            seed: self.seed,
        };
        let found = louvain::solve(&instance, &options)?;
        feasible_communities(found.labels, found.modularity, start.elapsed())
    }
}

/// Runs [`leiden::solve`], local moving, refinement and aggregation, on a graph file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Leiden {
    /// The quality to maximise. The default is modularity.
    pub objective: Objective,
    /// The resolution γ, at least zero. The default is 1.
    pub resolution: Ratio,
    /// The seed of the visiting orders and of refinement's draws. The default is 0.
    pub seed: u64,
}

impl Default for Leiden {
    fn default() -> Self {
        let LeidenOptions {
            objective,
            resolution,
            seed,
        } = LeidenOptions::default();
        Self {
            objective,
            resolution,
            seed,
        }
    }
}

impl Adapter for Leiden {
    type Instance = LinkFile;
    type Cost = i128;
    type Assignment = CommunityCertificate;
    type Witness = ();

    fn direction(&self) -> Direction {
        Direction::Maximise
    }

    fn solver(&self) -> SolverInfo {
        let quality = match self.objective {
            Objective::Modularity => "modularity",
            Objective::Cpm => "cpm",
        };
        SolverInfo {
            configuration: BTreeMap::from([
                ("quality".to_owned(), quality.to_owned()),
                ("resolution".to_owned(), self.resolution.to_string()),
            ]),
            seed: Some(self.seed),
            ..solver_info("network.leiden")
        }
    }

    fn read(&self, format: &str, bytes: &[u8]) -> Result<LinkFile, FamilyError> {
        LinkFile::read(format, bytes)
    }

    fn digits(&self, _file: &LinkFile) -> u32 {
        0
    }

    fn solve(&self, file: &LinkFile, _limits: Limits) -> Result<Report<i128, CommunityCertificate>, FamilyError> {
        let start = Instant::now();
        let instance = modularity::Instance::unweighted(file.links())?;
        let options = LeidenOptions {
            objective: self.objective,
            resolution: self.resolution,
            seed: self.seed,
        };
        let found = leiden::solve(&instance, &options)?;
        feasible_communities(found.labels, found.quality, start.elapsed())
    }
}

/// Reports the communities `labels` of a heuristic as feasible, with no bound, at the exact
/// scaled `quality`, or returns an error if that is `i128::MAX`, the infinite cost.
fn feasible_communities(
    labels: Vec<usize>,
    quality: Quality,
    elapsed: Duration,
) -> Result<Report<i128, CommunityCertificate>, FamilyError> {
    let certificate = CommunityCertificate {
        labels,
        scale: quality.scale,
    };
    let solution = Solution::new(certificate, quality.scaled)
        .ok_or_else(|| format!("the scaled quality {} is the infinite cost", quality.scaled))?;
    Ok(Report {
        outcome: Outcome::Feasible { solution, bound: None },
        statistics: Statistics { nodes: 0, elapsed },
    })
}

fn solver_info(id: &str) -> SolverInfo {
    SolverInfo {
        id: id.to_owned(),
        configuration: BTreeMap::new(),
        seed: None,
    }
}

/// Narrows `value`, the recorded summary named `what`, to a finite `i64` cost, or returns
/// an error if it does not fit.
fn finite_cost<T: TryInto<i64> + Copy + Display>(value: T, what: &str) -> Result<i64, FamilyError> {
    value
        .try_into()
        .ok()
        .filter(|cost| !cost.is_infinite())
        .ok_or_else(|| format!("the {what} {value} does not fit in a finite 64-bit cost").into())
}

/// Scales `value`, the recorded summary named `what`, by 10 to the power `digits`, rounds
/// it and narrows it to a finite `i64` cost, or returns an error if it does not fit.
fn scaled_cost(value: f64, digits: u32, what: &str) -> Result<i64, FamilyError> {
    let scaled = (value * 10_f64.powi(digits as i32)).round();
    // Every f64 in this range converts exactly, and i64::MAX, infinity, is above it.
    let fits = (-(2_f64.powi(63))..2_f64.powi(63)).contains(&scaled);
    Some(scaled as i64)
        .filter(|cost| fits && !cost.is_infinite())
        .ok_or_else(|| format!("the {what} {value} does not fit in a finite 64-bit cost").into())
}

/// Reports the `certificate` of an iteration that took `cost` steps as feasible, since the
/// count summarises the run and proves nothing. The certificate keeps the residual, and
/// whether the iteration converged where that can fail.
fn summary_report<A>(certificate: A, cost: i64, elapsed: Duration) -> Report<i64, A> {
    Report {
        outcome: Outcome::Feasible {
            solution: Solution::new(certificate, cost).expect("a narrowed iteration count is finite"),
            bound: None,
        },
        statistics: Statistics { nodes: 0, elapsed },
    }
}

/// Reports `certificate` as a proven optimum of the finite `cost`.
fn optimal_report<A>(certificate: A, cost: i64, elapsed: Duration) -> Report<i64, A> {
    Report {
        outcome: Outcome::Optimal {
            solution: Solution::new(certificate, cost).expect("a narrowed cost is finite"),
            witness: (),
        },
        statistics: Statistics { nodes: 0, elapsed },
    }
}
