//! The oracles of cuts, connectivity, components and dominators.

use std::iter::zip;

use campion_core::Cost;

use super::{BruteForceError, MAX_CUT_NODES, MAX_REACHABILITY_NODES};
use crate::{Digraph, EdgeId, Graph, NodeId, UnionFind, cut, flow};

/// What [`minimum_cut`] found out about the minimum s-t cuts of a network.
#[derive(Debug, Clone, PartialEq)]
pub struct CutSummary<C> {
    /// The value of a minimum cut.
    pub value: C,
    /// Per node, whether it is on the source side of every minimum cut.
    pub closest_to_source: Vec<bool>,
    /// Per node, whether it is on the source side of some minimum cut.
    pub closest_to_sink: Vec<bool>,
    /// How many sets of nodes give a minimum cut.
    pub count: u64,
}

/// Finds the minimum s-t cuts of `instance`, with the meaning of [`flow`], by trying
/// every set of nodes that holds the source and not the sink. Returns `None` if every
/// such set is crossed by an infinite edge.
///
/// ```
/// use campion_graph::flow::Instance;
/// use campion_graph::{Digraph, NodeId, brute_force};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let instance = Instance::directed(&graph, &[4_i64, 2], NodeId::new(0), NodeId::new(2))?;
///
/// let summary = brute_force::minimum_cut(&instance)?.unwrap();
/// assert_eq!(summary.value, 2);
/// assert_eq!(summary.count, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A value is a plain sum in ascending id order, so with `f64` two sets that the
/// solver sees as tied can differ here by rounding.
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn minimum_cut<C: Cost + Copy>(instance: &flow::Instance<'_, C>) -> Result<Option<CutSummary<C>>, BruteForceError> {
    let nodes = instance.node_count();
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let (source, sink) = (1 << instance.source().index(), 1 << instance.sink().index());
    let mut lowest: Option<TiedCuts<C>> = None;
    for side in (0..1 << nodes).filter(|side| side & source != 0 && side & sink == 0) {
        let value = crossing_capacity(instance, side);
        if value.is_infinite() {
            continue;
        }
        match &mut lowest {
            Some(tied) if value == tied.value => tied.add(side),
            Some(tied) if value > tied.value => {}
            _ => lowest = Some(TiedCuts::new(value, side)),
        }
    }
    Ok(lowest.map(|tied| tied.into_summary(nodes)))
}

/// Returns the total capacity of the edges that cross `side`, which holds a bit per
/// node, and that is infinite if an infinite edge crosses. This sums for itself, so
/// that a defect in the flow checker cannot hide here too.
fn crossing_capacity<C: Cost + Copy>(instance: &flow::Instance<'_, C>, side: u32) -> C {
    let is_inside = |node: NodeId| side >> node.index() & 1 == 1;
    let mut total = C::ZERO;
    for (&[first, second], &capacity) in zip(instance.edges(), instance.capacities()) {
        let leaves = is_inside(first) && !is_inside(second);
        let enters = is_inside(second) && !is_inside(first);
        if leaves || (enters && !instance.is_directed()) {
            total = total.plus(capacity);
        }
    }
    total
}

/// Finds the value of a global minimum cut of `instance`, with the meaning of [`cut`],
/// by trying every set of nodes that leaves node 0 out. Returns `None` if every such
/// set is crossed by an infinite edge.
///
/// ```
/// use campion_graph::cut::Instance;
/// use campion_graph::{Graph, brute_force};
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let instance = Instance::new(&path, &[4_i64, 2])?;
///
/// assert_eq!(brute_force::global_minimum_cut(&instance), Ok(Some(2)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A value is a plain sum in ascending id order, so with `f64` the lowest can differ
/// from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn global_minimum_cut<C: Cost + Copy>(instance: &cut::Instance<'_, C>) -> Result<Option<C>, BruteForceError> {
    let nodes = instance.node_count();
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let mut lowest = None;
    for side in (1..1 << nodes).filter(|side| side & 1 == 0) {
        let value = crossing_weight(instance, side);
        if !value.is_infinite() && lowest.is_none_or(|lowest| value < lowest) {
            lowest = Some(value);
        }
    }
    Ok(lowest)
}

/// Returns the total weight of the edges that cross `side`, which holds a bit per node,
/// and that is infinite if an infinite edge crosses. This sums for itself, so that a
/// defect in the cut checker cannot hide here too.
fn crossing_weight<C: Cost + Copy>(instance: &cut::Instance<'_, C>, side: u32) -> C {
    let is_inside = |node: NodeId| side >> node.index() & 1 == 1;
    let mut total = C::ZERO;
    for (&[first, second], &weight) in zip(instance.edges(), instance.weights()) {
        if is_inside(first) != is_inside(second) {
            total = total.plus(weight);
        }
    }
    total
}

