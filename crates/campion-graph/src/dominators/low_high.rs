//! A low-high order of the dominator tree, from the semi-dominator information, by
//! Algorithms 8, 7 and 5 of Georgiadis and Tarjan (arXiv:1210.8303, section 6).
//!
//! Vertices are preorder numbers of the search, as in
//! [`lengauer_tarjan`](super::lengauer_tarjan), with the root as vertex 0. The parents
//! b(v) and r(v) of the two independent spanning trees B and R keep the paper's names.

use super::lengauer_tarjan::Search;
use crate::Digraph;

/// Returns the reachable vertices in a low-high order of the dominator tree that
/// `search` found, given each vertex's depth in that tree.
pub(super) fn order(graph: &Digraph, search: &Search, depths: &[u32]) -> Vec<u32> {
    let dominators = &search.immediate_dominators;
    let mut children = Groups::new(
        dominators.len(),
        (1..dominators.len()).map(|v| (dominators[v], v as u32)),
    );
    let tree_order = children.preorder();

    let mut trees = independent_trees(search);
    prefer_dominator_arcs(&mut trees, graph, search);
    derive_parents(&mut trees.b, dominators, depths, &tree_order);
    derive_parents(&mut trees.r, dominators, depths, &tree_order);

    let deletions = DerivedTrees::new(trees).delete_all(dominators);
    children.arrange(&list_positions(&deletions, dominators));
    children.preorder()
}

/// The parents of each vertex in two spanning trees B and R. In the trees as built they
/// are independent: the paths from the root to any vertex in the two share only its
/// dominators. Entry 0, the root's, has no meaning.
struct IndependentTrees {
    b: Vec<u32>,
    r: Vec<u32>,
}

/// Builds B and R by Algorithm 8. Each vertex shares its parent in the search, f(v), and
/// the tail of its last high-path arc, g(v), between the two. A vertex is blue, with
/// g(v) as its parent in B, if sd(v) = sd(rd(v)) or rd(v) is red, and red otherwise.
/// A relative dominator is at most its vertex, so its colour is already known.
fn independent_trees(search: &Search) -> IndependentTrees {
    let vertices = search.nodes.len();
    let mut trees = IndependentTrees {
        b: vec![0; vertices],
        r: vec![0; vertices],
    };
    let mut is_red = vec![false; vertices];
    for vertex in 1..vertices {
        let relative = search.relative_dominators[vertex] as usize;
        let is_blue = search.semidominators[vertex] == search.semidominators[relative] || is_red[relative];
        let (tree_parent, last_arc_tail) = (search.tree_parents[vertex], search.last_arc_tails[vertex]);
        (trees.b[vertex], trees.r[vertex]) = if is_blue {
            (last_arc_tail, tree_parent)
        } else {
            (tree_parent, last_arc_tail)
        };
        is_red[vertex] = !is_blue;
    }
    trees
}

/// Makes the immediate dominator both parents of each vertex it has an arc to, as Step 1
/// of Algorithm 7 does. Every other vertex then has two distinct parents, neither its
/// immediate dominator, which Step 4 relies on.
fn prefer_dominator_arcs(trees: &mut IndependentTrees, graph: &Digraph, search: &Search) {
    for (vertex, &node) in search.nodes.iter().enumerate().skip(1) {
        let dominator = search.nodes[search.immediate_dominators[vertex] as usize];
        if graph.in_arcs(node).iter().any(|&arc| graph.head(arc) == dominator) {
            trees.b[vertex] = search.immediate_dominators[vertex];
            trees.r[vertex] = search.immediate_dominators[vertex];
        }
    }
}

