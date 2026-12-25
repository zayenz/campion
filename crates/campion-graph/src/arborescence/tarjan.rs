use std::mem;

use campion_core::Cost;

use super::{DualSet, Duals, Instance};
use crate::{EdgeId, FourAryHeap, NodeId, UnionFind};

/// Where a set stands in the search.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    /// It has selected no arc.
    Waiting,
    /// It has selected an arc and is on the current path.
    OnPath,
    /// Its selected arcs lead to the root, so it will never change.
    Settled,
}

/// A node or a contracted cycle. A stored key is the arc's reduced cost plus `offset`, so
/// one change to `offset` reduces every arc at once.
struct Set<C> {
    arcs: FourAryHeap<(C, EdgeId)>,
    offset: C,
    parent: Option<usize>,
    dual: C,
    entering: Option<EdgeId>,
    phase: Phase,
    /// Any node of the set, which names it to `joined`.
    node: NodeId,
}

/// The state of a search. `sets[v]` for v below the node count is node v alone, and
/// `sets[n + k]` is the k-th contracted cycle, so a set's id is above its members' ids.
struct Contraction<'a, C> {
    instance: &'a Instance<'a, C>,
    sets: Vec<Set<C>>,
    joined: UnionFind,
    /// The current set of each representative of `joined`.
    set_at: Vec<usize>,
    /// The sets on the current path. Each has selected an arc from the next.
    path: Vec<usize>,
}

/// Returns the edges of a minimum arborescence in ascending id order, and its duals. The
/// root must reach every node.
pub(super) fn contract_and_expand<C: Cost + Copy>(instance: &Instance<'_, C>) -> (Vec<EdgeId>, Duals<C>) {
    let mut contraction = Contraction::new(instance);
    for node in (0..instance.graph.node_count()).map(NodeId::new) {
        let start = contraction.set_of(node);
        contraction.grow_from(start);
    }
    (contraction.expand(), contraction.into_duals())
}

impl<'a, C: Cost + Copy> Contraction<'a, C> {
    fn new(instance: &'a Instance<'a, C>) -> Self {
        let nodes = instance.graph.node_count();
        let mut sets: Vec<Set<C>> = (0..nodes).map(NodeId::new).map(Set::single).collect();
        for edge in instance.usable_edges() {
            let [_, head] = instance.graph.ends(edge);
            sets[head.index()].arcs.push((instance.weights[edge.index()], edge));
        }
        sets[instance.root.index()].phase = Phase::Settled;
        Self {
            instance,
            sets,
            joined: UnionFind::new(nodes),
            set_at: (0..nodes as usize).collect(),
            path: Vec::new(),
        }
    }

    /// Returns the current set of `node`.
    fn set_of(&mut self, node: NodeId) -> usize {
        self.set_at[self.joined.find(node).index()]
    }

    /// Walks back from `start` along selected arcs, contracting each cycle the walk
    /// closes, until it reaches a settled set.
    fn grow_from(&mut self, start: usize) {
        let mut current = start;
        while self.sets[current].phase == Phase::Waiting {
            self.sets[current].phase = Phase::OnPath;
            self.path.push(current);
            let tail = self.enter(current);
            current = match self.sets[tail].phase {
                Phase::Waiting => tail,
                Phase::OnPath => self.contract(tail),
                Phase::Settled => {
                    self.settle_path();
                    return;
                }
            };
        }
    }

    /// Selects the cheapest arc entering `set`, dropping arcs inside it, and returns the
    /// set of that arc's tail. Each set does this once, so a settled set never changes.
    fn enter(&mut self, set: usize) -> usize {
        loop {
            let (key, edge) = self.sets[set]
                .arcs
                .pop()
                .expect("the root reaches every node, so an arc enters every set without it");
            let [tail, _] = self.instance.graph.ends(edge);
            let tail_set = self.set_of(tail);
            if tail_set != set {
                let entered = &mut self.sets[set];
                entered.dual = key.minus(entered.offset);
                entered.offset = key;
                entered.entering = Some(edge);
                return tail_set;
            }
        }
    }

