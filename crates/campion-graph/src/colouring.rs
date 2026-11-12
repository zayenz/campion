//! Greedy colourings of a [`Graph`], and a greedy clique that bounds the number of colours
//! from below.
//!
//! A colouring gives each node a colour so that no edge joins two nodes of one colour. The
//! chromatic number is the fewest colours a colouring can use, and finding it is NP-hard.
//! The four heuristics here colour in polynomial time with colours numbered from zero, and
//! a [`Colouring`] holds the result:
//!
//! - [`dsatur`], Brélaz's DSATUR, colours next the node whose neighbours already have the
//!   most distinct colours.
//! - [`largest_first`], Welsh and Powell's order, colours by falling degree.
//! - [`smallest_last`], Matula and Beck's order, colours in the reverse of a degeneracy
//!   order, so it uses at most the degeneracy plus one colours.
//! - [`rlf`], Leighton's recursive largest first, fills one colour at a time with nodes
//!   that have many neighbours already shut out of it.
//!
//! Each colours greedily: a node takes the lowest colour that none of its neighbours has,
//! so no heuristic uses more than the maximum degree plus one colours. DSATUR colours a
//! bipartite graph with at most two.
//!
//! Every clique needs a colour per node, so [`greedy_clique`] gives a lower bound on the
//! chromatic number. When a colouring uses as many colours as the clique has nodes, both
//! are optimal:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::colouring::{Instance, dsatur, greedy_clique};
//!
//! // A triangle with a pendant node 3 on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//!
//! let colouring = dsatur(&graph);
//! assert_eq!(colouring.colours, [0, 1, 2, 1]);
//! assert_eq!(colouring.colour_count, 3);
//! let clique = greedy_clique(&graph);
//! assert_eq!(clique.len(), 3);
//!
//! let instance = Instance::new(&graph);
//! assert_eq!(instance.check_colouring(&colouring.colours, colouring.colour_count), Ok(()));
//! assert_eq!(instance.check_clique(&clique), Ok(()));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Neighbours
//!
//! The heuristics see the simple graph underneath, as [`SimpleGraph`] gives it. A self-loop
//! is inert, so a node is never its own neighbour, and parallel edges join two nodes once.
//! A node's degree counts its distinct neighbours. Every result depends only on which pairs
//! of nodes are joined, so permuting the input edges changes no colouring and no clique.
//!
//! # Ties
//!
//! Ties break by node id. [`largest_first`] colours nodes of equal degree by rising id.
//! [`smallest_last`] takes the order of [`degeneracy::core_decomposition`], whose ties are
//! those of its peeling. [`dsatur`] and [`rlf`] keep their candidates in a
//! [`BucketQueue`], which hands out the candidate that reached its priority last. They
//! raise neighbours by falling id, so of the candidates that one step raises to a
//! priority, the lowest id comes out first, and of those that start at a priority, the
//! lowest id comes out first too. DSATUR starts with the nodes of largest degree first, and
//! RLF starts each colour at the uncoloured node with the most uncoloured neighbours.
//!
//! # The algorithms
//!
//! [`dsatur`] holds the uncoloured nodes in a [`BucketQueue`] at their saturation, the
//! number of distinct colours among their neighbours. It colours a node of largest
//! saturation and raises each uncoloured neighbour that has not seen the colour by one. It
//! runs in O(n log n + m) time for n nodes and m edges, up to the hashing that records
//! which colours each node has seen.
//!
//! [`rlf`] builds one colour at a time. It starts the colour at the uncoloured node with
//! the most uncoloured neighbours, then repeatedly adds the candidate, an uncoloured node
//! with no neighbour in the colour, that has the most neighbours among the nodes the colour
//! has shut out. A [`BucketQueue`] holds the candidates at that count. Each colour costs
//! O(n + m), so RLF takes O(k(n + m)) time for k colours.
//!
//! [`largest_first`] and [`smallest_last`] sort or peel the nodes once and colour them in
//! that order, in O(n log n + m) and O(n + m) time.
//!
//! [`greedy_clique`] starts at a node of largest degree and keeps adding the candidate of
//! largest degree that is joined to every node so far, ties going to the lowest id.
//!
//! - D. Brélaz, New methods to color the vertices of a graph, Communications of the ACM
//!   22(4), 1979.
//! - D. J. A. Welsh and M. B. Powell, An upper bound for the chromatic number of a graph
//!   and its application to timetabling problems, The Computer Journal 10(1), 1967.
//! - D. W. Matula and L. L. Beck, Smallest-last ordering and clustering and graph coloring
//!   algorithms, Journal of the ACM 30(3), 1983.
//! - F. T. Leighton, A graph coloring algorithm for large scheduling problems, Journal of
//!   Research of the National Bureau of Standards 84(6), 1979.
//!
//! # Checking
//!
//! [`Instance::check_colouring`] confirms that a colouring gives each node a colour, that
//! no edge other than a self-loop joins two nodes of one colour, and that the claimed
//! count is the number of distinct colours. [`Instance::check_clique`] confirms that a
//! clique holds distinct nodes, every pair of them joined by an edge. Both read the graph
//! alone and share nothing with the heuristics.

