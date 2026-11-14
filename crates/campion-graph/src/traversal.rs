use std::convert::Infallible;
use std::ops::ControlFlow;

use crate::{ArcId, Digraph, Graph, NodeId, SimpleGraph};

/// How a traversal first reached a node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Parent {
    /// The node the traversal came from.
    pub node: NodeId,
    /// The arc it followed, which leaves `node`. Among parallel edges this is
    /// the one with the lowest arc id.
    pub arc: ArcId,
}

/// The result of a breadth-first search. Per-node arrays are indexed by
/// [`NodeId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bfs {
    /// The nodes reached, in the order they were discovered.
    pub order: Vec<NodeId>,
    /// Each node's distance in arcs from the source, or `None` if unreached.
    pub levels: Vec<Option<u32>>,
    /// Each node's parent, or `None` for the source and unreached nodes.
    pub parents: Vec<Option<Parent>>,
}

/// The result of a depth-first search. Per-node arrays are indexed by
/// [`NodeId`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dfs {
    /// The nodes reached, in the order they were discovered.
    pub order: Vec<NodeId>,
    /// Each node's parent, or `None` for the source and unreached nodes.
    pub parents: Vec<Option<Parent>>,
}

/// A step of a depth-first search, as [`dfs_visit`] and [`directed_dfs_visit`]
/// report it.
///
/// Each node is discovered once, and finishes once after all its descendants.
/// Every arc the search examines is reported once as a tree, back, forward or
/// cross arc, just after the discovery of its tail and before its tail
/// finishes; a tree arc is reported just before its head is discovered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DfsEvent {
    /// The search reached this node for the first time.
    Discover(NodeId),
    /// The search follows this arc to its undiscovered head.
    Tree(ArcId),
    /// This arc leads to a node on the current path: the tail itself or one of
    /// its ancestors.
    Back(ArcId),
    /// This arc of a [`Digraph`] leads to a finished descendant of its tail.
    Forward(ArcId),
    /// This arc of a [`Digraph`] leads to a finished node that is not a
    /// descendant of its tail.
    Cross(ArcId),
    /// The search has examined every arc of `node` and leaves it.
    Finish {
        node: NodeId,
        /// The tree arc that discovered `node`, or `None` for a root.
        entry: Option<ArcId>,
    },
}

/// The connected components of a [`Graph`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Components {
    /// The number of components.
    pub count: u32,
    /// Each node's component, indexed by [`NodeId`]. Components are numbered
    /// from zero in order of their smallest node.
    pub labels: Vec<u32>,
}

/// Searches `graph` breadth-first from `source`, taking each node's arcs in
/// [`Graph::arcs`] order.
///
/// Panics if the graph has no node `source`.
pub fn bfs(graph: &Graph, source: NodeId) -> Bfs {
    breadth_first(
        graph.node_count(),
        [source],
        |node| graph.arcs(node),
        |arc| graph.head(arc),
    )
}

/// Searches `graph` breadth-first from `source`, following out-arcs only and
/// taking them in [`Digraph::out_arcs`] order.
///
/// Panics if the graph has no node `source`.
pub fn directed_bfs(graph: &Digraph, source: NodeId) -> Bfs {
    breadth_first(
        graph.node_count(),
        [source],
        |node| graph.out_arcs(node),
        |arc| graph.head(arc),
    )
}

/// Searches `graph` depth-first from `source`, taking each node's arcs in
/// [`Graph::arcs`] order. The search keeps its own stack, so a deep graph
/// cannot overflow the thread's.
///
/// Panics if the graph has no node `source`.
pub fn dfs(graph: &Graph, source: NodeId) -> Dfs {
    let mut tree = Dfs::empty(graph.node_count());
    let ControlFlow::Continue(()) = dfs_visit(graph, [source], |event| tree.record(event, |arc| graph.head(arc)));
    tree
}

/// Searches `graph` depth-first from `source`, following out-arcs only and
/// taking them in [`Digraph::out_arcs`] order. The search keeps its own stack,
/// so a deep graph cannot overflow the thread's.
///
/// Panics if the graph has no node `source`.
pub fn directed_dfs(graph: &Digraph, source: NodeId) -> Dfs {
    let mut tree = Dfs::empty(graph.node_count());
    let ControlFlow::Continue(()) =
        directed_dfs_visit(graph, [source], |event| tree.record(event, |arc| graph.head(arc)));
    tree
}

