//! Minimum-cost assignment.
//!
//! An assignment is a matching of a bipartite graph that covers every node of its
//! smaller side, and this module finds one of least total cost. With equal sides
//! it is a perfect matching. On a tie, the left side, or the matrix rows, count as
//! the smaller side.
//!
//! There are two forms of input. [`minimum_assignment`] takes a [`Graph`], its
//! [`Sides`] and a cost per [`EdgeId`], which suits sparse problems.
//! [`dense_minimum_assignment`] takes a row-major matrix of costs. Matrix row `r` is
//! then node `r` and matrix column `c` is node `rows + c`, and a witness or a
//! [`Violation`] uses those numbers, so both forms share [`AssignmentOutcome`] and
//! [`Violation`]. Any [`Cost`] type serves, and costs may be negative.
//!
//! - An infinite cost forbids its pair, so the pair is absent.
//! - NaN and negative infinity are refused as [`AssignmentError::InvalidCost`], even
//!   on a self-loop.
//! - A self-loop is inert and is never chosen.
//! - Parallel edges stay distinct, and a result names the cheapest of a pair's
//!   edges, with the lowest id on equal costs.
//! - Zero nodes on either side give an optimal result with no pairs and cost zero.
//! - If no assignment covers the smaller side, the outcome is
//!   [`AssignmentOutcome::Infeasible`], so a node of that side with no finite edge
//!   gives that outcome.
//!
//! The result is a function of the input, so a repeated call returns the same
//! result. Permuting the edges can change which of several optimal assignments
//! comes back. With `i64` the cost stays the same. With `f64` it can differ by
//! rounding, because totals are summed in id or row order.
//!
//! These solves run to completion, so they take no limits.
//!
//! # The algorithm
//!
//! One shortest augmenting path search per node of the smaller side, on reduced
//! costs, with no initialisation phase. Each search keeps a list of the columns it
//! has reached, so dense and sparse input share one loop. For r nodes on the smaller
//! side and c on the larger, this takes O(r²c) time on a matrix, and O(r(m + rc)) on a
//! graph of m edges. A search that fails gives the Hall violator of an infeasible
//! outcome at no extra cost. Negative costs need no shift, and no step recurses.
//!
//! The structure follows SciPy's `rectangular_lsap.cpp`, the form without
//! initialisation that Crouse describes, with a list of reached columns in place of
//! its list of remaining ones. A matrix with more rows than columns is transposed
//! first, as SciPy does.
//!
//! - D. F. Crouse, On implementing 2D rectangular assignment algorithms, IEEE
//!   Transactions on Aerospace and Electronic Systems 52(4), 2016.
//! - R. Jonker and A. Volgenant, A shortest augmenting path algorithm for dense and
//!   sparse linear assignment problems, Computing 38(4), 1987.
//!
//! # Range
//!
//! [`Cost::plus`] saturates, so entry refuses costs that could reach the end of the
//! range, as [`AssignmentError::Overflow`], even when the optimum would fit. With r
//! nodes on the smaller side and M the largest magnitude of a finite cost, kM must
//! stay finite, where k is 16r rounded up to a power of two. So the largest `i64`
//! magnitude accepted is 2⁵⁹ − 1 for one node, 2⁵⁷ − 1 for three and 2⁵⁶ − 1 for
//! eight. The factor of r is real, because potentials can reach 2rM. Infinite costs
//! and self-loops do not count towards M.
//!
//! # `f64`
//!
//! The search uses no tolerance, so it always terminates, and the result is a
//! complete assignment. Rounding may leave it suboptimal. Integer costs stay exact
//! while kM, with k and M as above, is below 2⁵³, because every intermediate value
//! is then an integer that `f64` represents exactly.
//!
//! # Checking
//!
//! [`Instance`] and [`DenseInstance`] read the raw input and share nothing with the
//! search. Their [`SolutionChecker`](campion_core::SolutionChecker) implementations
//! confirm that a claim is a complete assignment of the claimed cost, and they do
//! **not** prove it optimal. [`Instance::check_potentials`] and
//! [`DenseInstance::check_potentials`] do prove that, given the potentials of a
//! result. With p the potential of a node, they require:
//!
//! 1. p(a) + p(b) ≤ c on every pair of nodes a and b with a finite cost c, parallel
//!    edges included.
//! 2. p(a) + p(b) = c on every chosen pair.
//! 3. If the sides differ in size, p ≤ 0 on every node of the larger side, and p = 0
//!    on every free node of that side.
//!
//! Write u for the potentials of the smaller side and v for those of the larger.
//! Any complete assignment A then costs at least Σu plus the v of the nodes it uses,
//! by condition 1, which is at least Σu + Σv, because v ≤ 0. The chosen assignment
//! costs exactly Σu + Σv, by conditions 2 and 3. Conditions 1 and 2 alone do not
//! prove a rectangular claim, because a free node could hold a negative potential
//! that A never pays. With equal sides no node is free and every v is paid, so
//! condition 3 is skipped, and a certificate shifted by a constant passes.
//!
//! `check_violator` proves an infeasible outcome: its nodes must be distinct, on the
//! smaller side, and have fewer neighbours than members. The side matters, because
//! the larger side need not be covered.
//!
//! These checks are exact on `i64`. With `f64` they round too, so they are advisory:
//! they can refuse a good result, and they can accept a bad one, because potentials
//! of 2¹⁰⁰ hide every cost in the rounding. They are a proof only when the costs, the
//! potentials and their sums are integers below 2⁵³.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::spanning::checked_total;
use crate::{EdgeId, Graph, NodeId, Sides, SidesError, View};

