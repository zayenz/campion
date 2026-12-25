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
//! trailed or cleared, so after undo or any other change a stale one
//! simply fails its check. All residues of an endpoint are dropped when its
//! edge index holds a new edge generation. Since every answer is the
//! one a scan would give, residues change no result, on i64 or f64.

use campion_core::Cost;

use super::endpoint_index;
use crate::model::NodeId;
use crate::reduction::{at_least_zero, lowest};
use crate::working::{
    AtFirst, AtSecond, EdgeGeneration, GraphEdge, Observer, Orientation, ReparametrisedMatrix, Side, WorkingGraph,
};

/// The residual full supports of the edge endpoints that one class revises,
/// and scratch space for the repair.
#[derive(Debug, Clone)]
pub(super) struct FullSupports<C> {
    /// The residues of each endpoint, numbered by [`endpoint_index`], or
    /// `None` until the class first asks about that endpoint.
    endpoints: Vec<Option<Residues>>,
    /// Scratch space for the options of the endpoint being repaired that
    /// lack a full support, in ascending order, each with P(a) and then the
    /// least edge cost it projects. No call reads it before writing it.
    lacking: Vec<(usize, C)>,
    /// Scratch space for the partner options to extend into the edge, in
    /// ascending order, each with its amount. No call reads it before
    /// writing it.
    extensions: Vec<(usize, C)>,
}

// By hand, as a derive would ask for `C: Default`.
impl<C> Default for FullSupports<C> {
    fn default() -> Self {
        Self {
            endpoints: Vec::new(),
            lacking: Vec::new(),
            extensions: Vec::new(),
        }
    }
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

impl<C: Cost> FullSupports<C> {
    /// Gives each live option of the `side` endpoint of `edge` a full support
    /// at the other endpoint, and returns whether any option needed one,
    /// which raised its unary cost. Sets `blamed` to `edge` before it writes.
    ///
    /// It never removes an option or disconnects an edge, and every move is
    /// an extension or a projection of the kernel.
    pub(super) fn give<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        side: Side,
        blamed: &mut Option<GraphEdge>,
    ) -> bool {
        match side {
            Side::First => self.give_oriented::<Obs, AtFirst>(graph, edge, blamed),
            Side::Second => self.give_oriented::<Obs, AtSecond>(graph, edge, blamed),
        }
    }

    /// Returns whether `option` at the `side` endpoint of `edge` has an
    /// option b at the other endpoint whose full cost C̃(option, b) + c̃(b) is
    /// not above zero, the test by which [`give`](Self::give) leaves an
    /// option alone. Records the b it finds as the residue of `option`.
    pub(super) fn is_supported<Obs: Observer<C>>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        side: Side,
        option: usize,
    ) -> bool {
        match side {
            Side::First => self.is_supported_oriented::<Obs, AtFirst>(graph, edge, option),
            Side::Second => self.is_supported_oriented::<Obs, AtSecond>(graph, edge, option),
        }
    }

    fn give_oriented<Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        blamed: &mut Option<GraphEdge>,
    ) -> bool {
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.reparametrised::<O>(edge);
        self.find_lacking(graph, &matrix, edge);
        if self.lacking.is_empty() {
            return false;
        }
        least_extensions(graph, &matrix, partner, &self.lacking, &mut self.extensions);
        *blamed = Some(edge);
        for (other, amount) in &self.extensions {
            graph.extend_edge(edge, O::SIDE.other(), *other, amount.clone());
        }
        // A projection writes only its own option's Δ and unary cost, which
        // the other options' least costs do not read, so all of them are
        // read through one matrix view before any is projected. P(a) is not
        // read again, so each least cost takes its place.
        let matrix = graph.reparametrised::<O>(edge);
        for (own, cost) in &mut self.lacking {
            let line = matrix.line(*own);
            *cost = lowest(graph.domain(partner).iter().map(|other| line.cost(other)));
        }
        for (own, least) in &self.lacking {
            graph.project_edge(edge, O::SIDE, *own, at_least_zero(least.clone()));
        }
        true
    }

    fn is_supported_oriented<Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        edge: GraphEdge,
        own: usize,
    ) -> bool {
        let partner = graph.endpoint(edge, O::SIDE.other());
        let matrix = graph.reparametrised::<O>(edge);
        let residues = endpoint_residues(&mut self.endpoints, graph, edge, O::SIDE);
        match find_full_support(graph, &matrix, partner, own, residues[own]) {
            FullSupport::Found(other) => {
                residues[own] = Some(other);
                true
            }
            FullSupport::Lacking { .. } | FullSupport::Unpayable => false,
        }
    }

    /// Fills `lacking` with each live option a of the endpoint `O` of `edge`
    /// whose full support costs more than zero, with that cost P(a), in
    /// ascending order of a. Records the cheapest partner option of each as
    /// its residue, as the repair is about to make it a full support.
    ///
    /// An option whose P(a) is ∞ is left out, as no extension can pay for it.
    /// That happens only when a stopped run dropped the work of hard
    /// propagation or the projections.
    fn find_lacking<Obs: Observer<C>, O: Orientation>(
        &mut self,
        graph: &WorkingGraph<'_, C, Obs>,
        matrix: &ReparametrisedMatrix<'_, C, O>,
        edge: GraphEdge,
    ) {
        let partner = graph.endpoint(edge, O::SIDE.other());
        let residues = endpoint_residues(&mut self.endpoints, graph, edge, O::SIDE);
        self.lacking.clear();
        for own in graph.domain(graph.endpoint(edge, O::SIDE)).iter() {
            match find_full_support(graph, matrix, partner, own, residues[own]) {
                FullSupport::Found(other) => residues[own] = Some(other),
                FullSupport::Lacking { cheapest, cost } => {
                    residues[own] = Some(cheapest);
                    self.lacking.push((own, cost));
                }
                FullSupport::Unpayable => {}
            }
        }
    }
}

