//! The solver's working graph: a trailed overlay on an immutable [`Instance`].
//!
//! [`WorkingGraph`] borrows the instance and reads its tables without copying
//! them. At setup it merges parallel edges into one edge with the summed
//! matrix. On top of that it keeps what search changes: live options as one
//! bitset per node, adjacency lists from which an edge can be disconnected in
//! O(1), the reparametrisation (Δ, the reparametrised unary costs and c₀), and
//! the edges that reductions create. Every change goes on a packed trail,
//! so [`WorkingGraph::undo_to`] returns the graph exactly to a [`Mark`],
//! releasing created edges in LIFO order. Reductions eliminate nodes onto a
//! stack, which the trail also restores, and [`WorkingGraph::backpropagate`]
//! reads it to complete an assignment.
//!
//! [`WorkingGraph::drop_history`] drops the trail once its changes are
//! delivered, so that search does not carry the history of the root it never
//! undoes. Marks from before it are rejected.
//! An optional move journal, separate from the trail and the change feed,
//! lists the cost moves since a mark.
//!
//! [`WorkingGraph::fork`] copies the graph without its history for another
//! worker. The fork owns every changeable field and its own handles to
//! the created edges, whose immutable records it shares, so neither graph's
//! changes, undo or drop reach the other.
//!
//! The propagation engine does not read the trail. It learns what changed
//! from a forward change feed, which undo does not write, and trusts what it
//! cached only under the graph's history token.
//!
//! The EPT kernel is the only writer of costs, domains, edges and the
//! elimination stack. Its cost moves preserve the cost of every complete
//! assignment within the domains: c₀ plus the reparametrised unary and edge
//! costs equals the sum from the instance's normalised tables plus the
//! matrices of the created edges. Creating an edge is the one write that is
//! not an EPT: it adds its matrix to every assignment's cost, so a reduction
//! pairs it with an elimination that takes the same cost out. At most one live
//! edge joins a pair of nodes. Each kernel write emits a typed [`Event`] to the
//! graph's [`Observer`].
//!
//! Every removal of an option gets the next [`InferenceId`], which undo never
//! hands out again, and its event carries an [`Explanation`] of what it rests
//! on. The kernel builds explanations only
//! for an active observer. An explanation borrows its evidence from the graph,
//! and an observer that keeps it takes owned handles to the evidence. Evidence
//! outlives the graph state: setup edge indices are never reused, and each
//! created edge's record is immutable and keeps its matrix and its
//! [`Origin`], the eliminated node and that node's domain, so a kept
//! explanation still reads them after undo, after the edge's index is reused
//! and after the graph is dropped.
//!
//! **Working range.** On a [`Lex`](campion_core::Lex) cost, the kernel keeps
//! every trailing component of every finite cost it stores within W = 2⁵⁹
//! in magnitude: the Δ entries, the unary costs before the projected amounts
//! are subtracted, those amounts, c₀ and the matrices of created edges. The
//! leading component follows the scalar rule, as on i64. Soft arc
//! consistency can drift a trailing component of Δ without bound, because
//! a move of a lexicographically small amount may carry a trailing component
//! of any size, so no bound on the moves of a solve exists, and the kernel
//! checks instead. A cost move or unary projection that would store a value
//! beyond W changes nothing and records a [`RangeFault`]; a created edge with
//! an entry beyond W is still created, so that its reduction stays
//! consistent, and records the fault too. The fault is sticky: undo and
//! dropping history keep it, and a fork copies it. The propagation engine
//! stops at the end of the step that faulted, and the search turns the fault
//! into a typed error of the solve, so no value of the faulted state reaches
//! a bound, an incumbent or a proof.
//!
//! The limit leaves every fixed sum of stored values inside i64. The
//! instance builder's range rule bounds each normalised entry, and each sum
//! of parallel edges' entries, by 2⁴⁸ ≤ W, so a reparametrised
//! edge cost C(a,b) − Δ(a) − Δ(b) lies within 3W and a reparametrised unary
//! cost within 2W. The largest fixed sum of those that the solver forms is
//! RII's: a unary cost, two edge costs and the replaced edge's cost, within
//! 11W; the amounts of cost moves stay within 8W and the stored values they
//! change within 9W before the check. 11W is below 2⁶³, so none of these
//! sums reaches the failure of [`Lex`](campion_core::Lex) arithmetic. Sums
//! over every edge of a node, or over a whole subproblem, have no such
//! bound: dead-end elimination checks each partial sum against W and
//! declines the test beyond it, and bucket elimination checks the summed
//! magnitudes of its tables before it adds any. Scalar costs have no
//! components, so none of these checks costs them anything.
//!
//! Edge matrices are read through an [`Orientation`], a zero-sized type that
//! lets one kernel serve both endpoints of the stored matrix. Callers dispatch
//! once on an adjacency entry's [`Side`]:
//!
//! ```ignore
//! match entry.side {
//!     Side::First => kernel::<AtFirst>(graph, entry),
//!     Side::Second => kernel::<AtSecond>(graph, entry),
//! }
//! ```

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::iter::zip;
use std::marker::PhantomData;
use std::num::NonZeroU32;
use std::ops::Range;
use std::sync::Arc;

use campion_core::Cost;

use crate::bitset::Bitset;
use crate::certificate::{Certificate, CertifiedEdge};
use crate::metadata::MatrixMetadata;
use crate::model::{EdgeId, Instance, Matrix, MatrixId, NodeId};
use crate::search::clique_slot::SlotEvidence;

mod buckets;
mod elimination;
mod events;
mod explanation;
mod feed;
mod trail;

use buckets::Buckets;
use feed::ChangeFeed;
use trail::{Change, Trail};

pub(crate) use elimination::{CreatedEdges, Elimination, EliminationRule};
pub(crate) use events::{CostMove, Event, EventKind, NoObserver, Observer, ProducedEdges, WorkerId};
#[cfg(test)]
pub(crate) use events::{Recorded, Recorder};
pub(crate) use explanation::{DecisionId, EdgeEvidence, Explanation, InferenceId, Reason, Scope, Support};
pub(crate) use feed::{EdgeGeneration, GraphChange, HistoryToken};

// Parallel workers each own a working graph.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<WorkingGraph<'static, i64>>();
    assert_send::<WorkingGraph<'static, f64>>();
};

/// Identifies an edge of the working graph, which can stand for several edges
/// of the instance.
///
/// The edges built at setup are numbered by the first appearance of their node
/// pair among the instance's edges, so without parallel edges an edge has the
/// index of its instance edge. The edges that reductions create follow, in
/// order of creation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct GraphEdge(usize);

impl GraphEdge {
    pub(crate) fn new(index: usize) -> Self {
        Self(index)
    }

    pub(crate) fn index(self) -> usize {
        self.0
    }
}

/// The endpoint of an edge that a node is. Rows of an edge's matrix are the
/// options of its first endpoint, which has the lower id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    First,
    Second,
}

impl Side {
    fn index(self) -> usize {
        match self {
            Side::First => 0,
            Side::Second => 1,
        }
    }

    pub(crate) fn other(self) -> Side {
        match self {
            Side::First => Side::Second,
            Side::Second => Side::First,
        }
    }
}

/// The endpoint an edge matrix is read from, chosen at compile time.
pub(crate) trait Orientation {
    const SIDE: Side;
}

/// Reads an edge matrix from its first endpoint: rows are own options.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtFirst;

/// Reads an edge matrix from its second endpoint: columns are own options.
#[derive(Debug, Clone, Copy)]
pub(crate) struct AtSecond;

impl Orientation for AtFirst {
    const SIDE: Side = Side::First;
}

impl Orientation for AtSecond {
    const SIDE: Side = Side::Second;
}

/// An edge matrix seen from one endpoint, with that endpoint's options first.
#[derive(Debug)]
pub(crate) struct OrientedMatrix<'g, C, O> {
    matrix: &'g Matrix<C>,
    metadata: &'g MatrixMetadata,
    orientation: PhantomData<O>,
}

impl<'g, C: Cost, O: Orientation> OrientedMatrix<'g, C, O> {
    /// Returns the cost of choosing `own` at this endpoint and `other` at the
    /// other one.
    pub(crate) fn cost(&self, own: usize, other: usize) -> C {
        match O::SIDE {
            Side::First => self.matrix.cost(own, other),
            Side::Second => self.matrix.cost(other, own),
        }
    }

    /// Returns the options of the other endpoint whose cost with `own` is ∞.
    #[cfg(test)]
    pub(crate) fn infinities(&self, own: usize) -> &'g Bitset {
        match O::SIDE {
            Side::First => &self.metadata.row_infinities[own],
            Side::Second => &self.metadata.col_infinities[own],
        }
    }

    /// Returns the options of this endpoint whose cost with `other` at the
    /// other endpoint is ∞.
    pub(crate) fn own_infinities(&self, other: usize) -> &'g Bitset {
        match O::SIDE {
            Side::First => &self.metadata.col_infinities[other],
            Side::Second => &self.metadata.row_infinities[other],
        }
    }

    /// Returns the most ∞ entries that one option of this endpoint has, over
    /// all the options of the other endpoint, live or not.
    pub(crate) fn most_infinities(&self) -> usize {
        match O::SIDE {
            Side::First => self.metadata.most_row_infinities,
            Side::Second => self.metadata.most_col_infinities,
        }
    }
}

/// An edge matrix seen from one endpoint after the cost moves, C(a,b) −
/// Δ(a) − Δ(b), with that endpoint's options first.
#[derive(Debug)]
pub(crate) struct ReparametrisedMatrix<'g, C, O> {
    base: OrientedMatrix<'g, C, O>,
    own_delta: &'g [C],
    other_delta: &'g [C],
}

impl<'g, C: Cost, O: Orientation> ReparametrisedMatrix<'g, C, O> {
    /// Returns the reparametrised cost of choosing `own` at this endpoint and
    /// `other` at the other one, as [`ReparametrisedLine::cost`] computes it.
    #[inline]
    pub(crate) fn cost(&self, own: usize, other: usize) -> C {
        let matrix = self.base.matrix;
        let index = match O::SIDE {
            Side::First => own * matrix.cols() + other,
            Side::Second => other * matrix.cols() + own,
        };
        reparametrised_entry(&matrix.costs()[index], &self.own_delta[own], &self.other_delta[other])
    }

    /// Returns the costs of `own` at this endpoint with each option of the
    /// other one, for a scan over the other endpoint's options.
    ///
    /// # Panics
    ///
    /// Panics if `own` is not an option of this endpoint.
    #[inline]
    pub(crate) fn line(&self, own: usize) -> ReparametrisedLine<'g, C, O> {
        let matrix = self.base.matrix;
        let costs = match O::SIDE {
            Side::First => &matrix.costs()[own * matrix.cols()..][..matrix.cols()],
            Side::Second => &matrix.costs()[own..],
        };
        ReparametrisedLine {
            costs,
            cols: matrix.cols(),
            own_delta: self.own_delta[own].clone(),
            other_delta: self.other_delta,
            orientation: PhantomData,
        }
    }

    /// Returns the options of the other endpoint whose cost with `own` is ∞.
    #[cfg(test)]
    pub(crate) fn infinities(&self, own: usize) -> &Bitset {
        self.base.infinities(own)
    }
}

/// The reparametrised matrix of the edge of an [`Adjacent`] entry, with the
/// options of the entry's node first.
///
/// It is [`ReparametrisedMatrix`] for a side that is known only at run time.
/// The side sets two strides, so a read does not branch on it.
#[derive(Debug)]
pub(crate) struct EntryMatrix<'g, C> {
    /// The base costs, row by row.
    costs: &'g [C],
    /// The distance in `costs` between consecutive options of the node.
    own_stride: usize,
    /// The distance in `costs` between consecutive options of the neighbour.
    other_stride: usize,
    own_delta: &'g [C],
    other_delta: &'g [C],
    /// Whether the normalised matrix is functional from the node: whether
    /// each option of the node, live or not, has at most one option of the
    /// neighbour at finite cost.
    pub(crate) is_functional: bool,
}

impl<C: Cost> EntryMatrix<'_, C> {
    /// Returns the reparametrised cost when the entry's node chooses `own`
    /// and its neighbour `other`, as [`ReparametrisedLine::cost`] computes it.
    #[inline]
    pub(crate) fn cost(&self, own: usize, other: usize) -> C {
        let index = own * self.own_stride + other * self.other_stride;
        reparametrised_entry(&self.costs[index], &self.own_delta[own], &self.other_delta[other])
    }
}

/// The reparametrised costs of one option a at one endpoint of an edge,
/// C(a, b) − Δ(a) − Δ(b) for each option b of the other endpoint. The
/// orientation fixes where the cost with b lies: a row (at the first
/// endpoint) holds it at b, a column (at the second) at `b * cols`.
#[derive(Debug)]
pub(crate) struct ReparametrisedLine<'g, C, O> {
    /// The base costs of a, from its row or the start of its column on.
    costs: &'g [C],
    /// The matrix's column count, the distance between the entries of a
    /// column; rows do not use it.
    cols: usize,
    own_delta: C,
    /// Δ of the other endpoint, one entry per option b.
    other_delta: &'g [C],
    orientation: PhantomData<O>,
}

impl<C: Cost, O: Orientation> ReparametrisedLine<'_, C, O> {
    /// Returns the reparametrised cost of a with `other`. It is ∞ wherever
    /// the base cost is, without a look at the ∞ mask: Δ is finite, and
    /// subtracting a finite cost from ∞ leaves ∞ on i64 and f64.
    ///
    /// On i64 a finite cost is exact whenever its true value is a finite
    /// i64, however large the two Δ entries that cancel in it; a true value
    /// beyond that range saturates, as [`Cost::minus_sum`] says. On f64 the
    /// cost is rounded as f64 arithmetic rounds, so it is not exact in
    /// general.
    ///
    /// # Panics
    ///
    /// Panics if `other` is not an option of the other endpoint.
    #[inline]
    pub(crate) fn cost(&self, other: usize) -> C {
        let index = match O::SIDE {
            Side::First => other,
            Side::Second => other * self.cols,
        };
        reparametrised_entry(&self.costs[index], &self.own_delta, &self.other_delta[other])
    }
}

/// Returns the reparametrised cost `base` − `own_delta` − `other_delta`, the
/// one expression that line and matrix reads share, so that both round
/// alike on f64.
#[inline]
fn reparametrised_entry<C: Cost>(base: &C, own_delta: &C, other_delta: &C) -> C {
    let cost = base.minus_sum(own_delta, other_delta);
    debug_assert!(cost.is_infinite() || !base.is_infinite(), "an ∞ base cost stays ∞");
    cost
}

/// An entry of a node's adjacency list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Adjacent {
    pub(crate) neighbour: NodeId,
    pub(crate) edge: GraphEdge,
    /// The side of the node whose list holds this entry.
    pub(crate) side: Side,
}

