//! The oracles that tests compare the measures with, written from the definitions. The
//! public closeness and betweenness checks,
//! [`Instance::check_closeness`](crate::distance::Instance::check_closeness) and
//! [`Instance::check_betweenness`](crate::distance::Instance::check_betweenness), also
//! recompute their values from [`DistanceMatrix`].
//!
//! [`DistanceMatrix::of`] finds every distance at once, by the Floyd-Warshall algorithm:
//!
//! ```
//! use campion_graph::{Graph, NodeId, Ratio};
//! use campion_network::brute_force::DistanceMatrix;
//! use campion_network::distance::Instance;
//!
//! // A triangle with a pendant node 3 on node 2, and a self-loop on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2, 0], &[1, 2, 0, 3, 0])?;
//! let matrix = DistanceMatrix::of(&Instance::undirected(&graph));
//! assert_eq!(matrix.distance(NodeId::new(0), NodeId::new(3)), Some(2));
//! assert_eq!(matrix.diameter(), Ok(2));
//! assert_eq!(matrix.eccentricities(), Ok(vec![2, 2, 1, 2]));
//! assert_eq!(matrix.closeness()[2], Ratio::from_integer(1));
//! assert_eq!(matrix.harmonic_closeness().unwrap()[0], Ratio::new(5, 2).unwrap());
//!
//! // With weights, the way round the triangle is shorter than its heavy edge 1-2.
//! let weights = [1, 5, 1, 2, 1];
//! let matrix = DistanceMatrix::of(&Instance::weighted_undirected(&graph, &weights)?);
//! assert_eq!(matrix.distance(NodeId::new(1), NodeId::new(3)), Some(4));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It shares nothing with the searches but the [instance](crate::distance): it walks the
//! input's edges rather than the simple graph, ignores self-loops, takes the lightest of
//! parallel edges, and gives each edge length 1 without weights. It takes O(n³) time
//! and O(n²) space, so it serves small graphs only.
//!
//! [`betweenness`] finds every node's and every edge's betweenness as exact rationals, by
//! enumerating every simple path between every pair of nodes and keeping the shortest:
//!
//! ```
//! use campion_graph::{Graph, Ratio};
//! use campion_network::brute_force;
//! use campion_network::distance::Instance;
//!
//! // A four-cycle: two shortest paths join opposite corners, one through each other node.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
//! let exact = brute_force::betweenness(&Instance::undirected(&graph)).unwrap();
//!
//! assert_eq!(exact.nodes, vec![Ratio::new(1, 2).unwrap(); 4]);
//! assert_eq!(exact.edges, vec![Ratio::from_integer(2); 4]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It shares nothing with Brandes' algorithm but the instance: it builds the lightest
//! length between each ordered pair of nodes from the input's edges, as
//! [`DistanceMatrix::of`] does, and gives each input edge the value of its pair as
//! [`betweenness`](crate::betweenness#the-measures) does. Its values are unnormalised. The
//! number of simple paths grows exponentially, so it serves graphs of a few nodes only.
//!
//! [`pagerank`] solves the PageRank system (I − αPᵀ)x = (1−α)v directly, by Gaussian
//! elimination with partial pivoting, rather than by iterating:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::brute_force;
//! use campion_network::pagerank;
//!
//! // Node 0 links to node 1, which links to itself.
//! let digraph = Digraph::from_edges(2, &[0, 1], &[1, 1])?;
//! let scores = brute_force::pagerank((&digraph).into(), &pagerank::Options::default())?;
//!
//! assert!((scores[0] - 0.075).abs() < 1e-12 && (scores[1] - 0.925).abs() < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It builds P from [`Links::arcs`], counts links as
//! [`pagerank`](crate::pagerank#the-model) does, and takes O(n³) time and O(n²) space.
//!
//! [`eigenvector`] finds the eigenvector centrality as the eigenvector of the largest
//! eigenvalue of the dense adjacency matrix, by the cyclic Jacobi eigenvalue algorithm,
//! rather than by iterating, and [`eigenvector_residual`] recomputes ‖Ax − λx‖₂ from the
//! definition:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::brute_force;
//!
//! // A path 0-1-2, whose largest eigenvalue is √2 with eigenvector (1, √2, 1) / 2.
//! let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let pair = brute_force::eigenvector((&graph).into())?;
//!
//! assert!((pair.eigenvalue - 2_f64.sqrt()).abs() < 1e-12);
//! assert!((pair.vector[1] - 0.5_f64.sqrt()).abs() < 1e-12);
//! assert!(brute_force::eigenvector_residual((&graph).into(), &pair.vector, pair.eigenvalue) < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Both build A from [`Links::arcs`], counting links as
//! [`eigenvector`](crate::eigenvector#the-measure) does. The Jacobi algorithm takes
//! O(n³) time per sweep and O(n²) space, so it serves small graphs only.
//!
//! [`katz`] solves the Katz system (I − αAᵀ)x = β1 directly, by Gaussian elimination
//! with partial pivoting, rather than by iterating, and [`katz_residual`] recomputes
//! ‖x − (αAᵀx + β1)‖∞ from the definition:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::brute_force;
//! use campion_network::katz;
//!
//! // A single edge 0-1 with α = 1/2: each score is 1 + x/2 of the other, so 2.
//! let graph = Graph::from_edges(2, &[0], &[1])?;
//! let options = katz::Options { alpha: 0.5, ..katz::Options::default() };
//! let scores = brute_force::katz((&graph).into(), &options)?;
//!
//! assert!((scores[0] - 2.0).abs() < 1e-12 && (scores[1] - 2.0).abs() < 1e-12);
//! assert!(brute_force::katz_residual((&graph).into(), &options, &scores) < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Both build A from [`Links::arcs`], counting links as [`katz`](crate::katz#the-measure)
//! does. The elimination takes O(n³) time and O(n²) space.
//!
//! [`hits`] finds the hubs and authorities as the eigenvectors of the largest eigenvalues
//! of the dense matrices AAᵀ and AᵀA, by the cyclic Jacobi eigenvalue algorithm, rather
//! than by iterating, and [`hits_residuals`] recomputes ‖AAᵀh − λh‖₂ and ‖AᵀAa − λa‖₂
//! from the definition:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::brute_force;
//!
//! // Node 0 links to nodes 1 and 2, and node 3 to node 2: AᵀA has the largest eigenvalue
//! // (3 + √5) / 2.
//! let digraph = Digraph::from_edges(4, &[0, 0, 3], &[1, 2, 2])?;
//! let found = brute_force::hits((&digraph).into())?;
//!
//! assert!((found.eigenvalue - (3.0 + 5_f64.sqrt()) / 2.0).abs() < 1e-12);
//! assert!(found.authorities[2] > found.authorities[1] && found.hubs[0] > found.hubs[3]);
//! let residuals = brute_force::hits_residuals((&digraph).into(), &found.hubs, &found.authorities, found.eigenvalue);
//! assert!(residuals.hub < 1e-12 && residuals.authority < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Both build A from [`Links::arcs`], counting links as [`hits`](crate::hits#the-measure)
//! does. [`hits`] calls two eigenvalues equal within 1e-9 times the largest, as the solve
//! does, and takes O(n³) time per sweep and O(n²) space.
//!
//! [`modularity`] and [`cpm`] score a partition in exact rationals, from the definitions
//! as sums over pairs of nodes rather than over blocks:
//!
//! ```
//! use campion_graph::{Graph, Ratio};
//! use campion_network::brute_force;
//! use campion_network::modularity::DEFAULT_RESOLUTION;
//!
//! // A path 0-1-2 with weights 1 and 3, cut between 0 and 1: W = 4, d = (1, 7), so
//! // Q = 3/4 − (1 + 49)/64.
//! let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
//! let weights = [1, 3];
//! let partition = [0, 1, 1];
//! let modularity = brute_force::modularity(&graph, Some(&weights), &partition, DEFAULT_RESOLUTION);
//! assert_eq!(modularity, Ratio::new(-1, 32).unwrap());
//! let cpm = brute_force::cpm(&graph, Some(&weights), &partition, DEFAULT_RESOLUTION);
//! assert_eq!(cpm, Ratio::from_integer(2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Both build the dense adjacency matrix A from the input's edges, counting them as
//! [`modularity`](crate::modularity#multigraphs) does: without weights each pair of
//! distinct adjacent nodes once and no self-loop, and with weights every edge by its
//! weight, a self-loop of weight w as 2w on the diagonal. Then
//! Q = Σᵢⱼ (Aᵢⱼ/2W − γkᵢkⱼ/4W²) and CPM = Σᵢ<ⱼ (Aᵢⱼ − γ) + Σᵢ Aᵢᵢ/2 over the pairs in one
//! block, with Q = 0 when W = 0. They take O(n²) time and space, and panic if a sum
//! overflows `i128`.
//!
//! [`improving_move`] looks for a single node whose move to another block, or to a block
//! of its own, raises the modularity or the CPM quality, by scoring every such move with
//! [`modularity`] or [`cpm`]:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::brute_force::{self, NodeMove};
//! use campion_network::modularity::{DEFAULT_RESOLUTION, Objective};
//!
//! // A path 0-1-2-3 split into {0} and {1, 2, 3}, of modularity −1/18: node 0 raises it
//! // to 0 by joining the others.
//! let graph = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
//! let modularity = Objective::Modularity;
//! let found = brute_force::improving_move(&graph, None, &[0, 1, 1, 1], modularity, DEFAULT_RESOLUTION);
//! assert_eq!(found, Some(NodeMove { node: 0, block: 1 }));
//! assert_eq!(brute_force::improving_move(&graph, None, &[0, 0, 1, 1], modularity, DEFAULT_RESOLUTION), None);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It scores O(n²) partitions, each in O(n²) time, so it serves small graphs only.
//!
//! [`disconnected_block`] looks for a block whose nodes are not all joined through edges
//! inside it, by a breadth-first search over the input's edges of positive weight:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::brute_force;
//!
//! // A path 0-1-2-3 with the ends in one block, which no edge inside it joins.
//! let graph = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
//! assert_eq!(brute_force::disconnected_block(&graph, None, &[5, 7, 7, 5]), Some(5));
//! assert_eq!(brute_force::disconnected_block(&graph, None, &[5, 5, 7, 7]), None);
//! // An edge of weight zero joins nothing.
//! assert_eq!(brute_force::disconnected_block(&graph, Some(&[0, 1, 1]), &[5, 5, 7, 7]), Some(5));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It takes O(n + m) time per block.

