//! Improving-substitution pruning at the root (Shekhovtsov, Swoboda &
//! Savchynskyy, arXiv 1508.07902), which
//! [`Config::subst`](crate::exact::Config::subst) turns on.
//!
//! **The residual problem R.** The pass works on the problem that the stable
//! root's working graph holds: its nodes N that no reduction eliminated, their
//! live options, the reparametrised unary costs c̃ and the reparametrised
//! costs C̃ of the connected edges between them. For every assignment x of N,
//! c₀ + E_R(x) is the least normalised cost of an assignment of every node
//! that extends x (the reduction contract of [`crate::reduction`]). So an
//! option that no optimum of R uses is in no optimum of the instance within
//! the current domains.
//!
//! **The map class** (the paper's P^{2,y}, Def 2.4). A test labelling y picks
//! one live option yᵤ per node of N: the incumbent's option where it is live,
//! otherwise the option of least c̃, the lowest on a tie. Each node splits its
//! live options into a kept set Kᵤ ∋ yᵤ and a substituted set Yᵤ, and the map
//! p sends every option of Yᵤ to yᵤ and leaves Kᵤ alone. p is *strictly
//! improving* when E_R(p(x)) < E_R(x) for every x that p changes (Def 2.1).
//! Then no optimum of R uses an option of Y (Prop 2.2), and every one of them
//! can be removed while every optimum is kept.
//!
//! **The difference problem** (eq. 4 and 10). g has the same nodes, options
//! and edges as R, with
//!
//! - gᵤ(i) = c̃ᵤ(i) − c̃ᵤ(pᵤ(i)), so zero on Kᵤ;
//! - gᵤᵥ(i, j) = C̃ᵤᵥ(i, j) − C̃ᵤᵥ(pᵤ(i), pᵥ(j)), so zero on Kᵤ × Kᵥ;
//!
//! and E_g(x) = E_R(x) − E_R(p(x)) for every x of finite cost. p is strictly
//! improving when E_g(x) > 0 for every x with some xᵤ ∈ Yᵤ.
//!
//! **The reduced difference problem ḡ** (Def 6.1, checked against the
//! paper). ḡᵤ = gᵤ, and with Δᵥᵤ(j) = min over i′ ∈ Kᵤ of gᵤᵥ(i′, j) and
//! Δᵤᵥ(i) = min over j′ ∈ Kᵥ of gᵤᵥ(i, j′),
//!
//! | ḡᵤᵥ(i, j) | j ∈ Kᵥ | j ∈ Yᵥ |
//! |---|---|---|
//! | i ∈ Kᵤ | 0 | Δᵥᵤ(j) |
//! | i ∈ Yᵤ | Δᵤᵥ(i) | min(Δᵤᵥ(i) + Δᵥᵤ(j), gᵤᵥ(i, j)) |
//!
//! Every entry of ḡ is a minimum that includes the entry of g, or equals g's
//! zero, so ḡ ≤ g on every assignment of finite cost, and a lower bound on
//! E_ḡ bounds E_g. That is the only property soundness needs; the paper's
//! Theorem 6.2 shows that the truncation loses no map. E_ḡ(y) = 0, so its
//! least cost is at most 0.
//!
//! **∞ entries.** A finite pair whose image under p is ∞ would map an
//! assignment of finite cost to an infeasible one. Before each bound, the
//! pass moves to K every substituted option of such a pair, both if both are
//! substituted, until no finite pair has an ∞ image. Then g is ∞ exactly
//! where C̃ is, and ḡ's ∞ entries are a subset of R's, so the root's hard arc
//! consistency leaves the difference engine nothing to remove. Every live c̃
//! of a stable root is finite, so the unary differences are finite.
//!
//! **The dual.** ḡ becomes an instance through the [`Builder`](crate::model::Instance::builder),
//! which normalises its tables and keeps the shift as the instance offset,
//! with one option per live option of R. A separate search state runs the
//! search's own soft arc consistency on it without reductions or dead-end
//! elimination, without an upper bound, then on i64 VACε on the instance
//! scaled by K = 1000 (D16). Only removals could break the reading below,
//! and none happens; the pass gives up if one does. The difference state
//! never touches the search's Δ state. Its reparametrisation gives, for
//! every x,
//!
//!   K·E_ḡ(x) ≥ c₀^ḡ + offset + c̃^ḡᵤ(xᵤ) for each node u,
//!
//! in the scaled instance's own units, because every other reparametrised
//! cost is non-negative.
//!
//! **The iteration** (the paper's Algorithm 4 without its speed-ups). It
//! starts from Kᵤ = {yᵤ}. Each round builds ḡ and bounds it. Write B for
//! c₀^ḡ + offset. The options of ḡ whose c̃^ḡ is zero, and the pairs whose
//! reparametrised cost is zero, form a constraint network; its arc-consistency
//! closure holds the *active* options (the paper's Def 5.1). Every x of zero
//! reparametrised cost is a solution of that network, so it uses active
//! options only. The round moves to K
//!
//! - every active option of Y; or, when Y has none and B < 0,
//! - every option of Y with c̃^ḡᵤ(i) ≤ −B.
//!
//! When no option moves, every x that p changes has E_ḡ(x) > 0: if B ≥ 0, x
//! uses an inactive option, so some reparametrised term of x is positive; if
//! B < 0, x uses an option with B + c̃^ḡᵤ(xᵤ) > 0. So E_g(x) ≥ E_ḡ(x) > 0, p is
//! strictly improving, and the pass removes Y with
//! [`Reason::Substitution`](crate::working::Reason::Substitution). If K takes
//! every option it removes nothing. Each round moves at least one option, so
//! there are at most Σ(|live(u)| − 1) rounds. Each round rebuilds ḡ and its
//! dual from scratch. The pass asks the search's stop condition before each
//! round and removes nothing once the budget is spent, so it overruns a time
//! limit by at most one round.
//!
//! VAC alone does not suffice for the bound test: it guarantees that the
//! closure is non-empty, not that every option of zero c̃^ḡ lies in it, so a
//! rule that kept only options with c̃^ḡ > −B would move options that no
//! assignment of zero cost uses. With an arc-consistent dual, the active rule
//! moves what the paper's O_u ∩ Y_u moves (Algorithm 2). Maximality would
//! need a relative-interior dual, which VACε does not promise, so the pass
//! may keep options the paper's method would remove.
//!
//! **Arithmetic.** On i64 the live c̃ and C̃ are non-negative, so every
//! difference of two of them is exact. A sum Δᵤᵥ(i) + Δᵥᵤ(j) may saturate,
//! but the entry takes the minimum with gᵤᵥ(i, j), so it stays at most g.
//! c₀^ḡ lies between 0 and −offset, so B is exact, and the test compares c̃^ḡ
//! with −B without forming another sum; a negation that saturates only moves
//! more options to K. The active rule compares costs with zero only. On f64
//! the differences round, as dead-end elimination's comparisons do (D2).
//!
//! **Certificate.** On i64, when the root has a certificate, the pass returns
//! a [`SubstitutionCertificate`] of the root certificate before the pass, N,
//! y, Y, K and the difference state's own certificate, which
//! [`SubstitutionCertificate::check`] confirms from the instance alone.

