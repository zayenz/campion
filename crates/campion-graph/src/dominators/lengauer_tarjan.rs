//! The simple Lengauer-Tarjan algorithm, which also keeps the semi-dominator
//! information that the low-high order needs.
//!
//! Every vertex is named by its preorder number in a depth-first search from the root,
//! which is vertex 0. In that numbering a node's dominators, semi-dominator and parent in
//! the search all have lower numbers than the node.

use super::Instance;
use crate::NodeId;

/// Marks a node the search does not reach, and a vertex with no ancestor in the linking
/// forest. A preorder number is below the node count, which a `u32` holds, so it cannot
/// equal this.
const UNSET: u32 = u32::MAX;

/// What the search finds, indexed by preorder number, with the buffers it reuses between
/// runs. Entry 0 is the root's, and only [`nodes`](Self::nodes) and
/// [`depths`](Self::depths) have a meaningful value there.
///
/// After [`run`](Self::run) the public fields describe that run. Every buffer reserves
/// room for a vertex per node of the graph, so a later run on a graph of no more nodes
/// allocates nothing, whichever nodes it reaches.
#[derive(Debug, Clone, Default)]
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
    /// Each vertex's depth in the dominator tree, where the root has depth zero.
    pub(super) depths: Vec<u32>,
    /// Each node's preorder number, or [`UNSET`], indexed by [`NodeId`].
    numbers: Vec<u32>,
    frames: Vec<Frame>,
    forest: Forest,
    buckets: Buckets,
}

/// The depth-first search's place in one vertex: the position in its node's
/// [`Digraph::out_arcs`](crate::Digraph::out_arcs) of the next arc to try.
#[derive(Debug, Clone, Copy)]
struct Frame {
    vertex: u32,
    next_arc: usize,
}

impl Search {
    /// Searches what the view of `instance` shows from its root, which is visible, and
    /// finds the dominators of every node it reaches.
    pub(super) fn run(&mut self, instance: &Instance<'_>) {
        self.reset(instance.graph.node_count());
        self.number_in_preorder(instance);
        let vertices = self.nodes.len();
        self.semidominators.extend(0..vertices as u32);
        self.last_arc_tails.resize(vertices, 0);
        self.relative_dominators.extend(0..vertices as u32);
        self.immediate_dominators.resize(vertices, 0);
        self.find_semidominators(instance);
        self.find_immediate_dominators();
        self.find_depths();
    }

    /// Empties every result and reserves room for `node_count` vertices.
    fn reset(&mut self, node_count: u32) {
        let nodes = node_count as usize;
        for buffer in [
            &mut self.tree_parents,
            &mut self.semidominators,
            &mut self.last_arc_tails,
            &mut self.relative_dominators,
            &mut self.immediate_dominators,
            &mut self.depths,
        ] {
            buffer.clear();
            buffer.reserve(nodes);
        }
        self.nodes.clear();
        self.nodes.reserve(nodes);
        self.numbers.clear();
        self.numbers.resize(nodes, UNSET);
        self.frames.clear();
        self.frames.reserve(nodes);
        self.forest.reset(nodes);
        self.buckets.reset(nodes);
    }

    /// Numbers the nodes the root reaches in the preorder of a depth-first search that
    /// takes each node's visible arcs in [`Digraph::out_arcs`](crate::Digraph::out_arcs)
    /// order, and records each vertex's parent in that search.
    fn number_in_preorder(&mut self, instance: &Instance<'_>) {
        let graph = instance.graph;
        self.discover(instance.root, 0);
        while let Some(frame) = self.frames.last_mut() {
            let node = self.nodes[frame.vertex as usize];
            let Some(&arc) = graph.out_arcs(node).get(frame.next_arc) else {
                self.frames.pop();
                continue;
            };
            frame.next_arc += 1;
            let (parent, head) = (frame.vertex, graph.head(arc));
            if self.numbers[head.index()] == UNSET && instance.view.shows_edge(arc.edge(), [node, head]) {
                self.discover(head, parent);
            }
        }
    }

    fn discover(&mut self, node: NodeId, parent: u32) {
        let vertex = self.nodes.len() as u32;
        self.numbers[node.index()] = vertex;
        self.nodes.push(node);
        self.tree_parents.push(parent);
        self.frames.push(Frame { vertex, next_arc: 0 });
    }

    /// Finds the semi-dominators, last arcs and relative dominators in reverse preorder.
    ///
    /// A vertex w's semi-dominator is the lowest of the semi-dominators found by
    /// evaluating each tail of a visible arc into w. A tail below w is still unlinked, so
    /// it evaluates to itself. Once the search has linked w below its parent, every
    /// vertex whose semi-dominator is that parent has its whole tree path below the
    /// parent linked, which gives its relative dominator.
    fn find_semidominators(&mut self, instance: &Instance<'_>) {
        for vertex in (1..self.nodes.len()).rev() {
            for source in instance.visible_sources(self.nodes[vertex]) {
                let tail = self.numbers[source.index()];
                if tail == UNSET || tail as usize == vertex {
                    continue;
                }
                let candidate = self.semidominators[self.forest.eval(tail, &self.semidominators) as usize];
                if candidate < self.semidominators[vertex] {
                    self.semidominators[vertex] = candidate;
                    self.last_arc_tails[vertex] = tail;
                }
            }
            self.buckets.add(self.semidominators[vertex], vertex as u32);
            let parent = self.tree_parents[vertex];
            self.forest.link(parent, vertex);
            while let Some(waiting) = self.buckets.take(parent) {
                self.relative_dominators[waiting as usize] = self.forest.eval(waiting, &self.semidominators);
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

    /// Finds each vertex's depth in the dominator tree. A dominator precedes its vertex,
    /// so its depth is already known.
    fn find_depths(&mut self) {
        self.depths.resize(self.nodes.len(), 0);
        for vertex in 1..self.nodes.len() {
            self.depths[vertex] = self.depths[self.immediate_dominators[vertex] as usize] + 1;
        }
    }
}

/// The linking forest of Lengauer and Tarjan, with path compression and no balancing.
#[derive(Debug, Clone, Default)]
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
    /// Makes every vertex below `vertices` a root of its own tree.
    fn reset(&mut self, vertices: usize) {
        self.ancestors.clear();
        self.ancestors.resize(vertices, UNSET);
        self.labels.clear();
        self.labels.extend(0..vertices as u32);
        self.path.clear();
        self.path.reserve(vertices);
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
#[derive(Debug, Clone, Default)]
struct Buckets {
    firsts: Vec<u32>,
    nexts: Vec<u32>,
}

impl Buckets {
    /// Empties the bucket of every vertex below `vertices`.
    fn reset(&mut self, vertices: usize) {
        self.firsts.clear();
        self.firsts.resize(vertices, UNSET);
        self.nexts.clear();
        self.nexts.resize(vertices, UNSET);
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