/// Returns the residues in `endpoints` of the `side` endpoint of `edge`,
/// fresh if the endpoint has none for the edge's generation.
fn endpoint_residues<'r, C: Cost, Obs: Observer<C>>(
    endpoints: &'r mut Vec<Option<Residues>>,
    graph: &WorkingGraph<'_, C, Obs>,
    edge: GraphEdge,
    side: Side,
) -> &'r mut [Option<usize>] {
    let index = endpoint_index(edge, side);
    if index >= endpoints.len() {
        endpoints.resize(index + 1, None);
    }
    let generation = graph.edge_generation(edge);
    let slot = &mut endpoints[index];
    if slot.as_ref().is_none_or(|residues| residues.generation != generation) {
        let options = graph.domain(graph.endpoint(edge, side)).len();
        *slot = Some(Residues {
            generation,
            supports: vec![None; options],
        });
    }
    &mut slot.as_mut().expect("the slot was just filled").supports
}

/// Returns what the live options of `partner` offer `own`, checking
/// `residue` before it scans them. Most calls end at that check, which reads
/// one unary cost, so the view of the partner's unary costs that the scan
/// reads is built only after it fails.
#[inline(always)]
fn find_full_support<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    matrix: &ReparametrisedMatrix<'_, C, O>,
    partner: NodeId,
    own: usize,
    residue: Option<usize>,
) -> FullSupport<C> {
    let line = matrix.line(own);
    let domain = graph.domain(partner);
    if let Some(other) = residue
        && domain.contains(other)
        && line.cost(other).plus(graph.unary_cost(partner, other)) <= C::ZERO
    {
        return FullSupport::Found(other);
    }
    // The same fold as `lowest`, so that `cost` is P(own) bit for bit.
    let unary = graph.unary_costs(partner);
    let mut cheapest = None;
    let mut least = C::INFINITY;
    for other in domain.iter() {
        let cost = line.cost(other).plus(unary.cost(other));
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

/// Sets `extensions` to each live option b of `partner` with the least
/// amount to extend c̃(b) into the edge that `matrix` reads so that every
/// option a in `lacking` can pay its full support cost P(a) from the edge:
/// the largest P(a) − C̃(a, b) over the a with a finite C̃(a, b). Leaves out
/// options with nothing to extend.
///
/// The amount never exceeds c̃(b). With exact arithmetic P(a) ≤ C̃(a, b) + c̃(b)
/// already ensures that, but on f64 rounding alone could pass it.
fn least_extensions<C: Cost, Obs: Observer<C>, O: Orientation>(
    graph: &WorkingGraph<'_, C, Obs>,
    matrix: &ReparametrisedMatrix<'_, C, O>,
    partner: NodeId,
    lacking: &[(usize, C)],
    extensions: &mut Vec<(usize, C)>,
) {
    extensions.clear();
    extensions.extend(graph.domain(partner).iter().filter_map(|other| {
        let unary = graph.unary_cost(partner, other);
        if unary.is_infinite() {
            return None;
        }
        let needed = lacking
            .iter()
            .map(|(own, cost)| (cost.clone(), matrix.cost(*own, other)))
            .filter(|(_, edge_cost)| !edge_cost.is_infinite())
            .map(|(cost, edge_cost)| cost.minus(edge_cost))
            .fold(C::ZERO, |most, need| if need > most { need } else { most });
        let amount = at_least_zero(if needed > unary { unary } else { needed });
        (amount > C::ZERO).then_some((other, amount))
    }));
}
