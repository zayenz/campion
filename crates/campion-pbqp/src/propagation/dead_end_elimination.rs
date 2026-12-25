//! Dead-end elimination: removes an option b of a node when another option
//! a, its witness, is no worse in every completion that could still beat
//! the upper bound (de Givry, Prestwich & O'Sullivan 2013).
//!
//! **The test.** Write c̃ for the reparametrised unary costs, C̃ for the
//! reparametrised edge costs, c₀ for the constant and `top` for the pruning
//! top. A check of a over b at node i fails at once if c̃ᵢ(a) > c̃ᵢ(b).
//! Otherwise it takes, on each live edge e at i with far end j:
//!
//! - δₑ, the most that C̃(a, t) exceeds C̃(b, t) over the live options t of j
//!   that b can take below `top`, those with
//!   c₀ + c̃ᵢ(b) + c̃ⱼ(t) + C̃(b, t) < `top`, or zero if it never does; and
//! - mₑ, the most that C̃(a, t) costs over every live option t of j.
//!
//! If Δ = c̃ᵢ(a) + Σ δₑ is at most c̃ᵢ(b), the check removes b, together with
//! every other option u ≠ a with c̃ᵢ(u) ≥ U = c̃ᵢ(a) + Σ mₑ. That is Eq. 4 of
//! the paper with its tuples discarded against `top`, and Eq. 3 for the
//! further removals. Every removal names a as its witness.
//!
//! **Why it is sound.** Every reparametrised cost over live options is at
//! least zero. So a completion τ that b extends below `top` gives each
//! partner option τⱼ an admissible tuple with b on every edge, and τ ∪ a
//! costs at most Δ − c̃ᵢ(b) ≤ 0 more than τ ∪ b. For Eq. 3, τ ∪ a costs at
//! most U more than c₀ and the rest of τ, and τ ∪ u at least c̃ᵢ(u) ≥ U
//! more. Removing b, or u, therefore keeps an assignment of least cost
//! below `top`, though not every one: DEE keeps an optimum, but not every
//! optimal assignment. A removal derived under `top` holds at every lower
//! top. The witness is never removed in its own check, so the class never
//! empties a domain. Eliminated nodes are skipped; their costs already sit
//! in the unary costs of their neighbours.
//!
//! **Arithmetic.** The comparisons are exact, with no tolerance, on both
//! cost types. A tuple with C̃(b, t) = ∞ is never admissible, even when
//! `top` is ∞, so the subtraction never meets ∞. A sum that saturates makes
//! Δ or U ∞, which fails its test. On a lexicographic cost, a partial sum
//! whose trailing component passes the
//! [working range](crate::working#working-range) counts as ∞ in the same
//! way, before the next edge's term could take it out of `i64`. On f64 a
//! removal can lose at most the rounding error of the reparametrised costs.
//!
//! **The pairs.** A check of node i looks at its restricted pairs (DEEr,
//! Algorithm 2 of the paper): a is the lowest option of least c̃ᵢ and b the
//! highest option of greatest c̃ᵢ. It checks a over b, and b over a if that
//! removed nothing, and repeats on the new pair while either removes an
//! option and two remain. toulbar2 takes its EAC support value as a; Campion
//! keeps none per node and takes the least unary cost instead, so node counts
//! can differ from toulbar2's DEE=1. A node that
//! [`check_every_pair`](DeadEndElimination::check_every_pair) marked is
//! checked once over every pair of live options instead, a over b and then b
//! over a, in index order: soft neighbourhood substitutability, toulbar2's
//! DEE=2.
//!
//! **Queues.** The class mirrors existential projection's two queues: the
//! changed nodes, and candidates refilled from them in ascending id, each
//! node followed by its neighbours. A node changes when it loses an option,
//! when cost moves between it and an edge, and when an edge at it is created
//! or disconnected. A rise of c₀ or a fall of `top` wakes nothing, which is
//! weaker but deterministic. A check that removes an option queues the
//! node's neighbours. The class only removes options, so it ends on any cost
//! type without a budget, and it keeps no hints, so forks and undo need
//! nothing.

use campion_core::Cost;

use super::{PropagatorClass, Wipeout, Worklist};
use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::working::{
    Adjacent, AtFirst, AtSecond, GraphChange, GraphEdge, Observer, Orientation, RangeFault, Reason, Side, WorkingGraph,
};

/// The dead-end elimination class.
#[derive(Debug, Clone)]
pub(super) struct DeadEndElimination {
    /// Nodes whose options or costs changed since the candidates were last
    /// refilled.
    changed: Bitset,
    /// Nodes to check, oldest first.
    candidates: Worklist,
    /// Nodes still owed a check of every pair of options in this run.
    every_pair: Bitset,
}

