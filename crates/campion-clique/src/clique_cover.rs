//! Upper bounds on the size of an independent set, with cliques that cover every node
//! twice as their proof.
//!
//! An independent set holds at most one node of a clique. So if a list of cliques holds
//! every node at least twice, an independent set I meets the list at least 2|I| times and
//! at most once per clique, and has at most half as many nodes as the list has cliques.
//! The bound is the sum of that half, rounded down, over the list's groups: the sets of
//! nodes that cliques sharing nodes join together. The groups split the graph, so a set
//! independent in the graph is independent within each group, and each group bounds its
//! part of the set. The nodes outside an independent set are a vertex cover, so the same
//! list proves that a vertex cover of a graph of n nodes has at least n minus the bound.
//!
//! [`DoubleCliqueCover::check`] confirms such a list from the graph alone and returns the
//! bound it proves:
//!
//! ```
//! use campion_clique::clique_cover::DoubleCliqueCover;
//! use campion_graph::{Graph, NodeId};
//!
//! // A cycle 0 to 4, covered twice by its five edges, and node 5 by itself twice.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
//! let nodes = |ids: &[u32]| ids.iter().copied().map(NodeId::new).collect::<Vec<_>>();
//! let cover = DoubleCliqueCover {
//!     cliques: [[0, 1], [1, 2], [2, 3], [3, 4], [4, 0]]
//!         .iter()
//!         .map(|clique| nodes(clique))
//!         .chain([nodes(&[5]), nodes(&[5])])
//!         .collect(),
//! };
//!
//! // Two nodes of the cycle, and node 5.
//! assert_eq!(cover.check(&graph), Ok(3));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The bound of the solvers
//!
//! When a limit stops [`independent_set::solve`](crate::independent_set::solve) or
//! [`vertex_cover::solve`](crate::vertex_cover::solve), the solver proves its bound on
//! the input graph with the tighter of two covers in each connected component:
//!
//! - **The Nemhauser-Trotter relaxation.** A maximum matching of the bipartite double cover,
//!   which has a left and a right copy of each node, is twice a maximum fractional
//!   matching, and its size is twice the optimum of the linear relaxation of vertex cover.
//!   Each edge of the matching, between the left copy of u and the right copy of v, gives
//!   the clique u, v, and each unmatched copy of a node the node alone. Every node has two
//!   copies, so it is covered twice. Within a group, which is a matched path or cycle,
//!   this is the relaxation's bound, rounded down.
//! - **A clique partition.** Each node joins the first clique of the nodes before it to
//!   whose members it is adjacent, or starts a new one, and each clique is listed twice. A
//!   dense component splits into few cliques, where the relaxation gives each node 1/2.
//!
//! The kernel's reductions can prove a tighter bound, but on a graph of its own, which a
//! reader of the input cannot check, so the solvers report this one.
//!
//! # The greedy cover
//!
//! [`branch_and_reduce::solve`](crate::branch_and_reduce::solve) also builds one cover
//! from larger cliques that overlap. On a sparse graph it is often tighter than both
//! covers above, and it costs more to build:
//!
//! 1. The candidates are maximal cliques. Each edge that no candidate so far holds starts
//!    one, which grows by the common neighbour adjacent to most of the other common
//!    neighbours. An isolated node is a candidate alone.
//! 2. Each step chooses the candidate with most nodes that are in fewer than two chosen
//!    cliques. A candidate can be chosen twice, but ties go to the one chosen least often.
//! 3. A chosen clique goes if all its nodes are in at least three.
//!
//! The line graph of a cubic graph shows the gain. Each of its nodes is in two triangles,
//! one per end of the edge it stands for, so the triangles are a double cover by two
//! thirds as many cliques as nodes, and the bound is a third of the nodes where the
//! relaxation gives half.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Bound, SolutionChecker};
use campion_graph::{Components, Graph, NodeId, SimpleGraph};

use crate::kernel::match_double_cover;
use crate::model::{Instance, Problem, Violation};

mod greedy;

pub(crate) use greedy::greedy_cover;

/// A list of cliques that holds every node of a graph at least twice, which proves an
/// upper bound on the size of its independent sets, as the [module](self) describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DoubleCliqueCover {
    /// The cliques, each a list of distinct nodes in any order.
    pub cliques: Vec<Vec<NodeId>>,
}

