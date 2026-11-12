use crate::NodeId;

/// Disjoint sets of nodes whose unions can be undone back to a [`Mark`].
///
/// Unlike [`UnionFind`](crate::UnionFind), [`find`](Self::find) does not
/// compress paths, so a union changes one parent and one size and can be
/// reverted in constant time. Union by size keeps every tree logarithmically
/// shallow instead.
///
/// ```
/// use campion_graph::{NodeId, RollbackUnionFind};
///
/// let (first, second, third) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
/// let mut sets = RollbackUnionFind::new(3);
///
/// assert!(sets.union(first, second));
/// let mark = sets.mark();
/// assert!(sets.union(second, third));
/// assert_eq!(sets.find(first), sets.find(third));
///
/// sets.rollback(mark);
/// assert_eq!(sets.find(first), sets.find(second));
/// assert_ne!(sets.find(first), sets.find(third));
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RollbackUnionFind {
    parents: Vec<NodeId>,
    sizes: Vec<u32>,
    // The root each successful union attached below another root, oldest first.
    attached: Vec<NodeId>,
}

/// A point in a [`RollbackUnionFind`]'s history that
/// [`rollback`](RollbackUnionFind::rollback) can return to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Mark(usize);

impl RollbackUnionFind {
    /// Creates `node_count` sets of one node each.
    pub fn new(node_count: u32) -> Self {
        Self {
            parents: (0..node_count).map(NodeId::new).collect(),
            sizes: vec![1; node_count as usize],
            attached: Vec::new(),
        }
    }

    /// Returns the representative of `node`'s set. Two nodes are in one set
    /// exactly when their representatives are equal, and a representative lasts
    /// until the next [`union`](Self::union) or [`rollback`](Self::rollback).
    ///
    /// Panics if there is no node `node`.
    pub fn find(&self, node: NodeId) -> NodeId {
        let mut current = node;
        loop {
            let parent = self.parents[current.index()];
            if parent == current {
                return current;
            }
            current = parent;
        }
    }

    /// Merges the sets of `first` and `second`. Returns `false` if they were
    /// already one set, which records nothing.
    ///
    /// Panics if there is no such node.
    pub fn union(&mut self, first: NodeId, second: NodeId) -> bool {
        let (first, second) = (self.find(first), self.find(second));
        if first == second {
            return false;
        }
        let (smaller, larger) = if self.sizes[first.index()] < self.sizes[second.index()] {
            (first, second)
        } else {
            (second, first)
        };
        self.parents[smaller.index()] = larger;
        self.sizes[larger.index()] += self.sizes[smaller.index()];
        self.attached.push(smaller);
        true
    }

    /// Returns a mark of the current sets.
    pub fn mark(&self) -> Mark {
        Mark(self.attached.len())
    }

    /// Undoes every union since `mark`, restoring exactly the sets at that mark.
    /// Marks taken after `mark` become invalid; marks taken before it stay valid.
    ///
    /// Panics if `mark` is later than the current sets, as it is after rolling
    /// back past it.
    pub fn rollback(&mut self, mark: Mark) {
        assert!(mark.0 <= self.attached.len(), "mark {mark:?} has been rolled back");
        for smaller in self.attached.drain(mark.0..).rev() {
            let larger = self.parents[smaller.index()];
            self.sizes[larger.index()] -= self.sizes[smaller.index()];
            self.parents[smaller.index()] = smaller;
        }
    }
}
