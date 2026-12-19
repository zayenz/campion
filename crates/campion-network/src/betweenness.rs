//! Every node's and every edge's betweenness, by Brandes' algorithm, on a
//! [`Graph`](campion_graph::Graph) or a [`Digraph`](campion_graph::Digraph).
//!
//! [`solve`] takes a [`distance::Instance`](crate::distance::Instance), with or without
//! weights, and [`Options`], and returns the [`Betweenness`] of every node and
//! every edge, which [`Instance::check_betweenness`] recomputes by a slower route:
//!
//! ```
//! use campion_graph::{EdgeId, Graph, NodeId};
//! use campion_network::betweenness;
//! use campion_network::distance::Instance;
//!
//! // A path 0-1-2 with a second edge 1-2 and a self-loop at 2.
//! let graph = Graph::from_edges(3, &[0, 1, 2, 2], &[1, 2, 1, 2])?;
//!
//! let found = betweenness::solve(&Instance::undirected(&graph), &betweenness::Options::default())?;
//! // Node 1 lies on the one shortest path between 0 and 2.
//! assert_eq!(found.as_slice(), [0.0, 1.0, 0.0]);
//! // Edges 1 and 2 both carry their pair's value, and the self-loop none.
//! assert_eq!(found.edges(), [2.0, 2.0, 2.0, 0.0]);
//! assert_eq!(found.of_edge(EdgeId::new(3)), 0.0);
//! assert_eq!(found.maximum(), 1.0);
//! let options = betweenness::Options::default();
//! assert_eq!(Instance::undirected(&graph).check_betweenness(&found, &options), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The measures
//!
//! A shortest path is one of [the distance module](crate::distance#multigraphs): a
//! self-loop is never on one, and parallel edges count once without weights and by the
//! lightest with weights, so the shortest paths are those of the simple graph, as
//! NetworkX's `Graph` and `DiGraph` hold it. A weight that is not strictly positive and
//! finite is refused when the instance is made, as a
//! [`WeightError`](crate::distance::WeightError).
//!
//! The betweenness of node v is the sum, over ordered pairs of nodes s ≠ t, both other
//! than v, of σ(s, t | v) / σ(s, t), where σ(s, t) counts the shortest paths from s to t
//! and σ(s, t | v) those through v; a pair whose t s does not reach adds nothing. On a
//! [`Graph`](campion_graph::Graph) each unordered pair counts once, so the sum is halved.
//! The betweenness of an edge is the same sum, over every pair s ≠ t, of the share of
//! shortest paths that take it.
//!
//! Each input edge gets a value. Parallel edges between the same two nodes, in the same
//! direction for a digraph, stand for one edge of the simple graph, and each of them that
//! has the lightest length carries that edge's whole value, so they all show it rather
//! than share it out. A heavier parallel edge is on no shortest path and carries 0, and so
//! does a self-loop.
//!
//! # Normalisation
//!
//! [`Options`] follows NetworkX's `betweenness_centrality` and
//! `edge_betweenness_centrality`. By default the values are unnormalised, as above. With
//! `endpoints`, each path also counts towards its two ends: a node gains 1 for every
//! other node it reaches and every other node that reaches it, halved on a graph. With
//! `normalized`, the node values of a graph or a digraph are the sums over ordered pairs,
//! not halved, divided by N(N − 1), where N is n − 1, or n with `endpoints`, and the edge
//! values are the sums over ordered pairs divided by n(n − 1). A graph too small for a
//! pair, N or n below 2, keeps its values, which are all 0.
//!
//! # Path counts and exactness
//!
//! Path counts grow exponentially: a 35 × 35 grid has C(68, 34) ≈ 2.8 · 10¹⁹ shortest
//! paths from corner to corner, beyond `u64`. By default, [`Counting::Exact`], σ is a
//! checked `u128`, and a count beyond `u128::MAX` is [`BetweennessError::CountOverflow`].
//! [`Counting::Float`] counts σ in `f64` instead, which goes beyond 2¹²⁸ but rounds above
//! 2⁵³, and returns [`BetweennessError::NonFinite`] if a count or a value stops being
//! finite. Since σ(s, v) ≤ σ(s, w) when v precedes w on a shortest path, finite counts give
//! finite values.
//!
//! The values are `f64`, computed from the counts in a fixed order:
//! each source's dependencies are summed over successors in ascending id order, and the
//! sources run in ascending id order. Every term is positive, so relative errors add up
//! along a chain of dependencies. Each dependency δ(v) = Σ σ(v)/σ(w) · (1 + δ(w)) gains at
//! most d + 4 roundings over the largest error of its successors' δ(w), for d successors,
//! along at most n − 1 levels. With exact counts and n nodes, every node and edge value is
//! therefore within a relative (n + 3)² · 2⁻⁵³ of the exact rational value, normalised or
//! not, and a value whose exact value is 0 is 0. [`Counting::Float`] adds the rounding of
//! the counts themselves once they pass 2⁵³.
//!
//! An empty graph has empty results. [`BetweennessWorkspace`] repeats a solve without
//! allocating. The solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Brandes' algorithm (2001) searches from every source s in ascending id order, breadth
//! first or by Dijkstra's algorithm with weights. It orders the reached nodes by distance,
//! counts σ(s, w) forward along the steps that keep a path shortest, then accumulates each
//! node's dependency δ(v) backward, adding each step's share to its edges as it goes. It
//! uses the breadth-first queue directly on unweighted graphs, taking O(n(n + m))
//! time. With weights it sorts reached nodes after each Dijkstra search.
//! Both cases use O(n + m) space.
//!
//! # The check
//!
//! No small certificate proves a betweenness: the result does not show the shortest paths
//! it counts. [`Instance::check_betweenness`] instead recomputes every value from the
//! Floyd-Warshall distances of [`DistanceMatrix`](crate::brute_force::DistanceMatrix) and
//! shortest-path counts taken from them between every pair, which share nothing with
//! Brandes' searches, and compares the two within their rounding. A pass means that the two
//! computations agree. The check counts paths in a checked `u128`, and a count beyond it is
//! its own violation, distinct from a mismatch. It takes O(n³ + nm) time and O(n²) space,
//! so it suits small and medium graphs and tests. [`Betweenness::new`] builds a result
//! from elsewhere for it to compare.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, NodeId};

