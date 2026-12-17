//! PageRank and personalised PageRank by power iteration, with a residual certificate.
//!
//! [`solve`] takes the [`Links`] of a [`Graph`] or [`Digraph`] and returns each node's
//! score, with the residual that bounds its distance from the exact scores, which
//! [`check`] recomputes from the input and the scores alone:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::pagerank::{self, PageRankOptions, check};
//!
//! // A cycle 0 -> 1 -> 2 -> 0 with a chord 0 -> 2, and a node 3 with no out-arc.
//! let digraph = Digraph::from_edges(4, &[0, 1, 2, 0, 2], &[1, 2, 0, 2, 3])?;
//! let options = PageRankOptions::default();
//!
//! let found = pagerank::solve((&digraph).into(), &options)?;
//! assert!(found.converged);
//! assert!((found.scores.iter().sum::<f64>() - 1.0).abs() <= found.error_bound);
//! assert_eq!(check((&digraph).into(), &options, &found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The model
//!
//! A random surfer follows an arc out of its node with probability α, and otherwise
//! jumps to a node drawn from the personalisation vector v, which is uniform unless
//! [`PageRankOptions::personalisation`] gives it. A node without out-arcs, a dangling
//! node, sends its score along the distribution that [`Dangling`] names. The scores are
//! the stationary distribution x* = αPᵀx* + (1−α)v, where P is the row-stochastic
//! transition matrix with those dangling rows. Plain PageRank has the uniform v, and
//! personalised PageRank any other.
//!
//! A [`Digraph`] counts each edge as an arc from its source to its target. A [`Graph`]
//! counts as the digraph with both directions of each edge, so its scores equal those of
//! that digraph. Every link counts, as in NetworkX's `pagerank` on a multigraph:
//!
//! - parallel edges count once each, so a node sends twice the share along a doubled
//!   edge;
//! - a self-loop is one arc from its node back to it, in a `Graph` too, so it adds one to
//!   the node's out-degree and returns that share to the node.
//!
//! [`Links::arcs`] lists the arcs this way.
//!
//! # The algorithm
//!
//! Power iteration, as Gleich surveys it (Fast parallel PageRank: a linear system
//! approach, 2004, <https://www.cs.purdue.edu/homes/dgleich/publications/gleich2004-parallel.pdf>).
//! It starts from the uniform vector and replaces x with T(x) = αPᵀx + (1−α)v. Each step
//! pulls: a node sums the shares x\[u\]/deg(u) over the tails u of its in-arcs, in
//! ascending order of u, and every other sum runs over the nodes in id order, so the
//! result is a function of the input. The solve first copies the tails into one buffer,
//! so that a step, which takes O(n + m) time, reads them in sequence.
//!
//! Before each step it computes the residual r = ‖x − T(x)‖₁. It stops when r is at most
//! n · [`tolerance`](PageRankOptions::tolerance), and returns x, not T(x), so that r is
//! the residual of the returned scores. It also stops after
//! [`max_iterations`](PageRankOptions::max_iterations) steps, and then returns x with its
//! residual, marked unconverged. The iteration count is the number of steps taken.
//!
//! # Certificates
//!
//! Pᵀ maps a vector to one of no larger 1-norm, so x − x* = αPᵀ(x − x*) + (x − T(x))
//! gives ‖x − x*‖₁ ≤ r/(1−α), whether or not x converged. [`PageRank::error_bound`] is
//! that bound. [`check`] recomputes r by pushing each arc's share from the input's edges,
//! in another order than the solve, and allows for the rounding of both computations.
//!
//! An empty graph gives an empty vector after zero iterations. [`PageRankWorkspace`]
//! repeats a solve without allocating.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{ArcId, Digraph, Graph, NodeId};

mod check;

pub use check::{PageRankViolation, check};

/// How far from one the personalisation vector's sum may be.
const SUM_TOLERANCE: f64 = 1e-9;

/// Finds the PageRank scores of `links` under `options`, or returns why the options are
/// invalid.
pub fn solve(links: Links<'_>, options: &PageRankOptions<'_>) -> Result<PageRank, PageRankError> {
    let mut workspace = PageRankWorkspace::new();
    workspace.solve(links, options)?;
    Ok(workspace.result)
}

/// The links that PageRank follows: those of a [`Digraph`], or of a [`Graph`] as the
/// digraph with both directions of each edge.
#[derive(Debug, Clone, Copy)]
pub enum Links<'a> {
    Undirected(&'a Graph),
    Directed(&'a Digraph),
}

impl<'a> From<&'a Graph> for Links<'a> {
    fn from(graph: &'a Graph) -> Self {
        Self::Undirected(graph)
    }
}

