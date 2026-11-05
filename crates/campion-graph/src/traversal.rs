use crate::{ArcId, Digraph, Graph, NodeId};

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
    depth_first(
        graph.node_count(),
        source,
        |node| graph.arcs(node),
        |arc| graph.head(arc),
    )
}

/// Searches `graph` depth-first from `source`, following out-arcs only and
/// taking them in [`Digraph::out_arcs`] order. The search keeps its own stack,
/// so a deep graph cannot overflow the thread's.
///
/// Panics if the graph has no node `source`.
pub fn directed_dfs(graph: &Digraph, source: NodeId) -> Dfs {
    depth_first(
        graph.node_count(),
        source,
        |node| graph.out_arcs(node),
        |arc| graph.head(arc),
    )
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

fn depth_first<'a>(
    node_count: u32,
    source: NodeId,
    out_arcs: impl Fn(NodeId) -> &'a [ArcId],
    head: impl Fn(ArcId) -> NodeId,
) -> Dfs {
    let mut discovered = vec![false; node_count as usize];
    let mut parents = vec![None; node_count as usize];
    discovered[source.index()] = true;
    let mut order = vec![source];
    // The stack holds, for each node on the current path, the arcs it has not
    // tried yet, so the search visits nodes as a recursive one would.
    let mut untried_arcs = vec![out_arcs(source).iter()];
    while let Some(untried) = untried_arcs.last_mut() {
        let Some(&arc) = untried.find(|&&arc| !discovered[head(arc).index()]) else {
            untried_arcs.pop();
            continue;
        };
        let child = head(arc);
        discovered[child.index()] = true;
        parents[child.index()] = Some(Parent {
            node: head(arc.rev()),
            arc,
        });
        order.push(child);
        untried_arcs.push(out_arcs(child).iter());
    }
    Dfs { order, parents }
}
