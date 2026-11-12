use crate::traversal::{Parent, bfs_forest};
use crate::{EdgeId, Graph, NodeId};

/// Returns a fundamental cycle basis of `graph`, each cycle as edge ids.
///
/// The basis comes from the breadth-first spanning forest that
/// [`components`](crate::components) also uses: each edge outside the forest
/// closes one cycle through the forest's paths. So there are m − n + c cycles,
/// for m edges, n nodes and c connected components, and they are independent
/// over GF(2): every cycle of the graph is the symmetric difference of some of
/// them.
///
/// Cycles come in ascending order of the edge outside the forest, which is each
/// cycle's first edge. The edges follow in walking order, each sharing a node
/// with the one before it, and no node repeats. Parallel edges and self-loops
/// are cycles too: of each group of parallel edges, all but the forest's one
/// close a cycle of two edges, and each self-loop is a cycle of one edge.
///
/// ```
/// use campion_graph::{EdgeId, Graph, fundamental_cycles};
///
/// // A triangle, a parallel edge and a self-loop.
/// let graph = Graph::from_edges(3, &[0, 1, 2, 0, 2], &[1, 2, 0, 1, 2])?;
///
/// let edges = |ids: &[u32]| ids.iter().copied().map(EdgeId::new).collect::<Vec<_>>();
/// assert_eq!(fundamental_cycles(&graph), [edges(&[1, 2, 0]), edges(&[3, 0]), edges(&[4])]);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
pub fn fundamental_cycles(graph: &Graph) -> Vec<Vec<EdgeId>> {
    let forest = bfs_forest(graph);
    let mut is_tree_edge = vec![false; graph.edge_count() as usize];
    for parent in forest.parents.iter().flatten() {
        is_tree_edge[parent.arc.edge().index()] = true;
    }
    (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|edge| !is_tree_edge[edge.index()])
        .map(|edge| close_cycle(graph, &forest.parents, &forest.levels, edge))
        .collect()
}

/// Closes `edge` into a cycle through the forest. Climbing from the deeper end
/// to the other's level, then from both in step, meets at their nearest common
/// ancestor and leaves two disjoint tree paths.
fn close_cycle(graph: &Graph, parents: &[Option<Parent>], levels: &[Option<u32>], edge: EdgeId) -> Vec<EdgeId> {
    let level_of = |node: NodeId| levels[node.index()].expect("a forest reaches every node");
    let parent_of = |node: NodeId| parents[node.index()].expect("a node below a common ancestor has a parent");
    let [mut first, mut second] = graph.ends(edge);
    // The walk runs from `first` along `edge` to `second`, up to the ancestor
    // and back down to `first`, so the climb from `first` is reversed at the end.
    let mut cycle = vec![edge];
    let mut climb_from_first = Vec::new();
    while first != second {
        if level_of(first) >= level_of(second) {
            let parent = parent_of(first);
            climb_from_first.push(parent.arc.edge());
            first = parent.node;
        } else {
            let parent = parent_of(second);
            cycle.push(parent.arc.edge());
            second = parent.node;
        }
    }
    cycle.extend(climb_from_first.into_iter().rev());
    cycle
}
