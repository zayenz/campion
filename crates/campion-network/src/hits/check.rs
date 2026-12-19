//! The check of a [`Hits`] against its input, which recomputes both residuals from the
//! scores alone.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use super::Hits;
use crate::brute_force;
use crate::pagerank::Links;

impl Links<'_> {
    /// Confirms that the HITS scores of `result` are normalised and that its residuals hold
    /// for them, without trusting the solve.
    ///
    /// It requires, in this order:
    ///
    /// 1. One finite, non-negative hub and authority score per node.
    /// 2. A finite, non-negative eigenvalue λ.
    /// 3. Each vector to sum to 1 within 4 n ε, for n nodes and the machine epsilon ε, unless
    ///    the graph is empty.
    /// 4. The residuals ‖AAᵀh − λh‖₂ and ‖AᵀAa − λa‖₂, recomputed by
    ///    [`brute_force::hits_residuals`], to be at most the claimed ones, each up to a
    ///    rounding allowance of 4 (d + 4) ε (λ ‖x‖₂ + r), for the sum d of the largest in- and
    ///    out-degree, the vector x and its claimed residual r.
    ///
    /// It does not confirm that λ is the largest eigenvalue, or a simple one, and it does not
    /// check the iteration count, which bounds nothing. It allocates a buffer per node.
    pub fn check_hits(self, result: &Hits) -> Result<(), HitsViolation> {
        let nodes = self.node_count() as usize;
        for (side, scores) in [(Side::Hubs, &result.hubs), (Side::Authorities, &result.authorities)] {
            if scores.len() != nodes {
                return Err(HitsViolation::Length {
                    side,
                    nodes,
                    length: scores.len(),
                });
            }
            // Written so that NaN fails it.
            if let Some(index) = scores.iter().position(|score| !(score.is_finite() && *score >= 0.0)) {
                return Err(HitsViolation::Score {
                    side,
                    node: NodeId::new(index as u32),
                });
            }
        }
        let eigenvalue = result.eigenvalue;
        let eigenvalue_valid = eigenvalue.is_finite() && eigenvalue >= 0.0;
        if !eigenvalue_valid {
            return Err(HitsViolation::Eigenvalue { eigenvalue });
        }
        if nodes == 0 {
            return Ok(());
        }
        for (side, scores) in [(Side::Hubs, &result.hubs), (Side::Authorities, &result.authorities)] {
            let sum: f64 = scores.iter().sum();
            if (sum - 1.0).abs() > 4.0 * nodes as f64 * f64::EPSILON {
                return Err(HitsViolation::Sum { side, sum });
            }
        }

        let degrees = largest_in_degree_and_out_degree(self);
        let found = brute_force::hits_residuals(self, &result.hubs, &result.authorities, eigenvalue);
        let sides = [
            (Side::Hubs, &result.hubs, result.hub_residual, found.hub),
            (
                Side::Authorities,
                &result.authorities,
                result.authority_residual,
                found.authority,
            ),
        ];
        for (side, scores, claimed, found) in sides {
            let norm = scores.iter().map(|score| score * score).sum::<f64>().sqrt();
            let allowance = 4.0 * (degrees + 4) as f64 * f64::EPSILON * (eigenvalue * norm + claimed);
            // Written so that a NaN claim fails it.
            let residual_holds = found <= claimed + allowance;
            if !residual_holds {
                return Err(HitsViolation::ResidualAboveClaim { side, claimed, found });
            }
        }
        Ok(())
    }
}

/// Returns the sum of the largest numbers of arcs into and out of one node of `links`,
/// counted along [`Links::arcs`].
fn largest_in_degree_and_out_degree(links: Links<'_>) -> usize {
    let nodes = links.node_count() as usize;
    let mut in_degrees = vec![0; nodes];
    let mut out_degrees = vec![0; nodes];
    for [tail, head] in links.arcs() {
        out_degrees[tail.index()] += 1;
        in_degrees[head.index()] += 1;
    }
    let largest = |degrees: Vec<usize>| degrees.into_iter().max().unwrap_or(0);
    largest(in_degrees) + largest(out_degrees)
}

/// The hub scores or the authority scores of a [`Hits`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Hubs,
    Authorities,
}

impl Display for Side {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Hubs => "hub",
            Self::Authorities => "authority",
        })
    }
}

/// The first reason [`Links::check_hits`] found that a [`Hits`] does not hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HitsViolation {
    /// The result does not have one score of this side per node.
    Length { side: Side, nodes: usize, length: usize },
    /// This node's score of this side is negative or not finite.
    Score { side: Side, node: NodeId },
    /// The eigenvalue is negative or not finite.
    Eigenvalue { eigenvalue: f64 },
    /// The scores of this side do not sum to 1.
    Sum { side: Side, sum: f64 },
    /// The recomputed residual of this side exceeds the claimed one by more than rounding.
    ResidualAboveClaim { side: Side, claimed: f64, found: f64 },
}

impl Display for HitsViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { side, nodes, length } => {
                write!(formatter, "the result has {length} {side} scores for {nodes} nodes")
            }
            Self::Score { side, node } => write!(
                formatter,
                "node {} has a {side} score that is negative or not finite",
                node.index()
            ),
            Self::Eigenvalue { eigenvalue } => {
                write!(formatter, "the eigenvalue {eigenvalue} is negative or not finite")
            }
            Self::Sum { side, sum } => write!(formatter, "the {side} scores sum to {sum}, not 1"),
            Self::ResidualAboveClaim { side, claimed, found } => write!(
                formatter,
                "the {side} scores have residual {found}, above the claimed {claimed}"
            ),
        }
    }
}

impl Error for HitsViolation {}
