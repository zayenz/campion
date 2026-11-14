//! Reductions for maximum independent set and minimum vertex cover: rules that decide
//! some nodes of an optimum in polynomial time and leave the rest, the kernel, to an exact
//! search.
//!
//! A [`Reduction`] splits the nodes of a graph three ways: nodes fixed into the
//! independent set, nodes fixed into the vertex cover, and nodes that remain open. Adding
//! a maximum independent set of the subgraph that the open nodes induce to the fixed
//! independent nodes gives a maximum independent set of the whole graph, and the nodes
//! outside it are a minimum vertex cover.
//!
//! ```
//! use campion_clique::kernel::reduce;
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2, and a separate cycle 4 to 8.
//! let graph = Graph::from_edges(9, &[0, 1, 2, 2, 4, 5, 6, 7, 8], &[1, 2, 0, 3, 5, 6, 7, 8, 4])?;
//! let nodes = |ids: &[u32]| ids.iter().copied().map(NodeId::new).collect::<Vec<_>>();
//!
//! let reduction = reduce(&graph);
//!
//! assert_eq!(reduction.independent, nodes(&[0, 3]));
//! assert_eq!(reduction.cover, nodes(&[1, 2]));
//! assert_eq!(reduction.remaining, nodes(&[4, 5, 6, 7, 8]));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Self-loops and parallel edges are inert, as in the [model](crate::model). Each rule
//! looks only at the open nodes and the edges between them, which is sound because every
//! neighbour of a fixed independent node is fixed into the cover.
//!
//! # Degree rules
//!
//! A node whose open neighbours form a clique with it, a simplicial node, belongs to
//! some maximum independent set: any such set holds at most one node of that clique, and
//! swapping it for the simplicial node keeps the set independent. The rules apply this to
//! nodes of at most two open neighbours:
//!
//! - **Degree 0.** The node is fixed into the independent set.
//! - **Degree 1.** The node is fixed into the independent set and its neighbour into the
//!   cover.
//! - **Degree 2, adjacent neighbours.** The node and its neighbours form a triangle. The
//!   node is fixed into the independent set and both neighbours into the cover.
//!
//! [`reduce_degrees`] applies them until none applies. A degree-2 node with neighbours
//! that are not adjacent stays open: folding it would add a node, and its lift differs.
//!
//! # The Nemhauser-Trotter kernel
//!
//! The linear relaxation of vertex cover gives each open node a value x between 0 and 1,
//! with x(u) + x(v) at least 1 on every edge. It has an optimum of values 0, 1/2 and 1,
//! and by Nemhauser and Trotter's persistency theorem some minimum vertex cover holds
//! every node of value 1 and no node of value 0.
//!
//! [`nemhauser_trotter`] finds such an optimum through the bipartite double cover, which
//! has a left and a right copy of each open node and joins the left copy of each end of
//! an edge to the right copy of the other. Half the size of a minimum vertex cover of the
//! double cover is the relaxation's optimum, so the number of copies of a node in that
//! cover is twice its value. The cover is the König cover of the maximum matching of
//! [`maximum_bipartite_matching`].
//!
//! - A node with neither copy in the cover, value 0, is fixed into the independent set.
//! - A node with both copies in the cover, value 1, is fixed into the cover.
//! - A node with one copy in the cover, value 1/2, stays open.
//!
//! An odd cycle, for instance, keeps every node at 1/2.
//!
//! [`reduce`] runs the degree rules and the kernel in turn until a round of the kernel
//! fixes nothing.
//!
//! The double cover has twice the open nodes and edges, so the kernel panics on a graph
//! whose double cover a [`Graph`] cannot hold, of 2³¹ nodes or 2³⁰ edges and more.
//!
//! # Sources
//!
//! - G. L. Nemhauser and L. E. Trotter, Vertex packings: structural properties and
//!   algorithms, Mathematical Programming 8, 1975.
//! - T. Akiba and Y. Iwata, Branch-and-reduce exponential/FPT algorithms in practice: a
//!   case study of vertex cover, Theoretical Computer Science 609, 2016. Section 3 gives
//!   the degree rules and the LP kernel by bipartite matching.

