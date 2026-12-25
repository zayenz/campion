//! Bucket elimination of the residual problem at the stable root (Dechter,
//! Bucket elimination: a unifying framework for reasoning, 1999; Bertelè &
//! Brioschi, Nonserial Dynamic Programming, 1972), which
//! [`Config::bucket_elimination`](crate::exact::Config::bucket_elimination)
//! turns on.
//!
//! **What it solves.** R, the residual problem of the stable root
//! ([`Residual`]). For every assignment x of R, c₀ + E_R(x) is the least
//! normalised cost of an assignment of every node that extends x (the
//! reduction contract of [`crate::reduction`]), and backpropagation completes
//! x to one. So an optimum of R, completed, is an optimum of the instance
//! within the current domains, of normalised cost c₀ + v*, where v* is the
//! least cost of R.
//!
//! **Conditioning.** A node of R with one live option carries no choice. Its
//! unary cost joins a scalar, each edge to it becomes a unary term of its
//! other endpoint, and an edge between two such nodes joins the scalar. The
//! rest, the *branching* nodes and the edges between them, is what the gate
//! measures and the elimination solves.
//!
//! **The gate.** π is campion-graph's min-fill order of the graph of the
//! branching nodes and their edges, the lowest node id first on a tie
//! ([`min_fill_of`]). bag(v) holds v and its later neighbours in the fill
//! graph, and sep(v) = bag(v) \ {v}. With dᵤ the live domain size of u, the
//! width measure is μ = maxᵥ Σ_{u ∈ sep(v)} log₂ dᵤ, the log₂ of the largest
//! message: w·log₂ d for width w when every domain has d options, and at most
//! w·log₂ d_max. R is narrow under [`BucketLimits`] when
//!
//! - **every message is small**: maxᵥ Π_{u ∈ sep(v)} dᵤ ≤ `message`; and
//! - **the work is small**: Σᵥ Π_{u ∈ bag(v)} dᵤ ≤ `total` bag tuples.
//!
//! The gate computes the products exactly in u64, saturating, from the order
//! and the domain sizes, before it reads a cost or allocates a table.
//!
//! **Elimination.** Each branching node's unary costs go into its own bucket,
//! and each edge into the bucket of whichever endpoint π eliminates first.
//! For v in π order, the functions in v's bucket have the scope {v} ∪ Sᵥ,
//! where Sᵥ ⊆ sep(v). For each tuple s of Sᵥ, the message is λᵥ(s) = min over
//! the live options a of v of the sum of the bucket's functions at (a, s). λᵥ
//! goes into the bucket of the member of Sᵥ that π eliminates first, or joins
//! the scalar if Sᵥ is empty. At the end the scalar is v*.
//!
//! **Recovery.** The messages stay until recovery. For v in reverse π order,
//! every member of Sᵥ has its option, and v takes the option of least sum of
//! its bucket's functions, the lowest live option on a tie. Each sum
//! adds the same terms in the same order as the elimination did, so the
//! options cost exactly v*. The nodes with one live option take it, and
//! backpropagation completes the eliminated nodes.
//!
//! **Arithmetic.** Sums use [`Cost::plus`] and minima the order of [`Cost`].
//! On i64 every live reparametrised cost of a stable root is non-negative,
//! which debug builds check, so every message is non-negative too, a partial
//! sum never exceeds the total it is part of, and a sum that saturates to ∞
//! stands for a total of at least `i64::MAX`, which the solver treats as ∞
//! everywhere. Negative instance costs are in c₀ before the elimination
//! starts. On f64 a term can lie a rounding error below zero, a sum with ∞
//! stays ∞ and no ∞ − ∞ arises. The order of every sum is fixed, so the
//! result is deterministic, but, like every f64 result, not certified.
//!
//! On [`Lex`](campion_core::Lex) a trailing component can be negative, and a
//! sum whose trailing component leaves `i64` panics. Every finite value that
//! the elimination and the recovery form, c₀ included, is c₀ plus one entry
//! of each of some of R's tables, its unary costs and its edges, since each
//! table goes into one bucket and each message sums the tables of its
//! bucket. So before it fills a bucket the elimination adds up, per
//! trailing component, |c₀| and the largest magnitude of each table's finite
//! entries, and declines R if a total exceeds `i64::MAX`.
//!
//! **Cancellation.** The elimination asks `must_stop` before each bucket and
//! every 2¹⁶ tuples within one, and gives up once it says yes.

