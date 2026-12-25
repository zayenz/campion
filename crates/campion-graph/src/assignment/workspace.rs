//! The workspaces of both forms of input. Each owns a [`Search`], which works on
//! rows and columns with the smaller side as rows, and the buffers that translate
//! between those and the nodes of its form.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::{self, zip};

use campion_core::Cost;

use super::forced::DetourSearch;
use super::search::{Basis, Choices, Search, refill};
use super::{Assignment, AssignmentOutcome, DenseAssignment, DenseInstance, IN_RANGE, Instance, Model};
use crate::spanning::checked_total;
use crate::{EdgeId, NodeId};

/// How a solve or a re-solve of an assignment workspace ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssignmentStatus {
    /// The workspace holds a least-cost assignment and the potentials that prove it.
    Optimal,
    /// No assignment covers the smaller side, and the workspace holds a violator.
    Infeasible,
}

/// The reason a re-solve was refused: `changed` names a node that the instance does
/// not have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UnknownNode {
    pub node: NodeId,
}

impl Display for UnknownNode {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "there is no node {}", self.node.index())
    }
}

impl Error for UnknownNode {}

/// The buffers of [`minimum_assignment`](super::minimum_assignment) and its last
/// result, reused between calls, and the state that
/// [`reoptimise`](Self::reoptimise) starts from.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a graph whose
/// sides are no larger than those of one it has solved, and a result replaces the
/// one before it. After an
/// infeasible solve only [`violator`](Self::violator) has meaning, and after an
/// optimal one it is empty. Before the first solve, the results are empty. The
/// [module documentation](super#workspaces-and-reoptimisation) gives the contract of
/// a re-solve.
///
/// ```
/// use campion_graph::assignment::{AssignmentStatus, AssignmentWorkspace, Instance};
/// use campion_graph::{EdgeId, Graph, NodeId, Sides};
///
/// let graph = Graph::from_edges(4, &[0, 0, 1, 1], &[2, 3, 2, 3])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
/// let mut workspace = AssignmentWorkspace::new();
///
/// let costs = [1_i64, 2, 1, 9];
/// assert_eq!(workspace.solve(&Instance::new(&graph, &sides, &costs)?), AssignmentStatus::Optimal);
/// assert_eq!(workspace.edges(), [EdgeId::new(1), EdgeId::new(2)]);
///
/// // The edge from node 1 to node 3 gets cheaper, so the re-solve names node 1.
/// let cheaper = [1_i64, 2, 1, 0];
/// let instance = Instance::new(&graph, &sides, &cheaper)?;
/// assert_eq!(workspace.reoptimise(&instance, &[NodeId::new(1)])?, AssignmentStatus::Optimal);
/// assert_eq!(workspace.edges(), [EdgeId::new(0), EdgeId::new(3)]);
/// assert_eq!(workspace.cost(), 1);
/// assert_eq!(instance.check_potentials(workspace.edges(), workspace.potentials()), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct AssignmentWorkspace<C> {
    search: Search<C>,
    partition: Partition,
    edges: Vec<EdgeId>,
    potentials: Vec<C>,
    cost: C,
    violator: Vec<NodeId>,
    detours: DetourSearch<C>,
    /// Per edge, its forced cost, or nothing since the last solve or re-solve.
    forced_costs: Vec<C>,
}

impl<C: Cost + Copy> Default for AssignmentWorkspace<C> {
    fn default() -> Self {
        Self {
            search: Search::default(),
            partition: Partition::default(),
            edges: Vec::new(),
            potentials: Vec::new(),
            cost: C::ZERO,
            violator: Vec::new(),
            detours: DetourSearch::default(),
            forced_costs: Vec::new(),
        }
    }
}

