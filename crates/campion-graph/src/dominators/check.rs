use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::Instance;
use crate::{EdgeId, NodeId};

impl Instance<'_> {
    /// Checks that `immediate_dominators`, indexed by [`NodeId`] with `None` for the root
    /// and for nodes claimed unreachable, is the dominator tree of what the instance's
    /// view shows, with `order` as a low-high order of it. A hidden edge supports
    /// nothing, so a hidden node can only be claimed unreachable. The [module documentation](super#checking) gives the
    /// conditions and says why they suffice. This takes O(n + m) time and computes no
    /// dominators.
    pub fn check_low_high(&self, immediate_dominators: &[Option<NodeId>], order: &[NodeId]) -> Result<(), Violation> {
        self.confirm_dominator_entries(immediate_dominators)?;
        let positions = self.confirmed_positions(immediate_dominators, order)?;
        let sizes = confirm_preorder(immediate_dominators, order)?;
        let tree = ClaimedTree {
            parents: immediate_dominators,
            positions,
            sizes,
        };
        self.confirm_arcs(&tree)
    }

    /// Confirms that there is an entry per node, that the root has no dominator and that
    /// every claimed dominator is a node.
    fn confirm_dominator_entries(&self, immediate_dominators: &[Option<NodeId>]) -> Result<(), Violation> {
        let nodes = self.graph.node_count();
        if immediate_dominators.len() != nodes as usize {
            return Err(Violation::EntryCount {
                nodes,
                entries: immediate_dominators.len(),
            });
        }
        if immediate_dominators[self.root.index()].is_some() {
            return Err(Violation::RootHasDominator);
        }
        match immediate_dominators
            .iter()
            .flatten()
            .find(|node| node.index() >= nodes as usize)
        {
            Some(&node) => Err(Violation::UnknownNode { node }),
            None => Ok(()),
        }
    }

    /// Returns each node's position in `order`, if the order starts at the root and holds
    /// each node of the claimed tree exactly once and nothing else.
    fn confirmed_positions(
        &self,
        immediate_dominators: &[Option<NodeId>],
        order: &[NodeId],
    ) -> Result<Vec<Option<u32>>, Violation> {
        if order.first() != Some(&self.root) {
            return Err(Violation::RootNotFirst);
        }
        let mut positions = vec![None; immediate_dominators.len()];
        for (position, &node) in order.iter().enumerate() {
            let slot = positions.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
            if slot.replace(position as u32).is_some() {
                return Err(Violation::RepeatedNode { node });
            }
            if node != self.root && immediate_dominators[node.index()].is_none() {
                return Err(Violation::UnreachableInOrder { node });
            }
        }
        let is_missing = |(node, dominator): (usize, &Option<NodeId>)| dominator.is_some() && positions[node].is_none();
        match immediate_dominators.iter().enumerate().position(is_missing) {
            Some(node) => Err(Violation::MissingNode {
                node: NodeId::new(node as u32),
            }),
            None => Ok(positions),
        }
    }

    /// Confirms that every visible arc from a node of the tree satisfies the parent property, and
    /// that every node of the tree but the root has the arcs that make the order low-high.
    fn confirm_arcs(&self, tree: &ClaimedTree<'_>) -> Result<(), Violation> {
        let mut supports = vec![Support::default(); tree.parents.len()];
        for (edge, &[tail, head]) in (0..).map(EdgeId::new).zip(self.graph.edges()) {
            if !self.view.shows_edge(edge, [tail, head]) {
                continue;
            }
            let Some(tail_position) = tree.positions[tail.index()] else {
                continue;
            };
            if head == self.root {
                continue;
            }
            let (Some(head_position), Some(parent)) = (tree.positions[head.index()], tree.parents[head.index()]) else {
                return Err(Violation::ArcIntoUnreachable { edge });
            };
            if !tree.is_ancestor(parent, tail) {
                return Err(Violation::ParentNotAncestor { edge });
            }
            let support = &mut supports[head.index()];
            if tail == parent {
                support.from_parent = true;
            } else if tail_position < head_position {
                support.from_before = true;
            } else if !tree.is_ancestor(head, tail) {
                support.from_after = true;
            }
        }
        let is_unsupported = |(node, support): (usize, &Support)| {
            tree.parents[node].is_some() && !support.from_parent && !(support.from_before && support.from_after)
        };
        match supports.iter().enumerate().position(is_unsupported) {
            Some(node) => Err(Violation::NotLowHigh {
                node: NodeId::new(node as u32),
            }),
            None => Ok(()),
        }
    }
}