/// Searches `graph` depth-first, starting from each of `roots` in turn that is
/// not yet discovered, and reports each step to `visit`. Each node's arcs are
/// taken in [`Graph::arcs`] order, and the search keeps its own stack, so a
/// deep graph cannot overflow the thread's.
///
/// Every edge is reported once. The search skips only the reverse of the arc
/// that entered a node, so a parallel edge to the parent is a [`DfsEvent::Back`]
/// arc. A self-loop is a back arc too, reported by its forward arc. There are
/// no forward or cross arcs. Pass every node in ascending order as `roots` to
/// search the whole graph, restarting at the smallest undiscovered node.
///
/// The search stops as soon as `visit` returns [`ControlFlow::Break`], and
/// returns that break; otherwise it returns [`ControlFlow::Continue`].
///
/// Panics if the graph has no node of `roots`.
pub fn dfs_visit<B>(
    graph: &Graph,
    roots: impl IntoIterator<Item = NodeId>,
    visit: impl FnMut(DfsEvent) -> ControlFlow<B>,
) -> ControlFlow<B> {
    depth_first(
        graph.node_count(),
        roots,
        Orientation::Undirected,
        |node| graph.arcs(node),
        |arc| graph.head(arc),
        visit,
    )
}

/// Searches `graph` depth-first along its out-arcs, starting from each of
/// `roots` in turn that is not yet discovered, and reports each step to
/// `visit`. Each node's out-arcs are taken in [`Digraph::out_arcs`] order, and
/// the search keeps its own stack, so a deep graph cannot overflow the
/// thread's.
///
/// Every arc is reported once; a self-loop is a [`DfsEvent::Back`] arc. Pass
/// every node in ascending order as `roots` to search the whole graph,
/// restarting at the smallest undiscovered node.
///
/// The search stops as soon as `visit` returns [`ControlFlow::Break`], and
/// returns that break; otherwise it returns [`ControlFlow::Continue`].
///
/// Panics if the graph has no node of `roots`.
pub fn directed_dfs_visit<B>(
    graph: &Digraph,
    roots: impl IntoIterator<Item = NodeId>,
    visit: impl FnMut(DfsEvent) -> ControlFlow<B>,
) -> ControlFlow<B> {
    depth_first(
        graph.node_count(),
        roots,
        Orientation::Directed,
        |node| graph.out_arcs(node),
        |arc| graph.head(arc),
        visit,
    )
}

impl Dfs {
    fn empty(node_count: u32) -> Self {
        Self {
            order: Vec::new(),
            parents: vec![None; node_count as usize],
        }
    }

    /// Adds a discovery or a tree arc to the search result; `head` gives the
    /// node an arc points to.
    fn record(&mut self, event: DfsEvent, head: impl Fn(ArcId) -> NodeId) -> ControlFlow<Infallible> {
        match event {
            DfsEvent::Discover(node) => self.order.push(node),
            DfsEvent::Tree(arc) => {
                self.parents[head(arc).index()] = Some(Parent {
                    node: head(arc.rev()),
                    arc,
                });
            }
            DfsEvent::Back(_) | DfsEvent::Forward(_) | DfsEvent::Cross(_) | DfsEvent::Finish { .. } => {}
        }
        ControlFlow::Continue(())
    }
}

/// Finds the connected components of `graph`. An isolated node is a component
/// of its own.
pub fn components(graph: &Graph) -> Components {
    let forest = bfs_forest(graph);
    let mut labels = vec![0; graph.node_count() as usize];
    let mut count = 0;
    // A parent comes before its children in `order`, and each root is the
    // smallest node of its tree because roots are tried in ascending order.
    for &node in &forest.order {
        labels[node.index()] = match forest.parents[node.index()] {
            Some(parent) => labels[parent.node.index()],
            None => {
                count += 1;
                count - 1
            }
        };
    }
    Components { count, labels }
}