use crate::distance::{Instance, SearchWorkspace, Step};

mod check;

pub use check::BetweennessViolation;

/// Finds the betweenness of every node and every edge of `instance` under `options`.
pub fn solve(instance: &Instance<'_>, options: &Options) -> Result<Betweenness, BetweennessError> {
    let mut workspace = BetweennessWorkspace::new();
    workspace.solve(instance, options)?;
    Ok(workspace.betweenness)
}

/// How [`solve`] counts paths and scales its values.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Options {
    /// The type σ is counted in. The default is exact.
    pub counting: Counting,
    /// Whether to divide by the number of pairs, as [the module](self#normalisation)
    /// describes. The default is no.
    pub normalized: bool,
    /// Whether each path also counts towards its ends, for the node values only. The
    /// default is no.
    pub endpoints: bool,
}

/// The type shortest-path counts σ are kept in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Counting {
    /// Checked `u128`, exact or an overflow error.
    #[default]
    Exact,
    /// `f64`, rounded above 2⁵³, or an error once not finite.
    Float,
}

/// Each node's and each edge's betweenness.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Betweenness {
    /// The betweenness of node v at index v.
    by_node: Vec<f64>,
    /// The betweenness of edge e at index e.
    by_edge: Vec<f64>,
}

impl Betweenness {
    /// Creates a result from each node's and each edge's betweenness, indexed by id, such
    /// as a result from elsewhere for [`Instance::check_betweenness`] to compare.
    pub fn new(by_node: Vec<f64>, by_edge: Vec<f64>) -> Self {
        Self { by_node, by_edge }
    }

    /// Returns each node's betweenness, indexed by node id.
    pub fn as_slice(&self) -> &[f64] {
        &self.by_node
    }

    /// Returns the betweenness of `node`. Panics if it is not a node.
    pub fn of(&self, node: NodeId) -> f64 {
        self.by_node[node.index()]
    }

    /// Returns each edge's betweenness, indexed by edge id.
    pub fn edges(&self) -> &[f64] {
        &self.by_edge
    }

    /// Returns the betweenness of `edge`. Panics if it is not an edge.
    pub fn of_edge(&self, edge: EdgeId) -> f64 {
        self.by_edge[edge.index()]
    }

