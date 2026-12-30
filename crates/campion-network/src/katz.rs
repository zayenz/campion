//! Katz centrality by fixed-point iteration, with an affine residual certificate.
//!
//! [`solve`] takes the [`Links`] of a [`Graph`](campion_graph::Graph) or
//! [`Digraph`](campion_graph::Digraph) and returns each node's centrality with its
//! residual, which [`Links::check_katz`] recomputes from the input and the scores alone:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::katz;
//! use campion_network::pagerank::Links;
//!
//! // A path 0 -> 1 -> 2: node 1 gets β + αβ, and node 2 gets β + α(β + αβ).
//! let digraph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
//! let links = Links::from(&digraph);
//! let options = katz::Options { alpha: 0.5, ..katz::Options::default() };
//!
//! let found = katz::solve(links, &options)?;
//! assert!((found.scores[2] - 1.75).abs() <= found.error_bound.unwrap());
//! assert_eq!(links.check_katz(&options, &found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The measure
//!
//! The Katz centrality, unnormalised, is the vector x with x = αAᵀx + β1, where A is the
//! adjacency matrix, α ≥ 0 the attenuation and β the base score of every node. So
//! x\[v\] = α Σ x\[u\] + β over the arcs u → v: a node is central when central nodes link
//! to it. It exists and is unique when α ρ(A) < 1 for the spectral radius ρ(A), and then
//! it is β Σₖ (αAᵀ)ᵏ 1, which counts the walks into each node, attenuated by α per step.
//!
//! A counts links as [`pagerank`](crate::pagerank#the-model) does, by [`Links::arcs`]: a
//! digraph's edge is an arc from its source to its target, and a graph's edge an arc each
//! way. A\[u\]\[v\] is the number of arcs u → v, so parallel edges count once each, and a
//! self-loop adds one to its node's own entry, in a graph too. This is the matrix of
//! NetworkX's `katz_centrality` on the simple graph or digraph with each edge weighted by
//! its multiplicity.
//!
//! # The algorithm
//!
//! It starts from x = β1 and replaces x with T(x) = αAᵀx + β1. Each step pulls x along
//! the arcs into each node, in ascending order of tail, through the in-arc index that
//! PageRank uses, so the result is a function of the input. A step takes O(n + m) time.
//!
//! Before each step it computes the affine residual r = ‖x − T(x)‖∞. It stops when r is
//! at most [`tolerance`](Options::tolerance) times ‖x‖∞, and returns x, not T(x), so
//! that r is the residual of the returned scores. The iteration count is the number of
//! steps taken. A graph without arcs, or α = 0, returns β1 after zero steps, and an empty
//! graph an empty vector.
//!
//! If the residual is still above the tolerance after
//! [`max_iterations`](Options::max_iterations) steps, the solve returns
//! [`KatzError::NotConverged`], since α may be too large for the centrality to exist.
//!
//! # The convergence condition
//!
//! ‖Aᵀ‖∞ is the largest in-degree d, counted by arcs, so x − x* = αAᵀ(x − x*) + (x − T(x))
//! gives ‖x − x*‖∞ ≤ r/(1 − αd) when αd < 1. The iteration then converges from any start,
//! and [`Katz::error_bound`] is that bound. When αd ≥ 1 the iteration may still converge,
//! as long as αρ(A) < 1, but the solve knows no bound, and the error bound is `None`.
//!
//! [`Links::check_katz`] recomputes the residual by pushing each arc along
//! [`Links::arcs`], in another order than the solve, and confirms the error bound.
//! [`KatzWorkspace`] repeats a solve without allocating.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::pagerank::{InArcs, Links};

mod check;

pub use check::KatzViolation;

/// Finds the Katz centrality of `links` under `options`, or returns why there is none.
pub fn solve(links: Links<'_>, options: &Options) -> Result<Katz, KatzError> {
    let mut workspace = KatzWorkspace::new();
    workspace.solve(links, options)?;
    Ok(workspace.result)
}

/// The parameters of a solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// The attenuation α per arc, finite and non-negative. The default is 0.1, as in
    /// NetworkX.
    pub alpha: f64,
    /// The base score β of every node, finite. The default is 1.
    pub beta: f64,
    /// The solve stops when the residual is at most this times the largest score's
    /// magnitude. It must not be negative, and the default is 1e-12.
    pub tolerance: f64,
    /// The solve fails as unconverged after this many steps. The default is 1000.
    pub max_iterations: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            alpha: 0.1,
            beta: 1.0,
            tolerance: 1e-12,
            max_iterations: 1000,
        }
    }
}

