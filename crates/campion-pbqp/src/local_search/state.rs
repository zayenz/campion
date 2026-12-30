//! The incremental state of local search: an assignment, the gain of every
//! option of every node against it, and its total score.

use std::cmp::Ordering;
use std::fmt::Debug;
use std::ops::{AddAssign, SubAssign};

use campion_core::{Cost, HeapLex, Lex};

use crate::model::{Assignment, NodeId};
use crate::working::{Adjacent, AtFirst, AtSecond, Orientation, Side, WorkingGraph};

/// A cost type whose finite costs local search sums exactly, or as exactly as
/// the type allows.
pub(crate) trait GainCost: Cost {
    /// The type of a sum of finite costs. It never saturates into ∞, so an ∞
    /// count and a finite sum stay apart.
    type Sum: Clone + PartialOrd + Debug + AddAssign + SubAssign;

    /// The empty sum.
    const ZERO_SUM: Self::Sum;

    /// Returns a finite cost as a sum.
    fn to_sum(self) -> Self::Sum;

    /// Returns whether two sums may stand for the same cost, so that the
    /// checker should compare the assignments behind them.
    fn sums_may_tie(first: &Self::Sum, second: &Self::Sum) -> bool;

    /// Returns `sum` + `added` − `taken`, where `sum` holds every term of
    /// `taken`.
    fn exchange_sums(mut sum: Self::Sum, added: Self::Sum, taken: Self::Sum) -> Self::Sum {
        sum += added;
        sum -= taken;
        sum
    }
}

/// Normalised i64 costs are non-negative and below `i64::MAX`, so an i128 sum
/// of fewer than 2⁶³ of them is exact.
impl GainCost for i64 {
    type Sum = i128;

    const ZERO_SUM: i128 = 0;

    fn to_sum(self) -> i128 {
        i128::from(self)
    }

    /// i128 sums are exact, so only equal sums tie.
    fn sums_may_tie(first: &i128, second: &i128) -> bool {
        first == second
    }
}

/// Normalised i128 costs are non-negative, and the builder keeps the finite
/// costs of every assignment summed below `i128::MAX`. Every sum here is part
/// of one such total, or a difference of two, so an i128 sum is exact.
impl GainCost for i128 {
    type Sum = i128;

    const ZERO_SUM: i128 = 0;

    fn to_sum(self) -> i128 {
        self
    }

    /// i128 sums are exact, so only equal sums tie.
    fn sums_may_tie(first: &i128, second: &i128) -> bool {
        first == second
    }

    /// Takes `taken` away first. `sum` − `taken` is then part of the current
    /// assignment's total, and adding `added` gives the new assignment's
    /// total, so neither step leaves i128, though `sum` + `added` may.
    fn exchange_sums(sum: i128, added: i128, taken: i128) -> i128 {
        sum - taken + added
    }
}

/// Each component of a normalised [`Lex`] cost lies within 2⁴⁸ by the
/// builder's range rule, so a componentwise i128 sum of fewer than 2⁷⁹ of
/// them is exact.
impl<const K: usize> GainCost for Lex<K> {
    type Sum = LexSum<K>;

    const ZERO_SUM: LexSum<K> = LexSum([0; K]);

    fn to_sum(self) -> LexSum<K> {
        LexSum(self.to_array().map(i128::from))
    }

    /// The sums are exact, so only equal sums tie.
    fn sums_may_tie(first: &LexSum<K>, second: &LexSum<K>) -> bool {
        first == second
    }
}

/// A componentwise sum of [`Lex`] costs, ordered as they are.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub(crate) struct LexSum<const K: usize>([i128; K]);

impl<const K: usize> AddAssign for LexSum<K> {
    fn add_assign(&mut self, other: Self) {
        for (own, other) in self.0.iter_mut().zip(other.0) {
            *own += other;
        }
    }
}

impl<const K: usize> SubAssign for LexSum<K> {
    fn sub_assign(&mut self, other: Self) {
        for (own, other) in self.0.iter_mut().zip(other.0) {
            *own -= other;
        }
    }
}

