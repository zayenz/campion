//! The oracles of graph parameters found over node subsets.

use super::{
    BruteForceError, MAX_CHROMATIC_INDEX_EDGES, MAX_CHROMATIC_NODES, MAX_CORE_NODES, MAX_INDUCED_NODES,
    MAX_TREEWIDTH_NODES,
};
use crate::{Graph, NodeId};

/// Finds the core number of each node of `graph`, with the meaning of
/// [`degeneracy`](crate::degeneracy#degree), by trying every set of nodes: a node's core
/// number is the largest minimum degree of a subgraph that the set induces and that holds
/// the node.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// // A triangle with a pendant node 3 on node 0.
/// let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
///
/// assert_eq!(brute_force::core_numbers(&graph), Ok(vec![2, 2, 2, 1]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyCoreNodes`] without searching if there are more than
/// [`MAX_CORE_NODES`] nodes.
pub fn core_numbers(graph: &Graph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_CORE_NODES {
        return Err(BruteForceError::TooManyCoreNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let members = |set: u32| (0..nodes as usize).filter(move |&node| set >> node & 1 == 1);
    let mut core_numbers = vec![0; nodes as usize];
    for set in 1..1_u64 << nodes {
        let set = set as u32;
        let minimum_degree = members(set)
            .map(|node| (adjacent[node] & set).count_ones())
            .min()
            .expect("a set from one up has a member");
        for node in members(set) {
            core_numbers[node] = core_numbers[node].max(minimum_degree);
        }
    }
    Ok(core_numbers)
}

/// Finds the chromatic number of `graph`, the fewest colours in which no edge joins two
/// nodes of one colour, with the meaning of [`colouring`](crate::colouring#neighbours):
/// a self-loop is inert. It tries every set of nodes: the fewest colours for a set is one
/// more than the fewest for what remains after taking out an independent subset that holds
/// the set's lowest node.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// // A five-cycle needs three colours.
/// let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
///
/// assert_eq!(brute_force::chromatic_number(&graph), Ok(3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyChromaticNodes`] without searching if there are more
/// than [`MAX_CHROMATIC_NODES`] nodes.
pub fn chromatic_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_CHROMATIC_NODES {
        return Err(BruteForceError::TooManyChromaticNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let sets = 1_usize << nodes;
    // Whether no edge joins two nodes of the set: the set without its lowest node is
    // independent, and the lowest node is joined to none of the rest.
    let mut independent = vec![true; sets];
    for set in 1..sets {
        let lowest = set.trailing_zeros() as usize;
        let rest = set & (set - 1);
        independent[set] = independent[rest] && adjacent[lowest] as usize & rest == 0;
    }
    let mut fewest = vec![0_u32; sets];
    for set in 1..sets {
        let lowest = set & set.wrapping_neg();
        let rest = set ^ lowest;
        let mut best = u32::MAX;
        // Every subset of `rest`, from `rest` itself down to the empty set.
        let mut subset = rest;
        loop {
            let class = subset | lowest;
            if independent[class] {
                best = best.min(fewest[set ^ class] + 1);
            }
            if subset == 0 {
                break;
            }
            subset = (subset - 1) & rest;
        }
        fewest[set] = best;
    }
    Ok(fewest[sets - 1])
}

/// Finds the chromatic index of `graph`, the fewest colours in which no two edges of one
/// colour share a node, with the meaning of
/// [`edge_colouring`](crate::edge_colouring#self-loops): a self-loop has no colour. It is
/// the [`chromatic_number`] of the line graph, whose nodes are the edges of `graph`, joined
/// when they share a node.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// // A complete graph of five nodes has degree 4 and needs five colours.
/// let complete = Graph::from_edges(5, &[0, 0, 0, 0, 1, 1, 1, 2, 2, 3], &[1, 2, 3, 4, 2, 3, 4, 3, 4, 4])?;
///
/// assert_eq!(brute_force::chromatic_index(&complete), Ok(5));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyChromaticIndexEdges`] without searching if there are
/// more than [`MAX_CHROMATIC_INDEX_EDGES`] edges other than self-loops.
pub fn chromatic_index(graph: &Graph) -> Result<u32, BruteForceError> {
    let ends: Vec<[NodeId; 2]> = graph
        .edges()
        .iter()
        .copied()
        .filter(|[first, second]| first != second)
        .collect();
    let edges = ends.len() as u32;
    if edges > MAX_CHROMATIC_INDEX_EDGES {
        return Err(BruteForceError::TooManyChromaticIndexEdges { edges });
    }
    let mut adjacent_edges = Vec::new();
    for (second, second_ends) in ends.iter().enumerate() {
        for (first, first_ends) in ends[..second].iter().enumerate() {
            if first_ends.iter().any(|end| second_ends.contains(end)) {
                adjacent_edges.push([NodeId::new(first as u32), NodeId::new(second as u32)]);
            }
        }
    }
    chromatic_number(&Graph::from_ends(edges, adjacent_edges))
}

/// Decides whether `graph` is chordal, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of four or more nodes for
/// a chordless cycle: a connected set in which each node is joined to exactly two others.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// assert_eq!(brute_force::is_chordal(&square), Ok(false));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn is_chordal(graph: &Graph) -> Result<bool, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    let induces_cycle = |set: u32| {
        let mut members = (0..adjacent.len()).filter(|&node| set >> node & 1 == 1);
        members.all(|node| (adjacent[node] & set).count_ones() == 2) && is_connected(&adjacent, set)
    };
    Ok(!(1..1_u32 << adjacent.len()).any(|set| set.count_ones() >= 4 && induces_cycle(set)))
}

/// Finds the most nodes of `graph` that are all joined to each other, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of nodes.
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn clique_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    Ok(largest_set(&adjacent, |node, rest| rest & !adjacent[node] == 0))
}