use std::num::NonZeroU32;

use campion_core::Cost;

use super::{Outcome, SearchState, Settings};
use crate::bitset::Bitset;
use crate::builder::BuildError;
use crate::certificate::{SubstitutionCertificate, zero_closure};
use crate::exact::{ExactCost, Vac};
use crate::model::{Instance, NodeId};
use crate::propagation::{Classes, Stop};
use crate::working::{AtFirst, NoObserver, Observer, Reason, Side, WorkerId, WorkingGraph};

/// K, the factor of the difference instance that VACε runs on (D16).
const VAC_SCALE: NonZeroU32 = Vac::ROOT.scale;

/// What one run of the pass did. Search needs only the removals in the
/// graph; tests read this.
#[derive(Debug, Clone)]
#[cfg_attr(not(test), expect(dead_code, reason = "only tests read what the pass reports"))]
pub(crate) struct Substitution {
    /// How many options it removed.
    pub(crate) removed: usize,
    /// On i64, what proves the removals, if the root had a certificate and
    /// the pass removed any option.
    pub(crate) certificate: Option<SubstitutionCertificate>,
}

/// Removes, from the stable root in `graph`, every option that a strictly
/// improving substitution to the test labelling displaces, as the
/// [module documentation](self) describes. `incumbent` is the incumbent's
/// assignment, if there is one, and `classes` the search's propagator
/// classes, whose soft arc consistency bounds the difference problem. The
/// pass asks `must_stop` before each round and removes nothing once it says
/// yes.
pub(crate) fn substitute<C: ExactCost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    classes: Classes,
    incumbent: Option<&[usize]>,
    must_stop: impl Fn() -> bool,
) -> Substitution {
    let nothing = Substitution {
        removed: 0,
        certificate: None,
    };
    let residual = Residual::of_graph(graph);
    let Some(test) = residual.test_labelling(incumbent) else {
        return nothing;
    };
    let Some(proof) = prove_substitution(&residual, &test, classes, must_stop) else {
        return nothing;
    };
    let base = C::root_certificate(graph, None);
    let mut removed = 0;
    for (position, substituted) in proof.substituted.iter().enumerate() {
        let node = residual.nodes[position];
        let options = &residual.options[position];
        let target = options[test[position]];
        for index in substituted.iter() {
            graph.remove_option(node, options[index], Reason::Substitution { target });
            removed += 1;
        }
    }
    let certificate = base
        .zip(proof.dual)
        .map(|(base, dual)| residual.certificate(base, &test, &proof.substituted, dual, proof.scale));
    Substitution { removed, certificate }
}