/// Sums as [`Lex`] of the same width does, with the same range rule.
impl GainCost for HeapLex {
    type Sum = HeapLexSum;

    const ZERO_SUM: HeapLexSum = HeapLexSum(Vec::new());

    fn to_sum(self) -> HeapLexSum {
        let components = self.components().expect("a lexicographic cost has components");
        HeapLexSum(components.iter().copied().map(i128::from).collect())
    }

    /// The sums are exact, so only equal sums tie.
    fn sums_may_tie(first: &HeapLexSum, second: &HeapLexSum) -> bool {
        first == second
    }
}

/// A componentwise sum of [`HeapLex`] costs, ordered as they are. The empty
/// sum has no width and reads as zeros at the other operand's width, as
/// [`HeapLex::ZERO`](Cost::ZERO) does.
#[derive(Clone, Debug)]
pub(crate) struct HeapLexSum(Vec<i128>);

impl HeapLexSum {
    /// Applies `op` to each component of this sum and of `other`, giving
    /// this sum `other`'s width if it has none.
    fn combine(&mut self, other: Self, op: fn(&mut i128, i128)) {
        if self.0.is_empty() {
            self.0 = vec![0; other.0.len()];
        }
        if other.0.is_empty() {
            return;
        }
        assert_eq!(self.0.len(), other.0.len(), "lexicographic sums of two widths met");
        for (own, other) in self.0.iter_mut().zip(other.0) {
            op(own, other);
        }
    }
}

impl AddAssign for HeapLexSum {
    fn add_assign(&mut self, other: Self) {
        self.combine(other, |own, other| *own += other);
    }
}

impl SubAssign for HeapLexSum {
    fn sub_assign(&mut self, other: Self) {
        self.combine(other, |own, other| *own -= other);
    }
}

impl PartialEq for HeapLexSum {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl PartialOrd for HeapLexSum {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        let component = |sum: &Self, k: usize| sum.0.get(k).copied().unwrap_or(0);
        let order = (0..self.0.len().max(other.0.len()))
            .map(|k| component(self, k).cmp(&component(other, k)))
            .find(|order| order.is_ne())
            .unwrap_or(Ordering::Equal);
        Some(order)
    }
}

/// An f64 sum rounds as f64 arithmetic does.
impl GainCost for f64 {
    type Sum = f64;

    const ZERO_SUM: f64 = 0.0;

    fn to_sum(self) -> f64 {
        self
    }

    /// Incremental f64 sums drift from the checker's sum, so sums within a
    /// relative 1e-9 of each other may tie; the checker then decides.
    fn sums_may_tie(first: &f64, second: &f64) -> bool {
        (first - second).abs() <= 1e-9 * first.abs().max(second.abs()).max(1.0)
    }
}

/// A sum of costs as the number of ∞ terms and the sum of the finite ones.
///
/// The derived order is lexicographic in field order: fewer ∞ terms first,
/// then the lower finite sum, so violations count before any finite cost
/// without a big-M penalty.
#[derive(Clone, Debug, PartialEq, PartialOrd)]
pub(crate) struct Score<S> {
    infinite: usize,
    finite: S,
}

impl<S: Clone + AddAssign + SubAssign> Score<S> {
    /// Returns whether the sum has no ∞ term.
    pub(crate) fn is_finite(&self) -> bool {
        self.infinite == 0
    }

    /// Returns whether the sum has no ∞ term and a finite sum of zero.
    pub(crate) fn is_zero<C: GainCost<Sum = S>>(&self) -> bool
    where
        S: PartialEq,
    {
        self.infinite == 0 && self.finite == C::ZERO_SUM
    }

    /// Returns whether `self` and `other` have the same ∞ count and finite
    /// sums that [`GainCost::sums_may_tie`] lets through.
    pub(crate) fn may_tie<C: GainCost<Sum = S>>(&self, other: &Self) -> bool {
        self.infinite == other.infinite && C::sums_may_tie(&self.finite, &other.finite)
    }

