//! The check of a [`Diameter`] against its graph, which shares only the searches with the
//! solve.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{BfsWorkspace, NodeId, SimpleGraph};

use super::{BoundLog, Diameter, search};

/// Confirms that `diameter` is the diameter of `graph`, without trusting the solve.
///
/// It requires, in this order:
///
/// 1. Every node that the result names to be a node of the graph.
/// 2. The witness pair's distance, by one search from its first node, to be exactly the
///    length. So no diameter is shorter.
/// 3. A centre that reaches every node, a threshold of at most half the length, and a
///    log entry for every node farther from the centre than the threshold.
/// 4. A search from each logged node to give exactly its logged eccentricity, at most
///    the length. Two nodes within the threshold of the centre are at most twice the
///    threshold apart, and every other pair holds a logged node, so no two nodes are
///    farther apart than the length.
///
/// It allocates buffers for its searches and for the nodes the log must cover.
pub fn check(graph: &SimpleGraph, diameter: &Diameter) -> Result<(), DiameterViolation> {
    confirm_nodes(graph, diameter)?;
    let mut workspace = BfsWorkspace::new();
    let [from, to] = diameter.witness;
    workspace.search(graph, from);
    let found = workspace.level(to).map(u64::from);
    if found != Some(diameter.length) {
        return Err(DiameterViolation::WitnessDistance {
            length: diameter.length,
            found,
        });
    }
    let log = &diameter.certificate;
    confirm_coverage(graph, diameter.length, log, &mut workspace)?;
    confirm_eccentricities(graph, diameter.length, log, &mut workspace)
}

/// Confirms that the witness pair, the centre and every logged node are nodes of
/// `graph`.
fn confirm_nodes(graph: &SimpleGraph, diameter: &Diameter) -> Result<(), DiameterViolation> {
    let log = &diameter.certificate;
    let named = (diameter.witness.iter().copied())
        .chain([log.centre])
        .chain(log.eccentricities.iter().map(|entry| entry.node));
    for node in named {
        if node.index() >= graph.node_count() as usize {
            return Err(DiameterViolation::UnknownNode { node });
        }
    }
    Ok(())
}

/// Confirms step 3 of [`check`]: the centre reaches every node, the threshold is at most
/// half the length, and the log covers every node beyond the threshold.
fn confirm_coverage(
    graph: &SimpleGraph,
    length: u64,
    log: &BoundLog,
    workspace: &mut BfsWorkspace,
) -> Result<(), DiameterViolation> {
    let source = log.centre;
    workspace.search(graph, source);
    let mut needs_entry = vec![false; graph.node_count() as usize];
    for (index, needs) in needs_entry.iter_mut().enumerate() {
        let node = NodeId::new(index as u32);
        let distance = workspace
            .level(node)
            .ok_or(DiameterViolation::Unreached { source, node })?;
        *needs = u64::from(distance) > log.threshold;
    }
    if log.threshold.checked_mul(2).is_none_or(|bound| bound > length) {
        return Err(DiameterViolation::ThresholdAboveHalf {
            threshold: log.threshold,
            length,
        });
    }
    for entry in &log.eccentricities {
        needs_entry[entry.node.index()] = false;
    }
    match needs_entry.iter().position(|&needs| needs) {
        Some(index) => Err(DiameterViolation::Uncovered {
            node: NodeId::new(index as u32),
        }),
        None => Ok(()),
    }
}

/// Confirms step 4 of [`check`]: each logged eccentricity is the node's own, and at most
/// the length.
fn confirm_eccentricities(
    graph: &SimpleGraph,
    length: u64,
    log: &BoundLog,
    workspace: &mut BfsWorkspace,
) -> Result<(), DiameterViolation> {
    for entry in &log.eccentricities {
        let found = search(workspace, graph, entry.node).eccentricity;
        if found != entry.eccentricity {
            return Err(DiameterViolation::EccentricityMismatch {
                node: entry.node,
                logged: entry.eccentricity,
                found,
            });
        }
        if found > length {
            return Err(DiameterViolation::EccentricityAboveLength {
                node: entry.node,
                eccentricity: found,
                length,
            });
        }
    }
    Ok(())
}

/// The first reason [`check`] found that a [`Diameter`] is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiameterViolation {
    /// The result names a node that the graph does not have.
    UnknownNode { node: NodeId },
    /// The distance between the witness pair, or `None` if they are not connected, is not
    /// the length.
    WitnessDistance { length: u64, found: Option<u64> },
    /// A search from `source` does not reach `node`.
    Unreached { source: NodeId, node: NodeId },
    /// Twice the threshold is above the length.
    ThresholdAboveHalf { threshold: u64, length: u64 },
    /// This node is farther from the centre than the threshold and has no log entry.
    Uncovered { node: NodeId },
    /// This node's eccentricity is not the one logged.
    EccentricityMismatch { node: NodeId, logged: u64, found: u64 },
    /// This node's eccentricity is above the length, so some pair is farther apart.
    EccentricityAboveLength {
        node: NodeId,
        eccentricity: u64,
        length: u64,
    },
}

impl Display for DiameterViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::WitnessDistance { length, found } => match found {
                Some(found) => write!(formatter, "the witness pair is {found} apart, not {length}"),
                None => write!(
                    formatter,
                    "the witness pair is not connected, so it is not {length} apart"
                ),
            },
            Self::Unreached { source, node } => {
                write!(
                    formatter,
                    "node {} does not reach node {}",
                    source.index(),
                    node.index()
                )
            }
            Self::ThresholdAboveHalf { threshold, length } => {
                write!(formatter, "the threshold {threshold} is above half the length {length}")
            }
            Self::Uncovered { node } => write!(
                formatter,
                "node {} is beyond the threshold and has no logged eccentricity",
                node.index()
            ),
            Self::EccentricityMismatch { node, logged, found } => write!(
                formatter,
                "node {} has eccentricity {found}, not the logged {logged}",
                node.index()
            ),
            Self::EccentricityAboveLength {
                node,
                eccentricity,
                length,
            } => write!(
                formatter,
                "node {} has eccentricity {eccentricity}, above the length {length}",
                node.index()
            ),
        }
    }
}

impl Error for DiameterViolation {}
