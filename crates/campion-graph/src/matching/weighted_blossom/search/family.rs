//! The laminar family of blossoms and the odd cycles inside them.
//!
//! Each blossom has at most one parent, so the cycles live in the blossoms themselves: a
//! child knows its neighbours on its parent's cycle and the cycle edge to the next one.
//! Nothing here knows about duals or labels.

use std::iter::successors;

use crate::{ArcId, Graph, NodeId};

/// A blossom. A trivial blossom has the number of its node, and the others take a number
/// from n up, so one array can speak of both.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BlossomId(u32);

impl BlossomId {
    pub(super) fn index(self) -> usize {
        self.0 as usize
    }
}

/// A way round a blossom's cycle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    Forward,
    Backward,
}

/// What a blossom knows of its place in the family. `next`, `previous` and `to_next` mean
/// something only once the blossom has joined a cycle, and they outlive that cycle until
/// the blossom joins another.
#[derive(Debug, Clone)]
struct Slot {
    parent: Option<BlossomId>,
    next: BlossomId,
    previous: BlossomId,
    /// The cycle edge to `next`, leaving this blossom.
    to_next: ArcId,
    base: NodeId,
    /// `None` on a trivial blossom and on a number no blossom holds.
    base_child: Option<BlossomId>,
}

/// The live blossoms of a solve.
#[derive(Debug, Clone, Default)]
pub(super) struct Family {
    /// Per node, its top-level blossom.
    top: Vec<BlossomId>,
    slots: Vec<Slot>,
    /// The numbers from n up that no blossom holds, the next one last.
    unused: Vec<BlossomId>,
    /// The blossoms still to re-base, each at a node.
    rebases: Vec<(BlossomId, NodeId)>,
}

impl Family {
    /// Makes every node a top-level trivial blossom, and hands out numbers from n again.
    pub(super) fn reset(&mut self, node_count: u32) {
        let numbers = 2 * node_count;
        self.top.clear();
        self.top.extend((0..node_count).map(BlossomId));
        self.slots.clear();
        self.slots.extend((0..numbers).map(|number| Slot {
            parent: None,
            next: BlossomId(number),
            previous: BlossomId(number),
            to_next: ArcId::new(0),
            base: NodeId::new(number),
            base_child: None,
        }));
        self.unused.clear();
        self.unused.extend((node_count..numbers).rev().map(BlossomId));
        self.rebases.clear();
        self.rebases.reserve(numbers as usize);
    }

    pub(super) fn top(&self, node: NodeId) -> BlossomId {
        self.top[node.index()]
    }

    pub(super) fn base(&self, blossom: BlossomId) -> NodeId {
        self.slots[blossom.index()].base
    }

