use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::random::SplitMix64;
use crate::{ArcId, EdgeId, Graph, NodeId, components};

/// Draws a spanning tree of `graph` uniformly at random by Wilson's algorithm, and
/// returns its edges in ascending id order.
///
/// Each node, in id order, starts a random walk that runs until it meets the tree
/// grown so far, and the walk's path with its loops erased joins the tree. The
/// tree is rooted at node 0, which does not affect the distribution. See
/// [Wilson, 1996][paper].
///
/// Parallel edges are distinct, so a pair of nodes joined by two edges has two
/// trees, and self-loops never join a tree. Weights play no part. The same graph
/// and seed give the same tree on every platform and in every release. A graph of
/// zero nodes has an empty tree. Returns [`DisconnectedGraph`] if `graph` has more
/// than one component.
///
/// The expected time is the mean hitting time of the graph's random walk, which is
/// O(n m) at worst for n nodes and m edges.
///
/// [paper]: https://doi.org/10.1145/237814.237880
///
/// ```
/// use campion_graph::Graph;
/// use campion_graph::spanning::random_spanning_tree;
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// let tree = random_spanning_tree(&triangle, 7)?;
/// assert_eq!(tree.len(), 2);
/// assert_eq!(tree, random_spanning_tree(&triangle, 7)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn random_spanning_tree(graph: &Graph, seed: u64) -> Result<Vec<EdgeId>, DisconnectedGraph> {
    let node_count = graph.node_count() as usize;
    if node_count == 0 {
        return Ok(Vec::new());
    }
    if components(graph).count > 1 {
        return Err(DisconnectedGraph);
    }
    let mut random = SplitMix64 { state: seed };
    let mut in_tree = vec![false; node_count];
    in_tree[0] = true;
    // The arc each node last left by. Once the node is in the tree, it is the
    // node's tree edge, towards the root.
    let mut exits: Vec<Option<ArcId>> = vec![None; node_count];

    for start in (1..graph.node_count()).map(NodeId::new) {
        let mut node = start;
        while !in_tree[node.index()] {
            // The graph is connected and has another node, so every node has an arc.
            let arcs = graph.arcs(node);
            let arc = arcs[random.below(arcs.len() as u64) as usize];
            exits[node.index()] = Some(arc);
            node = graph.head(arc);
        }
        // Following the last exits from the start retraces the walk without its loops.
        node = start;
        while !in_tree[node.index()] {
            in_tree[node.index()] = true;
            node = graph.head(exits[node.index()].expect("the walk left every node it reached"));
        }
    }

    let mut edges: Vec<EdgeId> = exits.iter().flatten().map(|arc| arc.edge()).collect();
    edges.sort_unstable();
    Ok(edges)
}

/// The graph has no spanning tree, because it has more than one component.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DisconnectedGraph;

impl Display for DisconnectedGraph {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "the graph has more than one component, so no spanning tree")
    }
}

impl Error for DisconnectedGraph {}
