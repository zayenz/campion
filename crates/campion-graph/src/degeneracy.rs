//! The k-core decomposition and a degeneracy order of a [`Graph`].
//!
//! The k-core of a graph is its largest subgraph in which every node has at least k
//! neighbours. A node's core number is the largest k whose k-core holds it, and the
//! graph's degeneracy is the largest core number, or zero for a graph with no nodes. A
//! degeneracy order lists the nodes so that each has at most that many neighbours after
//! it, and no order does better.
//!
//! [`core_decomposition`] returns all three: each node's core number, the order in which
//! peeling removes the nodes, and the degeneracy. The nodes of the k-core, for k the
//! degeneracy, end the order, and [`CoreDecomposition::core`] returns them:
//!
//! ```
//! use campion_graph::degeneracy::core_decomposition;
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle with a pendant node 3 on node 0.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//!
//! let cores = core_decomposition(&graph);
//! assert_eq!(cores.core_numbers, [2, 2, 2, 1]);
//! assert_eq!(cores.degeneracy, 2);
//! assert_eq!(cores.order[0], NodeId::new(3));
//! assert_eq!(cores.core().len(), 3);
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Degree
//!
//! A node's degree here counts its distinct neighbours other than itself. Parallel edges
//! and self-loops add nothing, so the results are those of the simple graph underneath,
//! and match libraries that see only simple graphs. Every result depends only on which
//! pairs of nodes are joined, so permuting the input edges changes nothing.
//!
//! # The algorithm
//!
//! Batagelj and Zaveršnik's peeling, in O(n + m) time for n nodes and m edges. A
//! [`BucketQueue`] holds each node at its degree among the nodes
//! not yet removed, and the peeling removes a node of least degree, whose core number
//! is that degree. Each of its neighbours above that degree moves down by one, and none
//! moves below it, so the core numbers never fall along the order. Of nodes with equal
//! degree, the one that reached it last goes first.
//!
//! - V. Batagelj and M. Zaveršnik, An O(m) algorithm for cores decomposition of
//!   networks, arXiv:cs/0310049, 2003.
//!
//! # Checking
//!
//! [`Instance::check_decomposition`] reads the graph and shares nothing with the
//! peeling. It proves claimed core numbers, an order and a degeneracy correct in
//! O(n + m), from two conditions:
//!
//! - Each node has at least as many neighbours with a core number no lower than its own
//!   as its core number. Then the nodes with core numbers of k or more form a subgraph
//!   of minimum degree k, so no core number is too high. The nodes with the largest core
//!   number are the k-core, which proves the degeneracy at least k.
//! - Core numbers never fall along the order, and each node has at most its core number
//!   of neighbours after it. If some node's core number were too low, the first node of
//!   its true core in the order would have all the rest of that core after it, so its
//!   own core number would be at least as large, and so would the later node's. So no
//!   core number is too low, and the order proves the degeneracy at most the largest.
//!
//! The checker accepts only orders in which core numbers never fall, as every order of
//! the peeling is, and refuses other degeneracy orders.

use crate::{BucketQueue, Graph, NodeId};

mod check;

pub use check::{Instance, Violation};

/// The core numbers and a degeneracy order of a [`Graph`], from [`core_decomposition`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreDecomposition {
    /// Each node's core number, indexed by [`NodeId`].
    pub core_numbers: Vec<u32>,
    /// Every node once, in the order the peeling removed them. Core numbers never fall
    /// along it, and each node has at most `degeneracy` neighbours after it.
    pub order: Vec<NodeId>,
    /// The largest core number, or zero for a graph with no nodes.
    pub degeneracy: u32,
}

impl CoreDecomposition {
    /// Returns the nodes of the k-core, for k the degeneracy, which end the order. Each
    /// has at least k neighbours among them. A graph with no nodes has none.
    pub fn core(&self) -> &[NodeId] {
        let size = self
            .core_numbers
            .iter()
            .filter(|&&core_number| core_number == self.degeneracy)
            .count();
        &self.order[self.order.len() - size..]
    }
}

/// Finds the core number of every node of `graph` and a degeneracy order, counting
/// [degree](self#degree) in the simple graph.
pub fn core_decomposition(graph: &Graph) -> CoreDecomposition {
    let nodes = (0..graph.node_count()).map(NodeId::new);
    let degrees: Vec<u32> = nodes.clone().map(|node| simple_degree(graph, node)).collect();
    let mut queue = BucketQueue::new(graph.node_count(), degrees.iter().copied().max().unwrap_or(0));
    for (node, &degree) in nodes.zip(&degrees) {
        queue.push(node.index() as u32, degree);
    }

    let mut core_numbers = vec![0; graph.node_count() as usize];
    let mut order = Vec::with_capacity(graph.node_count() as usize);
    let mut degeneracy = 0;
    while let Some((item, core_number)) = queue.pop_min() {
        let node = NodeId::new(item);
        core_numbers[node.index()] = core_number;
        order.push(node);
        degeneracy = core_number;
        for neighbour in simple_neighbours(graph, node) {
            let item = neighbour.index() as u32;
            if let Some(degree) = queue.priority(item).filter(|&degree| degree > core_number) {
                queue.set_priority(item, degree - 1);
            }
        }
    }
    CoreDecomposition {
        core_numbers,
        order,
        degeneracy,
    }
}

/// Returns the distinct neighbours of `node` other than itself, in ascending order.
fn simple_neighbours(graph: &Graph, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
    graph
        .neighbours(node)
        .chunk_by(|first, second| first == second)
        .map(|run| run[0])
        .filter(move |&neighbour| neighbour != node)
}

fn simple_degree(graph: &Graph, node: NodeId) -> u32 {
    simple_neighbours(graph, node).count() as u32
}