    /// Returns every number that a non-trivial blossom can hold, ascending.
    pub(super) fn non_trivial_numbers(&self) -> impl Iterator<Item = BlossomId> + '_ {
        let numbers = self.slots.len() as u32;
        (numbers / 2..numbers).map(BlossomId)
    }

    /// Returns whether `blossom` is a live non-trivial blossom, rather than a node or a
    /// number that no blossom holds.
    pub(super) fn is_non_trivial(&self, blossom: BlossomId) -> bool {
        self.slots[blossom.index()].base_child.is_some()
    }

    /// Returns the children of a non-trivial `blossom`, from its base child forward.
    pub(super) fn children(&self, blossom: BlossomId) -> impl Iterator<Item = BlossomId> + '_ {
        let first = self.base_child(blossom);
        let next_child = move |child: &BlossomId| Some(self.slots[child.index()].next).filter(|&next| next != first);
        successors(Some(first), next_child)
    }

    /// Calls `visit` on each node of `blossom`, through every level.
    pub(super) fn for_each_node(&self, blossom: BlossomId, visit: impl FnMut(NodeId)) {
        for_each_node(&self.slots, blossom, visit);
    }

    /// Makes `to` follow `from` on the cycle being built, joined by `arc`, which leaves
    /// `from`.
    pub(super) fn link(&mut self, from: BlossomId, arc: ArcId, to: BlossomId) {
        let slot = &mut self.slots[from.index()];
        slot.next = to;
        slot.to_next = arc;
        self.slots[to.index()].previous = from;
    }

    /// Returns a new top-level blossom round the finished cycle through `base_child`.
    pub(super) fn enclose(&mut self, base_child: BlossomId) -> BlossomId {
        let blossom = self.unused.pop().expect("a laminar family has under n blossoms");
        let mut child = base_child;
        loop {
            let slot = &mut self.slots[child.index()];
            slot.parent = Some(blossom);
            child = slot.next;
            if child == base_child {
                break;
            }
        }
        let base = self.base(base_child);
        let slot = &mut self.slots[blossom.index()];
        slot.base = base;
        slot.base_child = Some(base_child);
        for_each_node(&self.slots, blossom, |node| self.top[node.index()] = blossom);
        blossom
    }

    /// Removes a top-level `blossom`, and makes its children top-level. They keep their
    /// places on its cycle for [`step`](Self::step) until they join another.
    pub(super) fn dissolve(&mut self, blossom: BlossomId) {
        let base_child = self.base_child(blossom);
        let mut child = base_child;
        loop {
            let slot = &mut self.slots[child.index()];
            slot.parent = None;
            let next = slot.next;
            for_each_node(&self.slots, child, |node| self.top[node.index()] = child);
            child = next;
            if child == base_child {
                break;
            }
        }
        self.slots[blossom.index()].base_child = None;
        self.unused.push(blossom);
    }

    pub(super) fn base_child(&self, blossom: BlossomId) -> BlossomId {
        self.slots[blossom.index()]
            .base_child
            .expect("only a non-trivial blossom has a cycle")
    }

    /// Returns the child of `blossom` that holds `node`, which must lie in it.
    pub(super) fn child_holding(&self, blossom: BlossomId, node: NodeId) -> BlossomId {
        let mut child = BlossomId(node.index() as u32);
        while let Some(parent) = self.slots[child.index()].parent.filter(|&parent| parent != blossom) {
            child = parent;
        }
        child
    }

    /// Returns the way round the cycle of `blossom` from `child` to its base child that
    /// has an even number of cycle edges. Those edges alternate, matched first.
    pub(super) fn even_side(&self, blossom: BlossomId, child: BlossomId) -> Direction {
        let position = self.children(blossom).position(|other| other == child);
        match position.expect("the child lies on the cycle") % 2 {
            0 => Direction::Backward,
            _ => Direction::Forward,
        }
    }

    /// Returns the next child round the cycle that `child` lies on, with the cycle edge
    /// to it, leaving `child`.
    pub(super) fn step(&self, child: BlossomId, direction: Direction) -> (ArcId, BlossomId) {
        let slot = &self.slots[child.index()];
        match direction {
            Direction::Forward => (slot.to_next, slot.next),
            Direction::Backward => (self.slots[slot.previous.index()].to_next.rev(), slot.previous),
        }
    }

    /// Makes `node` the base of `blossom`, which holds it. Blossoms that hold `node` turn
    /// on the way up from it, and each child that a turn gives a new base waits its own
    /// turn on the stack. The caller sets the mate of `node`.
    pub(super) fn rebase(&mut self, graph: &Graph, mates: &mut [Option<ArcId>], blossom: BlossomId, node: NodeId) {
        self.rebases.push((blossom, node));
        while let Some((target, node)) = self.rebases.pop() {
            let mut child = BlossomId(node.index() as u32);
            while child != target {
                let parent = self.slots[child.index()].parent.expect("the node lies in the blossom");
                self.turn(graph, mates, parent, child);
                self.slots[parent.index()].base = node;
                child = parent;
            }
        }
    }

    /// Makes `child` the base child of `blossom`, by flipping the even side of the cycle
    /// from it. Each pair of steps along that side passes a matched cycle edge, then an
    /// unmatched one, which becomes matched in its place.
    fn turn(&mut self, graph: &Graph, mates: &mut [Option<ArcId>], blossom: BlossomId, child: BlossomId) {
        let base_child = self.base_child(blossom);
        let direction = self.even_side(blossom, child);
        let mut current = child;
        while current != base_child {
            let (_, tail_child) = self.step(current, direction);
            let (arc, head_child) = self.step(tail_child, direction);
            let (tail, head) = (graph.head(arc.rev()), graph.head(arc));
            mates[tail.index()] = Some(arc);
            mates[head.index()] = Some(arc.rev());
            self.rebases.push((tail_child, tail));
            self.rebases.push((head_child, head));
            current = head_child;
        }
        self.slots[blossom.index()].base_child = Some(child);
    }
}

/// Walks down the first children and round the cycles, climbing by parent, so that deep
/// nesting needs no stack.
fn for_each_node(slots: &[Slot], blossom: BlossomId, mut visit: impl FnMut(NodeId)) {
    let mut current = blossom;
    loop {
        while let Some(child) = slots[current.index()].base_child {
            current = child;
        }
        visit(NodeId::new(current.0));
        loop {
            if current == blossom {
                return;
            }
            let slot = &slots[current.index()];
            let parent = slot.parent.expect("a blossom below the start has a parent");
            if Some(slot.next) != slots[parent.index()].base_child {
                current = slot.next;
                break;
            }
            current = parent;
        }
    }
}
