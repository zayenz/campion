//! Queries on a [`ContractionHierarchy`] and the unpacking of their paths.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, FourAryHeap, NodeId};

use super::{ContractionHierarchy, Origin, SearchGraph};
use crate::astar::{AStarError, AStarWorkspace};
use crate::dijkstra::NegativeWeight;
use crate::single_source::{Instance, PointToPointEvidence};

/// The mark of no parent arc and of a node not on the path.
const NONE: u32 = u32::MAX;

/// The buffers of a query and its last answer, reused between queries.
///
/// Once it has answered a query on a hierarchy, a query on that hierarchy or one with no
/// more nodes and no more arcs allocates nothing. An answer replaces the one before it.
///
/// ```
/// use campion_graph::{Digraph, NodeId};
/// use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let hierarchy = ContractionHierarchy::build(&graph, &[4, 5])?;
/// let mut workspace = QueryWorkspace::new();
///
/// workspace.query(&hierarchy, NodeId::new(0), NodeId::new(2))?;
/// assert_eq!(workspace.distance(), Some(9));
///
/// workspace.query(&hierarchy, NodeId::new(2), NodeId::new(0))?;
/// assert_eq!(workspace.distance(), None);
/// assert!(workspace.path().is_empty());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct QueryWorkspace {
    /// The upward search from the source.
    forward: SearchSide,
    /// The backward search from the target, through the downward lists.
    backward: SearchSide,
    distance: Option<i64>,
    path: Vec<EdgeId>,
    /// Hierarchy arcs still to unpack, the next one on top.
    stack: Vec<u32>,
    /// The nodes of the path so far, from the source.
    path_nodes: Vec<NodeId>,
    /// Each node's position in `path_nodes`, or `NONE`.
    positions: Vec<u32>,
    /// The last answered query, or `None` before the first.
    answered: Option<AnsweredQuery>,
    /// The buffers of [`QueryWorkspace::search_evidence`], which a query never touches.
    evidence_search: EvidenceSearch,
}

/// What [`QueryWorkspace::search_evidence`] needs of the last answered query.
#[derive(Debug, Clone, Copy)]
struct AnsweredQuery {
    source: NodeId,
    target: NodeId,
    nodes: u32,
}

impl QueryWorkspace {
    /// Creates a workspace with no buffers yet and no answer.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds a shortest path from `source` to `target` in `hierarchy` and replaces the
    /// previous answer with it. A node the hierarchy lacks gives [`UnknownNode`] and leaves
    /// the previous answer in place.
    pub fn query(
        &mut self,
        hierarchy: &ContractionHierarchy,
        source: NodeId,
        target: NodeId,
    ) -> Result<(), UnknownNode> {
        let nodes = hierarchy.node_count();
        for node in [source, target] {
            if node.index() >= nodes as usize {
                return Err(UnknownNode { node, nodes });
            }
        }
        self.prepare(hierarchy);
        let meeting = self.search(hierarchy, source, target);
        self.distance = meeting.map(|meeting| meeting.distance);
        if let Some(meeting) = meeting {
            self.unpack(hierarchy, source, target, meeting.node);
        }
        self.answered = Some(AnsweredQuery { source, target, nodes });
        Ok(())
    }

    /// Searches the original graph of `instance` for evidence of the last answer and
    /// replaces `evidence` with it: a potential for a distance and an unreachable set for
    /// `None`, which [`Instance::check_point_to_point`] confirms without a search, as the
    /// [module documentation](super#checking-and-evidence) describes.
    ///
    /// `instance` must hold the graph and weights the hierarchy was built from, with the
    /// last query's source. The method reads only the instance and the last query's target,
    /// never the hierarchy or its answer, so a wrong answer fails the check.
    ///
    /// It runs Dijkstra's algorithm on the original graph from the source until the target
    /// settles, as an A* search with a heuristic of zero, after A*'s O(n + m) scan of every
    /// arc. That search takes up to O((n + m) log m) time, the time of a full Dijkstra
    /// solve and far more than a query through the hierarchy, and writing the evidence
    /// takes O(n) more. A query never runs this search; a caller runs it when it needs
    /// evidence. Once the workspace has searched a graph with at least as many nodes and
    /// arcs, and `evidence` has held evidence of the same kind for as many nodes, this
    /// allocates nothing.
    ///
    /// ```
    /// use campion_graph::{Digraph, NodeId};
    /// use campion_path_search::contraction_hierarchy::{ContractionHierarchy, QueryWorkspace};
    /// use campion_path_search::single_source::{Instance, PointToPointEvidence};
    ///
    /// let graph = Digraph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 3, 3])?;
    /// let weights = [1, 1, 1, 5];
    /// let hierarchy = ContractionHierarchy::build(&graph, &weights)?;
    /// let mut workspace = QueryWorkspace::new();
    /// workspace.query(&hierarchy, NodeId::new(0), NodeId::new(3))?;
    ///
    /// let instance = Instance::directed(&graph, &weights, NodeId::new(0))?;
    /// let mut evidence = PointToPointEvidence::default();
    /// workspace.search_evidence(&instance, &mut evidence)?;
    /// assert_eq!(
    ///     instance.check_point_to_point(NodeId::new(3), workspace.distance(), workspace.path(), &evidence),
    ///     Ok(())
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    ///
    /// # Errors
    ///
    /// [`NegativeWeight`] for the first edge of `instance` whose weight is below zero,
    /// which a hierarchy's own graph never has.
    ///
    /// # Panics
    ///
    /// If the workspace has answered no query, or `instance` does not have the last
    /// query's number of nodes and source.
    pub fn search_evidence(
        &mut self,
        instance: &Instance<'_, i64>,
        evidence: &mut PointToPointEvidence,
    ) -> Result<(), NegativeWeight> {
        let answered = self
            .answered
            .expect("the workspace has answered a query before it searches for evidence");
        assert_eq!(
            instance.network().node_count(),
            answered.nodes,
            "the instance has the node count of the last query's hierarchy"
        );
        assert_eq!(
            instance.source(),
            answered.source,
            "the instance has the source of the last query"
        );
        self.evidence_search.run(instance, answered.target, evidence)
    }