use campion_core::{Cost, SolutionChecker};

use super::residual::Residual;
use crate::exact::ExactCost;
use crate::model::{Assignment, NodeId};
use crate::tree_decomposition::min_fill_of;
use crate::working::{Observer, Side, WorkingGraph};

/// The gate's limits on products of live domain sizes.
#[derive(Debug, Clone, Copy)]
pub(crate) struct BucketLimits {
    /// The most entries of one message, Π over a separator.
    pub(crate) message: u64,
    /// The most bag tuples, Σ over the buckets of Π over the bag.
    pub(crate) total: u64,
}

/// What bucket elimination of R found.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Buckets<C> {
    /// The gate found R too wide, before reading a cost.
    TooWide,
    /// `must_stop` said yes during the elimination.
    Stopped,
    /// A trailing lexicographic component of a sum could leave `i64`, which
    /// the elimination found before it summed a cost.
    OutOfRange,
    /// Every assignment of R costs ∞.
    Infeasible,
    /// `assignment`, of every node, is an optimum within the current
    /// domains, of normalised cost `value`, c₀ + v*.
    Solved { assignment: Assignment, value: C },
}

/// How many tuples a bucket goes through between two questions to
/// `must_stop`.
const TUPLES_PER_STOP_CHECK: usize = 1 << 16;

/// Solves R of the stable root in `graph` by bucket elimination along the
/// min-fill order if the gate finds it narrow under `limits`, as the
/// [module documentation](self) describes. Reads `graph` only.
pub(crate) fn solve<C: ExactCost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    limits: BucketLimits,
    must_stop: impl Fn() -> bool,
) -> Buckets<C> {
    let (sizes, pairs) = shape(graph);
    let Some(order) = narrow_order(&sizes, &pairs, limits) else {
        return Buckets::TooWide;
    };
    let residual = Residual::of_graph(graph);
    debug_assert!(residual.options.iter().map(Vec::len).eq(sizes.iter().copied()));
    if !sums_stay_in_range(&residual, graph.constant()) {
        return Buckets::OutOfRange;
    }
    let mut elimination = Elimination::fill(&residual, order);
    if !elimination.eliminate(must_stop) {
        return Buckets::Stopped;
    }
    let least = elimination.scalar.clone();
    if least.is_infinite() {
        return Buckets::Infeasible;
    }
    let choices = elimination.recover();
    let mut assignment: Assignment = (0..graph.node_count())
        .map(|node| {
            let mut options = graph.domain(NodeId::new(node)).iter();
            options.next().expect("a stable state leaves every node a live option")
        })
        .collect();
    for ((node, options), choice) in residual.nodes.iter().zip(&residual.options).zip(choices) {
        assignment[node.index()] = options[choice];
    }
    graph.backpropagate(&mut assignment);
    let value = graph.constant().plus(least);
    debug_assert!(
        !C::SATURATES
            || graph
                .instance()
                .recompute_cost(&assignment)
                .is_ok_and(|cost| cost.minus(graph.instance().offset()) == value),
        "the checker prices the recovered assignment at c₀ + v*"
    );
    Buckets::Solved { assignment, value }
}