impl<'a> From<&'a Digraph> for Links<'a> {
    fn from(digraph: &'a Digraph) -> Self {
        Self::Directed(digraph)
    }
}

impl<'a> Links<'a> {
    /// Returns the number of nodes.
    pub fn node_count(self) -> u32 {
        match self {
            Self::Undirected(graph) => graph.node_count(),
            Self::Directed(digraph) => digraph.node_count(),
        }
    }

    /// Returns every arc as its tail and head, edge by edge: a digraph's edge as itself,
    /// a graph's edge in both directions, and a graph's self-loop once.
    pub fn arcs(self) -> impl Iterator<Item = [NodeId; 2]> + 'a {
        let (edges, both_ways) = match self {
            Self::Undirected(graph) => (graph.edges(), true),
            Self::Directed(digraph) => (digraph.edges(), false),
        };
        edges.iter().flat_map(move |&[tail, head]| {
            let reverse = (both_ways && tail != head).then_some([head, tail]);
            [Some([tail, head]), reverse].into_iter().flatten()
        })
    }

    /// Returns the number of arcs that leave `node`.
    fn out_degree(self, node: NodeId) -> u32 {
        let arcs = match self {
            Self::Undirected(graph) => graph.arcs(node),
            Self::Directed(digraph) => digraph.out_arcs(node),
        };
        arcs.iter().filter(|&&arc| self.is_counted(node, arc)).count() as u32
    }

    /// Returns the tail of each arc into `node`, in ascending order.
    fn in_neighbours(self, node: NodeId) -> impl Iterator<Item = NodeId> + 'a {
        let arcs = match self {
            Self::Undirected(graph) => graph.arcs(node),
            Self::Directed(digraph) => digraph.in_arcs(node),
        };
        // Each of these arcs leaves `node`, so its head is the tail of an arc into it.
        arcs.iter()
            .filter(move |&&arc| self.is_counted(node, arc))
            .map(move |&arc| self.head(arc))
    }

    fn head(self, arc: ArcId) -> NodeId {
        match self {
            Self::Undirected(graph) => graph.head(arc),
            Self::Directed(digraph) => digraph.head(arc),
        }
    }

    /// Returns whether `arc`, one of `node`'s, counts as an arc. A graph gives a node
    /// both arcs of its self-loop, which counts once, by its forward arc.
    fn is_counted(self, node: NodeId, arc: ArcId) -> bool {
        match self {
            Self::Undirected(graph) => arc.is_forward() || graph.head(arc) != node,
            Self::Directed(_) => true,
        }
    }
}

/// The parameters of a solve.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageRankOptions<'a> {
    /// The probability α of following an arc rather than jumping, strictly between 0
    /// and 1. The default is 0.85.
    pub alpha: f64,
    /// The personalisation vector v, one non-negative weight per node that sum to one,
    /// or `None` for the uniform vector, which is the default.
    /// Accepted weights are divided by their sum before iteration.
    pub personalisation: Option<&'a [f64]>,
    /// Where a dangling node sends its score. The default follows the personalisation
    /// vector, as NetworkX does.
    pub dangling: Dangling,
    /// The solve stops when the residual is at most this times the node count, as in
    /// NetworkX. It must not be negative, and the default is 1e-12.
    pub tolerance: f64,
    /// The solve stops unconverged after this many steps. The default is 1000.
    pub max_iterations: u64,
}

impl Default for PageRankOptions<'_> {
    fn default() -> Self {
        Self {
            alpha: 0.85,
            personalisation: None,
            dangling: Dangling::Personalisation,
            tolerance: 1e-12,
            max_iterations: 1000,
        }
    }
}

/// Where a node without out-arcs sends its score.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Dangling {
    /// Along the personalisation vector, which Gleich calls strongly preferential. This
    /// is what NetworkX's `pagerank` does when it is given no `dangling` weights.
    #[default]
    Personalisation,
    /// Uniformly over every node, which Gleich calls weakly preferential.
    Uniform,
}

/// The scores of a solve and how close they are to the exact ones.
#[derive(Debug, Clone, PartialEq)]
pub struct PageRank {
    /// Each node's score, indexed by [`NodeId`].
    pub scores: Vec<f64>,
    /// The number of power-iteration steps taken.
    pub iterations: u64,
    /// The residual r = ‖x − (αPᵀx + (1−α)v)‖₁ of the scores x.
    pub residual: f64,
    /// r/(1−α), which bounds the 1-norm distance of the scores from the exact ones.
    pub error_bound: f64,
    /// Whether the residual met the tolerance before the iteration limit.
    pub converged: bool,
}

