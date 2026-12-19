//! Eigenvector centrality of a connected graph by power iteration on A + I, with its
//! residual.
//!
//! [`solve`] takes the [`Links`] of a connected [`Graph`](campion_graph::Graph) and
//! returns each node's centrality, the eigenvalue it belongs to and the residual
//! ‖Ax − λx‖₂ of the pair, which [`Links::check_eigenvector`] recomputes from the input
//! and the scores alone:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::eigenvector;
//! use campion_network::pagerank::Links;
//!
//! // A star with centre 0 and three leaves, which is bipartite.
//! let graph = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3])?;
//! let links = Links::from(&graph);
//!
//! let found = eigenvector::solve(links, &eigenvector::Options::default())?;
//! assert!(found.converged);
//! assert!((found.eigenvalue - 3_f64.sqrt()).abs() < 1e-9);
//! assert!((found.scores[0] - 0.5_f64.sqrt()).abs() < 1e-9);
//! assert!(links.check_eigenvector(&found).is_ok());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The measure
//!
//! The eigenvector centrality of a connected graph with adjacency matrix A is the vector
//! x with Ax = λx for the largest eigenvalue λ of A, x > 0 and ‖x‖₂ = 1. By the
//! Perron-Frobenius theorem, λ is simple and x is unique, because A is non-negative and
//! irreducible.
//!
//! A counts links as [`pagerank`](crate::pagerank#the-model) does, by
//! [`Links::arcs`]: A\[u\]\[v\] is the number of edges between distinct nodes u and v, and
//! A\[v\]\[v\] the number of self-loops on v. This is the adjacency matrix of NetworkX's
//! `eigenvector_centrality` on the simple graph with each edge weighted by its
//! multiplicity.
//!
//! A [`Digraph`](campion_graph::Digraph) is [`EigenvectorError::Directed`], a graph
//! without nodes [`EigenvectorError::Empty`] and a disconnected one
//! [`EigenvectorError::Disconnected`], since its largest eigenvalue may have several
//! eigenvectors. A single node has centrality 1 with eigenvalue 0, or the number of its
//! self-loops.
//!
//! # The algorithm
//!
//! Power iteration on A oscillates on a bipartite graph, whose eigenvalue −λ is as large
//! in magnitude as λ. It iterates on A + I instead, as NetworkX does, whose eigenvalues
//! are those of A shifted by one: λ + 1 is then strictly the largest in magnitude, and
//! the eigenvectors are unchanged. It starts from the uniform unit vector and replaces x
//! with (A + I)x / ‖(A + I)x‖₂. Every iterate is positive, because A + I is
//! non-negative with a positive diagonal. Each step pulls Ax along the arcs into each
//! node, in ascending order of tail, and every other sum runs over the nodes in id
//! order, so the result is a function of the input. A step takes O(n + m) time.
//!
//! Before each step it takes the Rayleigh quotient λ = xᵀAx / xᵀx, the eigenvalue that
//! minimises ‖Ax − λx‖₂ for x, and that residual r. It stops when r is at most
//! [`tolerance`](Options::tolerance) times λ, and returns x with that λ and
//! r. It also stops after [`max_iterations`](Options::max_iterations) steps,
//! and then returns x with its residual, marked unconverged. The iteration count is the
//! number of steps taken.
//!
//! The residual bounds the error only together with the gap between λ and the rest of
//! the spectrum, which the solve does not know, so the result claims no distance from
//! the exact centrality.
//!
//! [`Links::check_eigenvector`] confirms the connected graph, the positive unit scores,
//! and the eigenvalue and residual, which it recomputes by pushing each arc along
//! [`Links::arcs`] rather than through the solve's in-arc index. Like the solve, it
//! confirms the residual and claims no distance from the exact centrality.
//! [`EigenvectorWorkspace`] repeats a solve without allocating.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use crate::pagerank::{InArcs, Links};

mod check;

pub use check::EigenvectorViolation;

/// Finds the eigenvector centrality of the connected graph of `links` under `options`,
/// or returns why there is none.
pub fn solve(links: Links<'_>, options: &Options) -> Result<Eigenvector, EigenvectorError> {
    let mut workspace = EigenvectorWorkspace::new();
    workspace.solve(links, options)?;
    Ok(workspace.result)
}

/// The parameters of a solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// The solve stops when the residual is at most this times the eigenvalue. It must
    /// not be negative, and the default is 1e-12.
    pub tolerance: f64,
    /// The solve stops unconverged after this many steps. The default is 10,000.
    pub max_iterations: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            tolerance: 1e-12,
            max_iterations: 10_000,
        }
    }
}

