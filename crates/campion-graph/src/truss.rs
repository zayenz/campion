//! The k-truss decomposition of the simple graph that [`SimpleGraph`] gives.
//!
//! The support of a pair of adjacent nodes is the number of triangles that hold it. The
//! k-truss of a graph, for k of two or more, is its largest subgraph in which every pair
//! has support at least k − 2 inside the subgraph. The 2-truss is every pair. A pair's
//! truss number is the largest k whose k-truss holds it, so a pair in no triangle has
//! truss number 2.
//!
//! [`truss_decomposition`] gives each input edge its pair's truss number, the order in
//! which the peeling removed the pairs, and the largest truss number:
//!
//! ```
//! use campion_graph::truss::truss_decomposition;
//! use campion_graph::{Graph, SimpleGraph};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 0, a parallel edge and a loop.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0, 1, 3], &[1, 2, 0, 3, 0, 3])?;
//!
//! let truss = truss_decomposition(&SimpleGraph::new(&graph));
//! assert_eq!(truss.truss_numbers, [Some(3), Some(3), Some(3), Some(2), Some(3), None]);
//! assert_eq!(truss.order.len(), 4);
//! assert_eq!(truss.max_truss, 3);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Semantics
//!
//! The decomposition is that of the simple graph, as in NetworkX's `k_truss`. Parallel
//! edges are one pair, and each takes the pair's truss number. A self-loop is no pair
//! and has no truss number. On a [`Digraph`](crate::Digraph), build the view with
//! [`SimpleGraph::underlying`], which forgets each edge's direction, so that opposite
//! edges are one pair too. The truss numbers depend only on which pairs of nodes are
//! joined, so relabelling the nodes or permuting the edges leaves each edge's number
//! unchanged.
//!
//! # Range
//!
//! A pair's support is below the node count, so a truss number fits in a `u32`. The
//! largest truss number is 0 for a graph with no pair.
//!
//! # The algorithm
//!
//! Wang and Cheng's peeling. It finds each pair's support by intersecting the sorted
//! neighbour lists of its ends, then removes the pairs in non-decreasing support with a
//! [`BucketQueue`]. A removed pair's truss number is its support then plus two. Each
//! triangle it closes with two pairs still present loses it, so the support of those two
//! falls by one, but never below the removed pair's support. So truss numbers never fall
//! along the order. Intersecting lists takes O(d(u) + d(v)) time per pair uv, so the
//! whole peeling takes O(Σ d(u)²) time.
//!
//! - J. Wang and J. Cheng, Truss decomposition in massive networks, PVLDB 5(9), 2012,
//!   <https://arxiv.org/abs/1205.6693>.
//!
//! # Checking
//!
//! [`Instance::check_decomposition`] reads the view and shares nothing with the peeling.
//! It proves claimed truss numbers, an order and a largest truss number correct from two
//! conditions:
//!
//! - Each pair of truss number k has support at least k − 2 among the pairs whose truss
//!   numbers are no lower. Then for each k, the pairs numbered k or more form a subgraph
//!   in which every pair has support at least k − 2, which lies inside the k-truss, so no
//!   truss number is too high.
//! - Truss numbers never fall along the order, and each pair has support at most its
//!   truss number minus two among itself and the pairs after it. If some pair's truss
//!   number were too low, the first pair of its true k-truss in the order would have all
//!   the rest of that truss after it, so support at least k − 2, and a truss number of k
//!   or more. The later pair's number could then not be lower. So no truss number is too
//!   low.
//!
//! The checker accepts only orders in which truss numbers never fall, as every order of
//! the peeling is.

use std::cmp::Ordering;

use crate::{BucketQueue, NodeId, SimpleGraph};

mod check;

pub use check::{Instance, Violation};

/// The truss numbers of a graph, from [`truss_decomposition`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrussDecomposition {
    /// Each input edge's truss number, indexed by [`EdgeId`](crate::EdgeId), or `None`
    /// for a self-loop. Parallel edges share their pair's number.
    pub truss_numbers: Vec<Option<u32>>,
    /// Each distinct pair once, as its lower node and its higher node, in the order the
    /// peeling removed them. Truss numbers never fall along it.
    pub order: Vec<[NodeId; 2]>,
    /// The largest truss number, or 0 for a graph with no pair.
    pub max_truss: u32,
}

