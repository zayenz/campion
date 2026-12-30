//! Edge colourings of a [`Graph`], with the fewest colours on a bipartite graph and at most
//! one more than the fewest on a simple one.
//!
//! An edge colouring gives each edge a colour so that no two edges of one colour share a
//! node. The edges of a node of largest degree Δ all need different colours, so every
//! colouring has at least Δ of them. [`colour_edges`] chooses its method by the graph:
//!
//! - A bipartite graph, parallel edges included, gets exactly Δ colours, the fewest, by
//!   alternating paths. That Δ are enough is Kőnig's theorem.
//! - Any other graph gets Δ or Δ + 1 colours by Misra and Gries's algorithm. That Δ + 1 are
//!   enough is Vizing's theorem, which holds without parallel edges only. So a graph that
//!   has both an odd cycle and parallel edges is refused with [`ParallelEdges`].
//!
//! Deciding whether a graph that is not bipartite needs the extra colour is NP-complete.
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::edge_colouring::{Instance, colour_edges};
//!
//! // A triangle with a pendant node 3 on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//!
//! let found = colour_edges(&graph)?;
//! assert_eq!(found.colours, [Some(2), Some(0), Some(1), Some(0)]);
//! assert_eq!((found.colour_count, found.maximum_degree), (3, 3));
//!
//! let instance = Instance::new(&graph);
//! assert_eq!(instance.check_colouring(&found.colours, found.colour_count), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Self-loops
//!
//! A self-loop is inert: it has no colour, adds nothing to a degree and does not make a
//! graph less bipartite.
//!
//! # Ties
//!
//! The edges are coloured in ascending order of their lower end, then their higher end,
//! then their id, and where several colours are free the lowest is taken. So the colours of
//! the edges that join two nodes depend only on how many edges join each pair, and permuting
//! the input edges changes no colour count.
//!
//! # The algorithms
//!
//! Both methods colour one edge at a time and keep the colouring proper. On a bipartite
//! graph, let `a` be a colour that the edge's first end lacks and `b` one that its second
//! end lacks. The edges of colours `a` and `b` form paths and cycles, and the path that
//! starts at the second end cannot reach the first, because it would arrive there by an
//! edge of colour `a`. Swapping the two colours along it frees `a` at both ends.
//!
//! Misra and Gries build a fan at one end of the edge: a list of its edges, the new one
//! first, in which each next edge has a colour that the leaf before it lacks. Let `d` be a
//! colour that the last leaf lacks and `c` one that the centre lacks. Swapping `c` and `d`
//! along the path from the centre frees `d` there, and some leaf up to the last lacks `d`
//! too. Each edge of the fan before that leaf then takes the colour of the next, and the
//! leaf's own edge takes `d`.
//!
//! For n nodes and m edges, and up to the hashing that finds a node's edge of a colour, a
//! bipartite graph takes O(m(n + Δ)) time and any other O(m(n + Δ²)). The memory is
//! O(n + m).
//!
//! - J. Misra and D. Gries, A constructive proof of Vizing's theorem, Information Processing
//!   Letters 41(3), 1992.
//! - D. Kőnig, Über Graphen und ihre Anwendung auf Determinantentheorie und Mengenlehre,
//!   Mathematische Annalen 77, 1916.
//! - V. G. Vizing, On an estimate of the chromatic class of a p-graph, Diskretnyi Analiz 3,
//!   1964.
//!
//! # Checking
//!
//! [`Instance::check_colouring`] confirms that every edge but a self-loop has a colour, that
//! no two edges of one colour share a node, and that the claimed count is the number of
//! distinct colours. It reads the graph alone and shares nothing with the algorithms. A
//! colouring whose count equals the maximum degree is optimal.

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::mem;

use crate::{EdgeId, Graph, NodeId, SimpleGraph, two_colour};

mod check;

pub use check::{Instance, Violation};

/// A proper edge colouring of a [`Graph`], from [`colour_edges`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EdgeColouring {
    /// Each edge's colour, indexed by [`EdgeId`], or `None` for a self-loop. Edges that
    /// share a node have different colours.
    pub colours: Vec<Option<u32>>,
    /// The number of colours, every one from zero up to it used.
    pub colour_count: u32,
    /// The most edges other than self-loops at one node, a lower bound on the number of
    /// colours of any edge colouring.
    pub maximum_degree: u32,
}

/// Two edges that join the same nodes in a graph that is not bipartite, which
/// [`colour_edges`] refuses, because such a graph can need more than its maximum degree
/// plus one colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ParallelEdges {
    pub first: EdgeId,
    pub second: EdgeId,
}

