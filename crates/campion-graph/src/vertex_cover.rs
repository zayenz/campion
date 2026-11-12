//! Vertex covers within twice the optimum.
//!
//! A vertex cover is a set of nodes that holds an end of every edge. Finding a smallest
//! or lightest one is NP-hard, so these functions approximate it in linear time, each
//! with a lower bound on the optimum that proves its factor of two:
//!
//! ```
//! use campion_graph::vertex_cover::{local_ratio_cover, matching_cover};
//! use campion_graph::{Graph, NodeId};
//!
//! // A star with centre 0 and three leaves.
//! let star = Graph::from_edges(4, &[0, 0, 0], &[1, 2, 3])?;
//!
//! let cover = matching_cover(&star);
//! assert_eq!(cover.nodes, [NodeId::new(0), NodeId::new(1)]);
//! assert_eq!(cover.matching.len(), 1);
//!
//! let cover = local_ratio_cover(&star, &[5, 1, 1, 1])?;
//! assert_eq!(cover.nodes, [NodeId::new(1), NodeId::new(2), NodeId::new(3)]);
//! assert_eq!(cover.weight, 3);
//! assert_eq!(cover.packing, [1, 1, 1]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Self-loops are inert, as everywhere in this crate: no cover needs to hold the node of
//! a self-loop for its sake. Parallel edges need covering only once.
//!
//! # Cardinality
//!
//! [`matching_cover`] matches edges greedily in ascending id order, so the matching is
//! maximal, and returns both ends of every matched edge. Every edge shares an end with
//! a matched edge, so the ends cover it. Matched edges share no end, so any cover holds
//! a distinct node of each, and the matching's size is a lower bound on the optimum.
//! The cover has twice that size.
//!
//! # Weights
//!
//! [`local_ratio_cover`] is the local-ratio algorithm of Bar-Yehuda and Even. Weights are
//! per node, indexed by [`NodeId`], and finite and non-negative. In ascending id order,
//! each edge pays the smaller remaining weight of its ends, which takes that much from
//! both. Once an edge is paid, one of its ends has no weight left, and the cover is the
//! nodes that an edge emptied.
//!
//! The payments form a packing: the payments of the edges at a node sum to at most its
//! weight. Any cover pays for each edge at least once through one of its ends, so the
//! packing's total is a lower bound on the optimum. An emptied node's weight is the sum of
//! the payments at it, and each payment is counted at no more than two ends, so the cover
//! weighs at most twice the packing.
//!
//! The cover's weight is at most the sum of all weights, so [`local_ratio_cover`] refuses
//! weights whose sum does not fit below `i64::MAX`, the infinity of [`Cost`] for `i64`.
//!
//! - R. Bar-Yehuda and S. Even, A linear-time approximation algorithm for the weighted
//!   vertex cover problem, Journal of Algorithms 2(2), 1981.
//!
//! [`Cost`]: campion_core::Cost

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::{EdgeId, Graph, NodeId};

/// A vertex cover from [`matching_cover`], with the matching that bounds the optimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatchingCover {
    /// The nodes of the cover, in ascending id order: both ends of each matched edge.
    pub nodes: Vec<NodeId>,
    /// A maximal matching, in ascending id order. Its size is at most the optimum.
    pub matching: Vec<EdgeId>,
}

/// A weighted vertex cover from [`local_ratio_cover`], with the packing that bounds the
/// optimum.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WeightedCover {
    /// The nodes of the cover, in ascending id order.
    pub nodes: Vec<NodeId>,
    /// The total weight of `nodes`.
    pub weight: i64,
    /// Per edge, indexed by [`EdgeId`], what it paid. The payments at each node sum to at
    /// most its weight, so their total is at most the optimum. Self-loops pay nothing.
    pub packing: Vec<i64>,
}

/// Returns a vertex cover of at most twice the smallest size: the ends of a maximal
/// matching, as the [module documentation](self#cardinality) describes.
pub fn matching_cover(graph: &Graph) -> MatchingCover {
    let mut is_covered = vec![false; graph.node_count() as usize];
    let mut matching = Vec::new();
    for (index, &[first, second]) in graph.edges().iter().enumerate() {
        if first == second || is_covered[first.index()] || is_covered[second.index()] {
            continue;
        }
        is_covered[first.index()] = true;
        is_covered[second.index()] = true;
        matching.push(EdgeId::new(index as u32));
    }
    MatchingCover {
        nodes: marked_nodes(&is_covered),
        matching,
    }
}

/// Returns a vertex cover of at most twice the least weight, by the local-ratio
/// algorithm the [module documentation](self#weights) describes.
///
/// `weights` holds one weight per node. Returns an error if their number is wrong, if
/// one is negative, or if their sum reaches `i64::MAX`.
pub fn local_ratio_cover(graph: &Graph, weights: &[i64]) -> Result<WeightedCover, VertexCoverError> {
    confirm_weights(graph, weights)?;
    let mut remaining = weights.to_vec();
    let mut is_covered = vec![false; weights.len()];
    let packing: Vec<i64> = graph
        .edges()
        .iter()
        .map(|&[first, second]| {
            if first == second {
                return 0;
            }
            let payment = remaining[first.index()].min(remaining[second.index()]);
            for end in [first, second] {
                remaining[end.index()] -= payment;
                is_covered[end.index()] |= remaining[end.index()] == 0;
            }
            payment
        })
        .collect();
    let nodes = marked_nodes(&is_covered);
    // The sum of all weights fits, so this sum of some of them does too.
    let weight = nodes.iter().map(|node| weights[node.index()]).sum();
    Ok(WeightedCover { nodes, weight, packing })
}

/// Returns the nodes whose flag is set, in ascending id order.
fn marked_nodes(flags: &[bool]) -> Vec<NodeId> {
    (0..flags.len() as u32)
        .filter(|&node| flags[node as usize])
        .map(NodeId::new)
        .collect()
}

fn confirm_weights(graph: &Graph, weights: &[i64]) -> Result<(), VertexCoverError> {
    if weights.len() != graph.node_count() as usize {
        return Err(VertexCoverError::WeightCount {
            expected: graph.node_count(),
            weights: weights.len(),
        });
    }
    if let Some(node) = weights.iter().position(|&weight| weight < 0) {
        return Err(VertexCoverError::NegativeWeight {
            node: NodeId::new(node as u32),
        });
    }
    let total = weights.iter().try_fold(0_i64, |sum, &weight| sum.checked_add(weight));
    match total {
        Some(total) if total < i64::MAX => Ok(()),
        _ => Err(VertexCoverError::Overflow),
    }
}

/// The reason [`local_ratio_cover`] refused its weights.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VertexCoverError {
    /// There is not exactly one weight per node.
    WeightCount { expected: u32, weights: usize },
    /// This node's weight is negative.
    NegativeWeight { node: NodeId },
    /// The weights sum to `i64::MAX` or more, so a cover's weight could overflow.
    Overflow,
}

impl Display for VertexCoverError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::WeightCount { expected, weights } => {
                write!(formatter, "expected {expected} node weights, got {weights}")
            }
            Self::NegativeWeight { node } => {
                write!(formatter, "node {} has a negative weight", node.index())
            }
            Self::Overflow => write!(formatter, "the weights could overflow the cost type"),
        }
    }
}

impl Error for VertexCoverError {}
