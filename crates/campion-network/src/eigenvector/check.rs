//! The check of an [`Eigenvector`] against its input, which recomputes the eigenvalue and
//! the residual from the scores alone.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{NodeId, components};

use super::{Eigenvector, EigenvectorError};
use crate::pagerank::Links;

impl Links<'_> {
    /// Confirms that the scores of `result` are a positive unit vector and that its
    /// eigenvalue and residual are those of the scores, without trusting the solve, and
    /// returns the residual it recomputed.
    ///
    /// It requires, in this order:
    ///
    /// 1. The links of a connected graph with at least one node, which
    ///    [`components`] confirms.
    /// 2. One positive, finite score per node.
    /// 3. A norm ‖x‖₂ of the scores x within δ of 1, for the rounding allowance
    ///    δ = 4 (n + d + 4) ε, for n nodes, the largest number d of arcs into one node and
    ///    the machine epsilon ε.
    /// 4. The claimed eigenvalue within δ (λ + r) of the Rayleigh quotient λ = xᵀAx / xᵀx,
    ///    where Ax is pushed along [`Links::arcs`] in a loop of its own, and r is the
    ///    residual ‖Ax − λx‖₂.
    /// 5. The claimed residual within δ (λ + r) of r.
    ///
    /// A small residual confirms that the scores nearly satisfy Ax = λx, not that they are
    /// near the exact centrality: that distance also depends on the gap between λ and the
    /// rest of the spectrum, which neither the solve nor the check knows. It does not check
    /// the iteration count or whether the solve converged, so an unconverged result passes
    /// or fails on the same terms. It allocates buffers per node.
    pub fn check_eigenvector(self, result: &Eigenvector) -> Result<f64, EigenvectorViolation> {
        confirm_connected_graph(self)?;
        let nodes = self.node_count() as usize;
        let scores = &result.scores;
        if scores.len() != nodes {
            return Err(EigenvectorViolation::Length {
                nodes,
                length: scores.len(),
            });
        }
        // Written so that NaN fails it.
        if let Some(index) = scores.iter().position(|score| !(score.is_finite() && *score > 0.0)) {
            return Err(EigenvectorViolation::Score {
                node: NodeId::new(index as u32),
            });
        }

        let (product, largest_in_degree) = product_and_largest_in_degree(self, scores);
        let allowance = 4.0 * (nodes + largest_in_degree + 4) as f64 * f64::EPSILON;
        let squared_norm: f64 = scores.iter().map(|score| score * score).sum();
        let norm = squared_norm.sqrt();
        // Each comparison is written so that a NaN claim fails it.
        let normalised = (norm - 1.0).abs() <= allowance;
        if !normalised {
            return Err(EigenvectorViolation::Norm { norm });
        }
        let quotient: f64 = scores
            .iter()
            .zip(&product)
            .map(|(score, product)| score * product)
            .sum();
        let eigenvalue = quotient / squared_norm;
        let squared_residual: f64 = (scores.iter().zip(&product))
            .map(|(score, product)| (product - eigenvalue * score).powi(2))
            .sum();
        let residual = squared_residual.sqrt();
        let difference_allowed = allowance * (eigenvalue + residual);
        let eigenvalue_matches = (result.eigenvalue - eigenvalue).abs() <= difference_allowed;
        if !eigenvalue_matches {
            return Err(EigenvectorViolation::EigenvalueMismatch {
                claimed: result.eigenvalue,
                found: eigenvalue,
            });
        }
        let residual_matches = (result.residual - residual).abs() <= difference_allowed;
        if !residual_matches {
            return Err(EigenvectorViolation::ResidualMismatch {
                claimed: result.residual,
                found: residual,
            });
        }
        Ok(residual)
    }
}

/// Confirms that `links` are those of a connected graph with at least one node, which
/// has an eigenvector centrality.
fn confirm_connected_graph(links: Links<'_>) -> Result<(), EigenvectorViolation> {
    let reason = match links {
        Links::Directed(_) => EigenvectorError::Directed,
        Links::Undirected(graph) => match components(graph).count {
            0 => EigenvectorError::Empty,
            1 => return Ok(()),
            _ => EigenvectorError::Disconnected,
        },
    };
    Err(EigenvectorViolation::NoCentrality(reason))
}

/// Returns Ax for the adjacency matrix A of `links` and the vector x of `scores`, pushing
/// each arc of [`Links::arcs`] in turn, and the largest number of arcs into one node.
fn product_and_largest_in_degree(links: Links<'_>, scores: &[f64]) -> (Vec<f64>, usize) {
    let nodes = links.node_count() as usize;
    let mut product = vec![0.0; nodes];
    let mut in_degrees = vec![0; nodes];
    for [tail, head] in links.arcs() {
        product[head.index()] += scores[tail.index()];
        in_degrees[head.index()] += 1;
    }
    (product, in_degrees.into_iter().max().unwrap_or(0))
}

/// The first reason [`Links::check_eigenvector`] found that an [`Eigenvector`] does not
/// hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum EigenvectorViolation {
    /// The links have no eigenvector centrality, for this reason.
    NoCentrality(EigenvectorError),
    /// The result does not have one score per node.
    Length { nodes: usize, length: usize },
    /// This node's score is not positive or not finite.
    Score { node: NodeId },
    /// The scores' norm is not 1 within rounding.
    Norm { norm: f64 },
    /// The claimed eigenvalue is not the Rayleigh quotient of the scores within rounding.
    EigenvalueMismatch { claimed: f64, found: f64 },
    /// The claimed residual is not that of the scores within rounding.
    ResidualMismatch { claimed: f64, found: f64 },
}

impl Display for EigenvectorViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCentrality(reason) => write!(formatter, "{reason}"),
            Self::Length { nodes, length } => write!(formatter, "the result has {length} scores for {nodes} nodes"),
            Self::Score { node } => write!(
                formatter,
                "node {} has a score that is not positive or not finite",
                node.index()
            ),
            Self::Norm { norm } => write!(formatter, "the scores have norm {norm}, not 1"),
            Self::EigenvalueMismatch { claimed, found } => write!(
                formatter,
                "the scores have eigenvalue {found}, not the claimed {claimed}"
            ),
            Self::ResidualMismatch { claimed, found } => {
                write!(formatter, "the scores have residual {found}, not the claimed {claimed}")
            }
        }
    }
}

impl Error for EigenvectorViolation {}