use std::collections::VecDeque;

use campion_graph::{Graph, NodeId, Ratio, components};

use crate::diameter::DiameterError;
use crate::distance::Instance;
use crate::eccentricity::EccentricityError;
use crate::eigenvector::EigenvectorError;
use crate::hits::HitsError;
use crate::katz::KatzError;
use crate::modularity::Objective;
use crate::pagerank::{Dangling, Links, PageRankError, validate};

/// The distance from every node to every other.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceMatrix {
    nodes: u32,
    directed: bool,
    /// The distance from node s to node t at s · n + t, or `None` if s cannot reach t.
    distances: Vec<Option<u64>>,
}

impl DistanceMatrix {
    /// Finds every distance of `instance` by the Floyd-Warshall algorithm.
    pub fn of(instance: &Instance<'_>) -> Self {
        let nodes = instance.node_count() as usize;
        let mut distances = vec![None; nodes * nodes];
        for node in 0..nodes {
            distances[node * nodes + node] = Some(0);
        }
        let mut shorten = |from: NodeId, to: NodeId, length: u64| {
            let entry = &mut distances[from.index() * nodes + to.index()];
            if entry.is_none_or(|distance| length < distance) {
                *entry = Some(length);
            }
        };
        for ([first, second], length) in instance.edge_lengths() {
            if first == second {
                continue;
            }
            shorten(first, second, length);
            if !instance.is_directed() {
                shorten(second, first, length);
            }
        }
        // Every distance is below 2⁶² by the range rule, so a sum of two cannot overflow.
        for via in 0..nodes {
            for from in 0..nodes {
                let Some(first) = distances[from * nodes + via] else {
                    continue;
                };
                for to in 0..nodes {
                    let Some(second) = distances[via * nodes + to] else {
                        continue;
                    };
                    let entry = &mut distances[from * nodes + to];
                    if entry.is_none_or(|distance| first + second < distance) {
                        *entry = Some(first + second);
                    }
                }
            }
        }
        Self {
            nodes: nodes as u32,
            directed: instance.is_directed(),
            distances,
        }
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> u32 {
        self.nodes
    }

    /// Returns the distance from `from` to `to`, or `None` if `from` cannot reach `to`.
    /// Panics if either is not a node.
    pub fn distance(&self, from: NodeId, to: NodeId) -> Option<u64> {
        let nodes = self.nodes as usize;
        assert!(
            from.index() < nodes && to.index() < nodes,
            "the matrix has {nodes} nodes"
        );
        self.distances[from.index() * nodes + to.index()]
    }

    /// Returns the diameter, the largest distance, or the reason there is none, as
    /// [`diameter::solve`](crate::diameter::solve) defines it.
    pub fn diameter(&self) -> Result<u64, DiameterError> {
        if self.nodes == 0 {
            return Err(DiameterError::Empty);
        }
        let unreachable = if self.directed {
            DiameterError::NotStronglyConnected
        } else {
            DiameterError::Disconnected
        };
        let mut largest = 0;
        for &distance in &self.distances {
            largest = largest.max(distance.ok_or(unreachable)?);
        }
        Ok(largest)
    }

    /// Returns each node's eccentricity, its largest distance to another node, indexed by
    /// node id, or the reason some is infinite, as
    /// [`eccentricity::solve`](crate::eccentricity::solve) defines them.
    pub fn eccentricities(&self) -> Result<Vec<u64>, EccentricityError> {
        let unreachable = if self.directed {
            EccentricityError::NotStronglyConnected
        } else {
            EccentricityError::Disconnected
        };
        let nodes = self.nodes as usize;
        let rows = self.distances.chunks(nodes.max(1));
        rows.map(|row| {
            row.iter()
                .try_fold(0, |largest, &distance| Ok(largest.max(distance.ok_or(unreachable)?)))
        })
        .collect()
    }

    /// Returns each node's closeness, indexed by node id, from the distances to it, as
    /// [`closeness::solve`](crate::closeness::solve) defines it.
    pub fn closeness(&self) -> Vec<Ratio> {
        let nodes = i128::from(self.nodes);
        self.distances_to_each_node()
            .map(|distances| {
                let reachers = distances.len() as i128;
                // A distance is below 2⁶², so the sum of up to n − 1 of them is below 2⁹⁴ and
                // its product with n − 1 below 2¹²⁶, as the closeness module describes.
                let sum: u128 = distances.iter().copied().map(u128::from).sum();
                Ratio::new(reachers * reachers, sum as i128 * (nodes - 1)).unwrap_or(Ratio::from_integer(0))
            })
            .collect()
    }

    /// Returns each node's harmonic closeness, indexed by node id, as an exact sum of
    /// 1 / d over the distances to it, as [`closeness::solve`](crate::closeness::solve)
    /// defines it, or `None` if some sum does not fit an `i128` [`Ratio`], as distances
    /// with many distinct prime factors can cause.
    pub fn harmonic_closeness(&self) -> Option<Vec<Ratio>> {
        self.distances_to_each_node()
            .map(|distances| {
                (distances.iter()).try_fold(Ratio::from_integer(0), |sum, &distance| {
                    let distance = i128::from(distance);
                    let numerator = sum.numerator().checked_mul(distance)?.checked_add(sum.denominator())?;
                    Ratio::new(numerator, sum.denominator().checked_mul(distance)?)
                })
            })
            .collect()
    }

    /// Returns, for each node in id order, the distances to it from the other nodes that
    /// reach it, in ascending order of those nodes.
    fn distances_to_each_node(&self) -> impl Iterator<Item = Vec<u64>> + '_ {
        let nodes = || (0..self.nodes).map(NodeId::new);
        nodes().map(move |to| {
            nodes()
                .filter(|&from| from != to)
                .filter_map(|from| self.distance(from, to))
                .collect()
        })
    }
}

