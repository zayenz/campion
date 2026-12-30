//! How the costs of a file add up into the model.
//!
//! [`CostSums`] adds the constants and unary functions of any file. An upper
//! bound limits the total cost of an assignment, and the model has no such
//! limit, so [`NodeCosts`] and [`Table`] keep each cost twice: in the target cost
//! type and as an exact integer. An `f64` rounds large sums, and the bound must
//! decide the same way for every target. A format chooses the unit of its exact
//! integers.

use super::ReadErrorKind;
use super::cost::FileCost;
use crate::BuildError;

/// The value of a cost in the file, or `None` if the cost is forbidden. A cost
/// of type `C` cannot stand in for it, because `f64` rounds large integers.
pub(super) type ExactCost = Option<i128>;

/// The costs of a function, in `C` and exactly, in row-major order.
#[derive(Clone)]
pub(super) struct Table<C> {
    pub(super) costs: Vec<C>,
    pub(super) exact: Vec<ExactCost>,
}

/// The most costs that a file may declare without writing them, in one
/// domain or in one table with a default cost.
const MAX_DECLARED_COSTS: usize = 1 << 24;

/// Refuses a table of more than [`MAX_DECLARED_COSTS`]. A file can declare a
/// table far larger than itself, and an allocation that the system grants may
/// still exhaust memory when it is filled.
pub(super) fn check_declared(cells: usize) -> Result<(), ReadErrorKind> {
    if cells > MAX_DECLARED_COSTS {
        return Err(ReadErrorKind::Layout {
            message: format!("{cells} costs are more than the {MAX_DECLARED_COSTS} that a domain or table may have"),
        });
    }
    Ok(())
}

/// Returns a table of `cells` costs, if [`check_declared`] allows that many.
pub(super) fn filled<T: Clone>(cells: usize, cost: T) -> Result<Vec<T>, ReadErrorKind> {
    check_declared(cells)?;
    Ok(vec![cost; cells])
}

/// Returns the highest finite cost of `table`, or zero if it has none.
pub(super) fn highest_finite(table: &[ExactCost]) -> i128 {
    table.iter().flatten().copied().max().unwrap_or(0)
}

/// Adds two costs of a file. A finite sum that `C` cannot hold is an error,
/// because `plus` would keep a changed cost that later costs could hide.
fn sum<C: FileCost>(left: C, right: C) -> Result<C, ReadErrorKind> {
    if left.is_infinite() || right.is_infinite() {
        return Ok(C::INFINITY);
    }
    left.finite_sum(right)
        .ok_or(ReadErrorKind::Build(BuildError::CostRange))
}

/// What the exact costs of an option add up to. The variants rise in order, so
/// the highest total of a node is the maximum, and a sum outside `i128` wins.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum ExactTotal {
    Forbidden,
    Finite(i128),
    /// The sum left `i128`. It stays here, because a later cost could bring a
    /// saturated sum back to a wrong value.
    OutOfRange,
}

impl ExactTotal {
    fn plus(self, cost: ExactCost) -> Self {
        match (self, cost) {
            (Self::Forbidden, _) | (_, None) => Self::Forbidden,
            (Self::Finite(total), Some(cost)) => total.checked_add(cost).map_or(Self::OutOfRange, Self::Finite),
            (Self::OutOfRange, Some(_)) => Self::OutOfRange,
        }
    }
}

/// Returns the highest finite total of a node, or zero if it has none, or
/// `None` if that total is outside `i128`.
fn highest_of_node(totals: &[ExactTotal]) -> Option<i128> {
    match totals.iter().max() {
        Some(ExactTotal::OutOfRange) => None,
        Some(&ExactTotal::Finite(total)) => Some(total),
        Some(ExactTotal::Forbidden) | None => Some(0),
    }
}

/// Refuses a file whose total could reach the bound, which the model cannot
/// hold. The highest costs may not meet in one feasible assignment, so this can
/// refuse a file that never reaches the bound.
pub(super) fn check_total(total: i128, bound: i128) -> Result<(), ReadErrorKind> {
    if total >= bound {
        return Err(ReadErrorKind::TotalReachesBound { bound, total });
    }
    Ok(())
}

