//! Full supports across one edge, the repair that directional and
//! existential projection share.
//!
//! A full support of option a at one endpoint of an edge is an option b at
//! the other endpoint, the partner, with C̃(a, b) = 0 and c̃(b) = 0. To give
//! every live a one, the repair needs P(a), the least over the partner's
//! live options b of C̃(a, b) + c̃(b). It extends each c̃(b) into the edge by
//! the least amount that lets every a pay P(a), the largest P(a) − C̃(a, b),
//! and then projects the edge's least cost with each a into c̃(a), as edge
//! projection would. Because the extension is the least that serves, the
//! supports that edge projection found stay supports. This is toulbar2's
//! `BinaryConstraint::findFullSupport`.

use campion_core::Cost;

use crate::reduction::{at_least_zero, lowest};
use crate::working::{AtFirst, AtSecond, GraphEdge, Observer, Orientation, Side, WorkingGraph};

/// Gives each live option of the `side` endpoint of `edge` a full support at
/// the other endpoint, and returns whether any option needed one, which
/// raised its unary cost. Sets `blamed` to `edge` before it writes.
///
/// It never removes an option or disconnects an edge, and every move is an
/// extension or a projection of the kernel.
pub(super) fn give_full_supports<C: Cost, Obs: Observer<C>>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    side: Side,
    blamed: &mut Option<GraphEdge>,
) -> bool {
    match side {
        Side::First => give::<C, Obs, AtFirst>(graph, edge, blamed),
        Side::Second => give::<C, Obs, AtSecond>(graph, edge, blamed),
    }
}

/// Returns whether `option` at the `side` endpoint of `edge` has an option b
/// at the other endpoint whose full cost C̃(option, b) + c̃(b) is not above
/// zero, the test by which [`give_full_supports`] leaves an option alone.
pub(super) fn has_full_support<C: Cost, Obs: Observer<C>>(
    graph: &WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    side: Side,
    option: usize,
) -> bool {
    let cost = match side {
        Side::First => full_support_cost::<C, Obs, AtFirst>(graph, edge, option),
        Side::Second => full_support_cost::<C, Obs, AtSecond>(graph, edge, option),
    };
    cost <= C::ZERO
}

fn give<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &mut WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    blamed: &mut Option<GraphEdge>,
) -> bool {
    let costs = full_support_costs::<C, Obs, O>(graph, edge);
    if costs.is_empty() {
        return false;
    }
    let extensions = least_extensions::<C, Obs, O>(graph, edge, &costs);
    *blamed = Some(edge);
    for (other, amount) in extensions {
        graph.extend_edge(edge, O::SIDE.other(), other, amount);
    }
    let partner = graph.endpoint(edge, O::SIDE.other());
    for (own, _) in costs {
        let matrix = graph.reparametrised::<O>(edge);
        let least = lowest(graph.domain(partner).iter().map(|other| matrix.cost(own, other)));
        graph.project_edge(edge, O::SIDE, own, at_least_zero(least));
    }
    true
}

/// Returns P(`own`), the least over the partner's live options b of
/// C̃(own, b) + c̃(b), for an option of the endpoint `O` of `edge`.
fn full_support_cost<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    own: usize,
) -> C {
    let partner = graph.endpoint(edge, O::SIDE.other());
    let matrix = graph.reparametrised::<O>(edge);
    lowest(
        graph
            .domain(partner)
            .iter()
            .map(|other| matrix.cost(own, other).plus(graph.unary_cost(partner, other))),
    )
}

/// Returns each live option a of the endpoint `O` of `edge` whose full
/// support costs more than zero, with that cost P(a).
///
/// An option whose P(a) is ∞ is left out, as no extension can pay for it. That
/// happens only when a stopped run dropped the work of hard propagation or
/// the projections.
fn full_support_costs<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
) -> Vec<(usize, C)> {
    graph
        .domain(graph.endpoint(edge, O::SIDE))
        .iter()
        .filter_map(|own| {
            let cost = full_support_cost::<C, Obs, O>(graph, edge, own);
            (!cost.is_infinite() && cost > C::ZERO).then_some((own, cost))
        })
        .collect()
}

/// Returns, for each live option b of the partner of the endpoint `O` of
/// `edge`, the least amount to extend c̃(b) into the edge so that every
/// option a in `costs` can pay its full support cost P(a) from the edge: the
/// largest P(a) − C̃(a, b) over the a with a finite C̃(a, b). Leaves out
/// options with nothing to extend.
///
/// The amount never exceeds c̃(b). With exact arithmetic P(a) ≤ C̃(a, b) + c̃(b)
/// already ensures that, but on f64 rounding alone could pass it.
fn least_extensions<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    costs: &[(usize, C)],
) -> Vec<(usize, C)> {
    let partner = graph.endpoint(edge, O::SIDE.other());
    let matrix = graph.reparametrised::<O>(edge);
    graph
        .domain(partner)
        .iter()
        .filter_map(|other| {
            let unary = graph.unary_cost(partner, other);
            if unary.is_infinite() {
                return None;
            }
            let needed = costs
                .iter()
                .map(|&(own, cost)| (cost, matrix.cost(own, other)))
                .filter(|(_, edge_cost)| !edge_cost.is_infinite())
                .map(|(cost, edge_cost)| cost.minus(edge_cost))
                .fold(C::ZERO, |most, need| if need > most { need } else { most });
            let amount = at_least_zero(if needed > unary { unary } else { needed });
            (amount > C::ZERO).then_some((other, amount))
        })
        .collect()
}
