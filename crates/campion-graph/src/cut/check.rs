use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::{Cost, Direction, SolutionChecker};

use super::{Instance, Network};
use crate::{Digraph, EdgeId, Graph, components, scc};

/// Decides whether a claimed side is a cut, and returns its value, summed in ascending
/// id order as the solver sums it. This does not prove the cut minimum, as the
/// [module documentation](super#checking) says.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<bool>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, side: &Vec<bool>) -> Result<C, Violation> {
        confirm_side(self.node_count(), side)?;
        let mut value = C::ZERO;
        for (index, (&[first, second], &weight)) in zip(self.edges(), self.weights()).enumerate() {
            if side[first.index()] == side[second.index()] {
                continue;
            }
            if weight.is_infinite() {
                return Err(Violation::InfiniteCut {
                    edge: EdgeId::new(index as u32),
                });
            }
            value = value.plus(weight);
        }
        Ok(value)
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `edges` proves an outcome infeasible: all of them must be infinite,
    /// and together they must connect all the nodes, because every cut crosses such a
    /// set. This is a proof on `i64` and on `f64` alike.
    ///
    /// ```
    /// use campion_graph::cut::{Instance, Violation};
    /// use campion_graph::{EdgeId, Graph};
    ///
    /// let graph = Graph::from_edges(3, &[0, 1], &[1, 2])?;
    /// let weights = [i64::MAX, 4];
    /// let instance = Instance::new(&graph, &weights)?;
    ///
    /// assert_eq!(
    ///     instance.check_infinite_edges(&[EdgeId::new(1)]),
    ///     Err(Violation::FiniteEdge { edge: EdgeId::new(1) })
    /// );
    /// assert_eq!(instance.check_infinite_edges(&[EdgeId::new(0)]), Err(Violation::NotConnected));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_infinite_edges(&self, edges: &[EdgeId]) -> Result<(), Violation> {
        confirm_infinite(self.weights(), edges)?;
        let ends = edges.iter().map(|edge| self.edges()[edge.index()]).collect();
        if components(&Graph::from_ends(self.node_count(), ends)).count != 1 {
            return Err(Violation::NotConnected);
        }
        Ok(())
    }
}

/// Decides whether a claimed side is a cut, and returns the total capacity of the edges
/// that enter it, summed in ascending id order as the solver sums it. On a graph an edge
/// enters either side when its ends differ. This does not prove the cut minimum, as the
/// [module documentation](super#checking) says.
impl<C: Cost + Copy> SolutionChecker for Network<'_, C> {
    type Cost = C;
    type Assignment = Vec<bool>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, side: &Vec<bool>) -> Result<C, Violation> {
        confirm_side(self.node_count(), side)?;
        let mut value = C::ZERO;
        for (index, (&[tail, head], &capacity)) in zip(self.edges(), self.capacities()).enumerate() {
            let (is_tail_inside, is_head_inside) = (side[tail.index()], side[head.index()]);
            let crosses = if self.is_directed() {
                !is_tail_inside && is_head_inside
            } else {
                is_tail_inside != is_head_inside
            };
            if !crosses {
                continue;
            }
            if capacity.is_infinite() {
                return Err(Violation::InfiniteCut {
                    edge: EdgeId::new(index as u32),
                });
            }
            value = value.plus(capacity);
        }
        Ok(value)
    }
}

impl<C: Cost + Copy> Network<'_, C> {
    /// Checks that `edges` proves an outcome infeasible: all of them must be infinite,
    /// and along them every node must reach every other, along forward arcs only on a
    /// digraph, because every cut crosses such a set. This is a proof on `i64` and on
    /// `f64` alike.
    ///
    /// ```
    /// use campion_graph::cut::{Network, Violation};
    /// use campion_graph::{Digraph, EdgeId};
    ///
    /// // A cycle of infinite arcs, and a finite arc back.
    /// let graph = Digraph::from_edges(2, &[0, 1, 1], &[1, 0, 0])?;
    /// let capacities = [i64::MAX, i64::MAX, 4];
    /// let network = Network::directed(&graph, &capacities)?;
    ///
    /// assert_eq!(network.check_infinite_edges(&[EdgeId::new(0), EdgeId::new(1)]), Ok(()));
    /// assert_eq!(network.check_infinite_edges(&[EdgeId::new(0)]), Err(Violation::NotConnected));
    /// assert_eq!(
    ///     network.check_infinite_edges(&[EdgeId::new(0), EdgeId::new(2)]),
    ///     Err(Violation::FiniteEdge { edge: EdgeId::new(2) })
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_infinite_edges(&self, edges: &[EdgeId]) -> Result<(), Violation> {
        confirm_infinite(self.capacities(), edges)?;
        let ends = edges.iter().map(|edge| self.edges()[edge.index()]).collect();
        let is_connected = if self.is_directed() {
            scc::strongly_connected_components(&Digraph::from_ends(self.node_count(), ends)).count == 1
        } else {
            components(&Graph::from_ends(self.node_count(), ends)).count == 1
        };
        if !is_connected {
            return Err(Violation::NotConnected);
        }
        Ok(())
    }
}

/// Confirms that `side` has a flag per node and is neither all `false` nor all `true`.
fn confirm_side(node_count: u32, side: &[bool]) -> Result<(), Violation> {
    if side.len() != node_count as usize {
        return Err(Violation::SideCount {
            nodes: node_count,
            flags: side.len(),
        });
    }
    if side.iter().all(|&flag| flag == side[0]) {
        return Err(Violation::EmptySide);
    }
    Ok(())
}

/// Confirms that every edge of `edges` exists and has an infinite weight.
fn confirm_infinite<C: Cost + Copy>(weights: &[C], edges: &[EdgeId]) -> Result<(), Violation> {
    for &edge in edges {
        let Some(weight) = weights.get(edge.index()) else {
            return Err(Violation::UnknownEdge { edge });
        };
        if !weight.is_infinite() {
            return Err(Violation::FiniteEdge { edge });
        }
    }
    Ok(())
}

/// The reason a claimed cut or set of infinite edges was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// There is not exactly one flag per node.
    SideCount { nodes: u32, flags: usize },
    /// Every node is on one side, so the other side is empty.
    EmptySide,
    /// This edge crosses the cut and has an infinite weight.
    InfiniteCut { edge: EdgeId },
    /// There is no such edge.
    UnknownEdge { edge: EdgeId },
    /// This edge's weight is finite.
    FiniteEdge { edge: EdgeId },
    /// The edges do not connect all the nodes, or on a digraph they do not lead from every
    /// node to every other.
    NotConnected,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::SideCount { nodes, flags } => write!(formatter, "{flags} flags do not match {nodes} nodes"),
            Self::EmptySide => write!(formatter, "one side of the cut is empty"),
            Self::InfiniteCut { edge } => write!(formatter, "the infinite edge {} crosses the cut", edge.index()),
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::FiniteEdge { edge } => write!(formatter, "edge {} has a finite weight", edge.index()),
            Self::NotConnected => write!(formatter, "the edges do not connect all the nodes"),
        }
    }
}

impl Error for Violation {}