mod check;
mod search;

pub use check::Violation;
use search::{Choices, Duals};

/// Why a complete assignment's total cannot overflow.
const IN_RANGE: &str = "the range check on entry covers the total of a complete assignment";

/// An optimal assignment of a [`Graph`].
#[derive(Debug, Clone, PartialEq)]
pub struct Assignment<C> {
    /// The chosen edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// Per node, its potential, which [`Instance::check_potentials`] takes as the
    /// certificate of optimality.
    pub potentials: Vec<C>,
    /// The total cost of `edges`, summed in ascending id order.
    pub cost: C,
    /// How many nodes the searches scanned. Each search scans at least one, so a
    /// higher count than the smaller side's size means that searches displaced
    /// earlier choices.
    pub scans: u64,
}

/// An optimal assignment of a cost matrix.
#[derive(Debug, Clone, PartialEq)]
pub struct DenseAssignment<C> {
    /// Per row, its column, or `None` if it is free, which happens only when there
    /// are more rows than columns.
    pub columns: Vec<Option<u32>>,
    /// Per row, its potential. With `column_potentials`, this is the certificate
    /// that [`DenseInstance::check_potentials`] takes.
    pub row_potentials: Vec<C>,
    /// Per column, its potential.
    pub column_potentials: Vec<C>,
    /// The total cost, summed in ascending row order.
    pub cost: C,
    /// How many rows or columns the searches scanned, as [`Assignment::scans`]
    /// describes.
    pub scans: u64,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum AssignmentOutcome<A> {
    /// A least-cost assignment.
    Optimal(A),
    /// No assignment covers the smaller side. `violator` holds nodes of that side,
    /// in ascending id order, with fewer neighbours than members.
    Infeasible { violator: Vec<NodeId> },
}

/// Finds a least-cost assignment of `graph`, as the [module documentation](self)
/// describes. `costs` has one cost per edge, indexed by [`EdgeId`].
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, Instance, minimum_assignment};
/// use campion_graph::{EdgeId, Graph, NodeId, Sides};
///
/// // Both left nodes prefer right node 2, and node 0 loses the least by moving.
/// let graph = Graph::from_edges(4, &[0, 0, 1, 1], &[2, 3, 2, 3])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
/// let costs = [1, 2, 1, 9];
///
/// let AssignmentOutcome::Optimal(found) = minimum_assignment(&graph, &sides, &costs)? else {
///     panic!("the graph has a perfect matching");
/// };
/// assert_eq!(found.edges, [EdgeId::new(1), EdgeId::new(2)]);
/// assert_eq!(found.cost, 3);
///
/// let instance = Instance::new(&graph, &sides, &costs)?;
/// assert_eq!(instance.check_potentials(&found.edges, &found.potentials), Ok(()));
///
/// // Without its finite edges, node 1 has no partner.
/// let forbidden = [1, 2, i64::MAX, i64::MAX];
/// assert_eq!(
///     minimum_assignment(&graph, &sides, &forbidden)?,
///     AssignmentOutcome::Infeasible { violator: vec![NodeId::new(1)] },
/// );
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_assignment<C: Cost>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
) -> Result<AssignmentOutcome<Assignment<C>>, AssignmentError> {
    let choices = SparseChoices::new(Instance::new(graph, sides, costs)?);
    let solved = search::solve(&choices);
    Ok(outcome_of(
        solved,
        |duals| choices.assignment_of(duals),
        |row| choices.rows[row as usize],
    ))
}