/// Each node's and each edge's exact unnormalised betweenness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExactBetweenness {
    /// The betweenness of node v at index v.
    pub nodes: Vec<Ratio>,
    /// The betweenness of edge e at index e.
    pub edges: Vec<Ratio>,
}

/// Returns the exact unnormalised betweenness of every node and edge of `instance`, as
/// [`betweenness::solve`](crate::betweenness::solve) defines it, by enumerating paths, or
/// `None` if a sum does not fit an `i128` [`Ratio`].
pub fn betweenness(instance: &Instance<'_>) -> Option<ExactBetweenness> {
    let nodes = instance.node_count() as usize;
    let lengths = lightest_lengths(instance);
    let zero = Ratio::from_integer(0);
    let mut through_node = vec![zero; nodes];
    // The share of shortest paths along the step from node a to node b at a · n + b.
    let mut through_step = vec![zero; nodes * nodes];
    for from in 0..nodes {
        for to in (0..nodes).filter(|&to| to != from) {
            let paths = shortest_paths(&lengths, nodes, from, to);
            let Ok(count) = i128::try_from(paths.len()) else {
                return None;
            };
            for path in &paths {
                let share = Ratio::new(1, count)?;
                for &node in &path[1..path.len() - 1] {
                    through_node[node] = sum(through_node[node], share)?;
                }
                for step in path.windows(2) {
                    let entry = &mut through_step[step[0] * nodes + step[1]];
                    *entry = sum(*entry, share)?;
                }
            }
        }
    }

    let half = |value: Ratio| Ratio::new(value.numerator(), value.denominator().checked_mul(2)?);
    let directed = instance.is_directed();
    let nodes_found = if directed {
        through_node
    } else {
        through_node.into_iter().map(half).collect::<Option<_>>()?
    };
    let edges_found = (instance.edge_lengths())
        .map(|([first, second], length)| {
            let (first, second) = (first.index(), second.index());
            if first == second || lengths[first * nodes + second] != Some(length) {
                return Some(zero);
            }
            let forward = through_step[first * nodes + second];
            if directed {
                return Some(forward);
            }
            half(sum(forward, through_step[second * nodes + first])?)
        })
        .collect::<Option<_>>()?;
    Some(ExactBetweenness {
        nodes: nodes_found,
        edges: edges_found,
    })
}

