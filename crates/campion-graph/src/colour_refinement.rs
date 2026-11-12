//! Colour refinement, also called the one-dimensional Weisfeiler-Leman algorithm.
//!
//! [`stable_colouring`] finds the coarsest stable colouring of a [`Graph`], and [`refine`]
//! the coarsest stable colouring that refines a given one. A colouring is stable when any
//! two nodes of one colour have the same number of neighbours of each colour:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_graph::colour_refinement::{refine, stable_colouring};
//!
//! // A path 0 - 1 - 2 - 3 - 4.
//! let path = Graph::from_edges(5, &[0, 1, 2, 3], &[1, 2, 3, 4])?;
//!
//! let colouring = stable_colouring(&path);
//! assert_eq!(colouring.count, 3);
//! assert_eq!(colouring.colours[0], colouring.colours[4]);
//! assert_eq!(colouring.colours[1], colouring.colours[3]);
//!
//! // Marking node 0 tells every node apart.
//! let marked = refine(&path, &[1, 0, 0, 0, 0])?;
//! assert_eq!(marked.count, 5);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Neighbours
//!
//! A node's neighbours are counted as [`Graph::neighbours`] lists them, so parallel edges
//! count once each, and a self-loop counts its node twice.
//!
//! # Colour names
//!
//! Colours are named `0..count`, and the names are canonical: they depend only on the
//! isomorphism class of the coloured graph, never on node ids or edge order. Relabelling
//! the nodes of a graph, and its initial colours with them, moves each colour to the new
//! ids of its nodes and keeps every name. An initial colouring is read by the order of
//! its values alone, so `[5, 9, 5]` and `[0, 1, 0]` give the same names.
//!
//! # The algorithm
//!
//! This is the canonical refinement of Berkholz, Bonsma and Grohe, in O((n + m) log n)
//! time for n nodes and m edges. A queue holds the colours still to refine by, at first
//! every initial colour. Refining by colour r counts, for each node, its neighbours of
//! colour r, and splits every colour whose nodes disagree into one part per count. The
//! largest part keeps the old name, and the other parts take new names and join the queue.
//! Leaving the largest part out of the queue is Hopcroft's trick: each node is in the
//! refining colour O(log n) times. The colours split by one step take their new names in
//! ascending order of old name and then of count, and the largest part with the lowest
//! count keeps the old name, so every choice depends only on names and counts.
//!
//! - C. Berkholz, P. Bonsma and M. Grohe, Tight lower and upper bounds for the complexity
//!   of canonical colour refinement, Theory of Computing Systems 60(4), 2017.

use std::cmp::Reverse;
use std::collections::VecDeque;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::ops::Range;

use crate::{Graph, NodeId};

/// A stable colouring of a [`Graph`], from [`stable_colouring`] or [`refine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StableColouring {
    /// Each node's colour, in `0..count`, indexed by [`NodeId`].
    pub colours: Vec<u32>,
    /// The number of colours.
    pub count: u32,
}

/// Finds the coarsest stable colouring of `graph`.
pub fn stable_colouring(graph: &Graph) -> StableColouring {
    Refinement::new(graph, &vec![0; graph.node_count() as usize]).run()
}

/// Finds the coarsest stable colouring of `graph` in which nodes of different `initial`
/// colours differ, with one initial colour per node.
pub fn refine(graph: &Graph, initial: &[u32]) -> Result<StableColouring, ColourCountError> {
    if initial.len() != graph.node_count() as usize {
        return Err(ColourCountError {
            nodes: graph.node_count(),
            colours: initial.len(),
        });
    }
    Ok(Refinement::new(graph, initial).run())
}

/// The initial colouring does not have one colour per node.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ColourCountError {
    pub nodes: u32,
    pub colours: usize,
}

impl Display for ColourCountError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        let Self { nodes, colours } = self;
        write!(formatter, "the graph has {nodes} nodes but {colours} initial colours")
    }
}

impl Error for ColourCountError {}

/// The partition being refined, and the scratch space of one refining step.
///
/// The nodes of each colour occupy a contiguous range of `order`, and `positions` is its
/// inverse. A colour's name is its index in `classes`.
struct Refinement<'a> {
    graph: &'a Graph,
    order: Vec<NodeId>,
    positions: Vec<u32>,
    colours: Vec<u32>,
    classes: Vec<Range<u32>>,
    pending: VecDeque<u32>,
    /// Per node, its neighbours in the refining colour; zero outside a step.
    counts: Vec<u32>,
    /// Per count, the touched nodes of one colour with that count; zero outside a step.
    per_count: Vec<u32>,
    /// Per colour, its index among the groups of one step; [`NO_GROUP`] outside a step.
    group_index: Vec<u32>,
}

const NO_GROUP: u32 = u32::MAX;

/// A colour that one step splits, with its parts in ascending order of count.
struct Split {
    colour: u32,
    parts: Vec<Range<u32>>,
}

