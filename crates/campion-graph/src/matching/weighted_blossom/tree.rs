//! The nested blossoms of a weighted search. This knows nothing of costs or labels.
//!
//! Each blossom keeps its children in a circular list, linked per child. A child has one
//! parent, so that takes O(n) memory, whatever the blossoms' sizes, and a warm workspace
//! never allocates. It also makes rotating a blossom to a new base a single store.

use crate::{ArcId, NodeId};

/// A blossom. Ids below the node count are the nodes themselves, as trivial blossoms,
/// and the n ids above them are non-trivial. A laminar family of odd sets over n nodes
/// has at most (n - 1) / 2 sets of three or more, so these are plenty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BlossomId(u32);

impl BlossomId {
    pub(super) const fn new(id: u32) -> Self {
        Self(id)
    }

    pub(super) const fn of(node: NodeId) -> Self {
        Self(node.index() as u32)
    }

    pub(super) const fn index(self) -> usize {
        self.0 as usize
    }
}

/// A direction round the cycle of a blossom's children.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Way {
    Forward,
    Backward,
}

/// The blossoms of the current search. Arrays hold 2n entries unless noted, indexed by
/// [`BlossomId`]. An entry that does not apply to an id, such as the children of a node,
/// holds a placeholder that is never read.
#[derive(Debug, Clone, Default)]
pub(super) struct BlossomTree {
    node_count: u32,
    /// Per node, the top-level blossom that holds it.
    top: Vec<BlossomId>,
    parent: Vec<Option<BlossomId>>,
    /// The base node. `None` marks an unused id.
    base: Vec<Option<NodeId>>,
    /// The child that holds the base.
    first_child: Vec<BlossomId>,
    next: Vec<BlossomId>,
    previous: Vec<BlossomId>,
    /// Per child, the arc from it to `next`: its tail in the child, its head in `next`.
    link: Vec<ArcId>,
    /// The ids to take, last in first out.
    unused: Vec<BlossomId>,
    /// What [`fill_leaves`](Self::fill_leaves) found last.
    leaves: Vec<NodeId>,
    /// The explicit stack of [`fill_leaves`](Self::fill_leaves).
    pending: Vec<BlossomId>,
}

impl BlossomTree {
    /// Makes every node a top-level trivial blossom of a graph of `node_count` nodes.
    pub(super) fn reset(&mut self, node_count: u32) {
        let nodes = node_count as usize;
        let ids = 2 * nodes;
        let placeholder = BlossomId::new(0);
        self.node_count = node_count;
        self.top.clear();
        self.top.extend((0..node_count).map(BlossomId::new));
        self.parent.clear();
        self.parent.resize(ids, None);
        self.base.clear();
        self.base.extend((0..node_count).map(|node| Some(NodeId::new(node))));
        self.base.resize(ids, None);
        self.first_child.clear();
        self.first_child.resize(ids, placeholder);
        self.next.clear();
        self.next.resize(ids, placeholder);
        self.previous.clear();
        self.previous.resize(ids, placeholder);
        self.link.clear();
        self.link.resize(ids, ArcId::new(0));
        self.unused.clear();
        self.unused.extend((node_count..2 * node_count).map(BlossomId::new));
        self.leaves.clear();
        self.leaves.reserve(nodes);
        self.pending.clear();
        self.pending.reserve(ids);
    }

    pub(super) fn top(&self, node: NodeId) -> BlossomId {
        self.top[node.index()]
    }

    /// Returns whether `blossom` has no parent. Only a live id should ask.
    pub(super) fn is_top_level(&self, blossom: BlossomId) -> bool {
        self.parent[blossom.index()].is_none()
    }

    pub(super) fn is_trivial(&self, blossom: BlossomId) -> bool {
        blossom.0 < self.node_count
    }

    /// Returns whether a non-trivial id is in use.
    pub(super) fn is_live(&self, blossom: BlossomId) -> bool {
        self.base[blossom.index()].is_some()
    }

    /// Returns the ids of the non-trivial blossoms, in use or not.
    pub(super) fn non_trivial_ids(&self) -> impl Iterator<Item = BlossomId> + use<> {
        (self.node_count..2 * self.node_count).map(BlossomId::new)
    }

    pub(super) fn base(&self, blossom: BlossomId) -> NodeId {
        self.base[blossom.index()].expect("a blossom in use has a base")
    }

    pub(super) fn first_child(&self, blossom: BlossomId) -> BlossomId {
        self.first_child[blossom.index()]
    }

    /// Returns the sibling after `child`, going forward.
    pub(super) fn next_sibling(&self, child: BlossomId) -> BlossomId {
        self.next[child.index()]
    }

