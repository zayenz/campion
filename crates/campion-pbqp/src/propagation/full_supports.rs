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
//!
//! **Residues.** The repair and the test of existential projection only ask
//! whether P(a) is above zero, and P(a) itself only when it is. So each class
//! keeps, for each option of each endpoint it revises, the partner option b
//! that last showed P(a) ≤ 0, a residue, as toulbar2 keeps residual full
//! supports. A residue is set when a scan of the partner's live options finds
//! a b whose full cost C̃(a, b) + c̃(b) is not above zero, and when a repair is
//! about to make the cheapest b the full support of a. It is checked before
//! every scan: if b is live and its full cost, computed as the scan computes
//! it, is not above zero, then P(a) ≤ 0 and the scan is skipped. A failed
//! check leaves the answer to the scan. Residues are hints and are not
//! trailed or cleared (D16), so after undo or any other change a stale one
//! simply fails its check. All residues of an endpoint are dropped when its
//! edge index holds a new edge generation (D17). Since every answer is the
//! one a scan would give, residues change no result, on i64 or f64 (D18).

use campion_core::Cost;

use super::endpoint_index;
use crate::model::NodeId;
use crate::reduction::{at_least_zero, lowest};
use crate::working::{
    AtFirst, AtSecond, EdgeGeneration, GraphEdge, Observer, Orientation, ReparametrisedMatrix, Side, WorkingGraph,
};

/// The residual full supports of the edge endpoints that one class revises.
#[derive(Debug, Clone, Default)]
pub(super) struct FullSupports {
    /// The residues of each endpoint, numbered by [`endpoint_index`], or
    /// `None` until the class first asks about that endpoint.
    endpoints: Vec<Option<Residues>>,
}

/// The residues of one edge endpoint.
#[derive(Debug, Clone)]
struct Residues {
    /// The generation of the edge these residues were found on.
    generation: EdgeGeneration,
    /// For each option of the endpoint's node, the partner option that last
    /// gave it a full cost not above zero, or that the last repair made its
    /// full support.
    supports: Vec<Option<usize>>,
}

/// What the partner's live options offer one option a.
enum FullSupport<C> {
    /// A live b whose full cost with a is not above zero, so P(a) ≤ 0.
    Found(usize),
    /// P(a) is finite and above zero, and `cheapest` is the first live b in
    /// domain order whose full cost is P(a).
    Lacking { cheapest: usize, cost: C },
    /// Every full cost is ∞, or the partner has no live option.
    Unpayable,
}

