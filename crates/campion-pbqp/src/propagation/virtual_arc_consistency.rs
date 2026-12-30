//! Virtual arc consistency, VACε (Cooper, de Givry, Sanchez, Schiex,
//! Zytnicki & Werner 2010), one staged pass at a time.
//!
//! **Bool_θ.** For a threshold θ, Bool_θ(P) is the classical problem whose
//! allowed values and pairs are those of reparametrised cost below θ; an ∞
//! cost is never below θ. If arc consistency wipes out a domain of
//! Bool_θ(P), some sequence of EPTs raises c₀ by λ > 0, and a stage applies
//! it. In integer costs with θ = 1, Bool_θ(P) is Bool(P) of the paper and ε
//! is one cost unit. Exact search runs VAC only on an instance scaled by K,
//! so ε is 1/K in the caller's scale.
//!
//! **A stage** walks the thresholds from the highest down. At each it runs
//! three passes, as the paper's Algorithm 1 does:
//!
//! 1. arc consistency on Bool_θ(P), recording each removal in order and what
//!    killed it: its own unary cost, or an edge on which no option of the
//!    neighbour still in Bool_θ(P) is a support. It stops at the first
//!    wipe-out, at node i₀;
//! 2. a traceback from i₀ that counts k, how many times each removed option
//!    must pay λ, and the requests on unary and edge costs at or above θ.
//!    λ is the least ⌊c/k⌋ over the finite requests;
//! 3. the moves, in removal order: for each option removed by an edge,
//!    extend k·λ from the neighbour's options that supported it below θ,
//!    then project k·λ into it; finally project λ from i₀ into c₀.
//!
//! A threshold ends when Bool_θ(P) is arc consistent, when λ is zero or no
//! request is finite (a stall), after [`CYCLES`] consecutive gains each
//! below θ, which approximates toulbar2's `breakCycles`, or after
//! [`ITERATIONS_PER_THRESHOLD`] gains. The stage ends after θ = 1, or as
//! soon as c₀ reaches `top`.
//!
//! **Thresholds** are powers of two, the highest [`THRESHOLDS`] buckets that
//! hold a finite positive reparametrised cost over live options, unary or
//! edge, and below `top`, then always 1. toulbar2 also keeps at most 20.
//!
//! **Why it is sound.** Every move goes through the kernel as an EPT, so
//! the costs of every assignment are unchanged. Pass 3 moves costs in the
//! order Pass 1 removed options, so an option pays out only after it has
//! been raised by its own k·λ, and every request pays at most its cost.
//! Edge entries below θ get the same amount extended into them and
//! projected out of them, so every reparametrised cost stays at least zero.
//!
//! **Determinism.** Nodes go in id order, options ascending, the queue is
//! FIFO and requests are kept in ordered maps.
//!
//! VAC needs floor division and integer thresholds, so it runs on the exact
//! integer types, i64 and i128, through [`IntegerCost`]; the engine's classes
//! stay generic over [`Cost`](campion_core::Cost).

use std::collections::{BTreeMap, VecDeque};
use std::ops::{Add, Div, Rem, Shl, Sub};

use campion_core::Cost;

use crate::propagation::PruningTop;

use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::working::{Adjacent, AtFirst, Observer, Side, WorkingGraph};

/// The most thresholds a stage tries before θ = 1.
const THRESHOLDS: usize = 20;
/// The most consecutive gains below θ at one threshold.
const CYCLES: u32 = 5;
/// The most gains at one threshold.
const ITERATIONS_PER_THRESHOLD: u32 = 1000;
/// The most stages that exact search runs at a search node, each followed
/// by the other classes' propagation. Each stage stops each threshold
/// early, so the root needs several; the gap and mid-sized sets need at most
/// 11 there, and the cap bounds the rest.
pub(crate) const STAGES: u32 = 32;

/// An exact integer cost type, which VAC and its scaling need: i64 and
/// i128. Its methods are the inherent integer methods of the same name.
pub(crate) trait IntegerCost:
    PruningTop
    + Copy
    + Ord
    + From<u32>
    + TryFrom<u64>
    + Add<Output = Self>
    + Div<Output = Self>
    + Rem<Output = Self>
    + Sub<Output = Self>
    + Shl<u32, Output = Self>
{
    /// The width of the type in bits.
    const BITS: u32;

    fn checked_mul(self, other: Self) -> Option<Self>;
    fn saturating_mul(self, other: Self) -> Self;
    fn saturating_add(self, other: Self) -> Self;
    fn leading_zeros(self) -> u32;
}

macro_rules! integer_cost {
    ($type:ty) => {
        impl IntegerCost for $type {
            const BITS: u32 = <$type>::BITS;

            fn checked_mul(self, other: Self) -> Option<Self> {
                <$type>::checked_mul(self, other)
            }

            fn saturating_mul(self, other: Self) -> Self {
                <$type>::saturating_mul(self, other)
            }

            fn saturating_add(self, other: Self) -> Self {
                <$type>::saturating_add(self, other)
            }

            fn leading_zeros(self) -> u32 {
                <$type>::leading_zeros(self)
            }
        }
    };
}