use std::cmp::Reverse;
use std::collections::HashSet;

use crate::{BucketQueue, Graph, NodeId, SimpleGraph, degeneracy};

mod check;

pub use check::{Instance, Violation};

/// A proper colouring of a [`Graph`], from one of the heuristics.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Colouring {
    /// Each node's colour, indexed by [`NodeId`]. Adjacent nodes have different colours.
    pub colours: Vec<u32>,
    /// The number of colours, every one from zero up to it used, or zero for a graph with
    /// no nodes.
    pub colour_count: u32,
}

impl Colouring {
    /// Collects the colours of a heuristic that has coloured every node.
    fn new(colours: Vec<Option<u32>>) -> Self {
        let colours: Vec<u32> = colours
            .into_iter()
            .map(|colour| colour.expect("the heuristic colours every node"))
            .collect();
        let colour_count = colours.iter().max().map_or(0, |&highest| highest + 1);
        Self { colours, colour_count }
    }
}

/// Colours `graph` by Brélaz's DSATUR, with the [ties](self#ties) the module gives.
pub fn dsatur(graph: &Graph) -> Colouring {
    let simple = SimpleGraph::new(graph);
    let mut queue = BucketQueue::new(simple.node_count(), max_degree(&simple));
    // The queue hands out the last arrival first, so push from the smallest degree and
    // highest id.
    let mut by_degree: Vec<NodeId> = nodes(&simple).collect();
    by_degree.sort_unstable_by_key(|&node| (simple.degree(node), Reverse(node)));
    for node in by_degree {
        queue.push(item(node), 0);
    }

    let mut colours = vec![None; simple.node_count() as usize];
    let mut free = FreeColours::new(&simple);
    // The pairs of a node and a colour that one of its neighbours has.
    let mut seen: HashSet<(NodeId, u32)> = HashSet::new();
    while let Some((popped, _)) = queue.pop_max() {
        let node = NodeId::new(popped);
        let colour = free.lowest(&simple, &colours, node);
        colours[node.index()] = Some(colour);
        for &neighbour in simple.neighbours(node).iter().rev() {
            if let Some(saturation) = queue.priority(item(neighbour))
                && seen.insert((neighbour, colour))
            {
                queue.set_priority(item(neighbour), saturation + 1);
            }
        }
    }
    Colouring::new(colours)
}

/// Colours `graph` greedily by falling degree, nodes of equal degree by rising id.
pub fn largest_first(graph: &Graph) -> Colouring {
    let simple = SimpleGraph::new(graph);
    let mut order: Vec<NodeId> = nodes(&simple).collect();
    order.sort_unstable_by_key(|&node| (Reverse(simple.degree(node)), node));
    colour_in_order(&simple, &order)
}

/// Colours `graph` greedily in the reverse of the degeneracy order that
/// [`degeneracy::core_decomposition`] gives, so with at most the degeneracy plus one
/// colours.
pub fn smallest_last(graph: &Graph) -> Colouring {
    let simple = SimpleGraph::new(graph);
    let mut order = degeneracy::core_decomposition(graph).order;
    order.reverse();
    colour_in_order(&simple, &order)
}

/// Colours `graph` by Leighton's recursive largest first, one colour at a time, with the
/// [ties](self#ties) the module gives.
pub fn rlf(graph: &Graph) -> Colouring {
    let simple = SimpleGraph::new(graph);
    let mut colours = vec![None; simple.node_count() as usize];
    let mut uncoloured_degrees: Vec<u32> = nodes(&simple).map(|node| simple.degree(node)).collect();
    // The uncoloured nodes with no neighbour in the colour being built, each at its number
    // of neighbours that the colour has shut out. It is empty between colours.
    let mut candidates = BucketQueue::new(simple.node_count(), max_degree(&simple));
    let mut colour = 0;
    while let Some(start) = first_of_colour(&colours, &uncoloured_degrees) {
        for node in nodes(&simple).rev() {
            if colours[node.index()].is_none() && node != start {
                candidates.push(item(node), 0);
            }
        }
        let mut next = Some(start);
        while let Some(node) = next {
            colours[node.index()] = Some(colour);
            for &neighbour in simple.neighbours(node).iter().rev() {
                uncoloured_degrees[neighbour.index()] -= 1;
                if candidates.priority(item(neighbour)).is_some() {
                    candidates.remove(item(neighbour));
                    raise_neighbours(&simple, &mut candidates, neighbour);
                }
            }
            next = candidates.pop_max().map(|(popped, _)| NodeId::new(popped));
        }
        colour += 1;
    }
    Colouring::new(colours)
}

