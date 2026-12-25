use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter;

use campion_core::{Cost, Direction, SolutionChecker};

use super::{DenseInstance, IN_RANGE, Instance, Model, Pair, magnitude};
use crate::spanning::checked_total;
use crate::{EdgeId, NodeId};

/// Decides whether a claimed set of edges is a complete assignment, and returns its
/// cost, summed in ascending id order as the solver sums it. This does not prove
/// the assignment optimal: see [`Instance::check_potentials`] for what does.
impl<C: Cost + Copy> SolutionChecker for Instance<'_, C> {
    type Cost = C;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, edges: &Vec<EdgeId>) -> Result<C, Violation> {
        let chosen = self.chosen_pairs(edges)?;
        confirm_complete(self, &chosen)?;
        Ok(total_of(&chosen))
    }
}

/// Decides whether a claimed column per row is a complete assignment, and returns
/// its cost, summed in ascending row order as the solver sums it. This does not
/// prove the assignment optimal: see [`DenseInstance::check_potentials`] for what
/// does.
impl<C: Cost + Copy> SolutionChecker for DenseInstance<'_, C> {
    type Cost = C;
    type Assignment = Vec<Option<u32>>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, columns: &Vec<Option<u32>>) -> Result<C, Violation> {
        let chosen = self.chosen_pairs(columns)?;
        confirm_complete(self, &chosen)?;
        Ok(total_of(&chosen))
    }
}