/// A point on the trail that [`WorkingGraph::undo_to`] can return to, and
/// the length of the move journal there. Valid only in the epoch of the trail
/// it was taken in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct Mark {
    epoch: u64,
    trail: usize,
    moves: usize,
}

/// W, the largest magnitude of a trailing component of a lexicographic cost
/// that the working graph stores, as the
/// [module documentation](self#working-range) argues.
const WORKING_LIMIT: u64 = 1 << 59;

/// A write that would have taken trailing component `component` of a
/// lexicographic cost beyond the working range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct RangeFault {
    /// The component's index, at least 1.
    pub(crate) component: usize,
}

impl RangeFault {
    /// Returns the fault of the first of `first` and `second` that lies
    /// beyond the working range.
    #[inline]
    fn of_either<C: Cost>(first: &C, second: &C) -> Option<Self> {
        Self::of(first).or_else(|| Self::of(second))
    }

    /// Returns the fault that storing `cost` would be: its first trailing
    /// component beyond W in magnitude. Returns `None` for a scalar cost,
    /// for ∞ and for a cost within the range.
    #[inline]
    pub(crate) fn of<C: Cost>(cost: &C) -> Option<Self> {
        let components = cost.components()?;
        if cost.is_infinite() {
            return None;
        }
        // A widthless cost has no components at all.
        let position = components
            .iter()
            .skip(1)
            .position(|component| component.unsigned_abs() > WORKING_LIMIT)?;
        Some(Self {
            component: position + 1,
        })
    }
}

/// The solver's working graph over an instance.
///
/// Nodes are the instance's nodes and options keep their original indices.
/// Only the kernel operations change the graph: [`project_edge`],
/// [`extend_edge`], [`project_unary`], [`remove_option`], [`disconnect`],
/// [`create_edge`] and [`eliminate`].
/// Each records its change on the trail and emits one [`Event`] to the
/// observer `Obs`, tagged with the graph's worker. A call that changes nothing
/// records and emits nothing. Each change to domains, edges or edge costs also
/// goes on the change feed, which undo does not write. The graph also keeps
/// the bucket index of unary projection, which [`project_edge`] and
/// [`refile`] change on the trail without an event, because the index
/// describes costs rather than changing them.
///
/// [`fork`](Self::fork) is the snapshot primitive: it returns an independent
/// graph without history, for another worker and observer. The test-only
/// `Clone` is an exact copy, history and observer included.
///
/// Equality compares graph state, not history: it ignores the change feed,
/// the move journal, the next inference id, whether events are marked as
/// recomputation and the range fault.
///
/// A write that would leave the [working range](self#working-range) records
/// a [`RangeFault`], which [`range_fault`](Self::range_fault) returns from
/// then on.
///
/// [`project_edge`]: Self::project_edge
/// [`extend_edge`]: Self::extend_edge
/// [`project_unary`]: Self::project_unary
/// [`remove_option`]: Self::remove_option
/// [`disconnect`]: Self::disconnect
/// [`create_edge`]: Self::create_edge
/// [`eliminate`]: Self::eliminate
/// [`refile`]: Self::refile
#[derive(Debug)]
#[cfg_attr(test, derive(Clone))]
pub(crate) struct WorkingGraph<'a, C, Obs = NoObserver> {
    instance: &'a Instance<C>,
    /// The edges built at setup, which come first among the edge ids.
    merged: Arc<MergedEdges<C>>,
    /// The edges that reductions created, oldest first, which follow the
    /// setup edges among the edge ids. This list is the graph's own handles
    /// to the created edges, which undo releases in LIFO order. The
    /// records themselves are immutable and shared with forks, so each lives
    /// as long as some graph holds it.
    created: Vec<Arc<CreatedEdge<C>>>,
    /// The live options of each node.
    domains: Vec<Bitset>,
    /// The live edges at each node.
    adjacency: Vec<Vec<Adjacent>>,
    /// For each live edge, the position of its entry in the list of its first
    /// and of its second endpoint; `None` once disconnected.
    slots: Vec<Option<[usize; 2]>>,
    /// Δ of every edge at its first and at its second endpoint, one finite
    /// entry per option of that endpoint, in one array so that a copy of the
    /// graph is cheap. `delta_spans` locates each edge's entries.
    deltas: Vec<C>,
    /// Where the entries of each edge lie in `deltas`.
    delta_spans: Vec<DeltaSpan>,
    /// The normalised unary cost of each node and option plus the Δ entries
    /// of every edge at that option, before subtracting `projected`. Each
    /// value lies between its reparametrised cost and that plus c₀, so it
    /// stays exact while they are in range. One array, like `deltas`; node
    /// `n` holds the entries from `unary_starts[n]` up to `unary_starts[n + 1]`.
    unary: Vec<C>,
    /// Where each node's entries start in `unary`, followed by its length.
    /// Fixed at setup.
    unary_starts: Vec<usize>,
    /// The amount moved from each node's unary costs into c₀.
    projected: Vec<C>,
    /// c₀, in the normalised scale of the instance.
    constant: C,
    /// Each node filed at or above the bucket of its largest live
    /// reparametrised unary cost.
    buckets: Buckets<C>,
    /// The eliminated nodes, oldest first.
    eliminations: Vec<Elimination>,
    /// Whether each node is on `eliminations`.
    eliminated: Bitset,
    trail: Trail<C>,
    /// Storage that a projection computes the reparametrised unary cost in,
    /// to refile its node, reused so that a move allocates nothing for a
    /// cost type whose values own heap storage. Not part of the graph's
    /// state.
    scratch: C,
    /// The cost moves since the journal started or history was last dropped,
    /// if the journal is enabled. Undo truncates it with the trail. History,
    /// like the feed: not part of the graph's state.
    journal: Option<Vec<CostMove<C>>>,
    /// What the engine learns from the graph; not part of its state.
    feed: ChangeFeed,
    /// The id of the next removal. History, like the feed: undo does not
    /// take it back, so no id is handed out twice.
    next_inference: InferenceId,
    worker: WorkerId,
    /// Whether the kernel's writes recompute a state that search reached
    /// before, which every event carries. A session setting, like the
    /// worker: neither trailed nor part of the graph's state.
    is_recomputing: bool,
    /// The first write that would have left the working range. Undo keeps
    /// it, so a search that sees it ends instead of going on.
    range_fault: Option<RangeFault>,
    observer: Obs,
}

impl<C: PartialEq, Obs: PartialEq> PartialEq for WorkingGraph<'_, C, Obs> {
    fn eq(&self, other: &Self) -> bool {
        // Destructured in full, so that a new field cannot be left out.
        let Self {
            instance,
            merged,
            created,
            domains,
            adjacency,
            slots,
            deltas,
            delta_spans,
            unary,
            unary_starts,
            projected,
            constant,
            buckets,
            eliminations,
            eliminated,
            trail,
            scratch: _,
            journal: _,
            feed: _,
            next_inference: _,
            worker,
            is_recomputing: _,
            range_fault: _,
            observer,
        } = self;
        *instance == other.instance
            && *merged == other.merged
            && *created == other.created
            && *domains == other.domains
            && *adjacency == other.adjacency
            && *slots == other.slots
            && *deltas == other.deltas
            && *delta_spans == other.delta_spans
            && *unary == other.unary
            && *unary_starts == other.unary_starts
            && *projected == other.projected
            && *constant == other.constant
            && *buckets == other.buckets
            && *eliminations == other.eliminations
            && *eliminated == other.eliminated
            && *trail == other.trail
            && *worker == other.worker
            && *observer == other.observer
    }
}

impl<'a, C: Cost> WorkingGraph<'a, C> {
    /// Builds the unobserved working graph of `instance`, with every option
    /// live, every edge connected and no cost moved.
    pub(crate) fn new(instance: &'a Instance<C>) -> Self {
        Self::with_observer(instance, WorkerId::default(), NoObserver)
    }
}

impl<'a, C: Cost, Obs: Observer<C>> WorkingGraph<'a, C, Obs> {
    /// Builds the working graph of `instance` for `worker`, sending its
    /// events to `observer`, with every option live, every edge connected and
    /// no cost moved. The move journal is disabled.
    ///
    /// # Panics
    ///
    /// Panics if the trail cannot record the instance: with 2³² or more nodes
    /// or edges, or a node with more than 2²⁸ options.
    pub(crate) fn with_observer(instance: &'a Instance<C>, worker: WorkerId, observer: Obs) -> Self {
        let merged = merge_parallel_edges(instance);
        let nodes = || (0..instance.node_count()).map(NodeId);
        let mut largest_domain = 0;
        let domains = nodes()
            .map(|node| {
                let size = instance.domain_size(node);
                largest_domain = largest_domain.max(size);
                full_domain(size)
            })
            .collect();
        trail::check_widths(instance.node_count(), largest_domain, merged.edges.len());
        let mut adjacency = vec![Vec::new(); instance.node_count()];
        let slots = merged
            .edges
            .iter()
            .enumerate()
            .map(|(index, edge)| Some(push_entries(&mut adjacency, edge.first, edge.second, GraphEdge(index))))
            .collect();
        let (deltas, delta_spans) = zero_deltas(instance, &merged.edges);
        let (unary, unary_starts) = flat_unary_costs(instance);
        let buckets = Buckets::new(
            instance,
            nodes().map(|node| highest(instance.vector(instance.node(node).costs()).iter().cloned())),
        );
        Self {
            instance,
            merged: Arc::new(merged),
            created: Vec::new(),
            domains,
            adjacency,
            slots,
            deltas,
            delta_spans,
            unary,
            unary_starts,
            projected: vec![C::ZERO; instance.node_count()],
            constant: C::ZERO,
            buckets,
            eliminations: Vec::new(),
            eliminated: Bitset::new(instance.node_count()),
            trail: Trail::default(),
            scratch: C::ZERO,
            journal: None,
            feed: ChangeFeed::default(),
            next_inference: InferenceId::FIRST,
            worker,
            is_recomputing: false,
            range_fault: None,
            observer,
        }
    }