/// The residual problem R: the nodes that no reduction eliminated, in id
/// order, with their live options, reparametrised unary costs and the
/// reparametrised costs of the edges between them. Options are numbered by
/// their place among their node's live options, and nodes by their place in
/// `nodes`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Residual<C> {
    pub(crate) nodes: Vec<NodeId>,
    /// Each node's live options, ascending.
    pub(crate) options: Vec<Vec<usize>>,
    /// c̃ of each node's live options.
    pub(crate) unary: Vec<Vec<C>>,
    /// The edges, ordered by their endpoints, the lower first.
    pub(crate) edges: Vec<ResidualEdge<C>>,
}

/// An edge of R between the nodes at `first` < `second`.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct ResidualEdge<C> {
    pub(crate) first: usize,
    pub(crate) second: usize,
    /// C̃, a row for each option of `first` and a column for each of
    /// `second`.
    pub(crate) costs: Vec<C>,
}

impl<C> ResidualEdge<C> {
    fn cols(&self, residual: &Residual<C>) -> usize {
        residual.options[self.second].len()
    }
}

/// A strictly improving substitution and what proved it.
struct Proof {
    /// Y, per node of R.
    substituted: Vec<Bitset>,
    /// The final difference state's certificate, on i64.
    dual: Option<crate::certificate::Certificate>,
    /// K, if VACε ran on the difference instance scaled by it.
    scale: Option<NonZeroU32>,
}

/// Returns the substituted sets of a strictly improving substitution of
/// `residual` to `test`, found by the iteration, or `None` if it keeps every
/// option, cannot bound a difference problem or `must_stop` says yes before
/// a round.
fn prove_substitution<C: ExactCost>(
    residual: &Residual<C>,
    test: &[usize],
    classes: Classes,
    must_stop: impl Fn() -> bool,
) -> Option<Proof> {
    let mut substituted: Vec<Bitset> = residual
        .options
        .iter()
        .zip(test)
        .map(|(options, &target)| {
            let mut all = Bitset::new(options.len());
            (0..options.len())
                .filter(|&index| index != target)
                .for_each(|index| all.insert(index));
            all
        })
        .collect();
    residual.close(test, &mut substituted);
    let classes = Classes {
        reductions: None,
        dead_end_elimination: false,
        ..classes
    };
    loop {
        if must_stop() || substituted.iter().all(|options| options.count() == 0) {
            return None;
        }
        let unscaled = residual.reduced_difference(test, &substituted).ok()?;
        let (instance, scale) = match scaled_difference(&unscaled, VAC_SCALE) {
            Some(scaled) => (scaled, Some(VAC_SCALE)),
            None => (unscaled, None),
        };
        let bound = bound_difference(&instance, scale.is_some(), classes, &substituted)?;
        if bound.unproved.is_empty() {
            return Some(Proof {
                substituted,
                dual: bound.dual,
                scale,
            });
        }
        for (position, index) in bound.unproved {
            substituted[position].remove(index);
        }
        residual.close(test, &mut substituted);
    }
}