/// Returns whether every sum of `constant`, c₀, and one finite entry of each
/// of some tables of `residual` keeps its trailing components within `i64`,
/// as the [module documentation](self) describes. Scalar costs have no
/// trailing components, and a widthless cost's are zero.
fn sums_stay_in_range<C: Cost>(residual: &Residual<C>, constant: C) -> bool {
    let Some(components) = constant.components() else {
        return true;
    };
    let mut totals: Vec<u128> = components
        .iter()
        .map(|component| u128::from(component.unsigned_abs()))
        .collect();
    let tables = residual
        .unary
        .iter()
        .map(Vec::as_slice)
        .chain(residual.edges.iter().map(|edge| edge.costs.as_slice()));
    for table in tables {
        let mut largest: Vec<u64> = Vec::new();
        for components in table
            .iter()
            .filter(|cost| !cost.is_infinite())
            .filter_map(Cost::components)
        {
            largest.resize(largest.len().max(components.len()), 0);
            for (largest, component) in largest.iter_mut().zip(components) {
                *largest = (*largest).max(component.unsigned_abs());
            }
        }
        totals.resize(totals.len().max(largest.len()), 0);
        for (total, largest) in totals.iter_mut().zip(largest) {
            *total += u128::from(largest);
        }
    }
    totals.iter().skip(1).all(|&total| total <= i64::MAX as u128)
}

/// Returns the live domain size of each node of R, in id order, and the
/// pairs of R's nodes, by place in that order, that its edges join.
fn shape<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> (Vec<usize>, Vec<[usize; 2]>) {
    let nodes: Vec<NodeId> = (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !graph.is_eliminated(node))
        .collect();
    let mut positions = vec![usize::MAX; graph.node_count()];
    for (position, node) in nodes.iter().enumerate() {
        positions[node.index()] = position;
    }
    let sizes = nodes.iter().map(|&node| graph.domain(node).count()).collect();
    let pairs = nodes
        .iter()
        .enumerate()
        .flat_map(|(first, &node)| {
            graph
                .adjacent(node)
                .iter()
                .filter(|entry| entry.side == Side::First)
                .map(move |entry| [first, entry.neighbour.index()])
        })
        .map(|[first, neighbour]| [first, positions[neighbour]])
        .collect();
    (sizes, pairs)
}

/// Returns π, the min-fill order of the branching nodes of R whose live
/// domain sizes are `sizes` and whose edges join `pairs`, as places in R, or
/// `None` if R is too wide under `limits`.
fn narrow_order(sizes: &[usize], pairs: &[[usize; 2]], limits: BucketLimits) -> Option<Vec<usize>> {
    let is_branching = |node: usize| sizes[node] > 1;
    let nodes: Vec<NodeId> = (0..sizes.len())
        .filter(|&node| is_branching(node))
        .map(NodeId::new)
        .collect();
    let joined = pairs
        .iter()
        .filter(|&&[first, second]| is_branching(first) && is_branching(second))
        .map(|&[first, second]| [NodeId::new(first), NodeId::new(second)]);
    let decomposition = min_fill_of(&nodes, joined);
    let size = |node: NodeId| sizes[node.index()] as u64;
    let mut total: u64 = 0;
    for (&node, bag) in decomposition.order.iter().zip(&decomposition.bags) {
        let message = bag
            .iter()
            .filter(|&&member| member != node)
            .fold(1_u64, |product, &member| product.saturating_mul(size(member)));
        total = total.saturating_add(message.saturating_mul(size(node)));
        if message > limits.message || total > limits.total {
            return None;
        }
    }
    Some(decomposition.order.iter().map(|node| node.index()).collect())
}

/// A cost function over some nodes of R, by place in R.
#[derive(Debug, Clone)]
struct Table<C> {
    scope: Vec<usize>,
    /// Row-major over the live options of `scope`, the last member fastest.
    costs: Vec<C>,
}

impl<C: Cost> Table<C> {
    /// Returns the stride of each member of the scope, given the live domain
    /// size of every node of R.
    fn strides(&self, sizes: &[usize]) -> Vec<usize> {
        let mut strides = vec![1; self.scope.len()];
        for index in (0..self.scope.len().saturating_sub(1)).rev() {
            strides[index] = strides[index + 1] * sizes[self.scope[index + 1]];
        }
        strides
    }

