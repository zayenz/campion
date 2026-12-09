//! The local-polytope encoding that the [module documentation](super)
//! describes: its node pairs, its constraint numbers and its writer.
//!
//! It reads only the instance's original tables and shares nothing with the
//! solvers, like the solution checker, so that a mistake in one cannot hide
//! behind a mistake in the other.

use std::collections::BTreeMap;
use std::io::{self, Write};

use campion_proof::{ConstraintId, Literal, OpbWriter};

use super::{FoldRange, LoggedCost, ProofError, Variable};
use crate::model::{EdgeId, Instance, Matrix, NodeId};
use crate::search::Decision;

/// The model of an instance under assumptions: its node pairs, the numbers
/// of its constraints, and the weights that map its costs to the proof's
/// numbers.
pub(crate) struct Encoding<'a, C: LoggedCost> {
    pub(crate) instance: &'a Instance<C>,
    /// The node pairs in order of their lowest edge id.
    pub(crate) pairs: Vec<NodePair<'a, C>>,
    pub(crate) assumptions: &'a [Decision],
    pub(crate) layout: Layout,
    weights: C::Weights,
}

impl<'a, C: LoggedCost> Encoding<'a, C> {
    /// Returns the model of `instance` under `assumptions`.
    ///
    /// # Errors
    ///
    /// Returns [`FoldRange`] if the proof's fold of the instance's costs
    /// leaves `i128`.
    pub(crate) fn new(instance: &'a Instance<C>, assumptions: &'a [Decision]) -> Result<Self, FoldRange> {
        let weights = C::weights(instance)?;
        let pairs = node_pairs(instance);
        let layout = Layout::new(instance, &pairs, assumptions.len());
        Ok(Self {
            instance,
            pairs,
            assumptions,
            layout,
            weights,
        })
    }

    /// Returns the proof's number for a finite cost of the instance's
    /// tables, or a sum of such costs that a model step or a complete
    /// assignment reaches: the weights fold all of them into `i128`.
    pub(crate) fn scalar(&self, cost: C) -> i128 {
        cost.scalar(&self.weights)
            .expect("the proof's weights fold the instance's costs and their sums into i128")
    }

    /// Returns the proof's number for a finite working cost of the search.
    ///
    /// # Errors
    ///
    /// Returns [`ProofError::CoefficientRange`] if it leaves `i128`.
    pub(crate) fn try_scalar(&self, cost: C) -> Result<i128, ProofError> {
        cost.scalar(&self.weights).ok_or(ProofError::CoefficientRange)
    }

    /// Writes the model to `out` in the order that [`Layout`] numbers.
    pub(crate) fn write(&self, out: impl Write) -> io::Result<()> {
        let instance = self.instance;
        let mut opb = OpbWriter::new(
            out,
            self.variable_count(),
            usize::try_from(self.layout.constraint_count()).expect("the constraint count fits in memory"),
            self.objective(),
            self.objective_constant(),
        )?;
        if instance.digits() > 0 {
            opb.comment(&format!("costs are scaled by 10^{}", instance.digits()))?;
        }
        write_exactly_one(&mut opb, instance)?;
        write_forbidden_options(&mut opb, instance)?;
        for pair in &self.pairs {
            if pair.is_clause_pair() {
                write_clauses(&mut opb, pair)?;
            } else {
                write_marginals(&mut opb, pair)?;
            }
        }
        for &assumption in self.assumptions {
            write_assumption(&mut opb, assumption)?;
        }
        opb.finish()?;
        Ok(())
    }

    /// Returns the model's clause that forbids option `first_option` of the
    /// first node together with option `second_option` of the second node
    /// in the clause pair `pair`.
    pub(crate) fn clause(&self, pair: usize, first_option: usize, second_option: usize) -> ConstraintId {
        let node_pair = &self.pairs[pair];
        debug_assert!(
            node_pair.finite_entry(first_option, second_option).is_none(),
            "only a forbidden entry has a clause"
        );
        let earlier = (0..second_option)
            .filter(|&col| node_pair.finite_entry(first_option, col).is_none())
            .count();
        ConstraintId::new(self.layout.row_clauses(pair, first_option) + earlier as u64)
    }

