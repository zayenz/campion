//! The check of [`Eccentricities`] against their instance, which shares only the searches
//! with the solve.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::NodeId;

use super::Eccentricities;
use crate::distance::{Instance, Reach, SearchWorkspace};

impl Instance<'_> {
    /// Confirms that `eccentricities` are those of this instance, without trusting the
    /// solve.
    ///
    /// It requires, in this order:
    ///
    /// 1. One eccentricity per node, and only nodes of the instance as sources.
    /// 2. On a graph, a search from each source, in order, that reaches every node. Each
    ///    search from v, with eccentricity e(v), bounds every node w by
    ///    max(d(v, w), e(v) − d(v, w)) ≤ e(w) ≤ e(v) + d(v, w).
    /// 3. On a graph, a search from every node whose bounds still differ, in ascending id
    ///    order, that reaches every node and tightens the bounds in turn. On a digraph, a
    ///    search from every node, in ascending id order, that reaches every node.
    /// 4. Each node's eccentricity to equal its bounds, which now meet, in ascending id
    ///    order.
    ///
    /// The sources only choose where the searches start: wrong ones cost extra searches,
    /// and cannot make wrong eccentricities pass. It allocates buffers per node.
    pub fn check_eccentricities(&self, eccentricities: &Eccentricities) -> Result<(), EccentricityViolation> {
        let nodes = self.node_count() as usize;
        let claimed = eccentricities.as_slice();
        if claimed.len() != nodes {
            return Err(EccentricityViolation::Length {
                nodes,
                length: claimed.len(),
            });
        }
        if let Some(&node) = (eccentricities.sources.iter()).find(|node| node.index() >= nodes) {
            return Err(EccentricityViolation::UnknownSource { node });
        }
        let exact = if self.is_directed() {
            every_eccentricity(self)?
        } else {
            bounded_eccentricities(self, &eccentricities.sources)?
        };
        let mismatch = (claimed.iter().zip(&exact)).position(|(claimed, exact)| claimed != exact);
        match mismatch {
            Some(index) => Err(EccentricityViolation::EccentricityMismatch {
                node: NodeId::new(index as u32),
                claimed: claimed[index],
                found: exact[index],
            }),
            None => Ok(()),
        }
    }
}

/// Returns the eccentricity of every node of `instance` by a search from each.
fn every_eccentricity(instance: &Instance<'_>) -> Result<Vec<u64>, EccentricityViolation> {
    let mut workspace = SearchWorkspace::new();
    (0..instance.node_count())
        .map(|source| Ok(confirm_reach(instance, &mut workspace, NodeId::new(source))?.eccentricity))
        .collect()
}

/// Returns the eccentricity of every node of the graph of `instance`, by Takes-Kosters
/// bounds from a search from each of `sources` and then from every node whose bounds
/// still differ.
fn bounded_eccentricities(instance: &Instance<'_>, sources: &[NodeId]) -> Result<Vec<u64>, EccentricityViolation> {
    let nodes = instance.node_count() as usize;
    let mut bounds = Bounds {
        lower: vec![0; nodes],
        upper: vec![u64::MAX; nodes],
    };
    let mut workspace = SearchWorkspace::new();
    for &source in sources {
        let reach = confirm_reach(instance, &mut workspace, source)?;
        bounds.tighten(&workspace, reach.eccentricity);
    }
    for source in (0..nodes as u32).map(NodeId::new) {
        if !bounds.is_exact(source) {
            let reach = confirm_reach(instance, &mut workspace, source)?;
            bounds.tighten(&workspace, reach.eccentricity);
        }
    }
    Ok(bounds.lower)
}

/// Searches from `source` and returns its reach if it reaches every node, or the first
/// node it does not reach.
fn confirm_reach(
    instance: &Instance<'_>,
    workspace: &mut SearchWorkspace,
    source: NodeId,
) -> Result<Reach, EccentricityViolation> {
    let nodes = instance.node_count();
    let reach = workspace.search(instance, source);
    if reach.reached == nodes {
        return Ok(reach);
    }
    let node = (0..nodes)
        .map(NodeId::new)
        .find(|&node| workspace.distance(node).is_none())
        .expect("some node was not reached");
    Err(EccentricityViolation::Unreached { source, node })
}

/// Each node's lower and upper bound on its eccentricity.
struct Bounds {
    lower: Vec<u64>,
    upper: Vec<u64>,
}

impl Bounds {
    /// Returns whether the bounds of `node` meet, so that they are its eccentricity.
    fn is_exact(&self, node: NodeId) -> bool {
        self.lower[node.index()] == self.upper[node.index()]
    }

    /// Tightens every node's bounds by the search in `workspace`, from a source of
    /// `eccentricity` that reached every node.
    fn tighten(&mut self, workspace: &SearchWorkspace, eccentricity: u64) {
        let pairs = self.lower.iter_mut().zip(&mut self.upper);
        for (index, (lower, upper)) in pairs.enumerate() {
            let distance = workspace
                .distance(NodeId::new(index as u32))
                .expect("the search reached every node");
            // The source's eccentricity is its largest distance, so the difference is not
            // negative, and every distance is below 2⁶², so the sum cannot overflow.
            *lower = (*lower).max(distance).max(eccentricity - distance);
            *upper = (*upper).min(eccentricity + distance);
        }
    }
}

/// The first reason [`Instance::check_eccentricities`] found that [`Eccentricities`] are
/// wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EccentricityViolation {
    /// The result does not have one eccentricity per node.
    Length { nodes: usize, length: usize },
    /// The result names a source that the instance does not have.
    UnknownSource { node: NodeId },
    /// A search from `source` does not reach `node`, so some eccentricity is infinite.
    Unreached { source: NodeId, node: NodeId },
    /// This node's eccentricity is not the one claimed.
    EccentricityMismatch { node: NodeId, claimed: u64, found: u64 },
}

impl Display for EccentricityViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { nodes, length } => {
                write!(formatter, "the result has {length} eccentricities for {nodes} nodes")
            }
            Self::UnknownSource { node } => write!(formatter, "the graph has no source node {}", node.index()),
            Self::Unreached { source, node } => write!(
                formatter,
                "node {} does not reach node {}, so some eccentricity is infinite",
                source.index(),
                node.index()
            ),
            Self::EccentricityMismatch { node, claimed, found } => write!(
                formatter,
                "node {} has eccentricity {found}, not the claimed {claimed}",
                node.index()
            ),
        }
    }
}

impl Error for EccentricityViolation {}