/// An empty graph's result, which a fresh workspace holds.
impl Default for PageRank {
    fn default() -> Self {
        Self {
            scores: Vec::new(),
            iterations: 0,
            residual: 0.0,
            error_bound: 0.0,
            converged: true,
        }
    }
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved a graph, a solve of a graph with no more nodes and arcs allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct PageRankWorkspace {
    out_degrees: Vec<u32>,
    in_arcs: InArcs,
    /// Each node's score divided by its out-degree, or 0 for a dangling node.
    shares: Vec<f64>,
    /// T(x) for the current scores x.
    next: Vec<f64>,
    result: PageRank,
}

impl PageRankWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `links` under `options`, as [`solve`] does, and returns the result, which
    /// replaces the previous one.
    pub fn solve(&mut self, links: Links<'_>, options: &PageRankOptions<'_>) -> Result<&PageRank, PageRankError> {
        let sum = validate(links.node_count(), options)?;
        let nodes = links.node_count() as usize;
        let jumps = Jumps::new(nodes, options, sum);
        self.index_arcs(links);
        self.shares.resize(nodes, 0.0);
        self.next.resize(nodes, 0.0);
        let scores = &mut self.result.scores;
        scores.clear();
        scores.resize(nodes, 1.0 / nodes as f64);

        let threshold = options.tolerance * nodes as f64;
        let mut iterations = 0;
        loop {
            let residual = self.step(options.alpha, jumps);
            let converged = residual <= threshold;
            if converged || iterations == options.max_iterations {
                let result = &mut self.result;
                result.iterations = iterations;
                result.residual = residual;
                result.error_bound = residual / (1.0 - options.alpha);
                result.converged = converged;
                return Ok(&self.result);
            }
            std::mem::swap(&mut self.result.scores, &mut self.next);
            iterations += 1;
        }
    }

    /// Fills the out-degrees and the in-arcs' tails of `links`, so that each step reads
    /// them from contiguous buffers.
    fn index_arcs(&mut self, links: Links<'_>) {
        self.out_degrees.clear();
        self.out_degrees
            .extend((0..links.node_count()).map(|node| links.out_degree(NodeId::new(node))));
        self.in_arcs.index(links);
    }

    /// Writes T(x) of the scores x to `next`, and returns the residual ‖x − T(x)‖₁.
    fn step(&mut self, alpha: f64, jumps: Jumps<'_>) -> f64 {
        let scores = &self.result.scores;
        let mut dangling_mass = 0.0;
        for ((share, &score), &degree) in self.shares.iter_mut().zip(scores).zip(&self.out_degrees) {
            if degree == 0 {
                dangling_mass += score;
                *share = 0.0;
            } else {
                *share = score / f64::from(degree);
            }
        }
        let mut residual = 0.0;
        for (index, next) in self.next.iter_mut().enumerate() {
            let tails = self.in_arcs.tails(index);
            let pulled: f64 = tails.iter().map(|tail| self.shares[tail.index()]).sum();
            let followed = pulled + dangling_mass * jumps.dangling(index);
            *next = alpha * followed + (1.0 - alpha) * jumps.personalisation(index);
            residual += (scores[index] - *next).abs();
        }
        residual
    }
}

/// The tails of the arcs into each node of some [`Links`], in contiguous buffers that
/// a solve reuses, so that a step pulls along the arcs in sequence.
#[derive(Debug, Clone, Default)]
pub(crate) struct InArcs {
    /// The tails of the arcs into each node, in ascending order, node after node.
    tails: Vec<NodeId>,
    /// Where each node's tails start in `tails`, and then where the last one's end.
    starts: Vec<usize>,
}

impl InArcs {
    /// Replaces the arcs with those of `links`. Once the buffers have held a graph, this
    /// allocates nothing for a graph with no more nodes and arcs.
    pub(crate) fn index(&mut self, links: Links<'_>) {
        self.tails.clear();
        self.starts.clear();
        self.starts.push(0);
        for node in (0..links.node_count()).map(NodeId::new) {
            self.tails.extend(links.in_neighbours(node));
            self.starts.push(self.tails.len());
        }
    }

    /// Returns the tails of the arcs into the node at `index`, in ascending order.
    pub(crate) fn tails(&self, index: usize) -> &[NodeId] {
        &self.tails[self.starts[index]..self.starts[index + 1]]
    }

    /// Returns the largest number of arcs into one node, or 0 for a graph without nodes.
    pub(crate) fn largest_in_degree(&self) -> usize {
        self.starts.windows(2).map(|pair| pair[1] - pair[0]).max().unwrap_or(0)
    }

