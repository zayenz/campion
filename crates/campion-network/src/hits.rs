//! HITS hubs and authorities by power iteration on AᵀA, with the residuals of both
//! eigen-equations.
//!
//! [`solve`] takes the [`Links`] of a [`Graph`](campion_graph::Graph) or
//! [`Digraph`](campion_graph::Digraph) and returns each node's hub and authority score,
//! their common eigenvalue and the residual of each, which [`Links::check_hits`]
//! recomputes from the input and the scores alone:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::hits;
//! use campion_network::pagerank::Links;
//!
//! // Nodes 0 and 1 both link to 2 and 3, and node 1 also to 4.
//! let digraph = Digraph::from_edges(5, &[0, 0, 1, 1, 1], &[2, 3, 2, 3, 4])?;
//!
//! let links = Links::from(&digraph);
//!
//! let found = hits::solve(links, &hits::Options::default())?;
//! assert!(found.hubs[1] > found.hubs[0] && found.authorities[2] > found.authorities[4]);
//! assert!((found.authorities.iter().sum::<f64>() - 1.0).abs() < 1e-12);
//! assert_eq!(links.check_hits(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The measure
//!
//! Kleinberg's hubs and authorities (Authoritative sources in a hyperlinked environment,
//! Journal of the ACM 46, 1999) reinforce each other: a node is a good authority when good
//! hubs link to it, and a good hub when it links to good authorities. For the adjacency
//! matrix A, the authorities a are the principal eigenvector of AᵀA and the hubs h that of
//! AAᵀ, for their common largest eigenvalue λ, the square of A's largest singular value,
//! so that h ∝ Aa and a ∝ Aᵀh. Each is non-negative and normalised to sum 1, as NetworkX's
//! `hits` does.
//!
//! A counts links as [`pagerank`](crate::pagerank#the-model) does, by [`Links::arcs`]: a
//! digraph's edge is an arc from its source to its target, and a graph's edge an arc each
//! way. A\[u\]\[v\] is the number of arcs u → v, so parallel edges count once each, and a
//! self-loop adds one to its node's own entry, in a graph too. This is the matrix of
//! NetworkX's `hits` on the simple graph or digraph with each edge weighted by its
//! multiplicity. On a graph A is symmetric, so the hubs equal the authorities.
//!
//! # Uniqueness
//!
//! The vectors are unique only when λ is a simple eigenvalue. AᵀA is block diagonal: two
//! authorities share a block when a chain of authorities joins them in which each two
//! consecutive ones have an in-arc from the same hub. By the Perron-Frobenius theorem each block's largest eigenvalue is
//! simple, with a positive eigenvector, so λ is simple exactly when one block's largest
//! eigenvalue exceeds all the others'. The authorities are then that block's eigenvector,
//! and zero elsewhere.
//!
//! The policy follows from this. A graph whose two largest block eigenvalues are tied,
//! within their residuals and 1e-9 λ for rounding, is [`HitsError::NotUnique`], since any
//! mix of the tied blocks' eigenvectors would do. Every connected bipartite graph is such
//! a graph: its two sides form two blocks with the same eigenvalue, as on a star. A graph
//! with nodes but no arcs is [`HitsError::NoArcs`], since every vector is then an
//! eigenvector of λ = 0. An empty graph gives empty vectors after zero iterations.
//!
//! # The algorithm
//!
//! It finds the blocks first, by a search that alternates between authorities and the
//! hubs that link to them, and then runs power iteration on every block at once. It starts
//! from the vector of ones on every node with an in-arc, and replaces each block's part x
//! of a with AᵀAx / ‖AᵀAx‖₂, computed as Aᵀ(Ax). Every iterate is positive on the blocks,
//! because each diagonal entry of AᵀA is positive there, which also keeps the iteration
//! from oscillating. Each product pulls along the arcs of a node in ascending order of
//! the other end, through the in-arc index that PageRank uses and its reverse, and every
//! other sum runs over the nodes in id order, so the result is a function of the input. A
//! step takes O(n + m) time.
//!
//! Before each step it takes every block's Rayleigh quotient λ = xᵀAᵀAx / xᵀx and its
//! residual ‖AᵀAx − λx‖₂ / ‖x‖₂, which bounds the distance from λ to an eigenvalue of the
//! block. It stops when every block's residual is at most
//! [`tolerance`](Options::tolerance) times its λ, applies the policy, and returns the
//! principal block's vector with h = Aa, each normalised to sum 1. If a residual is still
//! above the tolerance after [`max_iterations`](Options::max_iterations) steps, the
//! solve returns [`HitsError::NotConverged`]. The iteration count is the number of steps
//! taken.
//!
//! # Certificates
//!
//! The result reports ‖AᵀAa − λa‖₂ and ‖AAᵀh − λh‖₂ for the returned vectors and the
//! principal block's λ. They bound the error only together with the gap below λ, which
//! the solve does not know, so the result claims no distance from the exact vectors.
//! [`Links::check_hits`] recomputes both residuals by pushing each arc along
//! [`Links::arcs`], in another order than the solve. [`HitsWorkspace`] repeats a solve
//! without allocating.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use crate::pagerank::{InArcs, Links};