/// Finds the value of a global minimum cut of `network`, with the meaning of [`cut`], by
/// trying every proper nonempty set of nodes as the side that the cut's edges enter.
/// Returns `None` if every such set is crossed by an infinite edge. On an undirected
/// network this is the value of [`global_minimum_cut`].
///
/// ```
/// use campion_graph::cut::Network;
/// use campion_graph::{Digraph, brute_force};
///
/// // A cycle, whose arcs back weigh less than its arcs forward.
/// let graph = Digraph::from_edges(3, &[0, 1, 2, 1, 2, 0], &[1, 2, 0, 0, 1, 2])?;
/// let network = Network::directed(&graph, &[5_i64, 6, 7, 1, 2, 3])?;
///
/// assert_eq!(brute_force::directed_global_minimum_cut(&network), Ok(Some(7)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A value is a plain sum in ascending id order, so with `f64` the lowest can differ
/// from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn directed_global_minimum_cut<C: Cost + Copy>(
    network: &cut::Network<'_, C>,
) -> Result<Option<C>, BruteForceError> {
    let nodes = network.node_count();
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let mut lowest = None;
    for side in 1..(1 << nodes) - 1 {
        let value = entering_capacity(network, side);
        if !value.is_infinite() && lowest.is_none_or(|lowest| value < lowest) {
            lowest = Some(value);
        }
    }
    Ok(lowest)
}

/// Returns the total capacity of the edges that enter `side`, which holds a bit per node,
/// and that is infinite if an infinite edge enters. On an undirected network an edge
/// enters when its ends are on different sides. This sums for itself, so that a defect
/// in the cut checker cannot hide here too.
fn entering_capacity<C: Cost + Copy>(network: &cut::Network<'_, C>, side: u32) -> C {
    let is_inside = |node: NodeId| side >> node.index() & 1 == 1;
    let mut total = C::ZERO;
    for (&[first, second], &capacity) in zip(network.edges(), network.capacities()) {
        let enters = is_inside(second) && !is_inside(first);
        let leaves = is_inside(first) && !is_inside(second);
        if enters || (leaves && !network.is_directed()) {
            total = total.plus(capacity);
        }
    }
    total
}

/// Finds the connectivity of `graph`, with the meaning of
/// [`connectivity`](crate::connectivity#vertex-connectivity), by trying every set of nodes
/// to remove.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
///
/// assert_eq!(brute_force::vertex_connectivity(&square), Ok(2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn vertex_connectivity(graph: &Graph) -> Result<u32, BruteForceError> {
    let reversed = graph.edges().iter().map(|&[first, second]| [second, first]);
    let arcs: Vec<[NodeId; 2]> = graph.edges().iter().copied().chain(reversed).collect();
    fewest_removed_nodes(graph.node_count(), &arcs)
}

/// Finds the connectivity of `graph`, as [`vertex_connectivity`] does. Removal must leave
/// a graph that is not strongly connected.
pub fn directed_vertex_connectivity(graph: &Digraph) -> Result<u32, BruteForceError> {
    fewest_removed_nodes(graph.node_count(), graph.edges())
}

/// Lists, in ascending order, the bridges of `graph`, with the meaning of
/// [`biconnectivity`](crate::biconnectivity), by removing each edge in turn and asking
/// whether its ends are still joined.
pub fn bridges(graph: &Graph) -> Vec<EdgeId> {
    (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| {
            let [first, second] = graph.ends(edge);
            let mut joined = joined_without(graph, Some(edge), None);
            joined.find(first) != joined.find(second)
        })
        .collect()
}

/// Lists, in ascending order, the cut vertices of `graph`, with the meaning of
/// [`biconnectivity`](crate::biconnectivity), by removing each node in turn and asking
/// whether its other neighbours are still joined.
pub fn cut_vertices(graph: &Graph) -> Vec<NodeId> {
    (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| {
            let mut joined = joined_without(graph, None, Some(node));
            let mut neighbours = graph.neighbours(node).iter().filter(|&&neighbour| neighbour != node);
            let Some(&first) = neighbours.next() else {
                return false;
            };
            let first_set = joined.find(first);
            neighbours.any(|&neighbour| joined.find(neighbour) != first_set)
        })
        .collect()
}

