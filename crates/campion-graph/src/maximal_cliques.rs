//! Every maximal clique of a [`Graph`], each handed to a callback as it is found.
//!
//! A clique is a set of nodes, each adjacent to all the others, and it is maximal when
//! no other node is adjacent to all of its nodes. [`enumerate`] calls `visit` once for
//! each maximal clique, with its nodes in ascending order. It never holds the list of
//! cliques, so its memory does not grow with their number, and `visit` returns
//! [`ControlFlow::Break`] to end the enumeration at once:
//!
//! ```
//! use std::ops::ControlFlow;
//!
//! use campion_graph::maximal_cliques;
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 0, and an isolated node 4.
//! let graph = Graph::from_edges(5, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
//!
//! let mut cliques = Vec::new();
//! let flow = maximal_cliques::enumerate(&graph, |clique| {
//!     cliques.push(clique.to_vec());
//!     ControlFlow::Continue(())
//! });
//! cliques.sort();
//!
//! assert_eq!(flow, ControlFlow::Continue(()));
//! let ids = |nodes: &[u32]| nodes.iter().copied().map(NodeId::new).collect::<Vec<_>>();
//! assert_eq!(cliques, [ids(&[0, 1, 2]), ids(&[0, 3]), ids(&[4])]);
//!
//! // Stopping at the first clique ends the enumeration there.
//! let mut seen = 0;
//! let flow = maximal_cliques::enumerate(&graph, |_| {
//!     seen += 1;
//!     ControlFlow::Break(())
//! });
//! assert_eq!((flow, seen), (ControlFlow::Break(()), 1));
//! # Ok::<(), campion_graph::GraphError>(())
//! ```
//!
//! # Semantics
//!
//! Cliques are those of the simple graph that [`SimpleGraph`] gives, so self-loops and
//! parallel edges change nothing, and neither does the order of the input edges. An
//! isolated node is a maximal clique of its own. A graph with no nodes has no maximal
//! clique, as in NetworkX's `find_cliques`. The order in which the cliques arrive
//! depends on the algorithm and is not part of the contract.
//!
//! # The algorithm
//!
//! Bron and Kerbosch's backtracking with Tomita, Tanaka and Takahashi's pivot, started
//! from each node in a degeneracy order, as Eppstein, Löffler and Strash describe. The
//! search grows a clique `R` with candidates `P`, the nodes adjacent to all of `R` that
//! may still join it, and excluded nodes `X`, those adjacent to all of `R` whose cliques
//! with `R` were already reported. `R` is maximal when `P` and `X` are both empty. The
//! pivot is a node of `P ∪ X` with the most neighbours in `P`, and only the candidates
//! that are not its neighbours open a branch, since any maximal clique holds the pivot
//! or one of its non-neighbours. Each node `v` of the degeneracy order starts a search
//! with `R = {v}`, `P` its later neighbours and `X` its earlier ones, so each maximal
//! clique is found from its earliest node only, and exactly once.
//!
//! With degeneracy `d`, it takes O(d·n·3^(d/3)) time for n nodes, up to a logarithmic
//! factor of the adjacency tests, which search sorted neighbour lists. Every set the
//! search holds is within the neighbours of the node that started it, and the recursion
//! is no deeper than the largest clique, so its memory is O(n + m) for the graph and
//! O(d·Δ) for the search, Δ the largest degree.
//!
//! - C. Bron and J. Kerbosch, Algorithm 457: finding all cliques of an undirected graph,
//!   Communications of the ACM 16(9), 1973.
//! - E. Tomita, A. Tanaka and H. Takahashi, The worst-case time complexity for generating
//!   all maximal cliques and computational experiments, Theoretical Computer Science
//!   363(1), 2006.
//! - D. Eppstein, M. Löffler and D. Strash, Listing all maximal cliques in sparse graphs
//!   in near-optimal time, ISAAC 2010,
//!   [arXiv:1006.5440](https://arxiv.org/abs/1006.5440); and D. Eppstein and D. Strash,
//!   Listing all maximal cliques in large sparse real-world graphs, SEA 2011,
//!   [arXiv:1103.0318](https://arxiv.org/abs/1103.0318).