impl DeadEndElimination {
    /// Queues every node as a candidate.
    pub(super) fn new<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>) -> Self {
        let nodes = graph.node_count();
        Self {
            changed: Bitset::new(nodes),
            candidates: Worklist::full(nodes),
            every_pair: Bitset::new(nodes),
        }
    }

    /// Has the next run check every node once over every pair of its live
    /// options, rather than only its restricted pairs.
    pub(super) fn check_every_pair(&mut self) {
        for index in 0..self.every_pair.len() {
            self.every_pair.insert(index);
            self.candidates.push(index);
        }
    }

    /// Drops all queued work.
    pub(super) fn clear(&mut self) {
        self.candidates.clear();
        self.changed.clear();
        self.every_pair.clear();
    }

    /// Pops the next candidate, refilling the candidates from the changed
    /// nodes first if there are none.
    fn pop<C: Cost, Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>) -> Option<usize> {
        if let Some(index) = self.candidates.pop() {
            return Some(index);
        }
        for index in self.changed.iter() {
            let node = NodeId::new(index);
            if !graph.is_eliminated(node) {
                self.candidates.push(index);
            }
            for entry in graph.adjacent(node) {
                self.candidates.push(entry.neighbour.index());
            }
        }
        self.changed.clear();
        self.candidates.pop()
    }
}

impl<C: Cost> PropagatorClass<C> for DeadEndElimination {
    /// Marks the node that lost an option, the endpoint into or out of whose
    /// unary costs an edge moved cost, and both endpoints of a created or
    /// disconnected edge as changed.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange) {
        match change {
            GraphChange::OptionRemoved { node, .. } => self.changed.insert(node.index()),
            GraphChange::EdgeProjected { edge, side, .. } | GraphChange::EdgeExtended { edge, side, .. } => {
                self.changed.insert(graph.endpoint(edge, side).index());
            }
            GraphChange::EdgeCreated { edge } | GraphChange::EdgeDisconnected { edge } => {
                let (first, second) = graph.endpoints(edge);
                self.changed.insert(first.index());
                self.changed.insert(second.index());
            }
        }
    }

    /// Checks the next candidate, unless it is eliminated, over every pair if
    /// it is owed that and over its restricted pairs otherwise, and queues
    /// its neighbours if the check removed an option.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        top: C,
        _blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout> {
        let Some(index) = self.pop(graph) else {
            return Ok(false);
        };
        let node = NodeId::new(index);
        let is_owed_every_pair = self.every_pair.contains(index);
        self.every_pair.remove(index);
        if graph.is_eliminated(node) {
            return Ok(true);
        }
        let removed = if is_owed_every_pair {
            check_every_pair(graph, node, top)
        } else {
            check_restricted_pairs(graph, node, top)
        };
        if removed {
            for entry in graph.adjacent(node) {
                self.candidates.push(entry.neighbour.index());
            }
        }
        Ok(true)
    }
}

/// Checks the restricted pairs of `node` until neither option of a pair
/// dominates the other or one option is left, and returns whether any check
/// removed an option.
fn check_restricted_pairs<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
    top: C,
) -> bool {
    let mut removed = false;
    while graph.domain(node).count() >= 2 {
        let (cheapest, dearest) = restricted_pair(graph, node);
        if !(remove_dominated(graph, node, cheapest, dearest, top.clone())
            || remove_dominated(graph, node, dearest, cheapest, top.clone()))
        {
            break;
        }
        removed = true;
    }
    removed
}

/// Returns the restricted pair of `node`, which has at least two live
/// options: the lowest option of least unary cost and the highest option of
/// greatest unary cost, which differ.
fn restricted_pair<C: Cost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, node: NodeId) -> (usize, usize) {
    let mut options = graph.domain(node).iter();
    let first = options.next().expect("the node has two live options");
    let (mut cheapest, mut dearest) = (first, first);
    let (mut least, mut greatest) = (graph.unary_cost(node, first), graph.unary_cost(node, first));
    for option in options {
        let cost = graph.unary_cost(node, option);
        if cost < least {
            (cheapest, least) = (option, cost.clone());
        }
        if cost >= greatest {
            (dearest, greatest) = (option, cost);
        }
    }
    (cheapest, dearest)
}