impl<C: Cost + Copy> Instance<'_, C> {
    /// Checks that `edges` is an optimal assignment, with `potentials`, one per
    /// node, as the certificate. The [module documentation](super#checking) gives
    /// the conditions and says why they suffice. On `i64` this is a proof, and on
    /// `f64` only when the arithmetic is exact, as that documentation says.
    ///
    /// ```
    /// use campion_graph::assignment::Instance;
    /// use campion_graph::{EdgeId, Graph, NodeId, Sides};
    ///
    /// let graph = Graph::from_edges(3, &[0, 0], &[1, 2])?;
    /// let sides = Sides::new(&graph, vec![false, true, true])?;
    /// let costs = [5_i64, 1];
    /// let instance = Instance::new(&graph, &sides, &costs)?;
    ///
    /// assert_eq!(instance.check_potentials(&[EdgeId::new(1)], &[1, 0, 0]), Ok(()));
    /// assert!(instance.check_potentials(&[EdgeId::new(0)], &[5, 0, -4]).is_err());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_potentials(&self, edges: &[EdgeId], potentials: &[C]) -> Result<(), Violation> {
        let chosen = self.chosen_pairs(edges)?;
        let is_used = confirm_complete(self, &chosen)?;
        confirm_potential_count(self.node_count(), potentials)?;
        confirm_optimal(self, &chosen, &is_used, potentials)
    }

    /// Proves that no complete assignment exists, with `violator` as the witness:
    /// distinct nodes of the smaller side with fewer neighbours than members.
    pub fn check_violator(&self, violator: &[NodeId]) -> Result<(), Violation> {
        confirm_violator(self, violator, self.pairs())
    }

    /// Checks that `edges` is a bottleneck assignment, with `violator` as the certificate
    /// that no smaller largest cost is possible, and returns its bottleneck, the largest
    /// cost of `edges`. `edges` must be a complete assignment, and `violator` distinct
    /// nodes of the smaller side with fewer neighbours than members along the pairs that
    /// cost less than the bottleneck. With no node on the smaller side, `edges` and
    /// `violator` must be empty, and the bottleneck is zero. The
    /// [module documentation](super#bottleneck-assignment) says why this suffices. Only
    /// comparisons touch the costs, so it is a proof with `f64` too.
    ///
    /// ```
    /// use campion_graph::assignment::{Instance, Violation};
    /// use campion_graph::{EdgeId, Graph, NodeId, Sides};
    ///
    /// let graph = Graph::from_edges(3, &[0, 0], &[1, 2])?;
    /// let sides = Sides::new(&graph, vec![false, true, true])?;
    /// let costs = [5_i64, 1];
    /// let instance = Instance::new(&graph, &sides, &costs)?;
    ///
    /// // No pair costs less than 1, so node 0 has no neighbour along them.
    /// assert_eq!(instance.check_bottleneck(&[EdgeId::new(1)], &[NodeId::new(0)]), Ok(1));
    /// // Edge 1 costs less than 5, so it gives node 0 a neighbour.
    /// assert_eq!(
    ///     instance.check_bottleneck(&[EdgeId::new(0)], &[NodeId::new(0)]),
    ///     Err(Violation::EnoughNeighbours { neighbours: 1, nodes: 1 }),
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_bottleneck(&self, edges: &[EdgeId], violator: &[NodeId]) -> Result<C, Violation> {
        let chosen = self.chosen_pairs(edges)?;
        confirm_complete(self, &chosen)?;
        let largest = chosen
            .iter()
            .map(|pair| pair.cost)
            .reduce(|largest, cost| if cost > largest { cost } else { largest });
        let Some(bottleneck) = largest else {
            // No node needs a pair. Every node of a violator is then unknown or off the
            // smaller side, so `confirm_violator` refuses any that is not empty.
            if !violator.is_empty() {
                confirm_violator(self, violator, iter::empty())?;
            }
            return Ok(C::ZERO);
        };
        let cheaper = self.pairs().filter(|pair| pair.cost < bottleneck);
        confirm_violator(self, violator, cheaper)?;
        Ok(bottleneck)
    }

    /// Checks that `assignments` are complete assignments, distinct as sets of edges and
    /// in non-decreasing order of cost, and returns their costs, each summed in ascending
    /// id order as the solver sums it. This does **not** prove them the cheapest, as the
    /// [module documentation](super#k-best-assignments) says. With `f64` the order is
    /// that of the rounded sums.
    ///
    /// ```
    /// use campion_graph::assignment::{Instance, KBestViolation};
    /// use campion_graph::{EdgeId, Graph, Sides};
    ///
    /// // Edges 0 and 1 join the same pair at different costs.
    /// let graph = Graph::from_edges(2, &[0, 0], &[1, 1])?;
    /// let sides = Sides::new(&graph, vec![false, true])?;
    /// let costs = [1_i64, 4];
    /// let instance = Instance::new(&graph, &sides, &costs)?;
    ///
    /// let (cheap, dear) = (vec![EdgeId::new(0)], vec![EdgeId::new(1)]);
    /// assert_eq!(instance.check_k_best(&[cheap.clone(), dear.clone()]), Ok(vec![1, 4]));
    /// assert_eq!(
    ///     instance.check_k_best(&[dear, cheap]),
    ///     Err(KBestViolation::Descending { position: 1 }),
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn check_k_best(&self, assignments: &[Vec<EdgeId>]) -> Result<Vec<C>, KBestViolation> {
        let mut costs: Vec<C> = Vec::with_capacity(assignments.len());
        let mut positions: BTreeMap<Vec<EdgeId>, usize> = BTreeMap::new();
        for (position, edges) in assignments.iter().enumerate() {
            let cost = self
                .recompute_cost(edges)
                .map_err(|violation| KBestViolation::Assignment { position, violation })?;
            let mut set = edges.clone();
            set.sort_unstable();
            if let Some(&first) = positions.get(&set) {
                return Err(KBestViolation::Repeated {
                    first,
                    second: position,
                });
            }
            if costs.last().is_some_and(|&previous| cost < previous) {
                return Err(KBestViolation::Descending { position });
            }
            positions.insert(set, position);
            costs.push(cost);
        }
        Ok(costs)
    }

    /// Returns the pairs of `edges` in ascending id order, if each is usable.
    fn chosen_pairs(&self, edges: &[EdgeId]) -> Result<Vec<Pair<C>>, Violation> {
        let mut claimed = edges.to_vec();
        claimed.sort_unstable();
        claimed.iter().map(|&edge| self.chosen_pair(edge)).collect()
    }

    fn chosen_pair(&self, edge: EdgeId) -> Result<Pair<C>, Violation> {
        let &[first, second] = self
            .graph
            .edges()
            .get(edge.index())
            .ok_or(Violation::UnknownEdge { edge })?;
        if first == second {
            return Err(Violation::SelfLoop { edge });
        }
        let pair = self.pair_of([first, second], self.costs[edge.index()]);
        if pair.cost.is_infinite() {
            return Err(Violation::Forbidden { ends: pair.ends });
        }
        Ok(pair)
    }
}

