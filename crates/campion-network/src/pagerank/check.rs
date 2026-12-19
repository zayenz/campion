//! The check of a [`PageRank`] against its input, which recomputes the residual from the
//! scores alone.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use super::{Dangling, Links, Options, PageRank, PageRankError, validate};

impl Links<'_> {
    /// Confirms that the residual and error bound of the PageRank `result` hold for its
    /// scores, without trusting the solve.
    ///
    /// It requires, in this order:
    ///
    /// 1. Valid `options` for these links.
    /// 2. One finite score per node.
    /// 3. The residual ‖x − (αPᵀx + (1−α)v)‖₁ of the scores x, recomputed by pushing each
    ///    arc's share along [`Links::arcs`], to be at most the claimed residual, up to a
    ///    rounding allowance of 8 (n + m) ε max(1, ‖x‖₁), for n nodes, m arcs and the
    ///    machine epsilon ε.
    /// 4. The error bound to be at least the claimed residual divided by 1 − α.
    ///
    /// It does not check [`PageRank::converged`] or the iteration count, which bound
    /// nothing. It allocates a buffer per node.
    pub fn check_pagerank(self, options: &Options<'_>, result: &PageRank) -> Result<(), PageRankViolation> {
        let nodes = self.node_count() as usize;
        let sum = validate(self.node_count(), options).map_err(PageRankViolation::Options)?;
        let scores = &result.scores;
        if scores.len() != nodes {
            return Err(PageRankViolation::Length {
                nodes,
                length: scores.len(),
            });
        }
        if let Some(index) = scores.iter().position(|score| !score.is_finite()) {
            return Err(PageRankViolation::NotFinite {
                node: NodeId::new(index as u32),
            });
        }

        let (found, arcs) = residual(self, options, scores, sum);
        let norm: f64 = scores.iter().map(|score| score.abs()).sum();
        let allowance = 8.0 * (nodes + arcs) as f64 * f64::EPSILON * norm.max(1.0);
        let residual_holds = found.is_finite()
            && (result.residual + allowance).is_finite()
            && result.residual >= 0.0
            && found <= result.residual + allowance;
        if !residual_holds {
            return Err(PageRankViolation::ResidualAboveClaim {
                claimed: result.residual,
                found,
            });
        }
        let needed = result.residual / (1.0 - options.alpha);
        let bound_holds = result.error_bound.is_finite() && result.error_bound >= needed;
        if !bound_holds {
            return Err(PageRankViolation::BoundBelowResidual {
                error_bound: result.error_bound,
                needed,
            });
        }
        Ok(())
    }
}

/// Returns the residual of `scores`, computed from the definition, and the number of
/// arcs.
fn residual(links: Links<'_>, options: &Options<'_>, scores: &[f64], sum: f64) -> (f64, usize) {
    let nodes = scores.len();
    let alpha = options.alpha;
    let mut out_degrees = vec![0_u64; nodes];
    let mut arcs = 0;
    for [tail, _] in links.arcs() {
        out_degrees[tail.index()] += 1;
        arcs += 1;
    }
    let uniform = 1.0 / nodes as f64;
    let jump = |node: usize| options.personalisation.map_or(uniform, |weights| weights[node] / sum);
    let dangling_mass: f64 = (scores.iter().zip(&out_degrees))
        .filter(|&(_, &degree)| degree == 0)
        .map(|(score, _)| score)
        .sum();

    let mut image: Vec<f64> = (0..nodes)
        .map(|node| {
            let dangling = match options.dangling {
                Dangling::Personalisation => jump(node),
                Dangling::Uniform => uniform,
            };
            alpha * dangling_mass * dangling + (1.0 - alpha) * jump(node)
        })
        .collect();
    for [tail, head] in links.arcs() {
        image[head.index()] += alpha * scores[tail.index()] / out_degrees[tail.index()] as f64;
    }
    let found = scores
        .iter()
        .zip(&image)
        .map(|(score, image)| (score - image).abs())
        .sum();
    (found, arcs)
}

/// The first reason [`Links::check_pagerank`] found that a [`PageRank`] does not hold.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PageRankViolation {
    /// The options are invalid for the input.
    Options(PageRankError),
    /// The result does not have one score per node.
    Length { nodes: usize, length: usize },
    /// This node's score is not finite.
    NotFinite { node: NodeId },
    /// The recomputed residual exceeds the claimed one by more than rounding.
    ResidualAboveClaim { claimed: f64, found: f64 },
    /// The error bound is below the claimed residual divided by 1 − α.
    BoundBelowResidual { error_bound: f64, needed: f64 },
}

impl Display for PageRankViolation {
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
            Self::BoundBelowResidual { error_bound, needed } => write!(
                formatter,
                "the error bound {error_bound} is below the residual's bound {needed}"
            ),
        }
    }
}

impl Error for PageRankViolation {}