/// Finds the truss number of every edge of the graph underneath `graph`.
pub fn truss_decomposition(graph: &SimpleGraph) -> TrussDecomposition {
    let mut workspace = TrussWorkspace::new();
    workspace.solve(graph);
    TrussDecomposition {
        truss_numbers: workspace.truss_numbers,
        order: workspace.order,
        max_truss: workspace.max_truss,
    }
}

/// A distinct pair of adjacent nodes, at its lower node's entry for the higher one.
#[derive(Debug, Clone, Copy)]
struct Pair {
    lower: NodeId,
    higher: NodeId,
    /// The position of `higher` among the neighbours of `lower`.
    index_at_lower: u32,
}

/// The buffers of the peeling, kept between solves so that a caller who decomposes many
/// graphs allocates only when a graph is larger than any before.
///
/// After [`solve`](Self::solve), the read methods answer for that solve until the next
/// one. Before the first solve it reads as a graph with no edges.
///
/// ```
/// use campion_graph::truss::TrussWorkspace;
/// use campion_graph::{Graph, SimpleGraph};
///
/// let square_with_diagonal = Graph::from_edges(4, &[0, 1, 2, 3, 0], &[1, 2, 3, 0, 2])?;
/// let mut workspace = TrussWorkspace::new();
/// workspace.solve(&SimpleGraph::new(&square_with_diagonal));
///
/// assert_eq!(workspace.truss_numbers(), [Some(3); 5]);
/// assert_eq!(workspace.max_truss(), 3);
/// # Ok::<(), campion_graph::GraphError>(())
/// ```
#[derive(Debug, Clone)]
pub struct TrussWorkspace {
    truss_numbers: Vec<Option<u32>>,
    order: Vec<[NodeId; 2]>,
    max_truss: u32,
    /// The neighbour entries of node `v` start at `entry_offsets[v]`, in the order of
    /// [`SimpleGraph::neighbours`].
    entry_offsets: Vec<u32>,
    /// The pair of each neighbour entry, so each pair is at two entries, one per end.
    entry_pairs: Vec<u32>,
    pairs: Vec<Pair>,
    pair_truss_numbers: Vec<u32>,
    /// The pairs not yet removed, at their support among each other.
    queue: BucketQueue,
}

impl Default for TrussWorkspace {
    fn default() -> Self {
        Self::new()
    }
}

impl TrussWorkspace {
    /// Returns a workspace with no buffers yet.
    pub fn new() -> Self {
        Self {
            truss_numbers: Vec::new(),
            order: Vec::new(),
            max_truss: 0,
            entry_offsets: Vec::new(),
            entry_pairs: Vec::new(),
            pairs: Vec::new(),
            pair_truss_numbers: Vec::new(),
            queue: BucketQueue::new(0, 0),
        }
    }

    /// Decomposes `graph`, replacing the last solve's results.
    pub fn solve(&mut self, graph: &SimpleGraph) {
        self.index_pairs(graph);
        self.queue_supports(graph);
        self.peel(graph);
        self.number_input_edges(graph);
    }

    /// Returns each input edge's truss number in the last solve, indexed by
    /// [`EdgeId`](crate::EdgeId), or `None` for a self-loop.
    pub fn truss_numbers(&self) -> &[Option<u32>] {
        &self.truss_numbers
    }

    /// Returns each distinct pair once, lower node first, in the order the last solve
    /// removed them.
    pub fn order(&self) -> &[[NodeId; 2]] {
        &self.order
    }

    /// Returns the largest truss number in the last solve, or 0 if it had no pair.
    pub fn max_truss(&self) -> u32 {
        self.max_truss
    }

    /// Numbers the distinct pairs by their lower node, then their higher node, and
    /// records the pair of each neighbour entry.
    fn index_pairs(&mut self, graph: &SimpleGraph) {
        self.entry_offsets.clear();
        let mut offset = 0;
        for node in nodes(graph) {
            self.entry_offsets.push(offset);
            offset += graph.degree(node);
        }
        self.entry_pairs.clear();
        self.entry_pairs.resize(offset as usize, 0);
        self.pairs.clear();
        for lower in nodes(graph) {
            for (index_at_lower, &higher) in graph.neighbours(lower).iter().enumerate() {
                if higher < lower {
                    continue;
                }
                let pair = self.pairs.len() as u32;
                let index_at_higher = graph
                    .neighbours(higher)
                    .binary_search(&lower)
                    .expect("a neighbour's neighbours hold the node");
                self.entry_pairs[self.entry_offsets[lower.index()] as usize + index_at_lower] = pair;
                self.entry_pairs[self.entry_offsets[higher.index()] as usize + index_at_higher] = pair;
                self.pairs.push(Pair {
                    lower,
                    higher,
                    index_at_lower: index_at_lower as u32,
                });
            }
        }
    }