/// Returns the length of the lightest edge from node a to node b ≠ a at a · n + b, or
/// `None` if there is none, both ways along an undirected edge.
pub(crate) fn lightest_lengths(instance: &Instance<'_>) -> Vec<Option<u64>> {
    let nodes = instance.node_count() as usize;
    let mut lengths: Vec<Option<u64>> = vec![None; nodes * nodes];
    for ([first, second], length) in instance.edge_lengths() {
        if first == second {
            continue;
        }
        let mut shorten = |from: NodeId, to: NodeId| {
            let entry = &mut lengths[from.index() * nodes + to.index()];
            *entry = Some(entry.map_or(length, |lightest| lightest.min(length)));
        };
        shorten(first, second);
        if !instance.is_directed() {
            shorten(second, first);
        }
    }
    lengths
}

/// Returns every shortest path from `from` to `to`, as its nodes, by enumerating every
/// simple path along `lengths`.
fn shortest_paths(lengths: &[Option<u64>], nodes: usize, from: usize, to: usize) -> Vec<Vec<usize>> {
    /// The shortest paths found so far and their length.
    struct Shortest {
        length: Option<u64>,
        paths: Vec<Vec<usize>>,
    }

    /// Extends `path`, of `length`, by every node not on it, recording the paths to `to`.
    fn extend(
        lengths: &[Option<u64>],
        nodes: usize,
        to: usize,
        path: &mut Vec<usize>,
        length: u64,
        found: &mut Shortest,
    ) {
        let last = *path.last().expect("a path starts at its source");
        if last == to {
            if found.length.is_none_or(|shortest| length < shortest) {
                found.length = Some(length);
                found.paths.clear();
            }
            if found.length == Some(length) {
                found.paths.push(path.clone());
            }
            return;
        }
        for next in 0..nodes {
            let Some(step) = lengths[last * nodes + next] else {
                continue;
            };
            if path.contains(&next) {
                continue;
            }
            path.push(next);
            extend(lengths, nodes, to, path, length + step, found);
            path.pop();
        }
    }

    let mut found = Shortest {
        length: None,
        paths: Vec::new(),
    };
    extend(lengths, nodes, to, &mut vec![from], 0, &mut found);
    found.paths
}

