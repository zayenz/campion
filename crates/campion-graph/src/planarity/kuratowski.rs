//! Extraction of a Kuratowski subdivision from a simple graph that is not planar.

use super::{KuratowskiGraph, KuratowskiSubdivision, left_right, nodes};
use crate::{EdgeId, Graph, NodeId};

/// Finds a subdivision of K5 or K3,3 in `graph`, which must be simple and not planar. It
/// deletes edges for as long as the rest stays non-planar.
pub(super) fn extract(graph: &Graph) -> KuratowskiSubdivision {
    // A planar graph has at most 3n - 6 edges, so one edge more is already too many.
    let most_needed = (3 * u64::from(graph.node_count()) - 5).min(u64::from(graph.edge_count())) as u32;
    let mut edges: Vec<EdgeId> = (0..most_needed).map(EdgeId::new).collect();
    // A group that cannot go now cannot go later either, because what is left then is a part
    // of what is left now. So after the pass with single edges, no edge can go.
    let mut group_size = edges.len().next_power_of_two();
    while group_size > 1 {
        group_size /= 2;
        delete_groups(graph, &mut edges, group_size);
    }
    let kuratowski_graph = kuratowski_graph(&subgraph(graph, &edges));
    KuratowskiSubdivision {
        graph: kuratowski_graph,
        edges,
    }
}

/// Deletes each group of `group_size` consecutive `edges` whose absence leaves a graph that
/// is not planar.
fn delete_groups(graph: &Graph, edges: &mut Vec<EdgeId>, group_size: usize) {
    let mut start = 0;
    while start < edges.len() {
        let end = edges.len().min(start + group_size);
        let rest = [&edges[..start], &edges[end..]].concat();
        if left_right::is_planar(&subgraph(graph, &rest)) {
            start = end;
        } else {
            *edges = rest;
        }
    }
}

/// Returns the graph of the `edges` of `graph` and the nodes they touch, numbered from zero
/// in their order in `graph`, so that its size depends on the edges alone.
fn subgraph(graph: &Graph, edges: &[EdgeId]) -> Graph {
    let mut touched: Vec<NodeId> = edges.iter().flat_map(|&edge| graph.ends(edge)).collect();
    touched.sort_unstable();
    touched.dedup();
    let renumbered = |node| NodeId::new(touched.binary_search(&node).expect("every end was collected") as u32);
    let ends = edges.iter().map(|&edge| graph.ends(edge).map(renumbered)).collect();
    Graph::from_ends(touched.len() as u32, ends)
}

/// Returns which graph `subdivision` subdivides. The branch nodes of K5 have degree four, and
/// those of K3,3 degree three.
fn kuratowski_graph(subdivision: &Graph) -> KuratowskiGraph {
    if nodes(subdivision).any(|node| subdivision.arcs(node).len() == 4) {
        KuratowskiGraph::K5
    } else {
        KuratowskiGraph::K33
    }
}