/// What the constants and the unary functions of a file add up to.
pub(super) struct CostSums<C> {
    constant: C,
    costs: Vec<Vec<C>>,
}

impl<C: FileCost> CostSums<C> {
    /// Starts with a zero cost for every option of nodes with the sizes `domains`.
    pub(super) fn new(domains: &[usize]) -> Result<Self, ReadErrorKind> {
        Ok(Self {
            constant: C::ZERO,
            costs: domains
                .iter()
                .map(|&size| filled(size, C::ZERO))
                .collect::<Result<_, _>>()?,
        })
    }

    pub(super) fn add_constant(&mut self, cost: C) -> Result<(), ReadErrorKind> {
        self.constant = sum(self.constant.clone(), cost)?;
        Ok(())
    }

    pub(super) fn add_unary(&mut self, node: usize, costs: &[C]) -> Result<(), ReadErrorKind> {
        for (total, cost) in self.costs[node].iter_mut().zip(costs) {
            *total = sum(total.clone(), cost.clone())?;
        }
        Ok(())
    }

    /// Returns the cost vector of each node. The model has no constant, so the
    /// constant joins every option of the first node, or forms a node with one
    /// option if there are no nodes.
    pub(super) fn into_vectors(mut self) -> Result<Vec<Vec<C>>, ReadErrorKind> {
        match self.costs.first_mut() {
            Some(costs) => {
                for cost in costs {
                    *cost = sum(cost.clone(), self.constant.clone())?;
                }
            }
            None if self.constant != C::ZERO => self.costs.push(vec![self.constant]),
            None => {}
        }
        Ok(self.costs)
    }
}

/// What the constants and the unary functions of a file add up to, and the
/// highest total that the file's costs can reach.
pub(super) struct NodeCosts<C> {
    sums: CostSums<C>,
    exact: Vec<Vec<ExactTotal>>,
    /// The constants and the highest finite cost of each edge, added up, or
    /// `None` once that sum has left `i128`.
    constants_and_edges: Option<i128>,
}

impl<C: FileCost> NodeCosts<C> {
    /// Starts with a zero cost for every option of nodes with the sizes `domains`.
    pub(super) fn new(domains: &[usize]) -> Result<Self, ReadErrorKind> {
        Ok(Self {
            sums: CostSums::new(domains)?,
            exact: domains
                .iter()
                .map(|&size| filled(size, ExactTotal::Finite(0)))
                .collect::<Result<_, _>>()?,
            constants_and_edges: Some(0),
        })
    }

    /// Adds a constant, which is a table with one cell.
    pub(super) fn add_constant(&mut self, table: &Table<C>) -> Result<(), ReadErrorKind> {
        self.count_highest(highest_finite(&table.exact));
        self.sums.add_constant(table.costs[0].clone())
    }

    pub(super) fn add_unary(&mut self, node: usize, table: &Table<C>) -> Result<(), ReadErrorKind> {
        for (total, &cost) in self.exact[node].iter_mut().zip(&table.exact) {
            *total = total.plus(cost);
        }
        self.sums.add_unary(node, &table.costs)
    }

    /// Counts the highest finite cost of a constant or of one use of an edge's table.
    pub(super) fn count_highest(&mut self, highest: i128) {
        self.constants_and_edges = self.constants_and_edges.and_then(|total| total.checked_add(highest));
    }

    /// Returns the highest total that the file's costs can reach, or `None` if
    /// that total or a sum on the way to it is outside `i128`.
    pub(super) fn highest_total(&self) -> Option<i128> {
        let add_node = |total: i128, node: &Vec<ExactTotal>| total.checked_add(highest_of_node(node)?);
        self.exact.iter().try_fold(self.constants_and_edges?, add_node)
    }

    /// Returns the cost vector of each node, as [`CostSums::into_vectors`] does.
    pub(super) fn into_vectors(self) -> Result<Vec<Vec<C>>, ReadErrorKind> {
        self.sums.into_vectors()
    }
}
