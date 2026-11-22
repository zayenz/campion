//! The simple Lengauer-Tarjan algorithm, which also keeps the semi-dominator
//! information that the low-high order needs.
//!
//! Every vertex is named by its preorder number in a depth-first search from the root,
//! which is vertex 0. In that numbering a node's dominators, semi-dominator and parent in
//! the search all have lower numbers than the node.

use crate::{Digraph, NodeId, directed_dfs};

/// Marks a node the search does not reach, and a vertex with no ancestor in the linking
/// forest. A preorder number is below the node count, which a `u32` holds, so it cannot
/// equal this.
const UNSET: u32 = u32::MAX;

/// What the search finds, indexed by preorder number. Entry 0 is the root's, and only
/// [`nodes`](Self::nodes) has a meaningful value there.
pub(super) struct Search {
    /// The node of each vertex.
    pub(super) nodes: Vec<NodeId>,
    /// Each vertex's parent in the depth-first spanning tree, f(v) in the paper.
    pub(super) tree_parents: Vec<u32>,
    /// Each vertex's semi-dominator sd(v): the lowest vertex with a path to it whose
    /// inner vertices are all higher than it.
    pub(super) semidominators: Vec<u32>,
    /// The tail g(v) of an arc that is last on such a path from sd(v).
    pub(super) last_arc_tails: Vec<u32>,
    /// A relative dominator rd(v): a vertex of lowest semi-dominator on the tree path
    /// from below sd(v) down to v. Any vertex of lowest semi-dominator serves, by Lemma
    /// 6.7 of Georgiadis and Tarjan.
    pub(super) relative_dominators: Vec<u32>,
    pub(super) immediate_dominators: Vec<u32>,
}

/// Searches `graph` from `root`, which is one of its nodes, and finds the dominators of
/// every node it reaches.
pub(super) fn search(graph: &Digraph, root: NodeId) -> Search {
    let dfs = directed_dfs(graph, root);
    let mut numbers = vec![UNSET; graph.node_count() as usize];
    for (number, node) in dfs.order.iter().enumerate() {
        numbers[node.index()] = number as u32;
    }
    let tree_parents = dfs
        .order
        .iter()
        .map(|node| dfs.parents[node.index()].map_or(0, |parent| numbers[parent.node.index()]))
        .collect();
    let vertices = dfs.order.len() as u32;
    let mut search = Search {
        nodes: dfs.order,
        tree_parents,
        semidominators: (0..vertices).collect(),
        last_arc_tails: vec![0; vertices as usize],
        relative_dominators: (0..vertices).collect(),
        immediate_dominators: vec![0; vertices as usize],
    };
    search.find_semidominators(graph, &numbers);
    search.find_immediate_dominators();
    search
}

impl Search {
    /// Returns each vertex's depth in the dominator tree, where the root has depth zero.
    pub(super) fn depths(&self) -> Vec<u32> {
        let mut depths = vec![0; self.nodes.len()];
        for vertex in 1..depths.len() {
            depths[vertex] = depths[self.immediate_dominators[vertex] as usize] + 1;
        }
        depths
    }

    /// Finds the semi-dominators, last arcs and relative dominators in reverse preorder.
    /// `numbers` gives each node's preorder number, or [`UNSET`].
    ///
    /// A vertex w's semi-dominator is the lowest of the semi-dominators found by
    /// evaluating each tail of an arc into w. A tail below w is still unlinked, so it
    /// evaluates to itself. Once the search has linked w below its parent, every vertex
    /// whose semi-dominator is that parent has its whole tree path below the parent
    /// linked, which gives its relative dominator.
    fn find_semidominators(&mut self, graph: &Digraph, numbers: &[u32]) {
        let vertices = self.nodes.len();
        let mut forest = Forest::new(vertices);
        let mut buckets = Buckets::new(vertices);
        for vertex in (1..vertices).rev() {
            for &arc in graph.in_arcs(self.nodes[vertex]) {
                let tail = numbers[graph.head(arc).index()];
                if tail == UNSET || tail as usize == vertex {
                    continue;
                }
                let candidate = self.semidominators[forest.eval(tail, &self.semidominators) as usize];
                if candidate < self.semidominators[vertex] {
                    self.semidominators[vertex] = candidate;
                    self.last_arc_tails[vertex] = tail;
                }
            }
            buckets.add(self.semidominators[vertex], vertex as u32);
            let parent = self.tree_parents[vertex];
            forest.link(parent, vertex);
            while let Some(waiting) = buckets.take(parent) {
                self.relative_dominators[waiting as usize] = forest.eval(waiting, &self.semidominators);
            }
        }
    }