mod check;

pub use check::{HitsViolation, Side};

/// How close, relative to λ and beyond their residuals, the largest eigenvalues of two
/// blocks may be before they count as tied. It is far above the rounding of the Rayleigh
/// quotients, so blocks with the same exact eigenvalue are never told apart.
const TIE: f64 = 1e-9;

/// Finds the hubs and authorities of `links` under `options`, or returns why they are not
/// unique or the iteration did not converge.
pub fn solve(links: Links<'_>, options: &Options) -> Result<Hits, HitsError> {
    let mut workspace = HitsWorkspace::new();
    workspace.solve(links, options)?;
    Ok(workspace.result)
}

/// The parameters of a solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// The solve stops when every block's residual is at most this times its eigenvalue.
    /// It must not be negative, and the default is 1e-12.
    pub tolerance: f64,
    /// The solve fails as unconverged after this many steps. The default is 10,000.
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

/// The hubs and authorities of a solve, their eigenvalue and their residuals.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Hits {
    /// Each node's hub score h, indexed by [`NodeId`]: non-negative, summing to 1 up to
    /// rounding.
    pub hubs: Vec<f64>,
    /// Each node's authority score a, indexed by [`NodeId`]: non-negative, summing to 1 up
    /// to rounding.
    pub authorities: Vec<f64>,
    /// The Rayleigh quotient λ = aᵀAᵀAa / aᵀa of the authorities, the largest eigenvalue of
    /// both AᵀA and AAᵀ.
    pub eigenvalue: f64,
    /// The residual ‖AAᵀh − λh‖₂ of the hubs.
    pub hub_residual: f64,
    /// The residual ‖AᵀAa − λa‖₂ of the authorities.
    pub authority_residual: f64,
    /// The number of power-iteration steps taken.
    pub iterations: u64,
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved a graph, a solve of a graph with no more nodes and arcs allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct HitsWorkspace {
    in_arcs: InArcs,
    /// The reverse of `in_arcs`: its tails of node u are the heads of the arcs out of u.
    out_arcs: InArcs,
    /// The block of each node's authority score, or `None` for a node without in-arcs.
    block_of: Vec<Option<u32>>,
    /// The sums of each block for the current authorities.
    blocks: Vec<Block>,
    /// Whether the block search has reached each node as a hub.
    hub_reached: Vec<bool>,
    /// The authorities that the block search has reached and not yet expanded.
    pending: Vec<NodeId>,
    /// AᵀA times the authorities, and then Aᵀ times the hubs.
    next_authorities: Vec<f64>,
    /// AAᵀ times the hubs.
    next_hubs: Vec<f64>,
    result: Hits,
}

/// The sums over one block of AᵀA for its part x of the authorities and y = AᵀAx.
#[derive(Debug, Clone, Copy, Default)]
struct Block {
    /// xᵀx.
    squared_norm: f64,
    /// xᵀy, the numerator of the Rayleigh quotient.
    rayleigh_numerator: f64,
    /// yᵀy.
    squared_product_norm: f64,
    /// ‖y − λx‖₂² for the Rayleigh quotient λ.
    squared_residual: f64,
}

impl Block {
    /// Returns the Rayleigh quotient λ = xᵀy / xᵀx.
    fn eigenvalue(&self) -> f64 {
        self.rayleigh_numerator / self.squared_norm
    }

    /// Returns ‖y − λx‖₂ / ‖x‖₂, which bounds the distance from λ to an eigenvalue of the
    /// block.
    fn residual(&self) -> f64 {
        (self.squared_residual / self.squared_norm).sqrt()
    }

    fn is_converged(&self, tolerance: f64) -> bool {
        self.residual() <= tolerance * self.eigenvalue()
    }
}