/// Finds a least-cost assignment of a matrix, as the [module documentation](self)
/// describes. `costs` holds `rows * columns` costs in row-major order.
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, DenseInstance, dense_minimum_assignment};
///
/// let costs = [4, 1, 3, 2, 0, 5, 3, 2, 2];
///
/// let AssignmentOutcome::Optimal(found) = dense_minimum_assignment(3, 3, &costs)? else {
///     panic!("every pair is allowed");
/// };
/// assert_eq!(found.columns, [Some(1), Some(0), Some(2)]);
/// assert_eq!(found.cost, 5);
///
/// let instance = DenseInstance::new(3, 3, &costs)?;
/// let certified = instance.check_potentials(&found.columns, &found.row_potentials, &found.column_potentials);
/// assert_eq!(certified, Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn dense_minimum_assignment<C: Cost>(
    rows: u32,
    columns: u32,
    costs: &[C],
) -> Result<AssignmentOutcome<DenseAssignment<C>>, AssignmentError> {
    let instance = DenseInstance::new(rows, columns, costs)?;
    Ok(if rows <= columns {
        let solved = search::solve(&DenseChoices::new(costs, rows, columns));
        outcome_of(solved, |duals| instance.assignment_of_wide(duals), NodeId::new)
    } else {
        let solved = search::solve(&DenseChoices::new(&instance.transposed(), columns, rows));
        outcome_of(
            solved,
            |duals| instance.assignment_of_tall(duals),
            |column| NodeId::new(rows + column),
        )
    })
}

/// Returns the outcome of a solve, with `node_of` naming the rows of a failed search.
fn outcome_of<C, A>(
    solved: Result<Duals<C>, Vec<u32>>,
    assignment_of: impl FnOnce(Duals<C>) -> A,
    node_of: impl Fn(u32) -> NodeId,
) -> AssignmentOutcome<A> {
    match solved {
        Ok(duals) => AssignmentOutcome::Optimal(assignment_of(duals)),
        Err(rows) => AssignmentOutcome::Infeasible {
            violator: rows.into_iter().map(node_of).collect(),
        },
    }
}

/// A bipartite graph with validated costs, which is the model that a claimed
/// assignment is checked against.
///
/// It borrows all three, so one graph can serve many costings. The adapter in
/// `runner` uses the file's owned `Assignment`, because a runner instance cannot
/// borrow.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a, C> {
    graph: &'a Graph,
    sides: &'a Sides,
    costs: &'a [C],
    /// How many nodes are on the right side.
    right: u32,
}

impl<'a, C: Cost> Instance<'a, C> {
    /// Checks that `sides` fits `graph`, and that `costs` holds one valid cost per
    /// edge, all of them in the range the [module documentation](self#range) gives.
    pub fn new(graph: &'a Graph, sides: &'a Sides, costs: &'a [C]) -> Result<Self, AssignmentError> {
        sides.confirm_fits(graph, View::ALL)?;
        confirm_costs(u64::from(graph.edge_count()), costs)?;
        let right = (0..graph.node_count())
            .filter(|&node| sides.is_right(NodeId::new(node)))
            .count() as u32;
        let instance = Self {
            graph,
            sides,
            costs,
            right,
        };
        confirm_range(instance.side_sizes()[0], instance.pairs().map(|pair| pair.cost))?;
        Ok(instance)
    }

    /// Returns whether the right side is the smaller side, which a tie leaves on the
    /// left.
    fn is_right_smaller(&self) -> bool {
        self.right < self.graph.node_count() - self.right
    }

    /// Returns the pair of an edge with these ends, on either side.
    fn pair_of(&self, [first, second]: [NodeId; 2], cost: C) -> Pair<C> {
        let ends = if self.is_on_smaller_side(first) {
            [first, second]
        } else {
            [second, first]
        };
        Pair { ends, cost }
    }
}

impl<C: Cost> Model<C> for Instance<'_, C> {
    fn side_sizes(&self) -> [u32; 2] {
        let (right, left) = (self.right, self.graph.node_count() - self.right);
        [right.min(left), right.max(left)]
    }

    fn is_on_smaller_side(&self, node: NodeId) -> bool {
        self.sides.is_right(node) == self.is_right_smaller()
    }

    fn pairs(&self) -> impl Iterator<Item = Pair<C>> {
        zip(self.graph.edges(), self.costs)
            .filter(|&(&[first, second], cost)| first != second && !cost.is_infinite())
            .map(|(&ends, &cost)| self.pair_of(ends, cost))
    }
}