impl<C: Cost + Copy> AssignmentWorkspace<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance` from scratch, as [`minimum_assignment`](super::minimum_assignment)
    /// does, and replaces the previous result.
    pub fn solve(&mut self, instance: &Instance<'_, C>) -> AssignmentStatus {
        self.reset(instance);
        let choices = SparseChoices {
            instance: *instance,
            partition: &self.partition,
        };
        self.search.initialise(&choices);
        let is_complete = self.search.augment_free_rows(&choices);
        self.record_result(instance, is_complete)
    }

    /// Solves `instance` again from the last result after its costs changed, with
    /// `changed` naming every node with a cost that fell or became finite, as the
    /// [module documentation](super#workspaces-and-reoptimisation) describes. If the
    /// last solve had other sides, this solves from scratch. If `changed` names a node
    /// that `instance` does not have, this returns the error and leaves the previous
    /// result in place.
    pub fn reoptimise(
        &mut self,
        instance: &Instance<'_, C>,
        changed: &[NodeId],
    ) -> Result<AssignmentStatus, UnknownNode> {
        confirm_known(changed, instance.node_count())?;
        if !self.partition.is_partition_of(instance) {
            return Ok(self.solve(instance));
        }
        let choices = SparseChoices {
            instance: *instance,
            partition: &self.partition,
        };
        let position = |node: &NodeId| self.partition.positions[node.index()] as usize;
        let is_row = |node: &&NodeId| instance.is_on_smaller_side(**node);
        let columns = changed.iter().filter(|node| !is_row(node)).map(position);
        let rows = changed.iter().filter(is_row).map(position);
        let is_complete = self.search.reoptimise(&choices, columns, rows);
        Ok(self.record_result(instance, is_complete))
    }

    /// Returns the matching and potentials of the last optimal result, which
    /// [`reoptimise_from`](Self::reoptimise_from) can start from later.
    pub(super) fn basis(&self) -> Basis<C> {
        self.search.basis()
    }

    /// Solves `instance` again from `basis` instead of from the last result, as
    /// [`reoptimise`](Self::reoptimise) does with nothing in `changed`. `basis` must be
    /// optimal for an instance with the graph and sides of the last solve, and `instance`
    /// may only raise its costs, as a subproblem that forbids some of its edges does. A
    /// basis restored onto its own instance runs no search.
    pub(super) fn reoptimise_from(&mut self, instance: &Instance<'_, C>, basis: &Basis<C>) -> AssignmentStatus {
        debug_assert!(self.partition.is_partition_of(instance));
        self.search.restore(basis);
        let choices = SparseChoices {
            instance: *instance,
            partition: &self.partition,
        };
        // The search must run before the result is recorded, because a matched edge of
        // `basis` may now be infinite, which the total would not survive.
        let is_complete = self.search.reoptimise(&choices, iter::empty(), iter::empty());
        self.record_result(instance, is_complete)
    }

    /// Computes, per edge, the least cost of a complete assignment that uses it, which
    /// [`forced_costs`](Self::forced_costs) then returns, as
    /// [Forced-pair costs](super#forced-pair-costs) describes. A self-loop, an
    /// infinite edge and an edge that no complete assignment can use get infinity, and
    /// so does every edge after an infeasible result. `instance` must be that of the
    /// last solve or re-solve. With other sides, this solves it from scratch first.
    ///
    /// ```
    /// use campion_graph::assignment::{AssignmentWorkspace, Instance};
    /// use campion_graph::{Graph, Sides};
    ///
    /// // Edges 0 and 1 join the same pair at different costs.
    /// let graph = Graph::from_edges(4, &[0, 0, 0, 1], &[2, 2, 3, 3])?;
    /// let sides = Sides::new(&graph, vec![false, false, true, true])?;
    /// let costs = [1, 4, 2, 3];
    /// let instance = Instance::new(&graph, &sides, &costs)?;
    ///
    /// let mut workspace = AssignmentWorkspace::new();
    /// workspace.solve(&instance);
    /// workspace.compute_forced_costs(&instance);
    /// // Forcing edge 2 leaves node 1 with no partner.
    /// assert_eq!(workspace.forced_costs(), [4, 7, i64::MAX, 4]);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn compute_forced_costs(&mut self, instance: &Instance<'_, C>) {
        if !self.partition.is_partition_of(instance) {
            self.solve(instance);
        }
        let Self {
            search,
            partition,
            cost,
            detours,
            forced_costs,
            ..
        } = self;
        refill(forced_costs, instance.costs.len(), C::INFINITY);
        let choices = SparseChoices {
            instance: *instance,
            partition,
        };
        detours.for_each_column(search, &choices, *cost, |column, forced| {
            // An edge crosses the sides, so its end on the larger side visits it once.
            choices.for_each_edge(partition.columns[column], |row, edge, pair_cost| {
                forced_costs[edge.index()] = forced.forced_cost(row, pair_cost);
            });
        });
    }

    /// Returns, per edge, the cost that [`compute_forced_costs`](Self::compute_forced_costs)
    /// computed, or nothing if it has not run since the last solve or re-solve.
    pub fn forced_costs(&self) -> &[C] {
        &self.forced_costs
    }

    /// Returns the chosen edges, in ascending id order, as [`Assignment::edges`]
    /// describes.
    pub fn edges(&self) -> &[EdgeId] {
        &self.edges
    }

    /// Returns, per node, its potential, which [`Instance::check_potentials`] takes as
    /// the certificate of optimality.
    pub fn potentials(&self) -> &[C] {
        &self.potentials
    }

    /// Returns the total cost of [`edges`](Self::edges), summed in ascending id order.
    pub fn cost(&self) -> C {
        self.cost
    }

    /// Returns how many nodes the searches of the last solve or re-solve scanned, as
    /// [`Assignment::scans`] describes.
    pub fn scans(&self) -> u64 {
        self.search.scans()
    }

    /// Returns how many searches the last solve or re-solve ran, whether or not they
    /// found a path. A solve from scratch runs one per node of the smaller side that
    /// the [initialisation](super#initialisation) left free, until one fails, and a
    /// re-solve one per pair that it freed.
    pub fn searches(&self) -> u64 {
        self.search.searches()
    }

    /// Returns the violator of an infeasible solve, as [`AssignmentOutcome::Infeasible`]
    /// describes.
    pub fn violator(&self) -> &[NodeId] {
        &self.violator
    }

    /// Turns the result of a solve that ended in `status` into an outcome.
    pub(super) fn into_outcome(self, status: AssignmentStatus) -> AssignmentOutcome<Assignment<C>> {
        match status {
            AssignmentStatus::Optimal => AssignmentOutcome::Optimal(Assignment {
                scans: self.scans(),
                edges: self.edges,
                potentials: self.potentials,
                cost: self.cost,
            }),
            AssignmentStatus::Infeasible => AssignmentOutcome::Infeasible {
                violator: self.violator,
            },
        }
    }

    /// Splits the nodes of `instance` by side, and sizes every buffer for it, so
    /// that a re-solve never grows one.
    fn reset(&mut self, instance: &Instance<'_, C>) {
        self.partition.split(instance);
        let Partition { rows, columns, .. } = &self.partition;
        self.search.reset(rows.len(), columns.len());
        self.edges.clear();
        self.edges.reserve(rows.len());
        self.potentials.clear();
        self.potentials.reserve(self.partition.positions.len());
        self.violator.clear();
        self.violator.reserve(rows.len());
    }

    /// Replaces the previous result with that of the search, which matched every row
    /// if `is_complete` holds, and returns its status.
    fn record_result(&mut self, instance: &Instance<'_, C>, is_complete: bool) -> AssignmentStatus {
        let Partition { rows, columns, .. } = &self.partition;
        self.edges.clear();
        self.potentials.clear();
        self.violator.clear();
        self.forced_costs.clear();
        self.cost = C::ZERO;
        if !is_complete {
            let violator = self.search.violator().iter().map(|&row| rows[row as usize]);
            self.violator.extend(violator);
            return AssignmentStatus::Infeasible;
        }

        let pairs = zip(rows, self.search.column_of_row()).map(|(&row, &column)| {
            let column = column.expect("a complete search matched every row");
            instance.cheapest_edge(row, columns[column as usize])
        });
        self.edges.extend(pairs);
        self.edges.sort_unstable();
        let costs = self.edges.iter().map(|edge| instance.costs[edge.index()]);
        self.cost = checked_total(costs).expect(IN_RANGE);

        self.potentials.resize(self.partition.positions.len(), C::ZERO);
        for (node, &potential) in zip(rows, self.search.row_potentials()) {
            self.potentials[node.index()] = potential;
        }
        for (node, &potential) in zip(columns, self.search.column_potentials()) {
            self.potentials[node.index()] = potential;
        }
        AssignmentStatus::Optimal
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Returns the cheapest edge between two matched nodes, with the lowest id on
    /// equal costs. Arcs sort by head, then id, and `min_by` keeps the first of
    /// equals. The pair is tight at this edge, so it serves the potentials.
    fn cheapest_edge(&self, row: NodeId, column: NodeId) -> EdgeId {
        let Instance { graph, costs, .. } = *self;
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

/// The buffers of [`dense_minimum_assignment`](super::dense_minimum_assignment) and
/// its last result, reused between calls, and the state that
/// [`reoptimise`](Self::reoptimise) starts from.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a matrix with no
/// more rows and no more columns than one it has solved, and a result replaces the
/// one before it. After an infeasible solve only [`violator`](Self::violator) has
/// meaning, and after an optimal one it is empty. Before the first solve, the results
/// are empty. The [module documentation](super#workspaces-and-reoptimisation) gives
/// the contract of a re-solve.
///
/// ```
/// use campion_graph::assignment::{AssignmentStatus, DenseAssignmentWorkspace, DenseInstance};
/// use campion_graph::NodeId;
///
/// let mut costs = [4, 1, 3, 2, 0, 5, 3, 2, 2];
/// let mut workspace = DenseAssignmentWorkspace::new();
/// workspace.solve(&DenseInstance::new(3, 3, &costs)?);
/// assert_eq!(workspace.columns(), [Some(1), Some(0), Some(2)]);
///
/// // Forbidding a chosen pair is a rise, which needs no declaration.
/// costs[1] = i64::MAX;
/// let instance = DenseInstance::new(3, 3, &costs)?;
/// assert_eq!(workspace.reoptimise(&instance, &[])?, AssignmentStatus::Optimal);
/// assert_eq!(workspace.cost(), 6);
///
/// // Column 2 is node 5, and a cost that falls in it needs a declaration.
/// costs[5] = -1;
/// let instance = DenseInstance::new(3, 3, &costs)?;
/// assert_eq!(workspace.reoptimise(&instance, &[NodeId::new(5)])?, AssignmentStatus::Optimal);
/// assert_eq!(workspace.columns(), [Some(0), Some(2), Some(1)]);
/// let certified = instance.check_potentials(
///     workspace.columns(),
///     workspace.row_potentials(),
///     workspace.column_potentials(),
/// );
/// assert_eq!(certified, Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct DenseAssignmentWorkspace<C> {
    search: Search<C>,
    /// How many rows the matrix of the last solve had.
    row_count: u32,
    /// How many columns the matrix of the last solve had.
    column_count: u32,
    /// The costs in column-major order, when the matrix has more rows than columns,
    /// so that the search takes its columns as rows.
    transposed: Vec<C>,
    cost: C,
    violator: Vec<NodeId>,
    detours: DetourSearch<C>,
    /// The forced cost of each pair in row-major order, or nothing since the last
    /// solve or re-solve.
    forced_costs: Vec<C>,
}

impl<C: Cost + Copy> Default for DenseAssignmentWorkspace<C> {
    fn default() -> Self {
        Self {
            search: Search::default(),
            row_count: 0,
            column_count: 0,
            transposed: Vec::new(),
            cost: C::ZERO,
            violator: Vec::new(),
            detours: DetourSearch::default(),
            forced_costs: Vec::new(),
        }
    }
}

impl<C: Cost + Copy> DenseAssignmentWorkspace<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance` from scratch, as
    /// [`dense_minimum_assignment`](super::dense_minimum_assignment) does, and replaces
    /// the previous result.
    pub fn solve(&mut self, instance: &DenseInstance<'_, C>) -> AssignmentStatus {
        let [smaller, larger] = instance.side_sizes();
        (self.row_count, self.column_count) = (instance.rows, instance.columns);
        self.search.reset(smaller as usize, larger as usize);
        self.violator.clear();
        self.violator.reserve(smaller as usize);
        let choices = oriented_choices(instance, &mut self.transposed);
        self.search.initialise(&choices);
        let is_complete = self.search.augment_free_rows(&choices);
        self.record_result(instance, is_complete)
    }

    /// Solves `instance` again from the last result after its costs changed, with
    /// `changed` naming every row and column with a cost that fell or became finite,
    /// as the [module documentation](super#workspaces-and-reoptimisation) describes.
    /// Row `r` is node `r` and column `c` is node `rows + c`. If the last solve had
    /// another shape, this solves from scratch. If `changed` names a node that
    /// `instance` does not have, this returns the error and leaves the previous result
    /// in place.
    pub fn reoptimise(
        &mut self,
        instance: &DenseInstance<'_, C>,
        changed: &[NodeId],
    ) -> Result<AssignmentStatus, UnknownNode> {
        confirm_known(changed, instance.node_count())?;
        if (instance.rows, instance.columns) != (self.row_count, self.column_count) {
            return Ok(self.solve(instance));
        }
        let is_tall = self.is_tall();
        let row_count = self.row_count as usize;
        let matrix_rows = changed
            .iter()
            .map(|node| node.index())
            .filter(|&index| index < row_count);
        let matrix_columns = changed.iter().filter_map(|node| node.index().checked_sub(row_count));
        let choices = oriented_choices(instance, &mut self.transposed);
        let is_complete = if is_tall {
            self.search.reoptimise(&choices, matrix_rows, matrix_columns)
        } else {
            self.search.reoptimise(&choices, matrix_columns, matrix_rows)
        };
        Ok(self.record_result(instance, is_complete))
    }

    /// Computes, per pair, the least cost of a complete assignment that uses it, which
    /// [`forced_costs`](Self::forced_costs) then returns, as
    /// [Forced-pair costs](super#forced-pair-costs) describes. A forbidden pair and a
    /// pair that no complete assignment can use get infinity, and so does every pair
    /// after an infeasible result. `instance` must be that of the last solve or
    /// re-solve. With another shape, this solves it from scratch first.
    pub fn compute_forced_costs(&mut self, instance: &DenseInstance<'_, C>) {
        if (instance.rows, instance.columns) != (self.row_count, self.column_count) {
            self.solve(instance);
        }
        let is_tall = self.is_tall();
        let width = self.column_count as usize;
        let Self {
            search,
            transposed,
            cost,
            detours,
            forced_costs,
            ..
        } = self;
        refill(forced_costs, instance.costs.len(), C::INFINITY);
        let choices = oriented_choices(instance, transposed);
        detours.for_each_column(search, &choices, *cost, |column, forced| {
            choices.for_each_choice_in_column(column, |row, pair_cost| {
                let (matrix_row, matrix_column) = if is_tall { (column, row) } else { (row, column) };
                forced_costs[matrix_row * width + matrix_column] = forced.forced_cost(row, pair_cost);
            });
        });
    }

    /// Returns the cost of each pair in row-major order that
    /// [`compute_forced_costs`](Self::compute_forced_costs) computed, or nothing if it
    /// has not run since the last solve or re-solve.
    pub fn forced_costs(&self) -> &[C] {
        &self.forced_costs
    }

    /// Returns, per row, its column, or `None` if it is free, as
    /// [`DenseAssignment::columns`] describes.
    pub fn columns(&self) -> &[Option<u32>] {
        if self.is_tall() {
            self.search.row_of_column()
        } else {
            self.search.column_of_row()
        }
    }

    /// Returns, per row, its potential. With
    /// [`column_potentials`](Self::column_potentials), this is the certificate that
    /// [`DenseInstance::check_potentials`] takes.
    pub fn row_potentials(&self) -> &[C] {
        if self.is_tall() {
            self.search.column_potentials()
        } else {
            self.search.row_potentials()
        }
    }

    /// Returns, per column, its potential.
    pub fn column_potentials(&self) -> &[C] {
        if self.is_tall() {
            self.search.row_potentials()
        } else {
            self.search.column_potentials()
        }
    }

    /// Returns the total cost, summed in ascending row order.
    pub fn cost(&self) -> C {
        self.cost
    }

    /// Returns how many rows or columns the searches of the last solve or re-solve
    /// scanned, as [`Assignment::scans`] describes.
    pub fn scans(&self) -> u64 {
        self.search.scans()
    }

    /// Returns how many searches the last solve or re-solve ran, as
    /// [`AssignmentWorkspace::searches`] describes.
    pub fn searches(&self) -> u64 {
        self.search.searches()
    }

    /// Returns the violator of an infeasible solve, as [`AssignmentOutcome::Infeasible`]
    /// describes.
    pub fn violator(&self) -> &[NodeId] {
        &self.violator
    }

    /// Turns the result of a solve that ended in `status` into an outcome.
    pub(super) fn into_outcome(self, status: AssignmentStatus) -> AssignmentOutcome<DenseAssignment<C>> {
        match status {
            AssignmentStatus::Optimal => AssignmentOutcome::Optimal(DenseAssignment {
                columns: self.columns().to_vec(),
                row_potentials: self.row_potentials().to_vec(),
                column_potentials: self.column_potentials().to_vec(),
                cost: self.cost,
                scans: self.scans(),
            }),
            AssignmentStatus::Infeasible => AssignmentOutcome::Infeasible {
                violator: self.violator,
            },
        }
    }

    /// Returns whether the matrix has more rows than columns, so that the search's
    /// rows are its columns.
    fn is_tall(&self) -> bool {
        self.row_count > self.column_count
    }

    /// Replaces the previous result with that of the search, which matched every row
    /// if `is_complete` holds, and returns its status.
    fn record_result(&mut self, instance: &DenseInstance<'_, C>, is_complete: bool) -> AssignmentStatus {
        self.violator.clear();
        self.forced_costs.clear();
        self.cost = C::ZERO;
        if !is_complete {
            let first = if self.is_tall() { self.row_count } else { 0 };
            let violator = self.search.violator().iter().map(|&row| NodeId::new(first + row));
            self.violator.extend(violator);
            return AssignmentStatus::Infeasible;
        }
        let chosen = self.columns().iter().enumerate().filter_map(|(row, &column)| {
            let column = column?;
            Some(instance.cost_at(row as u32, column))
        });
        self.cost = checked_total(chosen).expect(IN_RANGE);
        AssignmentStatus::Optimal
    }
}

/// Returns the choices of `instance` with the smaller side as rows. A matrix with
/// more rows than columns is transposed into `transposed` first.
fn oriented_choices<'a, C: Cost + Copy>(
    instance: &DenseInstance<'a, C>,
    transposed: &'a mut Vec<C>,
) -> DenseChoices<'a, C> {
    if instance.rows <= instance.columns {
        return DenseChoices::new(instance.costs, instance.rows, instance.columns);
    }
    instance.transpose_into(transposed);
    DenseChoices::new(transposed, instance.columns, instance.rows)
}

/// Confirms that every node of `changed` is below `node_count`.
fn confirm_known(changed: &[NodeId], node_count: u32) -> Result<(), UnknownNode> {
    match changed.iter().find(|node| node.index() >= node_count as usize) {
        Some(&node) => Err(UnknownNode { node }),
        None => Ok(()),
    }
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

impl<C: Cost + Copy> Choices<C> for DenseChoices<'_, C> {
    fn for_each_choice(&self, row: usize, mut visit: impl FnMut(usize, C)) {
        let costs = &self.costs[row * self.columns..(row + 1) * self.columns];
        for (column, &cost) in costs.iter().enumerate() {
            if !cost.is_infinite() {
                visit(column, cost);
            }
        }
    }

    fn for_each_choice_in_column(&self, column: usize, mut visit: impl FnMut(usize, C)) {
        for row in 0..self.rows {
            let cost = self.costs[row * self.columns + column];
            if !cost.is_infinite() {
                visit(row, cost);
            }
        }
    }

    fn cheapest_cost(&self, row: usize, column: usize) -> Option<C> {
        let cost = self.costs[row * self.columns + column];
        (!cost.is_infinite()).then_some(cost)
    }
}

/// The nodes of a graph, numbered within their sides.
#[derive(Debug, Clone, Default)]
struct Partition {
    /// The nodes of the smaller side, in ascending id order.
    rows: Vec<NodeId>,
    /// The nodes of the larger side, in ascending id order.
    columns: Vec<NodeId>,
    /// Per node, its index in `rows` or in `columns`.
    positions: Vec<u32>,
}

impl Partition {
    /// Replaces the partition with that of `instance`. Each side reserves its limit,
    /// so that another split of as many nodes never grows it.
    fn split<C: Cost + Copy>(&mut self, instance: &Instance<'_, C>) {
        let node_count = instance.node_count() as usize;
        self.rows.clear();
        self.rows.reserve(node_count / 2);
        self.columns.clear();
        self.columns.reserve(node_count);
        self.positions.clear();
        for node in (0..instance.node_count()).map(NodeId::new) {
            let side = if instance.is_on_smaller_side(node) {
                &mut self.rows
            } else {
                &mut self.columns
            };
            self.positions.push(side.len() as u32);
            side.push(node);
        }
    }

    /// Returns whether `instance` has the sides of this partition.
    fn is_partition_of<C: Cost + Copy>(&self, instance: &Instance<'_, C>) -> bool {
        let [smaller, _] = instance.side_sizes();
        self.positions.len() == instance.node_count() as usize
            && self.rows.len() == smaller as usize
            && self.rows.iter().all(|&node| instance.is_on_smaller_side(node))
    }
}

/// The edges of a graph between nodes numbered by a [`Partition`], with self-loops
/// and infinite edges skipped.
struct SparseChoices<'a, C> {
    instance: Instance<'a, C>,
    partition: &'a Partition,
}

impl<C: Cost + Copy> SparseChoices<'_, C> {
    /// Calls `visit` with the neighbour's position within its side, the edge and the
    /// cost of each finite edge of `node` other than a self-loop.
    fn for_each_edge(&self, node: NodeId, mut visit: impl FnMut(usize, EdgeId, C)) {
        let Instance { graph, costs, .. } = self.instance;
        for &arc in graph.arcs(node) {
            let (head, edge) = (graph.head(arc), arc.edge());
            let cost = costs[edge.index()];
            if head != node && !cost.is_infinite() {
                visit(self.partition.positions[head.index()] as usize, edge, cost);
            }
        }
    }
}

impl<C: Cost + Copy> Choices<C> for SparseChoices<'_, C> {
    fn for_each_choice(&self, row: usize, mut visit: impl FnMut(usize, C)) {
        self.for_each_edge(self.partition.rows[row], |column, _, cost| visit(column, cost));
    }

    fn for_each_choice_in_column(&self, column: usize, mut visit: impl FnMut(usize, C)) {
        self.for_each_edge(self.partition.columns[column], |row, _, cost| visit(row, cost));
    }

    fn cheapest_cost(&self, row: usize, column: usize) -> Option<C> {
        let Instance { graph, costs, .. } = self.instance;
        let column = self.partition.columns[column];
        let between = graph
            .arcs(self.partition.rows[row])
            .iter()
            .filter(|&&arc| graph.head(arc) == column);
        let finite = between
            .map(|arc| costs[arc.edge().index()])
            .filter(|cost| !cost.is_infinite());
        finite.fold(None, |cheapest, cost| match cheapest {
            Some(lowest) if lowest <= cost => Some(lowest),
            _ => Some(cost),
        })
    }
}