    /// Returns the cost at `choices`, an option index for every node of R in
    /// the scope.
    fn cost_at(&self, sizes: &[usize], choices: &[usize]) -> C {
        let offset = self
            .scope
            .iter()
            .zip(self.strides(sizes))
            .map(|(&node, stride)| choices[node] * stride)
            .sum::<usize>();
        self.costs[offset].clone()
    }
}

/// The buckets of the branching nodes of R along π and the scalar.
struct Elimination<C> {
    /// π, as places in R.
    order: Vec<usize>,
    /// Each node of R's place in π, or `None` for a node with one live
    /// option.
    places: Vec<Option<usize>>,
    /// The live domain size of each node of R.
    sizes: Vec<usize>,
    /// The functions in each bucket, by place in π.
    buckets: Vec<Vec<Table<C>>>,
    /// The cost that no branching node's choice changes.
    scalar: C,
}

impl<C: ExactCost> Elimination<C> {
    /// Returns the buckets of `residual` along `order`, π, with the nodes of
    /// one live option conditioned out.
    fn fill(residual: &Residual<C>, order: Vec<usize>) -> Self {
        debug_assert!(
            !C::SATURATES
                || residual
                    .unary
                    .iter()
                    .flatten()
                    .chain(residual.edges.iter().flat_map(|edge| &edge.costs))
                    .all(|cost| *cost >= C::ZERO),
            "every live reparametrised cost of a stable root is non-negative"
        );
        let sizes: Vec<usize> = residual.options.iter().map(Vec::len).collect();
        let mut places = vec![None; sizes.len()];
        for (place, &node) in order.iter().enumerate() {
            places[node] = Some(place);
        }
        let mut unary = residual.unary.clone();
        let mut scalar = C::ZERO;
        for (node, costs) in unary.iter().enumerate() {
            if places[node].is_none() {
                scalar = scalar.plus(costs[0].clone());
            }
        }
        let mut binary = Vec::new();
        for edge in &residual.edges {
            // An endpoint of one live option has one row or one column, so
            // the other endpoint's option indexes the edge's costs.
            match (places[edge.first], places[edge.second]) {
                (Some(first), Some(second)) => binary.push((
                    first.min(second),
                    Table {
                        scope: vec![edge.first, edge.second],
                        costs: edge.costs.clone(),
                    },
                )),
                (Some(_), None) => add_costs(&mut unary[edge.first], &edge.costs),
                (None, Some(_)) => add_costs(&mut unary[edge.second], &edge.costs),
                (None, None) => scalar = scalar.plus(edge.costs[0].clone()),
            }
        }
        let mut buckets: Vec<Vec<Table<C>>> = order
            .iter()
            .map(|&node| {
                vec![Table {
                    scope: vec![node],
                    costs: std::mem::take(&mut unary[node]),
                }]
            })
            .collect();
        for (place, table) in binary {
            buckets[place].push(table);
        }
        Self {
            order,
            places,
            sizes,
            buckets,
            scalar,
        }
    }

    /// Eliminates every bucket along π, sending each message on, and returns
    /// whether it finished before `must_stop` said yes.
    fn eliminate(&mut self, must_stop: impl Fn() -> bool) -> bool {
        for place in 0..self.order.len() {
            if must_stop() {
                return false;
            }
            let Some(message) = self.message(place, &must_stop) else {
                return false;
            };
            match message.scope.first() {
                None => self.scalar.plus_assign(&message.costs[0]),
                Some(&next) => {
                    let next = self.places[next].expect("a message's scope holds branching nodes");
                    self.buckets[next].push(message);
                }
            }
        }
        true
    }