impl<C: Cost + Copy> DenseInstance<'_, C> {
    /// Checks that `columns`, which holds a column or `None` per row, is an optimal
    /// assignment, with the potentials of the rows and columns as the certificate.
    /// On `i64` this is a proof, and on `f64` only when the arithmetic is exact.
    /// The [module documentation](super#checking) gives the conditions and says why
    /// they suffice.
    pub fn check_potentials(
        &self,
        columns: &[Option<u32>],
        row_potentials: &[C],
        column_potentials: &[C],
    ) -> Result<(), Violation> {
        let chosen = self.chosen_pairs(columns)?;
        let is_used = confirm_complete(self, &chosen)?;
        confirm_potential_count(self.rows, row_potentials)?;
        confirm_potential_count(self.columns, column_potentials)?;
        confirm_optimal(self, &chosen, &is_used, &[row_potentials, column_potentials].concat())
    }

    /// Proves that no complete assignment exists, with `violator` as the witness:
    /// distinct nodes of the smaller side with fewer neighbours than members. Row
    /// `r` is node `r` and column `c` is node `rows + c`.
    pub fn check_violator(&self, violator: &[NodeId]) -> Result<(), Violation> {
        confirm_violator(self, violator, self.pairs())
    }

    /// Returns the pairs of `columns` in ascending row order, if each is usable.
    fn chosen_pairs(&self, columns: &[Option<u32>]) -> Result<Vec<Pair<C>>, Violation> {
        if columns.len() != self.rows as usize {
            return Err(Violation::RowCount {
                rows: self.rows,
                claimed: columns.len(),
            });
        }
        let chosen = columns.iter().enumerate().filter_map(|(row, &column)| {
            let column = column?;
            Some(self.chosen_pair(row as u32, column))
        });
        chosen.collect()
    }

    fn chosen_pair(&self, row: u32, column: u32) -> Result<Pair<C>, Violation> {
        if column >= self.columns {
            return Err(Violation::UnknownColumn { column });
        }
        let pair = self.pair_at(row, column);
        if pair.cost.is_infinite() {
            return Err(Violation::Forbidden { ends: pair.ends });
        }
        Ok(pair)
    }
}

/// Confirms that `chosen` share no node and cover the smaller side, and returns a
/// flag per node for the nodes they use. This also refuses a repeated pair, which
/// shares its own ends.
fn confirm_complete<C: Cost + Copy>(model: &impl Model<C>, chosen: &[Pair<C>]) -> Result<Vec<bool>, Violation> {
    let node_count = model.node_count();
    let mut is_used = vec![false; node_count as usize];
    for node in chosen.iter().flat_map(|pair| pair.ends) {
        if is_used[node.index()] {
            return Err(Violation::SharedNode { node });
        }
        is_used[node.index()] = true;
    }
    let is_uncovered = |&node: &NodeId| model.is_on_smaller_side(node) && !is_used[node.index()];
    match (0..node_count).map(NodeId::new).find(is_uncovered) {
        Some(node) => Err(Violation::Uncovered { node }),
        None => Ok(is_used),
    }
}

/// Returns the total of `chosen`, a complete assignment, in their order.
fn total_of<C: Cost + Copy>(chosen: &[Pair<C>]) -> C {
    checked_total(chosen.iter().map(|pair| pair.cost)).expect(IN_RANGE)
}

fn confirm_potential_count<C>(expected: u32, potentials: &[C]) -> Result<(), Violation> {
    if potentials.len() != expected as usize {
        return Err(Violation::PotentialCount {
            expected,
            potentials: potentials.len(),
        });
    }
    Ok(())
}