    /// Returns the distance of the last answer, or `None` if its target is unreachable or
    /// there has been no query yet.
    pub fn distance(&self) -> Option<i64> {
        self.distance
    }

    /// Returns the edges of the last answer's path, from the source to the target. It is a
    /// simple path whose weights add up to the distance, and it is empty if the distance
    /// is `None` or the source is the target.
    pub fn path(&self) -> &[EdgeId] {
        &self.path
    }

    /// Clears the previous answer and makes room for a query on `hierarchy`, so that the
    /// query itself allocates nothing.
    fn prepare(&mut self, hierarchy: &ContractionHierarchy) {
        let nodes = hierarchy.node_count() as usize;
        // A push follows a strict improvement through an arc, and each arc is taken once.
        // Both heaps make room for every arc, because a smaller hierarchy can still have
        // more arcs in one direction than a larger one.
        let arcs = hierarchy.upward.arcs.len() + hierarchy.downward.arcs.len() + 1;
        self.forward.prepare(nodes, arcs);
        self.backward.prepare(nodes, arcs);
        self.distance = None;
        self.path.clear();
        self.path.reserve(nodes);
        self.path_nodes.clear();
        self.path_nodes.reserve(nodes);
        // The top-level arcs, at most n − 1, and one pending arc per level of nesting,
        // whose centres fall in rank, so fewer than n.
        self.stack.clear();
        self.stack.reserve(2 * nodes);
        if self.positions.len() < nodes {
            self.positions.resize(nodes, NONE);
        }
    }

    /// Runs both searches, one step each in turn, and returns where they meet on a shortest
    /// path, or `None` if the target is unreachable.
    fn search(&mut self, hierarchy: &ContractionHierarchy, source: NodeId, target: NodeId) -> Option<Meeting> {
        self.forward.start(source);
        self.backward.start(target);
        let mut best = None;
        let limit = hierarchy.distance_limit;
        loop {
            let forward = self.forward.step(&self.backward, &hierarchy.upward, limit, &mut best);
            let backward = self.backward.step(&self.forward, &hierarchy.downward, limit, &mut best);
            if !forward && !backward {
                return best;
            }
        }
    }

    /// Unpacks the up-down path through `meeting` into original edges, erasing loops.
    fn unpack(&mut self, hierarchy: &ContractionHierarchy, source: NodeId, target: NodeId, meeting: NodeId) {
        let arcs = &hierarchy.arcs;
        // The arcs from the meeting node down to the target, the last of them pushed first.
        let mut node = meeting;
        while node != target {
            let id = self.backward.parents[node.index()];
            self.stack.push(id);
            node = arcs[id as usize].head;
        }
        self.stack.reverse();
        // The arcs from the source up to the meeting node, the first of them on top.
        let mut node = meeting;
        while node != source {
            let id = self.forward.parents[node.index()];
            self.stack.push(id);
            node = arcs[id as usize].tail;
        }

        self.positions[source.index()] = 0;
        self.path_nodes.push(source);
        while let Some(id) = self.stack.pop() {
            let arc = &arcs[id as usize];
            match arc.origin {
                Origin::Edge(edge) => self.append(edge, arc.head),
                Origin::Shortcut { first, second } => {
                    self.stack.push(second);
                    self.stack.push(first);
                }
            }
        }
        for node in &self.path_nodes {
            self.positions[node.index()] = NONE;
        }
    }