    /// Returns λᵥ of the bucket at `place` in π, its scope in π order, or
    /// `None` if `must_stop` said yes.
    fn message(&self, place: usize, must_stop: impl Fn() -> bool) -> Option<Table<C>> {
        let node = self.order[place];
        let bucket = &self.buckets[place];
        let mut scope: Vec<usize> = bucket
            .iter()
            .flat_map(|table| table.scope.iter().copied())
            .filter(|&member| member != node)
            .collect();
        scope.sort_by_key(|&member| self.places[member]);
        scope.dedup();
        let options = self.sizes[node];
        let factors: Vec<Factor<'_, C>> = bucket
            .iter()
            .map(|table| Factor::new(table, node, &scope, &self.sizes))
            .collect();
        let mut tuples = Tuples::new(&scope, &self.sizes, factors);
        let mut costs = Vec::with_capacity(scope.iter().map(|&member| self.sizes[member]).product());
        loop {
            if !costs.is_empty() && costs.len() % TUPLES_PER_STOP_CHECK == 0 && must_stop() {
                return None;
            }
            let least = (0..options)
                .map(|option| tuples.sum_at(option))
                .fold(C::INFINITY, |least, cost| if cost < least { cost } else { least });
            costs.push(least);
            if !tuples.advance() {
                break;
            }
        }
        Some(Table { scope, costs })
    }

    /// Returns an option index for every node of R that together cost v*:
    /// each branching node's least option given the later ones, the lowest
    /// on a tie, and the only one of every other node.
    fn recover(&self) -> Vec<usize> {
        let mut choices = vec![0; self.sizes.len()];
        for (place, &node) in self.order.iter().enumerate().rev() {
            let sum_at = |choices: &mut Vec<usize>, option: usize| {
                choices[node] = option;
                self.buckets[place]
                    .iter()
                    .fold(C::ZERO, |sum, table| sum.plus(table.cost_at(&self.sizes, choices)))
            };
            let mut best = (0, sum_at(&mut choices, 0));
            for option in 1..self.sizes[node] {
                let cost = sum_at(&mut choices, option);
                if cost < best.1 {
                    best = (option, cost);
                }
            }
            choices[node] = best.0;
        }
        choices
    }
}

/// Adds `terms`, one per live option, to `costs`.
fn add_costs<C: Cost>(costs: &mut [C], terms: &[C]) {
    for (cost, term) in costs.iter_mut().zip(terms) {
        cost.plus_assign(term);
    }
}

/// A function of a bucket, read along the tuples of the bucket's message
/// scope.
struct Factor<'t, C> {
    costs: &'t [C],
    /// The stride of the bucket's own node.
    own: usize,
    /// For each member of the message scope, how far the offset moves when
    /// that member's option rises and every later member's wraps to 0.
    jumps: Vec<isize>,
    /// The offset of the current tuple with the own node at option 0.
    offset: usize,
}

impl<'t, C: Cost> Factor<'t, C> {
    /// Returns `table`, a function of the bucket of `node`, read along the
    /// tuples of `scope`, at the first tuple.
    fn new(table: &'t Table<C>, node: usize, scope: &[usize], sizes: &[usize]) -> Self {
        let strides = table.strides(sizes);
        let stride_of = |member: usize| {
            table
                .scope
                .iter()
                .position(|&other| other == member)
                .map_or(0, |index| strides[index])
        };
        let scope_strides: Vec<usize> = scope.iter().map(|&member| stride_of(member)).collect();
        let jumps = (0..scope.len())
            .map(|index| {
                let wrapped: usize = (index + 1..scope.len())
                    .map(|later| (sizes[scope[later]] - 1) * scope_strides[later])
                    .sum();
                scope_strides[index] as isize - wrapped as isize
            })
            .collect();
        Self {
            costs: &table.costs,
            own: stride_of(node),
            jumps,
            offset: 0,
        }
    }
}

/// The tuples of a message scope's live option indices in row-major order,
/// the last member fastest, with the bucket's functions read along them.
struct Tuples<'t, C> {
    digits: Vec<usize>,
    sizes: Vec<usize>,
    factors: Vec<Factor<'t, C>>,
}