integer_cost!(i64);
integer_cost!(i128);

/// What removed an option from Bool_θ(P).
#[derive(Debug, Clone, Copy)]
enum Killer {
    /// Its unary cost is at least θ.
    Unary,
    /// No option of the neighbour across the edge of this entry, which is
    /// at the removed option's node, was still a support below θ.
    Edge(Adjacent),
}

/// One removal of Pass 1.
#[derive(Debug, Clone, Copy)]
struct Deletion {
    node: NodeId,
    option: usize,
    killer: Killer,
}

/// One edge repair of Pass 3: extend `amount`, k·λ, from each of `extended`
/// at the neighbour into the edge, then project it into `option` at the
/// entry's node. Pass 2 sets `amount` once λ is known.
#[derive(Debug, Clone)]
struct Repair<C> {
    entry: Adjacent,
    option: usize,
    count: u64,
    amount: C,
    extended: Vec<usize>,
}

/// Runs one VAC stage on `graph` and returns whether it moved any cost. It
/// stops early once c₀ reaches `top`, the pruning top in the graph's scale.
pub(crate) fn enforce<C: IntegerCost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, top: C) -> bool {
    let mut moved = false;
    for threshold in thresholds(graph, top) {
        let mut iterations = 0;
        let mut small = 0;
        while iterations < ITERATIONS_PER_THRESHOLD && small < CYCLES {
            let Some(gain) = improve(graph, threshold) else {
                break;
            };
            moved = true;
            if graph.constant() >= top {
                return true;
            }
            iterations += 1;
            small = if gain < threshold { small + 1 } else { 0 };
        }
    }
    moved
}

/// Returns the thresholds of a stage, highest first, ending with 1.
fn thresholds<C: IntegerCost, Obs: Observer<C>>(graph: &WorkingGraph<'_, C, Obs>, top: C) -> Vec<C> {
    // Bit e is set when some cost lies in [2^e, 2^(e+1)).
    let mut buckets = 0u128;
    let mut add = |cost: C| {
        if cost > C::ZERO && cost < top && !cost.is_infinite() {
            buckets |= 1 << (C::BITS - 1 - cost.leading_zeros());
        }
    };
    for node in live_nodes(graph) {
        for option in graph.domain(node).iter() {
            add(graph.unary_cost(node, option));
        }
        for entry in graph.adjacent(node).iter().filter(|entry| entry.side == Side::First) {
            let matrix = graph.reparametrised::<AtFirst>(entry.edge);
            for own in graph.domain(node).iter() {
                for other in graph.domain(entry.neighbour).iter() {
                    add(matrix.cost(own, other));
                }
            }
        }
    }
    let one = C::from(1);
    let mut thresholds: Vec<C> = (1..C::BITS - 1)
        .rev()
        .filter(|&exponent| buckets & (1 << exponent) != 0)
        .map(|exponent| one << exponent)
        .take(THRESHOLDS)
        .collect();
    thresholds.push(one);
    thresholds
}

fn live_nodes<'g, C: Cost, Obs: Observer<C>>(graph: &'g WorkingGraph<'_, C, Obs>) -> impl Iterator<Item = NodeId> + 'g {
    (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| !graph.is_eliminated(node))
}

/// Runs the three passes at `threshold` once, and returns the gain λ if
/// they raised c₀, or `None` if Bool_θ(P) is arc consistent or the
/// traceback stalls.
fn improve<C: IntegerCost, Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, threshold: C) -> Option<C> {
    let (deletions, wiped) = kill(graph, threshold)?;
    let (repairs, lambda) = trace_back(graph, threshold, &deletions, wiped)?;
    for repair in repairs.iter().rev() {
        let amount = repair.amount;
        let neighbour = repair.entry.neighbour;
        for &other in &repair.extended {
            debug_assert!(
                amount <= graph.unary_cost(neighbour, other),
                "an option extends only what its own repair raised"
            );
            graph.extend_edge(repair.entry.edge, repair.entry.side.other(), other, amount);
        }
        graph.project_edge(repair.entry.edge, repair.entry.side, repair.option, amount);
    }
    graph.project_unary(wiped, lambda);
    Some(lambda)
}