/// Replaces each tree arc (u, v) in `parents` by its derived arc, as Step 2 of Algorithm
/// 7 does. That is u itself if u is v's immediate dominator, and otherwise the ancestor
/// of u in the dominator tree that is v's sibling, at v's depth. A parent in B or R is
/// never dominated by its child, so that ancestor exists.
///
/// `tree_order` is a preorder of the dominator tree. Walking it keeps the current path
/// from the root, so each vertex reads the ancestors it needs as it is visited.
fn derive_parents(parents: &mut [u32], dominators: &[u32], depths: &[u32], tree_order: &[u32]) {
    let vertices = parents.len();
    let indirect = (1..vertices)
        .filter(|&v| parents[v] != dominators[v])
        .map(|v| (parents[v], v as u32));
    let children_by_parent = Groups::new(vertices, indirect);
    let mut path = vec![0; vertices];
    for &vertex in tree_order {
        path[depths[vertex as usize] as usize] = vertex;
        for &child in children_by_parent.members(vertex) {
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
struct DerivedTrees {
    b: DerivedTree,
    r: DerivedTree,
}

impl DerivedTrees {
    fn new(trees: IndependentTrees) -> Self {
        Self {
            b: DerivedTree::new(trees.b),
            r: DerivedTree::new(trees.r),
        }
    }

    /// Deletes every vertex but the root, and returns the deletions in order.
    ///
    /// A vertex can go when its in-degree in G′, which is 1 if both parents are its
    /// immediate dominator and 2 otherwise, exceeds its number of children in B′ and R′
    /// together. Such a vertex always exists while vertices remain, by the proof of
    /// Theorem 6.2. A deletion only lowers the counts of other vertices, so a vertex
    /// that can go stays able to, and a worklist finds them all in linear time.
    fn delete_all(mut self, dominators: &[u32]) -> Vec<Deletion> {
        let vertices = dominators.len();
        let mut is_deleted = vec![false; vertices];
        is_deleted[0] = true;
        let mut pending: Vec<u32> = (1..vertices as u32).filter(|&v| self.can_delete(v)).collect();
        let mut deletions = Vec::with_capacity(vertices.saturating_sub(1));
        while let Some(vertex) = pending.pop() {
            if is_deleted[vertex as usize] {
                continue;
            }
            is_deleted[vertex as usize] = true;
            let parents = [self.b.parents[vertex as usize], self.r.parents[vertex as usize]];
            deletions.push(self.delete(vertex));
            for parent in parents {
                if !is_deleted[parent as usize] && self.can_delete(parent) {
                    pending.push(parent);
                }
            }
        }
        assert_eq!(
            deletions.len(),
            vertices.saturating_sub(1),
            "Theorem 6.2 guarantees a deletable vertex while any remain"
        );
        deletions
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
struct DerivedTree {
    parents: Vec<u32>,
    child_counts: Vec<u32>,
    child_sums: Vec<u64>,
}

impl DerivedTree {
    fn new(parents: Vec<u32>) -> Self {
        let mut tree = Self {
            child_counts: vec![0; parents.len()],
            child_sums: vec![0; parents.len()],
            parents,
        };
        for vertex in 1..tree.parents.len() as u32 {
            tree.attach(vertex);
        }
        tree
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

/// Puts the deleted vertices back in reverse order, and returns each vertex's position
/// among its siblings, counting from 1.
///
/// This is the offline list order of Algorithm 5. Each vertex put back beside an anchor
/// hangs below the anchor in a tree of insertions, and each vertex put first hangs below
/// its immediate dominator, which heads the list of its children. A vertex owns an
/// interval of positions as large as its subtree there, and a list's head owns one more
/// position, 0, before them all. Putting a vertex back splits the vertex's interval off
/// the start or the end of its anchor's, or off the end of its head's. Intervals keep
/// list order, so comparing their starts says which of two vertices comes first, and at
/// the end each vertex keeps a single position.
fn list_positions(deletions: &[Deletion], dominators: &[u32]) -> Vec<u32> {
    let vertices = dominators.len();
    let mut sizes = vec![1; vertices];
    // The end of each head's interval, which starts at 0.
    let mut head_ends = vec![0; vertices];
    for deletion in deletions {
        let size = sizes[deletion.vertex as usize];
        match deletion.placement {
            Placement::First => head_ends[dominators[deletion.vertex as usize] as usize] += size,
            Placement::Beside { anchor, .. } => sizes[anchor as usize] += size,
        }
    }

    let mut intervals = vec![[0, 0]; vertices];
    for deletion in deletions.iter().rev() {
        let vertex = deletion.vertex as usize;
        let size = sizes[vertex];
        intervals[vertex] = match deletion.placement {
            Placement::First => {
                let head_end = &mut head_ends[dominators[vertex] as usize];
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
    intervals.iter().map(|&[start, _]| start).collect()
}

/// Vertices grouped by a key, each group a contiguous slice, which serves as a tree's
/// lists of children.
struct Groups {
    /// Where each key's group starts in `members`, with one more entry at the end.
    starts: Vec<u32>,
    members: Vec<u32>,
}

impl Groups {
    /// Groups the members of `keyed`, given as (key, member) pairs with keys below
    /// `keys`, in the order they come.
    fn new(keys: usize, keyed: impl Iterator<Item = (u32, u32)> + Clone) -> Self {
        let mut starts = vec![0; keys + 1];
        for (key, _) in keyed.clone() {
            starts[key as usize + 1] += 1;
        }
        for key in 0..keys {
            starts[key + 1] += starts[key];
        }
        let mut members = vec![0; starts[keys] as usize];
        let mut next = starts.clone();
        for (key, member) in keyed {
            members[next[key as usize] as usize] = member;
            next[key as usize] += 1;
        }
        Self { starts, members }
    }

    fn members(&self, key: u32) -> &[u32] {
        &self.members[self.starts[key as usize] as usize..self.starts[key as usize + 1] as usize]
    }

    /// Reorders each group by `positions`, which number the members of every group from 1.
    fn arrange(&mut self, positions: &[u32]) {
        let mut arranged = vec![0; self.members.len()];
        for key in 0..self.starts.len() - 1 {
            let start = self.starts[key] as usize;
            for &member in self.members(key as u32) {
                arranged[start + positions[member as usize] as usize - 1] = member;
            }
        }
        self.members = arranged;
    }

    /// Returns the vertices of the tree from vertex 0 in preorder, children in group order.
    fn preorder(&self) -> Vec<u32> {
        let mut order = Vec::with_capacity(self.starts.len() - 1);
        let mut pending = vec![0];
        while let Some(vertex) = pending.pop() {
            order.push(vertex);
            pending.extend(self.members(vertex).iter().rev());
        }
        order
    }
}