impl Display for ParallelEdges {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "edges {} and {} are parallel, and the graph is not bipartite",
            self.first.index(),
            self.second.index()
        )
    }
}

impl Error for ParallelEdges {}

/// Colours the edges of `graph` with exactly its maximum degree of colours if it is
/// bipartite, and with at most one more otherwise, as [the module](self) describes.
///
/// Returns [`ParallelEdges`] if the graph has parallel edges and is not bipartite.
pub fn colour_edges(graph: &Graph) -> Result<EdgeColouring, ParallelEdges> {
    let simple = SimpleGraph::new(graph);
    let mut partial = PartialColouring::new(graph);
    if two_colour(graph).is_ok() {
        for edge in edges_by_ends(&simple) {
            partial.colour_in_bipartite(edge);
        }
    } else {
        if let Some(parallel) = first_parallel_edges(&simple) {
            return Err(parallel);
        }
        for edge in edges_by_ends(&simple) {
            partial.colour_by_fan(edge);
        }
    }
    Ok(partial.finish())
}

/// Returns the ids of the edges that join each pair of nodes, one slice per pair, in
/// ascending order of the pair's lower node, then its higher one.
fn edges_by_pair(simple: &SimpleGraph) -> impl Iterator<Item = &[EdgeId]> {
    (0..simple.node_count()).map(NodeId::new).flat_map(move |lower| {
        let neighbours = simple.neighbours(lower).iter().enumerate();
        neighbours
            .filter(move |&(_, &neighbour)| lower < neighbour)
            .map(move |(index, _)| simple.parallel_edges(lower, index))
    })
}

/// Returns every edge but the self-loops, in the order the [ties](self#ties) give.
fn edges_by_ends(simple: &SimpleGraph) -> impl Iterator<Item = EdgeId> {
    edges_by_pair(simple).flatten().copied()
}

fn first_parallel_edges(simple: &SimpleGraph) -> Option<ParallelEdges> {
    edges_by_pair(simple).find_map(|edges| match *edges {
        [first, second, ..] => Some(ParallelEdges { first, second }),
        _ => None,
    })
}

/// A proper colouring of some of a graph's edges.
struct PartialColouring<'a> {
    graph: &'a Graph,
    colours: Vec<Option<u32>>,
    /// The edge of each colour at each node that has one. It is only looked up, never
    /// iterated, so hashing affects no result.
    edge_by_colour: HashMap<(NodeId, u32), EdgeId>,
    /// Per node, a colour below which it lacks none.
    free_from: Vec<u32>,
}

impl<'a> PartialColouring<'a> {
    fn new(graph: &'a Graph) -> Self {
        Self {
            graph,
            colours: vec![None; graph.edge_count() as usize],
            edge_by_colour: HashMap::new(),
            free_from: vec![0; graph.node_count() as usize],
        }
    }

    /// Colours the uncoloured `edge` of a bipartite graph by an alternating path. Each end
    /// has fewer coloured edges than its degree, so the colour is below the maximum degree.
    fn colour_in_bipartite(&mut self, edge: EdgeId) {
        let [first, second] = self.ascending_ends(edge);
        let free_at_first = self.lowest_free_colour(first);
        let free_at_second = self.lowest_free_colour(second);
        self.swap_colours_along_path(second, free_at_first, free_at_second);
        self.assign(edge, free_at_first);
    }

    /// Colours the uncoloured `edge` of a simple graph by Misra and Gries's fan at its lower
    /// end. A node lacks a colour up to its degree, so no colour exceeds the maximum degree.
    fn colour_by_fan(&mut self, edge: EdgeId) {
        let [centre, _] = self.ascending_ends(edge);
        let (fan, free_at_tip) = self.maximal_fan(centre, edge);
        let free_at_centre = self.lowest_free_colour(centre);
        self.swap_colours_along_path(centre, free_at_tip, free_at_centre);

        // If the centre had an edge of the tip's free colour, that edge is in the fan, and the
        // leaf before it lacked the colour as the tip did. The path ends at one node, so it
        // took the colour to at most one of the two leaves. A fan up to the first leaf that
        // lacks the colour is still a fan after the swap.
        let end = fan
            .iter()
            .position(|&fan_edge| self.lacks(self.opposite(fan_edge, centre), free_at_tip))
            .expect("the path ends at no more than one of the leaves that lacked the colour");
        self.shift_colours(&fan[..=end], free_at_tip);
    }