/// Confirms the conditions of the [module documentation](super#checking) on a
/// complete assignment, with one potential per node.
fn confirm_optimal<C: Cost + Copy>(
    model: &impl Model<C>,
    chosen: &[Pair<C>],
    is_used: &[bool],
    potentials: &[C],
) -> Result<(), Violation> {
    confirm_potential_range(potentials)?;
    let slack = |pair: &Pair<C>| {
        let [first, second] = pair.ends;
        pair.cost
            .minus(potentials[first.index()])
            .minus(potentials[second.index()])
    };
    if let Some(pair) = model.pairs().find(|pair| slack(pair) < C::ZERO) {
        return Err(Violation::NegativeSlack { ends: pair.ends });
    }
    if let Some(pair) = chosen.iter().find(|pair| slack(pair) != C::ZERO) {
        return Err(Violation::SlackOnChosen { ends: pair.ends });
    }
    let [smaller, larger] = model.side_sizes();
    if smaller == larger {
        return Ok(());
    }
    confirm_larger_side(model, is_used, potentials)
}

/// Confirms that each potential is small enough to keep the slack from saturating.
/// A saturated slack could pass as zero or as positive, and an infinite potential
/// cannot be subtracted at all. Costs stay below a sixteenth of the range, so
/// potentials below a quarter of it are safe. The solver's own always are, because
/// they stay below 4rM*, with M* the largest magnitude among the instances since the
/// last solve from scratch, and four times that is the 16rM* that
/// [`confirm_range`](super::confirm_range) allows.
fn confirm_potential_range<C: Cost + Copy>(potentials: &[C]) -> Result<(), Violation> {
    let is_in_range = |potential: C| {
        if !potential.is_valid() || potential.is_infinite() {
            return false;
        }
        let largest = magnitude(potential);
        let doubled = largest.plus(largest);
        !doubled.plus(doubled).is_infinite()
    };
    match potentials.iter().position(|&potential| !is_in_range(potential)) {
        Some(position) => Err(Violation::PotentialRange {
            node: NodeId::new(position as u32),
        }),
        None => Ok(()),
    }
}

/// Confirms that no node of the larger side has a positive potential, and that its
/// free nodes have none at all. This is what makes a rectangular proof sound.
fn confirm_larger_side<C: Cost + Copy>(
    model: &impl Model<C>,
    is_used: &[bool],
    potentials: &[C],
) -> Result<(), Violation> {
    for node in (0..model.node_count()).map(NodeId::new) {
        if model.is_on_smaller_side(node) {
            continue;
        }
        let potential = potentials[node.index()];
        if potential > C::ZERO {
            return Err(Violation::PositivePotential { node });
        }
        if !is_used[node.index()] && potential != C::ZERO {
            return Err(Violation::FreeNodePotential { node });
        }
    }
    Ok(())
}

/// Confirms that `violator` is a set of the smaller side with fewer neighbours than
/// members along `pairs`. The side matters, because only the smaller side has to be
/// covered.
fn confirm_violator<C: Cost + Copy>(
    model: &impl Model<C>,
    violator: &[NodeId],
    pairs: impl Iterator<Item = Pair<C>>,
) -> Result<(), Violation> {
    let mut is_member = vec![false; model.node_count() as usize];
    for &node in violator {
        let mark = is_member.get_mut(node.index()).ok_or(Violation::UnknownNode { node })?;
        if *mark {
            return Err(Violation::RepeatedNode { node });
        }
        if !model.is_on_smaller_side(node) {
            return Err(Violation::ViolatorSide { node });
        }
        *mark = true;
    }

    let mut is_neighbour = vec![false; is_member.len()];
    for Pair {
        ends: [first, second], ..
    } in pairs
    {
        is_neighbour[second.index()] |= is_member[first.index()];
    }
    let neighbours = is_neighbour.iter().filter(|&&flag| flag).count();
    if neighbours >= violator.len() {
        return Err(Violation::EnoughNeighbours {
            neighbours,
            nodes: violator.len(),
        });
    }
    Ok(())
}