impl DoubleCliqueCover {
    /// Confirms that every list of [`cliques`](Self::cliques) is a clique of `graph` and
    /// that they hold every node at least twice, and returns the upper bound they prove on
    /// the size of an independent set of `graph`. The first violation found is returned
    /// otherwise: a list that is not a clique, in the order given, before an undercovered
    /// node, by ascending id.
    pub fn check(&self, graph: &Graph) -> Result<u32, CoverViolation> {
        let clique_problem = Instance::new(graph, Problem::MaxClique);
        for (index, clique) in self.cliques.iter().enumerate() {
            clique_problem
                .recompute_cost(clique)
                .map_err(|violation| CoverViolation::NotClique { index, violation })?;
        }
        let mut coverage = vec![0_u32; graph.node_count() as usize];
        for &node in self.cliques.iter().flatten() {
            coverage[node.index()] += 1;
        }
        if let Some(node) = coverage.iter().position(|&times| times < 2) {
            return Err(CoverViolation::Undercovered {
                node: NodeId::new(node as u32),
            });
        }
        Ok(self.proven_bound(graph.node_count()))
    }

    /// Returns the upper bound that the cliques prove on the size of an independent set of
    /// their graph, of `node_count` nodes, if they are a cover that [`check`](Self::check)
    /// accepts.
    pub(crate) fn proven_bound(&self, node_count: u32) -> u32 {
        let groups = groups(node_count, &self.cliques);
        group_bounds(&groups, &self.cliques).iter().sum()
    }
}

/// The reason [`DoubleCliqueCover::check`] rejected a cover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CoverViolation {
    /// The list of nodes at `index` is not a clique of the graph.
    NotClique { index: usize, violation: Violation },
    /// The cliques hold `node` fewer than two times.
    Undercovered { node: NodeId },
}

impl Display for CoverViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotClique { index, violation } => write!(formatter, "list {index} is not a clique: {violation}"),
            Self::Undercovered { node } => {
                write!(formatter, "node {} is in fewer than two cliques", node.index())
            }
        }
    }
}

impl Error for CoverViolation {}

/// Returns an upper bound on the size of an independent set of `graph`, with the cover
/// that proves it, as the [module](self#the-bound-of-the-solvers) describes. It takes a
/// maximum matching of the double cover of `graph`.
pub(crate) fn independence_bound(graph: &Graph) -> Bound<i64, DoubleCliqueCover> {
    let simple = SimpleGraph::new(graph);
    let components = campion_graph::components(graph);
    let matched = matched_cliques(&simple);
    let partition = clique_partition(&simple);

    // Every clique is non-empty and lies within one component.
    let component_of = |clique: &[NodeId]| components.labels[clique[0].index()] as usize;
    let matched_bounds = component_bounds_of_matched(&components, &matched);
    let mut partition_bounds = vec![0_u32; components.count as usize];
    for clique in &partition {
        partition_bounds[component_of(clique)] += 1;
    }
    let is_partitioned: Vec<bool> = matched_bounds
        .iter()
        .zip(&partition_bounds)
        .map(|(matched, partitioned)| partitioned < matched)
        .collect();
    let value = matched_bounds
        .iter()
        .zip(&partition_bounds)
        .map(|(&matched, &partitioned)| matched.min(partitioned))
        .sum::<u32>();

    let matched = matched
        .into_iter()
        .filter(|clique| !is_partitioned[component_of(clique)]);
    let partitioned = partition
        .into_iter()
        .filter(|clique| is_partitioned[component_of(clique)])
        .flat_map(|clique| [clique.clone(), clique]);
    Bound {
        value: i64::from(value),
        witness: DoubleCliqueCover {
            cliques: matched.chain(partitioned).collect(),
        },
    }
}