/// The buffers of a breadth-first search over a [`SimpleGraph`] and the result of the
/// last search, reused between searches by measures that search many times.
///
/// A search replaces the result before it. Once the workspace has searched a graph, a
/// search of a graph with no more nodes allocates nothing.
///
/// ```
/// use campion_graph::{BfsWorkspace, Graph, NodeId, SimpleGraph};
///
/// // A path 0-1-2 with a parallel edge and a self-loop, which change no distance.
/// let graph = Graph::from_edges(3, &[0, 1, 1, 2], &[1, 2, 0, 2])?;
/// let simple = SimpleGraph::new(&graph);
/// let mut search = BfsWorkspace::new();
///
/// search.search(&simple, NodeId::new(2));
/// assert_eq!(search.order(), [NodeId::new(2), NodeId::new(1), NodeId::new(0)]);
/// assert_eq!(search.level(NodeId::new(0)), Some(2));
/// assert_eq!(search.parent(NodeId::new(0)), Some(NodeId::new(1)));
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct BfsWorkspace {
    /// Each node's distance in edges from the source, or `None` if unreached.
    levels: Vec<Option<u32>>,
    /// Each node's neighbour on a shortest path back to the source, or `None` for the
    /// source and the nodes not reached.
    parents: Vec<Option<NodeId>>,
    /// The nodes reached, in the order they were discovered. It doubles as the queue.
    order: Vec<NodeId>,
}

impl BfsWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Searches `graph` breadth-first from `source`, taking each node's neighbours in
    /// ascending order, and replaces the last result.
    ///
    /// Panics if the graph has no node `source`.
    pub fn search(&mut self, graph: &SimpleGraph, source: NodeId) {
        let node_count = graph.node_count() as usize;
        assert!(source.index() < node_count, "the graph has {node_count} nodes");
        self.levels.clear();
        self.levels.resize(node_count, None);
        self.parents.clear();
        self.parents.resize(node_count, None);
        self.order.clear();
        // Every node is pushed at most once, so the queue never grows past this.
        self.order.reserve(node_count);

        self.levels[source.index()] = Some(0);
        self.order.push(source);
        let mut next = 0;
        while let Some(&node) = self.order.get(next) {
            next += 1;
            let child_level = self.levels[node.index()].map(|level| level + 1);
            for &child in graph.neighbours(node) {
                if self.levels[child.index()].is_none() {
                    self.levels[child.index()] = child_level;
                    self.parents[child.index()] = Some(node);
                    self.order.push(child);
                }
            }
        }
    }

    /// Returns the nodes the last search reached, in the order it discovered them, so by
    /// level, from the source.
    pub fn order(&self) -> &[NodeId] {
        &self.order
    }

    /// Returns the distance in edges from the last source to `node`, or `None` if the
    /// search did not reach it.
    ///
    /// Panics if the last graph searched has no node `node`.
    pub fn level(&self, node: NodeId) -> Option<u32> {
        self.levels[node.index()]
    }

    /// Returns the neighbour of `node` on a shortest path back to the last source, or
    /// `None` for the source and the nodes the search did not reach.
    ///
    /// Panics if the last graph searched has no node `node`.
    pub fn parent(&self, node: NodeId) -> Option<NodeId> {
        self.parents[node.index()]
    }
}

/// Searches all of `graph` breadth-first, starting a new tree at the smallest
/// node not yet reached. Every node gets a level, and each tree's root has
/// level zero.
pub(crate) fn bfs_forest(graph: &Graph) -> Bfs {
    breadth_first(
        graph.node_count(),
        (0..graph.node_count()).map(NodeId::new),
        |node| graph.arcs(node),
        |arc| graph.head(arc),
    )
}

fn breadth_first<'a>(
    node_count: u32,
    roots: impl IntoIterator<Item = NodeId>,
    out_arcs: impl Fn(NodeId) -> &'a [ArcId],
    head: impl Fn(ArcId) -> NodeId,
) -> Bfs {
    let mut levels = vec![None; node_count as usize];
    let mut parents = vec![None; node_count as usize];
    let mut order = Vec::new();
    // `order` doubles as the queue: the nodes from `next` on are still waiting.
    let mut next = 0;
    for root in roots {
        if levels[root.index()].is_some() {
            continue;
        }
        levels[root.index()] = Some(0);
        order.push(root);
        while let Some(&node) = order.get(next) {
            next += 1;
            let child_level = levels[node.index()].map(|level: u32| level + 1);
            for &arc in out_arcs(node) {
                let child = head(arc);
                if levels[child.index()].is_none() {
                    levels[child.index()] = child_level;
                    parents[child.index()] = Some(Parent { node, arc });
                    order.push(child);
                }
            }
        }
    }
    Bfs { order, levels, parents }
}

