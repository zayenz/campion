//! Transportation, bipartite b-matching and semi-assignment, built over a [`Network`]
//! and solved by [successive shortest paths](crate::ssp).
//!
//! Each problem has rows and columns, and a [`Link`] per pair that it may use, with a
//! cost per unit. A builder checks the problem and builds its network, which
//! [`network`](Transportation::network) exposes, and reads a flow of that network back
//! in the problem's own terms:
//!
//! - [`Transportation`]: each row has a supply and each column a demand, and the totals
//!   are equal. Shipments along the links, of any amount of at least zero, meet every
//!   supply and demand exactly at least cost. Unequal totals are
//!   [`BuildError::Unbalanced`]. The solution is a shipment per link.
//! - [`BMatching`]: each row and column has a degree b, and a perfect b-matching is a set
//!   of links in which each row and column lies on exactly b of them. The solution is
//!   the chosen links of least total cost, in ascending link order.
//! - [`SemiAssignment`]: each row is assigned to exactly one column along a link, and
//!   each column's count of rows lies within its [`Quota`]. The solution is a column per
//!   row.
//!
//! [`solve`](Transportation::solve) runs [`ssp::solve`] and returns a [`BipartiteOutcome`]:
//! the solution, its cost and the [`OptimalFlow`] that proves it, or the
//! [`InfeasibleCut`] that proves there is none. Both certificates are in terms of the
//! network, and its checks confirm them:
//!
//! ```
//! use campion_flow::bipartite::{Link, BipartiteOutcome, Quota, SemiAssignment};
//!
//! // Both rows prefer column 0, but column 1 must take at least one of them.
//! let links = [
//!     Link { row: 0, column: 0, cost: 0 },
//!     Link { row: 0, column: 1, cost: 4 },
//!     Link { row: 1, column: 0, cost: 0 },
//!     Link { row: 1, column: 1, cost: 3 },
//! ];
//! let quotas = [Quota { lower: 0, upper: 2 }, Quota { lower: 1, upper: 2 }];
//! let problem = SemiAssignment::new(2, &quotas, &links)?;
//!
//! let BipartiteOutcome::Optimal { solution, cost, flow } = problem.solve()? else { panic!("feasible") };
//! assert_eq!(solution, [0, 1]);
//! assert_eq!(cost, 3);
//! assert_eq!(problem.network().check_optimal(&flow), Ok(3));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The networks
//!
//! The node of row r is r, the node of column c is the row count plus c, and edge i of
//! the network is link i, from its row to its column. A caller that repeats solves with
//! an [`SspWorkspace`](crate::ssp::SspWorkspace), or starts them warm, solves the
//! network itself and reads the flow back with [`shipments`](Transportation::shipments),
//! [`chosen_links`](BMatching::chosen_links) or [`columns`](SemiAssignment::columns).
//!
//! - Transportation gives each row its supply and each column its demand as a negative
//!   supply, and each link an infinite capacity.
//! - b-matching and semi-assignment form a circulation through a hub, the last node,
//!   with every supply zero. Each link has capacity 1. An edge from the hub to each row,
//!   which follows the links, has its lower bound and capacity both equal to the row's
//!   degree, or 1 for semi-assignment. An edge from each column to the hub, which comes
//!   last, has the column's degree as both bounds, or its quota. A b-matching whose row
//!   and column degrees have different totals is then infeasible rather than refused.
//!
//! No cycle of these networks is made of infinite edges, so none is unbounded.
//! [`CostOverflow`] also covers an `f64` solve whose potentials fail the rounding check.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, GraphError};

use crate::network::{Arc, FlowOutcome, INFINITE_CAPACITY, InfeasibleCut, Network, NetworkError, OptimalFlow};
use crate::{FlowCost, ssp};

/// A row and column pair that a problem may use, and its cost per unit.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Link<C> {
    pub row: u32,
    pub column: u32,
    pub cost: C,
}

/// The least and the most rows that a column of a [`SemiAssignment`] takes. An `upper`
/// of [`INFINITE_CAPACITY`] puts no limit on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Quota {
    pub lower: i64,
    pub upper: i64,
}