/// The centrality of a solve, its eigenvalue and its residual.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Eigenvector {
    /// Each node's centrality x, indexed by [`NodeId`]: positive, with ‖x‖₂ = 1 up to
    /// rounding.
    pub scores: Vec<f64>,
    /// The Rayleigh quotient λ = xᵀAx / xᵀx of the scores.
    pub eigenvalue: f64,
    /// The residual ‖Ax − λx‖₂ of the scores and the eigenvalue.
    pub residual: f64,
    /// The number of power-iteration steps taken.
    pub iterations: u64,
    /// Whether the residual met the tolerance before the iteration limit.
    pub converged: bool,
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved a graph, a solve of a graph with no more nodes and arcs allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct EigenvectorWorkspace {
    in_arcs: InArcs,
    /// Whether the connectivity search has reached each node.
    reached: Vec<bool>,
    /// The nodes that the connectivity search has reached, in order. It doubles as the
    /// queue.
    order: Vec<NodeId>,
    /// Ax for the current scores x, and then (A + I)x.
    product: Vec<f64>,
    result: Eigenvector,
}

impl EigenvectorWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `links` under `options`, as [`solve`] does, and returns the result, which
    /// replaces the previous one.
    pub fn solve(&mut self, links: Links<'_>, options: &Options) -> Result<&Eigenvector, EigenvectorError> {
        if matches!(links, Links::Directed(_)) {
            return Err(EigenvectorError::Directed);
        }
        let tolerance = options.tolerance;
        // Written so that NaN fails it.
        let tolerance_valid = tolerance >= 0.0;
        if !tolerance_valid {
            return Err(EigenvectorError::Tolerance { tolerance });
        }
        let nodes = links.node_count() as usize;
        if nodes == 0 {
            return Err(EigenvectorError::Empty);
        }
        self.in_arcs.index(links);
        if !self.is_connected(nodes) {
            return Err(EigenvectorError::Disconnected);
        }

        self.product.resize(nodes, 0.0);
        let scores = &mut self.result.scores;
        scores.clear();
        scores.resize(nodes, (nodes as f64).sqrt().recip());
        let mut iterations = 0;
        loop {
            let (eigenvalue, residual) = self.multiply();
            let converged = residual <= tolerance * eigenvalue;
            if converged || iterations == options.max_iterations {
                let result = &mut self.result;
                result.eigenvalue = eigenvalue;
                result.residual = residual;
                result.iterations = iterations;
                result.converged = converged;
                return Ok(&self.result);
            }
            self.step();
            iterations += 1;
        }
    }

    /// Returns whether a search from node 0 along the indexed arcs reaches all `nodes`.
    fn is_connected(&mut self, nodes: usize) -> bool {
        self.reached.clear();
        self.reached.resize(nodes, false);
        self.order.clear();
        self.reached[0] = true;
        self.order.push(NodeId::new(0));
        let mut next = 0;
        while let Some(&node) = self.order.get(next) {
            next += 1;
            for &neighbour in self.in_arcs.tails(node.index()) {
                if !std::mem::replace(&mut self.reached[neighbour.index()], true) {
                    self.order.push(neighbour);
                }
            }
        }
        self.order.len() == nodes
    }

    /// Writes Ax of the scores x to `product`, and returns the Rayleigh quotient λ and the
    /// residual ‖Ax − λx‖₂.
    fn multiply(&mut self) -> (f64, f64) {
        let scores = &self.result.scores;
        for (index, product) in self.product.iter_mut().enumerate() {
            *product = self.in_arcs.tails(index).iter().map(|tail| scores[tail.index()]).sum();
        }
        let quotient: f64 = scores
            .iter()
            .zip(&self.product)
            .map(|(score, product)| score * product)
            .sum();
        let squared_norm: f64 = scores.iter().map(|score| score * score).sum();
        let eigenvalue = quotient / squared_norm;
        let squared_residual: f64 = (scores.iter().zip(&self.product))
            .map(|(score, product)| (product - eigenvalue * score).powi(2))
            .sum();
        (eigenvalue, squared_residual.sqrt())
    }

    /// Replaces the scores x with (A + I)x / ‖(A + I)x‖₂, from Ax in `product`.
    fn step(&mut self) {
        for (product, score) in self.product.iter_mut().zip(&self.result.scores) {
            *product += score;
        }
        let norm = self.product.iter().map(|value| value * value).sum::<f64>().sqrt();
        for (score, product) in self.result.scores.iter_mut().zip(&self.product) {
            *score = product / norm;
        }
    }
}

/// The reason a graph has no eigenvector centrality, or the options of a solve are
/// invalid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EigenvectorError {
    /// The links are those of a digraph, whose adjacency matrix is not symmetric.
    Directed,
    /// The tolerance is negative or not a number.
    Tolerance { tolerance: f64 },
    /// The graph has no nodes.
    Empty,
    /// The graph is not connected, so its largest eigenvalue may have several
    /// eigenvectors.
    Disconnected,
}

impl Display for EigenvectorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directed => write!(
                formatter,
                "eigenvector centrality needs an undirected graph, and this is a digraph"
            ),
            Self::Tolerance { tolerance } => {
                write!(formatter, "the tolerance must not be negative, and {tolerance} is")
            }
            Self::Empty => write!(formatter, "the graph has no node, so it has no eigenvector centrality"),
            Self::Disconnected => write!(
                formatter,
                "the graph is not connected, so its eigenvector centrality is not unique"
            ),
        }
    }
}

impl Error for EigenvectorError {}
