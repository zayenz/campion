use super::minimum_degree::DegreeBuckets;
use super::{GeneralMatching, is_matchable};
use crate::{ArcId, EdgeId, Graph, NodeId, UnionFind, View};

/// The buffers of [`maximum_matching`](super::maximum_matching) and its last result,
/// reused between calls.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a graph with no
/// more nodes and no more edges than it has seen, and a result replaces the one
/// before it:
///
/// ```
/// use campion_graph::Graph;
/// use campion_graph::matching::GeneralMatchingWorkspace;
///
/// let mut workspace = GeneralMatchingWorkspace::new();
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
/// workspace.maximum(&triangle);
/// assert_eq!(workspace.edges().len(), 1);
///
/// let pair = Graph::from_edges(4, &[0, 2], &[1, 3])?;
/// workspace.maximum(&pair);
/// assert_eq!(workspace.edges().len(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Before the first solve, its results are empty.
///
/// [`maximum_from`](Self::maximum_from) starts from a caller's partial matching
/// instead of the minimum-degree start, and searches only for what that leaves:
///
/// ```
/// use campion_graph::matching::GeneralMatchingWorkspace;
/// use campion_graph::{EdgeId, Graph};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
/// let mut workspace = GeneralMatchingWorkspace::new();
///
/// workspace.maximum_from(&path, &[EdgeId::new(1)]);
///
/// assert_eq!(workspace.edges(), [EdgeId::new(0), EdgeId::new(2)]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct GeneralMatchingWorkspace {
    mates: Vec<Option<ArcId>>,
    edges: Vec<EdgeId>,
    barrier: Vec<NodeId>,
    /// Per node, its place in the alternating forest. A failed tree keeps its labels.
    labels: Vec<Label>,
    blossom_sets: Blossoms,
    /// Per even node that entered a tree as the mate of an odd node, or as its root,
    /// when it did so in this search. Only bases are read, and an ancestor is older.
    ages: Vec<u32>,
    clock: u32,
    /// The even nodes still to scan, last in first out. This order is what makes one
    /// end of a blossom's bridge an ancestor of the other.
    stack: Vec<Frame>,
    /// The nodes this search labelled, to forget if it augments.
    labelled: Vec<NodeId>,
    /// The explicit stack of [`augment`](Self::augment).
    rematches: Vec<Rematch>,
    buckets: DegreeBuckets,
    searches: u64,
    blossoms: u64,
}

/// A node's place in the alternating forest. After the last search, these are the
/// Gallai-Edmonds decomposition: `Root`, `Even` and `Bridged` are the set D, `Odd` is
/// the set A, and `Unreached` is the set C.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Unreached,
    /// A matched node reached along a tree edge, whose mate is even.
    Odd,
    /// A free node at the root of its tree.
    Root,
    /// The mate of an odd node. `tree_arc` runs from an even node to that odd node.
    Even {
        tree_arc: ArcId,
    },
    /// A node that was odd until `bridge` closed a blossom around it.
    Bridged {
        bridge: ArcId,
    },
}

/// A node still to scan.
#[derive(Debug, Clone, Copy)]
struct Frame {
    node: NodeId,
    /// The next of its arcs to try.
    position: usize,
}

/// A step of [`augment`](GeneralMatchingWorkspace::augment): match `node` along `arc`,
/// then fix the path that leaves behind.
#[derive(Debug, Clone, Copy)]
struct Rematch {
    node: NodeId,
    arc: ArcId,
}

/// The blossoms of the current search: a union-find over nodes, with the base of each
/// set. The graph itself never changes.
#[derive(Debug, Clone, Default)]
struct Blossoms {
    sets: UnionFind,
    /// Per representative of a set, the base of that set.
    bases: Vec<NodeId>,
}

impl Blossoms {
    fn reset(&mut self, node_count: u32) {
        self.sets.reset(node_count);
        self.bases.clear();
        self.bases.extend((0..node_count).map(NodeId::new));
    }

    fn base_of(&mut self, node: NodeId) -> NodeId {
        self.bases[self.sets.find(node).index()]
    }

    /// Puts `node` in the blossom of `base`. A lookup is right after every step of a
    /// contraction, because this names the base again.
    fn merge(&mut self, node: NodeId, base: NodeId) {
        self.sets.union(node, base);
        self.bases[self.sets.find(base).index()] = base;
    }