/// A cost matrix with validated costs, which is the model that a claimed assignment
/// is checked against. Row `r` is node `r` and column `c` is node `rows + c`.
#[derive(Debug, Clone, Copy)]
pub struct DenseInstance<'a, C> {
    rows: u32,
    columns: u32,
    costs: &'a [C],
}

impl<'a, C: Cost> DenseInstance<'a, C> {
    /// Checks that rows and columns together fit the `u32` range of node ids, and
    /// that `costs` holds one valid cost per pair in row-major order, all of them in
    /// the range the [module documentation](self#range) gives.
    pub fn new(rows: u32, columns: u32, costs: &'a [C]) -> Result<Self, AssignmentError> {
        let requested = u64::from(rows) + u64::from(columns);
        if u32::try_from(requested).is_err() {
            return Err(AssignmentError::TooManyNodes { requested });
        }
        confirm_costs(u64::from(rows) * u64::from(columns), costs)?;
        let finite = costs.iter().copied().filter(|cost| !cost.is_infinite());
        confirm_range(rows.min(columns), finite)?;
        Ok(Self { rows, columns, costs })
    }

    fn cost_at(&self, row: u32, column: u32) -> C {
        self.costs[row as usize * self.columns as usize + column as usize]
    }

    /// Returns the pair of a row and a column, whatever its cost.
    fn pair_at(&self, row: u32, column: u32) -> Pair<C> {
        let (row_node, column_node) = (NodeId::new(row), NodeId::new(self.rows + column));
        Pair {
            ends: if self.rows <= self.columns {
                [row_node, column_node]
            } else {
                [column_node, row_node]
            },
            cost: self.cost_at(row, column),
        }
    }

    /// Returns the costs in column-major order. One copy is cheap against the
    /// strided scans that it saves.
    fn transposed(&self) -> Vec<C> {
        (0..self.columns)
            .flat_map(|column| (0..self.rows).map(move |row| self.cost_at(row, column)))
            .collect()
    }

    /// Returns the assignment of duals whose rows are the matrix rows.
    fn assignment_of_wide(&self, duals: Duals<C>) -> DenseAssignment<C> {
        let columns = duals.column_of_row.into_iter().map(Some).collect();
        self.assignment_of(columns, duals.row_potentials, duals.column_potentials, duals.scans)
    }

    /// Returns the assignment of duals whose rows are the matrix columns.
    fn assignment_of_tall(&self, duals: Duals<C>) -> DenseAssignment<C> {
        self.assignment_of(
            duals.row_of_column,
            duals.column_potentials,
            duals.row_potentials,
            duals.scans,
        )
    }

    fn assignment_of(
        &self,
        columns: Vec<Option<u32>>,
        row_potentials: Vec<C>,
        column_potentials: Vec<C>,
        scans: u64,
    ) -> DenseAssignment<C> {
        let chosen = columns.iter().enumerate().filter_map(|(row, &column)| {
            let column = column?;
            Some(self.cost_at(row as u32, column))
        });
        let cost = checked_total(chosen).expect(IN_RANGE);
        DenseAssignment {
            columns,
            row_potentials,
            column_potentials,
            cost,
            scans,
        }
    }
}

impl<C: Cost> Model<C> for DenseInstance<'_, C> {
    fn side_sizes(&self) -> [u32; 2] {
        [self.rows.min(self.columns), self.rows.max(self.columns)]
    }

    fn is_on_smaller_side(&self, node: NodeId) -> bool {
        (node.index() < self.rows as usize) == (self.rows <= self.columns)
    }

    fn pairs(&self) -> impl Iterator<Item = Pair<C>> {
        (0..self.rows)
            .flat_map(move |row| (0..self.columns).map(move |column| self.pair_at(row, column)))
            .filter(|pair| !pair.cost.is_infinite())
    }
}

/// What the checkers and the oracles read of either form of instance.
pub(crate) trait Model<C> {
    /// Returns the sizes of the smaller side and of the larger side.
    fn side_sizes(&self) -> [u32; 2];