    /// Returns the largest node betweenness, or 0 for a graph without nodes.
    pub fn maximum(&self) -> f64 {
        self.by_node.iter().copied().fold(0.0, f64::max)
    }
}

/// The reason [`solve`] could not find the betweenness.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BetweennessError {
    /// A shortest-path count exceeds `u128::MAX`, under [`Counting::Exact`].
    CountOverflow,
    /// A shortest-path count or a value is not finite, under [`Counting::Float`].
    NonFinite,
}

impl Display for BetweennessError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CountOverflow => write!(formatter, "a shortest-path count does not fit in 128 bits"),
            Self::NonFinite => write!(formatter, "a shortest-path count or a betweenness is not a finite f64"),
        }
    }
}

impl Error for BetweennessError {}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance of the same kind, graph or
/// digraph, unweighted or weighted, with no more nodes and no more edges, under the same
/// counting, allocates nothing. A result replaces the one before it, and after an error
/// the workspace holds no meaningful result.
#[derive(Debug, Clone, Default)]
pub struct BetweennessWorkspace {
    paths: SourcePaths,
    exact_counts: Vec<u128>,
    float_counts: Vec<f64>,
    betweenness: Betweenness,
}

impl BetweennessWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance` under `options`, as [`solve`] does, and returns the result,
    /// which replaces the previous one.
    pub fn solve(&mut self, instance: &Instance<'_>, options: &Options) -> Result<&Betweenness, BetweennessError> {
        let Betweenness { by_node, by_edge } = &mut self.betweenness;
        by_node.clear();
        by_node.resize(instance.node_count() as usize, 0.0);
        by_edge.clear();
        by_edge.resize(instance.edge_count() as usize, 0.0);

        for source in (0..instance.node_count()).map(NodeId::new) {
            let (paths, endpoints, found) = (&mut self.paths, options.endpoints, &mut self.betweenness);
            match options.counting {
                Counting::Exact => paths.add_shares_from(instance, source, endpoints, &mut self.exact_counts, found)?,
                Counting::Float => paths.add_shares_from(instance, source, endpoints, &mut self.float_counts, found)?,
            }
        }

        self.rescale(instance, options);
        let mut values = self.betweenness.by_node.iter().chain(&self.betweenness.by_edge);
        if !values.all(|value| value.is_finite()) {
            return Err(BetweennessError::NonFinite);
        }
        Ok(&self.betweenness)
    }

    /// Scales the sums over ordered pairs as NetworkX does, as
    /// [the module](self#normalisation) describes.
    fn rescale(&mut self, instance: &Instance<'_>, options: &Options) {
        let nodes = f64::from(instance.node_count());
        let per_pair = |pairs_of: f64| {
            if pairs_of >= 2.0 {
                1.0 / (pairs_of * (pairs_of - 1.0))
            } else {
                1.0
            }
        };
        let unordered = if instance.is_directed() { 1.0 } else { 0.5 };
        let (node_scale, edge_scale) = if options.normalized {
            let node_pairs_of = if options.endpoints { nodes } else { nodes - 1.0 };
            (per_pair(node_pairs_of), per_pair(nodes))
        } else {
            (unordered, unordered)
        };
        let Betweenness { by_node, by_edge } = &mut self.betweenness;
        by_node.iter_mut().for_each(|value| *value *= node_scale);
        by_edge.iter_mut().for_each(|value| *value *= edge_scale);
    }
}

/// A shortest-path count σ, exact or floating, that refuses to leave its range.
trait PathCount: Copy {
    const ZERO: Self;
    const ONE: Self;

    /// Returns the sum, or the error that its type reports outside its range.
    fn plus(self, other: Self) -> Result<Self, BetweennessError>;

    /// Returns the nearest `f64`.
    fn to_f64(self) -> f64;
}

impl PathCount for u128 {
    const ZERO: Self = 0;
    const ONE: Self = 1;

    fn plus(self, other: Self) -> Result<Self, BetweennessError> {
        self.checked_add(other).ok_or(BetweennessError::CountOverflow)
    }

    fn to_f64(self) -> f64 {
        self as f64
    }
}

impl PathCount for f64 {
    const ZERO: Self = 0.0;
    const ONE: Self = 1.0;

    fn plus(self, other: Self) -> Result<Self, BetweennessError> {
        Some(self + other)
            .filter(|sum| sum.is_finite())
            .ok_or(BetweennessError::NonFinite)
    }

    fn to_f64(self) -> f64 {
        self
    }
}

/// The buffers of the shortest paths from one source, reused between sources.
#[derive(Debug, Clone, Default)]
struct SourcePaths {
    search: SearchWorkspace,
    /// The nodes the last search reached, by non-decreasing distance.
    order: Vec<NodeId>,
    /// Each node's dependency δ(v) on the last source.
    dependencies: Vec<f64>,
}

impl SourcePaths {
    /// Adds the shares of the shortest paths from `source` to `betweenness`, before
    /// scaling, counting them in `counts`.
    fn add_shares_from<C: PathCount>(
        &mut self,
        instance: &Instance<'_>,
        source: NodeId,
        endpoints: bool,
        counts: &mut Vec<C>,
        betweenness: &mut Betweenness,
    ) -> Result<(), BetweennessError> {
        self.search.search(instance, source);
        self.order_by_distance(instance.node_count());
        self.count_paths(instance, source, counts)?;
        self.accumulate_dependencies(instance, source, endpoints, counts, betweenness);
        Ok(())
    }

    /// Puts the nodes the last search reached in [`order`](Self::order).
    fn order_by_distance(&mut self, nodes: u32) {
        let search = &self.search;
        self.order.clear();
        if !search.breadth_first_order().is_empty() {
            self.order.extend_from_slice(search.breadth_first_order());
            return;
        }
        self.order.extend(
            (0..nodes)
                .map(NodeId::new)
                .filter(|&node| search.distance(node).is_some()),
        );
        self.order.sort_unstable_by_key(|&node| (search.distance(node), node));
    }

    /// Counts σ(source, w) for every node w, forward in distance order.
    fn count_paths<C: PathCount>(
        &self,
        instance: &Instance<'_>,
        source: NodeId,
        counts: &mut Vec<C>,
    ) -> Result<(), BetweennessError> {
        counts.clear();
        counts.resize(instance.node_count() as usize, C::ZERO);
        counts[source.index()] = C::ONE;
        for &node in &self.order {
            let count = counts[node.index()];
            for step in self.shortest_steps_from(instance, node) {
                counts[step.to.index()] = counts[step.to.index()].plus(count)?;
            }
        }
        Ok(())
    }

    /// Accumulates each node's dependency backward in distance order, and adds it, and
    /// each shortest step's share, to `betweenness`.
    fn accumulate_dependencies<C: PathCount>(
        &mut self,
        instance: &Instance<'_>,
        source: NodeId,
        endpoints: bool,
        counts: &[C],
        betweenness: &mut Betweenness,
    ) {
        self.dependencies.clear();
        self.dependencies.resize(instance.node_count() as usize, 0.0);
        for &node in self.order.iter().rev() {
            let count = counts[node.index()].to_f64();
            let mut dependency = 0.0;
            for step in self.shortest_steps_from(instance, node) {
                let successor = step.to.index();
                let share = count / counts[successor].to_f64() * (1.0 + self.dependencies[successor]);
                dependency += share;
                let lightest = step
                    .edges
                    .iter()
                    .filter(|&&edge| instance.edge_length(edge) == step.length);
                for edge in lightest {
                    betweenness.by_edge[edge.index()] += share;
                }
            }
            self.dependencies[node.index()] = dependency;
            if node != source {
                betweenness.by_node[node.index()] += dependency + if endpoints { 1.0 } else { 0.0 };
            }
        }
        if endpoints {
            betweenness.by_node[source.index()] += (self.order.len() - 1) as f64;
        }
    }

    /// Returns the steps from `node`, a node the last search reached, that keep a path
    /// from the source shortest.
    fn shortest_steps_from<'i>(&self, instance: &'i Instance<'_>, node: NodeId) -> impl Iterator<Item = Step<'i>> {
        let distance = self.search.distance(node).expect("the node was reached");
        // Distances and lengths are below 2⁶² by the range rule, so the sum fits.
        (instance.steps_from(node)).filter(move |step| self.search.distance(step.to) == Some(distance + step.length))
    }
}