    /// Adds one term.
    fn add<C: GainCost<Sum = S>>(&mut self, cost: C) {
        if cost.is_infinite() {
            self.infinite += 1;
        } else {
            self.finite += cost.to_sum();
        }
    }

    /// Takes away one term that the sum holds.
    fn subtract<C: GainCost<Sum = S>>(&mut self, cost: C) {
        if cost.is_infinite() {
            self.infinite -= 1;
        } else {
            self.finite -= cost.to_sum();
        }
    }

    /// Returns `self` + `added` − `taken`, where `self` holds every term of
    /// `taken`. Adding first keeps the ∞ count from underflowing, and
    /// [`GainCost::exchange_sums`] orders the finite sum for its type.
    fn exchange<C: GainCost<Sum = S>>(self, added: Self, taken: Self) -> Self {
        Self {
            infinite: self.infinite + added.infinite - taken.infinite,
            finite: C::exchange_sums(self.finite, added.finite, taken.finite),
        }
    }
}

impl<S> Score<S> {
    /// The sum of no terms.
    fn zero<C: GainCost<Sum = S>>() -> Self {
        Self {
            infinite: 0,
            finite: C::ZERO_SUM,
        }
    }
}

/// An assignment of a working graph's nodes, the gain of every option against
/// it and its score, all in the normalised costs of the graph's instance.
///
/// The gain of option a at node i is c_i(a) + Σ_j C_ij(a, x_j) over the
/// neighbours j of i, the score of the assignment if i alone moved to a, less
/// what i's choice does not touch. The score is the sum over every node and
/// every edge of the assignment's costs.
///
/// The graph must be a fresh [`WorkingGraph::new`] or a
/// [`restricted_graph`](crate::search::restricted_graph), which the state
/// reads and never changes: it supplies the merged edges, and its unary costs
/// are then the instance's normalised ones, with ∞ for an option that the
/// graph has removed ([`live_unary_cost`]). An assignment that takes a removed
/// option thus has an infinite score.
pub(crate) struct State<'g, C: GainCost> {
    graph: &'g WorkingGraph<'g, C>,
    assignment: Assignment,
    /// The index in `gains` of each node's option 0, and the length of
    /// `gains` at the end.
    starts: Box<[usize]>,
    gains: Box<[Score<C::Sum>]>,
    score: Score<C::Sum>,
}

impl<'g, C: GainCost> State<'g, C> {
    /// Builds the state of `assignment` from scratch, in O(Σd + m·d) for the
    /// domain sizes d and m edges.
    ///
    /// # Panics
    ///
    /// Panics if `assignment` does not choose an option of every node.
    pub(crate) fn new(graph: &'g WorkingGraph<'g, C>, assignment: Assignment) -> Self {
        let instance = graph.instance();
        assert_eq!(assignment.len(), graph.node_count(), "an assignment chooses every node");
        let starts: Box<[usize]> = std::iter::once(0)
            .chain((0..graph.node_count()).scan(0, |end, node| {
                *end += instance.domain_size(NodeId::new(node));
                Some(*end)
            }))
            .collect();
        let mut gains = vec![Score::zero::<C>(); starts[graph.node_count()]].into_boxed_slice();
        let mut score = Score::zero::<C>();
        for node in (0..graph.node_count()).map(NodeId::new) {
            let own = &mut gains[starts[node.index()]..starts[node.index() + 1]];
            for (option, gain) in own.iter_mut().enumerate() {
                gain.add(live_unary_cost(graph, node, option));
            }
            score.add(live_unary_cost(graph, node, assignment[node.index()]));
            for &entry in graph.adjacent(node) {
                let other = assignment[entry.neighbour.index()];
                for (option, gain) in own.iter_mut().enumerate() {
                    gain.add(edge_cost(graph, entry, option, other));
                }
                if entry.side == Side::First {
                    score.add(edge_cost(graph, entry, assignment[node.index()], other));
                }
            }
        }
        Self {
            graph,
            assignment,
            starts,
            gains,
            score,
        }
    }

    /// Returns the gain of each option of `node`, by option.
    pub(crate) fn gains(&self, node: NodeId) -> &[Score<C::Sum>] {
        &self.gains[self.starts[node.index()]..self.starts[node.index() + 1]]
    }