    /// Returns whether `node`, which must exist, is on the side that has to be
    /// covered.
    fn is_on_smaller_side(&self, node: NodeId) -> bool;

    /// Returns every pair that an assignment may use. A self-loop and an infinite
    /// cost are not pairs, and parallel edges are one pair each.
    fn pairs(&self) -> impl Iterator<Item = Pair<C>>;

    fn node_count(&self) -> u32 {
        let [smaller, larger] = self.side_sizes();
        smaller + larger
    }
}

/// A pair that an assignment may use.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Pair<C> {
    /// The end on the smaller side, then the end on the larger side.
    pub ends: [NodeId; 2],
    pub cost: C,
}

/// The rows of a matrix, with an infinite cost skipped.
struct DenseChoices<'a, C> {
    costs: &'a [C],
    rows: usize,
    columns: usize,
}

impl<'a, C> DenseChoices<'a, C> {
    fn new(costs: &'a [C], rows: u32, columns: u32) -> Self {
        Self {
            costs,
            rows: rows as usize,
            columns: columns as usize,
        }
    }
}

impl<C: Cost> Choices<C> for DenseChoices<'_, C> {
    fn row_count(&self) -> usize {
        self.rows
    }

    fn column_count(&self) -> usize {
        self.columns
    }

    fn for_each_choice(&self, row: usize, mut visit: impl FnMut(usize, C)) {
        let costs = &self.costs[row * self.columns..(row + 1) * self.columns];
        for (column, &cost) in costs.iter().enumerate() {
            if !cost.is_infinite() {
                visit(column, cost);
            }
        }
    }
}

/// The nodes of a graph, numbered within their sides, with self-loops and infinite
/// edges skipped.
struct SparseChoices<'a, C> {
    instance: Instance<'a, C>,
    /// The nodes of the smaller side, in ascending id order.
    rows: Vec<NodeId>,
    /// The nodes of the larger side, in ascending id order.
    columns: Vec<NodeId>,
    /// Per node, its index in `rows` or in `columns`.
    positions: Vec<u32>,
}

impl<'a, C: Cost> SparseChoices<'a, C> {
    fn new(instance: Instance<'a, C>) -> Self {
        let (rows, columns): (Vec<NodeId>, Vec<NodeId>) = (0..instance.graph.node_count())
            .map(NodeId::new)
            .partition(|&node| instance.is_on_smaller_side(node));
        let mut positions = vec![0; instance.graph.node_count() as usize];
        for side in [&rows, &columns] {
            for (position, node) in side.iter().enumerate() {
                positions[node.index()] = position as u32;
            }
        }
        Self {
            instance,
            rows,
            columns,
            positions,
        }
    }

    fn assignment_of(&self, duals: Duals<C>) -> Assignment<C> {
        let mut edges: Vec<EdgeId> = zip(&self.rows, &duals.column_of_row)
            .map(|(&row, &column)| self.cheapest_edge(row, self.columns[column as usize]))
            .collect();
        edges.sort_unstable();
        let costs = self.instance.costs;
        let cost = checked_total(edges.iter().map(|edge| costs[edge.index()])).expect(IN_RANGE);

        let mut potentials = vec![C::ZERO; self.positions.len()];
        for (node, potential) in zip(&self.rows, duals.row_potentials) {
            potentials[node.index()] = potential;
        }
        for (node, potential) in zip(&self.columns, duals.column_potentials) {
            potentials[node.index()] = potential;
        }
        Assignment {
            edges,
            potentials,
            cost,
            scans: duals.scans,
        }
    }

    /// Returns the cheapest edge between two matched nodes, with the lowest id on
    /// equal costs. Arcs sort by head, then id, and `min_by` keeps the first of
    /// equals. The pair is tight at this edge, so it serves the potentials.
    fn cheapest_edge(&self, row: NodeId, column: NodeId) -> EdgeId {
        let Instance { graph, costs, .. } = self.instance;
        graph
            .arcs(row)
            .iter()
            .filter(|&&arc| graph.head(arc) == column)
            .map(|arc| arc.edge())
            .min_by(|first, second| {
                costs[first.index()]
                    .partial_cmp(&costs[second.index()])
                    .expect("the order is total on validated costs")
            })
            .expect("the search matched these nodes along an edge")
    }
}

