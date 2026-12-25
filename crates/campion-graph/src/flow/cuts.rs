//! The closest minimum cuts and the value of a finished maximum flow, which both
//! algorithms read from their final residuals and flows in the same way.

use campion_core::Cost;

use super::Instance;
use crate::NodeId;
use crate::spanning::checked_total;

/// Why a flow's value cannot overflow.
const IN_RANGE: &str = "the range check on entry covers the value of a flow";

/// Records the two closest minimum cuts of a maximum flow whose residuals, indexed by
/// arc, are `residuals`, and returns whether they are equal, which is when the minimum
/// cut is unique. `closest_to_source` gets the nodes the source reaches along open
/// arcs, and `closest_to_sink` every node except those that reach the sink along them.
/// Both hold a flag per node, and `queue` is a buffer that is left holding no meaning.
pub(super) fn record_closest_cuts<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    residuals: &[C],
    queue: &mut Vec<NodeId>,
    closest_to_source: &mut [bool],
    closest_to_sink: &mut [bool],
) -> bool {
    mark_nodes_the_source_reaches(instance, residuals, queue, closest_to_source);
    clear_nodes_that_reach_the_sink(instance, residuals, queue, closest_to_sink);
    closest_to_source == closest_to_sink
}

/// Sets `reached` on exactly the nodes the source reaches along arcs with open residuals,
/// by a breadth-first search.
fn mark_nodes_the_source_reaches<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    residuals: &[C],
    queue: &mut Vec<NodeId>,
    reached: &mut [bool],
) {
    let network = instance.network;
    reached.fill(false);
    reached[instance.source.index()] = true;
    queue.clear();
    queue.push(instance.source);
    let mut next = 0;
    while let Some(&node) = queue.get(next) {
        next += 1;
        for &arc in network.arcs(node) {
            let head = network.head(arc);
            if !reached[head.index()] && residuals[arc.index()] > C::ZERO {
                reached[head.index()] = true;
                queue.push(head);
            }
        }
    }
}

/// Clears `closest_to_sink` on exactly the nodes with a path of open arcs to the sink, and
/// sets it on every other node, by a breadth-first search from the sink along arcs that
/// run the other way.
fn clear_nodes_that_reach_the_sink<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    residuals: &[C],
    queue: &mut Vec<NodeId>,
    closest_to_sink: &mut [bool],
) {
    let network = instance.network;
    closest_to_sink.fill(true);
    closest_to_sink[instance.sink.index()] = false;
    queue.clear();
    queue.push(instance.sink);
    let mut next = 0;
    while let Some(&node) = queue.get(next) {
        next += 1;
        for &arc in network.arcs(node) {
            let tail = network.head(arc);
            if closest_to_sink[tail.index()] && residuals[arc.rev().index()] > C::ZERO {
                closest_to_sink[tail.index()] = false;
                queue.push(tail);
            }
        }
    }
}

/// Returns the net flow out of the source under `flows`, one per edge, summed in
/// ascending edge id order.
pub(super) fn net_outflow<C: Cost + Copy>(instance: &Instance<'_, C>, flows: &[C]) -> C {
    let source = instance.source;
    let gains = instance
        .edges()
        .iter()
        .zip(flows)
        .filter(|&(&[first, second], _)| first != second && (first == source || second == source))
        .map(|(&[first, _], &flow)| if first == source { flow } else { C::ZERO.minus(flow) });
    checked_total(gains).expect(IN_RANGE)
}