/// Checks every pair of live options of `node` once, the lower over the
/// higher and then, if that removed nothing, the higher over the lower, in
/// index order, skipping options that earlier checks removed. Returns
/// whether any check removed an option.
fn check_every_pair<C: Cost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, node: NodeId, top: C) -> bool {
    let options = graph.domain(node).len();
    let mut removed = false;
    for lower in 0..options {
        for higher in lower + 1..options {
            let domain = graph.domain(node);
            if !domain.contains(lower) {
                break;
            }
            if domain.contains(higher)
                && (remove_dominated(graph, node, lower, higher, top.clone())
                    || remove_dominated(graph, node, higher, lower, top.clone()))
            {
                removed = true;
            }
        }
    }
    removed
}

/// Removes `candidate` of `node`, and every other option that Eq. 3 lets
/// `witness` replace, if `witness` dominates `candidate` below `top`, as the
/// [module documentation](self) describes. Returns whether it removed them.
fn remove_dominated<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    node: NodeId,
    witness: usize,
    candidate: usize,
    top: C,
) -> bool {
    let Some(worst) = dominating_worst_cost(graph, node, witness, candidate, top.clone()) else {
        return false;
    };
    for option in 0..graph.domain(node).len() {
        let is_replaced = option == candidate
            || (!worst.is_infinite() && graph.unary_cost(node, option) >= worst && option != witness);
        if is_replaced && graph.domain(node).contains(option) {
            graph.remove_option(
                node,
                option,
                Reason::Dominance {
                    witness,
                    top: top.clone(),
                },
            );
        }
    }
    true
}

/// Returns U, the most that `witness` of `node` can cost with any completion
/// beyond c₀, if `witness` dominates `candidate` below `top`: if Δ is at most
/// the unary cost of `candidate`. Returns `None` as soon as Δ passes it,
/// which loses no removal by Eq. 3, since U ≥ Δ.
fn dominating_worst_cost<C: Cost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    node: NodeId,
    witness: usize,
    candidate: usize,
    top: C,
) -> Option<C> {
    let witness_cost = graph.unary_cost(node, witness);
    let candidate_cost = graph.unary_cost(node, candidate);
    if witness_cost > candidate_cost {
        return None;
    }
    let pair = Pair {
        witness,
        candidate,
        floor: graph.constant().plus(candidate_cost.clone()),
        top,
    };
    let (mut delta, mut worst) = (witness_cost.clone(), witness_cost);
    for &entry in graph.adjacent(node) {
        let across = match entry.side {
            Side::First => pair.across::<AtFirst, _>(graph, entry),
            Side::Second => pair.across::<AtSecond, _>(graph, entry),
        };
        delta = infinite_beyond_range(delta.plus(across.excess));
        worst = infinite_beyond_range(worst.plus(across.worst));
        if delta.is_infinite() || delta > candidate_cost {
            return None;
        }
    }
    Some(worst)
}

/// Returns `sum`, or ∞ if a trailing component of it passes the working
/// range, as the [module documentation](self) describes.
fn infinite_beyond_range<C: Cost>(sum: C) -> C {
    if RangeFault::of(&sum).is_some() {
        C::INFINITY
    } else {
        sum
    }
}

/// The two options of a dominance check at one node, and what admissibility
/// reads.
struct Pair<C> {
    witness: usize,
    candidate: usize,
    /// c₀ plus the candidate's unary cost.
    floor: C,
    top: C,
}

/// What one live edge adds to a dominance check.
struct Across<C> {
    /// δₑ: the most that the witness costs more than the candidate with a
    /// partner option that the candidate can take below `top`, or zero.
    excess: C,
    /// mₑ: the most that the witness costs with any live partner option, or
    /// zero.
    worst: C,
}

impl<C: Cost> Pair<C> {
    /// Returns what the edge of `entry`, read from its node's side `O`, adds
    /// to the check: one scan over the live options of the neighbour.
    fn across<O: Orientation, Obs: Observer<C>>(&self, graph: &WorkingGraph<'_, C, Obs>, entry: Adjacent) -> Across<C> {
        let matrix = graph.reparametrised::<O>(entry.edge);
        let (witness_line, candidate_line) = (matrix.line(self.witness), matrix.line(self.candidate));
        let partner = entry.neighbour;
        let (mut excess, mut worst) = (C::ZERO, C::ZERO);
        for other in graph.domain(partner).iter() {
            let witness_cost = witness_line.cost(other);
            if witness_cost > worst {
                worst = witness_cost.clone();
            }
            let candidate_cost = candidate_line.cost(other);
            // An ∞ candidate cost is never below `top`, so the subtraction
            // below never meets ∞.
            let is_admissible = self
                .floor
                .clone()
                .plus(graph.unary_cost(partner, other))
                .plus(candidate_cost.clone())
                < self.top;
            if is_admissible {
                let gain = witness_cost.minus(candidate_cost);
                if gain > excess {
                    excess = gain;
                }
            }
        }
        Across { excess, worst }
    }
}
