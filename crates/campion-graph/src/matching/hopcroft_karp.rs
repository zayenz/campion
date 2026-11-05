use super::BipartiteMatching;
use super::minimum_degree::DegreeBuckets;
use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError};

/// The level of a left node that no alternating path from a free left node reaches.
const UNREACHED: u32 = u32::MAX;

/// The buffers of [`maximum_bipartite_matching`](super::maximum_bipartite_matching)
/// and its last result, reused between calls.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a graph with no
/// more nodes and no more edges than it has seen, and a result replaces the one
/// before it:
///
/// ```
/// use campion_graph::matching::MatchingWorkspace;
/// use campion_graph::{Graph, two_colour};
///
/// let mut workspace = MatchingWorkspace::new();
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// workspace.maximum_bipartite(&path, &two_colour(&path)?)?;
/// assert_eq!(workspace.edges().len(), 1);
///
/// let pair = Graph::from_edges(4, &[0, 2], &[1, 3])?;
/// workspace.maximum_bipartite(&pair, &two_colour(&pair)?)?;
/// assert_eq!(workspace.edges().len(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Before the first solve, its results are empty.
#[derive(Debug, Clone, Default)]
pub struct MatchingWorkspace {
    mates: Vec<Option<ArcId>>,
    edges: Vec<EdgeId>,
    cover: Vec<NodeId>,
    /// Per left node, its distance from the free left nodes, counted in matched
    /// edges. A right node's entry is unused.
    levels: Vec<u32>,
    /// The nodes this phase has visited. The layering marks right nodes and the
    /// searches mark left nodes, and the sides are disjoint, so one array cleared
    /// once per phase serves both.
    seen: Vec<bool>,
    /// The left nodes in the order the layering reaches them.
    queue: Vec<NodeId>,
    /// The free right nodes nearest to the free left nodes.
    roots: Vec<NodeId>,
    /// The current search path, which alternates through these right nodes.
    stack: Vec<Frame>,
    buckets: DegreeBuckets,
    phases: u32,
}

/// A right node on a search path.
#[derive(Debug, Clone)]
struct Frame {
    right: NodeId,
    /// The next of its arcs to try. The one before leads along the path.
    position: usize,
    /// The level of the left nodes this frame may visit, if the search keeps to
    /// the layers.
    wanted_level: Option<u32>,
}

impl MatchingWorkspace {
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a maximum matching of `graph`, as
    /// [`maximum_bipartite_matching`](super::maximum_bipartite_matching) does, and
    /// keeps it here. If `sides` does not fit `graph`, this returns the error and
    /// leaves the previous result in place.
    pub fn maximum_bipartite(&mut self, graph: &Graph, sides: &Sides) -> Result<(), SidesError> {
        sides.confirm_fits(graph)?;
        self.reset(graph);
        self.buckets.match_greedily(graph, &mut self.mates);
        while let Some(level) = self.layer(graph, sides) {
            self.phases += 1;
            self.augment_along_layers(graph, level);
            self.augment_from_free_right_nodes(graph, sides);
        }
        self.collect_result(graph, sides);
        Ok(())
    }

    /// Returns, per node, the arc leaving it along its matched edge, or `None` if
    /// it is free.
    pub fn mates(&self) -> &[Option<ArcId>] {
        &self.mates
    }

    /// Returns the matched edges, in ascending id order.
    pub fn edges(&self) -> &[EdgeId] {
        &self.edges
    }

    /// Returns the König cover, in ascending id order.
    pub fn cover(&self) -> &[NodeId] {
        &self.cover
    }

    /// Returns how many search phases the last solve ran. A phase needs a free
    /// right node that an augmenting path can reach, so zero means that the
    /// minimum-degree start was already maximum.
    pub fn phases(&self) -> u32 {
        self.phases
    }

    pub(super) fn into_matching(self) -> BipartiteMatching {
        BipartiteMatching {
            mates: self.mates,
            edges: self.edges,
            cover: self.cover,
        }
    }

    /// Sizes every buffer for `graph`. Each list reserves its limit, so that a warm
    /// workspace never grows during a solve: a matching has at most n / 2 edges
    /// and a cover as many nodes, and a phase visits a node at most once.
    fn reset(&mut self, graph: &Graph) {
        let nodes = graph.node_count() as usize;
        self.phases = 0;
        self.mates.clear();
        self.mates.resize(nodes, None);
        self.levels.resize(nodes, UNREACHED);
        self.seen.resize(nodes, false);
        self.edges.clear();
        self.edges.reserve(nodes / 2);
        self.cover.clear();
        self.cover.reserve(nodes / 2);
        self.queue.clear();
        self.queue.reserve(nodes);
        self.roots.clear();
        self.roots.reserve(nodes);
        self.stack.clear();
        self.stack.reserve(nodes);
    }