/// The outcome of a builder's solve, with certificates in terms of its network.
#[derive(Debug, Clone, PartialEq)]
pub enum BipartiteOutcome<S, C> {
    /// A solution of least cost, its cost, and the optimal flow of the network that
    /// proves it, for [`Network::check_optimal`].
    Optimal { solution: S, cost: C, flow: OptimalFlow<C> },
    /// No solution exists, as the cut proves, for [`Network::check_infeasible`].
    Infeasible(InfeasibleCut),
}

/// A transportation problem, as [the module](self) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct Transportation<C> {
    network: Network<C>,
}

impl<C: FlowCost> Transportation<C> {
    /// Builds the problem of a supply per row, a demand per column and `links`.
    ///
    /// It checks that no supply or demand is negative, that every link joins a row and a
    /// column, that the supplies and demands have equal totals, and then that the
    /// network meets [`Network::new`].
    pub fn new(supplies: &[i64], demands: &[i64], links: &[Link<C>]) -> Result<Self, BuildError> {
        confirm_amounts(Side::Row, supplies)?;
        confirm_amounts(Side::Column, demands)?;
        let ends = Ends::new(supplies.len(), demands.len(), 0, links)?;
        let supply: i128 = supplies.iter().map(|&amount| i128::from(amount)).sum();
        let demand: i128 = demands.iter().map(|&amount| i128::from(amount)).sum();
        if supply != demand {
            return Err(BuildError::Unbalanced { supply, demand });
        }
        let node_supplies = supplies.iter().copied().chain(demands.iter().map(|&demand| -demand));
        let arcs = links.iter().map(|link| Arc {
            lower: 0,
            capacity: INFINITE_CAPACITY,
            cost: link.cost,
        });
        let network = Network::new(ends.graph()?, node_supplies.collect(), arcs.collect())?;
        Ok(Self { network })
    }

    /// Solves the problem by [`ssp::solve`]. The solution is a shipment per link.
    pub fn solve(&self) -> Result<BipartiteOutcome<Vec<i64>, C>, CostOverflow> {
        solve_network(&self.network, |flows| self.shipments(flows))
    }

    /// Returns the shipment of each link in `flows`, a flow per edge of the network.
    pub fn shipments(&self, flows: &[i64]) -> Vec<i64> {
        flows.to_vec()
    }
}

impl<C> Transportation<C> {
    pub fn network(&self) -> &Network<C> {
        &self.network
    }
}

/// A bipartite b-matching problem, as [the module](self) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct BMatching<C> {
    network: Network<C>,
    links: usize,
}

impl<C: FlowCost> BMatching<C> {
    /// Builds the problem of a degree per row, a degree per column and `links`.
    ///
    /// It checks that no degree is negative, that every link joins a row and a column,
    /// and then that the network meets [`Network::new`].
    pub fn new(row_degrees: &[i64], column_degrees: &[i64], links: &[Link<C>]) -> Result<Self, BuildError> {
        confirm_amounts(Side::Row, row_degrees)?;
        confirm_amounts(Side::Column, column_degrees)?;
        let quotas: Vec<Quota> = column_degrees
            .iter()
            .map(|&degree| Quota {
                lower: degree,
                upper: degree,
            })
            .collect();
        let network = hub_network(row_degrees, &quotas, links)?;
        Ok(Self {
            network,
            links: links.len(),
        })
    }

    /// Solves the problem by [`ssp::solve`]. The solution is the chosen links.
    pub fn solve(&self) -> Result<BipartiteOutcome<Vec<usize>, C>, CostOverflow> {
        solve_network(&self.network, |flows| self.chosen_links(flows))
    }

    /// Returns the links that carry flow in `flows`, a flow per edge of the network, in
    /// ascending order.
    pub fn chosen_links(&self, flows: &[i64]) -> Vec<usize> {
        (0..self.links).filter(|&link| flows[link] > 0).collect()
    }
}

impl<C> BMatching<C> {
    pub fn network(&self) -> &Network<C> {
        &self.network
    }
}

