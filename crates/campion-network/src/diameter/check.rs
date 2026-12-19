//! The check of a [`Diameter`] against its instance, which shares only the searches with
//! the solve.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use super::{BoundLog, Certificate, Diameter, NodeEccentricity};
use crate::distance::{Instance, SearchWorkspace};

impl Instance<'_> {
    /// Confirms that `diameter` is the diameter of this instance, without trusting the
    /// solve.
    ///
    /// It requires, in this order:
    ///
    /// 1. Every node that the result names to be a node of the instance.
    /// 2. The witness pair's distance, by one search from its first node, to be exactly the
    ///    length. So no diameter is shorter.
    /// 3. For a [`Certificate::Fringe`], an undirected instance, a centre that reaches every
    ///    node, a threshold of at most half the length, and a log entry for every node
    ///    farther from the centre than the threshold.
    /// 4. For a [`Certificate::Fringe`], a search from each logged node to give exactly its
    ///    logged eccentricity, at most the length. Two nodes within the threshold of the
    ///    centre are at most twice the threshold apart, and every other pair holds a logged
    ///    node, so no two nodes are farther apart than the length.
    /// 5. For a [`Certificate::Exhaustive`], a search from every node that reaches every
    ///    node within the length.
    ///
    /// It allocates buffers for its searches and for the nodes the log must cover.
    pub fn check_diameter(&self, diameter: &Diameter) -> Result<(), DiameterViolation> {
        confirm_nodes(self, diameter)?;
        let mut workspace = SearchWorkspace::new();
        let [from, to] = diameter.witness;
        workspace.search(self, from);
        let found = workspace.distance(to);
        if found != Some(diameter.length) {
            return Err(DiameterViolation::WitnessDistance {
                length: diameter.length,
                found,
            });
        }
        match &diameter.certificate {
            Certificate::Fringe(log) => {
                if self.is_directed() {
                    return Err(DiameterViolation::FringeOnDigraph);
                }
                confirm_coverage(self, diameter.length, log, &mut workspace)?;
                confirm_eccentricities(self, diameter.length, log, &mut workspace)
            }
            Certificate::Exhaustive => confirm_every_eccentricity(self, diameter.length, &mut workspace),
        }
    }
}

/// Confirms that the witness pair, the centre and every logged node are nodes of
/// `instance`.
fn confirm_nodes(instance: &Instance<'_>, diameter: &Diameter) -> Result<(), DiameterViolation> {
    let (centre, logged): (Option<NodeId>, &[NodeEccentricity]) = match &diameter.certificate {
        Certificate::Fringe(log) => (Some(log.centre), &log.eccentricities),
        Certificate::Exhaustive => (None, &[]),
    };
    let named = (diameter.witness.iter().copied())
        .chain(centre)
        .chain(logged.iter().map(|entry| entry.node));
    for node in named {
        if node.index() >= instance.node_count() as usize {
            return Err(DiameterViolation::UnknownNode { node });
        }
    }
    Ok(())
}

/// Confirms step 3 of [`Instance::check_diameter`]: the centre reaches every node, the
/// threshold is at most half the length, and the log covers every node beyond the
/// threshold.
fn confirm_coverage(
    instance: &Instance<'_>,
    length: u64,
    log: &BoundLog,
    workspace: &mut SearchWorkspace,
) -> Result<(), DiameterViolation> {
    let source = log.centre;
    workspace.search(instance, source);
    let mut needs_entry = vec![false; instance.node_count() as usize];
    for (index, needs) in needs_entry.iter_mut().enumerate() {
        let node = NodeId::new(index as u32);
        let distance = workspace
            .distance(node)
            .ok_or(DiameterViolation::Unreached { source, node })?;
        *needs = distance > log.threshold;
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

/// Confirms step 4 of [`Instance::check_diameter`]: each logged eccentricity is the
/// node's own, and at most the length.
fn confirm_eccentricities(
    instance: &Instance<'_>,
    length: u64,
    log: &BoundLog,
    workspace: &mut SearchWorkspace,
) -> Result<(), DiameterViolation> {
    for entry in &log.eccentricities {
        let found = workspace.search(instance, entry.node).eccentricity;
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

/// Confirms step 5 of [`Instance::check_diameter`]: every node reaches every other within
/// the length.
fn confirm_every_eccentricity(
    instance: &Instance<'_>,
    length: u64,
    workspace: &mut SearchWorkspace,
) -> Result<(), DiameterViolation> {
    let nodes = instance.node_count();
    for source in (0..nodes).map(NodeId::new) {
        let reach = workspace.search(instance, source);
        if reach.reached < nodes {
            let node = (0..nodes)
                .map(NodeId::new)
                .find(|&node| workspace.distance(node).is_none())
                .expect("some node was not reached");
            return Err(DiameterViolation::Unreached { source, node });
        }
        if reach.eccentricity > length {
            return Err(DiameterViolation::EccentricityAboveLength {
                node: source,
                eccentricity: reach.eccentricity,
                length,
            });
        }
    }
    Ok(())
}

/// The first reason [`Instance::check_diameter`] found that a [`Diameter`] is wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiameterViolation {
    /// The result names a node that the instance does not have.
    UnknownNode { node: NodeId },
    /// The distance from the witness pair's first node to its second, or `None` if it is
    /// not reached, is not the length.
    WitnessDistance { length: u64, found: Option<u64> },
    /// A [`Certificate::Fringe`] proves nothing on a digraph, whose distances to the
    /// centre the triangle inequality does not bound.
    FringeOnDigraph,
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
                    "the witness pair's first node does not reach its second, so they are not {length} apart"
                ),
            },
            Self::FringeOnDigraph => write!(formatter, "a bound log proves nothing on a digraph"),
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
