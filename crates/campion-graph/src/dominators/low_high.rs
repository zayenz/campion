//! A low-high order of the dominator tree, from the semi-dominator information, by
//! Algorithms 8, 7 and 5 of Georgiadis and Tarjan (arXiv:1210.8303, section 6).
//!
//! Vertices are preorder numbers of the search, as in
//! [`lengauer_tarjan`](super::lengauer_tarjan), with the root as vertex 0. The parents
//! b(v) and r(v) of the two independent spanning trees B and R keep the paper's names.

use super::Instance;
use super::lengauer_tarjan::Search;

/// The buffers that finding a low-high order reuses between runs. After
/// [`find`](Self::find), [`order`](Self::order) holds that run's order. Every buffer
/// reserves room for a vertex per node of the graph, so a later run on a graph of no more
/// nodes allocates nothing, whichever nodes the search reached.
#[derive(Debug, Clone, Default)]
pub(super) struct LowHighOrder {
    /// The reachable vertices in a low-high order of the dominator tree.
    order: Vec<u32>,
    /// The children of each vertex in the dominator tree.
    children: Groups,
    /// A preorder of the dominator tree before its children are arranged.
    tree_order: Vec<u32>,
    trees: DerivedTrees,
    is_red: Vec<bool>,
    /// The vertices whose parent in B or R is not their immediate dominator, grouped by
    /// that parent.
    indirect_children: Groups,
    /// The path from the root to the vertex that [`derive_parents`] visits.
    path: Vec<u32>,
    deletions: Deletions,
    positions: ListPositions,
}

impl LowHighOrder {
    /// Returns the order that the last [`find`](Self::find) found.
    pub(super) fn order(&self) -> &[u32] {
        &self.order
    }

    /// Finds a low-high order of the dominator tree that `search` found on `instance`.
    pub(super) fn find(&mut self, instance: &Instance<'_>, search: &Search) {
        let nodes = instance.graph.node_count() as usize;
        let dominators = &search.immediate_dominators;
        let vertices = dominators.len();
        for buffer in [&mut self.order, &mut self.tree_order, &mut self.path] {
            buffer.clear();
            buffer.reserve(nodes);
        }
        self.is_red.clear();
        self.is_red.reserve(nodes);
        self.children
            .fill(nodes, vertices, (1..vertices).map(|v| (dominators[v], v as u32)));
        self.children.preorder(&mut self.tree_order);

        self.trees.reset(nodes);
        self.find_independent_trees(search);
        prefer_dominator_arcs(&mut self.trees, instance, search);
        for parents in [&mut self.trees.b.parents, &mut self.trees.r.parents] {
            let indirect = (1..vertices)
                .filter(|&v| parents[v] != dominators[v])
                .map(|v| (parents[v], v as u32));
            self.indirect_children.fill(nodes, vertices, indirect);
            derive_parents(
                parents,
                &self.indirect_children,
                &mut self.path,
                search,
                &self.tree_order,
            );
        }
        self.trees.count_children();

        self.deletions.delete_all(&mut self.trees, dominators, nodes);
        self.positions.find(&self.deletions.deletions, dominators, nodes);
        self.children.arrange(&self.positions.positions);
        self.children.preorder(&mut self.order);
    }

    /// Builds B and R by Algorithm 8, as the parents of the two derived trees. Each
    /// vertex shares its parent in the search, f(v), and the tail of its last high-path
    /// arc, g(v), between the two. A vertex is blue, with g(v) as its parent in B, if
    /// sd(v) = sd(rd(v)) or rd(v) is red, and red otherwise. A relative dominator is at
    /// most its vertex, so its colour is already known.
    ///
    /// In the trees as built, the paths from the root to any vertex in the two share only
    /// its dominators. Entry 0, the root's, has no meaning.
    fn find_independent_trees(&mut self, search: &Search) {
        let vertices = search.nodes.len();
        let (b, r) = (&mut self.trees.b.parents, &mut self.trees.r.parents);
        b.resize(vertices, 0);
        r.resize(vertices, 0);
        self.is_red.resize(vertices, false);
        for vertex in 1..vertices {
            let relative = search.relative_dominators[vertex] as usize;
            let is_blue = search.semidominators[vertex] == search.semidominators[relative] || self.is_red[relative];
            let (tree_parent, last_arc_tail) = (search.tree_parents[vertex], search.last_arc_tails[vertex]);
            (b[vertex], r[vertex]) = if is_blue {
                (last_arc_tail, tree_parent)
            } else {
                (tree_parent, last_arc_tail)
            };
            self.is_red[vertex] = !is_blue;
        }
    }
}

