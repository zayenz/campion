//! The check of a [`Katz`] against its input, which recomputes the residual from the
//! scores alone.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use super::{Katz, KatzError, Options, attenuation, largest_magnitude, validate};
use crate::brute_force;
use crate::pagerank::Links;

impl Links<'_> {
    /// Confirms that the residual and error bound of the Katz `result` hold for its scores,
    /// without trusting the solve.
    ///
    /// It requires, in this order:
    ///
    /// 1. Valid `options`.
    /// 2. One finite score per node.
    /// 3. The residual ‖x − (αAᵀx + β1)‖∞ of the scores x, recomputed by
    ///    [`brute_force::katz_residual`], to be at most the claimed residual, up to a rounding
    ///    allowance of 4 (d + 2) ε ((1 + αd) ‖x‖∞ + |β|), for the largest in-degree d and the
    ///    machine epsilon ε.
    /// 4. An error bound of at least the claimed residual divided by 1 − αd when αd < 1, and
    ///    no error bound otherwise.
    ///
    /// It does not check the iteration count, which bounds nothing. It allocates a buffer
    /// per node.
    pub fn check_katz(self, options: &Options, result: &Katz) -> Result<(), KatzViolation> {
        validate(options).map_err(KatzViolation::Options)?;
        let nodes = self.node_count() as usize;
        let scores = &result.scores;
        if scores.len() != nodes {
            return Err(KatzViolation::Length {
                nodes,
                length: scores.len(),
            });
        }
        if let Some(index) = scores.iter().position(|score| !score.is_finite()) {
            return Err(KatzViolation::NotFinite {
                node: NodeId::new(index as u32),
            });
        }

        let largest_in_degree = largest_in_degree(self);
        let attenuation = attenuation(options.alpha, largest_in_degree);
        let found = brute_force::katz_residual(self, options, scores);
        let largest = largest_magnitude(scores);
        let scale = (1.0 + attenuation) * largest + options.beta.abs();
        let allowance = 4.0 * (largest_in_degree + 2) as f64 * f64::EPSILON * scale;
        // Each comparison is written so that a NaN claim fails it.
        let residual_holds = found <= result.residual + allowance;
        if !residual_holds {
            return Err(KatzViolation::ResidualAboveClaim {
                claimed: result.residual,
                found,
            });
        }
        if attenuation >= 1.0 {
            return match result.error_bound {
                None => Ok(()),
                Some(error_bound) => Err(KatzViolation::BoundWithoutGuarantee { error_bound }),
            };
        }
        let needed = result.residual / (1.0 - attenuation);
        let bound_holds = result.error_bound.is_some_and(|bound| bound >= needed);
        if !bound_holds {
            return Err(KatzViolation::BoundBelowResidual {
                error_bound: result.error_bound,
                needed,
            });
        }
        Ok(())
    }
}

/// Returns the largest number of arcs into one node of `links`, counted along
/// [`Links::arcs`].
fn largest_in_degree(links: Links<'_>) -> usize {
    let mut in_degrees = vec![0; links.node_count() as usize];
    for [_, head] in links.arcs() {
        in_degrees[head.index()] += 1;
    }
    in_degrees.into_iter().max().unwrap_or(0)
}

/// The first reason [`Links::check_katz`] found that a [`Katz`] does not hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum KatzViolation {
    /// The options are invalid.
    Options(KatzError),
    /// The result does not have one score per node.
    Length { nodes: usize, length: usize },
    /// This node's score is not finite.
    NotFinite { node: NodeId },
    /// The recomputed residual exceeds the claimed one by more than rounding.
    ResidualAboveClaim { claimed: f64, found: f64 },
    /// α times the largest in-degree is below one, and the error bound is missing or
    /// below the claimed residual divided by one minus that.
    BoundBelowResidual { error_bound: Option<f64>, needed: f64 },
    /// α times the largest in-degree is at least one, so no error bound follows from the
    /// residual, and the result claims one.
    BoundWithoutGuarantee { error_bound: f64 },
}

impl Display for KatzViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Options(error) => write!(formatter, "{error}"),
            Self::Length { nodes, length } => write!(formatter, "the result has {length} scores for {nodes} nodes"),
            Self::NotFinite { node } => write!(formatter, "node {} has a score that is not finite", node.index()),
            Self::ResidualAboveClaim { claimed, found } => {
                write!(
                    formatter,
                    "the scores have residual {found}, above the claimed {claimed}"
                )
            }
            Self::BoundBelowResidual {
                error_bound: Some(error_bound),
                needed,
            } => write!(
                formatter,
                "the error bound {error_bound} is below the residual's bound {needed}"
            ),
            Self::BoundBelowResidual {
                error_bound: None,
                needed,
            } => write!(
                formatter,
                "the result has no error bound, and the residual gives {needed}"
            ),
            Self::BoundWithoutGuarantee { error_bound } => write!(
                formatter,
                "the result claims the error bound {error_bound}, but alpha times the largest in-degree is at least 1"
            ),
        }
    }
}

impl Error for KatzViolation {}