impl<'a> Refinement<'a> {
    /// Starts from `initial`, renamed by the order of its values.
    fn new(graph: &'a Graph, initial: &[u32]) -> Self {
        let mut values = initial.to_vec();
        values.sort_unstable();
        values.dedup();
        let colours: Vec<u32> = initial
            .iter()
            .map(|value| values.binary_search(value).expect("every value is listed") as u32)
            .collect();

        let mut order: Vec<NodeId> = (0..graph.node_count()).map(NodeId::new).collect();
        order.sort_by_key(|node| colours[node.index()]);
        let mut positions = vec![0; order.len()];
        for (position, node) in order.iter().enumerate() {
            positions[node.index()] = position as u32;
        }
        let mut classes: Vec<Range<u32>> = Vec::with_capacity(values.len());
        for (position, node) in order.iter().enumerate() {
            let position = position as u32;
            match classes.get_mut(colours[node.index()] as usize) {
                Some(class) => class.end = position + 1,
                None => classes.push(position..position + 1),
            }
        }

        let most_neighbours = order.iter().map(|&node| graph.neighbours(node).len()).max();
        Self {
            graph,
            order,
            positions,
            colours,
            pending: (0..classes.len() as u32).collect(),
            classes,
            counts: vec![0; graph.node_count() as usize],
            per_count: vec![0; most_neighbours.unwrap_or(0) + 1],
            // A colour has a node, so there are at most as many colours as nodes.
            group_index: vec![NO_GROUP; graph.node_count() as usize],
        }
    }

    fn run(mut self) -> StableColouring {
        while let Some(refiner) = self.pending.pop_front() {
            self.refine_by(refiner);
        }
        StableColouring {
            count: self.classes.len() as u32,
            colours: self.colours,
        }
    }

    /// Splits every colour by the number of neighbours its nodes have in `refiner`.
    fn refine_by(&mut self, refiner: u32) {
        let touched = self.count_neighbours_in(refiner);
        let mut splits: Vec<Split> = self
            .group_by_colour(&touched)
            .into_iter()
            .filter_map(|(colour, nodes)| self.split(colour, nodes))
            .collect();
        for &node in &touched {
            self.counts[node.index()] = 0;
        }
        splits.sort_unstable_by_key(|split| split.colour);
        for split in splits {
            self.name_parts(split);
        }
    }

    /// Sets `counts` for every node with a neighbour in `refiner`, and returns those nodes.
    fn count_neighbours_in(&mut self, refiner: u32) -> Vec<NodeId> {
        let Range { start, end } = self.classes[refiner as usize].clone();
        let mut touched = Vec::new();
        for &member in &self.order[start as usize..end as usize] {
            for &neighbour in self.graph.neighbours(member) {
                let count = &mut self.counts[neighbour.index()];
                if *count == 0 {
                    touched.push(neighbour);
                }
                *count += 1;
            }
        }
        touched
    }

    /// Groups `nodes` by their colour, in order of first appearance.
    fn group_by_colour(&mut self, nodes: &[NodeId]) -> Vec<(u32, Vec<NodeId>)> {
        let mut groups: Vec<(u32, Vec<NodeId>)> = Vec::new();
        for &node in nodes {
            let colour = self.colours[node.index()];
            let group = &mut self.group_index[colour as usize];
            if *group == NO_GROUP {
                *group = groups.len() as u32;
                groups.push((colour, Vec::new()));
            }
            groups[*group as usize].1.push(node);
        }
        for &(colour, _) in &groups {
            self.group_index[colour as usize] = NO_GROUP;
        }
        groups
    }

    /// Orders the nodes of `colour` by count, untouched nodes first, and returns their
    /// parts, or `None` if they all have the same count. `touched` lists the nodes of
    /// `colour` with a nonzero count.
    fn split(&mut self, colour: u32, touched: Vec<NodeId>) -> Option<Split> {
        let class = self.classes[colour as usize].clone();
        let untouched = class.len() as u32 - touched.len() as u32;
        let mut distinct = Vec::new();
        for node in &touched {
            let count = self.counts[node.index()] as usize;
            if self.per_count[count] == 0 {
                distinct.push(count);
            }
            self.per_count[count] += 1;
        }
        if untouched == 0 && distinct.len() == 1 {
            self.per_count[distinct[0]] = 0;
            return None;
        }
        distinct.sort_unstable();

        let mut parts = Vec::with_capacity(distinct.len() + 1);
        let mut next = class.start + untouched;
        if untouched > 0 {
            parts.push(class.start..next);
        }
        // Turns each count's size into the position where its next node goes.
        for &count in &distinct {
            let size = self.per_count[count];
            parts.push(next..next + size);
            self.per_count[count] = next;
            next += size;
        }
        for node in touched {
            let count = self.counts[node.index()] as usize;
            let position = self.per_count[count];
            self.per_count[count] += 1;
            self.move_node(node, position);
        }
        for count in distinct {
            self.per_count[count] = 0;
        }
        Some(Split { colour, parts })
    }

    /// Swaps `node` into `position` of `order`.
    fn move_node(&mut self, node: NodeId, position: u32) {
        let from = self.positions[node.index()];
        let displaced = self.order[position as usize];
        self.order.swap(from as usize, position as usize);
        self.positions[displaced.index()] = from;
        self.positions[node.index()] = position;
    }

    /// Gives the first largest part the split colour's name, and the others new names in
    /// order, queued for refining by.
    fn name_parts(&mut self, Split { colour, parts }: Split) {
        let largest = parts
            .iter()
            .enumerate()
            .min_by_key(|(_, part)| Reverse(part.len()))
            .map(|(index, _)| index)
            .expect("a split has parts");
        for (index, part) in parts.into_iter().enumerate() {
            if index == largest {
                self.classes[colour as usize] = part;
                continue;
            }
            let name = self.classes.len() as u32;
            for &node in &self.order[part.start as usize..part.end as usize] {
                self.colours[node.index()] = name;
            }
            self.classes.push(part);
            self.pending.push_back(name);
        }
    }
}