impl HitsWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `links` under `options`, as [`solve`] does, and returns the result, which
    /// replaces the previous one.
    pub fn solve(&mut self, links: Links<'_>, options: &Options) -> Result<&Hits, HitsError> {
        let tolerance = options.tolerance;
        // Written so that NaN fails it.
        let tolerance_valid = tolerance >= 0.0;
        if !tolerance_valid {
            return Err(HitsError::Tolerance { tolerance });
        }
        let nodes = links.node_count() as usize;
        if nodes == 0 {
            let result = &mut self.result;
            result.hubs.clear();
            result.authorities.clear();
            result.eigenvalue = 0.0;
            result.hub_residual = 0.0;
            result.authority_residual = 0.0;
            result.iterations = 0;
            return Ok(&self.result);
        }
        self.in_arcs.index(links);
        self.in_arcs.reverse_into(&mut self.out_arcs);
        self.find_blocks(nodes);
        if self.blocks.is_empty() {
            return Err(HitsError::NoArcs);
        }

        let iterations = self.iterate(options)?;
        let principal = self.principal_block()?;
        self.finish(principal, iterations);
        Ok(&self.result)
    }

    /// Labels each node with an in-arc with its block of AᵀA, numbered in the order of
    /// their lowest node, and gives each block empty sums.
    fn find_blocks(&mut self, nodes: usize) {
        self.block_of.clear();
        self.block_of.resize(nodes, None);
        self.hub_reached.clear();
        self.hub_reached.resize(nodes, false);
        self.blocks.clear();
        for start in 0..nodes {
            if self.block_of[start].is_some() || self.in_arcs.tails(start).is_empty() {
                continue;
            }
            let block = Some(self.blocks.len() as u32);
            self.blocks.push(Block::default());
            self.block_of[start] = block;
            self.pending.push(NodeId::new(start as u32));
            while let Some(authority) = self.pending.pop() {
                for &hub in self.in_arcs.tails(authority.index()) {
                    if std::mem::replace(&mut self.hub_reached[hub.index()], true) {
                        continue;
                    }
                    for &linked in self.out_arcs.tails(hub.index()) {
                        if self.block_of[linked.index()].is_none() {
                            self.block_of[linked.index()] = block;
                            self.pending.push(linked);
                        }
                    }
                }
            }
        }
    }

    /// Runs power iteration on every block from the vector of ones until every block
    /// converges, and returns the number of steps taken.
    fn iterate(&mut self, options: &Options) -> Result<u64, HitsError> {
        let nodes = self.block_of.len();
        let authorities = &mut self.result.authorities;
        authorities.clear();
        authorities.extend(
            self.block_of
                .iter()
                .map(|block| if block.is_some() { 1.0 } else { 0.0 }),
        );
        self.result.hubs.resize(nodes, 0.0);
        self.next_authorities.resize(nodes, 0.0);
        self.next_hubs.resize(nodes, 0.0);

        let mut iterations = 0;
        loop {
            self.multiply();
            if self.blocks.iter().all(|block| block.is_converged(options.tolerance)) {
                return Ok(iterations);
            }
            if iterations == options.max_iterations {
                let residual = self.blocks.iter().map(Block::residual).fold(0.0, f64::max);
                return Err(HitsError::NotConverged { iterations, residual });
            }
            self.step();
            iterations += 1;
        }
    }

    /// Writes AᵀA times the authorities to `next_authorities`, by way of the hubs, and
    /// each block's sums.
    fn multiply(&mut self) {
        let authorities = &self.result.authorities;
        pull(&self.out_arcs, authorities, &mut self.result.hubs);
        pull(&self.in_arcs, &self.result.hubs, &mut self.next_authorities);
        self.blocks.fill(Block::default());
        let in_blocks = || {
            (self.block_of.iter().zip(authorities.iter().zip(&self.next_authorities)))
                .filter_map(|(block, pair)| block.map(|block| (block as usize, pair)))
        };
        for (block, (&score, &product)) in in_blocks() {
            let sums = &mut self.blocks[block];
            sums.squared_norm += score * score;
            sums.rayleigh_numerator += score * product;
            sums.squared_product_norm += product * product;
        }
        for (block, (&score, &product)) in in_blocks() {
            let eigenvalue = self.blocks[block].eigenvalue();
            self.blocks[block].squared_residual += (product - eigenvalue * score).powi(2);
        }
    }

    /// Replaces each block's part x of the authorities with AᵀAx / ‖AᵀAx‖₂, from
    /// `next_authorities`.
    fn step(&mut self) {
        let in_blocks = self.block_of.iter().zip(&self.next_authorities);
        for (score, (block, product)) in self.result.authorities.iter_mut().zip(in_blocks) {
            if let Some(block) = block {
                *score = product / self.blocks[*block as usize].squared_product_norm.sqrt();
            }
        }
    }

    /// Returns the block with the largest eigenvalue, or [`HitsError::NotUnique`] if
    /// another block's ties with it.
    fn principal_block(&self) -> Result<usize, HitsError> {
        let blocks = &self.blocks;
        let principal = (0..blocks.len())
            .max_by(|&first, &second| blocks[first].eigenvalue().total_cmp(&blocks[second].eigenvalue()))
            .expect("the graph has an arc");
        let top = blocks[principal];
        let is_tied = |other: &Block| {
            top.eigenvalue() - other.eigenvalue() <= top.residual() + other.residual() + TIE * top.eigenvalue()
        };
        let tied = (blocks.iter().enumerate()).any(|(block, other)| block != principal && is_tied(other));
        if tied { Err(HitsError::NotUnique) } else { Ok(principal) }
    }

    /// Keeps the `principal` block's authorities, derives the hubs, normalises both to sum
    /// 1 and records their residuals.
    fn finish(&mut self, principal: usize, iterations: u64) {
        let eigenvalue = self.blocks[principal].eigenvalue();
        let principal = Some(principal as u32);
        let result = &mut self.result;
        for (score, block) in result.authorities.iter_mut().zip(&self.block_of) {
            if *block != principal {
                *score = 0.0;
            }
        }
        normalise_sum(&mut result.authorities);
        pull(&self.out_arcs, &result.authorities, &mut result.hubs);
        pull(&self.in_arcs, &result.hubs, &mut self.next_authorities);
        result.authority_residual = residual(&self.next_authorities, &result.authorities, eigenvalue);

        normalise_sum(&mut result.hubs);
        pull(&self.in_arcs, &result.hubs, &mut self.next_authorities);
        pull(&self.out_arcs, &self.next_authorities, &mut self.next_hubs);
        result.hub_residual = residual(&self.next_hubs, &result.hubs, eigenvalue);
        result.eigenvalue = eigenvalue;
        result.iterations = iterations;
    }
}

