use campion_core::Cost;

use super::{CutTree, Instance, TreeEdge};
use crate::NodeId;
use crate::flow::{FlowStatus, FlowWorkspace};
use crate::spanning::checked_total;

/// Finds a cut tree of `instance`, as the [module documentation](super) describes.
///
/// ```
/// use campion_core::{Solution, SolutionChecker};
/// use campion_graph::cut_tree::{Instance, minimum_cut_tree};
/// use campion_graph::{Graph, NodeId};
///
/// // Two triangles joined by one light edge.
/// let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
/// let weights = [5_i64, 5, 5, 5, 5, 5, 1];
/// let instance = Instance::new(&graph, &weights)?;
///
/// let tree = minimum_cut_tree(&instance);
/// assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(4)), Some(1));
/// assert_eq!(tree.minimum_cut(NodeId::new(0), NodeId::new(1)), Some(10));
/// assert_eq!(tree.total, 41);
///
/// assert_eq!(instance.check_minimum(&tree.edges), Ok(()));
/// let claimed = Solution::new(tree.edges, tree.total).unwrap();
/// assert_eq!(instance.check(&claimed), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_cut_tree<C: Cost + Copy>(instance: &Instance<'_, C>) -> CutTree<C> {
    let node_count = instance.graph.node_count();
    let mut draft = Draft::new(node_count);
    let mut workspace = FlowWorkspace::new();
    for node in (1..node_count).map(NodeId::new) {
        let status = workspace.maximum_flow(&instance.network(node, draft.parents[node.index()]));
        assert_eq!(status, FlowStatus::Optimal, "every weight is finite");
        draft.attach(node, workspace.value(), workspace.closest_to_source());
    }
    draft.into_tree()
}

/// The tree so far, as a parent and a value per node. The root is its own parent, and
/// its value has no meaning.
struct Draft<C> {
    parents: Vec<NodeId>,
    values: Vec<C>,
}

impl<C: Cost + Copy> Draft<C> {
    fn new(node_count: u32) -> Self {
        Self {
            parents: vec![NodeId::new(0); node_count as usize],
            values: vec![C::ZERO; node_count as usize],
        }
    }

    /// Gives `node` the `value` of a minimum cut against its parent, with `side` the
    /// flags of the cut's side that holds `node`. Those of the parent's children on that
    /// side move to `node`. If the parent's own parent is on that side, `node` takes the
    /// parent's place in the tree, which keeps the cut around every tree edge minimum.
    fn attach(&mut self, node: NodeId, value: C, side: &[bool]) {
        let parent = self.parents[node.index()];
        for (other, other_parent) in self.parents.iter_mut().enumerate() {
            if side[other] && *other_parent == parent && other != node.index() {
                *other_parent = node;
            }
        }
        self.values[node.index()] = value;

        let grandparent = self.parents[parent.index()];
        if side[grandparent.index()] {
            self.parents[node.index()] = grandparent;
            self.parents[parent.index()] = node;
            self.values[node.index()] = self.values[parent.index()];
            self.values[parent.index()] = value;
        }
    }

    fn into_tree(self) -> CutTree<C> {
        let edges: Vec<TreeEdge<C>> = (1..self.parents.len())
            .map(|child| TreeEdge {
                child: NodeId::new(child as u32),
                parent: self.parents[child],
                value: self.values[child],
            })
            .collect();
        let total = checked_total(edges.iter().map(|edge| edge.value))
            .expect("the range check on entry covers the total of a tree");
        CutTree { edges, total }
    }
}