/// Returns `instance` with every finite cost multiplied by `scale`, or `None`
/// on f64 or if the costs leave the range.
pub(crate) fn scaled_difference<C: ExactCost>(instance: &Instance<C>, scale: NonZeroU32) -> Option<Instance<C>> {
    C::scaled(instance, scale).ok()
}

/// What the dual of one difference problem shows.
struct DualBound {
    /// The substituted options, as (node, option) of R, that it cannot prove
    /// strictly improving.
    unproved: Vec<(usize, usize)>,
    /// The difference state's certificate, on i64, when `unproved` is empty.
    dual: Option<crate::certificate::Certificate>,
}

/// Bounds the difference `instance` with the soft arc consistency of
/// `classes`, then VACε if it `is_scaled`, all without an upper bound, and
/// returns which of `substituted` its reparametrisation cannot prove. Returns
/// `None` if the engine removed an option or failed, which the ∞ closure
/// rules out.
fn bound_difference<C: ExactCost>(
    instance: &Instance<C>,
    is_scaled: bool,
    classes: Classes,
    substituted: &[Bitset],
) -> Option<DualBound> {
    let mut state = SearchState::with_observer(instance, Settings::new(classes), WorkerId::default(), NoObserver, &[]);
    let mut outcome = state
        .propagate(C::INFINITY, Stop::AtFixpoint)
        .expect("a new state takes any bound");
    if outcome == Outcome::Stable && is_scaled {
        outcome = C::enforce_vac(&mut state, C::INFINITY, Stop::AtFixpoint);
    }
    let graph = state.graph();
    let is_whole = (0..graph.node_count()).all(|index| {
        let domain = graph.domain(NodeId::new(index));
        domain.count() == domain.len()
    });
    debug_assert!(
        outcome == Outcome::Stable && is_whole,
        "the closure leaves the difference engine nothing to remove"
    );
    if outcome != Outcome::Stable || !is_whole {
        return None;
    }
    // c₀ lies between 0 and −offset, so the sum is exact.
    let deficit = C::ZERO.minus(graph.constant().plus(instance.offset()));
    let substituted_options = || {
        substituted
            .iter()
            .enumerate()
            .flat_map(|(position, options)| options.iter().map(move |index| (position, index)))
    };
    let active = zero_closure_of(graph);
    let is_active = |&(position, index): &(usize, usize)| active[position].contains(index);
    let mut unproved: Vec<(usize, usize)> = substituted_options().filter(is_active).collect();
    // With a deficit, an option outside the closure needs c̃ above it.
    if unproved.is_empty() && deficit > C::ZERO {
        unproved = substituted_options()
            .filter(|&(position, index)| graph.unary_cost(NodeId::new(position), index) <= deficit)
            .collect();
    }
    let dual = if unproved.is_empty() {
        C::root_certificate(graph, None)
    } else {
        None
    };
    Some(DualBound { unproved, dual })
}

/// Returns, per node of the difference `graph`, its active options: those
/// that survive arc consistency on its options and pairs of zero
/// reparametrised cost ([`zero_closure`]).
fn zero_closure_of<C: Cost>(graph: &WorkingGraph<'_, C, NoObserver>) -> Vec<Bitset> {
    let count = graph.node_count();
    let zeros = (0..count)
        .map(NodeId::new)
        .map(|node| {
            let mut zeros = Bitset::new(graph.domain(node).len());
            for option in graph.domain(node).iter() {
                if graph.unary_cost(node, option) == C::ZERO {
                    zeros.insert(option);
                }
            }
            zeros
        })
        .collect();
    let edges: Vec<_> = (0..count)
        .map(NodeId::new)
        .flat_map(|node| {
            let entries = graph.adjacent(node).iter().filter(|entry| entry.side == Side::First);
            entries.map(move |entry| (node.index(), entry.neighbour.index(), entry.edge))
        })
        .collect();
    let pairs: Vec<(usize, usize)> = edges.iter().map(|&(first, second, _)| (first, second)).collect();
    zero_closure(zeros, &pairs, |index, row, col| {
        graph.reparametrised::<AtFirst>(edges[index].2).cost(row, col) == C::ZERO
    })
}

