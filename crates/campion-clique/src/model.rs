//! The three problems of the crate on one graph, and the checker of their solutions.
//!
//! An [`Instance`] pairs a [`Graph`] with a [`Problem`]. A solution of any of the three
//! problems is a set of nodes, and its cost is the number of nodes in it, which a
//! [`MaxClique`](Problem::MaxClique) or a
//! [`MaxIndependentSet`](Problem::MaxIndependentSet) maximises and a
//! [`MinVertexCover`](Problem::MinVertexCover) minimises.
//!
//! Self-loops are inert, as everywhere in `campion-graph`: a node is not its own
//! neighbour, so a self-loop keeps no node out of an independent set and needs no cover.
//! Parallel edges count as one.
//!
//! The checker, [`SolutionChecker`] on [`Instance`], confirms a set from the graph alone:
//!
//! ```
//! use campion_clique::{Instance, Problem, Violation};
//! use campion_core::SolutionChecker;
//! use campion_graph::{Graph, NodeId};
//!
//! // A triangle 0, 1, 2 with a pendant node 3 on node 2.
//! let graph = Graph::from_edges(4, &[0, 1, 2, 2], &[1, 2, 0, 3])?;
//! let nodes = |ids: &[u32]| ids.iter().copied().map(NodeId::new).collect::<Vec<_>>();
//!
//! let clique = Instance::new(&graph, Problem::MaxClique);
//! assert_eq!(clique.recompute_cost(&nodes(&[0, 1, 2])), Ok(3));
//! assert_eq!(
//!     clique.recompute_cost(&nodes(&[0, 3])),
//!     Err(Violation::NotAdjacent { first: NodeId::new(0), second: NodeId::new(3) }),
//! );
//!
//! let cover = Instance::new(&graph, Problem::MinVertexCover);
//! assert_eq!(cover.recompute_cost(&nodes(&[1, 2])), Ok(2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, SolutionChecker};
use campion_graph::{EdgeId, Graph, NodeId};

/// Which of the three problems an [`Instance`] asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Problem {
    /// Find a largest set of nodes that are pairwise adjacent.
    MaxClique,
    /// Find a largest set of nodes of which no two are adjacent.
    MaxIndependentSet,
    /// Find a smallest set of nodes that holds an end of every edge.
    MinVertexCover,
}

impl Problem {
    /// Returns which way the problem's set size runs: up when it looks for a largest
    /// set, down when it looks for a smallest.
    pub fn direction(self) -> Direction {
        match self {
            Self::MaxClique | Self::MaxIndependentSet => Direction::Maximise,
            Self::MinVertexCover => Direction::Minimise,
        }
    }
}

/// A graph and the problem to solve on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Instance<'a> {
    graph: &'a Graph,
    problem: Problem,
}

impl<'a> Instance<'a> {
    /// Creates the instance that asks `problem` on `graph`. Every graph is accepted.
    pub fn new(graph: &'a Graph, problem: Problem) -> Self {
        Self { graph, problem }
    }

    /// Returns the graph.
    pub fn graph(&self) -> &'a Graph {
        self.graph
    }

    /// Returns the problem.
    pub fn problem(&self) -> Problem {
        self.problem
    }
}

impl SolutionChecker for Instance<'_> {
    type Cost = i64;
    type Assignment = Vec<NodeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        self.problem.direction()
    }

    /// Returns the number of nodes in `nodes` if they are a solution of the instance's
    /// problem, in any order. The first violation found is returned otherwise: a node out
    /// of range or repeated, in the order given, before any violation of the problem.
    fn recompute_cost(&self, nodes: &Vec<NodeId>) -> Result<i64, Violation> {
        let is_member = self.membership(nodes)?;
        match self.problem {
            Problem::MaxClique => self.check_clique(nodes, &is_member)?,
            Problem::MaxIndependentSet => self.check_independent(&is_member)?,
            Problem::MinVertexCover => self.check_cover(&is_member)?,
        }
        Ok(nodes.len() as i64)
    }
}

impl Instance<'_> {
    /// Returns a flag per node of the graph that is true for the nodes in `nodes`.
    fn membership(&self, nodes: &[NodeId]) -> Result<Vec<bool>, Violation> {
        let mut is_member = vec![false; self.graph.node_count() as usize];
        for &node in nodes {
            match is_member.get_mut(node.index()) {
                None => return Err(Violation::NodeOutOfRange { node }),
                Some(true) => return Err(Violation::RepeatedNode { node }),
                Some(flag) => *flag = true,
            }
        }
        Ok(is_member)
    }

    fn check_clique(&self, nodes: &[NodeId], is_member: &[bool]) -> Result<(), Violation> {
        let mut is_neighbour = vec![false; is_member.len()];
        for &first in nodes {
            for &neighbour in self.graph.neighbours(first) {
                is_neighbour[neighbour.index()] = true;
            }
            if let Some(&second) = nodes
                .iter()
                .find(|&&second| second != first && !is_neighbour[second.index()])
            {
                return Err(Violation::NotAdjacent { first, second });
            }
            for &neighbour in self.graph.neighbours(first) {
                is_neighbour[neighbour.index()] = false;
            }
        }
        Ok(())
    }

    fn check_independent(&self, is_member: &[bool]) -> Result<(), Violation> {
        match self.first_edge(|first, second| is_member[first] && is_member[second]) {
            Some(edge) => {
                let [first, second] = self.graph.ends(edge);
                Err(Violation::Adjacent { first, second })
            }
            None => Ok(()),
        }
    }

    fn check_cover(&self, is_member: &[bool]) -> Result<(), Violation> {
        match self.first_edge(|first, second| !is_member[first] && !is_member[second]) {
            Some(edge) => Err(Violation::UncoveredEdge { edge }),
            None => Ok(()),
        }
    }

    /// Returns the first edge that is not a self-loop and whose ends, as indices,
    /// satisfy `is_wanted`.
    fn first_edge(&self, is_wanted: impl Fn(usize, usize) -> bool) -> Option<EdgeId> {
        self.graph
            .edges()
            .iter()
            .position(|&[first, second]| first != second && is_wanted(first.index(), second.index()))
            .map(|edge| EdgeId::new(edge as u32))
    }
}

/// The reason a set of nodes is not a solution of an [`Instance`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no node `node`.
    NodeOutOfRange { node: NodeId },
    /// The set holds `node` more than once.
    RepeatedNode { node: NodeId },
    /// A clique holds `first` and `second`, which are not adjacent.
    NotAdjacent { first: NodeId, second: NodeId },
    /// An independent set holds both ends of an edge, `first` and `second`.
    Adjacent { first: NodeId, second: NodeId },
    /// A vertex cover holds neither end of `edge`.
    UncoveredEdge { edge: EdgeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NodeOutOfRange { node } => write!(formatter, "the graph has no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "node {} is repeated", node.index()),
            Self::NotAdjacent { first, second } => {
                write!(
                    formatter,
                    "nodes {} and {} are not adjacent",
                    first.index(),
                    second.index()
                )
            }
            Self::Adjacent { first, second } => {
                write!(formatter, "nodes {} and {} are adjacent", first.index(), second.index())
            }
            Self::UncoveredEdge { edge } => write!(formatter, "edge {} is not covered", edge.index()),
        }
    }
}

impl Error for Violation {}