/// Labels each edge of `graph` with its block, numbered as
/// [`biconnectivity`](crate::biconnectivity) numbers them, and each self-loop `None`. Two
/// edges share a block when removing no single node separates what remains of them, which
/// this tries for every node.
pub fn block_labels(graph: &Graph) -> Vec<Option<u32>> {
    let mut joined_without_node: Vec<UnionFind> = (0..graph.node_count())
        .map(|node| joined_without(graph, None, Some(NodeId::new(node))))
        .collect();
    let mut shares_block = |edge: EdgeId, other: EdgeId| {
        (0..graph.node_count()).map(NodeId::new).all(|removed| {
            let kept_end = |edge: EdgeId| match graph.ends(edge) {
                [first, second] if first == removed => second,
                [first, _] => first,
            };
            let joined = &mut joined_without_node[removed.index()];
            joined.find(kept_end(edge)) == joined.find(kept_end(other))
        })
    };
    let mut labels: Vec<Option<u32>> = vec![None; graph.edge_count() as usize];
    let mut count = 0;
    for edge in (0..graph.edge_count()).map(EdgeId::new) {
        let [first, second] = graph.ends(edge);
        if first == second {
            continue;
        }
        let earlier =
            (0..edge.index()).find(|&other| labels[other].is_some() && shares_block(edge, EdgeId::new(other as u32)));
        labels[edge.index()] = Some(match earlier {
            Some(other) => labels[other].expect("only labelled edges are compared"),
            None => {
                count += 1;
                count - 1
            }
        });
    }
    labels
}

/// Labels each node of `graph` with its 2-edge-connected component, numbered as
/// [`biconnectivity`](crate::biconnectivity) numbers them. Two nodes share a component
/// when they stay joined after removing any single edge, which this tries for every edge.
pub fn two_edge_component_labels(graph: &Graph) -> Vec<u32> {
    let mut joined_without_edge: Vec<UnionFind> = (0..graph.edge_count())
        .map(|edge| joined_without(graph, Some(EdgeId::new(edge)), None))
        .collect();
    let mut joined = joined_without(graph, None, None);
    let mut labels = vec![0; graph.node_count() as usize];
    let mut count = 0;
    for node in (0..graph.node_count()).map(NodeId::new) {
        let mut stays_joined = |other: NodeId| {
            joined.find(node) == joined.find(other)
                && joined_without_edge
                    .iter_mut()
                    .all(|sets| sets.find(node) == sets.find(other))
        };
        labels[node.index()] = match (0..node.index()).find(|&other| stays_joined(NodeId::new(other as u32))) {
            Some(other) => labels[other],
            None => {
                count += 1;
                count - 1
            }
        };
    }
    labels
}

/// Joins the ends of each edge of `graph` but `removed_edge` and those touching
/// `removed_node`.
fn joined_without(graph: &Graph, removed_edge: Option<EdgeId>, removed_node: Option<NodeId>) -> UnionFind {
    let mut joined = UnionFind::new(graph.node_count());
    for (edge, &[first, second]) in (0..).map(EdgeId::new).zip(graph.edges()) {
        let touches_removed = removed_node.is_some_and(|node| node == first || node == second);
        if Some(edge) != removed_edge && !touches_removed {
            joined.union(first, second);
        }
    }
    joined
}

/// Labels each node of `graph` with its strongly connected component, from the closure
/// of the reachability relation by Warshall's algorithm. Two nodes share a label exactly
/// when each reaches the other. Labels count from zero in order of each component's
/// smallest node, which differs from the numbering of [`scc`](crate::scc).
///
/// Returns [`BruteForceError::TooManyReachabilityNodes`] without searching if there are
/// more than [`MAX_REACHABILITY_NODES`] nodes.
pub fn strong_components(graph: &Digraph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_REACHABILITY_NODES {
        return Err(BruteForceError::TooManyReachabilityNodes { nodes });
    }
    // Bit `b` of a node's entry says that the node reaches node `b`.
    let mut reaches: Vec<u64> = (0..nodes).map(|node| 1 << node).collect();
    for &[source, target] in graph.edges() {
        reaches[source.index()] |= 1 << target.index();
    }
    for middle in 0..nodes as usize {
        for node in 0..nodes as usize {
            if reaches[node] >> middle & 1 == 1 {
                reaches[node] |= reaches[middle];
            }
        }
    }

    let mut labels = vec![0; nodes as usize];
    let mut count = 0;
    for node in 0..nodes as usize {
        let is_mutual = |&earlier: &usize| reaches[node] >> earlier & 1 == 1 && reaches[earlier] >> node & 1 == 1;
        labels[node] = match (0..node).find(is_mutual) {
            Some(earlier) => labels[earlier],
            None => {
                count += 1;
                count - 1
            }
        };
    }
    Ok(labels)
}