    fn variable_count(&self) -> usize {
        let node_variables = option_costs(self.instance).count();
        let tuple_pairs = self.pairs.iter().filter(|pair| !pair.is_clause_pair());
        let pair_variables: usize = tuple_pairs.map(|pair| pair.entries().count()).sum();
        node_variables + pair_variables
    }

    /// Returns the objective's terms: the finite, non-zero costs of every
    /// option and then of every tuple pair's entries.
    pub(crate) fn objective(&self) -> impl Iterator<Item = (i128, Literal<Variable>)> + '_ {
        let options = option_costs(self.instance).map(|(node, option, cost)| (Variable::Node { node, option }, cost));
        let tuple_pairs = self.pairs.iter().filter(|pair| !pair.is_clause_pair());
        let entries = tuple_pairs.flat_map(NodePair::entries);
        options
            .chain(entries)
            .filter(|&(_, cost)| !cost.is_infinite())
            .map(|(variable, cost)| (self.scalar(cost), Literal::positive(variable)))
            .filter(|&(cost, _)| cost != 0)
    }

    /// Returns the objective's constant: the sum of the clause pairs' common
    /// costs, which every solution pays.
    pub(crate) fn objective_constant(&self) -> i128 {
        // The sum lies between the instance's offset and its worst cost,
        // which the builder keeps below ∞.
        self.pairs
            .iter()
            .filter_map(|pair| pair.common_cost)
            .try_fold(0_i128, |sum, cost| sum.checked_add(self.scalar(cost)))
            .expect(BOUNDED_SUMS)
    }

    /// Returns how much the clause pair `pair`'s common cost exceeds its
    /// shift, which is never negative, or `None` for a tuple pair. Every
    /// finite entry of the normalised table costs this much.
    pub(crate) fn excess(&self, pair: &NodePair<'_, C>) -> Option<i128> {
        let common_cost = pair.common_cost?;
        // At most the sum of the edges' widths, which the builder keeps
        // below ∞.
        Some(self.scalar(common_cost) - self.scalar(pair.shift()))
    }
}

const BOUNDED_SUMS: &str = "the builder bounds every sum of finite costs";

/// The edges between two nodes, which the encoding sums into one table.
///
/// A tuple pair has one `y` variable per finite entry, with marginals. A
/// clause pair, whose finite entries all cost the same, has one clause per
/// forbidden entry instead, and its common cost goes to the objective's
/// constant.
pub(crate) struct NodePair<'a, C> {
    /// The lowest id among the edges, which names the `y` variables.
    pub(crate) id: EdgeId,
    pub(crate) first: NodeId,
    pub(crate) second: NodeId,
    /// The original matrices of the edges, in the stored orientation.
    matrices: Vec<&'a Matrix<C>>,
    /// The cost that every finite entry of the summed table shares, 0 if no
    /// entry is finite, or `None` if the finite entries differ.
    pub(crate) common_cost: Option<C>,
}