/// The reason a claim is not an assignment of an [`Instance`] or a
/// [`DenseInstance`], or a certificate proves nothing about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The graph has no such edge.
    UnknownEdge { edge: EdgeId },
    /// The matrix has no such column.
    UnknownColumn { column: u32 },
    /// The claim does not have one entry per row of the matrix.
    RowCount { rows: u32, claimed: usize },
    /// The edge is a self-loop, which is inert and never chosen.
    SelfLoop { edge: EdgeId },
    /// The cost of this pair is infinite, so it is absent.
    Forbidden { ends: [NodeId; 2] },
    /// Two chosen pairs meet at this node, or one pair is claimed twice.
    SharedNode { node: NodeId },
    /// This node of the smaller side has no pair.
    Uncovered { node: NodeId },
    /// There is not exactly one potential per node.
    PotentialCount { expected: u32, potentials: usize },
    /// The potential of this node is invalid, infinite, or too large to check.
    PotentialRange { node: NodeId },
    /// The potentials of this pair's ends add up to more than its cost.
    NegativeSlack { ends: [NodeId; 2] },
    /// The potentials of this chosen pair's ends do not add up to its cost.
    SlackOnChosen { ends: [NodeId; 2] },
    /// This node of the larger side has a positive potential.
    PositivePotential { node: NodeId },
    /// This free node of the larger side has a potential other than zero.
    FreeNodePotential { node: NodeId },
    /// There is no such node.
    UnknownNode { node: NodeId },
    /// The witness holds this node twice.
    RepeatedNode { node: NodeId },
    /// This node of the witness is not on the smaller side.
    ViolatorSide { node: NodeId },
    /// The witness has as many neighbours as members, or more.
    EnoughNeighbours { neighbours: usize, nodes: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { edge } => write!(formatter, "there is no edge {}", edge.index()),
            Self::UnknownColumn { column } => write!(formatter, "there is no column {column}"),
            Self::RowCount { rows, claimed } => write!(formatter, "{claimed} entries do not match {rows} rows"),
            Self::SelfLoop { edge } => write!(formatter, "edge {} is a self-loop", edge.index()),
            Self::Forbidden { ends: [first, second] } => {
                write!(
                    formatter,
                    "nodes {} and {} are a forbidden pair",
                    first.index(),
                    second.index()
                )
            }
            Self::SharedNode { node } => write!(formatter, "two chosen pairs meet at node {}", node.index()),
            Self::Uncovered { node } => write!(formatter, "node {} has no pair", node.index()),
            Self::PotentialCount { expected, potentials } => {
                write!(formatter, "{potentials} potentials do not match {expected} nodes")
            }
            Self::PotentialRange { node } => {
                write!(formatter, "the potential of node {} is out of range", node.index())
            }
            Self::NegativeSlack { ends: [first, second] } => write!(
                formatter,
                "the potentials of nodes {} and {} exceed the cost of their pair",
                first.index(),
                second.index()
            ),
            Self::SlackOnChosen { ends: [first, second] } => write!(
                formatter,
                "the potentials of nodes {} and {} do not add up to the cost of their chosen pair",
                first.index(),
                second.index()
            ),
            Self::PositivePotential { node } => {
                write!(
                    formatter,
                    "node {} of the larger side has a positive potential",
                    node.index()
                )
            }
            Self::FreeNodePotential { node } => {
                write!(
                    formatter,
                    "the free node {} has a potential other than zero",
                    node.index()
                )
            }
            Self::UnknownNode { node } => write!(formatter, "there is no node {}", node.index()),
            Self::RepeatedNode { node } => write!(formatter, "the witness repeats node {}", node.index()),
            Self::ViolatorSide { node } => write!(formatter, "node {} is not on the smaller side", node.index()),
            Self::EnoughNeighbours { neighbours, nodes } => {
                write!(formatter, "{nodes} nodes with {neighbours} neighbours prove nothing")
            }
        }
    }
}

impl Error for Violation {}

/// The reason a list is not one of distinct complete assignments in non-decreasing
/// order of cost, which [`Instance::check_k_best`] gives.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KBestViolation {
    /// The entry at this position of the list is not a complete assignment.
    Assignment { position: usize, violation: Violation },
    /// The entries at these positions have the same edges.
    Repeated { first: usize, second: usize },
    /// The entry at this position costs less than the one before it.
    Descending { position: usize },
}

impl Display for KBestViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Assignment { position, violation } => write!(formatter, "assignment {position}: {violation}"),
            Self::Repeated { first, second } => {
                write!(formatter, "assignments {first} and {second} have the same edges")
            }
            Self::Descending { position } => {
                write!(formatter, "assignment {position} costs less than the one before it")
            }
        }
    }
}

impl Error for KBestViolation {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Assignment { violation, .. } => Some(violation),
            Self::Repeated { .. } | Self::Descending { .. } => None,
        }
    }
}
