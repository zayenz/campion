//! The k cheapest arborescences, by deciding the arcs in id order.

use std::cmp::Ordering;
use std::collections::VecDeque;
use std::mem;

use campion_core::Cost;

use super::{Arborescence, ArborescenceOutcome, Instance, WeightedArborescence, minimum_arborescence};
use crate::spanning::keep_least;
use crate::{Digraph, EdgeId};

/// Lists the `k` cheapest distinct arborescences of `instance` in ascending order of
/// (weight, edge ids), as the [module documentation](super#k-best-arborescences) describes.
/// If fewer than `k` exist, the list holds them all.
///
/// If the root cannot reach every node, there is no arborescence, and the outcome is
/// [`ArborescenceOutcome::Infeasible`] whatever `k` is.
///
/// ```
/// use campion_graph::arborescence::{ArborescenceOutcome, Instance, k_best_arborescences};
/// use campion_graph::{Digraph, EdgeId, NodeId};
///
/// // Nodes 1 and 2 form a cheap cycle, which the root can enter at either node.
/// let graph = Digraph::from_edges(3, &[0, 0, 1, 2], &[1, 2, 2, 1])?;
/// let weights = [5_i64, 7, 1, 1];
/// let instance = Instance::new(&graph, &weights, NodeId::new(0))?;
///
/// let ArborescenceOutcome::Optimal(found) = k_best_arborescences(&instance, 10) else {
///     panic!("the root reaches every node");
/// };
///
/// let weights: Vec<i64> = found.iter().map(|arborescence| arborescence.weight).collect();
/// assert_eq!(weights, [6, 8, 12]);
/// assert_eq!(found[1].edges, [EdgeId::new(1), EdgeId::new(3)]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn k_best_arborescences<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    k: usize,
) -> ArborescenceOutcome<Vec<WeightedArborescence<C>>> {
    let cheapest = match minimum_arborescence(instance) {
        ArborescenceOutcome::Optimal(cheapest) => cheapest,
        ArborescenceOutcome::Infeasible { unreachable } => return ArborescenceOutcome::Infeasible { unreachable },
    };
    let mut queue = VecDeque::new();
    if k > 0 {
        queue.push_back(Part { cheapest, latest: None });
    }
    let mut listed = Vec::new();
    while let Some(part) = queue.pop_front() {
        let room = k - listed.len() - 1;
        listed.push(split_off_first(instance, part, &mut queue, room));
    }
    ArborescenceOutcome::Optimal(listed)
}

/// Returns the first arborescence of `part` in the order of the result. Splits the others
/// into parts, and keeps in `queue` those that can still be listed when `room` more
/// arborescences are wanted after that first one.
///
/// This decides the open arcs in turn. Each decision halves the part, and the half that
/// comes first goes on to the next arc. The other half need not be solved if its bound shows
/// that it neither comes first nor can be listed.
fn split_off_first<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    mut part: Part<C>,
    queue: &mut VecDeque<Part<C>>,
    room: usize,
) -> WeightedArborescence<C> {
    let latest = part.latest;
    let decided = part.cheapest.edges.partition_point(|&edge| Some(edge) <= latest);
    let mut is_entered = entered_nodes(instance.graph, &part.cheapest.edges[..decided]);
    for edge in instance.usable_edges().filter(|&edge| Some(edge) > latest) {
        let head = instance.graph.ends(edge)[1];
        // A used arc into the same node has already ruled this one out.
        if is_entered[head.index()] {
            continue;
        }
        let is_used = part.uses(edge);
        let bound = if is_used {
            part.cheapest.weight
        } else {
            part.bound_using(instance, edge)
        };
        // Of two halves of equal weight, the one that uses the arc comes first.
        let may_come_first = !is_used && bound <= part.cheapest.weight;
        let may_be_listed = queue.len() < room || queue.back().is_some_and(|last| bound <= last.cheapest.weight);
        let other_half = if may_come_first || may_be_listed {
            part.other_half(instance, edge)
        } else {
            None
        };
        part.latest = Some(edge);
        if let Some(mut other_half) = other_half {
            if other_half < part {
                mem::swap(&mut other_half, &mut part);
            }
            keep_least(queue, other_half, room);
        }
        is_entered[head.index()] = part.uses(edge);
    }
    WeightedArborescence {
        edges: part.cheapest.edges,
        weight: part.cheapest.weight,
    }
}

/// Returns, for each node of `graph`, whether an arc of `edges` enters it.
fn entered_nodes(graph: &Digraph, edges: &[EdgeId]) -> Vec<bool> {
    let mut is_entered = vec![false; graph.node_count() as usize];
    for &edge in edges {
        is_entered[graph.ends(edge)[1].index()] = true;
    }
    is_entered
}

/// The arborescences that agree with `cheapest` on every arc up to `latest`. Those arcs are
/// decided, and the later ones are open, unless a decided arc in use enters the same node.
///
/// Parts are ordered as their first arborescences are in the result, provided that they
/// decide some arc differently. Up to the first such arc all their members agree, and that
/// arc settles how the edge ids of any member of one compare with those of any member of the
/// other. So `cheapest` stands for its part, although another member of the same weight can
/// come before it.
struct Part<C> {
    /// An arborescence of the least weight in the part.
    cheapest: Arborescence<C>,
    /// The last arc decided, if any is.
    latest: Option<EdgeId>,
}

impl<C: Cost + Copy> Part<C> {
    /// Returns whether `cheapest` uses `edge`. If that arc is decided, every member does.
    fn uses(&self, edge: EdgeId) -> bool {
        self.cheapest.edges.binary_search(&edge).is_ok()
    }

    /// Returns a lower bound on the weight of the members that use `edge`, which is open and
    /// which `cheapest` does not use. The [module documentation](super#k-best-arborescences)
    /// derives it.
    fn bound_using(&self, instance: &Instance<'_, C>, edge: EdgeId) -> C {
        let [tail, head] = instance.graph.ends(edge);
        let reduced_cost = instance.weights[edge.index()].minus(self.cheapest.duals.paid(tail, head));
        self.cheapest.weight.plus(reduced_cost)
    }

    /// Returns the part whose members agree with `cheapest` on every arc before `edge` and
    /// differ from it on `edge`, or `None` if there are no such arborescences.
    fn other_half(&self, instance: &Instance<'_, C>, edge: EdgeId) -> Option<Self> {
        let mut used = self.cheapest.edges.clone();
        used.truncate(used.partition_point(|&used| used < edge));
        if !self.uses(edge) {
            used.push(edge);
        }
        let is_entered = entered_nodes(instance.graph, &used);
        let is_open = |later: &EdgeId| *later > edge && !is_entered[instance.graph.ends(*later)[1].index()];
        let open = instance.usable_edges().filter(is_open);

        let mut weights = vec![C::INFINITY; instance.weights.len()];
        for allowed in used.iter().copied().chain(open) {
            weights[allowed.index()] = instance.weights[allowed.index()];
        }
        match minimum_arborescence(&instance.with_weights(&weights)) {
            ArborescenceOutcome::Optimal(cheapest) => Some(Self {
                cheapest,
                latest: Some(edge),
            }),
            ArborescenceOutcome::Infeasible { .. } => None,
        }
    }
}

impl<C: Cost + Copy> PartialEq for Part<C> {
    fn eq(&self, other: &Self) -> bool {
        self.partial_cmp(other) == Some(Ordering::Equal)
    }
}

impl<C: Cost + Copy> PartialOrd for Part<C> {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        (self.cheapest.weight, &self.cheapest.edges).partial_cmp(&(other.cheapest.weight, &other.cheapest.edges))
    }
}
