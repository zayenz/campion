//! The open nodes of a frontier search and the paths that lead to them
//! (D17).
//!
//! A [`PathStore`] keeps decision paths as a tree of entries, each pointing
//! at its parent, so open nodes that share a prefix share its entries. An
//! [`OpenList`] keeps the open nodes in best-first order. Neither knows what a
//! decision is, so they hold no PBQP types and can move to a shared crate
//! without changes (D17, Location).
//!
//! D17's open-node record also names an auxiliary key, such as discrepancies
//! or a rank, and an optional state snapshot. Hybrid best-first search uses
//! neither, since it restores by replay alone (state-restoration.md §8), so
//! they join [`OpenNode`] with the first strategy that needs them: LDS, work
//! stealing or beams.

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