    /// Takes an id for a new top-level blossom round `base_child`, which holds `base`.
    /// The caller links the cycle with [`link_siblings`](Self::link_siblings).
    pub(super) fn create(&mut self, base_child: BlossomId, base: NodeId) -> BlossomId {
        let blossom = self.unused.pop().expect("n ids are enough for a laminar family");
        self.base[blossom.index()] = Some(base);
        self.parent[blossom.index()] = None;
        self.first_child[blossom.index()] = base_child;
        self.parent[base_child.index()] = Some(blossom);
        blossom
    }

    /// Makes `after` the sibling of `before`, joined by `arc`, whose tail is in `before`
    /// and head in `after`. `after` joins `parent`.
    pub(super) fn link_siblings(&mut self, parent: BlossomId, before: BlossomId, after: BlossomId, arc: ArcId) {
        self.next[before.index()] = after;
        self.previous[after.index()] = before;
        self.link[before.index()] = arc;
        self.parent[after.index()] = Some(parent);
    }

    /// Returns the sibling after `child` going `way`, and the arc to it, with its tail
    /// in `child`.
    pub(super) fn step(&self, child: BlossomId, way: Way) -> (BlossomId, ArcId) {
        match way {
            Way::Forward => (self.next[child.index()], self.link[child.index()]),
            Way::Backward => {
                let before = self.previous[child.index()];
                (before, self.link[before.index()].rev())
            }
        }
    }

    /// Returns the way from `child` to the base child of `blossom` that takes an even
    /// number of steps. A blossom has an odd number of children, so exactly one does.
    /// This counts from the base child, so it must run before a rotation.
    pub(super) fn way_to_base(&self, blossom: BlossomId, child: BlossomId) -> Way {
        let mut is_odd_position = false;
        let mut at = self.first_child(blossom);
        while at != child {
            at = self.next_sibling(at);
            is_odd_position = !is_odd_position;
        }
        if is_odd_position { Way::Forward } else { Way::Backward }
    }

    /// Returns the child of `blossom` that holds `node`.
    pub(super) fn child_holding(&self, blossom: BlossomId, node: NodeId) -> BlossomId {
        let mut held = BlossomId::of(node);
        while let Some(parent) = self.parent[held.index()]
            && parent != blossom
        {
            held = parent;
        }
        held
    }

    /// Makes `child` the base child of `blossom` and `base` its base. A rotation needs
    /// no other change, because the cycle stays as it was.
    pub(super) fn rotate(&mut self, blossom: BlossomId, child: BlossomId, base: NodeId) {
        self.first_child[blossom.index()] = child;
        self.base[blossom.index()] = Some(base);
    }

    /// Finds the nodes of `blossom`, which [`leaves`](Self::leaves) then returns. Callers
    /// walk that buffer by index, so that it borrows nothing across their own changes.
    pub(super) fn fill_leaves(&mut self, blossom: BlossomId) {
        let mut pending = std::mem::take(&mut self.pending);
        let mut leaves = std::mem::take(&mut self.leaves);
        leaves.clear();
        self.collect_leaves(blossom, &mut pending, &mut leaves);
        self.pending = pending;
        self.leaves = leaves;
    }

    pub(super) fn leaves(&self) -> &[NodeId] {
        &self.leaves
    }

    /// Appends the nodes of `blossom` to `leaves`, with `pending` as an empty stack.
    pub(super) fn collect_leaves(&self, blossom: BlossomId, pending: &mut Vec<BlossomId>, leaves: &mut Vec<NodeId>) {
        pending.push(blossom);
        while let Some(held) = pending.pop() {
            if self.is_trivial(held) {
                leaves.push(NodeId::new(held.0));
                continue;
            }
            let first = self.first_child(held);
            let mut child = first;
            loop {
                pending.push(child);
                child = self.next_sibling(child);
                if child == first {
                    break;
                }
            }
        }
    }

    /// Makes `blossom` the top-level blossom of each of its nodes, with no parent.
    pub(super) fn promote(&mut self, blossom: BlossomId) {
        self.parent[blossom.index()] = None;
        self.claim_leaves(blossom);
    }

    /// Makes `blossom` the top-level blossom of each of its nodes.
    pub(super) fn claim_leaves(&mut self, blossom: BlossomId) {
        self.fill_leaves(blossom);
        for leaf in &self.leaves {
            self.top[leaf.index()] = blossom;
        }
    }

    /// Makes each child of `blossom` top-level. `blossom` keeps its list, so that the
    /// caller can still walk it.
    pub(super) fn promote_children(&mut self, blossom: BlossomId) {
        let first = self.first_child(blossom);
        let mut child = first;
        loop {
            self.promote(child);
            child = self.next_sibling(child);
            if child == first {
                break;
            }
        }
    }

    /// Gives up the id of `blossom`, whose children no longer need it.
    pub(super) fn recycle(&mut self, blossom: BlossomId) {
        self.base[blossom.index()] = None;
        self.unused.push(blossom);
    }
}
