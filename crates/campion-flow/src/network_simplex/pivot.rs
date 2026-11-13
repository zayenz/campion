//! The steps of a pivot of [the solve](super#the-algorithm): choosing the entering edge by
//! Block Search, finding its cycle and what blocks it, moving the flow, and exchanging the
//! leaving edge for the entering one in the tree and its potentials.
//!
//! Derived from LEMON's `network_simplex.h`, whose copyright notice and licence are in the
//! source of the parent module.

use campion_graph::EdgeId;

use super::{Direction, EdgeState, NO_PARENT, Simplex};
use crate::network::INFINITE_CAPACITY;

/// What stops the flow round the cycle of an entering edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Block {
    /// Nothing: every edge of the cycle can carry more without limit.
    Unlimited,
    /// The entering edge itself, after `delta`: it moves to its other bound and the tree
    /// stays.
    Entering { delta: i64 },
    /// A tree edge, which leaves the tree.
    TreeEdge(Exchange),
}

/// A tree edge that leaves the tree for the entering edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Exchange {
    /// How far the flow moves round the cycle.
    pub(super) delta: i64,
    /// The node whose parent edge leaves the tree.
    leaving: usize,
    /// The end of the entering edge below the leaving edge, which becomes the root of the
    /// subtree that the exchange moves.
    moved_root: usize,
    /// The other end of the entering edge, which becomes the parent of `moved_root`.
    new_parent: usize,
}

/// Where the leaving node's subtree sat before an exchange.
#[derive(Debug, Clone, Copy)]
struct OldPlace {
    parent: usize,
    /// The node before the subtree in the thread.
    before: usize,
    /// The subtree's last node in the thread.
    end: usize,
    size: usize,
}

impl Simplex {
    /// Returns the edge of the network that Block Search brings in, or `None` if no edge is
    /// eligible, which makes the tree optimal for the current costs.
    ///
    /// An edge is eligible when its state's sign times its reduced cost is negative. The
    /// scan goes round the edges from where the last one stopped, and stops at the end of
    /// the first block that has met an eligible edge, with the most negative product so
    /// far.
    pub(super) fn find_entering_edge(&mut self) -> Option<usize> {
        let edges = self.network_edges;
        let mut entering = None;
        let mut most_negative = 0;
        let mut edge = self.next_scan;
        let mut left_in_block = self.block_size;
        for _ in 0..edges {
            let product = self.states[edge].sign() * self.reduced_cost(edge);
            if product < most_negative {
                most_negative = product;
                entering = Some(edge);
            }
            edge = if edge + 1 == edges { 0 } else { edge + 1 };
            left_in_block -= 1;
            if left_in_block == 0 {
                if entering.is_some() {
                    break;
                }
                left_in_block = self.block_size;
            }
        }
        self.next_scan = edge;
        entering
    }

    /// Returns `edge`'s reduced cost under the potentials. Their [range](super#range) keeps
    /// it within `i64`.
    fn reduced_cost(&self, edge: usize) -> i64 {
        self.costs[edge] + self.potentials[self.tails[edge]] - self.potentials[self.heads[edge]]
    }

    /// Returns the node of the cycle of `entering` nearest the root, where the tree paths
    /// from its ends meet.
    pub(super) fn find_join(&self, entering: usize) -> usize {
        let mut tail = self.tails[entering];
        let mut head = self.heads[entering];
        // A node's ancestors have larger subtrees, so the smaller side cannot be above the
        // join.
        while tail != head {
            if self.subtree_sizes[tail] < self.subtree_sizes[head] {
                tail = self.parents[tail];
            } else {
                head = self.parents[head];
            }
        }
        tail
    }

    /// Returns what blocks the flow round the cycle that `entering` closes, whose node
    /// nearest the root is `join`.
    ///
    /// The flow runs from `first` along the entering edge to `second`, up the tree to the
    /// join and down again to `first`. Of the edges that block it first, this chooses the
    /// last one met going round from the join, which keeps the tree strongly feasible
    /// (Cunningham): a strict comparison on the way down to `first`, which the loop walks
    /// backwards, then the entering edge, and a loose one on the way up from `second`.
    pub(super) fn find_block(&self, entering: usize, join: usize) -> Block {
        let (first, second) = match self.states[entering] {
            EdgeState::Lower => (self.tails[entering], self.heads[entering]),
            _ => (self.heads[entering], self.tails[entering]),
        };
        let mut delta = self.capacities[entering];
        let mut exchange = None;
        let mut node = first;
        while node != join {
            let residual = self.tree_residual(node, Direction::Down);
            if residual < delta {
                delta = residual;
                exchange = Some((node, first, second));
            }
            node = self.parents[node];
        }
        let mut node = second;
        while node != join {
            let residual = self.tree_residual(node, Direction::Up);
            if residual <= delta {
                delta = residual;
                exchange = Some((node, second, first));
            }
            node = self.parents[node];
        }
        if delta == INFINITE_CAPACITY {
            return Block::Unlimited;
        }
        match exchange {
            None => Block::Entering { delta },
            Some((leaving, moved_root, new_parent)) => Block::TreeEdge(Exchange {
                delta,
                leaving,
                moved_root,
                new_parent,
            }),
        }
    }