/// Returns `first + second`, or `None` if a part does not fit an `i128`.
fn sum(first: Ratio, second: Ratio) -> Option<Ratio> {
    let numerator = (first.numerator().checked_mul(second.denominator())?)
        .checked_add(second.numerator().checked_mul(first.denominator())?)?;
    Ratio::new(numerator, first.denominator().checked_mul(second.denominator())?)
}

/// Returns the PageRank scores of `links` under `options`, solved directly from the
/// linear system, or why the options are invalid. It ignores the tolerance and the
/// iteration limit.
pub fn pagerank(links: Links<'_>, options: &crate::pagerank::Options<'_>) -> Result<Vec<f64>, PageRankError> {
    let sum = validate(links.node_count(), options)?;
    let nodes = links.node_count() as usize;
    let alpha = options.alpha;
    let uniform = 1.0 / nodes as f64;
    let jump: Vec<f64> = match options.personalisation {
        Some(weights) => weights.iter().map(|weight| weight / sum).collect(),
        None => vec![uniform; nodes],
    };
    let dangling: Vec<f64> = match options.dangling {
        Dangling::Personalisation => jump.clone(),
        Dangling::Uniform => vec![uniform; nodes],
    };

    // The row-stochastic transition matrix P, row by row.
    let mut transitions = vec![vec![0.0; nodes]; nodes];
    for [tail, head] in links.arcs() {
        transitions[tail.index()][head.index()] += 1.0;
    }
    for row in &mut transitions {
        let out_degree: f64 = row.iter().sum();
        if out_degree == 0.0 {
            row.copy_from_slice(&dangling);
        } else {
            row.iter_mut().for_each(|entry| *entry /= out_degree);
        }
    }

    // The augmented matrix [I − αPᵀ | (1−α)v].
    let mut system: Vec<Vec<f64>> = (0..nodes)
        .map(|row| {
            let mut equation: Vec<f64> = (0..nodes)
                .map(|column| f64::from(u8::from(row == column)) - alpha * transitions[column][row])
                .collect();
            equation.push((1.0 - alpha) * jump[row]);
            equation
        })
        .collect();
    Ok(solve_linear(&mut system))
}

/// An eigenvalue of a symmetric matrix and its unit eigenvector.
#[derive(Debug, Clone, PartialEq)]
pub struct Eigenpair {
    /// The eigenvalue λ.
    pub eigenvalue: f64,
    /// The eigenvector, indexed by [`NodeId`], with ‖x‖₂ = 1 up to rounding.
    pub vector: Vec<f64>,
}

/// Returns the largest eigenvalue of the adjacency matrix of the connected graph of
/// `links` and its positive unit eigenvector, by the cyclic Jacobi eigenvalue algorithm,
/// or why there is none, as [`eigenvector::solve`](crate::eigenvector::solve) defines it.
pub fn eigenvector(links: Links<'_>) -> Result<Eigenpair, EigenvectorError> {
    let Links::Undirected(graph) = links else {
        return Err(EigenvectorError::Directed);
    };
    let nodes = graph.node_count() as usize;
    if nodes == 0 {
        return Err(EigenvectorError::Empty);
    }
    if components(graph).count > 1 {
        return Err(EigenvectorError::Disconnected);
    }
    let mut matrix = vec![vec![0.0; nodes]; nodes];
    for [tail, head] in links.arcs() {
        matrix[tail.index()][head.index()] += 1.0;
    }
    let (eigenvalues, eigenvectors) = jacobi_eigenpairs(matrix);
    let largest = (0..nodes)
        .max_by(|&first, &second| eigenvalues[first].total_cmp(&eigenvalues[second]))
        .expect("the graph has a node");
    let mut vector: Vec<f64> = eigenvectors.iter().map(|row| row[largest]).collect();
    // The Perron vector has one sign, and the solve's is positive.
    if vector.iter().sum::<f64>() < 0.0 {
        vector.iter_mut().for_each(|entry| *entry = -*entry);
    }
    Ok(Eigenpair {
        eigenvalue: eigenvalues[largest],
        vector,
    })
}

/// Returns ‖Ax − λx‖₂ for the adjacency matrix A of `links`, the vector x of `scores`
/// and the eigenvalue λ, pushing each arc of [`Links::arcs`] in turn.
pub fn eigenvector_residual(links: Links<'_>, scores: &[f64], eigenvalue: f64) -> f64 {
    let mut difference: Vec<f64> = scores.iter().map(|score| -eigenvalue * score).collect();
    for [tail, head] in links.arcs() {
        difference[head.index()] += scores[tail.index()];
    }
    difference.iter().map(|entry| entry * entry).sum::<f64>().sqrt()
}

/// Returns the Katz centrality of `links` under `options`, solved directly from the
/// linear system (I − αAᵀ)x = β1, or why the options are invalid. It ignores the
/// tolerance and the iteration limit. The system must be non-singular, as it is when
/// α ρ(A) < 1 and the centrality exists.
pub fn katz(links: Links<'_>, options: &crate::katz::Options) -> Result<Vec<f64>, KatzError> {
    crate::katz::validate(options)?;
    let nodes = links.node_count() as usize;
    // The augmented matrix [I − αAᵀ | β1], whose row v is the equation of x[v].
    let mut system: Vec<Vec<f64>> = (0..nodes)
        .map(|row| {
            let mut equation: Vec<f64> = (0..nodes).map(|column| f64::from(u8::from(row == column))).collect();
            equation.push(options.beta);
            equation
        })
        .collect();
    for [tail, head] in links.arcs() {
        system[head.index()][tail.index()] -= options.alpha;
    }
    Ok(solve_linear(&mut system))
}