impl<C: LoggedCost> NodePair<'_, C> {
    /// Returns the pair with its common cost, once it holds all its edges.
    fn with_common_cost(mut self) -> Self {
        let common_cost = {
            let mut costs = self.entries().map(|(_, cost)| cost);
            let first_cost = costs.next().unwrap_or(C::ZERO);
            costs.all(|cost| cost == first_cost).then_some(first_cost)
        };
        self.common_cost = common_cost;
        self
    }

    /// Returns whether the model writes the pair as clauses.
    pub(crate) fn is_clause_pair(&self) -> bool {
        self.common_cost.is_some()
    }

    pub(crate) fn rows(&self) -> usize {
        self.matrices[0].rows()
    }

    pub(crate) fn cols(&self) -> usize {
        self.matrices[0].cols()
    }

    /// Returns the sum of the edges' original costs of the entry, ∞ if any of
    /// them is. The sum lies between the instance's offset and its worst
    /// cost, which the builder keeps below ∞, so it is exact.
    pub(crate) fn cost(&self, first_option: usize, second_option: usize) -> C {
        self.matrices.iter().fold(C::ZERO, |sum, matrix| {
            sum.plus(matrix.cost(first_option, second_option))
        })
    }

    /// Returns the normalisation shift of the summed table: the sum of each
    /// edge's shift, its lowest finite cost if that is negative, else 0.
    /// Its magnitude is at most the instance's offset's, which the
    /// builder keeps below ∞.
    pub(crate) fn shift(&self) -> C {
        self.matrices
            .iter()
            .fold(C::ZERO, |sum, matrix| sum.plus(shift(matrix.costs())))
    }

    /// Returns the `y` variable of the entry, or `None` if the entry is
    /// forbidden.
    pub(crate) fn finite_entry(&self, first_option: usize, second_option: usize) -> Option<Variable> {
        let finite = !self.cost(first_option, second_option).is_infinite();
        finite.then_some(Variable::Edge {
            edge: self.id,
            first_option,
            second_option,
        })
    }

    /// Returns the `y` variables of row `first_option`.
    pub(crate) fn row(&self, first_option: usize) -> impl Iterator<Item = Variable> + Clone + '_ {
        (0..self.cols()).filter_map(move |second_option| self.finite_entry(first_option, second_option))
    }

    /// Returns the `y` variables of column `second_option`.
    pub(crate) fn column(&self, second_option: usize) -> impl Iterator<Item = Variable> + Clone + '_ {
        (0..self.rows()).filter_map(move |first_option| self.finite_entry(first_option, second_option))
    }

    /// Returns the `y` variables with their summed costs, row-major.
    fn entries(&self) -> impl Iterator<Item = (Variable, C)> + '_ {
        (0..self.rows()).flat_map(move |first_option| {
            (0..self.cols()).filter_map(move |second_option| {
                let variable = self.finite_entry(first_option, second_option)?;
                Some((variable, self.cost(first_option, second_option)))
            })
        })
    }
}

/// Returns what normalisation subtracts from a table: its lowest finite cost
/// if that is negative, otherwise 0.
pub(crate) fn shift<C: LoggedCost>(costs: &[C]) -> C {
    let lowest = costs.iter().copied().filter(|cost| !cost.is_infinite()).min();
    lowest.map_or(C::ZERO, |lowest| lowest.min(C::ZERO))
}

/// Groups the instance's edges by node pair, in order of each pair's lowest
/// edge id.
fn node_pairs<C: LoggedCost>(instance: &Instance<C>) -> Vec<NodePair<'_, C>> {
    let mut pairs: Vec<NodePair<'_, C>> = Vec::new();
    // A BTreeMap keeps the encoding free of hash order.
    let mut pair_of_nodes = BTreeMap::new();
    for (index, edge) in instance.edges().iter().enumerate() {
        let matrix = instance.matrix(edge.original_matrix());
        let pair = *pair_of_nodes.entry((edge.first(), edge.second())).or_insert_with(|| {
            pairs.push(NodePair {
                id: EdgeId(index),
                first: edge.first(),
                second: edge.second(),
                matrices: Vec::new(),
                common_cost: None,
            });
            pairs.len() - 1
        });
        pairs[pair].matrices.push(matrix);
    }
    pairs.into_iter().map(NodePair::with_common_cost).collect()
}

/// An equality written as two constraints: `at_least` states that its left
/// side is at least its right side, and `at_most` that it is at most.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Equality {
    pub(crate) at_least: ConstraintId,
    pub(crate) at_most: ConstraintId,
}