use campion_graph::matching::maximum_bipartite_matching;
use campion_graph::{Graph, NodeId, Sides, SimpleGraph};

/// The nodes of a graph split by a reduction, each list in ascending order.
///
/// Every neighbour of an `independent` node is in `cover`, and `independent` together
/// with any maximum independent set of the subgraph induced by `remaining` is a maximum
/// independent set of the graph.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reduction {
    /// The nodes fixed into the independent set.
    pub independent: Vec<NodeId>,
    /// The nodes fixed into the vertex cover.
    pub cover: Vec<NodeId>,
    /// The nodes left open, which induce the kernel.
    pub remaining: Vec<NodeId>,
}

/// Applies the degree rules to `graph` until none applies.
pub fn reduce_degrees(graph: &Graph) -> Reduction {
    let mut residual = Residual::new(graph);
    residual.apply_degree_rules();
    residual.into_reduction()
}

/// Applies one pass of the Nemhauser-Trotter kernel to `graph`.
pub fn nemhauser_trotter(graph: &Graph) -> Reduction {
    let mut residual = Residual::new(graph);
    residual.apply_nemhauser_trotter();
    residual.into_reduction()
}

/// Applies the degree rules and the Nemhauser-Trotter kernel to `graph` in turn, until a
/// round fixes nothing.
pub fn reduce(graph: &Graph) -> Reduction {
    let mut residual = Residual::new(graph);
    residual.apply_degree_rules();
    // The degree rules find nothing new unless the kernel has fixed a node since.
    while residual.apply_nemhauser_trotter() {
        residual.apply_degree_rules();
    }
    residual.into_reduction()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fate {
    Open,
    Independent,
    Cover,
}

/// A graph whose nodes are being fixed by the rules. The open nodes induce the residual
/// graph that the rules look at.
struct Residual {
    graph: SimpleGraph,
    fates: Vec<Fate>,
    /// Per node, its number of open neighbours. [`fix`](Self::fix) keeps it current for
    /// every node, open or not.
    open_degrees: Vec<u32>,
}

impl Residual {
    fn new(graph: &Graph) -> Self {
        let graph = SimpleGraph::new(graph);
        let node_count = graph.node_count();
        let open_degrees = (0..node_count).map(|node| graph.degree(NodeId::new(node))).collect();
        Self {
            graph,
            fates: vec![Fate::Open; node_count as usize],
            open_degrees,
        }
    }

    /// Applies the degree rules until none applies, taking open nodes in ascending order
    /// and then those whose degree has fallen.
    fn apply_degree_rules(&mut self) {
        let has_low_degree = |residual: &Self, node: NodeId| residual.open_degrees[node.index()] <= 2;
        // Open degrees only fall, so a node that the rules pass over needs another look
        // only once its degree falls.
        let mut pending: Vec<NodeId> = self
            .open_nodes()
            .into_iter()
            .filter(|&node| has_low_degree(self, node))
            .rev()
            .collect();
        while let Some(node) = pending.pop() {
            if !self.is_open(node) {
                continue;
            }
            let Some(neighbours) = self.simplicial_neighbours(node) else {
                continue;
            };
            self.fix(node, Fate::Independent);
            for &neighbour in &neighbours {
                self.fix(neighbour, Fate::Cover);
            }
            for &neighbour in &neighbours {
                pending.extend(
                    self.open_neighbours(neighbour)
                        .filter(|&other| has_low_degree(self, other)),
                );
            }
        }
    }

    /// Fixes the open nodes that the Nemhauser-Trotter optimum sets to 0 or 1. Returns
    /// whether it fixed any.
    fn apply_nemhauser_trotter(&mut self) -> bool {
        let open = self.open_nodes();
        let doubled_values = self.doubled_relaxation(&open);
        let mut has_fixed = false;
        for (&node, &doubled) in open.iter().zip(&doubled_values) {
            match doubled {
                0 => self.fix(node, Fate::Independent),
                2 => self.fix(node, Fate::Cover),
                _ => continue,
            }
            has_fixed = true;
        }
        has_fixed
    }

    /// Returns, for each node of `open`, twice its value in a half-integral optimum of
    /// the vertex cover relaxation on the residual graph: the number of its copies in a
    /// minimum vertex cover of the bipartite double cover.
    fn doubled_relaxation(&self, open: &[NodeId]) -> Vec<u8> {
        let count = u32::try_from(open.len()).expect("a graph has at most u32::MAX nodes");
        let mut positions = vec![u32::MAX; self.fates.len()];
        for (position, &node) in (0..).zip(open) {
            positions[node.index()] = position;
        }
        // The left copy of open node i is node i of the double cover, the right copy node
        // count + i. Each edge appears from both its ends, so both its arcs are added.
        let (mut sources, mut targets) = (Vec::new(), Vec::new());
        for (left, &node) in (0..).zip(open) {
            for neighbour in self.open_neighbours(node) {
                sources.push(left);
                targets.push(count + positions[neighbour.index()]);
            }
        }
        let node_count = count.checked_mul(2).expect("the double cover has fewer than 2³² nodes");
        let double_cover =
            Graph::from_edges(node_count, &sources, &targets).expect("the double cover fits within a Graph's limits");
        let is_right = (0..node_count).map(|node| node >= count).collect();
        let sides = Sides::new(&double_cover, is_right).expect("every edge joins a left copy to a right copy");
        let matching =
            maximum_bipartite_matching(&double_cover, &sides).expect("the sides were checked against the double cover");

        let mut doubled_values = vec![0; open.len()];
        for copy in matching.cover {
            doubled_values[copy.index() % open.len()] += 1;
        }
        doubled_values
    }

    /// Returns the open neighbours of `node` if they number at most two and form a clique
    /// with it.
    fn simplicial_neighbours(&self, node: NodeId) -> Option<Vec<NodeId>> {
        if self.open_degrees[node.index()] > 2 {
            return None;
        }
        let neighbours: Vec<NodeId> = self.open_neighbours(node).collect();
        match neighbours[..] {
            [first, second] if !self.is_adjacent(first, second) => None,
            _ => Some(neighbours),
        }
    }

    /// Sets the fate of the open node `node`, which leaves the residual graph.
    fn fix(&mut self, node: NodeId, fate: Fate) {
        debug_assert!(self.is_open(node), "node {} is fixed twice", node.index());
        self.fates[node.index()] = fate;
        for &neighbour in self.graph.neighbours(node) {
            self.open_degrees[neighbour.index()] -= 1;
        }
    }

    fn is_open(&self, node: NodeId) -> bool {
        self.fates[node.index()] == Fate::Open
    }

    fn is_adjacent(&self, first: NodeId, second: NodeId) -> bool {
        self.graph.neighbours(first).binary_search(&second).is_ok()
    }

    fn open_nodes(&self) -> Vec<NodeId> {
        (0..self.graph.node_count())
            .map(NodeId::new)
            .filter(|&node| self.is_open(node))
            .collect()
    }

    fn open_neighbours(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        self.graph
            .neighbours(node)
            .iter()
            .copied()
            .filter(|&neighbour| self.is_open(neighbour))
    }

    fn into_reduction(self) -> Reduction {
        let mut reduction = Reduction {
            independent: Vec::new(),
            cover: Vec::new(),
            remaining: Vec::new(),
        };
        for (node, fate) in (0..).map(NodeId::new).zip(self.fates) {
            match fate {
                Fate::Open => reduction.remaining.push(node),
                Fate::Independent => reduction.independent.push(node),
                Fate::Cover => reduction.cover.push(node),
            }
        }
        reduction
    }
}
