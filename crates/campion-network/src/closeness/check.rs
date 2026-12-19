//! The check of a [`Closeness`] against its instance, by a slower recomputation that shares
//! nothing with the solve but the instance.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{NodeId, Ratio};

use super::Closeness;
use crate::brute_force::DistanceMatrix;
use crate::distance::Instance;

impl Instance<'_> {
    /// Confirms that `closeness` agrees with a recomputation from every distance of this
    /// instance, which [`DistanceMatrix::of`] finds by the Floyd-Warshall algorithm.
    ///
    /// It requires, in this order:
    ///
    /// 1. One closeness and one harmonic closeness per node.
    /// 2. Each node's closeness to equal the recomputed exact value, in ascending id order.
    /// 3. Each node's harmonic closeness to lie within a relative n · 2⁻⁵⁰ of the
    ///    recomputed sum of 1 / d(u, v), in ascending id order. The solve and the
    ///    recomputation are each within n · 2⁻⁵² of the exact sum, as
    ///    [the module](super#the-measures) describes, so they agree well within that.
    /// 4. The distance total to equal the recomputed sum of every finite distance.
    ///
    /// No small certificate proves a closeness, so a pass means agreement with this
    /// recomputation, not a proof independent of it. It takes O(n³) time and O(n²) space,
    /// so it suits small and medium graphs and tests.
    pub fn check_closeness(&self, closeness: &Closeness) -> Result<(), ClosenessViolation> {
        let nodes = self.node_count() as usize;
        let (claimed, claimed_harmonic) = (closeness.as_slice(), closeness.harmonic());
        if claimed.len() != nodes {
            return Err(ClosenessViolation::Length {
                nodes,
                length: claimed.len(),
            });
        }
        if claimed_harmonic.len() != nodes {
            return Err(ClosenessViolation::HarmonicLength {
                nodes,
                length: claimed_harmonic.len(),
            });
        }

        let matrix = DistanceMatrix::of(self);
        let exact = matrix.closeness();
        if let Some(index) = (claimed.iter().zip(&exact)).position(|(claimed, exact)| claimed != exact) {
            return Err(ClosenessViolation::ClosenessMismatch {
                node: NodeId::new(index as u32),
                claimed: claimed[index],
                found: exact[index],
            });
        }

        let harmonic = harmonic_closeness(&matrix);
        let tolerance = nodes as f64 * 2f64.powi(-50);
        // Written so that a NaN claim fails it.
        let agrees = |(claimed, found): (&f64, &f64)| (claimed - found).abs() <= tolerance * found;
        if let Some(index) = (claimed_harmonic.iter().zip(&harmonic)).position(|pair| !agrees(pair)) {
            return Err(ClosenessViolation::HarmonicMismatch {
                node: NodeId::new(index as u32),
                claimed: claimed_harmonic[index],
                found: harmonic[index],
            });
        }

        let found = distance_total(&matrix);
        if closeness.distance_total() != found {
            return Err(ClosenessViolation::DistanceTotalMismatch {
                claimed: closeness.distance_total(),
                found,
            });
        }
        Ok(())
    }
}

/// Returns each node's harmonic closeness from `matrix`, summed over the nodes that reach
/// it in ascending id order.
fn harmonic_closeness(matrix: &DistanceMatrix) -> Vec<f64> {
    let nodes = || (0..matrix.node_count()).map(NodeId::new);
    nodes()
        .map(|to| {
            nodes()
                .filter(|&from| from != to)
                .filter_map(|from| matrix.distance(from, to))
                .map(|distance| 1.0 / distance as f64)
                .sum()
        })
        .collect()
}

/// Returns the sum of every finite distance in `matrix`, over ordered pairs; a node's
/// distance to itself is 0.
fn distance_total(matrix: &DistanceMatrix) -> u128 {
    let nodes = || (0..matrix.node_count()).map(NodeId::new);
    nodes()
        .flat_map(|from| nodes().filter_map(move |to| matrix.distance(from, to)))
        .map(u128::from)
        .sum()
}

/// The first reason [`Instance::check_closeness`] found that a [`Closeness`] disagrees
/// with its recomputation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ClosenessViolation {
    /// The result does not have one closeness per node.
    Length { nodes: usize, length: usize },
    /// The result does not have one harmonic closeness per node.
    HarmonicLength { nodes: usize, length: usize },
    /// This node's closeness is not the recomputed one.
    ClosenessMismatch { node: NodeId, claimed: Ratio, found: Ratio },
    /// This node's harmonic closeness is farther from the recomputed one than rounding
    /// allows.
    HarmonicMismatch { node: NodeId, claimed: f64, found: f64 },
    /// The distance total is not the recomputed one.
    DistanceTotalMismatch { claimed: u128, found: u128 },
}

impl Display for ClosenessViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { nodes, length } => {
                write!(formatter, "the result has {length} closeness values for {nodes} nodes")
            }
            Self::HarmonicLength { nodes, length } => {
                write!(
                    formatter,
                    "the result has {length} harmonic closeness values for {nodes} nodes"
                )
            }
            Self::ClosenessMismatch { node, claimed, found } => write!(
                formatter,
                "node {} has closeness {found}, not the claimed {claimed}",
                node.index()
            ),
            Self::HarmonicMismatch { node, claimed, found } => write!(
                formatter,
                "node {} has harmonic closeness {found}, not the claimed {claimed}",
                node.index()
            ),
            Self::DistanceTotalMismatch { claimed, found } => {
                write!(formatter, "the distance total is {found}, not the claimed {claimed}")
            }
        }
    }
}

impl Error for ClosenessViolation {}