    /// Queues every pair at its support, the number of common neighbours of its ends.
    fn queue_supports(&mut self, graph: &SimpleGraph) {
        let support = |pair: &Pair| {
            let mut count = 0;
            for_each_common(graph.neighbours(pair.lower), graph.neighbours(pair.higher), |_, _| {
                count += 1;
            });
            count
        };
        // A pair's ends have no more common neighbours than either has other neighbours.
        let max_support = nodes(graph)
            .map(|node| graph.degree(node))
            .max()
            .unwrap_or(0)
            .saturating_sub(1);
        self.queue.reset(self.pairs.len() as u32, max_support);
        for (id, pair) in self.pairs.iter().enumerate() {
            self.queue.push(id as u32, support(pair));
        }
    }

    /// Removes the pairs in non-decreasing support, numbering each as it goes.
    fn peel(&mut self, graph: &SimpleGraph) {
        let Self {
            order,
            max_truss,
            entry_offsets,
            entry_pairs,
            pairs,
            pair_truss_numbers,
            queue,
            ..
        } = self;
        order.clear();
        order.reserve(pairs.len());
        pair_truss_numbers.clear();
        pair_truss_numbers.resize(pairs.len(), 0);
        *max_truss = 0;
        let entries_of = |node: NodeId| &entry_pairs[entry_offsets[node.index()] as usize..];
        while let Some((pair, support)) = queue.pop_min() {
            // No support falls below that of a pair already removed, so truss numbers
            // never fall along the order.
            let truss_number = support + 2;
            let Pair { lower, higher, .. } = pairs[pair as usize];
            pair_truss_numbers[pair as usize] = truss_number;
            order.push([lower, higher]);
            *max_truss = truss_number;
            let (lower_entries, higher_entries) = (entries_of(lower), entries_of(higher));
            for_each_common(
                graph.neighbours(lower),
                graph.neighbours(higher),
                |at_lower, at_higher| {
                    let sides = [lower_entries[at_lower], higher_entries[at_higher]];
                    // A triangle already lost a side when one of these left, and its other
                    // side lost its support then.
                    if sides.iter().all(|&side| queue.priority(side).is_some()) {
                        for side in sides {
                            lower_support(queue, side, support);
                        }
                    }
                },
            );
        }
    }

    /// Gives each input edge its pair's truss number, and a self-loop none.
    fn number_input_edges(&mut self, graph: &SimpleGraph) {
        self.truss_numbers.clear();
        self.truss_numbers.resize(graph.input_edge_count() as usize, None);
        for (pair, &truss_number) in self.pairs.iter().zip(&self.pair_truss_numbers) {
            for edge in graph.parallel_edges(pair.lower, pair.index_at_lower as usize) {
                self.truss_numbers[edge.index()] = Some(truss_number);
            }
        }
    }
}

/// Lowers the support of the queued `pair` by one, unless it is no more than `floor`, the
/// support of the pair being removed.
fn lower_support(queue: &mut BucketQueue, pair: u32, floor: u32) {
    let support = queue.priority(pair).expect("the pair is queued");
    if support > floor {
        queue.set_priority(pair, support - 1);
    }
}

fn nodes(graph: &SimpleGraph) -> impl Iterator<Item = NodeId> {
    (0..graph.node_count()).map(NodeId::new)
}

/// Calls `found` with the positions in `first` and in `second` of each node both
/// ascending lists hold, in ascending order of the node.
fn for_each_common(first: &[NodeId], second: &[NodeId], mut found: impl FnMut(usize, usize)) {
    let (mut i, mut j) = (0, 0);
    while i < first.len() && j < second.len() {
        match first[i].cmp(&second[j]) {
            Ordering::Less => i += 1,
            Ordering::Greater => j += 1,
            Ordering::Equal => {
                found(i, j);
                i += 1;
                j += 1;
            }
        }
    }
}