    /// Returns an independent copy of the graph without history, for
    /// `worker`, which sends its events to `observer`.
    ///
    /// The fork owns copies of everything that changes, including the
    /// elimination stack, the Δ of disconnected edges that backpropagation
    /// reads, and a list of handles to the created edges, so that edge ids
    /// mean the same in both graphs until either changes. It shares the
    /// instance, the merged tables and the immutable created-edge records.
    /// Its trail starts empty, so it cannot undo past the fork, and its change
    /// feed has no pending changes and a history of its own. Its move journal
    /// is enabled if the graph's is, and starts empty. It continues the
    /// graph's inference ids and keeps its range fault. Forking emits no
    /// events.
    pub(crate) fn fork<Fob: Observer<C>>(&self, worker: WorkerId, observer: Fob) -> WorkingGraph<'a, C, Fob> {
        // Destructured in full, so that a new field cannot be left out.
        let Self {
            instance,
            merged,
            created,
            domains,
            adjacency,
            slots,
            deltas,
            delta_spans,
            unary,
            unary_starts,
            projected,
            constant,
            buckets,
            eliminations,
            eliminated,
            trail: _,
            scratch: _,
            journal,
            feed,
            next_inference,
            worker: _,
            is_recomputing: _,
            range_fault,
            observer: _,
        } = self;
        WorkingGraph {
            instance,
            merged: Arc::clone(merged),
            created: created.clone(),
            domains: domains.clone(),
            adjacency: adjacency.clone(),
            slots: slots.clone(),
            deltas: deltas.clone(),
            delta_spans: delta_spans.clone(),
            unary: unary.clone(),
            unary_starts: unary_starts.clone(),
            projected: projected.clone(),
            constant: constant.clone(),
            buckets: buckets.clone(),
            eliminations: eliminations.clone(),
            eliminated: eliminated.clone(),
            trail: Trail::default(),
            scratch: C::ZERO,
            journal: journal.as_ref().map(|_| Vec::new()),
            feed: feed.fork(),
            next_inference: *next_inference,
            worker,
            is_recomputing: false,
            range_fault: *range_fault,
            observer,
        }
    }

    pub(crate) fn instance(&self) -> &'a Instance<C> {
        self.instance
    }

    #[cfg(test)]
    pub(crate) fn observer(&self) -> &Obs {
        &self.observer
    }

    /// Returns whether the graph's observer reads events.
    pub(crate) fn is_observed(&self) -> bool {
        self.observer.is_active()
    }

    /// Hands `evidence` of the clique slot to the observer, as an
    /// [`EventKind::CliqueSlot`] event, which writes nothing.
    pub(crate) fn report_clique_slot(&mut self, evidence: SlotEvidence<'_, C>) {
        self.emit(EventKind::CliqueSlot(evidence));
    }

    /// Marks the events of the kernel's later writes as recomputation, or
    /// stops doing so.
    pub(crate) fn set_recomputing(&mut self, is_recomputing: bool) {
        self.is_recomputing = is_recomputing;
    }

    /// Returns the first write that would have left the
    /// [working range](self#working-range), or `None` if no write did.
    pub(crate) fn range_fault(&self) -> Option<RangeFault> {
        self.range_fault
    }

    pub(crate) fn node_count(&self) -> usize {
        self.domains.len()
    }

    /// Returns the number of edges, connected or not.
    pub(crate) fn edge_count(&self) -> usize {
        self.merged.edges.len() + self.created.len()
    }

    /// Returns the first and the second endpoint of `edge`.
    #[inline]
    pub(crate) fn endpoints(&self, edge: GraphEdge) -> (NodeId, NodeId) {
        self.tables().endpoints(edge)
    }

    /// Returns the endpoint of `edge` on `side`.
    #[inline]
    pub(crate) fn endpoint(&self, edge: GraphEdge, side: Side) -> NodeId {
        let (first, second) = self.endpoints(edge);
        match side {
            Side::First => first,
            Side::Second => second,
        }
    }

    /// Returns the instance edges whose costs `edge` carries, in id order.
    /// The sources of a setup edge have its endpoints. An edge that a
    /// reduction created carries the sources of the edges it replaced, whose
    /// endpoints can differ from its own.
    pub(crate) fn sources(&self, edge: GraphEdge) -> &[EdgeId] {
        self.view(edge).sources
    }

    pub(crate) fn is_live(&self, edge: GraphEdge) -> bool {
        self.slots[edge.0].is_some()
    }

    /// Returns the live edges at `node`, in no particular order.
    pub(crate) fn adjacent(&self, node: NodeId) -> &[Adjacent] {
        &self.adjacency[node.0]
    }

    /// Returns the number of live edges at `node`.
    pub(crate) fn degree(&self, node: NodeId) -> usize {
        self.adjacency[node.0].len()
    }

    /// Returns the live options of `node`.
    #[inline]
    pub(crate) fn domain(&self, node: NodeId) -> &Bitset {
        &self.domains[node.0]
    }

    /// Returns c₀, the cost every assignment pays whatever it chooses, in the
    /// normalised scale of the instance.
    pub(crate) fn constant(&self) -> C {
        self.constant.clone()
    }

    /// Returns the eliminated nodes, oldest first.
    pub(crate) fn eliminations(&self) -> &[Elimination] {
        &self.eliminations
    }

    pub(crate) fn is_eliminated(&self, node: NodeId) -> bool {
        self.eliminated.contains(node.0)
    }

    /// Returns the reparametrised unary cost c̃ of `option` at `node`, live or
    /// not, in O(1).
    #[inline]
    pub(crate) fn unary_cost(&self, node: NodeId, option: usize) -> C {
        self.unary[self.unary_index(node, option)]
            .clone()
            .minus(self.projected[node.0].clone())
    }

    /// Returns the reparametrised unary costs c̃ of the options of `node`,
    /// for a scan over them.
    #[inline]
    pub(crate) fn unary_costs(&self, node: NodeId) -> UnaryCosts<'_, C> {
        UnaryCosts {
            raw: &self.unary[self.unary_starts[node.0]..self.unary_starts[node.0 + 1]],
            projected: self.projected[node.0].clone(),
        }
    }

    /// Returns the largest reparametrised unary cost c̃ over the live options
    /// of `node`, or zero if none is above zero.
    pub(crate) fn largest_unary_cost(&self, node: NodeId) -> C {
        highest(self.domains[node.0].iter().map(|option| self.unary_cost(node, option)))
    }

    /// Returns the least and the largest reparametrised unary cost c̃ over the
    /// live options of `node` in one scan, each equal to what
    /// [`lowest`](crate::reduction::lowest) and
    /// [`largest_unary_cost`](Self::largest_unary_cost) return.
    pub(crate) fn unary_cost_range(&self, node: NodeId) -> UnaryCostRange<C> {
        let start = UnaryCostRange {
            least: C::INFINITY,
            largest: C::ZERO,
        };
        self.domains[node.0].iter().fold(start, |range, option| {
            let cost = self.unary_cost(node, option);
            UnaryCostRange {
                least: if cost < range.least { cost.clone() } else { range.least },
                largest: if cost > range.largest { cost } else { range.largest },
            }
        })
    }

    /// Returns the normalised matrix of `edge`, read from the endpoint that
    /// `O` names, without the moved costs.
    pub(crate) fn matrix<O: Orientation>(&self, edge: GraphEdge) -> OrientedMatrix<'_, C, O> {
        let view = self.view(edge);
        OrientedMatrix {
            matrix: view.matrix,
            metadata: view.metadata,
            orientation: PhantomData,
        }
    }

    /// Returns the reparametrised matrix of `edge`, C(a,b) − Δ(a) − Δ(b),
    /// read from the endpoint that `O` names.
    #[inline]
    pub(crate) fn reparametrised<O: Orientation>(&self, edge: GraphEdge) -> ReparametrisedMatrix<'_, C, O> {
        let span = self.delta_spans[edge.0];
        ReparametrisedMatrix {
            base: self.matrix(edge),
            own_delta: &self.deltas[span.side(O::SIDE)],
            other_delta: &self.deltas[span.side(O::SIDE.other())],
        }
    }

    /// Returns the reparametrised matrix of the edge of `entry`, read from
    /// the entry's node. A scan takes it once, before its loops.
    #[inline]
    pub(crate) fn entry_matrix(&self, entry: Adjacent) -> EntryMatrix<'_, C> {
        let view = self.view(entry.edge);
        let (own_stride, other_stride, is_functional) = match entry.side {
            Side::First => (view.matrix.cols(), 1, view.metadata.is_row_functional),
            Side::Second => (1, view.matrix.cols(), view.metadata.is_col_functional),
        };
        EntryMatrix {
            costs: view.matrix.costs(),
            own_stride,
            other_stride,
            own_delta: self.delta(entry.edge, entry.side),
            other_delta: self.delta(entry.edge, entry.side.other()),
            is_functional,
        }
    }

    /// Returns the most options of the entry's node that one option of the
    /// neighbour forbids in the normalised matrix of the entry's edge, leaving
    /// out option 0 at both ends, live or not: LLVM's worst row or column.
    pub(crate) fn denied_options(&self, entry: Adjacent) -> usize {
        let metadata = self.view(entry.edge).metadata;
        match entry.side {
            Side::First => metadata.worst_col,
            Side::Second => metadata.worst_row,
        }
    }

    /// Returns the options of the entry's node, other than option 0, that
    /// some option of the neighbour other than option 0 forbids in the
    /// normalised matrix of the entry's edge, live or not: LLVM's unsafe rows
    /// or columns.
    pub(crate) fn unsafe_options(&self, entry: Adjacent) -> &Bitset {
        let metadata = self.view(entry.edge).metadata;
        match entry.side {
            Side::First => &metadata.unsafe_rows,
            Side::Second => &metadata.unsafe_cols,
        }
    }

    /// Moves `amount` from `edge` into the unary cost of `option` at its
    /// `side` endpoint.
    ///
    /// # Panics
    ///
    /// Panics if `amount` is negative or ∞, or if the move would take the Δ
    /// entry or a finite unary cost to ∞ or to the lowest finite cost. The
    /// graph is then unchanged.
    ///
    /// A move that would take a trailing component of the Δ entry or the
    /// unary cost beyond the [working range](self#working-range) records a
    /// [`RangeFault`] and changes nothing else.
    pub(crate) fn project_edge(&mut self, edge: GraphEdge, side: Side, option: usize, amount: C) {
        self.move_edge_cost(edge, side, option, Direction::Project, amount);
    }

    /// Moves `amount` from the unary cost of `option` at the `side` endpoint
    /// of `edge` into the edge.
    ///
    /// # Panics
    ///
    /// Panics as [`project_edge`](Self::project_edge) does.
    pub(crate) fn extend_edge(&mut self, edge: GraphEdge, side: Side, option: usize, amount: C) {
        self.move_edge_cost(edge, side, option, Direction::Extend, amount);
    }

    /// Moves `amount` from every unary cost of `node`, live or not, into c₀.
    /// The caller chooses an amount no larger than the least live cost.
    ///
    /// A projection that would take a trailing component of the projected
    /// amount or of c₀ beyond the [working range](self#working-range)
    /// records a [`RangeFault`] and changes nothing else.
    ///
    /// # Panics
    ///
    /// Panics if `amount` is negative or ∞.
    pub(crate) fn project_unary(&mut self, node: NodeId, amount: C) {
        assert_movable(&amount);
        if amount == C::ZERO {
            return;
        }
        self.trail.push(Change::UnaryProjected {
            node,
            projected: &self.projected[node.0],
            constant: &self.constant,
        });
        self.projected[node.0].plus_assign(&amount);
        self.constant.plus_assign(&amount);
        if let Some(fault) = RangeFault::of_either(&self.projected[node.0], &self.constant) {
            self.reject_latest_move(fault);
            return;
        }
        self.record_move(CostMove::UnaryProjected { node, amount });
    }

    /// Removes `option` from the live options of `node` for `reason`, and
    /// returns whether it was live. The domain may become empty. The removal
    /// gets the next [`InferenceId`], and its event explains `reason`.
    ///
    /// # Panics
    ///
    /// Panics if `node` has no such option.
    pub(crate) fn remove_option(&mut self, node: NodeId, option: usize, reason: Reason<C>) -> bool {
        let domain = &mut self.domains[node.0];
        if !domain.contains(option) {
            return false;
        }
        domain.remove(option);
        self.feed
            .record(self.trail.len(), GraphChange::OptionRemoved { node, option });
        self.trail.push(Change::OptionRemoved { node, option });
        let inference = self.next_inference;
        self.next_inference = inference.next();
        if !self.observer.is_active() {
            return true;
        }
        let (constant, unary) = (self.constant.clone(), self.unary_cost(node, option));
        // The explanation borrows the edge tables, so the event cannot go
        // through `emit`.
        let tables = EdgeTables {
            instance: self.instance,
            merged: &self.merged,
            created: &self.created,
        };
        self.observer.observe(Event {
            worker: self.worker,
            is_recomputation: self.is_recomputing,
            kind: EventKind::OptionRemoved {
                node,
                option,
                inference,
                explanation: tables.explanation(node, option, reason),
                constant,
                unary,
            },
        });
        true
    }

    /// Removes `edge` from the adjacency lists of its endpoints in O(1).
    ///
    /// Only the structure changes: the edge keeps its reparametrised costs,
    /// which still count in the cost of every assignment, so a caller moves
    /// them out first.
    ///
    /// # Panics
    ///
    /// Panics if `edge` is already disconnected.
    pub(crate) fn disconnect(&mut self, edge: GraphEdge) {
        let positions = self.slots[edge.0].take().expect("edge already disconnected");
        let (first, second) = self.endpoints(edge);
        self.remove_entry(first, positions[Side::First.index()]);
        self.remove_entry(second, positions[Side::Second.index()]);
        self.feed
            .record(self.trail.len(), GraphChange::EdgeDisconnected { edge });
        self.trail.push(Change::EdgeDisconnected { edge, positions });
        self.emit(EventKind::EdgeDisconnected { edge });
    }

    /// Joins `first` and `second` by a new live edge with the normalised
    /// matrix `matrix`, no cost moved, and the instance edges `sources` whose
    /// costs it carries. Returns the edge.
    ///
    /// This adds the matrix to the cost of every assignment, so the caller
    /// takes the same cost out, as a reduction does when it eliminates the
    /// node `eliminated` and replaces its edges. A matrix with an entry
    /// beyond the [working range](self#working-range) records a
    /// [`RangeFault`], and the edge is still created, so that the reduction
    /// leaves a consistent graph. The edge's [`Origin`] records
    /// that node, its live options now, which are those it is eliminated with,
    /// and the next inference id. The matrix lives in the graph's arena until
    /// undo releases it, and as long as an explanation keeps it.
    ///
    /// # Panics
    ///
    /// Panics if `first` is not below `second`, if the matrix does not have a
    /// row per option of `first` and a column per option of `second`, if
    /// either node is eliminated, or if the new edge's index does not fit the
    /// trail. Joining two nodes that a live edge already
    /// joins is a bug, which debug builds catch.
    pub(crate) fn create_edge(
        &mut self,
        first: NodeId,
        second: NodeId,
        matrix: Matrix<C>,
        mut sources: Vec<EdgeId>,
        eliminated: NodeId,
    ) -> GraphEdge {
        assert!(first < second, "a created edge joins a node to a later one");
        assert!(
            matrix.rows() == self.instance.domain_size(first) && matrix.cols() == self.instance.domain_size(second),
            "a created matrix has a row per option of the first node and a column per option of the second"
        );
        assert!(
            !self.is_eliminated(first) && !self.is_eliminated(second),
            "a created edge joins eliminated nodes"
        );
        debug_assert!(
            self.adjacent(first).iter().all(|entry| entry.neighbour != second),
            "a live edge already joins the nodes"
        );
        sources.sort();
        let edge = GraphEdge(self.edge_count());
        trail::check_edge(edge.0);
        // The edge is created even with a fault, so that the reduction leaves
        // a consistent graph.
        self.record_range_fault(matrix.costs());
        let metadata = MatrixMetadata::of(&matrix);
        self.created.push(Arc::new(CreatedEdge {
            edge: EdgeRecord {
                first,
                second,
                matrix: OwnedMatrix { matrix, metadata },
                sources,
            },
            origin: Origin {
                node: eliminated,
                domain: self.domains[eliminated.0].clone(),
                derived_at: self.next_inference,
            },
        }));
        let span = push_zero_deltas(&mut self.deltas, self.instance, first, second);
        self.delta_spans.push(span);
        let positions = push_entries(&mut self.adjacency, first, second, edge);
        self.slots.push(Some(positions));
        self.feed.add_created_edge();
        self.feed.record(self.trail.len(), GraphChange::EdgeCreated { edge });
        self.trail.push(Change::EdgeCreated);
        self.emit(EventKind::EdgeCreated { edge });
        edge
    }

    /// Pushes `elimination` onto the elimination stack.
    ///
    /// The reduction that eliminated the node has already moved its costs
    /// and disconnected its edges. [`backpropagate`](Self::backpropagate)
    /// chooses the node's option from its domain, its unary costs and the
    /// costs that remain on the edges it used, so callers change none of them
    /// afterwards.
    ///
    /// # Panics
    ///
    /// Panics if the node is already eliminated, still has live edges or has
    /// no live options.
    pub(crate) fn eliminate(&mut self, elimination: Elimination) {
        let node = elimination.node;
        assert!(!self.is_eliminated(node), "node already eliminated");
        assert_eq!(self.degree(node), 0, "an eliminated node has live edges");
        assert!(
            self.domains[node.0].count() > 0,
            "an eliminated node has no live options"
        );
        // Only reductions create edges, so produced edges are created ones.
        let produced = match elimination.produced() {
            Some(edges) => &self.created[edges.first.0 - self.merged.edges.len()..][..edges.count],
            None => &[],
        };
        self.eliminations.push(elimination);
        self.eliminated.insert(node.0);
        self.trail.push(Change::NodeEliminated);
        // The event borrows the entry, the domain and the produced edges, so
        // it cannot go through `emit`.
        self.observer.observe(Event {
            worker: self.worker,
            is_recomputation: self.is_recomputing,
            kind: EventKind::NodeEliminated {
                elimination: self.eliminations.last().expect("the entry was just pushed"),
                domain: &self.domains[node.0],
                produced: ProducedEdges(produced),
            },
        });
    }

    /// Files `node` in the bucket of its largest live reparametrised unary
    /// cost, which may be lower than its bucket now. Undo restores the bucket.
    pub(crate) fn refile(&mut self, node: NodeId) {
        self.refile_with_largest(node, self.largest_unary_cost(node));
    }

    /// Files `node` as [`refile`](Self::refile) does, from `largest`, the
    /// largest cost of `node` that the caller has just computed and that no
    /// change has touched since.
    pub(crate) fn refile_with_largest(&mut self, node: NodeId, largest: C) {
        debug_assert_eq!(largest, self.largest_unary_cost(node), "a stale largest cost");
        self.file(node, self.buckets.bucket_holding(&largest));
    }

    /// Returns every node that may have a live option whose reparametrised
    /// unary cost reaches `gap`, and perhaps others, in a set indexed by
    /// node id. Eliminated nodes may be among them.
    pub(crate) fn nodes_reaching(&self, gap: C) -> Bitset {
        self.buckets.reaching(gap)
    }

    /// Returns the current point on the trail.
    pub(crate) fn mark(&self) -> Mark {
        Mark {
            epoch: self.trail.epoch(),
            trail: self.trail.len(),
            moves: self.journal.as_ref().map_or(0, Vec::len),
        }
    }

    /// Starts the move journal, which then lists every cost move until undo
    /// takes it back or history is dropped.
    ///
    /// # Panics
    ///
    /// Panics if the trail holds changes, since a mark taken before them would
    /// predate the journal.
    pub(crate) fn enable_move_journal(&mut self) {
        assert!(self.trail.is_empty(), "the move journal starts before any change");
        self.journal = Some(Vec::new());
    }

    /// Returns the cost moves made since `mark`, oldest first: the changes of
    /// Δ, and of the amounts moved into c₀, that a certificate or proof of
    /// the work since the mark needs. Returns `None` if the move journal
    /// is disabled.
    ///
    /// # Panics
    ///
    /// Panics if `mark` is from dropped history or later than the current
    /// point.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only SearchState::moves_since uses it, which only tests call")
    )]
    pub(crate) fn moves_since(&self, mark: Mark) -> Option<&[CostMove<C>]> {
        self.check_mark(mark);
        self.journal.as_deref().map(|journal| &journal[mark.moves..])
    }

    /// Drops the undo history: the trail, and the move journal, whose moves
    /// it returns if it is enabled. The graph's state is unchanged, and what
    /// lies below the new start of the trail is permanent, as in a fork:
    /// created edges, eliminations and the Δ of disconnected edges stay. The
    /// change feed starts a new history, so the history token changes, while
    /// the created edges keep their generations. Marks taken before are
    /// rejected. Emits [`EventKind::HistoryDropped`].
    ///
    /// # Panics
    ///
    /// Panics if the change feed has pending changes, which would be lost.
    pub(crate) fn drop_history(&mut self) -> Option<Vec<CostMove<C>>> {
        self.feed.drop_history();
        self.trail.drop_all();
        self.emit(EventKind::HistoryDropped {
            constant: self.constant.clone(),
        });
        self.journal.as_mut().map(std::mem::take)
    }

    /// Returns the changes to domains, edges and edge costs that the change
    /// feed has not delivered yet, oldest first. They include the writes of
    /// the caller since the feed last delivered, and leave out the writes
    /// that undo took back.
    pub(crate) fn pending_changes(&self) -> impl Iterator<Item = GraphChange> + '_ {
        self.feed.pending()
    }

    /// Marks every pending change as delivered, which drops them.
    pub(crate) fn mark_changes_delivered(&mut self) {
        self.feed.mark_delivered(self.trail.len());
    }

    /// Returns the token of the graph's history since its changes were last
    /// delivered, which changes whenever undo takes back a delivered change
    /// and whenever history is dropped.
    /// Equal tokens show that the graph went on from its state at the last
    /// delivery through changes that are delivered or pending.
    pub(crate) fn history(&self) -> HistoryToken {
        self.feed.history()
    }

    /// Returns the generation of `edge`, which tells it apart from every
    /// other edge that has held its index.
    pub(crate) fn edge_generation(&self, edge: GraphEdge) -> EdgeGeneration {
        match edge.0.checked_sub(self.merged.edges.len()) {
            Some(created) => self.feed.created_edge_generation(created),
            None => EdgeGeneration::SETUP,
        }
    }

    /// Undoes every change made since `mark`, latest first, which restores
    /// the graph exactly, including the order of its adjacency lists and
    /// every moved cost. Undoing emits no events and writes nothing to the
    /// change feed: it drops the pending changes it takes back, and if it
    /// takes back a delivered change, it changes the history token.
    ///
    /// # Panics
    ///
    /// Panics if `mark` is from dropped history, or later than the current
    /// point because the changes after it were already undone.
    pub(crate) fn undo_to(&mut self, mark: Mark) {
        self.check_mark(mark);
        self.feed.undo_to(mark.trail);
        if let Some(journal) = &mut self.journal {
            journal.truncate(mark.moves);
        }
        while self.trail.len() > mark.trail {
            self.undo_latest();
        }
    }

    /// Pops the latest change off the trail and undoes it. A cost move
    /// copies its saved values back into the storage that it changed.
    // Forced inline into `undo_to`, as `Trail::pop` is.
    #[inline(always)]
    fn undo_latest(&mut self) {
        match self.trail.pop().expect("the trail holds a change") {
            Change::OptionRemoved { node, option } => self.domains[node.0].insert(option),
            Change::EdgeDisconnected { edge, positions } => self.reconnect(edge, positions),
            Change::EdgeCreated => self.remove_created_edge(),
            Change::NodeEliminated => {
                let elimination = self.eliminations.pop().expect("each elimination is on the stack");
                self.eliminated.remove(elimination.node.0);
            }
            Change::EdgeMoved {
                edge,
                side,
                option,
                delta,
                unary,
            } => {
                let delta_index = self.delta_index(edge, side, option);
                let unary_index = self.unary_index(self.endpoint(edge, side), option);
                self.deltas[delta_index].clone_from(self.trail.value(delta));
                self.unary[unary_index].clone_from(self.trail.value(unary));
            }
            Change::UnaryProjected {
                node,
                projected,
                constant,
            } => {
                self.projected[node.0].clone_from(self.trail.value(projected));
                self.constant.clone_from(self.trail.value(constant));
            }
            Change::Refiled { node, previous } => self.buckets.file(node, previous),
        }
    }

    /// Checks that `mark` is a point of the trail's current history.
    fn check_mark(&self, mark: Mark) {
        assert_eq!(mark.epoch, self.trail.epoch(), "mark is from history that was dropped");
        assert!(mark.trail <= self.trail.len(), "mark is later than the trail");
    }

    /// Moves `amount` between `edge` and the unary cost of `option` at its
    /// `side` endpoint: [`project_edge`](Self::project_edge) and
    /// [`extend_edge`](Self::extend_edge).
    fn move_edge_cost(&mut self, edge: GraphEdge, side: Side, option: usize, direction: Direction, amount: C) {
        assert_movable(&amount);
        if amount == C::ZERO {
            return;
        }
        debug_assert!(self.is_live(edge), "cost moved on a disconnected edge");
        let node = self.endpoint(edge, side);
        let delta_index = self.delta_index(edge, side, option);
        let unary_index = self.unary_index(node, option);
        let position = self.trail.len();
        // The values before the move go on the trail, which undoes the move
        // below if its results are out of range.
        let was_infinite = (
            self.deltas[delta_index].is_infinite(),
            self.unary[unary_index].is_infinite(),
        );
        self.trail.push(Change::EdgeMoved {
            edge,
            side,
            option,
            delta: &self.deltas[delta_index],
            unary: &self.unary[unary_index],
        });
        let (delta, unary) = (&mut self.deltas[delta_index], &mut self.unary[unary_index]);
        match direction {
            Direction::Project => {
                delta.plus_assign(&amount);
                unary.plus_assign(&amount);
            }
            Direction::Extend => {
                delta.minus_assign(&amount);
                unary.minus_assign(&amount);
            }
        }
        // The builder bounds every assignment's cost, but repeated moves can
        // still push Δ, and the unary costs that hold it, to the end of the
        // range, where a saturated value would silently change costs.
        if !(stays_in_range(was_infinite.0, delta) && stays_in_range(was_infinite.1, unary)) {
            self.undo_latest();
            panic!("moving {amount:?} would take a cost to the end of its range");
        }
        if let Some(fault) = RangeFault::of_either(delta, unary) {
            self.reject_latest_move(fault);
            return;
        }
        self.feed.record(position, direction.graph_change(edge, side, option));
        // A projection raises a unary cost, which the node's bucket must hold.
        if direction == Direction::Project && self.domains[node.0].contains(option) {
            self.scratch.clone_from(&self.unary[unary_index]);
            self.scratch.minus_assign(&self.projected[node.0]);
            let bucket = self.buckets.bucket_holding(&self.scratch);
            if bucket > self.buckets.bucket(node) {
                self.file(node, bucket);
            }
        }
        self.record_move(direction.cost_move(edge, side, option, amount));
    }

    /// Records the fault of the first of `costs` that lies beyond the
    /// [working range](self#working-range), unless the graph holds a fault
    /// already.
    fn record_range_fault(&mut self, costs: &[C]) {
        if let Some(fault) = costs.iter().find_map(RangeFault::of) {
            self.range_fault.get_or_insert(fault);
        }
    }

    /// Undoes the latest change, a cost move whose result lies beyond the
    /// working range as `fault` says, and records the fault unless the graph
    /// holds one already.
    #[cold]
    fn reject_latest_move(&mut self, fault: RangeFault) {
        self.undo_latest();
        self.range_fault.get_or_insert(fault);
    }

    /// Lists `cost_move` in the move journal, if it is enabled, and emits it.
    fn record_move(&mut self, cost_move: CostMove<C>) {
        if let Some(journal) = &mut self.journal {
            journal.push(cost_move.clone());
        }
        self.emit(EventKind::CostMoved(cost_move));
    }

    /// Moves `node` into `bucket` on the trail.
    fn file(&mut self, node: NodeId, bucket: usize) {
        let previous = self.buckets.bucket(node);
        if bucket != previous {
            self.buckets.file(node, bucket);
            self.trail.push(Change::Refiled { node, previous });
        }
    }

    /// Returns the endpoints, sources and normalised matrix of `edge`, from
    /// the setup edges or the created ones.
    #[inline]
    fn view(&self, edge: GraphEdge) -> EdgeView<'_, C> {
        self.tables().view(edge)
    }

    /// Returns the edge tables, borrowed apart from the other fields.
    fn tables(&self) -> EdgeTables<'_, C> {
        EdgeTables {
            instance: self.instance,
            merged: &self.merged,
            created: &self.created,
        }
    }

    fn emit(&mut self, kind: EventKind<'_, C>) {
        self.observer.observe(Event {
            worker: self.worker,
            is_recomputation: self.is_recomputing,
            kind,
        });
    }

    /// Swap-removes the entry at `position` from the list of `node`, and
    /// points the slot of the entry moved into its place at that position.
    fn remove_entry(&mut self, node: NodeId, position: usize) {
        let list = &mut self.adjacency[node.0];
        list.swap_remove(position);
        if let Some(&moved) = list.get(position) {
            self.set_slot(moved, position);
        }
    }

    /// Reverses [`disconnect`](Self::disconnect): puts each entry of `edge`
    /// back at its position and returns the entry that took its place to the
    /// end of the list.
    fn reconnect(&mut self, edge: GraphEdge, positions: [usize; 2]) {
        let (first, second) = self.endpoints(edge);
        for (node, entry) in entries(first, second, edge) {
            let position = positions[entry.side.index()];
            let list = &mut self.adjacency[node.0];
            list.push(entry);
            let last = list.len() - 1;
            if position != last {
                list.swap(position, last);
                let moved = list[last];
                self.set_slot(moved, last);
            }
        }
        self.slots[edge.0] = Some(positions);
    }

    /// Reverses [`create_edge`](Self::create_edge) for the latest created
    /// edge, releasing its matrix. Every later change is already undone, so
    /// the edge is live, its entries are again last in both lists, and its Δ
    /// is zero again.
    fn remove_created_edge(&mut self) {
        let edge = GraphEdge(self.edge_count() - 1);
        let created = self.created.pop().expect("each created edge is in the arena");
        self.feed.remove_created_edge();
        let (first, second) = created.endpoints();
        for node in [first, second] {
            let entry = self.adjacency[node.0].pop();
            debug_assert_eq!(entry.map(|entry| entry.edge), Some(edge), "a created edge is last");
        }
        self.slots.pop();
        let span = self.delta_spans.pop().expect("each edge has Δ");
        debug_assert!(
            self.deltas[span.first..].iter().all(|delta| *delta == C::ZERO),
            "a created edge has no moved cost"
        );
        self.deltas.truncate(span.first);
    }

    /// Records that `entry` sits at `position` in its node's list.
    fn set_slot(&mut self, entry: Adjacent, position: usize) {
        let positions = self.slots[entry.edge.0]
            .as_mut()
            .expect("adjacency lists hold only live edges");
        positions[entry.side.index()] = position;
    }
}