    /// Finds the immediate dominators in preorder, by Lemma 6.4 of Georgiadis and Tarjan:
    /// d(v) is sd(v) if sd(v) = sd(rd(v)), and d(rd(v)) otherwise. A relative dominator
    /// is at most its vertex, so its dominator is already known.
    fn find_immediate_dominators(&mut self) {
        for vertex in 1..self.nodes.len() {
            let relative = self.relative_dominators[vertex] as usize;
            self.immediate_dominators[vertex] = if self.semidominators[relative] == self.semidominators[vertex] {
                self.semidominators[vertex]
            } else {
                self.immediate_dominators[relative]
            };
        }
    }
}

/// The linking forest of Lengauer and Tarjan, with path compression and no balancing.
struct Forest {
    /// Each vertex's ancestor in the forest, which path compression moves up, or
    /// [`UNSET`] at a root.
    ancestors: Vec<u32>,
    /// Each vertex's vertex of lowest semi-dominator on the forest path from below the
    /// ancestor it points to down to itself.
    labels: Vec<u32>,
    /// The vertices that a compression updates, reused between calls.
    path: Vec<u32>,
}

impl Forest {
    fn new(vertices: usize) -> Self {
        Self {
            ancestors: vec![UNSET; vertices],
            labels: (0..vertices as u32).collect(),
            path: Vec::new(),
        }
    }

    fn link(&mut self, parent: u32, child: usize) {
        self.ancestors[child] = parent;
    }

    /// Returns the vertex of lowest semi-dominator on the forest path from below the
    /// root of `vertex`'s tree down to `vertex`, or `vertex` itself if it is a root.
    fn eval(&mut self, vertex: u32, semidominators: &[u32]) -> u32 {
        if self.ancestors[vertex as usize] == UNSET {
            return vertex;
        }
        self.compress(vertex, semidominators);
        self.labels[vertex as usize]
    }

    /// Points every vertex on the path from `vertex` up to the child of its tree's root
    /// at that child, carrying the labels down. This is the recursive compression of
    /// Lengauer and Tarjan, unwound onto an explicit stack: the path is walked up first,
    /// then updated from the top down.
    fn compress(&mut self, vertex: u32, semidominators: &[u32]) {
        let mut top = vertex;
        while self.ancestors[self.ancestors[top as usize] as usize] != UNSET {
            self.path.push(top);
            top = self.ancestors[top as usize];
        }
        while let Some(lower) = self.path.pop() {
            let lower = lower as usize;
            let ancestor = self.ancestors[lower] as usize;
            let (ancestor_label, label) = (self.labels[ancestor], self.labels[lower]);
            if semidominators[ancestor_label as usize] < semidominators[label as usize] {
                self.labels[lower] = ancestor_label;
            }
            self.ancestors[lower] = self.ancestors[ancestor];
        }
    }
}

/// For each vertex, the vertices whose semi-dominator it is and whose relative dominator
/// is still unknown, as linked lists.
struct Buckets {
    firsts: Vec<u32>,
    nexts: Vec<u32>,
}

impl Buckets {
    fn new(vertices: usize) -> Self {
        Self {
            firsts: vec![UNSET; vertices],
            nexts: vec![UNSET; vertices],
        }
    }

    fn add(&mut self, bucket: u32, vertex: u32) {
        self.nexts[vertex as usize] = self.firsts[bucket as usize];
        self.firsts[bucket as usize] = vertex;
    }

    fn take(&mut self, bucket: u32) -> Option<u32> {
        let first = self.firsts[bucket as usize];
        if first == UNSET {
            return None;
        }
        self.firsts[bucket as usize] = self.nexts[first as usize];
        Some(first)
    }
}
