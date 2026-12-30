//! The exhaustive solvers of the crate, which are its oracles.
//!
//! They try every candidate answer, so the algorithms and their checkers can be
//! compared with them on small instances. The oracles of the network measures, such as
//! [`simple_adjacency`], [`degree_assortativity`], [`triangle_counts`] and [`truss_numbers`], compute from the definition
//! instead, by the plainest means:
//!
//! ```
//! use campion_graph::{EdgeId, Graph, brute_force};
//!
//! let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//!
//! let forest = brute_force::minimum_spanning_forest(&triangle, &[4_i64, 1, 2])?;
//!
//! assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
//! assert_eq!(forest.weight, 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use crate::assignment::AssignmentError;
use crate::spanning::ForestError;
use crate::{EdgeId, Graph, NodeId, components};

mod assignments;
mod circulations;
mod connectivity;
mod cycles;
mod forests;
mod matchings;
mod measures;
mod parameters;
mod planarity;
mod satisfiability;
mod trails;

pub use assignments::*;
pub use circulations::*;
pub use connectivity::*;
pub use cycles::*;
pub use forests::*;
pub use matchings::*;
pub use measures::*;
pub use parameters::*;
pub use planarity::*;
pub use satisfiability::*;
pub use trails::*;

/// The most candidate edges an oracle agrees to enumerate. For
/// [`minimum_spanning_forest`], [`k_best_spanning_trees`], [`minimum_one_tree_weight`],
/// [`maximum_weight_matching`] and [`maximum_cardinality_matching`] a candidate is an edge
/// that is neither a self-loop nor infinite, for [`maximum_matching_size`] an edge that is
/// not a self-loop, and for [`simple_cycles`] any edge.
pub const MAX_EDGES: usize = 24;

/// The most nodes on either side that the assignment oracles agree to enumerate.
pub const MAX_ASSIGNMENT_NODES: u32 = 10;

/// The most nodes that [`minimum_cut`], [`global_minimum_cut`],
/// [`directed_global_minimum_cut`], [`vertex_connectivity`] and
/// [`directed_vertex_connectivity`] agree to enumerate the subsets of.
pub const MAX_CUT_NODES: u32 = 18;

/// The most nodes whose reachability [`strong_components`] and [`immediate_dominators`]
/// agree to compute.
pub const MAX_REACHABILITY_NODES: u32 = 64;

/// The most nodes that [`core_numbers`] agrees to enumerate the subsets of.
pub const MAX_CORE_NODES: u32 = 20;

/// The most nodes that [`chromatic_number`] agrees to enumerate the subsets of.
pub const MAX_CHROMATIC_NODES: u32 = 16;

/// The most edges other than self-loops that [`chromatic_index`] agrees to enumerate the
/// subsets of, as the nodes of a line graph.
pub const MAX_CHROMATIC_INDEX_EDGES: u32 = MAX_CHROMATIC_NODES;

/// The most nodes that [`is_chordal`], [`clique_number`], [`maximal_cliques`] and
/// [`independence_number`] agree to enumerate the subsets of.
pub const MAX_INDUCED_NODES: u32 = 16;

/// The most nodes that [`treewidth`] agrees to enumerate the subsets of.
pub const MAX_TREEWIDTH_NODES: u32 = 16;

/// The most nodes that [`is_planar`] agrees to try the contractions of.
pub const MAX_MINOR_NODES: u32 = 10;

/// The most ways to choose an entering arc for every node that
/// [`minimum_arborescence_weight`] and [`k_best_arborescences`] agree to try.
pub const MAX_ARBORESCENCE_CHOICES: u64 = 1 << 22;

/// The ends of the candidate edges, with the nodes they touch numbered from zero.
/// The cost of the search then depends on the edges alone, however many isolated
/// nodes the graph has.
struct CompactEnds {
    ends: Vec<[u32; 2]>,
    node_count: u32,
}

impl CompactEnds {
    fn new(graph: &Graph, candidates: &[EdgeId]) -> Self {
        let mut touched: Vec<NodeId> = candidates.iter().flat_map(|&edge| graph.ends(edge)).collect();
        touched.sort_unstable();
        touched.dedup();
        let compact = |node| touched.binary_search(&node).expect("every end was collected") as u32;
        Self {
            ends: candidates.iter().map(|&edge| graph.ends(edge).map(compact)).collect(),
            node_count: touched.len() as u32,
        }
    }

    /// Returns how many edges a spanning forest of these edges has.
    fn forest_size(&self) -> usize {
        let (sources, targets): (Vec<u32>, Vec<u32>) = self.ends.iter().map(|&[first, second]| (first, second)).unzip();
        let graph = Graph::from_edges(self.node_count, &sources, &targets).expect("the ends come from a graph");
        (self.node_count - components(&graph).count) as usize
    }

