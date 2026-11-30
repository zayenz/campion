//! The labels' node lists, which the gap heuristic needs, and the active nodes in the
//! order a [`Selection`] takes them. Push-relabel and Hao-Orlin's global minimum cut
//! share them.

use std::mem;

use super::Selection;
use crate::NodeId;

/// The end of a list.
const NONE: u32 = u32::MAX;

/// Per label below the top, the nodes with that label, and the active nodes waiting for
/// a discharge.
///
/// The top label is the node count, and a node there is out of the phase, so it is in no
/// list. A node is in its label's list from [`insert`](Self::insert) to
/// [`remove`](Self::remove) or [`lift_above`](Self::lift_above), and active from
/// [`activate`](Self::activate) until [`pop_active`](Self::pop_active) returns it, or
/// until it is lifted. [`clear`](Self::clear) empties both.
#[derive(Debug, Clone, Default)]
pub(crate) struct Buckets {
    selection: Selection,
    /// Per label, the first node of its list.
    firsts: Vec<u32>,
    /// Per node, the next node of its label's list.
    nexts: Vec<u32>,
    /// Per node, the previous node of its label's list.
    previouses: Vec<u32>,
    /// No list above this label holds a node.
    highest: u32,
    /// Per label, the first node of its stack of active nodes, for
    /// [`Selection::HighestLabel`].
    active_firsts: Vec<u32>,
    /// Per node, the next node of its stack of active nodes.
    active_nexts: Vec<u32>,
    /// No stack above this label holds a node.
    highest_active: u32,
    /// For [`Selection::Fifo`], a ring that holds the active nodes from `front`, in the
    /// order they became active. A node is active at most once, so the node count is
    /// room enough.
    ring: Vec<NodeId>,
    front: usize,
    active_count: usize,
}

impl Buckets {
    /// Empties every list and sizes them for `node_count` nodes, which take their turns
    /// by `selection`.
    pub(crate) fn clear(&mut self, node_count: usize, selection: Selection) {
        self.selection = selection;
        for links in [
            &mut self.firsts,
            &mut self.nexts,
            &mut self.previouses,
            &mut self.active_firsts,
            &mut self.active_nexts,
        ] {
            links.clear();
            links.resize(node_count, NONE);
        }
        self.highest = 0;
        self.highest_active = 0;
        self.ring.clear();
        self.ring.resize(node_count, NodeId::new(0));
        self.front = 0;
        self.active_count = 0;
    }

    /// Adds `node` to the list of `label`, which is below the top.
    pub(crate) fn insert(&mut self, node: NodeId, label: u32) {
        let id = node.index() as u32;
        let first = mem::replace(&mut self.firsts[label as usize], id);
        self.nexts[node.index()] = first;
        self.previouses[node.index()] = NONE;
        if first != NONE {
            self.previouses[first as usize] = id;
        }
        self.highest = self.highest.max(label);
    }

    /// Takes `node` out of the list of `label`, which holds it.
    pub(crate) fn remove(&mut self, node: NodeId, label: u32) {
        let (next, previous) = (self.nexts[node.index()], self.previouses[node.index()]);
        match previous {
            NONE => self.firsts[label as usize] = next,
            _ => self.nexts[previous as usize] = next,
        }
        if next != NONE {
            self.previouses[next as usize] = previous;
        }
    }

    /// Returns whether no node has `label`.
    pub(crate) fn is_empty(&self, label: u32) -> bool {
        self.firsts[label as usize] == NONE
    }

    /// Takes every node of a list above `label` out of the lists and the active nodes, and
    /// hands it to `lift`, which moves it out of the phase. That is the gap heuristic:
    /// when no node has `label`, no node above it reaches the sink.
    pub(crate) fn lift_above(&mut self, label: u32, mut lift: impl FnMut(NodeId)) {
        for higher in label + 1..=self.highest {
            let mut node = mem::replace(&mut self.firsts[higher as usize], NONE);
            while node != NONE {
                lift(NodeId::new(node));
                node = self.nexts[node as usize];
            }
            self.active_firsts[higher as usize] = NONE;
        }
        self.highest = label;
        self.highest_active = self.highest_active.min(label);
    }

    /// Returns the first node of the list of `label`, or `None` if no node has it.
    pub(crate) fn first(&self, label: u32) -> Option<NodeId> {
        match self.firsts[label as usize] {
            NONE => None,
            node => Some(NodeId::new(node)),
        }
    }

    /// Queues `node`, which has `label` below the top, for a discharge. It must not be
    /// active already.
    pub(crate) fn activate(&mut self, node: NodeId, label: u32) {
        match self.selection {
            Selection::HighestLabel => {
                let first = mem::replace(&mut self.active_firsts[label as usize], node.index() as u32);
                self.active_nexts[node.index()] = first;
                self.highest_active = self.highest_active.max(label);
            }
            Selection::Fifo => {
                debug_assert!(self.active_count < self.ring.len(), "a node is active at most once");
                let back = (self.front + self.active_count) % self.ring.len();
                self.ring[back] = node;
                self.active_count += 1;
            }
        }
    }

    /// Returns the next active node by the selection rule, and makes it inactive, or
    /// `None` if no node is active. It skips any node that `labels` puts at the top.
    pub(crate) fn pop_active(&mut self, labels: &[u32]) -> Option<NodeId> {
        match self.selection {
            Selection::HighestLabel => loop {
                let label = self.highest_active as usize;
                let first = self.active_firsts[label];
                if first != NONE {
                    self.active_firsts[label] = self.active_nexts[first as usize];
                    return Some(NodeId::new(first));
                }
                if self.highest_active == 0 {
                    return None;
                }
                self.highest_active -= 1;
            },
            Selection::Fifo => {
                let top = labels.len() as u32;
                while self.active_count > 0 {
                    let node = self.ring[self.front];
                    self.front = (self.front + 1) % self.ring.len();
                    self.active_count -= 1;
                    if labels[node.index()] < top {
                        return Some(node);
                    }
                }
                None
            }
        }
    }
}
