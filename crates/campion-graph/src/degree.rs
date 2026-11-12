//! Degree statistics and degree assortativity, on the simple graph that
//! [`SimpleGraph`] and [`SimpleDigraph`] give, so self-loops count nothing and
//! parallel edges count once. Every value is exact.
//!
//! ```
//! use campion_graph::{Graph, Ratio, SimpleGraph, degree};
//!
//! // A star with three leaves, a parallel edge and a self-loop.
//! let graph = Graph::from_edges(4, &[0, 0, 0, 0, 3], &[1, 2, 3, 1, 3])?;
//! let simple = SimpleGraph::new(&graph);
//!
//! let statistics = degree::statistics(&simple);
//! assert_eq!(statistics.degrees, [3, 1, 1, 1]);
//! assert_eq!(statistics.histogram, [0, 3, 0, 1]);
//! let summary = statistics.summary.unwrap();
//! assert_eq!((summary.minimum, summary.maximum), (1, 3));
//! assert_eq!(summary.mean, Ratio::new(3, 2).unwrap());
//!
//! // Every edge joins the centre to a leaf, the most disassortative graph.
//! assert_eq!(degree::assortativity(&simple), Ok(Ratio::from_integer(-1)));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{NodeId, Ratio, SimpleDigraph, SimpleGraph};

/// The degree of every node, and what they add up to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DegreeStatistics {
    /// The degree of each node, indexed by [`NodeId`].
    pub degrees: Vec<u32>,
    /// The number of nodes of each degree, from zero up to the largest degree, as
    /// NetworkX's `degree_histogram` gives it. It is empty for a graph with no nodes.
    pub histogram: Vec<u32>,
    /// The extremes and the mean, or `None` for a graph with no nodes.
    pub summary: Option<DegreeSummary>,
}

/// The extremes and the mean of a graph's degrees.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DegreeSummary {
    pub minimum: u32,
    pub maximum: u32,
    /// The sum of the degrees over the number of nodes.
    pub mean: Ratio,
}

/// Returns the degree statistics of `graph`.
pub fn statistics(graph: &SimpleGraph) -> DegreeStatistics {
    statistics_of(nodes(graph.node_count()).map(|node| graph.degree(node)).collect())
}

/// Returns the statistics of the out-degrees of `graph`.
pub fn out_statistics(graph: &SimpleDigraph) -> DegreeStatistics {
    statistics_of(nodes(graph.node_count()).map(|node| graph.out_degree(node)).collect())
}

/// Returns the statistics of the in-degrees of `graph`.
pub fn in_statistics(graph: &SimpleDigraph) -> DegreeStatistics {
    statistics_of(nodes(graph.node_count()).map(|node| graph.in_degree(node)).collect())
}

fn nodes(count: u32) -> impl Iterator<Item = NodeId> {
    (0..count).map(NodeId::new)
}

fn statistics_of(degrees: Vec<u32>) -> DegreeStatistics {
    let Some(&maximum) = degrees.iter().max() else {
        return DegreeStatistics {
            degrees,
            histogram: Vec::new(),
            summary: None,
        };
    };
    let mut histogram = vec![0; maximum as usize + 1];
    for &degree in &degrees {
        histogram[degree as usize] += 1;
    }
    let minimum = *degrees.iter().min().expect("the graph has a node");
    let total: u64 = degrees.iter().map(|&degree| u64::from(degree)).sum();
    let mean = Ratio::new(i128::from(total), degrees.len() as i128).expect("the graph has a node");
    DegreeStatistics {
        degrees,
        histogram,
        summary: Some(DegreeSummary { minimum, maximum, mean }),
    }
}

/// Returns the degree assortativity of `graph`: the Pearson correlation of the degrees
/// at the two ends of an edge, over both orientations of every edge, as in Newman 2003
/// and NetworkX's `degree_assortativity_coefficient`.
///
/// With m edges, and sums over the edges `uv` of the degrees `j` and `k` of their ends,
/// it is `(4m·Σjk − (Σ(j + k))²) / (2m·Σ(j² + k²) − (Σ(j + k))²)`, computed in `i128`.
///
/// Returns [`AssortativityError::Undefined`] when the denominator is zero, which is
/// when every end of an edge has the same degree, as on a regular graph or a graph with
/// no edges, and [`AssortativityError::Overflow`] when a term does not fit in `i128`.
pub fn assortativity(graph: &SimpleGraph) -> Result<Ratio, AssortativityError> {
    let mut sums = EdgeDegreeSums::default();
    for node in nodes(graph.node_count()) {
        for &neighbour in graph.neighbours(node).iter().filter(|&&neighbour| node < neighbour) {
            sums.add(graph.degree(node), graph.degree(neighbour));
        }
    }
    sums.assortativity()
}

/// The sums over a graph's edges that its assortativity needs, with `j` and `k` the
/// degrees of an edge's ends.
#[derive(Debug, Default)]
struct EdgeDegreeSums {
    edges: i128,
    /// The sum of `j + k`.
    ends: i128,
    /// The sum of `j² + k²`.
    squares: i128,
    /// The sum of `jk`.
    products: i128,
}

impl EdgeDegreeSums {
    /// Adds an edge whose ends have degrees `first` and `second`. Each term is below
    /// 2^65 and a graph has fewer than 2^32 edges, so no sum overflows.
    fn add(&mut self, first: u32, second: u32) {
        let (first, second) = (i128::from(first), i128::from(second));
        self.edges += 1;
        self.ends += first + second;
        self.squares += first * first + second * second;
        self.products += first * second;
    }

    fn assortativity(&self) -> Result<Ratio, AssortativityError> {
        let overflow = || AssortativityError::Overflow;
        let ends_squared = self.ends.checked_mul(self.ends).ok_or_else(overflow)?;
        let scaled_less_ends_squared = |factor: i128, sum: i128| {
            factor
                .checked_mul(self.edges)?
                .checked_mul(sum)?
                .checked_sub(ends_squared)
        };
        let numerator = scaled_less_ends_squared(4, self.products).ok_or_else(overflow)?;
        let denominator = scaled_less_ends_squared(2, self.squares).ok_or_else(overflow)?;
        // By the Cauchy-Schwarz inequality the denominator is never negative.
        if denominator == 0 {
            return Err(AssortativityError::Undefined);
        }
        Ok(Ratio::new(numerator, denominator).expect("the denominator is positive"))
    }
}

/// The reason a graph has no degree assortativity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssortativityError {
    /// Every end of an edge has the same degree, so the correlation divides by zero.
    Undefined,
    /// A term of the exact formula does not fit in `i128`.
    Overflow,
}

impl Display for AssortativityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Undefined => write!(formatter, "every end of an edge has the same degree"),
            Self::Overflow => write!(formatter, "the assortativity overflows 128-bit integers"),
        }
    }
}

impl Error for AssortativityError {}

#[cfg(test)]
mod tests {
    use super::*;

    /// No graph that a test can build overflows, so this sets the sums directly. With
    /// 2^62 edges and Σjk = 2^64, `4m·Σjk` is 2^128.
    #[test]
    fn sums_beyond_i128_overflow() {
        let sums = EdgeDegreeSums {
            edges: 1 << 62,
            ends: 1 << 63,
            squares: 1 << 63,
            products: 1 << 64,
        };

        assert_eq!(sums.assortativity(), Err(AssortativityError::Overflow));
    }
}