    /// Levels the left nodes by breadth-first search from the free ones, stopping
    /// after the first level that reaches a free right node. Returns that level,
    /// with the free right nodes it reaches in `roots`, or `None` if there are none.
    /// Nothing stops the search early in that case, so `levels` then marks exactly
    /// the left nodes that alternating paths reach.
    fn layer(&mut self, graph: &Graph, sides: &Sides) -> Option<u32> {
        self.levels.fill(UNREACHED);
        self.seen.fill(false);
        self.queue.clear();
        self.roots.clear();
        for node in (0..graph.node_count()).map(NodeId::new) {
            if !sides.is_right(node) && self.mates[node.index()].is_none() {
                self.levels[node.index()] = 0;
                self.queue.push(node);
            }
        }

        let mut nearest = UNREACHED;
        let mut position = 0;
        while let Some(&left) = self.queue.get(position) {
            position += 1;
            let level = self.levels[left.index()];
            if level > nearest {
                break;
            }
            for &right in graph.neighbours(left) {
                if right == left || self.seen[right.index()] {
                    continue;
                }
                self.seen[right.index()] = true;
                match self.mates[right.index()] {
                    None => {
                        nearest = level;
                        self.roots.push(right);
                    }
                    Some(arc) => {
                        let mate = graph.head(arc);
                        self.levels[mate.index()] = level + 1;
                        self.queue.push(mate);
                    }
                }
            }
        }
        (!self.roots.is_empty()).then_some(nearest)
    }

    /// Augments along disjoint shortest paths, searching down the layers from each
    /// root. The first root has an untouched path, so a phase always augments.
    fn augment_along_layers(&mut self, graph: &Graph, level: u32) {
        for position in 0..self.roots.len() {
            self.augment_from(graph, self.roots[position], Some(level));
        }
    }

    /// The Duff-Wiberg pass: searches from every free right node, at any level, for
    /// paths disjoint from those of this phase. It keeps the marks of the layered
    /// searches, so a phase visits no left node twice. Search runs from the right
    /// because the layering ran from the left (section 3.3.2 of Duff, Kaya and Uçar).
    fn augment_from_free_right_nodes(&mut self, graph: &Graph, sides: &Sides) {
        for node in (0..graph.node_count()).map(NodeId::new) {
            if sides.is_right(node) && self.mates[node.index()].is_none() {
                self.augment_from(graph, node, None);
            }
        }
    }

    /// Searches depth first from the free right node `root` for a free left node
    /// not yet seen in this phase, and flips the path if it finds one.
    ///
    /// A left node at level zero that is no longer free was matched in this phase,
    /// so it is already seen. Only a level above zero therefore reaches a mate.
    fn augment_from(&mut self, graph: &Graph, root: NodeId, wanted_level: Option<u32>) {
        self.stack.clear();
        self.stack.push(Frame {
            right: root,
            position: 0,
            wanted_level,
        });
        while let Some(frame) = self.stack.last_mut() {
            let Some(&arc) = graph.arcs(frame.right).get(frame.position) else {
                self.stack.pop();
                continue;
            };
            frame.position += 1;
            let left = graph.head(arc);
            let is_off_level = frame
                .wanted_level
                .is_some_and(|level| self.levels[left.index()] != level);
            if left == frame.right || self.seen[left.index()] || is_off_level {
                continue;
            }
            self.seen[left.index()] = true;
            let Some(mate_arc) = self.mates[left.index()] else {
                self.flip_path(graph);
                return;
            };
            let next = Frame {
                right: graph.head(mate_arc),
                position: 0,
                wanted_level: frame.wanted_level.map(|level| level - 1),
            };
            self.stack.push(next);
        }
    }

    /// Matches each right node on the path to the left node after it. That
    /// overwrites every old mate on the path once, so the order does not matter.
    fn flip_path(&mut self, graph: &Graph) {
        for frame in &self.stack {
            let arc = graph.arcs(frame.right)[frame.position - 1];
            self.mates[frame.right.index()] = Some(arc);
            self.mates[graph.head(arc).index()] = Some(arc.rev());
        }
    }

    /// Reads the edges and the König cover from the mates and the last layering.
    /// With Z the nodes alternating paths reach, the cover is the left nodes outside
    /// Z and the right nodes inside it. A free left node is in Z and a free right
    /// node is not, or an augmenting path would remain. Both ends of a matched edge
    /// are in Z or neither is, so each matched edge gives the cover exactly one node.
    fn collect_result(&mut self, graph: &Graph, sides: &Sides) {
        for node in (0..graph.node_count()).map(NodeId::new) {
            let Some(arc) = self.mates[node.index()] else {
                continue;
            };
            let is_covered = if sides.is_right(node) {
                self.levels[graph.head(arc).index()] != UNREACHED
            } else {
                self.edges.push(arc.edge());
                self.levels[node.index()] == UNREACHED
            };
            if is_covered {
                self.cover.push(node);
            }
        }
        self.edges.sort_unstable();
    }
}