    /// Returns how much more `node`'s parent edge can carry in the direction `flow`, or
    /// [`INFINITE_CAPACITY`] without limit.
    fn tree_residual(&self, node: usize, flow: Direction) -> i64 {
        let edge = self.parent_edges[node];
        if self.directions[node] != flow {
            self.flows[edge]
        } else if self.capacities[edge] == INFINITE_CAPACITY {
            INFINITE_CAPACITY
        } else {
            self.capacities[edge] - self.flows[edge]
        }
    }

    /// Sends `delta` round the cycle that `entering` closes, whose node nearest the root is
    /// `join`, in the direction that moves `entering` away from its bound.
    pub(super) fn push_flow(&mut self, entering: usize, join: usize, delta: i64) {
        if delta == 0 {
            return;
        }
        let amount = self.states[entering].sign() * delta;
        self.flows[entering] += amount;
        let mut node = self.tails[entering];
        while node != join {
            self.flows[self.parent_edges[node]] -= self.directions[node].sign() * amount;
            node = self.parents[node];
        }
        let mut node = self.heads[entering];
        while node != join {
            self.flows[self.parent_edges[node]] += self.directions[node].sign() * amount;
            node = self.parents[node];
        }
    }

    /// Exchanges the leaving edge of `exchange` for `entering`, whose cycle meets at `join`,
    /// after the flow has moved: sets both states, re-hangs the subtree that the leaving
    /// edge cuts off from the entering edge, and shifts that subtree's potentials.
    pub(super) fn exchange(&mut self, entering: usize, join: usize, exchange: &Exchange) {
        let leaving_edge = self.parent_edges[exchange.leaving];
        self.states[entering] = EdgeState::Tree;
        self.states[leaving_edge] = if self.flows[leaving_edge] == 0 {
            EdgeState::Lower
        } else {
            EdgeState::Upper
        };
        self.update_tree(entering, join, exchange);
        self.update_potentials(exchange.moved_root);
    }

    /// Re-hangs the subtree of the leaving node from the entering edge, and updates the
    /// thread, the parent edges, the subtree sizes and the subtree ends to match.
    fn update_tree(&mut self, entering: usize, join: usize, exchange: &Exchange) {
        let Exchange {
            leaving,
            moved_root,
            new_parent,
            ..
        } = *exchange;
        let old = OldPlace {
            parent: self.parents[leaving],
            before: self.reverse_threads[leaving],
            end: self.subtree_ends[leaving],
            size: self.subtree_sizes[leaving],
        };
        if moved_root == leaving {
            self.move_subtree(leaving, new_parent, old);
        } else {
            self.reverse_stem(moved_root, leaving, new_parent, old);
            self.reverse_stem_edges(moved_root, leaving);
        }
        self.parent_edges[moved_root] = entering;
        self.directions[moved_root] = if self.tails[entering] == moved_root {
            Direction::Up
        } else {
            Direction::Down
        };
        self.subtree_sizes[moved_root] = old.size;
        self.update_ancestors(join, new_parent, leaving, old);
    }

    /// Hangs the subtree of `leaving` under `new_parent` unchanged, moving its run of the
    /// thread to just after the new parent.
    fn move_subtree(&mut self, leaving: usize, new_parent: usize, old: OldPlace) {
        self.parents[leaving] = new_parent;
        if self.threads[new_parent] == leaving {
            return;
        }
        let after = self.threads[old.end];
        self.link(old.before, after);
        let after = self.threads[new_parent];
        self.link(new_parent, leaving);
        self.link(old.end, after);
    }