/// The number of every constraint of an encoding, in the order of the
/// [module documentation](super).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    node_count: usize,
    /// The forbidden options in order, each with its unit's number.
    forbidden: Vec<(NodeId, usize, ConstraintId)>,
    pairs: Vec<PairLayout>,
    assumption_count: u64,
    constraint_count: u64,
}

/// Where the constraints of one node pair are.
#[derive(Debug, Clone, PartialEq, Eq)]
enum PairLayout {
    /// A tuple pair's marginals: the number of the first, and the pair's row
    /// count.
    Marginals { first: u64, rows: usize },
    /// A clause pair's clauses: the number of each row's first clause,
    /// which is where the row's clauses would start if it has none.
    Clauses { row_starts: Vec<u64> },
}

impl Layout {
    fn new<C: LoggedCost>(instance: &Instance<C>, pairs: &[NodePair<'_, C>], assumption_count: usize) -> Self {
        let node_count = instance.node_count();
        let mut last = 2 * node_count as u64;
        let forbidden = option_costs(instance)
            .filter(|&(_, _, cost)| cost.is_infinite())
            .map(|(node, option, _)| {
                last += 1;
                (node, option, ConstraintId::new(last))
            })
            .collect();
        let pairs = pairs
            .iter()
            .map(|pair| {
                if !pair.is_clause_pair() {
                    let first = last + 1;
                    last += 2 * (pair.rows() + pair.cols()) as u64;
                    return PairLayout::Marginals {
                        first,
                        rows: pair.rows(),
                    };
                }
                let row_starts = (0..pair.rows())
                    .map(|row| {
                        let start = last + 1;
                        last += (pair.cols() - pair.row(row).count()) as u64;
                        start
                    })
                    .collect();
                PairLayout::Clauses { row_starts }
            })
            .collect();
        let assumption_count = assumption_count as u64;
        Self {
            node_count,
            forbidden,
            pairs,
            assumption_count,
            constraint_count: last + assumption_count,
        }
    }

    /// Returns the constraints that `node` takes exactly one option.
    pub(crate) fn exactly_one(&self, node: NodeId) -> Equality {
        debug_assert!(node.index() < self.node_count, "{node:?} is a node of the encoding");
        equality(2 * node.index() as u64 + 1)
    }

    /// Returns each forbidden option with its unit `1 ~x >= 1`.
    pub(crate) fn forbidden_units(&self) -> impl Iterator<Item = (NodeId, usize, ConstraintId)> + '_ {
        self.forbidden.iter().copied()
    }

    /// Returns the constraints that row `option` of the tuple pair `pair`
    /// sums to the `x` of the pair's first node.
    pub(crate) fn row(&self, pair: usize, option: usize) -> Equality {
        let &PairLayout::Marginals { first, .. } = &self.pairs[pair] else {
            panic!("{MARGINALS}")
        };
        equality(first + 2 * option as u64)
    }

    /// Returns the constraints that column `option` of the tuple pair `pair`
    /// sums to the `x` of the pair's second node.
    pub(crate) fn column(&self, pair: usize, option: usize) -> Equality {
        let &PairLayout::Marginals { first, rows } = &self.pairs[pair] else {
            panic!("{MARGINALS}")
        };
        equality(first + 2 * (rows + option) as u64)
    }

    /// Returns the number of the first clause of row `option` of the clause
    /// pair `pair`.
    fn row_clauses(&self, pair: usize, option: usize) -> u64 {
        let PairLayout::Clauses { row_starts } = &self.pairs[pair] else {
            panic!("only a clause pair has clauses in the model")
        };
        row_starts[option]
    }

    pub(crate) fn constraint_count(&self) -> u64 {
        self.constraint_count
    }
}

const MARGINALS: &str = "only a tuple pair has marginals in the model";