/// Returns ‖x − (αAᵀx + β1)‖∞ for the adjacency matrix A of `links`, the vector x of
/// `scores`, and α and β of `options`, pushing each arc of [`Links::arcs`] in turn.
pub fn katz_residual(links: Links<'_>, options: &crate::katz::Options, scores: &[f64]) -> f64 {
    let mut difference: Vec<f64> = scores.iter().map(|score| score - options.beta).collect();
    for [tail, head] in links.arcs() {
        difference[head.index()] -= options.alpha * scores[tail.index()];
    }
    difference
        .iter()
        .fold(0.0, |largest: f64, entry| largest.max(entry.abs()))
}

/// The hubs and authorities of a graph and their common eigenvalue.
#[derive(Debug, Clone, PartialEq)]
pub struct HubsAndAuthorities {
    /// The largest eigenvalue λ of AᵀA and AAᵀ.
    pub eigenvalue: f64,
    /// The gap between λ and the next eigenvalue of AᵀA, or λ for a single node. The
    /// error of a vector with residual r is at most about r over the gap.
    pub gap: f64,
    /// The eigenvector of λ of AAᵀ, indexed by [`NodeId`], summing to 1.
    pub hubs: Vec<f64>,
    /// The eigenvector of λ of AᵀA, indexed by [`NodeId`], summing to 1.
    pub authorities: Vec<f64>,
}

/// Returns the hubs and authorities of `links` from the eigenvectors of the largest
/// eigenvalues of AAᵀ and AᵀA, by the cyclic Jacobi eigenvalue algorithm, or why they are
/// not unique, as [`hits::solve`](crate::hits::solve) defines it. An empty graph gives
/// empty vectors.
pub fn hits(links: Links<'_>) -> Result<HubsAndAuthorities, HitsError> {
    /// How close, relative to the largest, the second largest eigenvalue may be before
    /// the two count as equal.
    const TIE: f64 = 1e-9;
    let nodes = links.node_count() as usize;
    let mut adjacency = vec![vec![0.0; nodes]; nodes];
    for [tail, head] in links.arcs() {
        adjacency[tail.index()][head.index()] += 1.0;
    }
    // AᵀA[v][w] sums over the rows u, and AAᵀ[u][x] over the columns v.
    let gram = |entry: &dyn Fn(usize, usize, usize) -> f64| -> Vec<Vec<f64>> {
        (0..nodes)
            .map(|row| {
                (0..nodes)
                    .map(|column| (0..nodes).map(|k| entry(row, column, k)).sum())
                    .collect()
            })
            .collect()
    };
    let authority_matrix = gram(&|row, column, k| adjacency[k][row] * adjacency[k][column]);
    let hub_matrix = gram(&|row, column, k| adjacency[row][k] * adjacency[column][k]);

    // The largest eigenvalue of `matrix`, the gap below it, and its eigenvector.
    let principal = |matrix: Vec<Vec<f64>>| -> Result<(f64, f64, Vec<f64>), HitsError> {
        let (eigenvalues, eigenvectors) = jacobi_eigenpairs(matrix);
        let mut order: Vec<usize> = (0..nodes).collect();
        order.sort_by(|&first, &second| eigenvalues[second].total_cmp(&eigenvalues[first]));
        let largest = eigenvalues[order[0]];
        if largest <= 0.0 {
            return Err(HitsError::NoArcs);
        }
        let gap = largest - order.get(1).map_or(0.0, |&second| eigenvalues[second]);
        if gap <= TIE * largest {
            return Err(HitsError::NotUnique);
        }
        let mut vector: Vec<f64> = eigenvectors.iter().map(|row| row[order[0]]).collect();
        // Dividing by the sum also turns a negative eigenvector positive.
        let sum: f64 = vector.iter().sum();
        vector.iter_mut().for_each(|entry| *entry /= sum);
        Ok((largest, gap, vector))
    };
    if nodes == 0 {
        return Ok(HubsAndAuthorities {
            eigenvalue: 0.0,
            gap: 0.0,
            hubs: Vec::new(),
            authorities: Vec::new(),
        });
    }
    let (eigenvalue, gap, authorities) = principal(authority_matrix)?;
    let (_, _, hubs) = principal(hub_matrix)?;
    Ok(HubsAndAuthorities {
        eigenvalue,
        gap,
        hubs,
        authorities,
    })
}

/// The residuals of the hub and authority eigen-equations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitsResiduals {
    /// ‖AAᵀh − λh‖₂.
    pub hub: f64,
    /// ‖AᵀAa − λa‖₂.
    pub authority: f64,
}