impl FullSupports {
    /// Gives each live option of the `side` endpoint of `edge` a full support
    /// at the other endpoint, and returns whether any option needed one,
    /// which raised its unary cost. Sets `blamed` to `edge` before it writes.
    ///
    /// It never removes an option or disconnects an edge, and every move is
    /// an extension or a projection of the kernel.
    pub(super) fn give<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        side: Side,
        blamed: &mut Option<GraphEdge>,
    ) -> bool {
        match side {
            Side::First => self.give_oriented::<C, Obs, AtFirst>(graph, edge, blamed),
            Side::Second => self.give_oriented::<C, Obs, AtSecond>(graph, edge, blamed),
        }
    }

    /// Returns whether `option` at the `side` endpoint of `edge` has an
    /// option b at the other endpoint whose full cost C̃(option, b) + c̃(b) is
    /// not above zero, the test by which [`give`](Self::give) leaves an
    /// option alone. Records the b it finds as the residue of `option`.
    pub(super) fn is_supported<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        side: Side,
        option: usize,
    ) -> bool {
        match side {
            Side::First => self.is_supported_oriented::<C, Obs, AtFirst>(graph, edge, option),
            Side::Second => self.is_supported_oriented::<C, Obs, AtSecond>(graph, edge, option),
        }
    }

    fn give_oriented<C: Cost, Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        blamed: &mut Option<GraphEdge>,
    ) -> bool {
        let costs = self.full_support_costs::<C, Obs, O>(graph, edge);
        if costs.is_empty() {
            return false;
        }
        let extensions = least_extensions::<C, Obs, O>(graph, edge, &costs);
        *blamed = Some(edge);
        for (other, amount) in extensions {
            graph.extend_edge(edge, O::SIDE.other(), other, amount);
        }
        // A projection writes only its own option's Δ and unary cost, which
        // the other options' least costs do not read, so all of them are
        // read through one matrix view before any is projected.
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.reparametrised::<O>(edge);
        let projections: Vec<(usize, C)> = costs
            .into_iter()
            .map(|(own, _)| {
                let line = matrix.line(own);
                (own, lowest(graph.domain(partner).iter().map(|other| line.cost(other))))
            })
            .collect();
        for (own, least) in projections {
            graph.project_edge(edge, O::SIDE, own, at_least_zero(least));
        }
        true
    }

    fn is_supported_oriented<C: Cost, Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        own: usize,
    ) -> bool {
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.reparametrised::<O>(edge);
        let residues = self.residues(graph, edge, O::SIDE);
        match find_full_support(graph, &matrix, partner, own, residues[own]) {
            FullSupport::Found(other) => {
                residues[own] = Some(other);
                true
            }
            FullSupport::Lacking { .. } | FullSupport::Unpayable => false,
        }
    }

    /// Returns each live option a of the endpoint `O` of `edge` whose full
    /// support costs more than zero, with that cost P(a), in ascending order
    /// of a. Records the cheapest partner option of each as its residue, as
    /// the repair is about to make it a full support.
    ///
    /// An option whose P(a) is ∞ is left out, as no extension can pay for it.
    /// That happens only when a stopped run dropped the work of hard
    /// propagation or the projections.
    fn full_support_costs<C: Cost, Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
    ) -> Vec<(usize, C)> {
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.reparametrised::<O>(edge);
        let residues = self.residues(graph, edge, O::SIDE);
        let mut costs = Vec::new();
        for own in graph.domain(graph.endpoint(edge, O::SIDE)).iter() {
            match find_full_support(graph, &matrix, partner, own, residues[own]) {
                FullSupport::Found(other) => residues[own] = Some(other),
                FullSupport::Lacking { cheapest, cost } => {
                    residues[own] = Some(cheapest);
                    costs.push((own, cost));
                }
                FullSupport::Unpayable => {}
            }
        }
        costs
    }

    /// Returns the residues of the `side` endpoint of `edge`, fresh if the
    /// endpoint has none for the edge's generation.
    fn residues<C: Cost, Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        side: Side,
    ) -> &mut [Option<usize>] {
        let index = endpoint_index(edge, side);
        if index >= self.endpoints.len() {
            self.endpoints.resize(index + 1, None);
        }
        let generation = graph.edge_generation(edge);
        let slot = &mut self.endpoints[index];
        if slot.as_ref().is_none_or(|residues| residues.generation != generation) {
            let options = graph.domain(graph.endpoint(edge, side)).len();
            *slot = Some(Residues {
                generation,
                supports: vec![None; options],
            });
        }
        &mut slot.as_mut().expect("the slot was just filled").supports
    }
}

/// Returns what the live options of `partner` offer `own`, checking
/// `residue` before it scans them.
#[inline(always)]
fn find_full_support<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    matrix: &ReparametrisedMatrix<'_, C, O>,
    partner: NodeId,
    own: usize,
    residue: Option<usize>,
) -> FullSupport<C> {
    let line = matrix.line(own);
    let full_cost = |other| line.cost(other).plus(graph.unary_cost(partner, other));
    let domain = graph.domain(partner);
    if let Some(other) = residue
        && domain.contains(other)
        && full_cost(other) <= C::ZERO
    {
        return FullSupport::Found(other);
    }
    // The same fold as `lowest`, so that `cost` is P(own) bit for bit.
    let mut cheapest = None;
    let mut least = C::INFINITY;
    for other in domain.iter() {
        let cost = full_cost(other);
        if cost <= C::ZERO {
            return FullSupport::Found(other);
        }
        if cost < least {
            least = cost;
            cheapest = Some(other);
        }
    }
    match cheapest {
        Some(cheapest) if !least.is_infinite() => FullSupport::Lacking { cheapest, cost: least },
        _ => FullSupport::Unpayable,
    }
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