/// Writes to each node of `into` the sum of `from` over the tails of its arcs in `index`,
/// in ascending order: Aᵀx through the in-arc index, and Ax through its reverse.
fn pull(index: &InArcs, from: &[f64], into: &mut [f64]) {
    for (node, value) in into.iter_mut().enumerate() {
        // A fold from +0.0, since an empty `sum` of floats is -0.0.
        *value = (index.tails(node).iter()).fold(0.0, |sum, tail| sum + from[tail.index()]);
    }
}

fn normalise_sum(scores: &mut [f64]) {
    let sum: f64 = scores.iter().sum();
    scores.iter_mut().for_each(|score| *score /= sum);
}

/// Returns ‖y − λx‖₂ for the `product` y, the `vector` x and the `eigenvalue` λ.
fn residual(product: &[f64], vector: &[f64], eigenvalue: f64) -> f64 {
    (product.iter().zip(vector))
        .map(|(product, score)| (product - eigenvalue * score).powi(2))
        .sum::<f64>()
        .sqrt()
}

/// The reason a graph has no unique hubs and authorities, the options of a solve are
/// invalid, or the iteration did not converge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitsError {
    /// The tolerance is negative or not a number.
    Tolerance { tolerance: f64 },
    /// The graph has nodes but no arcs, so every vector is an eigenvector of AᵀA.
    NoArcs,
    /// The largest eigenvalue of AᵀA is not simple, or too close to tell, so the hubs and
    /// authorities are not unique.
    NotUnique,
    /// Some block's residual was still above the tolerance after this many steps, the
    /// iteration limit, and this was the largest one.
    NotConverged { iterations: u64, residual: f64 },
}

impl Display for HitsError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Tolerance { tolerance } => {
                write!(formatter, "the tolerance must not be negative, and {tolerance} is")
            }
            Self::NoArcs => write!(
                formatter,
                "the graph has no arc, so its hubs and authorities are not unique"
            ),
            Self::NotUnique => write!(
                formatter,
                "the largest eigenvalue of AᵀA is not simple, so the hubs and authorities are not unique"
            ),
            Self::NotConverged { iterations, residual } => write!(
                formatter,
                "the hubs and authorities did not converge in {iterations} steps, with residual {residual:e}"
            ),
        }
    }
}

impl Error for HitsError {}