impl<C, Obs> WorkingGraph<'_, C, Obs> {
    /// Returns Δ of `edge` at its `side` endpoint, one entry per option.
    fn delta(&self, edge: GraphEdge, side: Side) -> &[C] {
        &self.deltas[self.delta_spans[edge.0].side(side)]
    }

    /// Returns where Δ of `edge` at its `side` endpoint for `option` lies in
    /// `deltas`.
    fn delta_index(&self, edge: GraphEdge, side: Side, option: usize) -> usize {
        self.delta_spans[edge.0].side(side).start + option
    }

    /// Returns where the unary entry of `option` at `node` lies in `unary`.
    fn unary_index(&self, node: NodeId, option: usize) -> usize {
        self.unary_starts[node.0] + option
    }
}

impl<Obs> WorkingGraph<'_, i64, Obs> {
    /// Returns the Δ-certificate of c₀ over the live options: Δ of every
    /// setup edge, connected or not, the amount moved from each node into c₀,
    /// and the domains.
    ///
    /// It proves c₀ when every reparametrised cost over the live options is
    /// non-negative, which the propagators keep. Returns `None` once a
    /// reduction has created an edge, because a created matrix adds cost to
    /// every assignment and so is not a reparametrisation of the instance.
    pub(crate) fn certificate(&self) -> Option<Certificate> {
        if !self.created.is_empty() {
            return None;
        }
        let edges = zip(&self.merged.edges, (0..).map(GraphEdge))
            .map(|(merged, edge)| CertifiedEdge {
                first: merged.first,
                second: merged.second,
                deltas: [Side::First, Side::Second].map(|side| self.delta(edge, side).to_vec()),
            })
            .collect();
        Some(Certificate {
            bound: self.constant,
            scale: NonZeroU32::MIN,
            domains: self.domains.clone(),
            projected: self.projected.clone(),
            edges,
            cliques: Vec::new(),
        })
    }
}

/// Appends the adjacency entries of `edge`, which joins `first` and
/// `second`, to the lists of its endpoints, and returns their positions.
fn push_entries(adjacency: &mut [Vec<Adjacent>], first: NodeId, second: NodeId, edge: GraphEdge) -> [usize; 2] {
    entries(first, second, edge).map(|(node, entry)| {
        let list = &mut adjacency[node.0];
        list.push(entry);
        list.len() - 1
    })
}

/// Returns each endpoint of `edge`, which joins `first` and `second`, with
/// its adjacency entry, the first endpoint first.
fn entries(first: NodeId, second: NodeId, edge: GraphEdge) -> [(NodeId, Adjacent); 2] {
    let at = |node, neighbour, side| (node, Adjacent { neighbour, edge, side });
    [at(first, second, Side::First), at(second, first, Side::Second)]
}

/// Where the Δ entries of one edge lie in the flat Δ array: those at its
/// first endpoint from `first`, then those at its second from `second` up to
/// `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DeltaSpan {
    first: usize,
    second: usize,
    end: usize,
}

impl DeltaSpan {
    /// Returns where the entries at the `side` endpoint lie.
    fn side(self, side: Side) -> Range<usize> {
        match side {
            Side::First => self.first..self.second,
            Side::Second => self.second..self.end,
        }
    }
}