/// Replays `order` along the claimed tree and returns each node's subtree size. Each
/// node's claimed dominator must be on the path from the root to the node before it,
/// which proves that the claim is a tree and the order a preorder of it. `order` starts
/// at the root and holds each node of the tree once.
fn confirm_preorder(immediate_dominators: &[Option<NodeId>], order: &[NodeId]) -> Result<Vec<u32>, Violation> {
    let mut path = vec![order[0]];
    for &node in &order[1..] {
        let parent = immediate_dominators[node.index()].expect("every node of the order but the root has a dominator");
        while path.last().is_some_and(|&last| last != parent) {
            path.pop();
        }
        if path.is_empty() {
            return Err(Violation::NotPreorder { node });
        }
        path.push(node);
    }
    let mut sizes = vec![1; immediate_dominators.len()];
    for &node in order[1..].iter().rev() {
        let parent = immediate_dominators[node.index()].expect("every node of the order but the root has a dominator");
        sizes[parent.index()] += sizes[node.index()];
    }
    Ok(sizes)
}

/// A claimed dominator tree whose order has been confirmed as a preorder.
struct ClaimedTree<'c> {
    parents: &'c [Option<NodeId>],
    /// Each node's position in the order, or `None` off the tree.
    positions: Vec<Option<u32>>,
    /// Each node's number of descendants, itself included.
    sizes: Vec<u32>,
}

impl ClaimedTree<'_> {
    /// Returns whether `ancestor` is `node` or above it. Both are on the tree.
    fn is_ancestor(&self, ancestor: NodeId, node: NodeId) -> bool {
        let start = self.positions[ancestor.index()].expect("an ancestor is on the tree");
        let position = self.positions[node.index()].expect("a descendant is on the tree");
        start <= position && position < start + self.sizes[ancestor.index()]
    }
}

/// The arcs into a node that can make an order low-high at it.
#[derive(Debug, Clone, Copy, Default)]
struct Support {
    /// An arc from the node's claimed dominator.
    from_parent: bool,
    /// An arc from a node earlier in the order.
    from_before: bool,
    /// An arc from a node later in the order and not below the node.
    from_after: bool,
}

/// The reason a claimed dominator tree or low-high order does not hold for an
/// [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The dominators do not have one entry per node.
    EntryCount { nodes: u32, entries: usize },
    /// The graph has no such node.
    UnknownNode { node: NodeId },
    /// The root is given a dominator.
    RootHasDominator,
    /// The order does not start at the root.
    RootNotFirst,
    /// This node appears twice in the order.
    RepeatedNode { node: NodeId },
    /// This node is in the order but has no dominator, so the claim says that the root
    /// cannot reach it.
    UnreachableInOrder { node: NodeId },
    /// This node has a dominator but is missing from the order.
    MissingNode { node: NodeId },
    /// This node's dominator is not on the path from the root to the node before it, so
    /// the dominators form no tree or the order is not a preorder of it.
    NotPreorder { node: NodeId },
    /// This edge leaves a node of the tree and enters a node that the claim says the
    /// root cannot reach.
    ArcIntoUnreachable { edge: EdgeId },
    /// The claimed dominator of this edge's target is not an ancestor of its source, so
    /// some path avoids it.
    ParentNotAncestor { edge: EdgeId },
    /// This node has no arc from its dominator, nor arcs from either side of it in the
    /// order, so the order is not low-high there.
    NotLowHigh { node: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EntryCount { nodes, entries } => write!(formatter, "{entries} entries do not match {nodes} nodes"),
            Self::UnknownNode { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RootHasDominator => write!(formatter, "the root has a dominator"),
            Self::RootNotFirst => write!(formatter, "the order does not start at the root"),
            Self::RepeatedNode { node } => write!(formatter, "node {} appears twice", node.index()),
            Self::UnreachableInOrder { node } => {
                write!(formatter, "node {} is in the order but has no dominator", node.index())
            }
            Self::MissingNode { node } => write!(formatter, "node {} is missing from the order", node.index()),
            Self::NotPreorder { node } => {
                write!(
                    formatter,
                    "the order is no preorder of the tree at node {}",
                    node.index()
                )
            }
            Self::ArcIntoUnreachable { edge } => {
                write!(formatter, "edge {} enters a node claimed unreachable", edge.index())
            }
            Self::ParentNotAncestor { edge } => {
                write!(
                    formatter,
                    "the dominator of the target of edge {} is not above its source",
                    edge.index()
                )
            }
            Self::NotLowHigh { node } => write!(formatter, "the order is not low-high at node {}", node.index()),
        }
    }
}

impl Error for Violation {}