/// Makes the immediate dominator both parents of each vertex it has a visible arc to, as
/// Step 1 of Algorithm 7 does. Every other vertex then has two distinct parents, neither
/// its immediate dominator, which Step 4 relies on.
fn prefer_dominator_arcs(trees: &mut DerivedTrees, instance: &Instance<'_>, search: &Search) {
    for (vertex, &node) in search.nodes.iter().enumerate().skip(1) {
        let dominator_vertex = search.immediate_dominators[vertex];
        let dominator = search.nodes[dominator_vertex as usize];
        if instance.visible_sources(node).any(|source| source == dominator) {
            trees.b.parents[vertex] = dominator_vertex;
            trees.r.parents[vertex] = dominator_vertex;
        }
    }
}

/// Replaces each tree arc (u, v) in `parents` by its derived arc, as Step 2 of Algorithm
/// 7 does. That is u itself if u is v's immediate dominator, and otherwise the ancestor
/// of u in the dominator tree that is v's sibling, at v's depth. A parent in B or R is
/// never dominated by its child, so that ancestor exists.
///
/// `indirect_children` groups the vertices of the second kind by their parent, and
/// `tree_order` is a preorder of the dominator tree. Walking it keeps the current `path`
/// from the root, so each vertex reads the ancestors it needs as it is visited. Entries
/// of `path` past the current depth are stale and never read.
fn derive_parents(
    parents: &mut [u32],
    indirect_children: &Groups,
    path: &mut Vec<u32>,
    search: &Search,
    tree_order: &[u32],
) {
    let depths = &search.depths;
    path.resize(parents.len(), 0);
    for &vertex in tree_order {
        path[depths[vertex as usize] as usize] = vertex;
        for &child in indirect_children.members(vertex) {
            parents[child as usize] = path[depths[child as usize] as usize];
        }
    }
}

/// Where Step 4 of Algorithm 7 puts a vertex back among its siblings.
#[derive(Debug, Clone, Copy)]
enum Placement {
    /// Anywhere, because the immediate dominator has an arc to the vertex. It goes first.
    First,
    /// Just beside `anchor`, on the side where `other` lies, so that the two parents
    /// end up on either side of the vertex.
    Beside { anchor: u32, other: u32 },
}

/// A vertex that Step 4 deleted, and how to put it back.
#[derive(Debug, Clone, Copy)]
struct Deletion {
    vertex: u32,
    placement: Placement,
}

/// The derived trees B′ and R′, from which Step 4 deletes vertices one at a time.
#[derive(Debug, Clone, Default)]
struct DerivedTrees {
    b: DerivedTree,
    r: DerivedTree,
}

impl DerivedTrees {
    /// Empties both trees and reserves room for `nodes` vertices.
    fn reset(&mut self, nodes: usize) {
        self.b.reset(nodes);
        self.r.reset(nodes);
    }

    /// Counts the children of every vertex, once both trees have their parents.
    fn count_children(&mut self) {
        self.b.count_children();
        self.r.count_children();
    }

    fn can_delete(&self, vertex: u32) -> bool {
        let in_degree = if self.has_dominator_arc(vertex) { 1 } else { 2 };
        in_degree > self.b.child_counts[vertex as usize] + self.r.child_counts[vertex as usize]
    }

    /// Returns whether both parents of `vertex` are its immediate dominator, which by the
    /// invariant of Step 4 means that it has an arc from it.
    fn has_dominator_arc(&self, vertex: u32) -> bool {
        self.b.parents[vertex as usize] == self.r.parents[vertex as usize]
    }

    /// Deletes `vertex`, which can go, and says how to put it back.
    ///
    /// With two parents and at most one child, the vertex is a leaf in one tree. In the
    /// other its child, if it has one, moves up to the vertex's parent there, which is
    /// where the vertex is put back beside.
    fn delete(&mut self, vertex: u32) -> Deletion {
        let placement = if self.has_dominator_arc(vertex) {
            Placement::First
        } else {
            let (spliced, leaf) = if self.r.child_counts[vertex as usize] == 0 {
                (&mut self.b, &self.r)
            } else {
                (&mut self.r, &self.b)
            };
            spliced.splice_out(vertex);
            Placement::Beside {
                anchor: spliced.parents[vertex as usize],
                other: leaf.parents[vertex as usize],
            }
        };
        self.b.detach(vertex);
        self.r.detach(vertex);
        Deletion { vertex, placement }
    }
}