    pub(crate) fn score(&self) -> &Score<C::Sum> {
        &self.score
    }

    pub(crate) fn assignment(&self) -> &Assignment {
        &self.assignment
    }

    /// Returns the score that moving `node` alone to `option` would give, in
    /// O(1).
    pub(crate) fn score_after(&self, node: NodeId, option: usize) -> Score<C::Sum> {
        let gains = self.gains(node);
        self.score
            .clone()
            .exchange::<C>(gains[option].clone(), gains[self.assignment[node.index()]].clone())
    }

    /// Moves `node` to `option` and updates the score and the gains of its
    /// neighbours, in O(degree · d).
    pub(crate) fn move_to(&mut self, node: NodeId, option: usize) {
        let from = self.assignment[node.index()];
        self.score = self.score_after(node, option);
        self.assignment[node.index()] = option;
        let graph = self.graph;
        for &entry in graph.adjacent(node) {
            // The neighbour sees the edge from the other side.
            match entry.side {
                Side::First => self.update_neighbour::<AtSecond>(entry, from, option),
                Side::Second => self.update_neighbour::<AtFirst>(entry, from, option),
            }
        }
    }

    /// Replaces the cost with `from` by the cost with `to` in every gain of
    /// the neighbour of `entry`, which reads the edge as `O`.
    fn update_neighbour<O: Orientation>(&mut self, entry: Adjacent, from: usize, to: usize) {
        let matrix = self.graph.matrix::<O>(entry.edge);
        let neighbour = entry.neighbour.index();
        let gains = &mut self.gains[self.starts[neighbour]..self.starts[neighbour + 1]];
        for (option, gain) in gains.iter_mut().enumerate() {
            gain.subtract(matrix.cost(option, from));
            gain.add(matrix.cost(option, to));
        }
    }
}

/// Returns the normalised unary cost of `option` at `node`, or ∞ if `graph`
/// has removed the option.
pub(super) fn live_unary_cost<C: Cost>(graph: &WorkingGraph<'_, C>, node: NodeId, option: usize) -> C {
    if graph.domain(node).contains(option) {
        graph.unary_cost(node, option)
    } else {
        C::INFINITY
    }
}

/// Returns the normalised cost of the edge of `entry` when the entry's node
/// chooses `own` and its neighbour `other`.
fn edge_cost<C: Cost>(graph: &WorkingGraph<'_, C>, entry: Adjacent, own: usize, other: usize) -> C {
    match entry.side {
        Side::First => graph.matrix::<AtFirst>(entry.edge).cost(own, other),
        Side::Second => graph.matrix::<AtSecond>(entry.edge).cost(own, other),
    }
}

#[cfg(test)]
mod tests {
    use campion_testkit::property_config;
    use proptest::prelude::*;

    use super::*;
    use crate::Instance;
    use crate::generators::{Uniform, uniform};

    const INF: i64 = i64::MAX;

    /// Asserts that every gain and the score of `state` equal those of a
    /// state built from scratch, and that the score equals the assignment's
    /// normalised cost summed term by term.
    fn assert_matches_scratch(graph: &WorkingGraph<'_, i64>, state: &State<'_, i64>) {
        let scratch = State::new(graph, state.assignment().clone());
        assert_eq!(state.gains, scratch.gains);
        assert_eq!(state.score(), scratch.score());

        let instance = graph.instance();
        let assignment = state.assignment();
        let mut direct = Score::zero::<i64>();
        for (index, node) in instance.nodes().iter().enumerate() {
            direct.add(instance.vector(node.costs())[assignment[index]]);
        }
        for edge in instance.edges() {
            let options = (assignment[edge.first().index()], assignment[edge.second().index()]);
            direct.add(instance.matrix(edge.matrix()).cost(options.0, options.1));
        }
        // Merging parallel edges can merge their ∞ terms, so only a finite
        // score has to equal the edge-by-edge sum.
        assert_eq!(state.score().is_finite(), direct.is_finite());
        if direct.is_finite() {
            assert_eq!(*state.score(), direct);
        }
    }