    /// Makes each of `nodes` a blossom of its own. `nodes` must hold whole blossoms.
    fn release(&mut self, nodes: &[NodeId]) {
        self.sets.release(nodes);
        for &node in nodes {
            self.bases[node.index()] = node;
        }
    }
}

impl GeneralMatchingWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a maximum matching of `graph`, as
    /// [`maximum_matching`](super::maximum_matching) does, and keeps it here.
    pub fn maximum(&mut self, graph: &Graph) {
        self.maximum_in(graph, View::ALL);
    }

    /// Finds a maximum matching of what `view` shows of `graph`, as
    /// [`maximum`](Self::maximum) does. `view` must fit `graph`.
    pub(super) fn maximum_in(&mut self, graph: &Graph, view: View<'_>) {
        self.mates.clear();
        self.reset(graph);
        self.buckets.match_greedily(graph, view, &mut self.mates);
        self.augment_to_maximum(graph, view);
    }

    /// Finds a maximum matching of `graph` as [`maximum`](Self::maximum) does, but
    /// starts from `seed` instead of the minimum-degree start.
    ///
    /// The seed is read in order. An edge stays if it exists, is not a self-loop and
    /// shares no node with an edge already kept, and any other entry is dropped, so a
    /// stale seed costs time and never correctness. An empty seed means no start at
    /// all. The result can differ from [`maximum`](Self::maximum) in which edges it
    /// holds, but not in its size or its barrier.
    ///
    /// `seed` cannot borrow from this workspace, so a caller that continues from the
    /// last result copies [`edges`](Self::edges) first.
    pub fn maximum_from(&mut self, graph: &Graph, seed: &[EdgeId]) {
        self.maximum_from_in(graph, View::ALL, seed);
    }

    /// Finds a maximum matching of what `view` shows of `graph`, as
    /// [`maximum_from`](Self::maximum_from) does. `view` must fit `graph`, and `seed` must
    /// hold visible edges only, because an edge is planted without asking `view`.
    pub(super) fn maximum_from_in(&mut self, graph: &Graph, view: View<'_>, seed: &[EdgeId]) {
        self.mates.clear();
        self.reset(graph);
        self.plant(graph, seed);
        self.augment_to_maximum(graph, view);
    }

    /// Returns, per node, the arc leaving it along its matched edge, or `None` if it
    /// is free.
    pub fn mates(&self) -> &[Option<ArcId>] {
        &self.mates
    }

    /// Returns the matched edges, in ascending id order.
    pub fn edges(&self) -> &[EdgeId] {
        &self.edges
    }

    /// Returns the Gallai-Edmonds set A, in ascending id order, which
    /// [`Instance::check_barrier`](super::Instance::check_barrier) takes as proof.
    pub fn barrier(&self) -> &[NodeId] {
        &self.barrier
    }

    /// Returns how many alternating trees the last solve grew, one per free node it
    /// met. Zero means that every node was matched before the search.
    pub fn searches(&self) -> u64 {
        self.searches
    }

    /// Returns how many blossoms the last solve closed.
    pub fn blossoms(&self) -> u64 {
        self.blossoms
    }

    pub(super) fn into_matching(self) -> GeneralMatching {
        GeneralMatching {
            mates: self.mates,
            edges: self.edges,
            barrier: self.barrier,
        }
    }

    /// Sizes every buffer for `graph`, and keeps what `mates` holds. Each list reserves
    /// its limit, so that a warm workspace never grows during a solve: a matching has
    /// at most n / 2 edges, a barrier as many nodes because each has a mate of its own
    /// in D, a search labels and scans a node at most once, and an augmentation holds
    /// at most n + 1 steps.
    fn reset(&mut self, graph: &Graph) {
        let nodes = graph.node_count() as usize;
        self.searches = 0;
        self.blossoms = 0;
        self.mates.resize(nodes, None);
        self.labels.clear();
        self.labels.resize(nodes, Label::Unreached);
        self.ages.resize(nodes, 0);
        self.blossom_sets.reset(graph.node_count());
        self.edges.clear();
        self.edges.reserve(nodes / 2);
        self.barrier.clear();
        self.barrier.reserve(nodes / 2);
        self.stack.clear();
        self.stack.reserve(nodes);
        self.labelled.clear();
        self.labelled.reserve(nodes);
        self.rematches.clear();
        self.rematches.reserve(nodes + 1);
        self.buckets.reserve(graph);
    }

    /// Matches the edges of `seed` that [`maximum_from`](Self::maximum_from) keeps.
    fn plant(&mut self, graph: &Graph, seed: &[EdgeId]) {
        for &edge in seed {
            let Some(&[first, second]) = graph.edges().get(edge.index()) else {
                continue;
            };
            let is_free = |node: NodeId| self.mates[node.index()].is_none();
            if first != second && is_free(first) && is_free(second) {
                let forward = ArcId::new(2 * edge.index() as u32);
                self.mates[first.index()] = Some(forward);
                self.mates[second.index()] = Some(forward.rev());
            }
        }
    }

    /// Grows a tree from every free node, and collects the result. One pass is enough:
    /// a node matched by a search stays matched, and a free node that a search fails
    /// from stays free for good.
    fn augment_to_maximum(&mut self, graph: &Graph, view: View<'_>) {
        for root in (0..graph.node_count()).map(NodeId::new) {
            if self.mates[root.index()].is_some() {
                continue;
            }
            self.searches += 1;
            if let Some(arc) = self.search_from(graph, view, root) {
                self.augment(graph, arc);
                self.forget_tree();
            }
        }
        self.collect_result(graph);
    }

    /// Grows an alternating tree depth first from the free node `root`. Returns the arc
    /// that reaches a free node, or `None` if the tree is Hungarian.
    ///
    /// A Hungarian tree keeps its labels, and no later search needs to undo them. Its
    /// even nodes had every arc scanned, so their neighbours lie in that tree or are odd
    /// in an earlier one, and the tree holds the mate of each of its nodes. A later tree
    /// therefore meets it only at odd nodes, which it skips, and never changes it. That
    /// gives all failed searches together O(m α) time, and each other search as much.
    fn search_from(&mut self, graph: &Graph, view: View<'_>, root: NodeId) -> Option<ArcId> {
        self.clock = 0;
        self.stack.clear();
        self.labelled.clear();
        self.labelled.push(root);
        self.labels[root.index()] = Label::Root;
        self.enter(root);
        while let Some(frame) = self.stack.last_mut() {
            let Frame { node, position } = *frame;
            frame.position += 1;
            if position == 0
                && let Some(arc) = self.arc_to_free_node(graph, view, node)
            {
                return Some(arc);
            }
            let Some(&arc) = graph.arcs(node).get(position) else {
                self.stack.pop();
                continue;
            };
            if !is_matchable(graph, view, node, arc) {
                continue;
            }
            let head = graph.head(arc);
            // A matched edge, or a parallel of one, needs no case of its own. Its head
            // is the node's own odd parent or child, or lies in the same blossom.
            match self.labels[head.index()] {
                Label::Unreached => self.grow(graph, arc),
                Label::Odd => {}
                Label::Root | Label::Even { .. } | Label::Bridged { .. } => {
                    let (first, second) = (self.blossom_sets.base_of(node), self.blossom_sets.base_of(head));
                    if first != second {
                        self.close_blossom(graph, arc, first, second);
                    }
                }
            }
        }
        None
    }

    /// Records `node` as the youngest even node of the tree, to scan next.
    fn enter(&mut self, node: NodeId) {
        self.ages[node.index()] = self.clock;
        self.clock += 1;
        self.stack.push(Frame { node, position: 0 });
    }

    /// Returns an arc from `node` to a free node outside the forest. This is the
    /// stopping test of Kececioglu and Pecqueur, which looks ahead one step before the
    /// search goes deeper. It is also the only place that finds an augmenting path.
    fn arc_to_free_node(&self, graph: &Graph, view: View<'_>, node: NodeId) -> Option<ArcId> {
        graph.arcs(node).iter().copied().find(|&arc| {
            let head = graph.head(arc).index();
            self.labels[head] == Label::Unreached && self.mates[head].is_none() && is_matchable(graph, view, node, arc)
        })
    }

    /// Adds the head of `arc` to the tree as an odd node, and its mate as an even one.
    /// Free unreached nodes do not change during a search, so the stopping test has
    /// already handled any free head.
    fn grow(&mut self, graph: &Graph, arc: ArcId) {
        let odd = graph.head(arc);
        let mate_arc = self.mates[odd.index()].expect("the stopping test takes every free head");
        let even = graph.head(mate_arc);
        self.labels[odd.index()] = Label::Odd;
        self.labels[even.index()] = Label::Even { tree_arc: arc };
        self.labelled.extend([odd, even]);
        self.enter(even);
    }

    /// Contracts the tree path between the blossoms based at `first` and `second`,
    /// which `bridge` joins, into the blossom of the older base.
    ///
    /// Depth-first order makes one base an ancestor of the other in the contracted tree,
    /// so no search for a common ancestor is needed (Kececioglu and Pecqueur, section
    /// 3.1). The stack's blossoms form the path from the root to the node being scanned,
    /// and the even nodes off that path have had every arc scanned. If the far end of
    /// the bridge is off the path, its scan found the near end odd, or it would have
    /// grown to it or closed this blossom then. An odd node off the path is never
    /// contracted, so the near end was on the path above the far end.
    ///
    /// Each step merges a base away, so contraction costs O(n α) per search in total.
    /// The newly even nodes go on the stack, which scans them next.
    fn close_blossom(&mut self, graph: &Graph, bridge: ArcId, first: NodeId, second: NodeId) {
        self.blossoms += 1;
        let (join, younger) = if self.ages[first.index()] < self.ages[second.index()] {
            (first, second)
        } else {
            (second, first)
        };
        let mut base = younger;
        while base != join {
            let Label::Even { tree_arc } = self.labels[base.index()] else {
                unreachable!("depth-first order puts the older base above the younger");
            };
            let mate_arc = self.mates[base.index()].expect("an even node below a join is matched");
            let odd = graph.head(mate_arc);
            let next = self.blossom_sets.base_of(graph.head(tree_arc.rev()));
            self.labels[odd.index()] = Label::Bridged { bridge };
            self.blossom_sets.merge(base, join);
            self.blossom_sets.merge(odd, join);
            self.stack.push(Frame { node: odd, position: 0 });
            base = next;
        }
    }

    /// Flips the alternating path that ends with `arc`, which reaches a free node. This
    /// is Gabow's procedure R, with arcs for nodes and a stack for its recursion, which
    /// would otherwise go as deep as blossoms nest.
    fn augment(&mut self, graph: &Graph, arc: ArcId) {
        self.mates[graph.head(arc).index()] = Some(arc.rev());
        self.rematches.push(Rematch {
            node: graph.head(arc.rev()),
            arc,
        });
        while let Some(Rematch { node, arc }) = self.rematches.pop() {
            let Some(old_arc) = self.mates[node.index()].replace(arc) else {
                continue; // The root.
            };
            let old_mate = graph.head(old_arc);
            if self.mates[old_mate.index()] != Some(old_arc.rev()) {
                continue; // Its former mate is already rematched, so this stretch is done.
            }
            match self.labels[node.index()] {
                Label::Even { tree_arc } => {
                    self.mates[old_mate.index()] = Some(tree_arc.rev());
                    self.rematches.push(Rematch {
                        node: graph.head(tree_arc.rev()),
                        arc: tree_arc,
                    });
                }
                // The bridge needs no orientation. Whichever side holds this node, that
                // side's stretch stops at its former mate, and the other runs on towards
                // the root. The tail's side goes last, so that it finishes first.
                Label::Bridged { bridge } => {
                    self.rematches.push(Rematch {
                        node: graph.head(bridge),
                        arc: bridge.rev(),
                    });
                    self.rematches.push(Rematch {
                        node: graph.head(bridge.rev()),
                        arc: bridge,
                    });
                }
                Label::Unreached | Label::Odd | Label::Root => {
                    unreachable!("a node on a path with a mate is even")
                }
            }
        }
    }

    /// Clears what the search left, after it augmented. A blossom lives in one tree, so
    /// `labelled` holds whole sets.
    fn forget_tree(&mut self) {
        for node in &self.labelled {
            self.labels[node.index()] = Label::Unreached;
        }
        self.blossom_sets.release(&self.labelled);
    }

    /// Reads the edges from the mates and the barrier from the final labels. A matched
    /// edge has one forward arc among its two mates.
    fn collect_result(&mut self, graph: &Graph) {
        for node in (0..graph.node_count()).map(NodeId::new) {
            if let Some(arc) = self.mates[node.index()]
                && arc.is_forward()
            {
                self.edges.push(arc.edge());
            }
            if self.labels[node.index()] == Label::Odd {
                self.barrier.push(node);
            }
        }
        self.edges.sort_unstable();
    }
}
