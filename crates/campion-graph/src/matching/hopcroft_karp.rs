use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::BipartiteMatching;
use super::is_matchable;
use super::minimum_degree::DegreeBuckets;
use crate::{ArcId, EdgeId, Graph, NodeId, Sides, SidesError, View};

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
///
/// [`repair`](Self::repair) restores a maximum matching after a [`Mask`](crate::Mask)
/// hides part of the graph. It keeps every matched edge that is still visible, and
/// searches only for what the hidden ones cost:
///
/// ```
/// use campion_graph::matching::MatchingWorkspace;
/// use campion_graph::{EdgeId, Graph, Mask, View, two_colour};
///
/// let cycle = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// let sides = two_colour(&cycle)?;
/// let mut workspace = MatchingWorkspace::new();
/// workspace.maximum_bipartite(&cycle, &sides)?;
///
/// let mut hidden = Mask::showing_all(cycle.edge_count());
/// hidden.hide(workspace.edges()[0].index());
/// let view = View { nodes: None, edges: Some(&hidden) };
/// workspace.repair(&cycle, &sides, view)?;
///
/// assert_eq!(workspace.edges().len(), 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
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
    searches: u64,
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
        self.maximum_bipartite_in(graph, sides, View::ALL)
    }

    /// Finds a maximum matching of what `view` shows of `graph`, from scratch, and
    /// keeps it here. Hidden nodes stay free and out of the cover, and the cover
    /// holds an end of every visible edge. `sides` need fit only `view`. If either
    /// does not fit `graph`, this returns the error and leaves the previous result
    /// in place.
    pub fn maximum_bipartite_in(&mut self, graph: &Graph, sides: &Sides, view: View<'_>) -> Result<(), SidesError> {
        sides.confirm_fits(graph, view)?;
        self.mates.clear();
        self.reset(graph);
        self.buckets.match_greedily(graph, view, &mut self.mates);
        self.augment_to_maximum(graph, sides, view);
        Ok(())
    }

    /// Finds a maximum matching of what `view` shows of `graph`, as
    /// [`maximum_bipartite_in`](Self::maximum_bipartite_in) does, but starts from
    /// the matching held here instead of the minimum-degree start.
    ///
    /// That matching is only a seed. Any pair of it that `view` hides or `graph`
    /// does not have is dropped, so it may come from an earlier view, or from another
    /// graph, and a stale seed costs time and never correctness. The result can
    /// differ from a solve from scratch in which edges it holds, but not in its size.
    ///
    /// Each call still checks `sides` in O(m) time. The search then costs what
    /// reaching the free left nodes costs, so it is cheap when little was lost.
    pub fn repair(&mut self, graph: &Graph, sides: &Sides, view: View<'_>) -> Result<(), SidesError> {
        sides.confirm_fits(graph, view)?;
        self.reset(graph);
        self.drop_invalid_pairs(graph, view);
        self.augment_to_maximum(graph, sides, view);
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
    /// minimum-degree start or the repaired matching was already maximum.
    pub fn phases(&self) -> u32 {
        self.phases
    }

    /// Returns how many augmenting path searches the last solve ran, whether or not
    /// they found a path.
    pub fn searches(&self) -> u64 {
        self.searches
    }

    /// Returns a Hall set of the node `free`, which the matching held here leaves free:
    /// the nodes of its side that alternating paths from it reach, `free` first and the
    /// rest in the order a breadth-first search reaches them. Their visible neighbours are
    /// the mates of all but `free`, one node fewer than the set, so no matching of `view`
    /// covers the set, which [`Instance::check_hall_set`](super::Instance::check_hall_set)
    /// confirms. This is the explanation of Downing, Feydy and Stuckey, Explaining
    /// alldifferent (2011), and it is smaller than the side's part of the König cover.
    ///
    /// `graph` and `view` must be those of the last solve, which the matching is maximum
    /// for. The search reuses the buffers of the solve, so it allocates nothing, and takes
    /// O(n) time plus the arcs of the set.
    ///
    /// ```
    /// use campion_graph::matching::{Instance, MatchingWorkspace};
    /// use campion_graph::{Graph, NodeId, View, two_colour};
    ///
    /// // Left nodes 0, 1 and 2 share right nodes 3 and 4.
    /// let graph = Graph::from_edges(5, &[0, 0, 1, 2], &[3, 4, 3, 4])?;
    /// let mut workspace = MatchingWorkspace::new();
    /// workspace.maximum_bipartite(&graph, &two_colour(&graph)?)?;
    /// let free = (0..3).map(NodeId::new).find(|node| workspace.mates()[node.index()].is_none()).unwrap();
    ///
    /// let set = workspace.hall_set(&graph, View::ALL, free)?;
    ///
    /// assert_eq!(set.len(), 3);
    /// assert_eq!(Instance::new(&graph).check_hall_set(set), Ok(()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn hall_set(&mut self, graph: &Graph, view: View<'_>, free: NodeId) -> Result<&[NodeId], HallSetError> {
        self.confirm_free(view, free)?;
        self.reach_alternating(graph, view, free)?;
        Ok(&self.queue)
    }

    fn confirm_free(&self, view: View<'_>, node: NodeId) -> Result<(), HallSetError> {
        let mate = self.mates.get(node.index()).ok_or(HallSetError::UnknownNode { node })?;
        if !view.shows_node(node) {
            return Err(HallSetError::HiddenNode { node });
        }
        if mate.is_some() {
            return Err(HallSetError::MatchedNode { node });
        }
        Ok(())
    }

    /// Collects in `queue` the nodes of the side of `free` that alternating paths from it
    /// reach, marking their neighbours in `seen`. Each neighbour is matched, or it would
    /// end an augmenting path, and its mate joins the set, so the neighbours and the set
    /// less `free` pair up.
    fn reach_alternating(&mut self, graph: &Graph, view: View<'_>, free: NodeId) -> Result<(), HallSetError> {
        self.seen.fill(false);
        self.queue.clear();
        self.queue.push(free);
        let mut position = 0;
        while let Some(&node) = self.queue.get(position) {
            position += 1;
            for &arc in graph.arcs(node) {
                let neighbour = graph.head(arc);
                if self.seen[neighbour.index()] || !is_matchable(graph, view, node, arc) {
                    continue;
                }
                let Some(mate_arc) = self.mates[neighbour.index()] else {
                    return Err(HallSetError::NotMaximum { node: free });
                };
                self.seen[neighbour.index()] = true;
                self.queue.push(graph.head(mate_arc));
            }
        }
        Ok(())
    }

    pub(super) fn into_matching(self) -> BipartiteMatching {
        BipartiteMatching {
            mates: self.mates,
            edges: self.edges,
            cover: self.cover,
        }
    }

    /// Sizes every buffer for `graph`, and keeps what `mates` holds. Each list
    /// reserves its limit, so that a warm workspace never grows during a solve: a
    /// matching has at most n / 2 edges and a cover as many nodes, and a phase visits
    /// a node at most once.
    fn reset(&mut self, graph: &Graph) {
        let nodes = graph.node_count() as usize;
        self.phases = 0;
        self.searches = 0;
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
        self.buckets.reserve(graph);
    }

    /// Frees every node whose mate is not a matchable pair of `view`, which leaves a
    /// matching. A pair's two ends agree on each test, and clearing one end fails the
    /// other's, so one pass drops both whichever comes first.
    fn drop_invalid_pairs(&mut self, graph: &Graph, view: View<'_>) {
        for node in (0..graph.node_count()).map(NodeId::new) {
            let Some(arc) = self.mates[node.index()] else {
                continue;
            };
            if !self.is_valid_pair(graph, view, node, arc) {
                self.mates[node.index()] = None;
            }
        }
    }

    /// Returns whether `arc`, the mate of `node`, joins two nodes that hold each other
    /// by a matchable edge. The arc may belong to another graph.
    fn is_valid_pair(&self, graph: &Graph, view: View<'_>, node: NodeId, arc: ArcId) -> bool {
        arc.edge().index() < graph.edge_count() as usize
            && graph.head(arc.rev()) == node
            && is_matchable(graph, view, node, arc)
            && self.mates[graph.head(arc).index()] == Some(arc.rev())
    }

    /// Runs search phases until no augmenting path remains, and collects the result.
    fn augment_to_maximum(&mut self, graph: &Graph, sides: &Sides, view: View<'_>) {
        while let Some(level) = self.layer(graph, sides, view) {
            self.phases += 1;
            self.augment_along_layers(graph, view, level);
            self.augment_from_free_right_nodes(graph, sides, view);
        }
        self.collect_result(graph, sides);
    }

    /// Levels the left nodes by breadth-first search from the free ones, stopping
    /// after the first level that reaches a free right node. Returns that level,
    /// with the free right nodes it reaches in `roots`, or `None` if there are none.
    /// Nothing stops the search early in that case, so `levels` then marks exactly
    /// the left nodes that alternating paths reach.
    fn layer(&mut self, graph: &Graph, sides: &Sides, view: View<'_>) -> Option<u32> {
        self.levels.fill(UNREACHED);
        self.seen.fill(false);
        self.queue.clear();
        self.roots.clear();
        for node in (0..graph.node_count()).map(NodeId::new) {
            if !sides.is_right(node) && self.mates[node.index()].is_none() && view.shows_node(node) {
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
            for &arc in graph.arcs(left) {
                let right = graph.head(arc);
                if self.seen[right.index()] || !is_matchable(graph, view, left, arc) {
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
    fn augment_along_layers(&mut self, graph: &Graph, view: View<'_>, level: u32) {
        for position in 0..self.roots.len() {
            self.augment_from(graph, view, self.roots[position], Some(level));
        }
    }

    /// The Duff-Wiberg pass: searches from every free right node, at any level, for
    /// paths disjoint from those of this phase. It keeps the marks of the layered
    /// searches, so a phase visits no left node twice. Search runs from the right
    /// because the layering ran from the left (section 3.3.2 of Duff, Kaya and Uçar).
    fn augment_from_free_right_nodes(&mut self, graph: &Graph, sides: &Sides, view: View<'_>) {
        for node in (0..graph.node_count()).map(NodeId::new) {
            if sides.is_right(node) && self.mates[node.index()].is_none() && view.shows_node(node) {
                self.augment_from(graph, view, node, None);
            }
        }
    }

    /// Searches depth first from the free right node `root` for a free left node
    /// not yet seen in this phase, and flips the path if it finds one.
    ///
    /// A left node at level zero that is no longer free was matched in this phase,
    /// so it is already seen. Only a level above zero therefore reaches a mate.
    fn augment_from(&mut self, graph: &Graph, view: View<'_>, root: NodeId, wanted_level: Option<u32>) {
        self.searches += 1;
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
            if self.seen[left.index()] || is_off_level || !is_matchable(graph, view, frame.right, arc) {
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

/// The reason [`MatchingWorkspace::hall_set`] has no Hall set to return.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HallSetError {
    /// The last solve had no such node.
    UnknownNode { node: NodeId },
    /// The view hides the node.
    HiddenNode { node: NodeId },
    /// The node is matched, so no Hall set starts from it.
    MatchedNode { node: NodeId },
    /// An augmenting path starts from the node, so the matching is not maximum for the
    /// view, which is not that of the last solve.
    NotMaximum { node: NodeId },
}

impl Display for HallSetError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownNode { node } => write!(formatter, "the last solve had no node {}", node.index()),
            Self::HiddenNode { node } => write!(formatter, "node {} is hidden", node.index()),
            Self::MatchedNode { node } => write!(formatter, "node {} is matched", node.index()),
            Self::NotMaximum { node } => {
                write!(formatter, "an augmenting path starts from node {}", node.index())
            }
        }
    }
}

impl Error for HallSetError {}