/// Finds each node's immediate dominator from `root`, with the meaning of
/// [`dominators`](crate::dominators), by deleting each node in turn and asking which
/// nodes the root still reaches. The strict dominators of a node are the root and every
/// node whose deletion cuts it off. They lie on a chain, so the immediate dominator is
/// the one with the most strict dominators of its own. The root and each node it cannot
/// reach have `None`.
///
/// ```
/// use campion_graph::{Digraph, NodeId, brute_force};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
///
/// let dominators = brute_force::immediate_dominators(&graph, NodeId::new(0))?;
/// assert_eq!(dominators, [None, Some(NodeId::new(0)), Some(NodeId::new(1))]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyReachabilityNodes`] without searching if there are
/// more than [`MAX_REACHABILITY_NODES`] nodes. Panics if the graph has no node `root`.
pub fn immediate_dominators(graph: &Digraph, root: NodeId) -> Result<Vec<Option<NodeId>>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_REACHABILITY_NODES {
        return Err(BruteForceError::TooManyReachabilityNodes { nodes });
    }
    assert!(root.index() < nodes as usize, "the graph has no node {}", root.index());
    // Bit `b` of a node's entry says that an edge leads from the node to node `b`.
    let mut successors = vec![0_u64; nodes as usize];
    for &[source, target] in graph.edges() {
        successors[source.index()] |= 1 << target.index();
    }
    let reachable = reached_avoiding(&successors, root, 0);
    // Bit `d` of a node's entry says that node `d` strictly dominates it. The root
    // strictly dominates every other node it reaches.
    let is_dominated = |node: usize| node != root.index() && reachable >> node & 1 == 1;
    let mut strict_dominators: Vec<u64> = (0..nodes as usize)
        .map(|node| if is_dominated(node) { 1 << root.index() } else { 0 })
        .collect();
    for node in (0..nodes).map(NodeId::new).filter(|&node| node != root) {
        let deleted = 1 << node.index();
        let cut_off = reachable & !reached_avoiding(&successors, root, deleted) & !deleted;
        for (dominated, dominators) in strict_dominators.iter_mut().enumerate() {
            if cut_off >> dominated & 1 == 1 {
                *dominators |= deleted;
            }
        }
    }
    let closest_dominator = |node: usize| {
        (0..nodes as usize)
            .filter(|&candidate| strict_dominators[node] >> candidate & 1 == 1)
            .max_by_key(|&candidate| strict_dominators[candidate].count_ones())
            .map(|candidate| NodeId::new(candidate as u32))
    };
    Ok((0..nodes as usize).map(closest_dominator).collect())
}

/// Returns the nodes that `start` reaches along `successors` without entering a node of
/// `deleted`, with a bit per node. This searches with its own stack, so that the oracle
/// shares nothing with the crate's traversals.
fn reached_avoiding(successors: &[u64], start: NodeId, deleted: u64) -> u64 {
    let mut seen = 1 << start.index();
    let mut pending = vec![start.index()];
    while let Some(node) = pending.pop() {
        let mut fresh = successors[node] & !seen & !deleted;
        seen |= fresh;
        while fresh != 0 {
            pending.push(fresh.trailing_zeros() as usize);
            fresh &= fresh - 1;
        }
    }
    seen
}

/// Returns the size of the smallest set of nodes whose removal leaves at most one node,
/// or two with no way from one to the other along `arcs`.
fn fewest_removed_nodes(nodes: u32, arcs: &[[NodeId; 2]]) -> Result<u32, BruteForceError> {
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let mut successors = vec![0_u32; nodes as usize];
    for &[tail, head] in arcs {
        successors[tail.index()] |= 1 << head.index();
    }
    let all: u32 = (1 << nodes) - 1;
    let separates = |removed: &u32| {
        let kept = all & !removed;
        kept.count_ones() <= 1
            || (0..nodes).any(|node| kept >> node & 1 == 1 && reached(&successors, kept, node) != kept)
    };
    let fewest = (0..=all).filter(separates).map(u32::count_ones).min();
    Ok(fewest.expect("removing every node leaves at most one"))
}

/// Returns the nodes of `kept` that `start` reaches through `kept`, with a bit per node.
fn reached(successors: &[u32], kept: u32, start: u32) -> u32 {
    let mut seen = 1 << start;
    loop {
        let grown = (0..successors.len())
            .filter(|&node| seen >> node & 1 == 1)
            .fold(seen, |set, node| set | successors[node] & kept);
        if grown == seen {
            return seen;
        }
        seen = grown;
    }
}

/// The cuts of the lowest value so far, with a bit per node in each set.
struct TiedCuts<C> {
    value: C,
    intersection: u32,
    union: u32,
    count: u64,
}

impl<C: Cost + Copy> TiedCuts<C> {
    fn new(value: C, side: u32) -> Self {
        Self {
            value,
            intersection: side,
            union: side,
            count: 1,
        }
    }

    fn add(&mut self, side: u32) {
        self.intersection &= side;
        self.union |= side;
        self.count += 1;
    }

    fn into_summary(self, nodes: u32) -> CutSummary<C> {
        let flags = |set: u32| (0..nodes).map(|node| set >> node & 1 == 1).collect();
        CutSummary {
            value: self.value,
            closest_to_source: flags(self.intersection),
            closest_to_sink: flags(self.union),
            count: self.count,
        }
    }
}