/// Returns the uncoloured node with the most uncoloured neighbours, the lowest id among
/// equals, or `None` once every node has a colour.
fn first_of_colour(colours: &[Option<u32>], uncoloured_degrees: &[u32]) -> Option<NodeId> {
    let uncoloured = (0..colours.len()).filter(|&index| colours[index].is_none());
    uncoloured
        .max_by_key(|&index| (uncoloured_degrees[index], Reverse(index)))
        .map(|index| NodeId::new(index as u32))
}

/// Raises by one each candidate joined to `shut_out`, a node that has just lost its place
/// in the colour being built.
fn raise_neighbours(simple: &SimpleGraph, candidates: &mut BucketQueue, shut_out: NodeId) {
    for &neighbour in simple.neighbours(shut_out).iter().rev() {
        if let Some(count) = candidates.priority(item(neighbour)) {
            candidates.set_priority(item(neighbour), count + 1);
        }
    }
}

/// Finds a clique of `graph` greedily: it starts at a node of largest degree and keeps
/// adding the node of largest degree joined to every node so far, ties going to the lowest
/// id. The nodes are in the order it added them, and its size is a lower bound on the
/// number of colours any colouring needs. A graph with no nodes gives an empty clique.
pub fn greedy_clique(graph: &Graph) -> Vec<NodeId> {
    let simple = SimpleGraph::new(graph);
    let rank = |node: NodeId| (simple.degree(node), Reverse(node));
    let Some(first) = nodes(&simple).max_by_key(|&node| rank(node)) else {
        return Vec::new();
    };
    let mut clique = vec![first];
    let mut candidates = simple.neighbours(first).to_vec();
    while let Some(next) = candidates.iter().copied().max_by_key(|&node| rank(node)) {
        clique.push(next);
        let joined = simple.neighbours(next);
        candidates.retain(|candidate| joined.binary_search(candidate).is_ok());
    }
    clique
}

/// Colours the nodes of `order`, every node once, each with the lowest colour that none of
/// its earlier neighbours has.
pub(crate) fn colour_in_order(simple: &SimpleGraph, order: &[NodeId]) -> Colouring {
    let mut colours = vec![None; simple.node_count() as usize];
    let mut free = FreeColours::new(simple);
    for &node in order {
        colours[node.index()] = Some(free.lowest(simple, &colours, node));
    }
    Colouring::new(colours)
}

/// Finds the lowest colour that no neighbour of a node has, in time linear in its degree.
struct FreeColours {
    /// Per colour up to the maximum degree, the last node that found a neighbour with it.
    taken_for: Vec<Option<NodeId>>,
}

impl FreeColours {
    fn new(simple: &SimpleGraph) -> Self {
        Self {
            taken_for: vec![None; max_degree(simple) as usize + 1],
        }
    }

    /// Returns the lowest colour that no coloured neighbour of `node` has in `colours`.
    fn lowest(&mut self, simple: &SimpleGraph, colours: &[Option<u32>], node: NodeId) -> u32 {
        for neighbour in simple.neighbours(node) {
            if let Some(slot) = colours[neighbour.index()].and_then(|colour| self.taken_for.get_mut(colour as usize)) {
                *slot = Some(node);
            }
        }
        // A node has `degree` neighbours, so one of the colours up to that number is free.
        let degree = simple.degree(node) as usize;
        let free = self.taken_for[..=degree].iter().position(|&taken| taken != Some(node));
        free.expect("a node has fewer neighbours than there are colours to check") as u32
    }
}

fn nodes(simple: &SimpleGraph) -> impl DoubleEndedIterator<Item = NodeId> + use<> {
    (0..simple.node_count()).map(NodeId::new)
}

fn max_degree(simple: &SimpleGraph) -> u32 {
    nodes(simple).map(|node| simple.degree(node)).max().unwrap_or(0)
}

/// Returns `node` as an item of a [`BucketQueue`].
fn item(node: NodeId) -> u32 {
    node.index() as u32
}