impl<C: Cost> Choices<C> for SparseChoices<'_, C> {
    fn row_count(&self) -> usize {
        self.rows.len()
    }

    fn column_count(&self) -> usize {
        self.columns.len()
    }

    fn for_each_choice(&self, row: usize, mut visit: impl FnMut(usize, C)) {
        let Instance { graph, costs, .. } = self.instance;
        let node = self.rows[row];
        for &arc in graph.arcs(node) {
            let (head, cost) = (graph.head(arc), costs[arc.edge().index()]);
            if head != node && !cost.is_infinite() {
                visit(self.positions[head.index()] as usize, cost);
            }
        }
    }
}

/// Confirms that `costs` holds `expected` valid costs.
fn confirm_costs<C: Cost>(expected: u64, costs: &[C]) -> Result<(), AssignmentError> {
    if costs.len() as u64 != expected {
        return Err(AssignmentError::CostCount {
            expected,
            costs: costs.len(),
        });
    }
    match costs.iter().position(|cost| !cost.is_valid()) {
        Some(position) => Err(AssignmentError::InvalidCost { position }),
        None => Ok(()),
    }
}

/// Refuses finite `costs` whose arithmetic could saturate, with `rows` nodes on the
/// smaller side.
///
/// With M the largest magnitude, an alternating path visits at most r rows, so its
/// raw cost, forward edges minus matched edges, is at most (2r − 1)M in magnitude.
/// Write D for −v, which is never negative. Since a search's first row has u = 0, a
/// distance is the raw cost of its path plus D. After a search, a scanned column has
/// D equal to the raw cost of the sink's path minus that of its own. That does not
/// depend on its earlier value, so D ≤ (4r − 2)M at all times. A matched row has
/// u = c + v, so |u| ≤ (4r − 1)M. Distances are at most (6r − 3)M, and the largest
/// intermediate is `base.plus(cost)`, at most (10r − 3)M. Stage updates and the total,
/// at most rM, are smaller. So all values stay below 16rM.
fn confirm_range<C: Cost>(rows: u32, costs: impl Iterator<Item = C>) -> Result<(), AssignmentError> {
    if fits_range(rows, costs) {
        Ok(())
    } else {
        Err(AssignmentError::Overflow)
    }
}

/// Returns whether kM stays finite, for M the largest magnitude of the finite `costs`
/// and k the product of 16 and `count`, rounded up to a power of two. [`Cost`] has no
/// multiplication, so this doubles M.
pub(crate) fn fits_range<C: Cost>(count: u32, costs: impl Iterator<Item = C>) -> bool {
    let mut limit = costs
        .map(magnitude)
        .fold(C::ZERO, |largest, cost| if cost > largest { cost } else { largest });
    let doublings = (16 * u64::from(count.max(1))).next_power_of_two().ilog2();
    for _ in 0..doublings {
        limit = limit.plus(limit);
    }
    !limit.is_infinite()
}

/// Returns the magnitude of a finite cost. With `i64` that is infinite for `i64::MIN`
/// and `-i64::MAX`, which have no finite magnitude.
pub(crate) fn magnitude<C: Cost>(cost: C) -> C {
    if cost < C::ZERO { C::ZERO.minus(cost) } else { cost }
}

/// The reason an assignment could not be computed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentError {
    /// The slice does not have the `expected` number of costs.
    CostCount { expected: u64, costs: usize },
    /// The cost at this position of the slice is NaN or negative infinity.
    InvalidCost { position: usize },
    /// The sides do not fit the graph.
    Sides(SidesError),
    /// Rows and columns together exceed the `u32` range of node ids.
    TooManyNodes { requested: u64 },
    /// Costs are too large for the arithmetic to stay clear of saturation, as the
    /// [module documentation](self#range) describes.
    Overflow,
}

impl From<SidesError> for AssignmentError {
    fn from(error: SidesError) -> Self {
        Self::Sides(error)
    }
}

impl Display for AssignmentError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::CostCount { expected, costs } => write!(formatter, "expected {expected} costs but got {costs}"),
            Self::InvalidCost { position } => write!(formatter, "the cost at position {position} is invalid"),
            Self::Sides(error) => error.fmt(formatter),
            Self::TooManyNodes { requested } => write!(formatter, "{requested} nodes exceed the limit of node ids"),
            Self::Overflow => write!(
                formatter,
                "the costs are too large, so sums could overflow the cost type"
            ),
        }
    }
}

impl Error for AssignmentError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Sides(error) => Some(error),
            Self::CostCount { .. } | Self::InvalidCost { .. } | Self::TooManyNodes { .. } | Self::Overflow => None,
        }
    }
}