/// Returns the cliques of a maximum matching of the double cover of `graph`: an edge per
/// matched pair of copies and a node alone per unmatched copy, so that each node is in
/// two of them.
fn matched_cliques(graph: &SimpleGraph) -> Vec<Vec<NodeId>> {
    let count = graph.node_count();
    let nodes = || (0..count).map(NodeId::new);
    let arcs = nodes().flat_map(|node| {
        graph
            .neighbours(node)
            .iter()
            .map(move |neighbour| (node.index() as u32, neighbour.index() as u32))
    });
    let (double_cover, matching) = match_double_cover(count, arcs);
    // The left copy of node i is node i of the double cover, the right copy node
    // count + i.
    let right_node = |copy: NodeId| NodeId::new(copy.index() as u32 - count);
    let from_left = nodes().map(|node| match matching.mates[node.index()] {
        Some(arc) => vec![node, right_node(double_cover.head(arc))],
        None => vec![node],
    });
    let unmatched_right = nodes()
        .filter(|node| matching.mates[count as usize + node.index()].is_none())
        .map(|node| vec![node]);
    from_left.chain(unmatched_right).collect()
}

/// Returns, per connected component of `components`, the bound of the `matched` cliques
/// within it.
fn component_bounds_of_matched(components: &Components, matched: &[Vec<NodeId>]) -> Vec<u32> {
    let groups = groups(components.labels.len() as u32, matched);
    let bounds = group_bounds(&groups, matched);
    let mut is_counted = vec![false; groups.count as usize];
    let mut component_bounds = vec![0; components.count as usize];
    for (&group, &component) in groups.labels.iter().zip(&components.labels) {
        if !is_counted[group as usize] {
            is_counted[group as usize] = true;
            component_bounds[component as usize] += bounds[group as usize];
        }
    }
    component_bounds
}

/// Returns a partition of the nodes of `graph` into cliques. Each node, in ascending
/// order, joins the first clique of its earlier neighbours whose members are all its
/// neighbours, or starts a clique of its own.
///
/// A node tries each clique at most once, and a try stops at the first member that is not
/// a neighbour, so the node does O(deg) binary searches and the partition takes
/// O(n + m log n) time.
pub(crate) fn clique_partition(graph: &SimpleGraph) -> Vec<Vec<NodeId>> {
    let mut cliques: Vec<Vec<NodeId>> = Vec::new();
    let mut clique_of: Vec<Option<usize>> = vec![None; graph.node_count() as usize];
    // The last node that tried each clique, so that a node skips a clique it rejected.
    let mut last_tried_by: Vec<Option<NodeId>> = Vec::new();
    for node in (0..graph.node_count()).map(NodeId::new) {
        let neighbours = graph.neighbours(node);
        let joined = neighbours
            .iter()
            .filter_map(|neighbour| clique_of[neighbour.index()])
            .find(|&clique| {
                if last_tried_by[clique] == Some(node) {
                    return false;
                }
                last_tried_by[clique] = Some(node);
                cliques[clique]
                    .iter()
                    .all(|member| neighbours.binary_search(member).is_ok())
            });
        let clique = joined.unwrap_or_else(|| {
            cliques.push(Vec::new());
            last_tried_by.push(None);
            cliques.len() - 1
        });
        cliques[clique].push(node);
        clique_of[node.index()] = Some(clique);
    }
    cliques
}

/// Returns the groups of `cliques` over `node_count` nodes: the connected components of
/// the graph that joins the nodes of each clique.
fn groups(node_count: u32, cliques: &[Vec<NodeId>]) -> Components {
    let (sources, targets): (Vec<u32>, Vec<u32>) = cliques
        .iter()
        .filter_map(|clique| clique.split_first())
        .flat_map(|(first, rest)| rest.iter().map(|other| (first.index() as u32, other.index() as u32)))
        .unzip();
    let joined = Graph::from_edges(node_count, &sources, &targets)
        .expect("the cliques of a graph have no more edges than a Graph holds");
    campion_graph::components(&joined)
}

/// Returns, per group of `groups`, half its number of non-empty `cliques`, rounded down,
/// which bounds the nodes of an independent set within it.
fn group_bounds(groups: &Components, cliques: &[Vec<NodeId>]) -> Vec<u32> {
    let mut clique_counts = vec![0_u32; groups.count as usize];
    for clique in cliques.iter().filter_map(|clique| clique.first()) {
        clique_counts[groups.labels[clique.index()] as usize] += 1;
    }
    clique_counts.iter().map(|count| count / 2).collect()
}
