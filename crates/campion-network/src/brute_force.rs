//! The oracles that tests compare the measures with, written from the definitions.
//!
//! [`DistanceMatrix::of`] finds every distance at once, by the Floyd-Warshall algorithm:
//!
//! ```
//! use campion_graph::{Graph, NodeId};
//! use campion_network::brute_force::DistanceMatrix;
//!
//! // A triangle with a pendant node 3 on node 2, and a self-loop on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2, 0], &[1, 2, 0, 3, 0])?;
//! let matrix = DistanceMatrix::of(&graph);
//!
//! assert_eq!(matrix.distance(NodeId::new(0), NodeId::new(3)), Some(2));
//! assert_eq!(matrix.diameter(), Ok(2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It shares nothing with the searches: it walks the input's edges rather than the
//! simple graph, ignores self-loops, and gives each edge length 1, so parallel edges
//! count once. It takes O(n³) time and O(n²) space, so it serves small graphs only.
//!
//! [`pagerank`] solves the PageRank system (I − αPᵀ)x = (1−α)v directly, by Gaussian
//! elimination with partial pivoting, rather than by iterating:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_network::brute_force;
//! use campion_network::pagerank::PageRankOptions;
//!
//! // Node 0 links to node 1, which links to itself.
//! let digraph = Digraph::from_edges(2, &[0, 1], &[1, 1])?;
//! let scores = brute_force::pagerank((&digraph).into(), &PageRankOptions::default())?;
//!
//! assert!((scores[0] - 0.075).abs() < 1e-12 && (scores[1] - 0.925).abs() < 1e-12);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! It builds P from [`Links::arcs`], counts links as
//! [`pagerank`](crate::pagerank#the-model) does, and takes O(n³) time and O(n²) space.

use campion_graph::{Graph, NodeId};

use crate::diameter::DiameterError;
use crate::pagerank::{Dangling, Links, PageRankError, PageRankOptions, validate};

/// The distance between every two nodes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DistanceMatrix {
    nodes: u32,
    /// The distance from node s to node t at s · n + t, or `None` if s cannot reach t.
    distances: Vec<Option<u64>>,
}

impl DistanceMatrix {
    /// Finds every distance of `graph`, counting edges, by the Floyd-Warshall algorithm.
    pub fn of(graph: &Graph) -> Self {
        let nodes = graph.node_count() as usize;
        let mut distances = vec![None; nodes * nodes];
        for node in 0..nodes {
            distances[node * nodes + node] = Some(0);
        }
        for &[first, second] in graph.edges() {
            if first != second {
                distances[first.index() * nodes + second.index()] = Some(1);
                distances[second.index() * nodes + first.index()] = Some(1);
            }
        }
        // Every distance is below n, so a sum of two cannot overflow.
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
        let mut largest = 0;
        for &distance in &self.distances {
            largest = largest.max(distance.ok_or(DiameterError::Disconnected)?);
        }
        Ok(largest)
    }
}

/// Returns the PageRank scores of `links` under `options`, solved directly from the
/// linear system, or why the options are invalid. It ignores the tolerance and the
/// iteration limit.
pub fn pagerank(links: Links<'_>, options: &PageRankOptions<'_>) -> Result<Vec<f64>, PageRankError> {
    validate(links.node_count(), options)?;
    let nodes = links.node_count() as usize;
    let alpha = options.alpha;
    let uniform = 1.0 / nodes as f64;
    let jump: Vec<f64> = match options.personalisation {
        Some(weights) => weights.to_vec(),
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