/// Returns ‖AAᵀh − λh‖₂ and ‖AᵀAa − λa‖₂ for the adjacency matrix A of `links`, the
/// `hubs` h, the `authorities` a and the `eigenvalue` λ, pushing each arc of
/// [`Links::arcs`] in turn.
pub fn hits_residuals(links: Links<'_>, hubs: &[f64], authorities: &[f64], eigenvalue: f64) -> HitsResiduals {
    let nodes = links.node_count() as usize;
    let residual = |vector: &[f64], first: fn([NodeId; 2]) -> [usize; 2], second: fn([NodeId; 2]) -> [usize; 2]| {
        // y = Mᵀ x and then M y, along the arcs in the direction of `first` and `second`.
        let mut middle = vec![0.0; nodes];
        for arc in links.arcs() {
            let [from, to] = first(arc);
            middle[to] += vector[from];
        }
        let mut difference: Vec<f64> = vector.iter().map(|entry| -eigenvalue * entry).collect();
        for arc in links.arcs() {
            let [from, to] = second(arc);
            difference[to] += middle[from];
        }
        difference.iter().map(|entry| entry * entry).sum::<f64>().sqrt()
    };
    let forward = |[tail, head]: [NodeId; 2]| [tail.index(), head.index()];
    let backward = |[tail, head]: [NodeId; 2]| [head.index(), tail.index()];
    HitsResiduals {
        // Aᵀh along the arcs, and then A of that against them.
        hub: residual(hubs, forward, backward),
        // Aa against the arcs, and then Aᵀ of that along them.
        authority: residual(authorities, backward, forward),
    }
}

/// Returns the eigenvalues of the symmetric `matrix` and the matrix whose column k is a
/// unit eigenvector of eigenvalue k, by cyclic Jacobi rotations.
fn jacobi_eigenpairs(mut matrix: Vec<Vec<f64>>) -> (Vec<f64>, Vec<Vec<f64>>) {
    /// The sweeps stop once the off-diagonal entries' squares sum to this fraction of all
    /// squares, well below the rounding of the diagonal.
    const OFF_DIAGONAL_SHARE: f64 = 1e-30;
    const MAX_SWEEPS: usize = 100;
    let size = matrix.len();
    let mut vectors: Vec<Vec<f64>> = (0..size)
        .map(|row| (0..size).map(|column| f64::from(u8::from(row == column))).collect())
        .collect();
    let total: f64 = matrix.iter().flatten().map(|entry| entry * entry).sum();
    for _ in 0..MAX_SWEEPS {
        let off_diagonal: f64 = (0..size)
            .flat_map(|row| {
                (0..size)
                    .filter(move |&column| column != row)
                    .map(move |column| (row, column))
            })
            .map(|(row, column)| matrix[row][column].powi(2))
            .sum();
        if off_diagonal <= OFF_DIAGONAL_SHARE * total {
            break;
        }
        for p in 0..size {
            for q in p + 1..size {
                if matrix[p][q] == 0.0 {
                    continue;
                }
                // The rotation by c = cos θ and s = sin θ in the plane of p and q that
                // zeroes the entry at p, q, as in Numerical Recipes, section 11.1.
                let theta = (matrix[q][q] - matrix[p][p]) / (2.0 * matrix[p][q]);
                let sign = if theta >= 0.0 { 1.0 } else { -1.0 };
                let t = sign / (theta.abs() + (theta * theta + 1.0).sqrt());
                let c = (t * t + 1.0).sqrt().recip();
                let s = t * c;
                for row in matrix.iter_mut().chain(vectors.iter_mut()) {
                    let (at_p, at_q) = (row[p], row[q]);
                    row[p] = c * at_p - s * at_q;
                    row[q] = s * at_p + c * at_q;
                }
                let (upper, lower) = matrix.split_at_mut(q);
                for (in_p, in_q) in upper[p].iter_mut().zip(lower[0].iter_mut()) {
                    (*in_p, *in_q) = (c * *in_p - s * *in_q, s * *in_p + c * *in_q);
                }
            }
        }
    }
    let eigenvalues = (0..size).map(|index| matrix[index][index]).collect();
    (eigenvalues, vectors)
}

/// Solves the square system whose augmented rows are `system`, which must be
/// non-singular, by Gaussian elimination with partial pivoting.
fn solve_linear(system: &mut [Vec<f64>]) -> Vec<f64> {
    let size = system.len();
    for pivot in 0..size {
        let best = (pivot..size)
            .max_by(|&first, &second| system[first][pivot].abs().total_cmp(&system[second][pivot].abs()))
            .expect("the pivot row remains");
        system.swap(pivot, best);
        let (upper, lower) = system.split_at_mut(pivot + 1);
        let pivot_row = &upper[pivot];
        for row in lower {
            let factor = row[pivot] / pivot_row[pivot];
            for (entry, &above) in row[pivot..].iter_mut().zip(&pivot_row[pivot..]) {
                *entry -= factor * above;
            }
        }
    }
    let mut solution = vec![0.0; size];
    for row in (0..size).rev() {
        let known: f64 = (row + 1..size)
            .map(|column| system[row][column] * solution[column])
            .sum();
        solution[row] = (system[row][size] - known) / system[row][row];
    }
    solution
}