/// Whether a depth-first search runs over a [`Graph`] or a [`Digraph`].
#[derive(Clone, Copy, PartialEq, Eq)]
enum Orientation {
    /// Each edge has an arc in both directions, and is reported once.
    Undirected,
    /// Each edge is a single out-arc of its tail.
    Directed,
}

/// Where a node stands in a depth-first search.
#[derive(Clone, Copy)]
enum NodeState {
    Undiscovered,
    OnPath,
    Finished {
        /// The node's position in discovery order.
        rank: u32,
    },
}

/// A node on the current path of a depth-first search.
struct PathStep<'a> {
    node: NodeId,
    /// The node's position in discovery order.
    rank: u32,
    /// The tree arc that discovered the node, or `None` for a root.
    entry: Option<ArcId>,
    /// The node's arcs the search has not followed yet.
    untried: std::slice::Iter<'a, ArcId>,
}

/// Searches depth-first from each undiscovered node of `roots`, reporting each
/// step to `visit` until it asks to stop. `out_arcs` and `head` describe the
/// graph, and `orientation` says how to report its non-tree arcs.
fn depth_first<'a, B>(
    node_count: u32,
    roots: impl IntoIterator<Item = NodeId>,
    orientation: Orientation,
    out_arcs: impl Fn(NodeId) -> &'a [ArcId],
    head: impl Fn(ArcId) -> NodeId,
    mut visit: impl FnMut(DfsEvent) -> ControlFlow<B>,
) -> ControlFlow<B> {
    let mut states = vec![NodeState::Undiscovered; node_count as usize];
    // The path keeps, for each node on it, the arcs it has not tried yet, so
    // the search visits nodes as a recursive one would.
    let mut path: Vec<PathStep<'a>> = Vec::new();
    let mut discovered = 0;
    let mut discover = |node: NodeId, entry: Option<ArcId>, path: &mut Vec<PathStep<'a>>| {
        path.push(PathStep {
            node,
            rank: discovered,
            entry,
            untried: out_arcs(node).iter(),
        });
        discovered += 1;
        DfsEvent::Discover(node)
    };
    for root in roots {
        if !matches!(states[root.index()], NodeState::Undiscovered) {
            continue;
        }
        states[root.index()] = NodeState::OnPath;
        visit(discover(root, None, &mut path))?;
        while let Some(step) = path.last_mut() {
            let Some(&arc) = step.untried.next() else {
                let PathStep { node, rank, entry, .. } = path.pop().expect("the path has a last step");
                states[node.index()] = NodeState::Finished { rank };
                visit(DfsEvent::Finish { node, entry })?;
                continue;
            };
            let (tail, tail_rank, entry) = (step.node, step.rank, step.entry);
            let target = head(arc);
            match (states[target.index()], orientation) {
                (NodeState::Undiscovered, _) => {
                    visit(DfsEvent::Tree(arc))?;
                    states[target.index()] = NodeState::OnPath;
                    visit(discover(target, Some(arc), &mut path))?;
                }
                (NodeState::OnPath, Orientation::Directed) => visit(DfsEvent::Back(arc))?,
                (NodeState::OnPath, Orientation::Undirected) => {
                    // The entry edge is a tree edge, and a self-loop's arcs
                    // are each other's reverse: report each edge once.
                    let is_entry_edge = entry == Some(arc.rev());
                    let is_second_loop_arc = target == tail && !arc.is_forward();
                    if !is_entry_edge && !is_second_loop_arc {
                        visit(DfsEvent::Back(arc))?;
                    }
                }
                (NodeState::Finished { rank }, Orientation::Directed) if rank > tail_rank => {
                    visit(DfsEvent::Forward(arc))?
                }
                (NodeState::Finished { .. }, Orientation::Directed) => visit(DfsEvent::Cross(arc))?,
                // The finished descendant already reported this edge, as a
                // tree arc or a back arc.
                (NodeState::Finished { .. }, Orientation::Undirected) => {}
            }
        }
    }
    ControlFlow::Continue(())
}