    /// Applies `moves`, each a node and an option drawn as fractions of the
    /// node count and the domain size, and checks the state after each.
    fn check_moves(instance: &Instance<i64>, start: &[u64], moves: &[(u64, u64)]) -> Score<i128> {
        let graph = WorkingGraph::new(instance);
        let option_at = |node: usize, draw: u64| draw as usize % instance.domain_size(NodeId::new(node));
        let assignment = start
            .iter()
            .enumerate()
            .map(|(node, &draw)| option_at(node, draw))
            .collect();
        let mut state = State::new(&graph, assignment);
        assert_matches_scratch(&graph, &state);
        for &(node, option) in moves {
            let node = node as usize % instance.node_count();
            state.move_to(NodeId::new(node), option_at(node, option));
            assert_matches_scratch(&graph, &state);
        }
        state.score().clone()
    }

    /// Generated instances with forbidden pairs and forbidden unary options,
    /// a start drawn per node and up to 60 moves.
    fn cases() -> impl Strategy<Value = (Instance<i64>, Vec<u64>, Vec<(u64, u64)>)> {
        (2..=12_usize, 1..=4_usize, 20..=100_u32, 0..=30_u32, any::<u64>())
            .prop_map(|(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 1000,
                };
                uniform(&parameters, seed, |draw| draw).unwrap()
            })
            .prop_flat_map(|instance| {
                let nodes = instance.node_count();
                let start = proptest::collection::vec(any::<u64>(), nodes);
                let moves = proptest::collection::vec(any::<(u64, u64)>(), 0..=60);
                (Just(instance), start, moves)
            })
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn gains_equal_a_recomputation_after_every_move((instance, start, moves) in cases()) {
            check_moves(&instance, &start, &moves);
        }
    }

    #[test]
    fn a_generated_case_moves_through_infinite_scores() {
        // A case of the property that starts on a forbidden unary option, so
        // the ∞ count is above zero, and moves on and off forbidden entries.
        let parameters = Uniform {
            nodes: 8,
            max_options: 3,
            edge_percent: 80,
            forbidden_percent: 30,
            max_magnitude: 1000,
        };
        let instance = uniform(&parameters, 7, |draw| draw).unwrap();
        let (node, option) = (0..instance.node_count())
            .find_map(|node| {
                let costs = instance.vector(instance.nodes()[node].costs());
                costs.iter().position(|cost| *cost == INF).map(|option| (node, option))
            })
            .expect("seed 7 forbids a unary option");
        let mut start = vec![0; instance.node_count()];
        start[node] = option as u64;
        assert!(!check_moves(&instance, &start, &[]).is_finite());

        let moves: Vec<(u64, u64)> = (0..40).map(|step| (step * 5, step * 3)).collect();
        check_moves(&instance, &start, &moves);
    }

    #[test]
    fn parallel_edges_and_infinite_entries_stay_in_step() {
        let mut builder = Instance::<i64>::builder();
        let first = builder.add_node(vec![0, INF, 4]).unwrap();
        let second = builder.add_node(vec![3, 1]).unwrap();
        let third = builder.add_node(vec![INF, 2]).unwrap();
        let both = builder.add_matrix(3, 2, vec![1, INF, 0, 2, INF, 5]).unwrap();
        let again = builder.add_matrix(3, 2, vec![INF, 0, 7, 1, 2, 2]).unwrap();
        let last = builder.add_matrix(2, 2, vec![0, INF, INF, 0]).unwrap();
        builder.add_edge(first, second, both).unwrap();
        builder.add_edge(first, second, again).unwrap();
        builder.add_edge(second, third, last).unwrap();
        let instance = builder.build().unwrap();
        let moves = [(0, 1), (1, 1), (2, 0), (0, 2), (2, 1), (1, 0), (0, 0)];
        let score = check_moves(&instance, &[1, 0, 0], &moves);
        // The merged edge 0–1 and the edge 1–2 each forbid the last choices.
        assert_eq!(score.infinite, 2);
    }
}