impl<C: Cost> Residual<C> {
    /// Returns R of the root in `graph`.
    fn of_graph<Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let nodes: Vec<NodeId> = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node))
            .collect();
        let mut positions = vec![usize::MAX; graph.node_count()];
        for (position, node) in nodes.iter().enumerate() {
            positions[node.index()] = position;
        }
        let options: Vec<Vec<usize>> = nodes.iter().map(|&node| graph.domain(node).iter().collect()).collect();
        let unary = nodes
            .iter()
            .zip(&options)
            .map(|(&node, options)| options.iter().map(|&option| graph.unary_cost(node, option)).collect())
            .collect();
        let mut edges: Vec<ResidualEdge<C>> = Vec::new();
        for (first, &node) in nodes.iter().enumerate() {
            for entry in graph.adjacent(node).iter().filter(|entry| entry.side == Side::First) {
                let second = positions[entry.neighbour.index()];
                let matrix = graph.reparametrised::<AtFirst>(entry.edge);
                let costs = options[first]
                    .iter()
                    .flat_map(|&own| options[second].iter().map(move |&other| (own, other)))
                    .map(|(own, other)| matrix.cost(own, other))
                    .collect();
                edges.push(ResidualEdge { first, second, costs });
            }
        }
        edges.sort_by_key(|edge| (edge.first, edge.second));
        Self {
            nodes,
            options,
            unary,
            edges,
        }
    }

    /// Returns the test labelling y, one live option per node: the
    /// incumbent's option where it is live, otherwise the option of least
    /// c̃, the lowest on a tie. Returns `None` if some live option has an ∞
    /// c̃, which a stable root rules out.
    fn test_labelling(&self, incumbent: Option<&[usize]>) -> Option<Vec<usize>> {
        let mut test = Vec::with_capacity(self.nodes.len());
        for ((node, options), unary) in self.nodes.iter().zip(&self.options).zip(&self.unary) {
            if unary.iter().any(|cost| cost.is_infinite()) {
                return None;
            }
            let preferred = incumbent.and_then(|assignment| options.binary_search(&assignment[node.index()]).ok());
            let cheapest =
                (0..options.len()).reduce(|best, index| if unary[index] < unary[best] { index } else { best });
            test.push(preferred.or(cheapest)?);
        }
        Some(test)
    }

    /// Moves to K every substituted option of a pair of finite C̃ whose
    /// image under the substitution is ∞, both if both are substituted,
    /// until there is none.
    pub(crate) fn close(&self, test: &[usize], substituted: &mut [Bitset]) {
        loop {
            let unsafe_options = self.unsafe_options(test, substituted);
            if unsafe_options.is_empty() {
                return;
            }
            for (position, index) in unsafe_options {
                substituted[position].remove(index);
            }
        }
    }

    /// Returns the substituted options, as (node, option) of R, of the
    /// pairs of finite C̃ whose image under the substitution is ∞.
    pub(crate) fn unsafe_options(&self, test: &[usize], substituted: &[Bitset]) -> Vec<(usize, usize)> {
        let mut found = Vec::new();
        for edge in &self.edges {
            let cols = edge.cols(self);
            let (first, second) = (&substituted[edge.first], &substituted[edge.second]);
            let image = |index: usize, set: &Bitset, target: usize| if set.contains(index) { target } else { index };
            for row in 0..self.options[edge.first].len() {
                for col in 0..cols {
                    if !(first.contains(row) || second.contains(col)) || edge.costs[row * cols + col].is_infinite() {
                        continue;
                    }
                    let (to_row, to_col) = (
                        image(row, first, test[edge.first]),
                        image(col, second, test[edge.second]),
                    );
                    if edge.costs[to_row * cols + to_col].is_infinite() {
                        if first.contains(row) {
                            found.push((edge.first, row));
                        }
                        if second.contains(col) {
                            found.push((edge.second, col));
                        }
                    }
                }
            }
        }
        found
    }

    /// Returns ḡ of the substitution to `test` with the substituted sets
    /// `substituted` as an instance, one node per node of R and one option
    /// per live option, without the edges whose ḡ is zero. The substitution
    /// must be closed ([`close`](Self::close)).
    pub(crate) fn reduced_difference(&self, test: &[usize], substituted: &[Bitset]) -> Result<Instance<C>, BuildError> {
        let mut builder = Instance::builder();
        for ((unary, set), &target) in self.unary.iter().zip(substituted).zip(test) {
            let costs = (0..unary.len())
                .map(|index| {
                    if set.contains(index) {
                        unary[index].minus(unary[target])
                    } else {
                        C::ZERO
                    }
                })
                .collect();
            builder.add_node(costs)?;
        }
        for edge in &self.edges {
            let costs = self.reduced_edge(edge, test, substituted);
            if costs.iter().all(|&cost| cost == C::ZERO) {
                continue;
            }
            let rows = self.options[edge.first].len();
            let matrix = builder.add_matrix(rows, edge.cols(self), costs)?;
            builder.add_edge(NodeId::new(edge.first), NodeId::new(edge.second), matrix)?;
        }
        builder.build()
    }

    /// Returns ḡ of `edge`, row-major, as the module documentation's table
    /// gives it.
    fn reduced_edge(&self, edge: &ResidualEdge<C>, test: &[usize], substituted: &[Bitset]) -> Vec<C> {
        let (rows, cols) = (self.options[edge.first].len(), edge.cols(self));
        let (first, second) = (&substituted[edge.first], &substituted[edge.second]);
        let image = |index: usize, set: &Bitset, target: usize| if set.contains(index) { target } else { index };
        // g; after the closure an ∞ image has an ∞ entry, so g is ∞ there.
        let difference = |row: usize, col: usize| {
            let mapped = edge.costs[image(row, first, test[edge.first]) * cols + image(col, second, test[edge.second])];
            if mapped.is_infinite() {
                C::INFINITY
            } else {
                edge.costs[row * cols + col].minus(mapped)
            }
        };
        // Δᵤᵥ(i) for the rows and Δᵥᵤ(j) for the columns; K is never empty.
        let row_least: Vec<C> = (0..rows)
            .map(|row| {
                lowest(
                    (0..cols)
                        .filter(|&col| !second.contains(col))
                        .map(|col| difference(row, col)),
                )
            })
            .collect();
        let col_least: Vec<C> = (0..cols)
            .map(|col| {
                lowest(
                    (0..rows)
                        .filter(|&row| !first.contains(row))
                        .map(|row| difference(row, col)),
                )
            })
            .collect();
        let mut costs = Vec::with_capacity(rows * cols);
        for (row, &at_row) in row_least.iter().enumerate() {
            for (col, &at_col) in col_least.iter().enumerate() {
                costs.push(match (first.contains(row), second.contains(col)) {
                    (false, false) => C::ZERO,
                    (false, true) => at_col,
                    (true, false) => at_row,
                    (true, true) => lowest([at_row.plus(at_col), difference(row, col)].into_iter()),
                });
            }
        }
        costs
    }

    /// Returns the certificate of the substitution to `test` with the
    /// substituted sets `substituted`, both numbered as R numbers options,
    /// on the root certificate `base` before its removals and the difference
    /// state's `dual`.
    fn certificate(
        &self,
        base: crate::certificate::Certificate,
        test: &[usize],
        substituted: &[Bitset],
        dual: crate::certificate::Certificate,
        scale: Option<NonZeroU32>,
    ) -> SubstitutionCertificate {
        let mut nodes = Bitset::new(base.domains.len());
        for node in &self.nodes {
            nodes.insert(node.index());
        }
        let test = self
            .options
            .iter()
            .zip(test)
            .map(|(options, &index)| options[index])
            .collect();
        let substituted = self
            .nodes
            .iter()
            .zip(&self.options)
            .zip(substituted)
            .map(|((node, options), set)| {
                let mut original = Bitset::new(base.domains[node.index()].len());
                set.iter().for_each(|index| original.insert(options[index]));
                original
            })
            .collect();
        SubstitutionCertificate {
            base,
            nodes,
            test,
            substituted,
            dual,
            scale,
        }
    }
}

/// Returns the least of `costs`, ∞ if there are none.
fn lowest<C: Cost>(costs: impl Iterator<Item = C>) -> C {
    costs.fold(C::INFINITY, |least, cost| if cost < least { cost } else { least })
}