/// A semi-assignment problem, as [the module](self) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct SemiAssignment<C> {
    network: Network<C>,
    rows: u32,
    links: usize,
}

impl<C: FlowCost> SemiAssignment<C> {
    /// Builds the problem of `rows` rows, a quota per column and `links`.
    ///
    /// It checks that each quota has a lower bound of at least zero and at most its
    /// upper bound, that every link joins a row and a column, and then that the network
    /// meets [`Network::new`].
    pub fn new(rows: u32, quotas: &[Quota], links: &[Link<C>]) -> Result<Self, BuildError> {
        if let Some(column) = quotas
            .iter()
            .position(|quota| quota.lower < 0 || quota.lower > quota.upper)
        {
            return Err(BuildError::InvalidQuota { column });
        }
        let network = hub_network(&vec![1; rows as usize], quotas, links)?;
        Ok(Self {
            network,
            rows,
            links: links.len(),
        })
    }

    /// Solves the problem by [`ssp::solve`]. The solution is a column per row.
    pub fn solve(&self) -> Result<BipartiteOutcome<Vec<u32>, C>, CostOverflow> {
        solve_network(&self.network, |flows| self.columns(flows))
    }

    /// Returns the column of each row in `flows`, a feasible flow per edge of the
    /// network.
    pub fn columns(&self, flows: &[i64]) -> Vec<u32> {
        let mut columns = vec![0; self.rows as usize];
        let edges = &self.network.graph().edges()[..self.links];
        for ([row, column], _) in edges.iter().zip(flows).filter(|&(_, &flow)| flow > 0) {
            columns[row.index()] = column.index() as u32 - self.rows;
        }
        columns
    }
}

impl<C> SemiAssignment<C> {
    pub fn network(&self) -> &Network<C> {
        &self.network
    }
}

/// Builds the circulation through a hub of [the module](self#the-networks), from an
/// exact amount per row and a quota per column.
fn hub_network<C: FlowCost>(
    row_amounts: &[i64],
    quotas: &[Quota],
    links: &[Link<C>],
) -> Result<Network<C>, BuildError> {
    let mut ends = Ends::new(row_amounts.len(), quotas.len(), 1, links)?;
    let hub = ends.nodes - 1;
    for row in 0..ends.rows {
        ends.push(hub, row);
    }
    for column in 0..ends.columns {
        ends.push(ends.rows + column, hub);
    }
    let link_arcs = links.iter().map(|link| Arc {
        lower: 0,
        capacity: 1,
        cost: link.cost,
    });
    let row_arcs = row_amounts.iter().map(|&amount| Arc {
        lower: amount,
        capacity: amount,
        cost: C::ZERO,
    });
    let column_arcs = quotas.iter().map(|quota| Arc {
        lower: quota.lower,
        capacity: quota.upper,
        cost: C::ZERO,
    });
    let arcs = link_arcs.chain(row_arcs).chain(column_arcs).collect();
    Ok(Network::new(ends.graph()?, vec![0; ends.nodes as usize], arcs)?)
}

/// The edges of a network under construction, as tails and heads, which start with the
/// links.
struct Ends {
    rows: u32,
    columns: u32,
    nodes: u32,
    tails: Vec<u32>,
    heads: Vec<u32>,
}

impl Ends {
    /// Starts the edges of a network of `rows` rows, `columns` columns and `extra` nodes
    /// after them with an edge per link, after checking that the nodes fit a `u32` and
    /// that every link joins a row and a column.
    fn new<C>(rows: usize, columns: usize, extra: u32, links: &[Link<C>]) -> Result<Self, BuildError> {
        let nodes = rows as u64 + columns as u64 + u64::from(extra);
        let nodes = u32::try_from(nodes).map_err(|_| BuildError::TooManyNodes)?;
        let (rows, columns) = (rows as u32, columns as u32);
        if let Some(link) = links.iter().position(|link| link.row >= rows || link.column >= columns) {
            return Err(BuildError::UnknownEnd { link });
        }
        Ok(Self {
            rows,
            columns,
            nodes,
            tails: links.iter().map(|link| link.row).collect(),
            heads: links.iter().map(|link| rows + link.column).collect(),
        })
    }