    /// Hangs the subtree of `leaving` under `new_parent` from `moved_root`, a node below
    /// `leaving`, by reversing the parents along the stem, the path from `moved_root` up to
    /// `leaving`. In the thread, the new parent is followed by the stem nodes in turn from
    /// `moved_root`, each with the part of its subtree that is not under the stem node
    /// before it.
    fn reverse_stem(&mut self, moved_root: usize, leaving: usize, new_parent: usize, old: OldPlace) {
        // Where the thread goes on after the moved subtree. If the new parent came just
        // before it, the subtree goes back where it was.
        let resume = if old.before == new_parent {
            self.threads[old.end]
        } else {
            self.threads[new_parent]
        };
        let mut stem = moved_root;
        let mut stem_parent = new_parent;
        let mut last = self.subtree_ends[moved_root];
        let mut after = self.threads[last];
        self.threads[new_parent] = moved_root;
        self.relinked.clear();
        self.relinked.push(new_parent);
        while stem != leaving {
            let next_stem = self.parents[stem];
            self.threads[last] = next_stem;
            self.relinked.push(last);
            // Cut the run of the stem node's part out of its old place.
            let before = self.reverse_threads[stem];
            self.link(before, after);
            self.parents[stem] = stem_parent;
            stem_parent = stem;
            stem = next_stem;
            // The part of the next stem node ends before the stem node below it if that
            // one's subtree ended its own.
            last = if self.subtree_ends[stem] == self.subtree_ends[stem_parent] {
                self.reverse_threads[stem_parent]
            } else {
                self.subtree_ends[stem]
            };
            after = self.threads[last];
        }
        self.parents[leaving] = stem_parent;
        self.link(last, resume);
        self.subtree_ends[leaving] = last;
        if old.before != new_parent {
            self.link(old.before, after);
        }
        for position in 0..self.relinked.len() {
            let node = self.relinked[position];
            self.reverse_threads[self.threads[node]] = node;
        }
    }

    /// Turns the parent edges along the reversed stem, from `leaving` down to `moved_root`,
    /// to join each node to its new parent, and sets the stem's subtree sizes and ends. The
    /// root of the moved subtree gets its parent edge from the caller.
    fn reverse_stem_edges(&mut self, moved_root: usize, leaving: usize) {
        let end = self.subtree_ends[leaving];
        let mut size = 0;
        let mut node = leaving;
        while node != moved_root {
            let parent = self.parents[node];
            self.parent_edges[node] = self.parent_edges[parent];
            self.directions[node] = self.directions[parent].reversed();
            size += self.subtree_sizes[node] - self.subtree_sizes[parent];
            self.subtree_sizes[node] = size;
            self.subtree_ends[parent] = end;
            node = parent;
        }
    }

    /// Updates the subtree ends and sizes of the nodes above the moved subtree: from
    /// `new_parent`, which gained it, and from its old parent, which lost it, up to `join`
    /// and, for the ends, beyond it while they ended with the moved subtree.
    fn update_ancestors(&mut self, join: usize, new_parent: usize, leaving: usize, old: OldPlace) {
        // The walk up from the old parent stops at the join if the walk from the new parent
        // has just changed the join's end.
        let old_side_stop = if self.subtree_ends[join] == new_parent {
            join
        } else {
            NO_PARENT
        };
        let moved_end = self.subtree_ends[leaving];
        let mut node = new_parent;
        while node != NO_PARENT && self.subtree_ends[node] == new_parent {
            self.subtree_ends[node] = moved_end;
            node = self.parents[node];
        }
        // The old ancestors that ended with the subtree now end before it, unless it went
        // back where it was.
        let end_without = if join != old.before && new_parent != old.before {
            Some(old.before)
        } else if moved_end != old.end {
            Some(moved_end)
        } else {
            None
        };
        if let Some(end) = end_without {
            let mut node = old.parent;
            while node != old_side_stop && self.subtree_ends[node] == old.end {
                self.subtree_ends[node] = end;
                node = self.parents[node];
            }
        }
        let mut node = new_parent;
        while node != join {
            self.subtree_sizes[node] += old.size;
            node = self.parents[node];
        }
        let mut node = old.parent;
        while node != join {
            self.subtree_sizes[node] -= old.size;
            node = self.parents[node];
        }
    }

    /// Shifts the potentials of the subtree of `moved_root` to give its new parent edge a
    /// reduced cost of zero.
    fn update_potentials(&mut self, moved_root: usize) {
        let shift = self.potential_from_parent(moved_root) - self.potentials[moved_root];
        let end = self.threads[self.subtree_ends[moved_root]];
        let mut node = moved_root;
        while node != end {
            self.potentials[node] += shift;
            node = self.threads[node];
        }
    }

    /// Makes `next` follow `node` in the thread.
    fn link(&mut self, node: usize, next: usize) {
        self.threads[node] = next;
        self.reverse_threads[next] = node;
    }

    /// Returns the cycle that `entering`, an edge at its lower bound, closes in the tree,
    /// as edges of the network in cycle order from `entering`. On an unbounded cycle every
    /// edge points the way the flow goes round, and none is artificial.
    pub(super) fn unbounded_cycle(&self, entering: usize) -> Vec<EdgeId> {
        let join = self.find_join(entering);
        let mut cycle = vec![entering];
        let mut node = self.heads[entering];
        while node != join {
            cycle.push(self.parent_edges[node]);
            node = self.parents[node];
        }
        let way_down = cycle.len();
        let mut node = self.tails[entering];
        while node != join {
            cycle.push(self.parent_edges[node]);
            node = self.parents[node];
        }
        cycle[way_down..].reverse();
        debug_assert!(cycle.iter().all(|&edge| edge < self.network_edges));
        cycle.into_iter().map(|edge| EdgeId::new(edge as u32)).collect()
    }
}