/// One derived tree, B′ or R′, with the count and the sum of each vertex's children, so
/// that a vertex with one child finds it in constant time.
#[derive(Debug, Clone, Default)]
struct DerivedTree {
    parents: Vec<u32>,
    child_counts: Vec<u32>,
    child_sums: Vec<u64>,
}

impl DerivedTree {
    fn reset(&mut self, nodes: usize) {
        self.parents.clear();
        self.parents.reserve(nodes);
        self.child_counts.clear();
        self.child_counts.reserve(nodes);
        self.child_sums.clear();
        self.child_sums.reserve(nodes);
    }

    fn count_children(&mut self) {
        self.child_counts.resize(self.parents.len(), 0);
        self.child_sums.resize(self.parents.len(), 0);
        for vertex in 1..self.parents.len() as u32 {
            self.attach(vertex);
        }
    }

    /// Moves the child of `vertex`, if it has one, to the parent of `vertex`.
    fn splice_out(&mut self, vertex: u32) {
        if self.child_counts[vertex as usize] == 1 {
            let child = self.child_sums[vertex as usize] as u32;
            self.detach(child);
            self.parents[child as usize] = self.parents[vertex as usize];
            self.attach(child);
        }
    }

    fn attach(&mut self, vertex: u32) {
        let parent = self.parents[vertex as usize] as usize;
        self.child_counts[parent] += 1;
        self.child_sums[parent] += u64::from(vertex);
    }

    fn detach(&mut self, vertex: u32) {
        let parent = self.parents[vertex as usize] as usize;
        self.child_counts[parent] -= 1;
        self.child_sums[parent] -= u64::from(vertex);
    }
}

/// The deletions of Step 4, in order, with the worklist that finds them.
#[derive(Debug, Clone, Default)]
struct Deletions {
    deletions: Vec<Deletion>,
    is_deleted: Vec<bool>,
    /// Vertices that can go. A vertex can be here more than once: once at the start and
    /// once per deletion of its child in each tree, so at most three times.
    pending: Vec<u32>,
}

impl Deletions {
    /// Deletes every vertex but the root from `trees`, and keeps the deletions in order.
    /// `nodes` bounds the number of vertices.
    ///
    /// A vertex can go when its in-degree in G′, which is 1 if both parents are its
    /// immediate dominator and 2 otherwise, exceeds its number of children in B′ and R′
    /// together. Such a vertex always exists while vertices remain, by the proof of
    /// Theorem 6.2. A deletion only lowers the counts of other vertices, so a vertex
    /// that can go stays able to, and a worklist finds them all in linear time.
    fn delete_all(&mut self, trees: &mut DerivedTrees, dominators: &[u32], nodes: usize) {
        let vertices = dominators.len();
        self.deletions.clear();
        self.deletions.reserve(nodes);
        self.is_deleted.clear();
        self.is_deleted.reserve(nodes);
        self.is_deleted.resize(vertices, false);
        self.is_deleted[0] = true;
        self.pending.clear();
        self.pending.reserve(3 * nodes);
        self.pending
            .extend((1..vertices as u32).filter(|&v| trees.can_delete(v)));
        while let Some(vertex) = self.pending.pop() {
            if self.is_deleted[vertex as usize] {
                continue;
            }
            self.is_deleted[vertex as usize] = true;
            let parents = [trees.b.parents[vertex as usize], trees.r.parents[vertex as usize]];
            self.deletions.push(trees.delete(vertex));
            for parent in parents {
                if !self.is_deleted[parent as usize] && trees.can_delete(parent) {
                    self.pending.push(parent);
                }
            }
        }
        assert_eq!(
            self.deletions.len(),
            vertices - 1,
            "Theorem 6.2 guarantees a deletable vertex while any remain"
        );
    }
}

/// Each vertex's position among its siblings, counting from 1, with the buffers that
/// find them.
#[derive(Debug, Clone, Default)]
struct ListPositions {
    positions: Vec<u32>,
    sizes: Vec<u32>,
    /// The end of each head's interval, which starts at 0.
    head_ends: Vec<u32>,
    intervals: Vec<[u32; 2]>,
}