    /// Appends `edge`, which enters `head`, to the path. If the path already visits
    /// `head`, it cuts the loop back to that visit instead. The walk being unpacked is a
    /// shortest one and no weight is negative, so the loop weighs zero.
    fn append(&mut self, edge: EdgeId, head: NodeId) {
        let position = self.positions[head.index()];
        if position == NONE {
            self.positions[head.index()] = self.path_nodes.len() as u32;
            self.path_nodes.push(head);
            self.path.push(edge);
            return;
        }
        let position = position as usize;
        for node in &self.path_nodes[position + 1..] {
            self.positions[node.index()] = NONE;
        }
        self.path_nodes.truncate(position + 1);
        self.path.truncate(position);
    }
}

/// The buffers of the search on the original graph that
/// [`QueryWorkspace::search_evidence`] runs. Nothing is allocated until it first runs.
#[derive(Debug, Clone, Default)]
struct EvidenceSearch {
    astar: AStarWorkspace,
    /// Zeros, at least one per node of the largest graph searched so far.
    zero_heuristic: Vec<i64>,
}

impl EvidenceSearch {
    /// Runs A* with a heuristic of zero, which is Dijkstra's algorithm stopped when the
    /// target settles, from the instance's source to `target`, and replaces `evidence`
    /// with the evidence of its answer.
    fn run(
        &mut self,
        instance: &Instance<'_, i64>,
        target: NodeId,
        evidence: &mut PointToPointEvidence,
    ) -> Result<(), NegativeWeight> {
        let nodes = instance.network().node_count() as usize;
        if self.zero_heuristic.len() < nodes {
            self.zero_heuristic.resize(nodes, 0);
        }
        let heuristic = &self.zero_heuristic[..nodes];
        match self.astar.query(instance, target, heuristic) {
            Ok(()) => {}
            Err(AStarError::NegativeWeight(error)) => return Err(error),
            Err(error) => unreachable!(
                "a target of the graph and a heuristic of zero, one value per node, pass every other check: {error}"
            ),
        }
        self.astar.write_evidence(heuristic, evidence);
        Ok(())
    }
}

/// The node where the two searches meet on a shortest path, and its distance.
#[derive(Debug, Clone, Copy)]
struct Meeting {
    node: NodeId,
    distance: i64,
}

/// One of the two searches of a query.
#[derive(Debug, Clone, Default)]
struct SearchSide {
    /// Each node's tentative distance from this side's start, infinite if not reached.
    distances: Vec<i64>,
    /// The hierarchy arc by which each reached node was last improved, or `NONE`.
    parents: Vec<u32>,
    /// The nodes this side reached, so that the next query resets only those.
    touched: Vec<NodeId>,
    heap: FourAryHeap<(i64, NodeId)>,
}

impl SearchSide {
    /// Resets the nodes the last query reached and makes room for `nodes` nodes and
    /// `pushes` pushes.
    fn prepare(&mut self, nodes: usize, pushes: usize) {
        for node in self.touched.drain(..) {
            self.distances[node.index()] = i64::MAX;
            self.parents[node.index()] = NONE;
        }
        self.heap.clear();
        if self.distances.len() < nodes {
            self.distances.resize(nodes, i64::MAX);
            self.parents.resize(nodes, NONE);
        }
        self.touched.reserve(nodes);
        self.heap.reserve(pushes);
    }

    fn start(&mut self, node: NodeId) {
        self.distances[node.index()] = 0;
        self.touched.push(node);
        self.heap.push((0, node));
    }

    /// Settles the next node of this side, if any, and returns whether there was one. It
    /// updates `best` where this side meets the other more cheaply, and it empties the
    /// heap once its least distance can no longer improve on `best`.
    fn step(&mut self, other: &Self, graph: &SearchGraph, limit: i64, best: &mut Option<Meeting>) -> bool {
        let Some((distance, node)) = self.heap.pop() else {
            return false;
        };
        if distance > self.distances[node.index()] {
            return true;
        }
        if best.is_some_and(|best| distance >= best.distance) {
            self.heap.clear();
            return true;
        }
        let other_distance = other.distances[node.index()];
        if other_distance != i64::MAX {
            let sum = distance + other_distance;
            if best.is_none_or(|best| sum < best.distance) {
                *best = Some(Meeting { node, distance: sum });
            }
        }
        for arc in graph.arcs(node) {
            let candidate = distance + arc.weight;
            let previous = self.distances[arc.node.index()];
            if candidate > limit || candidate >= previous {
                continue;
            }
            if previous == i64::MAX {
                self.touched.push(arc.node);
            }
            self.distances[arc.node.index()] = candidate;
            self.parents[arc.node.index()] = arc.arc;
            self.heap.push((candidate, arc.node));
        }
        true
    }
}

/// The reason a query was refused: the hierarchy has no node `node`, only `nodes` nodes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownNode {
    pub node: NodeId,
    pub nodes: u32,
}

impl Display for UnknownNode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the graph has {} nodes and no node {}",
            self.nodes,
            self.node.index()
        )
    }
}

impl Error for UnknownNode {}