    /// Replaces `reversed` with the index of the reversed arcs, whose tails of node u are
    /// the heads of the arcs out of u in this index, in ascending order. It allocates as
    /// [`index`](Self::index) does.
    pub(crate) fn reverse_into(&self, reversed: &mut InArcs) {
        let nodes = self.starts.len().saturating_sub(1);
        // Count each node's out-arcs at its successor's start, turn the counts into each
        // node's start shifted one place up, and advance that start past each head placed,
        // which leaves every start where it belongs.
        reversed.starts.clear();
        reversed.starts.resize(nodes + 1, 0);
        for tail in &self.tails {
            reversed.starts[tail.index() + 1] += 1;
        }
        let mut start = 0;
        for slot in &mut reversed.starts[1..] {
            let count = *slot;
            *slot = start;
            start += count;
        }
        reversed.tails.clear();
        reversed.tails.resize(self.tails.len(), NodeId::new(0));
        for head in 0..nodes {
            for tail in self.tails(head) {
                let slot = &mut reversed.starts[tail.index() + 1];
                reversed.tails[*slot] = NodeId::new(head as u32);
                *slot += 1;
            }
        }
    }
}

/// The distributions that a jump and a dangling node's score follow.
#[derive(Debug, Clone, Copy)]
struct Jumps<'a> {
    personalisation: Option<&'a [f64]>,
    uniform: f64,
    sum: f64,
    dangling: Dangling,
}

impl<'a> Jumps<'a> {
    fn new(nodes: usize, options: &PageRankOptions<'a>, sum: f64) -> Self {
        Self {
            sum,
            personalisation: options.personalisation,
            uniform: 1.0 / nodes as f64,
            dangling: options.dangling,
        }
    }

    /// Returns v at `node`.
    fn personalisation(self, node: usize) -> f64 {
        self.personalisation
            .map_or(self.uniform, |weights| weights[node] / self.sum)
    }

    /// Returns the share of a dangling node's score that `node` receives.
    fn dangling(self, node: usize) -> f64 {
        match self.dangling {
            Dangling::Personalisation => self.personalisation(node),
            Dangling::Uniform => self.uniform,
        }
    }
}

/// Validates the options and returns the normalising sum for personalisation.
pub(crate) fn validate(nodes: u32, options: &PageRankOptions<'_>) -> Result<f64, PageRankError> {
    let alpha = options.alpha;
    // Written so that NaN fails each test.
    let alpha_in_range = alpha > 0.0 && alpha < 1.0;
    if !alpha_in_range {
        return Err(PageRankError::Alpha { alpha });
    }
    let tolerance = options.tolerance;
    let tolerance_valid = tolerance >= 0.0;
    if !tolerance_valid {
        return Err(PageRankError::Tolerance { tolerance });
    }
    let Some(weights) = options.personalisation else {
        return Ok(1.0);
    };
    if weights.len() != nodes as usize {
        return Err(PageRankError::PersonalisationLength {
            nodes,
            length: weights.len(),
        });
    }
    if let Some(index) = weights
        .iter()
        .position(|weight| !(weight.is_finite() && *weight >= 0.0))
    {
        return Err(PageRankError::PersonalisationWeight {
            node: NodeId::new(index as u32),
            weight: weights[index],
        });
    }
    let sum: f64 = weights.iter().sum();
    if nodes > 0 && (sum - 1.0).abs() > SUM_TOLERANCE {
        return Err(PageRankError::PersonalisationSum { sum });
    }
    Ok(sum)
}

/// The reason the options of a solve are invalid.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageRankError {
    /// α is not strictly between 0 and 1.
    Alpha { alpha: f64 },
    /// The tolerance is negative or not a number.
    Tolerance { tolerance: f64 },
    /// The personalisation vector does not have one weight per node.
    PersonalisationLength { nodes: u32, length: usize },
    /// This node's personalisation weight is negative or not finite.
    PersonalisationWeight { node: NodeId, weight: f64 },
    /// The personalisation weights sum to more than 1e-9 away from one.
    PersonalisationSum { sum: f64 },
}

impl Display for PageRankError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Alpha { alpha } => write!(formatter, "alpha must be strictly between 0 and 1, not {alpha}"),
            Self::Tolerance { tolerance } => {
                write!(formatter, "the tolerance must not be negative, and {tolerance} is")
            }
            Self::PersonalisationLength { nodes, length } => write!(
                formatter,
                "the personalisation vector has {length} weights for {nodes} nodes"
            ),
            Self::PersonalisationWeight { node, weight } => write!(
                formatter,
                "node {} has the personalisation weight {weight}, which is not a finite non-negative number",
                node.index()
            ),
            Self::PersonalisationSum { sum } => {
                write!(formatter, "the personalisation weights sum to {sum}, not one")
            }
        }
    }
}

impl Error for PageRankError {}