/// Returns the equality whose `at_least` constraint has number `first` and
/// whose `at_most` follows it.
fn equality(first: u64) -> Equality {
    Equality {
        at_least: ConstraintId::new(first),
        at_most: ConstraintId::new(first + 1),
    }
}

/// Returns each node's option costs as (node, option, cost), in order.
fn option_costs<C: LoggedCost>(instance: &Instance<C>) -> impl Iterator<Item = (NodeId, usize, C)> {
    instance.nodes().iter().enumerate().flat_map(move |(index, node)| {
        let costs = instance.vector(node.original_costs());
        costs
            .iter()
            .enumerate()
            .map(move |(option, &cost)| (NodeId::new(index), option, cost))
    })
}

fn write_exactly_one<C: LoggedCost>(opb: &mut OpbWriter<impl Write>, instance: &Instance<C>) -> io::Result<()> {
    for index in 0..instance.node_count() {
        let node = NodeId::new(index);
        let options =
            || (0..instance.domain_size(node)).map(|option| Literal::positive(Variable::Node { node, option }));
        opb.at_least(options().map(|literal| (1, literal)), 1)?;
        opb.at_least(options().map(|literal| (-1, literal)), -1)?;
    }
    Ok(())
}

fn write_forbidden_options<C: LoggedCost>(opb: &mut OpbWriter<impl Write>, instance: &Instance<C>) -> io::Result<()> {
    for (node, option, cost) in option_costs(instance) {
        if cost.is_infinite() {
            opb.at_least([(1, Literal::negative(Variable::Node { node, option }))], 1)?;
        }
    }
    Ok(())
}

fn write_marginals<C: LoggedCost>(opb: &mut OpbWriter<impl Write>, pair: &NodePair<'_, C>) -> io::Result<()> {
    for option in 0..pair.rows() {
        let node_option = Variable::Node {
            node: pair.first,
            option,
        };
        write_marginal(opb, pair.row(option), node_option)?;
    }
    for option in 0..pair.cols() {
        let node_option = Variable::Node {
            node: pair.second,
            option,
        };
        write_marginal(opb, pair.column(option), node_option)?;
    }
    Ok(())
}

/// Writes the clause `1 ~x 1 ~x >= 1 ;` of each forbidden entry, row-major.
fn write_clauses<C: LoggedCost>(opb: &mut OpbWriter<impl Write>, pair: &NodePair<'_, C>) -> io::Result<()> {
    for first_option in 0..pair.rows() {
        for second_option in 0..pair.cols() {
            if pair.finite_entry(first_option, second_option).is_some() {
                continue;
            }
            let first = Variable::Node {
                node: pair.first,
                option: first_option,
            };
            let second = Variable::Node {
                node: pair.second,
                option: second_option,
            };
            opb.at_least([(1, Literal::negative(first)), (1, Literal::negative(second))], 1)?;
        }
    }
    Ok(())
}

/// Writes that the `entries` sum to `node_option`, as two constraints.
fn write_marginal(
    opb: &mut OpbWriter<impl Write>,
    entries: impl Iterator<Item = Variable> + Clone,
    node_option: Variable,
) -> io::Result<()> {
    let terms = |sign: i128| {
        entries
            .clone()
            .map(move |entry| (sign, Literal::positive(entry)))
            .chain([(-sign, Literal::positive(node_option))])
    };
    opb.at_least(terms(1), 0)?;
    opb.at_least(terms(-1), 0)
}

/// Writes an assumption as a unit: `1 x >= 1 ;` for an assignment and
/// `1 ~x >= 1 ;` for a removal.
fn write_assumption(opb: &mut OpbWriter<impl Write>, assumption: Decision) -> io::Result<()> {
    let literal = match assumption {
        Decision::Assign { node, option } => Literal::positive(Variable::Node { node, option }),
        Decision::Remove { node, option } => Literal::negative(Variable::Node { node, option }),
    };
    opb.at_least([(1, literal)], 1)
}