/// Pass 1: arc consistency on Bool_θ(P). Returns the removals in order and
/// the node that wiped out, or `None` if none did.
fn kill<C: IntegerCost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    threshold: C,
) -> Option<(Vec<Deletion>, NodeId)> {
    let mut domains: Vec<Bitset> = (0..graph.node_count())
        .map(|node| graph.domain(NodeId::new(node)).clone())
        .collect();
    let mut deletions = Vec::new();
    let mut queue = VecDeque::new();
    let mut queued = Bitset::new(graph.node_count());
    for node in live_nodes(graph) {
        for option in graph.domain(node).iter() {
            if graph.unary_cost(node, option) >= threshold {
                domains[node.index()].remove(option);
                deletions.push(Deletion {
                    node,
                    option,
                    killer: Killer::Unary,
                });
            }
        }
        if domains[node.index()].count() == 0 {
            return Some((deletions, node));
        }
        queue.push_back(node);
        queued.insert(node.index());
    }
    while let Some(node) = queue.pop_front() {
        queued.remove(node.index());
        for &entry in graph.adjacent(node) {
            let revised = entry.neighbour;
            let at_revised = Adjacent {
                neighbour: node,
                edge: entry.edge,
                side: entry.side.other(),
            };
            let matrix = graph.entry_matrix(at_revised);
            let mut removed = false;
            for option in graph.domain(revised).iter() {
                if !domains[revised.index()].contains(option) {
                    continue;
                }
                let supported = domains[node.index()]
                    .iter()
                    .any(|other| matrix.cost(option, other) < threshold);
                if !supported {
                    domains[revised.index()].remove(option);
                    deletions.push(Deletion {
                        node: revised,
                        option,
                        killer: Killer::Edge(at_revised),
                    });
                    removed = true;
                }
            }
            if !removed {
                continue;
            }
            if domains[revised.index()].count() == 0 {
                return Some((deletions, revised));
            }
            if !queued.contains(revised.index()) {
                queue.push_back(revised);
                queued.insert(revised.index());
            }
        }
    }
    None
}

/// Pass 2: the traceback from `wiped`. Returns the edge repairs, latest
/// removal first, and λ, or `None` if λ is zero or no request is finite.
fn trace_back<C: IntegerCost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    threshold: C,
    deletions: &[Deletion],
    wiped: NodeId,
) -> Option<(Vec<Repair<C>>, C)> {
    // Flat (node, option) indices, by domain capacity.
    let mut starts = Vec::with_capacity(graph.node_count() + 1);
    starts.push(0);
    for node in 0..graph.node_count() {
        starts.push(starts[node] + graph.domain(NodeId::new(node)).len());
    }
    let index = |node: NodeId, option: usize| starts[node.index()] + option;
    let mut counts = vec![0u64; starts[graph.node_count()]];
    for option in graph.domain(wiped).iter() {
        counts[index(wiped, option)] = 1;
    }
    // Requests on edge entries at or above θ, by edge and the options at its
    // first and second endpoint, with their cost.
    let mut requests: BTreeMap<(usize, usize, usize), (C, u64)> = BTreeMap::new();
    let mut lambda = C::INFINITY;
    let mut repairs = Vec::new();
    for deletion in deletions.iter().rev() {
        let count = counts[index(deletion.node, deletion.option)];
        if count == 0 {
            continue;
        }
        match deletion.killer {
            Killer::Unary => {
                lambda = lambda.min(share(graph.unary_cost(deletion.node, deletion.option), count));
            }
            Killer::Edge(entry) => {
                let matrix = graph.entry_matrix(entry);
                let mut extended = Vec::new();
                for other in graph.domain(entry.neighbour).iter() {
                    let cost = matrix.cost(deletion.option, other);
                    if cost >= threshold {
                        let key = match entry.side {
                            Side::First => (entry.edge.index(), deletion.option, other),
                            Side::Second => (entry.edge.index(), other, deletion.option),
                        };
                        let request = requests.entry(key).or_insert((cost, 0));
                        request.1 = request.1.saturating_add(count);
                    } else {
                        debug_assert!(
                            cost >= C::ZERO,
                            "reparametrised costs over live options are not negative"
                        );
                        let slot = &mut counts[index(entry.neighbour, other)];
                        *slot = slot.saturating_add(count);
                        extended.push(other);
                    }
                }
                repairs.push(Repair {
                    entry,
                    option: deletion.option,
                    count,
                    amount: C::ZERO,
                    extended,
                });
            }
        }
    }
    for &(cost, count) in requests.values() {
        lambda = lambda.min(share(cost, count));
    }
    if lambda == C::ZERO || lambda.is_infinite() {
        return None;
    }
    // Every positive count is at most that of some finite request, since
    // each live option has a finite support at the hard fixpoint, so k·λ is
    // at most that request's cost. A state off that fixpoint stalls instead.
    for repair in &mut repairs {
        repair.amount = C::try_from(repair.count).ok()?.checked_mul(lambda)?;
    }
    Some((repairs, lambda))
}

/// Returns ⌊`cost`/`count`⌋, or ∞ for an ∞ cost.
fn share<C: IntegerCost>(cost: C, count: u64) -> C {
    if cost.is_infinite() {
        return C::INFINITY;
    }
    C::try_from(count).map_or(C::ZERO, |count| cost / count)
}