/// Returns the flat Δ array of `edges` before any cost move, with where each
/// edge's entries lie.
///
/// The Δ array gets its exact capacity: growing it by doubling placed it worse
/// in memory and measurably slowed propagation on the regalloc generator.
fn zero_deltas<C: Cost, M>(instance: &Instance<C>, edges: &[EdgeRecord<M>]) -> (Vec<C>, Vec<DeltaSpan>) {
    let count = edges
        .iter()
        .map(|edge| instance.domain_size(edge.first) + instance.domain_size(edge.second))
        .sum();
    let mut deltas = Vec::with_capacity(count);
    let spans = edges
        .iter()
        .map(|edge| push_zero_deltas(&mut deltas, instance, edge.first, edge.second))
        .collect();
    (deltas, spans)
}

/// Returns the normalised unary costs of every node of `instance` in one
/// array, with where each node's entries start followed by the array's
/// length.
fn flat_unary_costs<C: Cost>(instance: &Instance<C>) -> (Vec<C>, Vec<usize>) {
    let nodes = || (0..instance.node_count()).map(NodeId);
    let mut costs = Vec::with_capacity(nodes().map(|node| instance.domain_size(node)).sum());
    let mut starts = Vec::with_capacity(instance.node_count() + 1);
    starts.push(0);
    for node in nodes() {
        costs.extend_from_slice(instance.vector(instance.node(node).costs()));
        starts.push(costs.len());
    }
    (costs, starts)
}

/// Appends Δ of an edge joining `first` and `second` before any cost move to
/// `deltas`, and returns where it lies.
fn push_zero_deltas<C: Cost>(deltas: &mut Vec<C>, instance: &Instance<C>, first: NodeId, second: NodeId) -> DeltaSpan {
    let start = deltas.len();
    let second_start = start + instance.domain_size(first);
    let end = second_start + instance.domain_size(second);
    deltas.resize(end, C::ZERO);
    DeltaSpan {
        first: start,
        second: second_start,
        end,
    }
}

/// Returns whether a cost that is `after` a move, and was infinite before it
/// exactly when `was_infinite`, has not saturated: ∞ stays ∞, and a finite
/// cost reaches neither ∞ nor the lowest finite cost.
fn stays_in_range<C: Cost>(was_infinite: bool, after: &C) -> bool {
    was_infinite || !(after.is_infinite() || after.is_lowest())
}

/// Checks that `amount` can be moved: cost moves are finite and their
/// direction is in the operation, so amounts are never negative.
fn assert_movable<C: Cost>(amount: &C) {
    assert!(
        !amount.is_infinite() && *amount >= C::ZERO,
        "a moved amount must be finite and non-negative"
    );
}

/// Which way an edge cost move goes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Direction {
    /// From the edge into the unary cost.
    Project,
    /// From the unary cost into the edge.
    Extend,
}

impl Direction {
    fn graph_change(self, edge: GraphEdge, side: Side, option: usize) -> GraphChange {
        match self {
            Direction::Project => GraphChange::EdgeProjected { edge, side, option },
            Direction::Extend => GraphChange::EdgeExtended { edge, side, option },
        }
    }

    fn cost_move<C>(self, edge: GraphEdge, side: Side, option: usize, amount: C) -> CostMove<C> {
        match self {
            Direction::Project => CostMove::EdgeProjected {
                edge,
                side,
                option,
                amount,
            },
            Direction::Extend => CostMove::EdgeExtended {
                edge,
                side,
                option,
                amount,
            },
        }
    }
}

/// The edges of the working graph built at setup and the matrices that
/// merging created. Built once and shared by every clone.
#[derive(Debug, PartialEq)]
struct MergedEdges<C> {
    /// Indexed by [`GraphEdge`].
    edges: Vec<EdgeRecord<MatrixRef>>,
    /// The summed matrices of edges with more than one source.
    sums: Vec<OwnedMatrix<C>>,
}

/// An edge that a reduction created: its record, which owns its matrix, and
/// its origin. Immutable, and shared by every graph and explanation that
/// holds it, so it lives as long as the longest of them.
#[derive(Debug, PartialEq)]
pub(crate) struct CreatedEdge<C> {
    edge: EdgeRecord<OwnedMatrix<C>>,
    origin: Origin,
}

impl<C> CreatedEdge<C> {
    /// Returns the first and the second endpoint.
    pub(crate) fn endpoints(&self) -> (NodeId, NodeId) {
        (self.edge.first, self.edge.second)
    }

    /// Returns the normalised matrix, whose rows are options of the first
    /// endpoint.
    #[cfg(any(test, feature = "proof"))]
    pub(crate) fn matrix(&self) -> &Matrix<C> {
        &self.edge.matrix.matrix
    }

    #[cfg(test)]
    pub(crate) fn origin(&self) -> &Origin {
        &self.origin
    }
}

/// Where a created edge came from.
///
/// The edge's matrix stores ∞ at every option of an endpoint that was dead
/// when it was derived, so the edge rests on every removal before
/// `derived_at`.
#[derive(Debug, Clone)]
pub(crate) struct Origin {
    /// The node whose elimination the edge replaced.
    pub(crate) node: NodeId,
    /// The live options of that node when the edge was derived, which are
    /// those it was eliminated with.
    pub(crate) domain: Bitset,
    /// The id of the first removal after the edge was derived.
    #[allow(
        dead_code,
        reason = "conflict-analysis readiness (brief; state-restoration.md §5.6): \
                  a reason across a created edge names the inference it rests on; \
                  only tests read it until learning lands"
    )]
    pub(crate) derived_at: InferenceId,
}

/// Compares what the edge was derived from, not when: `derived_at` depends
/// on the history, which graph equality ignores.
impl PartialEq for Origin {
    fn eq(&self, other: &Self) -> bool {
        self.node == other.node && self.domain == other.domain
    }
}

/// The edge tables of a graph, borrowed apart from its other fields, so that
/// a removal's evidence can be read from them while the observer is borrowed
/// mutably.
struct EdgeTables<'g, C> {
    instance: &'g Instance<C>,
    merged: &'g MergedEdges<C>,
    created: &'g [Arc<CreatedEdge<C>>],
}

impl<C> Clone for EdgeTables<'_, C> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<C> Copy for EdgeTables<'_, C> {}

impl<'g, C: Cost> EdgeTables<'g, C> {
    /// Returns the first and the second endpoint of `edge`, without looking
    /// up its matrix.
    #[inline]
    fn endpoints(self, edge: GraphEdge) -> (NodeId, NodeId) {
        match self.created_index(edge) {
            Some(created) => self.created[created].endpoints(),
            None => {
                let record = &self.merged.edges[edge.0];
                (record.first, record.second)
            }
        }
    }

    /// Returns the endpoints, sources and normalised matrix of `edge`, from
    /// the setup edges or the created ones.
    #[inline]
    fn view(self, edge: GraphEdge) -> EdgeView<'g, C> {
        if let Some(created) = self.created_index(edge) {
            let record = &self.created[created].edge;
            return EdgeView {
                first: record.first,
                second: record.second,
                sources: &record.sources,
                matrix: &record.matrix.matrix,
                metadata: &record.matrix.metadata,
            };
        }
        let record = &self.merged.edges[edge.0];
        let (matrix, metadata) = match record.matrix {
            MatrixRef::Instance(id) => (self.instance.matrix(id), self.instance.metadata(id)),
            MatrixRef::Merged(index) => {
                let sum = &self.merged.sums[index];
                (&sum.matrix, &sum.metadata)
            }
        };
        EdgeView {
            first: record.first,
            second: record.second,
            sources: &record.sources,
            matrix,
            metadata,
        }
    }

    /// Returns the explanation of removing `option` of `node` for `reason`,
    /// with its evidence borrowed from the tables.
    fn explanation(self, node: NodeId, option: usize, reason: Reason<C>) -> Explanation<'g, C> {
        match reason {
            Reason::InfiniteUnary => Explanation::InfiniteUnary,
            Reason::InfiniteSupport { edge } => Explanation::InfiniteSupport(self.support(node, option, edge)),
            Reason::Bound { top } => Explanation::Bound { top },
            Reason::Decision { id } => Explanation::Decision { id },
            Reason::Assumption { id } => Explanation::Assumption { id },
            Reason::Dominance { witness, top } => Explanation::Dominance { witness, top },
            Reason::CliqueBound { top } => Explanation::CliqueBound { top },
            Reason::Substitution { target } => Explanation::Substitution { target },
            Reason::Shared { guard } => Explanation::Shared { guard },
        }
    }

    /// Returns why `option` of `node` has no support across `edge`: the
    /// other endpoint, lasting evidence of the edge, and the ∞ row or column
    /// of the option.
    fn support(self, node: NodeId, option: usize, edge: GraphEdge) -> Support<'g, C> {
        let view = self.view(edge);
        debug_assert!(
            node == view.first || node == view.second,
            "a support's node is an endpoint"
        );
        let (partner, infinite) = if node == view.first {
            (view.second, &view.metadata.row_infinities[option])
        } else {
            (view.first, &view.metadata.col_infinities[option])
        };
        let evidence = match self.created_index(edge) {
            Some(created) => EdgeEvidence::Created(Cow::Borrowed(&self.created[created])),
            None => EdgeEvidence::Setup(edge),
        };
        Support {
            partner,
            edge: evidence,
            infinite: Cow::Borrowed(infinite),
        }
    }

    /// Returns the position of `edge` among the created edges, or `None` for
    /// a setup edge.
    fn created_index(self, edge: GraphEdge) -> Option<usize> {
        edge.0.checked_sub(self.merged.edges.len())
    }
}

/// An edge's endpoints, its matrix and the instance edges whose costs it
/// carries, in id order.
#[derive(Debug, PartialEq)]
struct EdgeRecord<M> {
    first: NodeId,
    second: NodeId,
    matrix: M,
    sources: Vec<EdgeId>,
}

/// An edge's endpoints, sources and normalised matrix, wherever it is stored.
struct EdgeView<'g, C> {
    first: NodeId,
    second: NodeId,
    sources: &'g [EdgeId],
    matrix: &'g Matrix<C>,
    metadata: &'g MatrixMetadata,
}

/// Where an edge's normalised matrix lives.
#[derive(Debug, Clone, Copy, PartialEq)]
enum MatrixRef {
    /// The instance's matrix of the edge's only source.
    Instance(MatrixId),
    /// An index into [`MergedEdges::sums`].
    Merged(usize),
}

#[derive(Debug, PartialEq)]
struct OwnedMatrix<C> {
    matrix: Matrix<C>,
    metadata: MatrixMetadata,
}

/// Groups the instance's edges by node pair, and sums the normalised matrices
/// of each group with more than one edge.
fn merge_parallel_edges<C: Cost>(instance: &Instance<C>) -> MergedEdges<C> {
    let mut sums = Vec::new();
    let edges = group_parallel_edges(instance)
        .into_iter()
        .map(|sources| {
            let edge = instance.edge(sources[0]);
            let matrix = if let [only] = sources[..] {
                MatrixRef::Instance(instance.edge(only).matrix)
            } else {
                let matrix = sum_of_matrices(instance, &sources);
                let metadata = MatrixMetadata::of(&matrix);
                sums.push(OwnedMatrix { matrix, metadata });
                MatrixRef::Merged(sums.len() - 1)
            };
            EdgeRecord {
                first: edge.first,
                second: edge.second,
                matrix,
                sources,
            }
        })
        .collect();
    MergedEdges { edges, sums }
}

/// Returns the edges of each node pair, ordered by the pair's first edge.
fn group_parallel_edges<C: Cost>(instance: &Instance<C>) -> Vec<Vec<EdgeId>> {
    let mut groups: Vec<Vec<EdgeId>> = Vec::new();
    // A BTreeMap keeps solver setup free of hash order.
    let mut group_of_pair = BTreeMap::new();
    for (index, edge) in instance.edges().iter().enumerate() {
        let group = *group_of_pair.entry((edge.first, edge.second)).or_insert_with(|| {
            groups.push(Vec::new());
            groups.len() - 1
        });
        groups[group].push(EdgeId(index));
    }
    groups
}

/// Adds the normalised matrices of `sources`, which share their endpoints.
///
/// The builder bounds every sum of finite costs, so only an ∞ entry makes an
/// entry of the sum ∞.
fn sum_of_matrices<C: Cost>(instance: &Instance<C>, sources: &[EdgeId]) -> Matrix<C> {
    let mut matrices = sources.iter().map(|&id| instance.matrix(instance.edge(id).matrix));
    let first = matrices.next().expect("a merged edge has sources");
    let mut costs = first.costs().to_vec();
    for matrix in matrices {
        for (sum, cost) in zip(&mut costs, matrix.costs()) {
            sum.plus_assign(cost);
        }
    }
    Matrix::new(first.rows(), first.cols(), costs)
}

/// The reparametrised unary costs of one node's options.
#[derive(Debug)]
pub(crate) struct UnaryCosts<'g, C> {
    /// The unary cost of each option before the node's projected amount.
    raw: &'g [C],
    projected: C,
}

impl<C: Cost> UnaryCosts<'_, C> {
    /// Returns c̃ of `option`, as [`WorkingGraph::unary_cost`] computes it.
    #[inline]
    pub(crate) fn cost(&self, option: usize) -> C {
        self.raw[option].clone().minus(self.projected.clone())
    }
}

/// The least and the largest reparametrised unary cost over the live options
/// of a node, from [`WorkingGraph::unary_cost_range`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct UnaryCostRange<C> {
    /// The least cost, or ∞ if the node has no live option.
    pub(crate) least: C,
    /// The largest cost, or zero if none is above zero.
    pub(crate) largest: C,
}

/// Returns the highest of `costs`, or zero if there are none or all are
/// negative.
fn highest<C: Cost>(costs: impl Iterator<Item = C>) -> C {
    costs.fold(C::ZERO, |highest, cost| if cost > highest { cost } else { highest })
}