/// Lists every maximal clique of `graph`, with the meaning of
/// [`maximal_cliques`](crate::maximal_cliques#semantics), by trying every nonempty set of
/// nodes: a set is listed when its nodes are all joined to each other and no other node
/// is joined to all of them. Each clique is in ascending order, and the list is in
/// ascending lexicographic order.
///
/// ```
/// use campion_graph::{Graph, NodeId, brute_force};
///
/// // A path 0 - 1 - 2.
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let ids = |nodes: &[u32]| nodes.iter().copied().map(NodeId::new).collect::<Vec<_>>();
/// assert_eq!(brute_force::maximal_cliques(&path), Ok(vec![ids(&[0, 1]), ids(&[1, 2])]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn maximal_cliques(graph: &Graph) -> Result<Vec<Vec<NodeId>>, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    let nodes = 0..adjacent.len();
    let joined_to_all = |node: usize, set: u32| set & !(1 << node) & !adjacent[node] == 0;
    let is_clique = |set: u32| {
        nodes
            .clone()
            .filter(|&node| set >> node & 1 == 1)
            .all(|node| joined_to_all(node, set))
    };
    let is_maximal = |set: u32| {
        !nodes
            .clone()
            .any(|node| set >> node & 1 == 0 && joined_to_all(node, set))
    };
    let mut cliques: Vec<Vec<NodeId>> = (1..1_u32 << adjacent.len())
        .filter(|&set| is_clique(set) && is_maximal(set))
        .map(|set| {
            nodes
                .clone()
                .filter(|&node| set >> node & 1 == 1)
                .map(|node| NodeId::new(node as u32))
                .collect()
        })
        .collect();
    cliques.sort();
    Ok(cliques)
}

/// Finds the most nodes of `graph` of which no two are joined, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of nodes.
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn independence_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    Ok(largest_set(&adjacent, |node, rest| rest & adjacent[node] == 0))
}

/// Finds the treewidth of `graph`, with the meaning of
/// [`tree_decomposition`](crate::tree_decomposition#neighbours), as the least width over
/// all elimination orders. It finds, for every set of nodes, the least width of
/// eliminating that set first: the best choice of its last node, which in the fill graph
/// is joined to the nodes outside the set that it reaches through the set.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// assert_eq!(brute_force::treewidth(&square), Ok(2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyTreewidthNodes`] without searching if there are more
/// than [`MAX_TREEWIDTH_NODES`] nodes.
pub fn treewidth(graph: &Graph) -> Result<u32, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_TREEWIDTH_NODES {
        return Err(BruteForceError::TooManyTreewidthNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let sets = 1_usize << adjacent.len();
    let mut least_width = vec![0; sets];
    for set in 1..sets {
        let set = set as u32;
        let members = (0..adjacent.len()).filter(|&node| set >> node & 1 == 1);
        let width_ending_with = |node: usize| {
            let earlier = set & !(1 << node);
            least_width[earlier as usize].max(fill_degree(&adjacent, earlier, node))
        };
        least_width[set as usize] = members.map(width_ending_with).min().expect("the set is not empty");
    }
    Ok(least_width[sets - 1])
}

/// Returns the degree of `node` in the fill graph when it is eliminated right after the
/// nodes of `eliminated`: the nodes outside `eliminated` that it reaches through it.
fn fill_degree(adjacent: &[u32], eliminated: u32, node: usize) -> u32 {
    let start = 1 << node;
    let mut reached = start;
    loop {
        let through = reached & (eliminated | start);
        let grown = (0..adjacent.len())
            .filter(|&member| through >> member & 1 == 1)
            .fold(reached, |grown, member| grown | adjacent[member]);
        if grown == reached {
            return (reached & !eliminated & !start).count_ones();
        }
        reached = grown;
    }
}

/// Returns [`adjacency_masks`] for a graph of at most [`MAX_INDUCED_NODES`] nodes.
fn induced_adjacency_masks(graph: &Graph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_INDUCED_NODES {
        return Err(BruteForceError::TooManyInducedNodes { nodes });
    }
    Ok(adjacency_masks(graph))
}

/// Returns the size of the largest set of nodes in which each node fits with the members
/// above it, as `fits(node, members_above)` says.
fn largest_set(adjacent: &[u32], fits: impl Fn(usize, u32) -> bool) -> u32 {
    let sets = 1_usize << adjacent.len();
    let mut accepted = vec![true; sets];
    let mut largest = 0;
    for set in 1..sets {
        let lowest = set.trailing_zeros() as usize;
        let rest = (set & (set - 1)) as u32;
        accepted[set] = accepted[rest as usize] && fits(lowest, rest);
        if accepted[set] {
            largest = largest.max(set.count_ones());
        }
    }
    largest
}

/// Returns whether the nodes of `set`, which is not empty, are connected among
/// themselves.
fn is_connected(adjacent: &[u32], set: u32) -> bool {
    let mut reached = set & set.wrapping_neg();
    loop {
        let grown = (0..adjacent.len())
            .filter(|&node| reached >> node & 1 == 1)
            .fold(reached, |grown, node| grown | adjacent[node] & set);
        if grown == reached {
            return reached == set;
        }
        reached = grown;
    }
}

/// Returns per node a mask in which bit `b` says that the node and node `b` are joined,
/// for a graph of at most 32 nodes. A self-loop sets no bit, and a parallel edge sets one
/// bit twice.
pub(super) fn adjacency_masks(graph: &Graph) -> Vec<u32> {
    let mut adjacent = vec![0_u32; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        if first != second {
            adjacent[first.index()] |= 1 << second.index();
            adjacent[second.index()] |= 1 << first.index();
        }
    }
    adjacent
}
