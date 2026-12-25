use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Instance, TreeEdge};
use crate::flow::{FlowStatus, FlowWorkspace};
use crate::spanning::checked_total;
use crate::{Graph, NodeId, components};

/// Decides whether a claimed set of tree edges is a spanning tree whose every value is
/// the cut its edge induces, and returns the sum of the values in the claim's order. This
/// does not prove the tree a cut tree: see [`Instance::check_minimum`] for what does.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<TreeEdge<C>>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, edges: &Vec<TreeEdge<C>>) -> Result<C, Violation> {
        self.confirmed_total(edges)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `edges` is a cut tree: on top of what
    /// [`check`](SolutionChecker::check) confirms, a fresh flow between the ends of each
    /// edge must reach the edge's value. The [module documentation](super#checking) says
    /// why that suffices. On `i64` this is a proof, and on `f64` only as
    /// [that documentation](super#f64) says. It takes n − 1 flows, as a solve does.
    ///
    /// ```
    /// use campion_graph::cut_tree::{Instance, TreeEdge, Violation};
    /// use campion_graph::{Graph, NodeId};
    ///
    /// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let instance = Instance::new(&path, &[4_i64, 1])?;
    /// let (first, second, third) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
    /// let edge = |child, parent, value| TreeEdge { child, parent, value };
    ///
    /// let tree = [edge(second, first, 4), edge(third, second, 1)];
    /// assert_eq!(instance.check_minimum(&tree), Ok(()));
    ///
    /// // Each value is the cut its edge induces, but node 1 has a lighter cut to node 0.
    /// let star = [edge(second, first, 5), edge(third, first, 1)];
    /// assert_eq!(instance.check_minimum(&star), Err(Violation::NotMinimum { child: second }));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_minimum(&self, edges: &[TreeEdge<C>]) -> Result<(), Violation> {
        self.confirmed_total(edges)?;
        let mut workspace = FlowWorkspace::new();
        for edge in edges {
            let network = self.network(edge.child, edge.parent);
            let status = workspace.maximum_flow(&network);
            assert_eq!(status, FlowStatus::Optimal, "every weight is finite");
            if network.recompute_cost(&workspace.flows().to_vec()) != Ok(edge.value) {
                return Err(Violation::NotMinimum { child: edge.child });
            }
        }
        Ok(())
    }

    /// Confirms that `edges` is a spanning tree and that each value is the cut its edge
    /// induces, and returns their sum. That sum can pass the range on a tree that is not
    /// a cut tree, because a graph edge crosses the cut of every tree edge on its path.
    fn confirmed_total(&self, edges: &[TreeEdge<C>]) -> Result<C, Violation> {
        self.confirm_tree(edges)?;
        for (position, edge) in edges.iter().enumerate() {
            let side = self.side_without(edges, position);
            if self.crossing_weight(&side) != edge.value {
                return Err(Violation::WrongValue { child: edge.child });
            }
        }
        checked_total(edges.iter().map(|edge| edge.value)).ok_or(Violation::TotalRange)
    }

    fn confirm_tree(&self, edges: &[TreeEdge<C>]) -> Result<(), Violation> {
        let node_count = self.graph.node_count();
        let expected = node_count.saturating_sub(1);
        if edges.len() != expected as usize {
            return Err(Violation::EdgeCount {
                expected,
                edges: edges.len(),
            });
        }
        for node in edges.iter().flat_map(|edge| [edge.child, edge.parent]) {
            if node.index() >= node_count as usize {
                return Err(Violation::UnknownNode { node });
            }
        }
        let ends = edges.iter().map(|edge| [edge.child, edge.parent]).collect();
        if components(&Graph::from_ends(node_count, ends)).count > 1 {
            return Err(Violation::NotATree);
        }
        Ok(())
    }

    /// Returns, per node, whether it stays with the child of `edges[position]` once that
    /// edge is gone from the tree.
    fn side_without(&self, edges: &[TreeEdge<C>], position: usize) -> Vec<bool> {
        let others = edges.iter().enumerate().filter(|&(index, _)| index != position);
        let ends = others.map(|(_, edge)| [edge.child, edge.parent]).collect();
        let labels = components(&Graph::from_ends(self.graph.node_count(), ends)).labels;
        let child_label = labels[edges[position].child.index()];
        labels.iter().map(|&label| label == child_label).collect()
    }

    /// Returns the total weight of the edges that cross `side`, in ascending id order.
    fn crossing_weight(&self, side: &[bool]) -> C {
        zip(self.graph.edges(), self.weights)
            .filter(|&(&[first, second], _)| side[first.index()] != side[second.index()])
            .fold(C::ZERO, |total, (_, &weight)| total.plus(weight))
    }
}

/// The reason a claimed tree was refused. On `f64` a refusal can come from rounding
/// alone, as [the module documentation](super#f64) says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// A spanning tree has one edge fewer than the graph has nodes.
    EdgeCount { expected: u32, edges: usize },
    /// An end of a tree edge is not a node of the graph.
    UnknownNode { node: NodeId },
    /// The edges do not connect all the nodes.
    NotATree,
    /// The value of the tree edge above this child differs from the cut the edge induces.
    WrongValue { child: NodeId },
    /// The values add up past the range of the cost type.
    TotalRange,
    /// No flow confirms the value of the tree edge above this child, so a lighter cut
    /// separates its ends.
    NotMinimum { child: NodeId },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::EdgeCount { expected, edges } => {
                write!(
                    formatter,
                    "{edges} tree edges are not the {expected} a spanning tree has"
                )
            }
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::NotATree => write!(formatter, "the edges do not connect all the nodes"),
            Self::WrongValue { child } => {
                write!(
                    formatter,
                    "the tree edge above node {} differs from its cut",
                    child.index()
                )
            }
            Self::TotalRange => write!(formatter, "the values add up past the range of the cost type"),
            Self::NotMinimum { child } => {
                write!(
                    formatter,
                    "a lighter cut separates node {} from its parent",
                    child.index()
                )
            }
        }
    }
}

impl Error for Violation {}
