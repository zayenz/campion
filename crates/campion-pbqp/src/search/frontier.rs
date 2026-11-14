//! The open nodes of a frontier search and the paths that lead to them
//! (D17).
//!
//! A [`PathStore`] keeps decision paths as a tree of entries, each pointing
//! at its parent, so open nodes that share a prefix share its entries. An
//! [`OpenList`] keeps the open nodes in best-first order. Neither knows what a
//! decision is, so they hold no PBQP types and can move to a shared crate
//! without changes (D17, Location).
//!
//! [`StoredPrefixes`] moves the open branches of a suspended dive into both,
//! so sequential and parallel hybrid best-first search store them alike.
//!
//! D17's open-node record also names an auxiliary key, such as discrepancies
//! or a rank, and an optional state snapshot. Hybrid best-first search uses
//! neither, since it restores by replay alone (state-restoration.md §8), so
//! they join [`OpenNode`] with the first strategy that needs them: LDS or
//! beams.

use std::cmp::Ordering;
use std::collections::BinaryHeap;

use campion_core::Cost;

/// One non-empty path in a [`PathStore`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PathRef(usize);

/// An arena of decision paths that share their prefixes.
///
/// Entries are never reclaimed while the store lives, so a search that keeps
/// one store holds O(nodes it suspended) entries. A path entry is a parent
/// reference and one decision, a few machine words.
#[derive(Debug)]
pub(crate) struct PathStore<D> {
    entries: Vec<Entry<D>>,
}

#[derive(Debug, Clone, Copy)]
struct Entry<D> {
    parent: Option<PathRef>,
    decision: D,
}

impl<D: Copy> PathStore<D> {
    pub(crate) fn new() -> Self {
        Self { entries: Vec::new() }
    }

    /// Returns the path that extends `parent`, or the empty path for `None`,
    /// by `decision`.
    pub(crate) fn push(&mut self, parent: Option<PathRef>, decision: D) -> PathRef {
        self.entries.push(Entry { parent, decision });
        PathRef(self.entries.len() - 1)
    }

    /// Replaces the contents of `out` with the decisions of `path`, the
    /// first decision first.
    pub(crate) fn write_path(&self, path: PathRef, out: &mut Vec<D>) {
        out.clear();
        let mut next = Some(path);
        while let Some(PathRef(index)) = next {
            let entry = self.entries[index];
            out.push(entry.decision);
            next = entry.parent;
        }
        out.reverse();
    }
}

/// A region of the search left for later: the path that leads to it, the
/// lower bound of its costs and the path's length.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct OpenNode<C> {
    pub(crate) path: PathRef,
    pub(crate) bound: C,
    pub(crate) depth: usize,
}

/// The open nodes of a best-first search, which [`pop`](Self::pop) returns
/// least bound first, ties to the greatest depth and then to the node pushed
/// last.
#[derive(Debug)]
pub(crate) struct OpenList<C> {
    heap: BinaryHeap<Queued<C>>,
    pushed: u64,
}

/// An open node with the number of nodes pushed before it, which breaks the
/// last ties.
#[derive(Debug)]
struct Queued<C> {
    node: OpenNode<C>,
    serial: u64,
}

impl<C: Cost> OpenList<C> {
    pub(crate) fn new() -> Self {
        Self {
            heap: BinaryHeap::new(),
            pushed: 0,
        }
    }

    pub(crate) fn push(&mut self, node: OpenNode<C>) {
        self.heap.push(Queued {
            node,
            serial: self.pushed,
        });
        self.pushed += 1;
    }

    /// Removes and returns the first open node in the list's order.
    pub(crate) fn pop(&mut self) -> Option<OpenNode<C>> {
        self.heap.pop().map(|queued| queued.node)
    }

    /// Returns the least bound of the open nodes, or `None` if there are
    /// none.
    pub(crate) fn least_bound(&self) -> Option<C> {
        self.heap.peek().map(|queued| queued.node.bound)
    }
}

/// Where a dive started: the stored path of the open node it restored, or
/// `None` at the root, and how many decisions that path holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Base {
    pub(crate) path: Option<PathRef>,
    pub(crate) depth: usize,
}

impl Base {
    /// The base of a dive from the root.
    pub(crate) const ROOT: Self = Self { path: None, depth: 0 };
}

/// A branch that a suspended dive left open: how many decisions lead to the
/// search node it branches from, its decision and the lower bound of its
/// region.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Opened<D, C> {
    pub(crate) depth: usize,
    pub(crate) decision: D,
    pub(crate) bound: C,
}

/// The stored prefixes of a suspended dive's path, from its base down, which
/// its open branches extend. Sibling branches thus share the stored prefix of
/// their parent, and branches are pushed in the order they come, so a list
/// filled from the same branches pops them in the same order.
#[derive(Debug)]
pub(crate) struct StoredPrefixes {
    base_depth: usize,
    /// The stored path at each depth from the base's, the base's first.
    refs: Vec<Option<PathRef>>,
}

impl StoredPrefixes {
    pub(crate) fn new() -> Self {
        Self {
            base_depth: 0,
            refs: Vec::new(),
        }
    }

    /// Stores the decisions `below` the dive's `base`, down to the deepest
    /// search node that still has an open branch.
    pub(crate) fn store<D: Copy>(&mut self, paths: &mut PathStore<D>, base: Base, below: &[D]) {
        self.base_depth = base.depth;
        self.refs.clear();
        self.refs.push(base.path);
        for &decision in below {
            let parent = *self.refs.last().expect("the base is stored");
            self.refs.push(Some(paths.push(parent, decision)));
        }
    }

    /// Pushes the open branch `opened` to `open`, its path extending the
    /// stored prefix at its depth.
    pub(crate) fn push_open<D: Copy, C: Cost>(
        &self,
        paths: &mut PathStore<D>,
        open: &mut OpenList<C>,
        opened: Opened<D, C>,
    ) {
        let parent = self.refs[opened.depth - self.base_depth];
        open.push(OpenNode {
            path: paths.push(parent, opened.decision),
            bound: opened.bound,
            depth: opened.depth + 1,
        });
    }
}

impl<C: Cost> Ord for Queued<C> {
    /// The node that the list returns first is the greatest.
    fn cmp(&self, other: &Self) -> Ordering {
        other
            .node
            .bound
            .partial_cmp(&self.node.bound)
            .expect("costs are never NaN")
            .then(self.node.depth.cmp(&other.node.depth))
            .then(self.serial.cmp(&other.serial))
    }
}

impl<C: Cost> PartialOrd for Queued<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl<C: Cost> PartialEq for Queued<C> {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl<C: Cost> Eq for Queued<C> {}

#[cfg(test)]
mod tests;