    /// Returns whether the edges at `positions` have no cycle. This relabels
    /// nodes rather than using [`UnionFind`](crate::UnionFind), so that the
    /// oracle shares nothing with the algorithm it tests.
    fn is_forest(&self, positions: &[usize]) -> bool {
        let mut labels: Vec<u32> = (0..self.node_count).collect();
        for &position in positions {
            let [first, second] = self.ends[position].map(|node| labels[node as usize]);
            if first == second {
                return false;
            }
            for label in &mut labels {
                if *label == second {
                    *label = first;
                }
            }
        }
        true
    }
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The weights are refused, or their sum overflows.
    Invalid(ForestError),
    /// The graph has more than [`MAX_EDGES`] candidate edges.
    TooManyEdges { edges: usize },
    /// The costs or the shape of an assignment are refused.
    InvalidAssignment(AssignmentError),
    /// A side of an assignment has more than [`MAX_ASSIGNMENT_NODES`] nodes.
    TooManyNodes { nodes: u32 },
    /// A network or a graph has more than [`MAX_CUT_NODES`] nodes.
    TooManyCutNodes { nodes: u32 },
    /// A graph has more than [`MAX_REACHABILITY_NODES`] nodes.
    TooManyReachabilityNodes { nodes: u32 },
    /// A digraph has more than [`MAX_ARBORESCENCE_CHOICES`] ways to choose an arc entering
    /// each node, and `choices` is their number, or `u64::MAX` if it does not fit.
    TooManyArborescenceChoices { choices: u64 },
    /// A graph has more than [`MAX_CORE_NODES`] nodes.
    TooManyCoreNodes { nodes: u32 },
    /// A graph has more than [`MAX_CHROMATIC_NODES`] nodes.
    TooManyChromaticNodes { nodes: u32 },
    /// A graph has more than [`MAX_CHROMATIC_INDEX_EDGES`] edges other than self-loops.
    TooManyChromaticIndexEdges { edges: u32 },
    /// A graph has more than [`MAX_INDUCED_NODES`] nodes.
    TooManyInducedNodes { nodes: u32 },
    /// A graph has more than [`MAX_TREEWIDTH_NODES`] nodes.
    TooManyTreewidthNodes { nodes: u32 },
    /// A graph has more than [`MAX_MINOR_NODES`] nodes.
    TooManyMinorNodes { nodes: u32 },
    /// A formula has more than [`MAX_SATISFIABILITY_VARIABLES`] variables.
    TooManyVariables { variables: u32 },
    /// A graph has more than [`MAX_EULER_EDGES`] edges.
    TooManyEulerEdges { edges: usize },
    /// A network has more than [`MAX_CIRCULATION_FLOWS`] flows to try, and `flows` is
    /// their number, or `u64::MAX` if it does not fit.
    TooManyFlows { flows: u64 },
}

impl From<ForestError> for BruteForceError {
    fn from(error: ForestError) -> Self {
        Self::Invalid(error)
    }
}

impl From<AssignmentError> for BruteForceError {
    fn from(error: AssignmentError) -> Self {
        Self::InvalidAssignment(error)
    }
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => write!(formatter, "{error}"),
            Self::TooManyEdges { edges } => {
                write!(formatter, "{edges} candidate edges exceed the limit of {MAX_EDGES}")
            }
            Self::InvalidAssignment(error) => write!(formatter, "{error}"),
            Self::TooManyNodes { nodes } => {
                write!(
                    formatter,
                    "{nodes} nodes on a side exceed the limit of {MAX_ASSIGNMENT_NODES}"
                )
            }
            Self::TooManyCutNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CUT_NODES}")
            }
            Self::TooManyReachabilityNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_REACHABILITY_NODES}")
            }
            Self::TooManyArborescenceChoices { choices } => {
                write!(
                    formatter,
                    "{choices} choices exceed the limit of {MAX_ARBORESCENCE_CHOICES}"
                )
            }
            Self::TooManyCoreNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CORE_NODES}")
            }
            Self::TooManyChromaticNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CHROMATIC_NODES}")
            }
            Self::TooManyChromaticIndexEdges { edges } => {
                write!(
                    formatter,
                    "{edges} edges exceed the limit of {MAX_CHROMATIC_INDEX_EDGES}"
                )
            }
            Self::TooManyInducedNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_INDUCED_NODES}")
            }
            Self::TooManyTreewidthNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_TREEWIDTH_NODES}")
            }
            Self::TooManyMinorNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_MINOR_NODES}")
            }
            Self::TooManyVariables { variables } => {
                write!(
                    formatter,
                    "{variables} variables exceed the limit of {MAX_SATISFIABILITY_VARIABLES}"
                )
            }
            Self::TooManyEulerEdges { edges } => {
                write!(formatter, "{edges} edges exceed the limit of {MAX_EULER_EDGES}")
            }
            Self::TooManyFlows { flows } => {
                write!(formatter, "{flows} flows exceed the limit of {MAX_CIRCULATION_FLOWS}")
            }
        }
    }
}

impl Error for BruteForceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(error) => Some(error),
            Self::InvalidAssignment(error) => Some(error),
            Self::TooManyEdges { .. }
            | Self::TooManyNodes { .. }
            | Self::TooManyCutNodes { .. }
            | Self::TooManyReachabilityNodes { .. }
            | Self::TooManyArborescenceChoices { .. }
            | Self::TooManyCoreNodes { .. }
            | Self::TooManyChromaticNodes { .. }
            | Self::TooManyChromaticIndexEdges { .. }
            | Self::TooManyInducedNodes { .. }
            | Self::TooManyTreewidthNodes { .. }
            | Self::TooManyMinorNodes { .. }
            | Self::TooManyVariables { .. }
            | Self::TooManyEulerEdges { .. }
            | Self::TooManyFlows { .. } => None,
        }
    }
}