    /// Contracts the end of the path from `member` on into a new set, and returns it. The
    /// new set takes over the largest heap, so a whole solve moves O(m log m) arcs.
    ///
    /// To count the moves, let Φ be the sum over the remaining arcs of log₂(m / h), where h
    /// is the size of the arc's heap. Φ starts at no more than m log₂ m. A move at least
    /// doubles h, so it lowers Φ by at least one, and a merge raises no other arc's term. A
    /// pop from a heap of size s raises Φ by at most (s - 1) log₂(s / (s - 1)) ≤ log₂ e, and
    /// there are at most m pops. Φ is never negative, so the moves number at most
    /// m log₂ m + m log₂ e. Each is a push, which gives O(m log² m) in all; the first pushes
    /// and the pops cost O(m log m).
    fn contract(&mut self, member: usize) -> usize {
        let first = self
            .path
            .iter()
            .rposition(|&set| set == member)
            .expect("a set on the path is in the path");
        let cycle = self.path.split_off(first);
        let largest = self.largest_heap(&cycle);
        let id = self.sets.len();
        let offset = self.sets[largest].offset;
        let node = self.sets[largest].node;
        let mut arcs = mem::take(&mut self.sets[largest].arcs);
        for &set in &cycle {
            let contracted = &mut self.sets[set];
            contracted.parent = Some(id);
            let old_offset = contracted.offset;
            for (key, edge) in mem::take(&mut contracted.arcs).into_items() {
                arcs.push((key.minus(old_offset).plus(offset), edge));
            }
            self.joined.union(contracted.node, node);
        }
        let representative = self.joined.find(node);
        self.set_at[representative.index()] = id;
        self.sets.push(Set {
            arcs,
            offset,
            ..Set::single(node)
        });
        id
    }

    /// Returns the set of `cycle` with the most arcs, the first of any tied.
    fn largest_heap(&self, cycle: &[usize]) -> usize {
        let is_larger = |set: usize, than: usize| self.sets[set].arcs.len() > self.sets[than].arcs.len();
        cycle
            .iter()
            .copied()
            .reduce(|largest, set| if is_larger(set, largest) { set } else { largest })
            .expect("a cycle has members")
    }

    fn settle_path(&mut self) {
        for set in self.path.drain(..) {
            self.sets[set].phase = Phase::Settled;
        }
    }

    /// Returns the arcs of the arborescence, in ascending id order.
    ///
    /// Sets go from the highest id down, so a set's ancestors have all been decided. If
    /// none dropped it, its selected arc stays, and the arc takes the place of the
    /// selection of each set between its head and the set. As
    /// [the module](super#the-algorithm) says, searching the selected arcs instead would
    /// be wrong. A set that stays is off the way down of its ancestors, so no set is
    /// dropped twice and the walk takes O(n) time, before the result is sorted.
    fn expand(&self) -> Vec<EdgeId> {
        let root = self.instance.root.index();
        let mut is_dropped = vec![false; self.sets.len()];
        let mut edges = Vec::with_capacity(self.instance.graph.node_count() as usize - 1);
        for id in (0..self.sets.len()).rev() {
            if id == root || is_dropped[id] {
                continue;
            }
            let edge = self.sets[id].entering.expect("every set but the root selects an arc");
            edges.push(edge);
            let [_, head] = self.instance.graph.ends(edge);
            let mut set = head.index();
            while set != id {
                is_dropped[set] = true;
                set = self.sets[set]
                    .parent
                    .expect("an arc's head lies inside the set it enters");
            }
        }
        edges.sort_unstable();
        edges
    }

    fn into_duals(self) -> Duals<C> {
        let to_dual = |set: Set<C>| DualSet {
            parent: set.parent,
            value: set.dual,
        };
        Duals {
            sets: self.sets.into_iter().map(to_dual).collect(),
        }
    }
}

impl<C: Cost + Copy> Set<C> {
    /// Returns a waiting set of `node` alone, with no arcs yet.
    fn single(node: NodeId) -> Self {
        Self {
            arcs: FourAryHeap::new(),
            offset: C::ZERO,
            parent: None,
            dual: C::ZERO,
            entering: None,
            phase: Phase::Waiting,
            node,
        }
    }
}