fn full_domain(size: usize) -> Bitset {
    let mut domain = Bitset::new(size);
    for option in 0..size {
        domain.insert(option);
    }
    domain
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::panic::{AssertUnwindSafe, catch_unwind};

    use campion_core::Lex;
    use campion_testkit::property_config;
    use proptest::prelude::*;
    use proptest::sample::Index;
    use proptest::test_runner::TestCaseError;

    use super::*;
    use crate::model::Assignment;

    const INF: i64 = i64::MAX;
    const MAX_OPTIONS: usize = 4;

    /// A cost type the tests build instances of from drawn i64 costs.
    trait TestCost: Cost + Copy {
        /// The sum of an assignment's cost terms, as the checks compare it.
        type Sum: PartialEq + std::fmt::Debug;

        /// Converts a draw, where `INF` stands for ∞.
        fn from_draw(draw: i64) -> Self;

        /// Converts a drawn amount of a cost move, which is not negative.
        fn amount_from_draw(draw: i64) -> Self {
            Self::from_draw(draw)
        }

        /// Returns the sum of `terms`, exactly where the cost type is exact.
        fn sum(terms: &[Self]) -> Self::Sum;
    }

    impl TestCost for i64 {
        type Sum = i64;

        fn from_draw(draw: i64) -> Self {
            draw
        }

        fn sum(terms: &[Self]) -> i64 {
            terms.iter().fold(0, |sum, &term| sum.plus(term))
        }
    }

    /// Dyadic costs, whose sums are exact, so f64 costs compare exactly.
    impl TestCost for f64 {
        type Sum = f64;

        fn from_draw(draw: i64) -> Self {
            if draw == INF { f64::INFINITY } else { draw as f64 / 8.0 }
        }

        fn sum(terms: &[Self]) -> f64 {
            terms.iter().fold(0.0, |sum, &term| sum.plus(term))
        }
    }

    /// Costs whose trailing components have opposite signs, within the
    /// builder's bound for up to 11 tables, and amounts whose trailing
    /// components are a large part of the working range W = 2⁵⁹, so that two
    /// moves on one entry can cross it, some with a leading component of 0.
    impl TestCost for Lex<3> {
        /// Each component summed in i128, or `None` for ∞: a widened
        /// oracle, which no sum of terms can overflow.
        type Sum = Option<[i128; 3]>;

        fn from_draw(draw: i64) -> Self {
            if draw == INF {
                Lex::INFINITY
            } else {
                Lex::new([draw, draw << 40, -(draw << 40)])
            }
        }

        fn amount_from_draw(draw: i64) -> Self {
            Lex::new([draw % 2, draw << 56, -(draw << 55)])
        }

        fn sum(terms: &[Self]) -> Option<[i128; 3]> {
            terms.iter().try_fold([0; 3], |sum, term| {
                let components = term.to_array();
                (!term.is_infinite()).then(|| std::array::from_fn(|k| sum[k] + i128::from(components[k])))
            })
        }
    }

    /// An edge to add: two node indices, possibly equal or in either order,
    /// and enough costs for the largest matrix.
    type EdgeSpec = (usize, usize, Vec<i64>);

    fn cost() -> impl Strategy<Value = i64> {
        prop_oneof![9 => -5..=5_i64, 1 => Just(INF)]
    }

    /// Instances with unary costs and with parallel edges given in both
    /// endpoint orders.
    fn instances<C: TestCost>() -> impl Strategy<Value = Instance<C>> {
        (1..=5_usize)
            .prop_flat_map(|nodes| {
                let unary = prop::collection::vec(1..=MAX_OPTIONS, nodes).prop_flat_map(|sizes| {
                    sizes
                        .into_iter()
                        .map(|size| prop::collection::vec(cost(), size))
                        .collect::<Vec<_>>()
                });
                let edge = (
                    0..nodes,
                    0..nodes,
                    prop::collection::vec(cost(), MAX_OPTIONS * MAX_OPTIONS),
                );
                (unary, prop::collection::vec(edge, 0..=8))
            })
            .prop_map(|(unary, edges)| build(&unary, &edges))
    }

    /// Builds an instance with one node per vector of unary costs, skipping
    /// edges from a node to itself.
    fn build<C: TestCost>(unary: &[Vec<i64>], edges: &[EdgeSpec]) -> Instance<C> {
        let convert = |draws: &[i64]| draws.iter().map(|&draw| C::from_draw(draw)).collect::<Vec<C>>();
        let mut builder = Instance::builder();
        let nodes: Vec<NodeId> = unary
            .iter()
            .map(|costs| builder.add_node(convert(costs)).unwrap())
            .collect();
        for (from, to, costs) in edges.iter().filter(|(from, to, _)| from != to) {
            let (rows, cols) = (unary[*from].len(), unary[*to].len());
            let matrix = builder.add_matrix(rows, cols, convert(&costs[..rows * cols])).unwrap();
            builder.add_edge(nodes[*from], nodes[*to], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    fn graph_edges<C: Cost + Copy>(graph: &WorkingGraph<'_, C>) -> impl Iterator<Item = GraphEdge> {
        (0..graph.edge_count()).map(GraphEdge)
    }

    fn assignments<C: Cost + Copy>(instance: &Instance<C>) -> Vec<Assignment> {
        let mut assignments = vec![vec![]];
        for index in 0..instance.node_count() {
            let options = 0..instance.domain_size(NodeId::new(index));
            assignments = assignments
                .iter()
                .flat_map(|prefix: &Assignment| options.clone().map(|option| [prefix.as_slice(), &[option]].concat()))
                .collect();
        }
        assignments
    }

    /// The sum over the instance's normalised edge matrices.
    fn instance_edge_cost<C: Cost + Copy>(instance: &Instance<C>, assignment: &[usize]) -> C {
        instance.edges().iter().fold(C::ZERO, |sum, edge| {
            let cost = instance
                .matrix(edge.matrix())
                .cost(assignment[edge.first().index()], assignment[edge.second().index()]);
            sum.plus(cost)
        })
    }

    /// The terms of the instance's normalised unary costs and edge matrices.
    fn normalised_terms<C: Cost + Copy>(instance: &Instance<C>, assignment: &[usize]) -> Vec<C> {
        let unary = (0..instance.node_count()).map(|index| {
            let costs = instance.vector(instance.node(NodeId::new(index)).costs());
            costs[assignment[index]]
        });
        let edges = instance.edges().iter().map(|edge| {
            instance
                .matrix(edge.matrix())
                .cost(assignment[edge.first().index()], assignment[edge.second().index()])
        });
        unary.chain(edges).collect()
    }

    fn graph_edge_cost(graph: &WorkingGraph<'_, i64>, assignment: &[usize]) -> i64 {
        graph_edges(graph).fold(0, |sum, edge| {
            let (first, second) = graph.endpoints(edge);
            let cost = graph
                .matrix::<AtFirst>(edge)
                .cost(assignment[first.index()], assignment[second.index()]);
            sum.plus(cost)
        })
    }

    /// The terms c₀, the reparametrised unary costs and the reparametrised
    /// matrices of every edge, connected or not.
    fn reparametrised_terms<C: Cost + Copy>(graph: &WorkingGraph<'_, C>, assignment: &[usize]) -> Vec<C> {
        let unary = (0..graph.node_count()).map(|index| graph.unary_cost(NodeId::new(index), assignment[index]));
        let edges = graph_edges(graph).map(|edge| {
            let (first, second) = graph.endpoints(edge);
            graph
                .reparametrised::<AtFirst>(edge)
                .cost(assignment[first.index()], assignment[second.index()])
        });
        std::iter::once(graph.constant()).chain(unary).chain(edges).collect()
    }

    /// Returns each created edge of `graph` with the matrix it was created
    /// with, given those matrices oldest first.
    fn created_edges<'m, C: Cost + Copy>(
        graph: &WorkingGraph<'_, C>,
        created: &'m [Matrix<C>],
    ) -> impl Iterator<Item = (GraphEdge, &'m Matrix<C>)> {
        let setup = graph.edge_count() - created.len();
        created
            .iter()
            .enumerate()
            .map(move |(index, matrix)| (GraphEdge(setup + index), matrix))
    }

    /// Checks that every assignment within the domains costs what the
    /// instance's normalised tables and the `created` matrices, oldest first,
    /// say, and that both endpoints read the same reparametrised matrices,
    /// by entry and by line. Each cost is a sum of terms, which
    /// [`TestCost::sum`] adds up.
    fn assert_costs_kept<C: TestCost>(
        graph: &WorkingGraph<'_, C>,
        assignments: &[Assignment],
        created: &[Matrix<C>],
    ) -> Result<(), TestCaseError> {
        let instance = graph.instance();
        let within_domains = |assignment: &&Assignment| {
            assignment
                .iter()
                .enumerate()
                .all(|(index, &option)| graph.domain(NodeId::new(index)).contains(option))
        };
        for assignment in assignments.iter().filter(within_domains) {
            let mut expected = normalised_terms(instance, assignment);
            expected.extend(created_edges(graph, created).map(|(edge, matrix)| {
                let (first, second) = graph.endpoints(edge);
                matrix.cost(assignment[first.index()], assignment[second.index()])
            }));
            let kept = reparametrised_terms(graph, assignment);
            prop_assert_eq!(C::sum(&kept), C::sum(&expected), "at {:?}", assignment);
        }
        for edge in graph_edges(graph) {
            let (first, second) = graph.endpoints(edge);
            let (at_first, at_second) = (
                graph.reparametrised::<AtFirst>(edge),
                graph.reparametrised::<AtSecond>(edge),
            );
            for row in 0..instance.domain_size(first) {
                for col in 0..instance.domain_size(second) {
                    let cost = at_first.cost(row, col);
                    prop_assert_eq!(at_second.cost(col, row), cost);
                    prop_assert_eq!(at_first.line(row).cost(col), cost);
                    prop_assert_eq!(at_second.line(col).cost(row), cost);
                }
            }
        }
        Ok(())
    }

    /// Checks the adjacency lists and oriented matrices against a
    /// recomputation from the live edges, the instance and the `created`
    /// matrices, oldest first.
    fn assert_adjacency_matches<C: Cost + Copy>(graph: &WorkingGraph<'_, C>, created: &[Matrix<C>]) {
        let mut expected = vec![Vec::new(); graph.node_count()];
        for edge in graph_edges(graph).filter(|&edge| graph.is_live(edge)) {
            let (first, second) = graph.endpoints(edge);
            expected[first.index()].push(Adjacent {
                neighbour: second,
                edge,
                side: Side::First,
            });
            expected[second.index()].push(Adjacent {
                neighbour: first,
                edge,
                side: Side::Second,
            });
        }
        for (index, expected) in expected.iter().enumerate() {
            let node = NodeId::new(index);
            let mut actual = graph.adjacent(node).to_vec();
            actual.sort_by_key(|entry| entry.edge);
            assert_eq!(&actual, expected, "adjacency of {node:?}");
            assert_eq!(graph.degree(node), expected.len());
            for &entry in expected {
                match entry.side {
                    Side::First => assert_oriented_matrix::<_, AtFirst>(graph, created, node, entry),
                    Side::Second => assert_oriented_matrix::<_, AtSecond>(graph, created, node, entry),
                }
            }
        }
    }

    /// Checks every entry of the matrix of `entry` read from `node` against
    /// the sum of its sources, or the matrix it was created with, oriented by
    /// which endpoint `node` is.
    fn assert_oriented_matrix<C: Cost + Copy, O: Orientation>(
        graph: &WorkingGraph<'_, C>,
        created: &[Matrix<C>],
        node: NodeId,
        entry: Adjacent,
    ) {
        let instance = graph.instance();
        let matrix = graph.matrix::<O>(entry.edge);
        let created_matrix =
            created_edges(graph, created).find_map(|(edge, matrix)| (edge == entry.edge).then_some(matrix));
        for own in 0..instance.domain_size(node) {
            for other in 0..instance.domain_size(entry.neighbour) {
                let (row, col) = match O::SIDE {
                    Side::First => (own, other),
                    Side::Second => (other, own),
                };
                let expected = match created_matrix {
                    Some(created) => created.cost(row, col),
                    None => graph.sources(entry.edge).iter().fold(C::ZERO, |sum, &source| {
                        let edge = instance.edge(source);
                        let table = instance.matrix(edge.matrix());
                        let cost = if edge.first() == node {
                            table.cost(own, other)
                        } else {
                            table.cost(other, own)
                        };
                        sum.plus(cost)
                    }),
                };
                assert_eq!(matrix.cost(own, other), expected);
                assert_eq!(matrix.infinities(own).contains(other), expected.is_infinite());
            }
        }
    }

    #[derive(Debug, Clone)]
    enum Step {
        ProjectEdge(EdgeMoveStep),
        ExtendEdge(EdgeMoveStep),
        ProjectUnary {
            node: usize,
            amount: i64,
        },
        RemoveOption {
            node: usize,
            option: usize,
        },
        Refile {
            node: usize,
        },
        /// Disconnects the live edge at this index among the live edges.
        Disconnect(Index),
        /// Joins two nodes that no live edge joins by an edge with a matrix
        /// from enough costs for the largest matrix.
        CreateEdge {
            first: usize,
            second: usize,
            costs: Vec<i64>,
        },
        Mark,
        Undo,
        /// Marks the pending changes delivered, as the engine does.
        Deliver,
        /// Delivers the pending changes and drops the history.
        DropHistory,
    }

    /// A cost move on the live edge at `edge` among the live edges.
    #[derive(Debug, Clone)]
    struct EdgeMoveStep {
        edge: Index,
        side: Side,
        option: usize,
        amount: i64,
    }

    fn steps() -> impl Strategy<Value = Vec<Step>> {
        let amount = || 0..=6_i64;
        let edge_move = || {
            let side = prop_oneof![Just(Side::First), Just(Side::Second)];
            (any::<Index>(), side, 0..MAX_OPTIONS, amount()).prop_map(|(edge, side, option, amount)| EdgeMoveStep {
                edge,
                side,
                option,
                amount,
            })
        };
        let step = prop_oneof![
            3 => edge_move().prop_map(Step::ProjectEdge),
            3 => edge_move().prop_map(Step::ExtendEdge),
            2 => (0..5_usize, amount()).prop_map(|(node, amount)| Step::ProjectUnary { node, amount }),
            3 => (0..5_usize, 0..MAX_OPTIONS).prop_map(|(node, option)| Step::RemoveOption { node, option }),
            1 => (0..5_usize).prop_map(|node| Step::Refile { node }),
            2 => any::<Index>().prop_map(Step::Disconnect),
            2 => (0..5_usize, 0..5_usize, prop::collection::vec(cost(), MAX_OPTIONS * MAX_OPTIONS))
                .prop_map(|(first, second, costs)| Step::CreateEdge { first, second, costs }),
            2 => Just(Step::Mark),
            2 => Just(Step::Undo),
            1 => Just(Step::Deliver),
            1 => Just(Step::DropHistory),
        ];
        prop::collection::vec(step, 0..40)
    }

    /// A clone of the graph at a mark, and the numbers of cost moves made and
    /// edges created before it, and of the changes pending now that were
    /// made before it.
    struct Snapshot<'a, C> {
        mark: Mark,
        graph: WorkingGraph<'a, C>,
        moves: usize,
        created: usize,
        pending: usize,
    }

    /// Runs `steps` on the working graph of `instance` with the move journal
    /// enabled. After each step it checks that every assignment keeps its
    /// cost plus the created matrices, that the journal lists the moves made
    /// since each mark, that undo returns to the graph at the mark, releasing
    /// the edges created since, and that the change feed holds the
    /// undelivered changes in order. Undo writes nothing to the feed, and
    /// changes the history token exactly when it takes back a delivered
    /// change. Dropping history returns the moves since the start or the last
    /// drop, which becomes the point that the run finally undoes to.
    fn check_steps<C: TestCost>(instance: &Instance<C>, steps: Vec<Step>) -> Result<(), TestCaseError> {
        let assignments = assignments(instance);
        let mut graph = WorkingGraph::new(instance);
        graph.enable_move_journal();
        let mut start = graph.mark();
        let mut at_start = graph.clone();
        let mut moves = Vec::new();
        let mut created: Vec<Matrix<C>> = Vec::new();
        let mut snapshots: Vec<Snapshot<'_, C>> = Vec::new();
        let mut pending = Vec::new();
        let mut delivered = start;
        for step in steps {
            match step {
                Step::ProjectEdge(step) => {
                    if let Some((edge, option, amount)) = pick_edge_move(&graph, &step) {
                        let made = moves.len();
                        graph.project_edge(edge, step.side, option, amount);
                        if is_applied(&graph, start, made, amount)? {
                            moves.push(CostMove::EdgeProjected {
                                edge,
                                side: step.side,
                                option,
                                amount,
                            });
                            pending.push(GraphChange::EdgeProjected {
                                edge,
                                side: step.side,
                                option,
                            });
                        }
                    }
                }
                Step::ExtendEdge(step) => {
                    if let Some((edge, option, amount)) = pick_edge_move(&graph, &step) {
                        let made = moves.len();
                        graph.extend_edge(edge, step.side, option, amount);
                        if is_applied(&graph, start, made, amount)? {
                            moves.push(CostMove::EdgeExtended {
                                edge,
                                side: step.side,
                                option,
                                amount,
                            });
                            pending.push(GraphChange::EdgeExtended {
                                edge,
                                side: step.side,
                                option,
                            });
                        }
                    }
                }
                Step::ProjectUnary { node, amount } => {
                    let node = NodeId::new(node % instance.node_count());
                    let amount = C::amount_from_draw(amount);
                    let made = moves.len();
                    graph.project_unary(node, amount);
                    if is_applied(&graph, start, made, amount)? {
                        moves.push(CostMove::UnaryProjected { node, amount });
                    }
                }
                Step::RemoveOption { node, option } => {
                    let node = NodeId::new(node % instance.node_count());
                    let option = option % instance.domain_size(node);
                    let was_live = graph.domain(node).contains(option);
                    prop_assert_eq!(graph.remove_option(node, option, Reason::ANY_DECISION), was_live);
                    prop_assert!(!graph.domain(node).contains(option));
                    if was_live {
                        pending.push(GraphChange::OptionRemoved { node, option });
                    }
                }
                Step::Refile { node } => graph.refile(NodeId::new(node % instance.node_count())),
                Step::Disconnect(index) => {
                    if let Some(edge) = pick_live_edge(&graph, index) {
                        graph.disconnect(edge);
                        prop_assert!(!graph.is_live(edge));
                        pending.push(GraphChange::EdgeDisconnected { edge });
                    }
                }
                Step::CreateEdge { first, second, costs } => {
                    let (a, b) = (
                        NodeId::new(first % instance.node_count()),
                        NodeId::new(second % instance.node_count()),
                    );
                    let joined = graph.adjacent(a).iter().any(|entry| entry.neighbour == b);
                    if a != b && !joined {
                        let (first, second) = (a.min(b), a.max(b));
                        let (rows, cols) = (instance.domain_size(first), instance.domain_size(second));
                        let costs = costs[..rows * cols].iter().map(|&draw| C::from_draw(draw)).collect();
                        let matrix = Matrix::new(rows, cols, costs);
                        let edge = graph.create_edge(first, second, matrix.clone(), Vec::new(), first);
                        prop_assert!(graph.is_live(edge));
                        created.push(matrix);
                        pending.push(GraphChange::EdgeCreated { edge });
                    }
                }
                Step::Mark => snapshots.push(Snapshot {
                    mark: graph.mark(),
                    graph: graph.clone(),
                    moves: moves.len(),
                    created: created.len(),
                    pending: pending.len(),
                }),
                Step::Undo => {
                    if let Some(snapshot) = snapshots.pop() {
                        let history = graph.history();
                        graph.undo_to(snapshot.mark);
                        prop_assert_eq!(&graph, &snapshot.graph);
                        moves.truncate(snapshot.moves);
                        created.truncate(snapshot.created);
                        let takes_back_delivered = snapshot.mark < delivered;
                        prop_assert_eq!(graph.history() == history, !takes_back_delivered);
                        if takes_back_delivered {
                            pending.clear();
                            delivered = snapshot.mark;
                        } else {
                            pending.truncate(snapshot.pending);
                        }
                        for snapshot in &mut snapshots {
                            snapshot.pending = snapshot.pending.min(pending.len());
                        }
                    }
                }
                Step::Deliver => {
                    let history = graph.history();
                    graph.mark_changes_delivered();
                    prop_assert_eq!(graph.history(), history);
                    pending.clear();
                    delivered = graph.mark();
                    for snapshot in &mut snapshots {
                        snapshot.pending = 0;
                    }
                }
                Step::DropHistory => {
                    graph.mark_changes_delivered();
                    let (history, mut before) = (graph.history(), graph.clone());
                    prop_assert_eq!(graph.drop_history(), Some(moves.clone()));
                    prop_assert_ne!(graph.history(), history);
                    // Only the trail changed.
                    before.trail = Trail::default();
                    prop_assert_eq!(&graph, &before);
                    moves.clear();
                    pending.clear();
                    snapshots.clear();
                    (start, delivered, at_start) = (graph.mark(), graph.mark(), graph.clone());
                }
            }
            prop_assert_eq!(graph.pending_changes().collect::<Vec<_>>(), pending.clone());
            assert_adjacency_matches(&graph, &created);
            assert_costs_kept(&graph, &assignments, &created)?;
            assert_buckets_reach_every_largest_cost(&graph)?;
            assert_within_working_range(&graph)?;
            prop_assert_eq!(graph.moves_since(start), Some(moves.as_slice()));
            for snapshot in &snapshots {
                prop_assert_eq!(graph.moves_since(snapshot.mark), Some(&moves[snapshot.moves..]));
            }
        }
        while let Some(snapshot) = snapshots.pop() {
            graph.undo_to(snapshot.mark);
            prop_assert_eq!(&graph, &snapshot.graph);
        }
        graph.undo_to(start);
        prop_assert_eq!(graph, at_start);
        Ok(())
    }

    /// Returns whether the cost move of `amount` just made was applied: the
    /// move journal since `start` holds more than the `made` moves before it.
    /// Checks that a move of a positive amount that was not applied recorded
    /// a range fault.
    fn is_applied<C: Cost + Copy>(
        graph: &WorkingGraph<'_, C>,
        start: Mark,
        made: usize,
        amount: C,
    ) -> Result<bool, TestCaseError> {
        let is_applied = graph.moves_since(start).map_or(0, <[_]>::len) > made;
        prop_assert!(is_applied || amount == C::ZERO || graph.range_fault().is_some());
        Ok(is_applied)
    }

    /// Checks that every Δ entry, stored unary cost, projected amount and c₀
    /// lies within the working range.
    fn assert_within_working_range<C: Cost + Copy>(graph: &WorkingGraph<'_, C>) -> Result<(), TestCaseError> {
        let stored = (graph.deltas.iter().chain(&graph.unary).chain(&graph.projected)).chain([&graph.constant]);
        for &cost in stored {
            prop_assert_eq!(RangeFault::of(&cost), None, "at {:?}", cost);
        }
        Ok(())
    }

    /// Checks that the bucket index names each node among the nodes that
    /// reach its largest live reparametrised unary cost.
    fn assert_buckets_reach_every_largest_cost<C: Cost + Copy>(
        graph: &WorkingGraph<'_, C>,
    ) -> Result<(), TestCaseError> {
        for node in (0..graph.node_count()).map(NodeId::new) {
            let largest = highest(graph.domain(node).iter().map(|option| graph.unary_cost(node, option)));
            prop_assert!(graph.nodes_reaching(largest).contains(node.index()), "at {:?}", node);
        }
        Ok(())
    }

    fn pick_live_edge<C: Cost + Copy>(graph: &WorkingGraph<'_, C>, index: Index) -> Option<GraphEdge> {
        let live: Vec<GraphEdge> = graph_edges(graph).filter(|&edge| graph.is_live(edge)).collect();
        (!live.is_empty()).then(|| *index.get(&live))
    }

    /// Returns the live edge, the option at the moving endpoint and the
    /// amount that `step` names, or `None` without live edges.
    fn pick_edge_move<C: TestCost>(graph: &WorkingGraph<'_, C>, step: &EdgeMoveStep) -> Option<(GraphEdge, usize, C)> {
        let edge = pick_live_edge(graph, step.edge)?;
        let node = graph.endpoint(edge, step.side);
        let option = step.option % graph.instance().domain_size(node);
        Some((edge, option, C::amount_from_draw(step.amount)))
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn merging_keeps_every_assignment_cost(instance in instances::<i64>()) {
            let graph = WorkingGraph::new(&instance);

            for assignment in assignments(&instance) {
                prop_assert_eq!(graph_edge_cost(&graph, &assignment), instance_edge_cost(&instance, &assignment));
            }
            let mut sources: Vec<EdgeId> = graph_edges(&graph).flat_map(|edge| graph.sources(edge).to_vec()).collect();
            sources.sort();
            prop_assert_eq!(sources, (0..instance.edge_count()).map(EdgeId).collect::<Vec<_>>());
            for edge in graph_edges(&graph) {
                for &source in graph.sources(edge) {
                    let source = instance.edge(source);
                    prop_assert_eq!((source.first(), source.second()), graph.endpoints(edge));
                }
            }
            let pairs: BTreeSet<_> = graph_edges(&graph).map(|edge| graph.endpoints(edge)).collect();
            prop_assert_eq!(pairs.len(), graph.edge_count());
            for index in 0..instance.node_count() {
                let node = NodeId::new(index);
                prop_assert_eq!(graph.domain(node).count(), instance.domain_size(node));
            }
            assert_adjacency_matches(&graph, &[]);
        }

        #[test]
        fn kernel_steps_keep_costs_and_undo_exactly_on_i64(instance in instances::<i64>(), steps in steps()) {
            check_steps(&instance, steps)?;
        }

        #[test]
        fn kernel_steps_keep_costs_and_undo_exactly_on_dyadic_f64(instance in instances::<f64>(), steps in steps()) {
            check_steps(&instance, steps)?;
        }

        #[test]
        fn kernel_steps_keep_costs_and_undo_exactly_on_lex(instance in instances::<Lex<3>>(), steps in steps()) {
            check_steps(&instance, steps)?;
        }
    }

    #[test]
    fn a_move_beyond_the_working_range_changes_nothing_and_leaves_a_sticky_fault() {
        let instance = build::<Lex<3>>(&[vec![0, 1], vec![0, 1]], &[(0, 1, vec![0, 1, 2, 3])]);
        let (a, edge) = (NodeId::new(0), GraphEdge(0));
        let mut graph = WorkingGraph::new(&instance);
        let mark = graph.mark();
        // Three quarters of W in component 2, behind a leading 0.
        let amount = Lex::new([0, 0, 3 << 57]);
        graph.extend_edge(edge, Side::First, 0, amount);
        assert_eq!(graph.range_fault(), None);

        let before = graph.clone();
        graph.extend_edge(edge, Side::First, 0, amount);
        assert_eq!(graph.range_fault(), Some(RangeFault { component: 2 }));
        assert_eq!(graph, before);
        graph.project_unary(a, Lex::new([0, 1 << 60, 0]));
        assert_eq!(graph, before);
        assert_eq!(
            graph.range_fault(),
            Some(RangeFault { component: 2 }),
            "the first fault stays"
        );

        graph.undo_to(mark);
        assert_eq!(graph.range_fault(), Some(RangeFault { component: 2 }));
        assert_eq!(
            graph.fork(WorkerId(1), NoObserver).range_fault(),
            Some(RangeFault { component: 2 })
        );
    }

    #[test]
    fn a_created_edge_beyond_the_working_range_is_created_with_a_fault() {
        let instance = build::<Lex<3>>(&[vec![0, 1], vec![0, 1]], &[]);
        let (a, b) = (NodeId::new(0), NodeId::new(1));
        let mut graph = WorkingGraph::new(&instance);
        let costs = vec![Lex::ZERO, Lex::new([1, 0, -(1 << 60)]), Lex::ZERO, Lex::ZERO];
        let edge = graph.create_edge(a, b, Matrix::new(2, 2, costs), Vec::new(), a);
        assert!(graph.is_live(edge));
        assert_eq!(graph.range_fault(), Some(RangeFault { component: 2 }));
    }

    #[test]
    fn every_kernel_write_emits_one_event_with_the_worker() {
        let instance = build::<i64>(
            &[vec![0, 3, INF], vec![1, 0, 2]],
            &[(0, 1, vec![0, 1, 2, 3, INF, 5, 6, 7, 8])],
        );
        let (a, b, edge) = (NodeId::new(0), NodeId::new(1), GraphEdge(0));
        let mut graph = WorkingGraph::with_observer(&instance, WorkerId(7), Recorder::default());

        graph.project_edge(edge, Side::First, 0, 2);
        graph.project_unary(a, 2);
        graph.extend_edge(edge, Side::Second, 2, 1);
        graph.project_edge(edge, Side::First, 1, 0);
        graph.extend_edge(edge, Side::Second, 1, 0);
        graph.project_unary(b, 0);
        assert!(graph.remove_option(a, 2, Reason::InfiniteUnary));
        assert!(graph.remove_option(b, 1, Reason::InfiniteSupport { edge }));
        assert!(graph.remove_option(a, 1, Reason::Bound { top: 3 }));
        assert!(graph.remove_option(b, 2, Reason::ANY_DECISION));
        assert!(!graph.remove_option(b, 2, Reason::ANY_DECISION));
        graph.disconnect(edge);
        let created = graph.create_edge(a, b, Matrix::new(3, 3, vec![0; 9]), Vec::new(), a);

        // Option 1 of b costs ∞ only with option 1 of a.
        let mut infinite = Bitset::new(3);
        infinite.insert(1);
        let support = Support {
            partner: a,
            edge: EdgeEvidence::Setup(edge),
            infinite: Cow::Owned(infinite),
        };
        assert_eq!(support.antecedents().collect::<Vec<_>>(), [0, 2]);
        assert_eq!(support.derived_at(), None);
        let bound = Explanation::Bound { top: 3 };
        assert_eq!(
            bound.scope(),
            explanation::Scope {
                cutoff: 3,
                is_assumed: false
            }
        );
        let mut inferences = std::iter::successors(Some(InferenceId::FIRST), |id| Some(id.next()));
        let mut removed = |node, option, explanation, unary| EventKind::OptionRemoved {
            node,
            option,
            inference: inferences.next().unwrap(),
            explanation,
            constant: 2,
            unary,
        };
        let expected = [
            EventKind::CostMoved(CostMove::EdgeProjected {
                edge,
                side: Side::First,
                option: 0,
                amount: 2,
            }),
            EventKind::CostMoved(CostMove::UnaryProjected { node: a, amount: 2 }),
            EventKind::CostMoved(CostMove::EdgeExtended {
                edge,
                side: Side::Second,
                option: 2,
                amount: 1,
            }),
            removed(a, 2, Explanation::InfiniteUnary, INF),
            removed(b, 1, Explanation::InfiniteSupport(support), 0),
            removed(a, 1, bound, 1),
            removed(b, 2, Explanation::Decision { id: DecisionId::new(0) }, 1),
            EventKind::EdgeDisconnected { edge },
            EventKind::EdgeCreated { edge: created },
        ]
        .map(|kind| {
            Recorded::Kernel(Event {
                worker: WorkerId(7),
                is_recomputation: false,
                kind,
            })
        });
        assert_eq!(graph.observer().0, expected);
    }

    #[test]
    fn the_change_feed_lists_kernel_writes_in_order_and_undo_only_truncates_it() {
        let instance = build::<i64>(
            &[vec![0, 3, 1], vec![1, 0, 2]],
            &[(0, 1, vec![0, 1, 2, 3, 4, 5, 6, 7, 8])],
        );
        let (a, b, edge) = (NodeId::new(0), NodeId::new(1), GraphEdge(0));
        let mut graph = WorkingGraph::new(&instance);

        graph.project_edge(edge, Side::First, 0, 2);
        graph.project_unary(a, 1);
        graph.refile(a);
        graph.remove_option(a, 2, Reason::ANY_DECISION);
        graph.remove_option(a, 2, Reason::ANY_DECISION);
        let middle = graph.mark();
        graph.extend_edge(edge, Side::Second, 1, 1);
        graph.disconnect(edge);
        let created = graph.create_edge(a, b, Matrix::new(3, 3, vec![0; 9]), Vec::new(), a);

        let projected = GraphChange::EdgeProjected {
            edge,
            side: Side::First,
            option: 0,
        };
        let removed = GraphChange::OptionRemoved { node: a, option: 2 };
        let expected = [
            projected,
            removed,
            GraphChange::EdgeExtended {
                edge,
                side: Side::Second,
                option: 1,
            },
            GraphChange::EdgeDisconnected { edge },
            GraphChange::EdgeCreated { edge: created },
        ];
        assert_eq!(graph.pending_changes().collect::<Vec<_>>(), expected);
        graph.undo_to(middle);
        assert_eq!(graph.pending_changes().collect::<Vec<_>>(), [projected, removed]);
        graph.mark_changes_delivered();
        graph.undo_to(WorkingGraph::new(&instance).mark());
        assert_eq!(graph.pending_changes().count(), 0);
    }

    #[test]
    fn a_same_length_history_after_undoing_delivered_changes_has_a_new_token() {
        let instance = build::<i64>(&[vec![0; 4], vec![0; 4]], &[]);
        let (a, b) = (NodeId::new(0), NodeId::new(1));
        let mut graph = WorkingGraph::new(&instance);
        graph.remove_option(a, 0, Reason::ANY_DECISION);
        let start = graph.mark();
        graph.remove_option(a, 1, Reason::ANY_DECISION);
        graph.mark_changes_delivered();
        let (delivered, history) = (graph.mark(), graph.history());

        // Undoing only pending changes keeps the history.
        graph.remove_option(a, 2, Reason::ANY_DECISION);
        graph.undo_to(delivered);
        assert_eq!(graph.history(), history);

        // A different suffix of the same length after undoing a delivered
        // change does not.
        graph.undo_to(start);
        graph.remove_option(b, 1, Reason::ANY_DECISION);
        assert_eq!(graph.mark(), delivered);
        assert_ne!(graph.history(), history);
        assert_eq!(
            graph.pending_changes().collect::<Vec<_>>(),
            [GraphChange::OptionRemoved { node: b, option: 1 }]
        );
    }

    #[test]
    fn a_large_delta_that_its_partner_cancels_keeps_a_finite_edge_cost() {
        const MOVED: i64 = 3_000_000_000_000_000_000;
        const AB: i64 = 1_000_000_000_000_000_000;
        let instance = build::<i64>(
            &[vec![MOVED], vec![0], vec![0]],
            &[(0, 1, vec![AB]), (1, 2, vec![0]), (0, 2, vec![0])],
        );
        let (ab, bc, ac) = (GraphEdge(0), GraphEdge(1), GraphEdge(2));
        let mut graph = WorkingGraph::new(&instance);

        // Pass MOVED around a → b → c → a three times, which leaves Δ of ab at
        // −3·MOVED at a and +3·MOVED at b.
        for _ in 0..3 {
            for (edge, from, to) in [
                (ab, Side::First, Side::Second),
                (bc, Side::First, Side::Second),
                (ac, Side::Second, Side::First),
            ] {
                graph.extend_edge(edge, from, 0, MOVED);
                graph.project_edge(edge, to, 0, MOVED);
            }
        }

        assert_eq!(graph.reparametrised::<AtFirst>(ab).cost(0, 0), AB);
        assert_eq!(graph.reparametrised::<AtSecond>(ab).cost(0, 0), AB);
        assert!(!graph.reparametrised::<AtFirst>(ab).infinities(0).contains(0));
        assert!(!graph.reparametrised::<AtSecond>(ab).infinities(0).contains(0));
        assert_costs_kept(&graph, &assignments(&instance), &[]).unwrap();
    }

    #[test]
    fn a_move_that_would_saturate_delta_is_rejected_without_changing_the_graph() {
        const MOVED: i64 = 3_000_000_000_000_000_000;
        let instance = build::<i64>(
            &[vec![MOVED], vec![0], vec![0]],
            &[(0, 1, vec![0]), (1, 2, vec![0]), (0, 2, vec![0])],
        );
        let (ab, bc, ac) = (GraphEdge(0), GraphEdge(1), GraphEdge(2));
        let mut graph = WorkingGraph::new(&instance);
        // As above, which leaves Δ of ab at −3·MOVED at a and +3·MOVED at b.
        for _ in 0..3 {
            for (edge, from, to) in [
                (ab, Side::First, Side::Second),
                (bc, Side::First, Side::Second),
                (ac, Side::Second, Side::First),
            ] {
                graph.extend_edge(edge, from, 0, MOVED);
                graph.project_edge(edge, to, 0, MOVED);
            }
        }
        let snapshot = graph.clone();

        // A fourth extension at a would take Δ below i64::MIN, and a fourth
        // projection at b would take it past i64::MAX.
        let below = catch_unwind(AssertUnwindSafe(|| graph.extend_edge(ab, Side::First, 0, MOVED)));
        let above = catch_unwind(AssertUnwindSafe(|| graph.project_edge(ab, Side::Second, 0, MOVED)));

        assert!(below.is_err() && above.is_err());
        assert_eq!(graph, snapshot);
        assert_costs_kept(&graph, &assignments(&instance), &[]).unwrap();
    }

    #[test]
    fn the_default_observer_is_zero_sized() {
        assert_eq!(size_of::<NoObserver>(), 0);
    }

    #[test]
    fn parallel_edges_in_either_order_merge_into_one_sum() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0, 0]).unwrap();
        let b = builder.add_node(vec![0, 0, 0]).unwrap();
        let ab = builder.add_matrix(2, 3, vec![0, 1, 2, 3, INF, 5]).unwrap();
        let ba = builder.add_matrix(3, 2, vec![10, 40, 20, 50, 30, INF]).unwrap();
        let e0 = builder.add_edge(a, b, ab).unwrap();
        let e1 = builder.add_edge(b, a, ba).unwrap();
        let instance = builder.build().unwrap();

        let graph = WorkingGraph::new(&instance);

        assert_eq!(graph.edge_count(), 1);
        let edge = GraphEdge(0);
        assert_eq!(graph.endpoints(edge), (a, b));
        assert_eq!(graph.sources(edge), [e0, e1]);
        let matrix = graph.matrix::<AtFirst>(edge);
        let sum = [[10, 21, 32], [43, INF, INF]];
        for (row, costs) in sum.iter().enumerate() {
            for (col, &cost) in costs.iter().enumerate() {
                assert_eq!(matrix.cost(row, col), cost);
            }
        }
    }

    #[test]
    fn a_single_edge_reads_the_instance_matrix() {
        let instance = build::<i64>(&[vec![0, 0], vec![0, 0]], &[(1, 0, vec![0, 1, 2, 3])]);

        let graph = WorkingGraph::new(&instance);

        let matrix = graph.matrix::<AtSecond>(GraphEdge(0));
        assert!(std::ptr::eq(
            matrix.matrix,
            instance.matrix(instance.edges()[0].matrix())
        ));
    }

    #[test]
    #[should_panic(expected = "edge already disconnected")]
    fn disconnecting_twice_panics() {
        let instance = build::<i64>(&[vec![0, 0], vec![0, 0]], &[(0, 1, vec![0; 4])]);
        let mut graph = WorkingGraph::new(&instance);

        graph.disconnect(GraphEdge(0));
        graph.disconnect(GraphEdge(0));
    }

    #[test]
    #[should_panic(expected = "mark is later than the trail")]
    fn undoing_to_an_undone_mark_panics() {
        let instance = build::<i64>(&[vec![0, 0]], &[]);
        let mut graph = WorkingGraph::new(&instance);
        let start = graph.mark();
        graph.remove_option(NodeId::new(0), 1, Reason::ANY_DECISION);
        let later = graph.mark();

        graph.undo_to(start);
        graph.undo_to(later);
    }

    /// Every Δ, unary, projected and c₀ value, as bits.
    fn cost_bits(graph: &WorkingGraph<'_, f64>) -> Vec<u64> {
        let values = graph.deltas.iter().chain(&graph.unary).chain(&graph.projected);
        values.chain([&graph.constant]).map(|value| value.to_bits()).collect()
    }

    #[test]
    fn undo_restores_non_dyadic_f64_bits_where_subtracting_moves_would_not() {
        // Subtracting the moves again would leave Δ and the projected amount
        // a rounding error away from where they were.
        assert_ne!(((0.1_f64 + 0.2) - 0.2).to_bits(), 0.1_f64.to_bits());
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0.1, 0.7]).unwrap();
        let b = builder.add_node(vec![0.3, 0.1]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![0.7, 0.1, 0.3, 0.9]).unwrap();
        builder.add_edge(a, b, matrix).unwrap();
        let instance = builder.build().unwrap();
        let edge = GraphEdge(0);
        let mut graph = WorkingGraph::new(&instance);
        let (outer, at_outer) = (graph.mark(), cost_bits(&graph));
        graph.project_edge(edge, Side::Second, 1, 0.1);
        graph.project_unary(b, 0.1);
        let (inner, at_inner) = (graph.mark(), cost_bits(&graph));

        graph.project_edge(edge, Side::First, 0, 0.1);
        graph.project_edge(edge, Side::First, 0, 0.2);
        graph.extend_edge(edge, Side::First, 0, 0.3);
        graph.project_unary(a, 0.1);
        graph.project_unary(a, 0.2);
        graph.project_edge(edge, Side::Second, 1, 0.2);
        graph.project_unary(b, 0.2);

        graph.undo_to(inner);
        assert_eq!(cost_bits(&graph), at_inner);
        graph.undo_to(outer);
        assert_eq!(cost_bits(&graph), at_outer);
    }

    #[test]
    fn dropping_history_keeps_the_state_and_generations_and_changes_the_token() {
        let instance = build::<i64>(&[vec![0, 1], vec![0, 1], vec![1, 0]], &[(0, 1, vec![0, 1, 2, 3])]);
        let (a, b, c) = (NodeId::new(0), NodeId::new(1), NodeId::new(2));
        let mut graph = WorkingGraph::new(&instance);
        graph.project_edge(GraphEdge(0), Side::First, 1, 1);
        graph.project_unary(a, 1);
        let created = graph.create_edge(b, c, Matrix::new(2, 2, vec![0; 4]), Vec::new(), a);
        graph.mark_changes_delivered();
        let (history, generation, mut before) = (graph.history(), graph.edge_generation(created), graph.clone());

        // Without a journal, the drop returns no moves.
        assert_eq!(graph.drop_history(), None);

        before.trail = Trail::default();
        assert_eq!(graph, before);
        assert_ne!(graph.history(), history);
        assert_eq!(graph.edge_generation(created), generation);
        assert_eq!(graph.moves_since(graph.mark()), None);
        graph.remove_option(a, 0, Reason::ANY_DECISION);
        assert_eq!(graph.pending_changes().count(), 1);
    }

    #[test]
    #[should_panic(expected = "mark is from history that was dropped")]
    fn undoing_to_a_mark_from_dropped_history_panics() {
        let instance = build::<i64>(&[vec![0, 0]], &[]);
        let mut graph = WorkingGraph::new(&instance);
        let start = graph.mark();
        graph.drop_history();

        graph.undo_to(start);
    }

    #[test]
    #[should_panic(expected = "history dropped before its changes were delivered")]
    fn dropping_history_with_pending_changes_panics() {
        let instance = build::<i64>(&[vec![0, 0]], &[]);
        let mut graph = WorkingGraph::new(&instance);
        graph.remove_option(NodeId::new(0), 1, Reason::ANY_DECISION);

        graph.drop_history();
    }

    /// Once warm, cost moves, their undo and their replay allocate nothing
    /// for a cost type whose values own heap storage.
    #[test]
    fn moves_undo_and_replay_reuse_storage() {
        use campion_core::HeapLex;
        use campion_testkit::allocations_in;

        let cost = |first, second| HeapLex::new(vec![first, second]);
        let mut builder = Instance::builder();
        let first = builder.add_node(vec![cost(3, 1), cost(5, 0)]).unwrap();
        let second = builder.add_node(vec![cost(2, 2), cost(4, 1)]).unwrap();
        let matrix = builder
            .add_matrix(2, 2, vec![cost(1, 0), cost(2, 1), cost(0, 3), cost(1, 1)])
            .unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let edge = GraphEdge(0);
        let round = |graph: &mut WorkingGraph<'_, HeapLex>, [projected, extended, unary]: [HeapLex; 3]| {
            let mark = graph.mark();
            graph.project_edge(edge, Side::First, 0, projected);
            graph.extend_edge(edge, Side::Second, 1, extended);
            graph.project_unary(first, unary);
            graph.undo_to(mark);
        };
        let amounts = || [cost(1, 0), cost(1, 0), cost(1, 0)];
        // The first round gives the zero Δ entries, c₀ and the trail slots
        // storage, the second the slots that saved widthless values.
        round(&mut graph, amounts());
        round(&mut graph, amounts());
        let amounts = amounts();
        assert_eq!(allocations_in(|| round(&mut graph, amounts)), 0);
    }
}