impl<'t, C: Cost> Tuples<'t, C> {
    /// Returns the tuples of `scope`, at the first, where `sizes` gives the
    /// live domain size of every node of R.
    fn new(scope: &[usize], sizes: &[usize], factors: Vec<Factor<'t, C>>) -> Self {
        Self {
            digits: vec![0; scope.len()],
            sizes: scope.iter().map(|&member| sizes[member]).collect(),
            factors,
        }
    }

    /// Returns the sum of the functions at the current tuple with the own
    /// node at `option`, added in the bucket's order.
    fn sum_at(&self, option: usize) -> C {
        self.factors.iter().fold(C::ZERO, |sum, factor| {
            sum.plus(factor.costs[factor.offset + option * factor.own].clone())
        })
    }

    /// Moves to the next tuple and returns whether there was one.
    fn advance(&mut self) -> bool {
        for index in (0..self.digits.len()).rev() {
            self.digits[index] += 1;
            if self.digits[index] < self.sizes[index] {
                for factor in &mut self.factors {
                    factor.offset = factor.offset.wrapping_add_signed(factor.jumps[index]);
                }
                return true;
            }
            self.digits[index] = 0;
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use campion_core::Lex;

    use super::*;
    use crate::search::residual::ResidualEdge;

    const LIMITS: BucketLimits = BucketLimits {
        message: 1 << 20,
        total: 1 << 24,
    };

    /// The gate multiplies domain sizes over separators and bags, refuses at
    /// either limit, saturates instead of overflowing, and ignores nodes of
    /// one live option.
    #[test]
    fn the_gate_bounds_messages_and_bag_tuples() {
        // A path of three nodes with 4 options: messages of 4, bag tuples
        // 16 + 16 + 4.
        let path = [[0, 1], [1, 2]];
        assert_eq!(narrow_order(&[4, 4, 4], &path, LIMITS), Some(vec![0, 1, 2]));
        let tight = BucketLimits { message: 4, total: 36 };
        assert!(narrow_order(&[4, 4, 4], &path, tight).is_some());
        assert!(narrow_order(&[4, 4, 4], &path, BucketLimits { message: 3, ..tight }).is_none());
        assert!(narrow_order(&[4, 4, 4], &path, BucketLimits { total: 35, ..tight }).is_none());

        // K₈ with 8 options: a separator of seven nodes holds 8⁷ = 2²¹.
        let clique: Vec<[usize; 2]> = (0..8)
            .flat_map(|first| (first + 1..8).map(move |second| [first, second]))
            .collect();
        assert!(narrow_order(&[8; 8], &clique, LIMITS).is_none());

        // Products far beyond u64 saturate rather than wrap around to pass.
        let huge = [usize::MAX; 3];
        let unlimited = BucketLimits {
            message: u64::MAX - 1,
            total: u64::MAX - 1,
        };
        assert!(narrow_order(&huge, &path, unlimited).is_none());

        // A node of one live option between them separates nothing.
        assert_eq!(narrow_order(&[4, 1, 4], &path, tight), Some(vec![0, 2]));
    }

    #[test]
    fn the_range_check_adds_each_tables_largest_trailing_magnitude() {
        let half = 1 << 62;
        let residual = |entry: i64| Residual {
            nodes: vec![NodeId::new(0), NodeId::new(1)],
            options: vec![vec![0, 1, 2], vec![0, 1]],
            unary: vec![
                vec![Lex::new([0, half - 3]), Lex::new([0, 1]), Lex::INFINITY],
                vec![Lex::new([0, 0]), Lex::new([0, -1])],
            ],
            edges: vec![ResidualEdge {
                first: 0,
                second: 1,
                costs: vec![
                    Lex::ZERO,
                    Lex::new([0, entry]),
                    Lex::ZERO,
                    Lex::ZERO,
                    Lex::ZERO,
                    Lex::ZERO,
                ],
            }],
        };
        let constant = Lex::new([5, -half]);

        // 2⁶² + (2⁶² − 3) + 1 + 1 is i64::MAX; ∞ adds nothing.
        assert!(sums_stay_in_range(&residual(1), constant));
        assert!(!sums_stay_in_range(&residual(-2), constant));
    }
}