use std::ops::ControlFlow;

use crate::degeneracy::core_decomposition;
use crate::{Graph, NodeId, SimpleGraph};

/// Calls `visit` once for each maximal clique of `graph`, with its nodes in ascending
/// order, until `visit` returns [`ControlFlow::Break`].
///
/// Returns [`ControlFlow::Break`] if `visit` did, which ends the enumeration at once,
/// and [`ControlFlow::Continue`] once every maximal clique has been visited.
pub fn enumerate(graph: &Graph, visit: impl FnMut(&[NodeId]) -> ControlFlow<()>) -> ControlFlow<()> {
    let order = core_decomposition(graph).order;
    let mut position = vec![0; order.len()];
    for (index, node) in order.iter().enumerate() {
        position[node.index()] = index;
    }

    let simple = SimpleGraph::new(graph);
    let mut search = Search {
        graph: &simple,
        clique: Vec::new(),
        sorted_clique: Vec::new(),
        visit,
    };
    for &node in &order {
        let (later, earlier): (Vec<NodeId>, Vec<NodeId>) = simple
            .neighbours(node)
            .iter()
            .partition(|neighbour| position[neighbour.index()] > position[node.index()]);
        search.clique.push(node);
        search.extend(later, earlier)?;
        search.clique.pop();
    }
    ControlFlow::Continue(())
}

/// The state of the backtracking: the clique it grows and the callback it reports to.
struct Search<'a, F> {
    graph: &'a SimpleGraph,
    /// The clique `R`, in the order its nodes joined it.
    clique: Vec<NodeId>,
    /// A buffer for `clique` in ascending order, which `visit` receives.
    sorted_clique: Vec<NodeId>,
    visit: F,
}

impl<F: FnMut(&[NodeId]) -> ControlFlow<()>> Search<'_, F> {
    /// Reports every maximal clique that extends `clique` by candidates and holds no
    /// excluded node. Both sets are in ascending order and adjacent to all of `clique`.
    fn extend(&mut self, mut candidates: Vec<NodeId>, mut excluded: Vec<NodeId>) -> ControlFlow<()> {
        if candidates.is_empty() {
            return if excluded.is_empty() {
                self.report()
            } else {
                ControlFlow::Continue(())
            };
        }
        let pivot = self.pivot(&candidates, &excluded);
        let branches: Vec<NodeId> = candidates
            .iter()
            .copied()
            .filter(|&node| !self.is_adjacent(pivot, node))
            .collect();
        for node in branches {
            self.clique.push(node);
            let flow = self.extend(
                self.neighbours_among(node, &candidates),
                self.neighbours_among(node, &excluded),
            );
            self.clique.pop();
            flow?;
            let index = candidates.binary_search(&node).expect("a branch is a candidate");
            candidates.remove(index);
            let index = excluded.binary_search(&node).expect_err("a candidate is not excluded");
            excluded.insert(index, node);
        }
        ControlFlow::Continue(())
    }

    /// Returns a node of `candidates` or `excluded` with the most neighbours among the
    /// candidates, which are not empty.
    fn pivot(&self, candidates: &[NodeId], excluded: &[NodeId]) -> NodeId {
        let candidate_neighbours = |node: NodeId| {
            candidates
                .iter()
                .filter(|&&other| self.is_adjacent(node, other))
                .count()
        };
        candidates
            .iter()
            .chain(excluded)
            .copied()
            .max_by_key(|&node| candidate_neighbours(node))
            .expect("the candidates are not empty")
    }

    /// Returns the nodes of `set` adjacent to `node`, in the order of `set`.
    fn neighbours_among(&self, node: NodeId, set: &[NodeId]) -> Vec<NodeId> {
        set.iter()
            .copied()
            .filter(|&other| self.is_adjacent(node, other))
            .collect()
    }

    fn is_adjacent(&self, first: NodeId, second: NodeId) -> bool {
        self.graph.neighbours(first).binary_search(&second).is_ok()
    }

    fn report(&mut self) -> ControlFlow<()> {
        self.sorted_clique.clone_from(&self.clique);
        self.sorted_clique.sort_unstable();
        (self.visit)(&self.sorted_clique)
    }
}