    /// Builds the fan at `centre` that starts with the uncoloured `edge`: each next edge has
    /// the lowest colour that the leaf before it lacks. It stops when the centre has no edge
    /// of that colour, or has it in the fan already, and returns the fan with that colour.
    fn maximal_fan(&mut self, centre: NodeId, edge: EdgeId) -> (Vec<EdgeId>, u32) {
        let mut fan = vec![edge];
        let mut tip = edge;
        loop {
            let free_at_tip = self.lowest_free_colour(self.opposite(tip, centre));
            match self.edge_by_colour.get(&(centre, free_at_tip)) {
                Some(&next) if !fan.contains(&next) => {
                    fan.push(next);
                    tip = next;
                }
                _ => return (fan, free_at_tip),
            }
        }
    }

    /// Gives each edge of `fan`, whose first is uncoloured, the colour of the next, and the
    /// last one `last_colour`.
    fn shift_colours(&mut self, fan: &[EdgeId], last_colour: u32) {
        for pair in fan.windows(2) {
            let colour = self.unassign(pair[1]);
            self.assign(pair[0], colour);
        }
        let last = fan.last().expect("a fan holds the edge it starts with");
        self.assign(*last, last_colour);
    }

    /// Swaps colours `present` and `absent` along the path of edges of these colours that
    /// leaves `start` by `present`. The node lacks `absent`, and lacks `present` afterwards.
    /// If it lacks `present` too, the path is empty.
    fn swap_colours_along_path(&mut self, start: NodeId, present: u32, absent: u32) {
        let mut path = Vec::new();
        let mut node = start;
        let (mut colour, mut next_colour) = (present, absent);
        while let Some(&edge) = self.edge_by_colour.get(&(node, colour)) {
            path.push((edge, next_colour));
            node = self.opposite(edge, node);
            mem::swap(&mut colour, &mut next_colour);
        }
        // Clear the whole path first, so that no node has two edges of one colour.
        for &(edge, _) in &path {
            self.unassign(edge);
        }
        for (edge, new_colour) in path {
            self.assign(edge, new_colour);
        }
    }

    /// Gives the uncoloured `edge` a colour that both its ends lack.
    fn assign(&mut self, edge: EdgeId, colour: u32) {
        self.colours[edge.index()] = Some(colour);
        for end in self.graph.ends(edge) {
            let previous = self.edge_by_colour.insert((end, colour), edge);
            debug_assert_eq!(previous, None, "an end already has an edge of the colour");
        }
    }

    /// Takes the colour of the coloured `edge` away and returns it.
    fn unassign(&mut self, edge: EdgeId) -> u32 {
        let colour = self.colours[edge.index()].take().expect("the edge has a colour");
        for end in self.graph.ends(edge) {
            self.edge_by_colour.remove(&(end, colour));
            let free_from = &mut self.free_from[end.index()];
            *free_from = colour.min(*free_from);
        }
        colour
    }

    fn lacks(&self, node: NodeId, colour: u32) -> bool {
        !self.edge_by_colour.contains_key(&(node, colour))
    }

    /// Returns the lowest colour that `node` lacks, which is at most its number of coloured
    /// edges.
    fn lowest_free_colour(&mut self, node: NodeId) -> u32 {
        let mut colour = self.free_from[node.index()];
        while !self.lacks(node, colour) {
            colour += 1;
        }
        self.free_from[node.index()] = colour;
        colour
    }

    /// Returns the ends of `edge`, the lower first, however the input gives them.
    fn ascending_ends(&self, edge: EdgeId) -> [NodeId; 2] {
        let mut ends = self.graph.ends(edge);
        ends.sort_unstable();
        ends
    }

    /// Returns the end of `edge` that is not `node`.
    fn opposite(&self, edge: EdgeId, node: NodeId) -> NodeId {
        let [first, second] = self.graph.ends(edge);
        if first == node { second } else { first }
    }

    /// Returns the colouring once every edge but the self-loops has a colour, with the
    /// colours renumbered in ascending order so that none is skipped.
    fn finish(self) -> EdgeColouring {
        let mut used: Vec<u32> = self.colours.iter().flatten().copied().collect();
        used.sort_unstable();
        used.dedup();
        let renumbered = |colour: u32| used.binary_search(&colour).expect("the colour was collected") as u32;
        EdgeColouring {
            colours: self.colours.iter().map(|colour| colour.map(renumbered)).collect(),
            colour_count: used.len() as u32,
            maximum_degree: maximum_degree(self.graph),
        }
    }
}

/// Returns the most edges other than self-loops at one node, or zero for a graph with no
/// nodes.
fn maximum_degree(graph: &Graph) -> u32 {
    let degree = |node: NodeId| graph.neighbours(node).iter().filter(|&&other| other != node).count() as u32;
    (0..graph.node_count())
        .map(|node| degree(NodeId::new(node)))
        .max()
        .unwrap_or(0)
}