/// Returns the modularity of `partition` at `resolution` from the definition, with
/// `weights` indexed by edge or each distinct adjacency of weight 1 without them.
pub fn modularity(graph: &Graph, weights: Option<&[i64]>, partition: &[usize], resolution: Ratio) -> Ratio {
    let adjacency = adjacency_matrix(graph, weights);
    let degrees: Vec<i128> = adjacency.iter().map(|row| row.iter().sum()).collect();
    let doubled_weight: i128 = degrees.iter().sum();
    let mut modularity = Ratio::from_integer(0);
    if doubled_weight == 0 {
        return modularity;
    }
    let (p, q) = (resolution.numerator(), resolution.denominator());
    for (first, row) in adjacency.iter().enumerate() {
        for (second, &entry) in row.iter().enumerate() {
            if partition[first] != partition[second] {
                continue;
            }
            let observed = Ratio::new(entry, doubled_weight).expect("W is positive");
            let expected = Ratio::new(
                -p * degrees[first] * degrees[second],
                q * doubled_weight * doubled_weight,
            );
            let term = sum(observed, expected.expect("W is positive")).expect("a small graph's sum fits");
            modularity = sum(modularity, term).expect("a small graph's sum fits");
        }
    }
    modularity
}

/// Returns the CPM quality of `partition` at `resolution` from the definition, with
/// `weights` indexed by edge or each distinct adjacency of weight 1 without them.
pub fn cpm(graph: &Graph, weights: Option<&[i64]>, partition: &[usize], resolution: Ratio) -> Ratio {
    let adjacency = adjacency_matrix(graph, weights);
    let penalty = Ratio::new(-resolution.numerator(), resolution.denominator()).expect("a denominator is positive");
    let mut quality = Ratio::from_integer(0);
    for (first, row) in adjacency.iter().enumerate() {
        quality = sum(quality, Ratio::new(row[first], 2).unwrap()).expect("a small graph's sum fits");
        for (second, &entry) in row.iter().enumerate().skip(first + 1) {
            if partition[first] == partition[second] {
                let term = sum(Ratio::from_integer(entry), penalty).expect("a small graph's sum fits");
                quality = sum(quality, term).expect("a small graph's sum fits");
            }
        }
    }
    quality
}

/// A move of one node to another block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NodeMove {
    pub node: usize,
    /// The label of the block the node joins, which may be a new one.
    pub block: usize,
}

/// Returns the first move of a single node, by node and then block label, to another
/// block of `partition` or to a new block of its own that raises the `objective`, the
/// [`modularity`] or the [`cpm`] quality, at `resolution`, or `None` if no move does.
/// `weights` count as for [`modularity`].
pub fn improving_move(
    graph: &Graph,
    weights: Option<&[i64]>,
    partition: &[usize],
    objective: Objective,
    resolution: Ratio,
) -> Option<NodeMove> {
    let quality = |partition: &[usize]| match objective {
        Objective::Modularity => modularity(graph, weights, partition, resolution),
        Objective::Cpm => cpm(graph, weights, partition, resolution),
    };
    let current = quality(partition);
    let new_block = partition.iter().max().map_or(0, |&largest| largest + 1);
    let mut blocks: Vec<usize> = partition.iter().copied().chain([new_block]).collect();
    blocks.sort_unstable();
    blocks.dedup();
    let mut moved = partition.to_vec();
    for node in 0..partition.len() {
        for &block in blocks.iter().filter(|&&block| block != partition[node]) {
            moved[node] = block;
            let raised = quality(&moved);
            // Both denominators are positive.
            if raised.numerator() * current.denominator() > current.numerator() * raised.denominator() {
                return Some(NodeMove { node, block });
            }
        }
        moved[node] = partition[node];
    }
    None
}

/// Returns the label of the first block of `partition`, in order of its lowest node, whose
/// nodes are not all joined through edges with both ends in the block, or `None` if every
/// block is connected. Without `weights` every edge joins its ends, and with them, indexed
/// by edge, only an edge of positive weight does.
pub fn disconnected_block(graph: &Graph, weights: Option<&[i64]>, partition: &[usize]) -> Option<usize> {
    let nodes = graph.node_count() as usize;
    let mut neighbours = vec![Vec::new(); nodes];
    for (position, &[first, second]) in graph.edges().iter().enumerate() {
        if weights.is_none_or(|weights| weights[position] > 0) {
            neighbours[first.index()].push(second.index());
            neighbours[second.index()].push(first.index());
        }
    }
    for start in 0..nodes {
        let block = partition[start];
        if partition[..start].contains(&block) {
            continue;
        }
        let mut reached = vec![false; nodes];
        reached[start] = true;
        let mut queue = VecDeque::from([start]);
        while let Some(node) = queue.pop_front() {
            for &neighbour in &neighbours[node] {
                if !reached[neighbour] && partition[neighbour] == block {
                    reached[neighbour] = true;
                    queue.push_back(neighbour);
                }
            }
        }
        if (0..nodes).any(|node| partition[node] == block && !reached[node]) {
            return Some(block);
        }
    }
    None
}

/// Returns the symmetric adjacency matrix of `graph` that the quality oracles score.
fn adjacency_matrix(graph: &Graph, weights: Option<&[i64]>) -> Vec<Vec<i128>> {
    let nodes = graph.node_count() as usize;
    let mut adjacency = vec![vec![0; nodes]; nodes];
    for (position, &[first, second]) in graph.edges().iter().enumerate() {
        let (first, second) = (first.index(), second.index());
        match weights {
            None if first != second => {
                adjacency[first][second] = 1;
                adjacency[second][first] = 1;
            }
            None => {}
            Some(weights) => {
                let weight = i128::from(weights[position]);
                adjacency[first][second] += weight;
                adjacency[second][first] += weight;
            }
        }
    }
    adjacency
}