/// The centrality of a solve and how close it is to the exact one.
#[derive(Debug, Clone, PartialEq)]
pub struct Katz {
    /// Each node's centrality, indexed by [`NodeId`](campion_graph::NodeId).
    pub scores: Vec<f64>,
    /// The number of steps taken.
    pub iterations: u64,
    /// The affine residual r = ‖x − (αAᵀx + β1)‖∞ of the scores x.
    pub residual: f64,
    /// r/(1 − αd) for the largest in-degree d, which bounds the largest distance of the
    /// scores from the exact ones, when αd < 1, and otherwise `None`.
    pub error_bound: Option<f64>,
}

/// An empty graph's result, which a fresh workspace holds.
impl Default for Katz {
    fn default() -> Self {
        Self {
            scores: Vec::new(),
            iterations: 0,
            residual: 0.0,
            error_bound: Some(0.0),
        }
    }
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved a graph, a solve of a graph with no more nodes and arcs allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct KatzWorkspace {
    in_arcs: InArcs,
    /// T(x) for the current scores x.
    next: Vec<f64>,
    result: Katz,
}

impl KatzWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `links` under `options`, as [`solve`] does, and returns the result, which
    /// replaces the previous one.
    pub fn solve(&mut self, links: Links<'_>, options: &Options) -> Result<&Katz, KatzError> {
        validate(options)?;
        let nodes = links.node_count() as usize;
        self.in_arcs.index(links);
        self.next.resize(nodes, 0.0);
        let scores = &mut self.result.scores;
        scores.clear();
        scores.resize(nodes, options.beta);

        let mut iterations = 0;
        loop {
            let residual = self.step(options);
            let largest = largest_magnitude(&self.result.scores);
            // Scores that overflowed have not converged, whatever their residual.
            if largest.is_finite() && residual <= options.tolerance * largest {
                let attenuation = attenuation(options.alpha, self.in_arcs.largest_in_degree());
                let result = &mut self.result;
                result.iterations = iterations;
                result.residual = residual;
                result.error_bound = (attenuation < 1.0).then_some(residual / (1.0 - attenuation));
                return Ok(&self.result);
            }
            if iterations == options.max_iterations {
                return Err(KatzError::NotConverged { iterations, residual });
            }
            std::mem::swap(&mut self.result.scores, &mut self.next);
            iterations += 1;
        }
    }

    /// Writes T(x) of the scores x to `next`, and returns the residual ‖x − T(x)‖∞.
    fn step(&mut self, options: &Options) -> f64 {
        let scores = &self.result.scores;
        let mut residual: f64 = 0.0;
        for (index, next) in self.next.iter_mut().enumerate() {
            let pulled: f64 = self.in_arcs.tails(index).iter().map(|tail| scores[tail.index()]).sum();
            *next = options.alpha * pulled + options.beta;
            residual = residual.max((scores[index] - *next).abs());
        }
        residual
    }
}

/// Returns ‖x‖∞ of the `scores` x, or 0 for no scores.
fn largest_magnitude(scores: &[f64]) -> f64 {
    scores.iter().fold(0.0, |largest: f64, score| largest.max(score.abs()))
}

/// Returns αd, the ∞-norm of αAᵀ for the largest in-degree d. The iteration converges
/// from any start when it is below one.
fn attenuation(alpha: f64, largest_in_degree: usize) -> f64 {
    alpha * largest_in_degree as f64
}

/// Confirms that `options` are valid.
pub(crate) fn validate(options: &Options) -> Result<(), KatzError> {
    let Options {
        alpha, beta, tolerance, ..
    } = *options;
    // Written so that NaN fails each test.
    let alpha_valid = alpha.is_finite() && alpha >= 0.0;
    if !alpha_valid {
        return Err(KatzError::Alpha { alpha });
    }
    if !beta.is_finite() {
        return Err(KatzError::Beta { beta });
    }
    let tolerance_valid = tolerance >= 0.0;
    if !tolerance_valid {
        return Err(KatzError::Tolerance { tolerance });
    }
    Ok(())
}

/// The reason the options of a solve are invalid, or the iteration did not converge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KatzError {
    /// α is negative or not finite.
    Alpha { alpha: f64 },
    /// β is not finite.
    Beta { beta: f64 },
    /// The tolerance is negative or not a number.
    Tolerance { tolerance: f64 },
    /// The residual was still above the tolerance after this many steps, the iteration
    /// limit. α may be at least 1/ρ(A), so that the centrality does not exist.
    NotConverged { iterations: u64, residual: f64 },
}

impl Display for KatzError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Alpha { alpha } => write!(formatter, "alpha must be finite and non-negative, not {alpha}"),
            Self::Beta { beta } => write!(formatter, "beta must be finite, not {beta}"),
            Self::Tolerance { tolerance } => {
                write!(formatter, "the tolerance must not be negative, and {tolerance} is")
            }
            Self::NotConverged { iterations, residual } => write!(
                formatter,
                "the Katz centrality did not converge in {iterations} steps, with residual {residual:e}; \
                 alpha may be at least the reciprocal of the largest eigenvalue"
            ),
        }
    }
}

impl Error for KatzError {}