impl ListPositions {
    /// Puts the deleted vertices back in reverse order, and finds each vertex's position
    /// among its siblings. `nodes` bounds the number of vertices.
    ///
    /// This is the offline list order of Algorithm 5. Each vertex put back beside an
    /// anchor hangs below the anchor in a tree of insertions, and each vertex put first
    /// hangs below its immediate dominator, which heads the list of its children. A
    /// vertex owns an interval of positions as large as its subtree there, and a list's
    /// head owns one more position, 0, before them all. Putting a vertex back splits the
    /// vertex's interval off the start or the end of its anchor's, or off the end of its
    /// head's. Intervals keep list order, so comparing their starts says which of two
    /// vertices comes first, and at the end each vertex keeps a single position.
    fn find(&mut self, deletions: &[Deletion], dominators: &[u32], nodes: usize) {
        let vertices = dominators.len();
        for buffer in [&mut self.positions, &mut self.sizes, &mut self.head_ends] {
            buffer.clear();
            buffer.reserve(nodes);
        }
        self.sizes.resize(vertices, 1);
        self.head_ends.resize(vertices, 0);
        for deletion in deletions {
            let size = self.sizes[deletion.vertex as usize];
            match deletion.placement {
                Placement::First => self.head_ends[dominators[deletion.vertex as usize] as usize] += size,
                Placement::Beside { anchor, .. } => self.sizes[anchor as usize] += size,
            }
        }

        let intervals = &mut self.intervals;
        intervals.clear();
        intervals.reserve(nodes);
        intervals.resize(vertices, [0, 0]);
        for deletion in deletions.iter().rev() {
            let vertex = deletion.vertex as usize;
            let size = self.sizes[vertex];
            intervals[vertex] = match deletion.placement {
                Placement::First => {
                    let head_end = &mut self.head_ends[dominators[vertex] as usize];
                    *head_end -= size;
                    [*head_end + 1, *head_end + size]
                }
                Placement::Beside { anchor, other } => {
                    let [start, end] = intervals[anchor as usize];
                    if intervals[other as usize][0] > start {
                        intervals[anchor as usize] = [start, end - size];
                        [end - size + 1, end]
                    } else {
                        intervals[anchor as usize] = [start + size, end];
                        [start, start + size - 1]
                    }
                }
            };
        }
        self.positions.extend(intervals.iter().map(|&[start, _]| start));
    }
}

/// Vertices grouped by a key, each group a contiguous slice, which serves as a tree's
/// lists of children.
#[derive(Debug, Clone, Default)]
struct Groups {
    /// Where each key's group starts in `members`, with one more entry at the end.
    starts: Vec<u32>,
    members: Vec<u32>,
    /// Room for filling and arranging the groups, and for the stack of a preorder.
    scratch: Vec<u32>,
}

impl Groups {
    /// Groups the members of `keyed`, given as (key, member) pairs with keys below
    /// `keys`, in the order they come. `nodes` bounds the keys and the members.
    fn fill(&mut self, nodes: usize, keys: usize, keyed: impl Iterator<Item = (u32, u32)> + Clone) {
        for buffer in [&mut self.starts, &mut self.members, &mut self.scratch] {
            buffer.clear();
            buffer.reserve(nodes + 1);
        }
        self.starts.resize(keys + 1, 0);
        for (key, _) in keyed.clone() {
            self.starts[key as usize + 1] += 1;
        }
        for key in 0..keys {
            self.starts[key + 1] += self.starts[key];
        }
        self.members.resize(self.starts[keys] as usize, 0);
        let next = &mut self.scratch;
        next.extend_from_slice(&self.starts);
        for (key, member) in keyed {
            self.members[next[key as usize] as usize] = member;
            next[key as usize] += 1;
        }
    }

    fn members(&self, key: u32) -> &[u32] {
        &self.members[self.starts[key as usize] as usize..self.starts[key as usize + 1] as usize]
    }

    /// Reorders each group by `positions`, which number the members of every group from 1.
    fn arrange(&mut self, positions: &[u32]) {
        let arranged = &mut self.scratch;
        arranged.clear();
        arranged.resize(self.members.len(), 0);
        for key in 0..self.starts.len() - 1 {
            let start = self.starts[key] as usize;
            let end = self.starts[key + 1] as usize;
            for &member in &self.members[start..end] {
                arranged[start + positions[member as usize] as usize - 1] = member;
            }
        }
        std::mem::swap(&mut self.members, &mut self.scratch);
    }

    /// Writes into `order` the vertices of the tree from vertex 0 in preorder, children
    /// in group order. `order` needs room for every vertex to allocate nothing.
    fn preorder(&mut self, order: &mut Vec<u32>) {
        order.clear();
        let pending = &mut self.scratch;
        pending.clear();
        pending.push(0);
        while let Some(vertex) = pending.pop() {
            order.push(vertex);
            let (start, end) = (
                self.starts[vertex as usize] as usize,
                self.starts[vertex as usize + 1] as usize,
            );
            pending.extend(self.members[start..end].iter().rev());
        }
    }
}