    fn push(&mut self, tail: u32, head: u32) {
        self.tails.push(tail);
        self.heads.push(head);
    }

    fn graph(&self) -> Result<Digraph, BuildError> {
        Ok(Digraph::from_edges(self.nodes, &self.tails, &self.heads)?)
    }
}

/// Confirms that no amount of `side` is negative.
fn confirm_amounts(side: Side, amounts: &[i64]) -> Result<(), BuildError> {
    match amounts.iter().position(|&amount| amount < 0) {
        Some(index) => Err(BuildError::NegativeAmount { side, index }),
        None => Ok(()),
    }
}

/// Solves `network` by [`ssp::solve`] and reads an optimal flow back by `read`.
fn solve_network<C: FlowCost, S>(
    network: &Network<C>,
    read: impl FnOnce(&[i64]) -> S,
) -> Result<BipartiteOutcome<S, C>, CostOverflow> {
    match ssp::solve(network) {
        Ok(FlowOutcome::Optimal(flow)) => {
            let cost = total_cost(network, &flow.flows).ok_or(CostOverflow)?;
            Ok(BipartiteOutcome::Optimal {
                solution: read(&flow.flows),
                cost,
                flow,
            })
        }
        Ok(FlowOutcome::Infeasible(cut)) => Ok(BipartiteOutcome::Infeasible(cut)),
        Err(ssp::Rounding) => Err(CostOverflow),
        Ok(FlowOutcome::Unbounded(_)) => {
            unreachable!("no cycle of a builder's network is made of infinite edges")
        }
    }
}

/// Returns the cost of `flows`, summed in ascending edge id order from zero, or `None` if
/// it is not a finite cost.
fn total_cost<C: FlowCost>(network: &Network<C>, flows: &[i64]) -> Option<C> {
    C::total(network.arcs().iter().zip(flows).map(|(arc, &flow)| (arc.cost, flow)))
}

/// The rows or the columns of a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Row,
    Column,
}

/// The reason a builder refused a problem.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildError {
    /// The supply, demand or degree of row or column `index` is negative.
    NegativeAmount { side: Side, index: usize },
    /// The quota of `column` has a lower bound below zero or above its upper bound.
    InvalidQuota { column: usize },
    /// The supplies of a transportation problem total `supply` but its demands `demand`.
    Unbalanced { supply: i128, demand: i128 },
    /// Link `link` names a row or a column that the problem does not have.
    UnknownEnd { link: usize },
    /// The rows and columns, with a hub, do not fit the `u32` range of node ids.
    TooManyNodes,
    /// The network's graph could not be built.
    Graph(GraphError),
    /// The network could not be built, which within the checks above means that its
    /// amounts or costs are out of [range](crate::network#range).
    Network(NetworkError),
}

impl Display for BuildError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeAmount { side, index } => {
                let side = match side {
                    Side::Row => "row",
                    Side::Column => "column",
                };
                write!(formatter, "{side} {index} has a negative amount")
            }
            Self::InvalidQuota { column } => write!(formatter, "column {column} has an invalid quota"),
            Self::Unbalanced { supply, demand } => {
                write!(formatter, "the supplies total {supply} but the demands {demand}")
            }
            Self::UnknownEnd { link } => write!(formatter, "link {link} names an unknown row or column"),
            Self::TooManyNodes => write!(formatter, "the network's node count does not fit in 32 bits"),
            Self::Graph(error) => write!(formatter, "the network's graph: {error}"),
            Self::Network(error) => write!(formatter, "the network: {error}"),
        }
    }
}

impl Error for BuildError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Graph(error) => Some(error),
            Self::Network(error) => Some(error),
            _ => None,
        }
    }
}

impl From<GraphError> for BuildError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}

impl From<NetworkError> for BuildError {
    fn from(error: NetworkError) -> Self {
        Self::Network(error)
    }
}

/// The cost left the finite range or rounding invalidated the optimality certificate.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CostOverflow;

impl Display for CostOverflow {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "the optimal cost or potentials cannot be represented reliably"
        )
    }
}

impl Error for CostOverflow {}
