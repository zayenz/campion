//! The propagation engine, the one scheduler of the crate's propagators.
//!
//! Propagators are grouped into classes, which the [`Engine`] runs in a fixed
//! priority order, cheapest first:
//!
//! 1. hard propagation, arc consistency on the ∞ entries of the edge
//!    matrices, in [`hard`];
//! 2. elimination, the reductions R0, RE and RI, with RII and RM as the
//!    [`Rules`] allow, in [`reductions`];
//! 3. unary projection, which moves each node's least unary cost into c₀
//!    and prunes against the upper bound, in [`unary_projection`];
//! 4. edge projection, which moves edge costs into the unary costs, in
//!    [`edge_projection`];
//! 5. directional projection, which moves unary costs through the edges
//!    towards earlier nodes in a fixed order, in [`directional_projection`];
//! 6. existential projection, which gives each node an option that is fully
//!    supported on all its edges at once, within a budget of repairs per
//!    run, in [`existential_projection`];
//! 7. dead-end elimination, which removes an option when another option of
//!    its node is no worse in every completion below the upper bound, in
//!    [`dead_end_elimination`].
//!
//! Classes are named for what their propagators do. The two projections
//! together enforce what the soft-constraint literature calls AC*, and unary
//! projection alone enforces NC*, the NC with an upper bound of Larrosa &
//! Schiex 2004 (Definition 17). With directional
//! projection as well they enforce FDAC*, AC* together with directional arc
//! consistency (Larrosa & Schiex 2003), and with existential projection too,
//! EDAC* (Larrosa, de Givry, Heras & Zytnicki 2005). Dead-end elimination
//! removes options and moves no cost, so it leaves the certificate as it is.
//!
//! Each step runs one propagator of the first class with queued work, so a
//! later class runs only when every earlier queue is empty.
//!
//! Virtual arc consistency, in [`virtual_arc_consistency`], is not a class.
//! It needs floor division and integer thresholds, which the [`Cost`] trait
//! that the classes are generic over does not give, so search runs its
//! stages on i64 once the engine stops stable, and the engine then takes in
//! its moves from the change feed like any caller's writes.
//!
//! Like Gecode's propagators, these only remove options or move costs by
//! EPTs, so the order they run in can change the result but not its
//! soundness. The order is still fixed, so the same input gives the same
//! state. The queues are FIFO, existential projection's candidates
//! among them, except that directional projection revises the latest queued
//! node first for DAC waves. Running to a fixpoint is a [`Stop`]
//! policy, not a requirement: a run that stops earlier leaves a sound, if
//! weaker, state. A class may also give up its own queued work for the rest
//! of a run when its budget runs out, as existential projection does; the
//! run still ends at a fixpoint of the other classes.
//!
//! Every write goes through the kernel of [`WorkingGraph`], and the engine
//! learns about changes from the graph's forward change feed, which undo does
//! not write. A class handles the consequences of its own writes itself
//! and is told only of the others' writes and of the caller's, as Gecode does
//! not notify a propagator of its own changes.
//!
//! Each run prunes against `top`, the upper bound in the normalised scale, or
//! ∞ without an incumbent: unary projection removes an option when c₀ plus its
//! reparametrised unary cost reaches `top`. Search derives `top` from its
//! incumbent with [`PruningTop`].

mod dead_end_elimination;
mod directional_projection;
mod edge_projection;
mod existential_projection;
mod full_supports;
mod hard;
mod reductions;
mod unary_projection;
pub(crate) mod virtual_arc_consistency;

use std::collections::VecDeque;

use campion_core::{Cost, HeapLex, Lex};

use crate::bitset::Bitset;
use crate::model::NodeId;
use crate::search::clique_slot::{CliqueSlot, NoSlot, Slot};
use crate::working::{GraphChange, GraphEdge, HistoryToken, Observer, Side, WorkingGraph};
use dead_end_elimination::DeadEndElimination;
pub(crate) use directional_projection::DacOrder;
use directional_projection::DirectionalProjection;
use edge_projection::EdgeProjection;
use existential_projection::ExistentialProjection;
use hard::HardPropagation;
use reductions::Reductions;
pub(crate) use reductions::Rules;
use unary_projection::UnaryProjection;

/// The default tolerance of f64 pruning against the upper bound.
pub(crate) const DEFAULT_EPSILON: f64 = 1e-9;

/// The `top` that a run of the [`Engine`] prunes against, for a cost type.
pub(crate) trait PruningTop: Cost {
    /// The LAP clique slot that a search state of this cost type holds.
    type Slot: Slot<Self>;

    /// Whether moving costs between tables rounds, which can leave a residual
    /// that is 0 in exact arithmetic slightly below 0.
    const ROUNDS: bool;

    /// Returns the `top` for the incumbent cost `upper_bound`, both in the
    /// normalised scale. On i64, i128, [`Lex`] and [`HeapLex`] it is the upper bound itself. On f64 it is
    /// UB + ε·max(1, |UB|), so that the rounding of cost moves cannot prune an
    /// optimum; ∞ stays ∞.
    fn pruning_top(upper_bound: Self, epsilon: f64) -> Self;
}

impl PruningTop for i64 {
    type Slot = CliqueSlot<Self>;
    const ROUNDS: bool = false;

    fn pruning_top(upper_bound: Self, _epsilon: f64) -> Self {
        upper_bound
    }
}

impl PruningTop for i128 {
    type Slot = CliqueSlot<Self>;
    const ROUNDS: bool = false;

    fn pruning_top(upper_bound: Self, _epsilon: f64) -> Self {
        upper_bound
    }
}

impl<const K: usize> PruningTop for Lex<K> {
    type Slot = CliqueSlot<Self>;
    const ROUNDS: bool = false;

    fn pruning_top(upper_bound: Self, _epsilon: f64) -> Self {
        upper_bound
    }
}

/// The LAP clique bound needs scalar costs, so a heap cost has no slot.
impl PruningTop for HeapLex {
    type Slot = NoSlot;
    const ROUNDS: bool = false;

    fn pruning_top(upper_bound: Self, _epsilon: f64) -> Self {
        upper_bound
    }
}

impl PruningTop for f64 {
    type Slot = CliqueSlot<Self>;
    const ROUNDS: bool = true;

    fn pruning_top(upper_bound: Self, epsilon: f64) -> Self {
        if upper_bound.is_infinite() {
            // ε·∞ would be NaN for ε = 0.
            return upper_bound;
        }
        upper_bound + epsilon * upper_bound.abs().max(1.0)
    }
}

/// A node that propagation left without live options, so no assignment of
/// the graph has a finite cost below the upper bound.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Wipeout {
    pub(crate) node: NodeId,
}

/// The propagator classes an [`Engine`] runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Classes {
    /// Whether hard propagation runs.
    pub(crate) hard: bool,
    /// The elimination rules that run, if the elimination class runs.
    pub(crate) reductions: Option<Rules>,
    /// Whether unary projection runs.
    pub(crate) unary_projection: bool,
    /// Whether edge projection runs. Without unary projection it moves costs
    /// into the unary costs but never raises c₀.
    pub(crate) edge_projection: bool,
    /// Whether directional projection runs, which needs both projections.
    pub(crate) directional_projection: bool,
    /// The most repairs that existential projection makes in one run, if it
    /// runs, which needs directional projection.
    pub(crate) existential_projection: Option<u64>,
    /// Whether dead-end elimination runs, which needs both projections.
    pub(crate) dead_end_elimination: bool,
}

impl Classes {
    /// The RN heuristic's classes: every elimination rule and nothing else.
    pub(crate) const HEURISTIC: Self = Self {
        hard: false,
        reductions: Some(Rules::ALL),
        unary_projection: false,
        edge_projection: false,
        directional_projection: false,
        existential_projection: None,
        dead_end_elimination: false,
    };

    /// Exact search's classes: hard propagation, R0, RE and RI, and both
    /// projections, which enforce AC*. RII and RM stay off, so the working
    /// graph keeps its Δ-certificate.
    pub(crate) const SEARCH: Self = Self {
        hard: true,
        reductions: Some(Rules {
            degree_two: false,
            merge: false,
        }),
        unary_projection: true,
        edge_projection: true,
        directional_projection: false,
        existential_projection: None,
        dead_end_elimination: false,
    };
}

/// When a run of the [`Engine`] stops.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// When no class has queued work.
    AtFixpoint,
    /// After this many steps, or at the fixpoint if that comes first. A step
    /// runs one propagator, so the budget counts work, not time.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "search strategies will bound propagation by a budget")
    )]
    AfterSteps(u64),
}

/// How a run of the [`Engine`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Propagated {
    /// No class had queued work left. A class that ran out of its own budget
    /// gave up its queued work, which leaves the fixpoint of the others.
    Fixpoint,
    /// The step budget ran out, or the graph holds a
    /// [`RangeFault`](crate::working::RangeFault), at the start of the run or
    /// after the step that recorded it. After a budget the state may be
    /// weaker than the fixpoint; after a fault it may be unsound, since the
    /// step went on without the refused write, and the caller ends its
    /// search.
    Stopped,
}

/// Runs the enabled propagator classes on a working graph in priority order.
///
/// The engine's queues are empty whenever [`run`](Engine::run) returns,
/// however the run ended. Work still queued when a run stops early or wipes
/// out is dropped, which leaves a sound state that may be weaker than the
/// fixpoint. Existential projection also drops its own work when it runs out
/// of its per-run budget, and the others then run to their fixpoint. The
/// engine is not trailed, and the caller may undo the graph between runs.
///
/// Each run starts from the graph's pending changes: the caller's writes since
/// the last run, such as several decisions, less any that undo took back.
/// One graph has one engine reading its change feed at a time.
///
/// Between runs it keeps only edge projection's residual supports and
/// endpoint records, directional and existential projection's residual full
/// supports, the graph's history token when its last run reached a fixpoint,
/// and the last run's [blamed edge](Engine::blamed_edge) and
/// [fallback](Engine::fell_back_to_fdac), which no run reads. A run under
/// any other token follows an undo of delivered changes or an early stop, so
/// edge projection checks every support it revises before trusting it. The
/// residual full supports need no token, as every use checks them. With
/// these rules the hints never change a result: the same graph and the same
/// arguments give the same state, whatever ran before.
pub(crate) struct Engine<C> {
    // The classes in priority order, cheapest first.
    hard: Option<HardPropagation>,
    reductions: Option<Reductions>,
    unary_projection: Option<UnaryProjection<C>>,
    edge_projection: Option<EdgeProjection<C>>,
    directional_projection: Option<DirectionalProjection<C>>,
    existential_projection: Option<ExistentialProjection<C>>,
    dead_end_elimination: Option<DeadEndElimination>,
    /// The graph's history token when the last run ended, if it reached a
    /// fixpoint, under which the residual supports are trusted.
    trusted: Option<HistoryToken>,
    /// The edge of the latest edge step of the last run, if it took one.
    blamed: Option<GraphEdge>,
    /// Whether existential projection ran out of budget in the last run.
    fell_back: bool,
}

/// Names a class, to tell it apart from the others when changes are passed
/// on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Hard,
    Reductions,
    UnaryProjection,
    EdgeProjection,
    DirectionalProjection,
    ExistentialProjection,
    DeadEndElimination,
}

impl<C: Cost> Engine<C> {
    /// Creates an engine for `graph` and `classes`, with every propagator of
    /// each class queued in id order, so that its first run propagates the
    /// whole graph. That covers the graph's pending changes, which it marks
    /// delivered. Later runs start from the changes made after.
    ///
    /// # Panics
    ///
    /// Panics if `classes` has directional projection or dead-end
    /// elimination without both projections, whose fixpoints they rely on,
    /// or existential projection without directional projection, since EDAC*
    /// is FDAC* with EAC.
    pub(crate) fn new<Obs: Observer<C>>(graph: &mut WorkingGraph<'_, C, Obs>, classes: Classes) -> Self {
        assert!(
            !classes.directional_projection || (classes.unary_projection && classes.edge_projection),
            "directional projection runs only with both projections"
        );
        assert!(
            classes.existential_projection.is_none() || classes.directional_projection,
            "existential projection runs only with directional projection"
        );
        assert!(
            !classes.dead_end_elimination || (classes.unary_projection && classes.edge_projection),
            "dead-end elimination runs only with both projections"
        );
        let engine = Self {
            hard: classes.hard.then(|| HardPropagation::new(graph)),
            reductions: classes.reductions.map(|rules| Reductions::new(graph, rules)),
            unary_projection: classes.unary_projection.then(|| UnaryProjection::new(graph)),
            edge_projection: classes.edge_projection.then(|| EdgeProjection::new(graph)),
            directional_projection: classes
                .directional_projection
                .then(|| DirectionalProjection::new(graph)),
            existential_projection: classes
                .existential_projection
                .map(|budget| ExistentialProjection::new(graph, budget)),
            dead_end_elimination: classes.dead_end_elimination.then(|| DeadEndElimination::new(graph)),
            trusted: None,
            blamed: None,
            fell_back: false,
        };
        graph.mark_changes_delivered();
        engine
    }

    /// Returns an engine for `graph`, a fork of `parent`, the graph this
    /// engine propagates.
    ///
    /// The fork's engine owns copies of the classes with every queue empty, so
    /// that its first run starts from the changes made after the fork. It keeps
    /// edge projection's residual supports and endpoint records as hints, and
    /// trusts them exactly when this engine trusts them for `parent`, whose
    /// state `graph` copies. It also keeps directional and existential
    /// projection's residual full supports, which every use checks, so they
    /// need no trust. With that, the fork propagates as its parent
    /// would, even on f64. [`Engine::new`] would instead rerun every
    /// propagator in id order.
    pub(crate) fn fork<Obs: Observer<C>, Fob: Observer<C>>(
        &self,
        parent: &WorkingGraph<'_, C, Obs>,
        graph: &WorkingGraph<'_, C, Fob>,
    ) -> Self {
        let mut engine = Self {
            hard: self.hard.clone(),
            reductions: self.reductions.clone(),
            unary_projection: self.unary_projection.clone(),
            edge_projection: self.edge_projection.clone(),
            directional_projection: self.directional_projection.clone(),
            existential_projection: self.existential_projection.clone(),
            dead_end_elimination: self.dead_end_elimination.clone(),
            trusted: (self.trusted == Some(parent.history())).then(|| graph.history()),
            blamed: None,
            fell_back: false,
        };
        // The parent's queues are full if no run has started since `new`.
        engine.clear();
        engine
    }

    /// Propagates on `graph` until `stop` says to stop, a domain empties or a
    /// write leaves the working range, pruning against `top`.
    ///
    /// The run first wakes each class on the graph's pending changes, such as
    /// an RN step or decisions. Then each step runs the next propagator of the
    /// first class with queued work, and wakes the other classes on what it
    /// changed.
    ///
    /// On a [`Wipeout`] the graph is left partly propagated, with the changes
    /// of the failing step still pending, and the caller can undo to a mark
    /// taken before. If propagation eliminated every node, it cannot wipe out,
    /// and the caller compares c₀ with the upper bound. A step that records a
    /// range fault may still wipe out, so a caller reads
    /// [`WorkingGraph::range_fault`] before the result.
    pub(crate) fn run<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        stop: Stop,
        top: C,
    ) -> Result<Propagated, Wipeout> {
        if let Some(edge_projection) = &mut self.edge_projection
            && self.trusted != Some(graph.history())
        {
            edge_projection.distrust_supports();
        }
        let result = self.propagate(graph, stop, top);
        self.fell_back = self
            .existential_projection
            .as_ref()
            .is_some_and(ExistentialProjection::is_exhausted);
        self.clear();
        self.trusted = (result == Ok(Propagated::Fixpoint)).then(|| graph.history());
        result
    }

    /// Sets the order along which directional projection moves cost, and
    /// queues every node for directional projection and as a candidate of
    /// existential projection, if that runs, so that the next run brings the
    /// whole graph to its fixpoint in the new order. This is toulbar2's
    /// `WCSP::setDACOrder`, which propagates every constraint again. A fork
    /// keeps the order but not the queued work.
    ///
    /// # Panics
    ///
    /// Panics if directional projection does not run.
    pub(crate) fn set_dac_order(&mut self, order: DacOrder) {
        self.directional_projection
            .as_mut()
            .expect("only directional projection has a DAC order")
            .set_order(order);
        if let Some(existential_projection) = &mut self.existential_projection {
            existential_projection.queue_every_node();
        }
    }

    /// Limits the nodes that unary projection prunes when c₀ rises or the
    /// upper bound falls to `scope`, or lifts the limit with `None`. The
    /// propagators of the nodes that changes wake still run wherever they
    /// are; the scope only bounds the nodes that nothing woke. A fork keeps
    /// the scope. Returns the scope before, which is `None` without unary
    /// projection, which then drops `scope`.
    pub(crate) fn set_pruning_scope(&mut self, scope: Option<Bitset>) -> Option<Bitset> {
        self.unary_projection
            .as_mut()
            .and_then(|unary_projection| unary_projection.set_scope(scope))
    }

    /// Returns the scope that [`set_pruning_scope`](Self::set_pruning_scope)
    /// set, or `None` if the nodes to prune have no limit.
    pub(crate) fn pruning_scope(&self) -> Option<&Bitset> {
        self.unary_projection.as_ref().and_then(UnaryProjection::scope)
    }

    /// Stops RII in later runs, if the elimination class runs. The nodes that
    /// RII eliminated stay eliminated. A fork keeps the change.
    pub(crate) fn stop_degree_two(&mut self) {
        if let Some(reductions) = &mut self.reductions {
            reductions.stop_degree_two();
        }
    }

    /// Has the next run check every node once over every pair of its live
    /// options for dead-end elimination, rather than only its restricted
    /// pairs: toulbar2's soft neighbourhood substitutability (DEE=2). Later
    /// checks in the same run, and every check of later runs, use the
    /// restricted pairs. A fork keeps none of this queued work.
    ///
    /// # Panics
    ///
    /// Panics if dead-end elimination does not run.
    pub(crate) fn check_every_pair(&mut self) {
        self.dead_end_elimination
            .as_mut()
            .expect("only dead-end elimination checks pairs of options")
            .check_every_pair();
    }

    /// Returns the edge of the latest edge step of the last run, the failing
    /// step included, or `None` if the run took none. An edge step is one
    /// that works on one edge: hard propagation's or edge projection's
    /// revision of an endpoint, directional projection's revision of an edge
    /// and existential projection's revision of each edge of a node it
    /// repairs, and RE, RI or RM on the edge they use. Unary
    /// projection, R0 and RII work on nodes. Search blames a failure on this
    /// edge to weight its node ordering, as toulbar2 blames its last conflict
    /// constraint; the edge may be gone after the step.
    pub(crate) fn blamed_edge(&self) -> Option<GraphEdge> {
        self.blamed
    }

    /// Returns whether existential projection ran out of its budget in the
    /// last run, which then ended in the FDAC* state rather than EDAC*.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "tests tell runs that fell back to FDAC from complete EDAC runs")
    )]
    pub(crate) fn fell_back_to_fdac(&self) -> bool {
        self.fell_back
    }

    /// Carries the engine's trust in its residual supports from the graph's
    /// history `before` to `after`, the token of the same graph state after
    /// the graph dropped its history. As for a fork, the state is unchanged,
    /// so the supports stay as valid as they were.
    pub(crate) fn carry_trust(&mut self, before: HistoryToken, after: HistoryToken) {
        self.trusted = (self.trusted == Some(before)).then_some(after);
    }

    /// Has the next run check every residual support it revises before
    /// trusting it, as after an undo. Its result then depends only on the
    /// graph and its arguments even on f64, where rounding can leave a
    /// support that a trusting run skips a hair above zero, so that a
    /// checking run moves that hair.
    pub(crate) fn distrust_supports(&mut self) {
        self.trusted = None;
    }

    fn propagate<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        stop: Stop,
        top: C,
    ) -> Result<Propagated, Wipeout> {
        self.blamed = None;
        self.deliver(graph, None);
        let mut steps = 0;
        loop {
            if graph.range_fault().is_some() {
                return Ok(Propagated::Stopped);
            }
            if let Stop::AfterSteps(budget) = stop
                && steps == budget
            {
                return Ok(Propagated::Stopped);
            }
            let Some(ran) = self.step(graph, top.clone())? else {
                return Ok(Propagated::Fixpoint);
            };
            steps += 1;
            self.deliver(graph, Some(ran));
        }
    }

    /// Runs the next propagator of the first class with queued work, and
    /// returns that class, or `None` if no class has queued work.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        top: C,
    ) -> Result<Option<Class>, Wipeout> {
        let blamed = &mut self.blamed;
        if let Some(hard) = &mut self.hard
            && hard.step(graph, top.clone(), blamed)?
        {
            return Ok(Some(Class::Hard));
        }
        if let Some(reductions) = &mut self.reductions
            && reductions.step(graph, top.clone(), blamed)?
        {
            return Ok(Some(Class::Reductions));
        }
        if let Some(unary_projection) = &mut self.unary_projection
            && unary_projection.step(graph, top.clone(), blamed)?
        {
            return Ok(Some(Class::UnaryProjection));
        }
        if let Some(edge_projection) = &mut self.edge_projection
            && edge_projection.step(graph, top.clone(), blamed)?
        {
            return Ok(Some(Class::EdgeProjection));
        }
        if let Some(directional_projection) = &mut self.directional_projection
            && directional_projection.step(graph, top.clone(), blamed)?
        {
            return Ok(Some(Class::DirectionalProjection));
        }
        if let Some(existential_projection) = &mut self.existential_projection
            && existential_projection.step(graph, top.clone(), blamed)?
        {
            // A repair raises unary costs, and directional projection must
            // revise those nodes even at or after the last one of its wave,
            // or i64 runs would lose the FDAC* closure.
            if let Some(directional_projection) = &mut self.directional_projection {
                directional_projection.end_wave();
            }
            return Ok(Some(Class::ExistentialProjection));
        }
        if let Some(dead_end_elimination) = &mut self.dead_end_elimination
            && dead_end_elimination.step(graph, top, blamed)?
        {
            return Ok(Some(Class::DeadEndElimination));
        }
        Ok(None)
    }

    /// Wakes every class but `ran`, the class that made them, on the graph's
    /// pending changes, oldest first, and marks them delivered.
    fn deliver<Obs: Observer<C>>(&mut self, graph: &mut WorkingGraph<'_, C, Obs>, ran: Option<Class>) {
        for change in graph.pending_changes() {
            if let Some(hard) = &mut self.hard
                && ran != Some(Class::Hard)
            {
                hard.notify(graph, change);
            }
            if let Some(reductions) = &mut self.reductions
                && ran != Some(Class::Reductions)
            {
                reductions.notify(graph, change);
            }
            if let Some(unary_projection) = &mut self.unary_projection
                && ran != Some(Class::UnaryProjection)
            {
                unary_projection.notify(graph, change);
            }
            if let Some(edge_projection) = &mut self.edge_projection
                && ran != Some(Class::EdgeProjection)
            {
                edge_projection.notify(graph, change);
            }
            if let Some(directional_projection) = &mut self.directional_projection
                && ran != Some(Class::DirectionalProjection)
            {
                directional_projection.notify(graph, change);
            }
            if let Some(existential_projection) = &mut self.existential_projection
                && ran != Some(Class::ExistentialProjection)
            {
                existential_projection.notify(graph, change);
            }
            if let Some(dead_end_elimination) = &mut self.dead_end_elimination
                && ran != Some(Class::DeadEndElimination)
            {
                dead_end_elimination.notify(graph, change);
            }
        }
        graph.mark_changes_delivered();
    }

    fn clear(&mut self) {
        if let Some(hard) = &mut self.hard {
            hard.clear();
        }
        if let Some(reductions) = &mut self.reductions {
            reductions.clear();
        }
        if let Some(unary_projection) = &mut self.unary_projection {
            unary_projection.clear();
        }
        if let Some(edge_projection) = &mut self.edge_projection {
            edge_projection.clear();
        }
        if let Some(directional_projection) = &mut self.directional_projection {
            directional_projection.clear();
        }
        if let Some(existential_projection) = &mut self.existential_projection {
            existential_projection.clear();
        }
        if let Some(dead_end_elimination) = &mut self.dead_end_elimination {
            dead_end_elimination.clear();
        }
    }
}

/// A class of propagators that share a priority and queue their own work.
///
/// Each class also has a `clear` method, which drops all its queued work.
trait PropagatorClass<C: Cost> {
    /// Queues the propagators that `change`, made outside the class, can
    /// wake. The graph is read after the change, and possibly after later
    /// ones.
    fn notify<Obs: Observer<C>>(&mut self, graph: &WorkingGraph<'_, C, Obs>, change: GraphChange);

    /// Runs the next queued propagator, pruning against `top`, which queues
    /// whatever its own writes can wake in this class. Returns whether
    /// anything was queued.
    ///
    /// A propagator that works on edges sets `blamed` to each edge before it
    /// writes to it (see [`Engine::blamed_edge`]); others leave it.
    fn step<Obs: Observer<C>>(
        &mut self,
        graph: &mut WorkingGraph<'_, C, Obs>,
        top: C,
        blamed: &mut Option<GraphEdge>,
    ) -> Result<bool, Wipeout>;
}

/// A FIFO queue of indices, each queued at most once at a time.
#[derive(Debug, Clone, Default)]
struct Worklist {
    queue: VecDeque<usize>,
    queued: Vec<bool>,
}

impl Worklist {
    /// Returns a queue holding every index below `len` in ascending order.
    fn full(len: usize) -> Self {
        Self {
            queue: (0..len).collect(),
            queued: vec![true; len],
        }
    }

    /// Queues `index` unless it is already queued.
    #[inline]
    fn push(&mut self, index: usize) {
        // Reductions create edges, so edge indices grow.
        if index >= self.queued.len() {
            self.queued.resize(index + 1, false);
        }
        if !self.queued[index] {
            self.queued[index] = true;
            self.queue.push_back(index);
        }
    }

    #[inline]
    fn pop(&mut self) -> Option<usize> {
        let index = self.queue.pop_front()?;
        self.queued[index] = false;
        Some(index)
    }

    fn clear(&mut self) {
        for index in self.queue.drain(..) {
            self.queued[index] = false;
        }
    }
}

/// Returns the worklist index of the `side` endpoint of `edge`.
fn endpoint_index(edge: GraphEdge, side: Side) -> usize {
    let offset = match side {
        Side::First => 0,
        Side::Second => 1,
    };
    2 * edge.index() + offset
}

/// Returns the edge and side of the endpoint with worklist index `index`.
fn endpoint_at(index: usize) -> (GraphEdge, Side) {
    let side = if index.is_multiple_of(2) {
        Side::First
    } else {
        Side::Second
    };
    (GraphEdge::new(index / 2), side)
}

#[cfg(test)]
mod tests {
    use campion_testkit::property_config;
    use proptest::prelude::*;
    use proptest::sample::Index;
    use proptest::test_runner::TestCaseError;

    use super::full_supports::FullSupports;
    use super::*;
    use crate::bitset::Bitset;
    use crate::certificate::Rejection;
    use crate::model::{Assignment, Instance, Matrix};
    use crate::reduction::lowest;
    use crate::testing::{Priced, finite_assignments, generated, is_within_domains};
    use crate::working::{
        Adjacent, AtFirst, AtSecond, EdgeEvidence, EventKind, Explanation, Orientation, Reason, Recorded, Recorder,
        WorkerId,
    };

    const INF: i64 = i64::MAX;

    const HARD: Classes = Classes {
        hard: true,
        reductions: None,
        unary_projection: false,
        edge_projection: false,
        directional_projection: false,
        existential_projection: None,
        dead_end_elimination: false,
    };

    /// Both projections alone, so that every edge stays.
    const PROJECTIONS: Classes = Classes {
        hard: false,
        reductions: None,
        unary_projection: true,
        edge_projection: true,
        directional_projection: false,
        existential_projection: None,
        dead_end_elimination: false,
    };

    /// R0, RE and RI alone, the rules search runs by default.
    const SEARCH_RULES: Rules = Rules {
        degree_two: false,
        merge: false,
    };

    /// The configurations whose fixpoints come with a certificate: unary
    /// projection alone, with edge projection, with both and directional
    /// projection, and with existential projection as well, on a budget of
    /// one repair, which often runs out, and of 10,000, all after hard
    /// propagation and R0, RE and RI.
    const CERTIFIED: [Classes; 5] = [
        Classes {
            hard: true,
            reductions: Some(SEARCH_RULES),
            unary_projection: true,
            edge_projection: false,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        },
        Classes {
            hard: true,
            reductions: Some(SEARCH_RULES),
            unary_projection: true,
            edge_projection: true,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        },
        FDAC,
        Classes {
            existential_projection: Some(1),
            ..FDAC
        },
        Classes {
            existential_projection: Some(10_000),
            ..FDAC
        },
    ];

    /// Hard propagation, R0, RE and RI, both projections and directional
    /// projection.
    const FDAC: Classes = Classes {
        hard: true,
        reductions: Some(SEARCH_RULES),
        unary_projection: true,
        edge_projection: true,
        directional_projection: true,
        existential_projection: None,
        dead_end_elimination: false,
    };

    /// Every class but existential projection with every elimination rule,
    /// so that directional projection meets created edges.
    const FDAC_ALL_RULES: Classes = Classes {
        reductions: Some(Rules::ALL),
        ..CERTIFIED[2]
    };

    /// Every class with every elimination rule, so that existential
    /// projection meets created edges.
    const EDAC_ALL_RULES: Classes = Classes {
        reductions: Some(Rules::ALL),
        ..CERTIFIED[4]
    };

    /// Hard propagation, each set of elimination rules that search or the
    /// heuristic runs, and the projections over them, with and without
    /// directional projection, and with existential projection as well.
    const CONFIGURATIONS: [Classes; 11] = [
        HARD,
        Classes {
            hard: true,
            reductions: Some(SEARCH_RULES),
            unary_projection: false,
            edge_projection: false,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        },
        Classes {
            hard: true,
            reductions: Some(Rules::ALL),
            unary_projection: false,
            edge_projection: false,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        },
        CERTIFIED[0],
        CERTIFIED[1],
        Classes {
            hard: true,
            reductions: Some(Rules::ALL),
            unary_projection: true,
            edge_projection: true,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        },
        CERTIFIED[2],
        FDAC_ALL_RULES,
        CERTIFIED[3],
        CERTIFIED[4],
        EDAC_ALL_RULES,
    ];

    /// `classes` with dead-end elimination.
    const fn with_dee(classes: Classes) -> Classes {
        Classes {
            dead_end_elimination: true,
            ..classes
        }
    }

    /// Dead-end elimination over AC*, FDAC*, EDAC* on budgets of one repair
    /// and of 10,000, all after hard propagation and R0, RE and RI, and over
    /// EDAC* with every elimination rule. Dead-end elimination keeps an
    /// optimum below top but not every assignment below it, so these stay
    /// out of the tests that check that every one survives.
    const DEE: [Classes; 5] = [
        with_dee(CERTIFIED[1]),
        with_dee(CERTIFIED[2]),
        with_dee(CERTIFIED[3]),
        with_dee(CERTIFIED[4]),
        with_dee(EDAC_ALL_RULES),
    ];

    /// Dead-end elimination over hard propagation and both projections,
    /// with and without directional and existential projection, and no
    /// reductions, so that every node stays and an assignment's cost can be
    /// read from the instance alone.
    const DEE_WITHOUT_REDUCTIONS: [Classes; 3] = [
        with_dee(Classes {
            hard: true,
            ..PROJECTIONS
        }),
        with_dee(Classes {
            hard: true,
            ..projections_with(None)
        }),
        with_dee(Classes {
            hard: true,
            ..projections_with(Some(10_000))
        }),
    ];

    /// A drawn node and option, for a decision that removes the option.
    type Draw = (Index, Index);

    /// Removes the option that `draw` picks, as a decision, if its node is
    /// not eliminated and has another live option, and `is_allowed` accepts
    /// the node and option. Returns the node and option it removed.
    fn decide_where<C: Cost + Copy, Obs: Observer<C>>(
        graph: &mut WorkingGraph<'_, C, Obs>,
        (node, option): Draw,
        is_allowed: impl Fn(NodeId, usize) -> bool,
    ) -> Option<(NodeId, usize)> {
        let node = NodeId::new(node.index(graph.node_count()));
        let option = option.index(graph.domain(node).len());
        let is_decidable = !graph.is_eliminated(node)
            && graph.domain(node).contains(option)
            && graph.domain(node).count() > 1
            && is_allowed(node, option);
        is_decidable.then(|| {
            graph.remove_option(node, option, Reason::ANY_DECISION);
            (node, option)
        })
    }

    fn decide(graph: &mut WorkingGraph<'_, i64>, draw: Draw) -> Option<(NodeId, usize)> {
        decide_where(graph, draw, |_, _| true)
    }

    /// Returns the arc-consistency closure of the ∞ costs of `instance`
    /// within `domains`, computed from the instance's tables alone: it removes
    /// options with an ∞ unary cost, and options whose cost with every live
    /// option across some edge is ∞, until nothing changes.
    fn naive_closure(instance: &Instance<i64>, mut domains: Vec<Bitset>) -> Vec<Bitset> {
        let is_infinite_unary = |node: usize, option| {
            let node = instance.node(NodeId::new(node));
            instance.vector(node.costs())[option] == INF
        };
        let mut changed = true;
        while changed {
            changed = false;
            for (node, domain) in domains.iter_mut().enumerate() {
                for option in domain.clone().iter() {
                    if is_infinite_unary(node, option) {
                        domain.remove(option);
                        changed = true;
                    }
                }
            }
            for edge in instance.edges() {
                let matrix = instance.matrix(edge.matrix());
                let (first, second) = (edge.first().index(), edge.second().index());
                for row in domains[first].clone().iter() {
                    if domains[second].iter().all(|col| matrix.cost(row, col) == INF) {
                        domains[first].remove(row);
                        changed = true;
                    }
                }
                for col in domains[second].clone().iter() {
                    if domains[first].iter().all(|row| matrix.cost(row, col) == INF) {
                        domains[second].remove(col);
                        changed = true;
                    }
                }
            }
        }
        domains
    }

    fn domains<Obs: Observer<i64>>(graph: &WorkingGraph<'_, i64, Obs>) -> Vec<Bitset> {
        (0..graph.node_count())
            .map(|node| graph.domain(NodeId::new(node)).clone())
            .collect()
    }

    /// Checks that `result` wipes out exactly when the closure `expected`
    /// empties a domain, and that the graph's domains are the closure
    /// otherwise.
    fn check_closure(
        graph: &WorkingGraph<'_, i64>,
        result: Result<Propagated, Wipeout>,
        expected: &[Bitset],
    ) -> Result<(), TestCaseError> {
        let is_wiped_out = expected.iter().any(|domain| domain.count() == 0);
        prop_assert_eq!(result.is_err(), is_wiped_out);
        if !is_wiped_out {
            prop_assert_eq!(domains(graph), expected);
        }
        Ok(())
    }

    /// Returns the tops to prune against: ∞, and one above the optimum, if
    /// there is one, below which only the optimal assignments lie.
    fn tops(finite: &[Priced<i64>]) -> Vec<i64> {
        let optimum = finite.iter().map(|priced| priced.cost).min();
        [INF].into_iter().chain(optimum.map(|cost| cost + 1)).collect()
    }

    /// Checks that every assignment in `finite` that costs less than `top`
    /// keeps all its options live, and that `result` wipes out only if there
    /// is none.
    fn check_soundness<C: Cost + Copy>(
        graph: &WorkingGraph<'_, C>,
        result: Result<Propagated, Wipeout>,
        finite: &[Priced<C>],
        top: C,
    ) -> Result<(), TestCaseError> {
        let mut kept = finite.iter().filter(|priced| priced.cost < top);
        prop_assert!(result.is_ok() || kept.clone().next().is_none());
        prop_assert!(kept.all(|priced| is_within_domains(graph, &priced.assignment)));
        Ok(())
    }

    /// Checks that `result` wipes out only if no assignment in `finite` costs
    /// less than `top`, and otherwise that one of least cost below `top`
    /// keeps all its options live: the weaker soundness of dead-end
    /// elimination.
    fn check_keeps_an_optimum<C: Cost + Copy>(
        graph: &WorkingGraph<'_, C>,
        result: Result<Propagated, Wipeout>,
        finite: &[Priced<C>],
        top: C,
    ) -> Result<(), TestCaseError> {
        let below = finite.iter().filter(|priced| priced.cost < top);
        let Some(least) = below
            .clone()
            .map(|priced| priced.cost)
            .reduce(|a, b| if b < a { b } else { a })
        else {
            return Ok(());
        };
        prop_assert!(result.is_ok());
        let mut optimal = below.filter(|priced| priced.cost == least);
        prop_assert!(optimal.any(|priced| is_within_domains(graph, &priced.assignment)));
        Ok(())
    }

    /// Returns the removals that `graph`'s recorder saw, oldest first, each
    /// as its node, option and explanation.
    fn removals(graph: &WorkingGraph<'_, i64, Recorder<i64>>) -> Vec<(NodeId, usize, Explanation<'static, i64>)> {
        let events = graph.observer().0.iter();
        events
            .filter_map(|recorded| match recorded {
                Recorded::Kernel(event) => match &event.kind {
                    EventKind::OptionRemoved {
                        node,
                        option,
                        explanation,
                        ..
                    } => Some((*node, *option, explanation.clone())),
                    _ => None,
                },
                Recorded::NodeEliminated { .. } => None,
            })
            .collect()
    }

    /// Checks every dominance removal that `graph`'s recorder saw against
    /// the instance: within the domains just before it, which it rebuilds
    /// from `initial` and the earlier removals, the witness is live, and
    /// every assignment in `finite` that takes the removed option and costs
    /// less than the removal's top costs no less with the witness instead.
    fn check_dominance_witnesses(
        graph: &WorkingGraph<'_, i64, Recorder<i64>>,
        initial: &[Bitset],
        finite: &[Priced<i64>],
    ) -> Result<(), TestCaseError> {
        let instance = graph.instance();
        let mut domains = initial.to_vec();
        for (node, option, explanation) in removals(graph) {
            if let Explanation::Dominance { witness, top } = explanation {
                prop_assert!(domains[node.index()].contains(witness));
                let replaceable = finite.iter().filter(|priced| {
                    priced.assignment[node.index()] == option
                        && priced.cost < top
                        && priced
                            .assignment
                            .iter()
                            .enumerate()
                            .all(|(at, &chosen)| domains[at].contains(chosen))
                });
                for priced in replaceable {
                    let mut replaced = priced.assignment.clone();
                    replaced[node.index()] = witness;
                    let cost = instance.total_cost(&replaced).minus(instance.offset());
                    prop_assert!(cost <= priced.cost, "{:?} for {:?}", replaced, priced);
                }
            }
            domains[node.index()].remove(option);
        }
        Ok(())
    }

    /// Checks, after a run of `classes` to a fixpoint that pruned against
    /// `top`, that c₀ is at most the cost of every assignment in `finite`
    /// within the domains, that the projections of `classes` reached their fixpoint, and that
    /// the independent check accepts the graph's certificate and rejects it
    /// with an entry perturbed at the nodes or edge that `pick` draws.
    fn check_bound(
        graph: &WorkingGraph<'_, i64>,
        classes: Classes,
        finite: &[Priced<i64>],
        top: i64,
        pick: Index,
    ) -> Result<(), TestCaseError> {
        let within = finite
            .iter()
            .filter(|priced| is_within_domains(graph, &priced.assignment));
        prop_assert!(within.clone().all(|priced| graph.constant() <= priced.cost));
        check_projected(graph, classes, top)?;
        let instance = graph.instance();
        let certificate = graph.certificate().expect("R0, RE and RI create no edges");
        prop_assert_eq!(certificate.bound, graph.constant());
        prop_assert_eq!(certificate.check(instance), Ok(()));
        check_rejections(graph, &certificate, pick)
    }

    /// Checks that perturbing one entry of `certificate`, the graph's, so
    /// that a cost over live options turns negative makes the check reject
    /// it: a Δ entry of an edge, and a node's projected amount with the
    /// bound.
    fn check_rejections(
        graph: &WorkingGraph<'_, i64>,
        certificate: &crate::certificate::Certificate,
        pick: Index,
    ) -> Result<(), TestCaseError> {
        const LARGE: i64 = 1 << 40;
        let instance = graph.instance();
        // Live option pairs at finite cost, each as the edge and its first
        // endpoint's option.
        let finite_pairs: Vec<(usize, usize)> = certificate
            .edges
            .iter()
            .enumerate()
            .flat_map(|(index, edge)| {
                let matrix = graph.matrix::<AtFirst>(GraphEdge::new(index));
                let rows = graph.domain(edge.first).iter();
                rows.filter(move |&row| graph.domain(edge.second).iter().any(|col| matrix.cost(row, col) != INF))
                    .map(move |row| (index, row))
            })
            .collect();
        if !finite_pairs.is_empty() {
            let (index, row) = *pick.get(&finite_pairs);
            let mut perturbed = certificate.clone();
            perturbed.edges[index].deltas[0][row] += LARGE;
            let edge = &certificate.edges[index];
            let rejected = matches!(
                perturbed.check(instance),
                Err(Rejection::NegativeEdge { first, second, first_option, .. })
                    if (first, second, first_option) == (edge.first, edge.second, row)
            );
            prop_assert!(rejected);
        }
        let node = NodeId::new(pick.index(graph.node_count()));
        let mut perturbed = certificate.clone();
        perturbed.projected[node.index()] += LARGE;
        perturbed.bound += LARGE;
        let rejected =
            matches!(perturbed.check(instance), Err(Rejection::NegativeUnary { node: at, .. }) if at == node);
        prop_assert!(rejected);
        Ok(())
    }

    /// Checks the fixpoint condition of the projections that `classes`
    /// enforce, pruning against `top`: each node that is not eliminated has a
    /// live option of zero reparametrised unary cost and none that reaches
    /// `top` from c₀, with edge projection each live option at either end of
    /// a live edge costs zero with some live option at the other end, and
    /// with directional projection each live option at the first end, the
    /// earlier node, also has a full support at the second end.
    fn check_projected(graph: &WorkingGraph<'_, i64>, classes: Classes, top: i64) -> Result<(), TestCaseError> {
        check_pruned(graph, top)?;
        for node in (0..graph.node_count()).map(NodeId::new) {
            if !graph.is_eliminated(node) {
                let least = graph
                    .domain(node)
                    .iter()
                    .map(|option| graph.unary_cost(node, option))
                    .min();
                prop_assert_eq!(least, Some(0), "at {:?}", node);
            }
        }
        if classes.edge_projection {
            for edge in (0..graph.edge_count()).map(GraphEdge::new) {
                if graph.is_live(edge) {
                    check_supports::<AtFirst>(graph, edge)?;
                    check_supports::<AtSecond>(graph, edge)?;
                }
            }
        }
        if classes.directional_projection {
            for edge in (0..graph.edge_count()).map(GraphEdge::new) {
                if graph.is_live(edge) {
                    check_full_supports(graph, edge)?;
                }
            }
        }
        Ok(())
    }

    /// Checks that each live option at the first endpoint of `edge` has a
    /// live option at the second endpoint with which the edge costs zero and
    /// whose unary cost is zero.
    fn check_full_supports(graph: &WorkingGraph<'_, i64>, edge: GraphEdge) -> Result<(), TestCaseError> {
        let matrix = graph.reparametrised::<AtFirst>(edge);
        let (first, second) = graph.endpoints(edge);
        let is_full_support = |own, other| matrix.cost(own, other) == 0 && graph.unary_cost(second, other) == 0;
        for own in graph.domain(first).iter() {
            prop_assert!(
                graph.domain(second).iter().any(|other| is_full_support(own, other)),
                "{:?} at {}",
                edge,
                own
            );
        }
        Ok(())
    }

    /// Checks that each node that is not eliminated has a live option of zero
    /// unary cost that, on each live edge at the node, has a full support at
    /// the other end: a live option with which the edge costs zero and whose
    /// unary cost is zero.
    fn check_existential_supports(graph: &WorkingGraph<'_, i64>) -> Result<(), TestCaseError> {
        for node in (0..graph.node_count()).map(NodeId::new) {
            if graph.is_eliminated(node) {
                continue;
            }
            let is_full_support = |entry: &Adjacent, own, other| {
                graph.reparametrised_cost(*entry, own, other) == 0 && graph.unary_cost(entry.neighbour, other) == 0
            };
            let is_supported = |own| {
                graph.unary_cost(node, own) == 0
                    && graph.adjacent(node).iter().all(|entry| {
                        let partner = graph.domain(entry.neighbour);
                        partner.iter().any(|other| is_full_support(entry, own, other))
                    })
            };
            prop_assert!(graph.domain(node).iter().any(is_supported), "at {:?}", node);
        }
        Ok(())
    }

    /// Returns whether `own` at the `side` endpoint of `edge` has a full cost
    /// not above zero with some live option at the other end, by a scan of
    /// every such option.
    fn is_fully_supported_by_scan(graph: &WorkingGraph<'_, i64>, edge: GraphEdge, side: Side, own: usize) -> bool {
        let partner = graph.endpoint(edge, side.other());
        let edge_cost = |other| match side {
            Side::First => graph.reparametrised::<AtFirst>(edge).cost(own, other),
            Side::Second => graph.reparametrised::<AtSecond>(edge).cost(own, other),
        };
        let full_costs = graph
            .domain(partner)
            .iter()
            .map(|other| edge_cost(other).plus(graph.unary_cost(partner, other)));
        lowest(full_costs) <= 0
    }

    /// Checks that `full_supports` answers every live option of both
    /// endpoints of every live edge as a scan does.
    fn check_residual_full_supports(
        full_supports: &mut FullSupports<i64>,
        graph: &WorkingGraph<'_, i64>,
    ) -> Result<(), TestCaseError> {
        let live = (0..graph.edge_count())
            .map(GraphEdge::new)
            .filter(|&edge| graph.is_live(edge));
        for edge in live {
            for side in [Side::First, Side::Second] {
                for own in graph.domain(graph.endpoint(edge, side)).iter() {
                    prop_assert_eq!(
                        full_supports.is_supported(graph, edge, side, own),
                        is_fully_supported_by_scan(graph, edge, side, own),
                        "{:?} {:?} at {}",
                        edge,
                        side,
                        own
                    );
                }
            }
        }
        Ok(())
    }

    /// Checks that giving full supports across the `side` endpoint of `edge`
    /// with `full_supports` changes `graph` as it does with no residues.
    fn check_give_ignores_residues(
        full_supports: &mut FullSupports<i64>,
        graph: &mut WorkingGraph<'_, i64>,
        edge: GraphEdge,
        side: Side,
    ) -> Result<(), TestCaseError> {
        let mut reference = graph.clone();
        let mut expected_blamed = None;
        let expected = FullSupports::default().give(&mut reference, edge, side, &mut expected_blamed);
        let mut blamed = None;
        prop_assert_eq!(full_supports.give(graph, edge, side, &mut blamed), expected);
        prop_assert_eq!(blamed, expected_blamed);
        prop_assert_eq!(&*graph, &reference);
        Ok(())
    }

    /// Checks that no live option of a node that is not eliminated reaches
    /// `top` from c₀.
    fn check_pruned(graph: &WorkingGraph<'_, i64>, top: i64) -> Result<(), TestCaseError> {
        for node in (0..graph.node_count()).map(NodeId::new) {
            if !graph.is_eliminated(node) {
                let reaches = |option| graph.constant().plus(graph.unary_cost(node, option)) >= top;
                prop_assert!(!graph.domain(node).iter().any(reaches), "at {:?}", node);
            }
        }
        Ok(())
    }

    /// Checks that each live option at the endpoint `O` of `edge` costs zero
    /// with some live option at the other end.
    fn check_supports<O: Orientation>(graph: &WorkingGraph<'_, i64>, edge: GraphEdge) -> Result<(), TestCaseError> {
        let matrix = graph.reparametrised::<O>(edge);
        let partner = graph.domain(graph.endpoint(edge, O::SIDE.other()));
        for own in graph.domain(graph.endpoint(edge, O::SIDE)).iter() {
            prop_assert!(
                partner.iter().any(|other| matrix.cost(own, other) == 0),
                "{:?} at {}",
                edge,
                own
            );
        }
        Ok(())
    }

    #[test]
    fn an_infinite_upper_bound_stays_the_pruning_top_for_any_tolerance() {
        for epsilon in [0.0, DEFAULT_EPSILON] {
            assert_eq!(f64::pruning_top(f64::INFINITY, epsilon), f64::INFINITY);
        }
        assert_eq!(f64::pruning_top(10.0, 0.5), 15.0);
        assert_eq!(f64::pruning_top(0.25, 0.5), 0.75);
    }

    #[test]
    fn hard_propagation_finds_a_wipeout_by_the_caller_on_an_isolated_node() {
        let mut builder = Instance::builder();
        let node = builder.add_node(vec![0_i64]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&mut graph, HARD);
        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));

        graph.remove_option(node, 0, Reason::ANY_DECISION);

        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Err(Wipeout { node }));
    }

    /// After an undo, edge projection still holds the endpoints of the edge
    /// that RII created at index 2. Repeating the same writes must give the
    /// same state, so those stale endpoints must not be queued before the new
    /// edge's creation is passed on.
    #[test]
    fn a_repeated_run_after_undo_gives_the_same_state() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64; 3]).unwrap();
        let b = builder.add_node(vec![0_i64; 2]).unwrap();
        let x = builder.add_node(vec![0_i64; 2]).unwrap();
        let ax = builder.add_matrix(3, 2, vec![1, 4, 3, 2, 0, 0]).unwrap();
        let bx = builder.add_matrix(2, 2, vec![0, INF, INF, 0]).unwrap();
        builder.add_edge(a, x, ax).unwrap();
        builder.add_edge(b, x, bx).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&mut graph, PROJECTIONS);
        let start = graph.mark();
        let mut repeat = |graph: &mut WorkingGraph<'_, i64>| {
            graph.remove_option(a, 2, Reason::ANY_DECISION);
            crate::reduction::eliminate_degree_two(graph, x).unwrap();
            engine.run(graph, Stop::AtFixpoint, INF)
        };

        let first = repeat(&mut graph);
        let propagated = graph.clone();
        graph.undo_to(start);
        let second = repeat(&mut graph);

        assert_eq!(first, Ok(Propagated::Fixpoint));
        assert_eq!(second, first);
        assert_eq!(graph, propagated);
    }

    /// After an undo, edge projection still holds the endpoints of an
    /// unrelated edge that was created at index 2 and has as many options at
    /// each end as the edge that RII then creates there. The removal before
    /// that creation reaches the new edge, and must not queue the stale
    /// endpoints before the creation is passed on.
    #[test]
    fn a_created_edge_id_reused_by_an_unrelated_edge_gets_fresh_endpoint_records() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64; 3]).unwrap();
        let b = builder.add_node(vec![0_i64; 2]).unwrap();
        let x = builder.add_node(vec![0_i64; 2]).unwrap();
        let ax = builder.add_matrix(3, 2, vec![1, 4, 3, 2, 0, 0]).unwrap();
        let bx = builder.add_matrix(2, 2, vec![0, INF, INF, 0]).unwrap();
        builder.add_edge(a, x, ax).unwrap();
        builder.add_edge(b, x, bx).unwrap();
        let instance = builder.build().unwrap();
        let decide_and_reduce = |graph: &mut WorkingGraph<'_, i64>, engine: &mut Engine<i64>| {
            graph.remove_option(a, 2, Reason::ANY_DECISION);
            let created = crate::reduction::eliminate_degree_two(graph, x).unwrap();
            (created, engine.run(graph, Stop::AtFixpoint, INF))
        };
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&mut graph, PROJECTIONS);
        let start = graph.mark();
        let unrelated = graph.create_edge(a, b, Matrix::new(3, 2, vec![5, 0, 0, 5, 2, 2]), Vec::new(), x);
        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
        graph.undo_to(start);

        let (created, result) = decide_and_reduce(&mut graph, &mut engine);

        assert_eq!(created, unrelated);
        let mut reference = WorkingGraph::new(&instance);
        let mut reference_engine = Engine::new(&mut reference, PROJECTIONS);
        assert_eq!(result, decide_and_reduce(&mut reference, &mut reference_engine).1);
        assert_eq!(graph, reference);
    }

    /// Undo releases an edge from B, with two options, to X, and A, with
    /// three, takes its index. Residual full supports found on the released
    /// edge must not answer for the new one.
    #[test]
    fn a_created_edge_id_reused_by_an_edge_with_more_options_gets_fresh_residual_full_supports() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64; 3]).unwrap();
        let b = builder.add_node(vec![0_i64; 2]).unwrap();
        let x = builder.add_node(vec![0_i64, 1]).unwrap();
        let ab = builder.add_matrix(3, 2, vec![0; 6]).unwrap();
        builder.add_edge(a, b, ab).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let mut full_supports = FullSupports::default();
        let start = graph.mark();
        let released = graph.create_edge(b, x, Matrix::new(2, 2, vec![0, 3, 2, 0]), Vec::new(), b);
        check_residual_full_supports(&mut full_supports, &graph).unwrap();
        for side in [Side::First, Side::Second] {
            check_give_ignores_residues(&mut full_supports, &mut graph, released, side).unwrap();
        }
        graph.undo_to(start);

        let created = graph.create_edge(a, x, Matrix::new(3, 2, vec![2, 0, 0, 1, 1, 4]), Vec::new(), a);

        assert_eq!(created, released);
        check_residual_full_supports(&mut full_supports, &graph).unwrap();
        for side in [Side::First, Side::Second] {
            check_give_ignores_residues(&mut full_supports, &mut graph, created, side).unwrap();
        }
    }

    /// RII on X, whose options 0 and 1 copy those of A and B, creates an edge
    /// that allows only equal options of A and B, since option 2 of X is
    /// removed first. Removing option 0 of B then leaves option 0 of A
    /// without support across that edge. The kept explanation of that
    /// removal must read the derived matrix and X's domain at elimination
    /// after undo, after an unrelated edge reuses the index, and after the
    /// graph is dropped.
    #[test]
    fn a_kept_explanation_outlives_undo_id_reuse_and_the_graph() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64; 2]).unwrap();
        let b = builder.add_node(vec![0_i64; 2]).unwrap();
        let x = builder.add_node(vec![0_i64; 3]).unwrap();
        let ax = builder.add_matrix(2, 3, vec![0, INF, 0, INF, 0, INF]).unwrap();
        let bx = builder.add_matrix(2, 3, vec![0, INF, INF, INF, 0, 0]).unwrap();
        builder.add_edge(a, x, ax).unwrap();
        builder.add_edge(b, x, bx).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::with_observer(&instance, WorkerId::default(), Recorder::default());
        let mut engine = Engine::new(&mut graph, HARD);
        let start = graph.mark();
        graph.remove_option(x, 2, Reason::ANY_DECISION);
        let created = crate::reduction::eliminate_degree_two(&mut graph, x).unwrap();
        graph.remove_option(b, 0, Reason::ANY_DECISION);
        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
        let (inference, kept) = graph
            .observer()
            .0
            .iter()
            .find_map(|recorded| match recorded {
                Recorded::Kernel(event) => match &event.kind {
                    EventKind::OptionRemoved {
                        node,
                        option: 0,
                        inference,
                        explanation,
                        ..
                    } if *node == a => Some((*inference, explanation.clone())),
                    _ => None,
                },
                Recorded::NodeEliminated { .. } => None,
            })
            .unwrap();

        graph.undo_to(start);
        let unrelated = Matrix::new(2, 2, vec![5, 0, 0, 5]);
        let reused = graph.create_edge(a, b, unrelated.clone(), Vec::new(), x);
        graph.remove_option(b, 1, Reason::ANY_DECISION);
        drop(graph);

        assert_eq!(reused, created);
        let Explanation::InfiniteSupport(support) = kept else {
            panic!("A loses option 0 for lack of support, not {kept:?}");
        };
        assert_eq!(support.partner, b);
        assert_eq!(support.antecedents().collect::<Vec<_>>(), [0]);
        let EdgeEvidence::Created(edge) = &support.edge else {
            panic!("the support runs across the created edge");
        };
        assert_eq!(edge.endpoints(), (a, b));
        assert_eq!(edge.matrix(), &Matrix::new(2, 2, vec![0, INF, INF, 0]));
        assert_ne!(edge.matrix(), &unrelated);
        let origin = edge.origin();
        assert_eq!(origin.node, x);
        assert_eq!(origin.domain.iter().collect::<Vec<_>>(), [0, 1]);
        assert_eq!(support.derived_at(), Some(origin.derived_at));
        assert!(origin.derived_at <= inference);
    }

    /// Residues that edge projection found in a history that undo took back
    /// must not be trusted, even when the new history reaches the trail
    /// length at which the engine last reached a fixpoint.
    #[test]
    fn a_same_length_suffix_after_undo_past_the_fixpoint_is_not_trusted() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64; 2]).unwrap();
        let b = builder.add_node(vec![0_i64; 3]).unwrap();
        let c = builder.add_node(vec![0_i64; 8]).unwrap();
        let ab = builder.add_matrix(2, 3, vec![0, 1, 5, 5, 0, 0]).unwrap();
        builder.add_edge(a, b, ab).unwrap();
        let instance = builder.build().unwrap();
        let propagated = || {
            let mut graph = WorkingGraph::new(&instance);
            let mut engine = Engine::new(&mut graph, PROJECTIONS);
            assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
            (graph, engine)
        };
        // Removes option 0 of b, the residue of option 0 of a, and `padding`
        // options of c, which no edge joins.
        let decide = |graph: &mut WorkingGraph<'_, i64>, padding: usize| {
            graph.remove_option(b, 0, Reason::ANY_DECISION);
            for option in 0..padding {
                graph.remove_option(c, option, Reason::ANY_DECISION);
            }
        };
        let (mut graph, mut engine) = propagated();
        let first_fixpoint = graph.mark();
        // Option 0 of a moves its residue to option 1 of b, projecting 1.
        decide(&mut graph, 0);
        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
        let second_fixpoint = graph.mark();
        graph.undo_to(first_fixpoint);

        // Option 1 of b costs 1 with option 0 of a again, but stays its
        // residue, and is not among the removed options.
        decide(&mut graph, 0);
        let mut padding = 0;
        while graph.mark() < second_fixpoint {
            graph.remove_option(c, padding, Reason::ANY_DECISION);
            padding += 1;
        }
        assert_eq!(graph.mark(), second_fixpoint);
        let result = engine.run(&mut graph, Stop::AtFixpoint, INF);

        assert_eq!(result, Ok(Propagated::Fixpoint));
        check_projected(&graph, PROJECTIONS, INF).unwrap();
        let (mut reference, mut reference_engine) = propagated();
        decide(&mut reference, padding);
        assert_eq!(reference_engine.run(&mut reference, Stop::AtFixpoint, INF), result);
        assert_eq!(graph, reference);
    }

    #[test]
    fn a_lower_top_prunes_by_the_bound_without_other_changes() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64, 5, 10]).unwrap();
        let b = builder.add_node(vec![3, 4]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::with_observer(&instance, WorkerId::default(), Recorder::default());
        let unary_projection = Classes {
            hard: false,
            reductions: None,
            unary_projection: true,
            edge_projection: false,
            directional_projection: false,
            existential_projection: None,
            dead_end_elimination: false,
        };
        let mut engine = Engine::new(&mut graph, unary_projection);
        let mut run = |graph: &mut WorkingGraph<'_, i64, Recorder<i64>>, top| {
            assert_eq!(engine.run(graph, Stop::AtFixpoint, top), Ok(Propagated::Fixpoint));
        };
        run(&mut graph, INF);
        assert_eq!(graph.constant(), 3);
        assert_eq!(removals(&graph), []);
        run(&mut graph, 9);
        assert_eq!(removals(&graph), [(a, 2, Explanation::Bound { top: 9 })]);
        run(&mut graph, 8);

        assert_eq!(
            removals(&graph),
            [
                (a, 2, Explanation::Bound { top: 9 }),
                (a, 1, Explanation::Bound { top: 8 })
            ]
        );
        assert!(graph.domain(b).count() == 2);
    }

    #[test]
    fn ac_repairs_the_supports_that_an_extension_between_runs_took() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![3_i64, 0]).unwrap();
        builder.add_node(vec![0, 0]).unwrap();
        let matrix = builder.add_matrix(2, 2, vec![0, 1, 1, 0]).unwrap();
        builder.add_edge(a, NodeId::new(1), matrix).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&mut graph, PROJECTIONS);
        engine.run(&mut graph, Stop::AtFixpoint, INF).unwrap();
        let edge = GraphEdge::new(0);

        // Raises row 0 to [3, 4], which leaves option 0 of a without a
        // support, and option 0 of the other node without its residue.
        graph.extend_edge(edge, Side::First, 0, 3);
        engine.run(&mut graph, Stop::AtFixpoint, INF).unwrap();

        check_projected(&graph, PROJECTIONS, INF).unwrap();
        assert_eq!(graph.certificate().unwrap().check(&instance), Ok(()));
    }

    #[test]
    fn the_certificate_of_parallel_edges_sums_their_matrices() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64, 0]).unwrap();
        let b = builder.add_node(vec![0, 0]).unwrap();
        let ab = builder.add_matrix(2, 2, vec![1, 2, 3, 4]).unwrap();
        let ba = builder.add_matrix(2, 2, vec![1, 0, 0, 1]).unwrap();
        builder.add_edge(a, b, ab).unwrap();
        builder.add_edge(b, a, ba).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);

        Engine::new(&mut graph, PROJECTIONS)
            .run(&mut graph, Stop::AtFixpoint, INF)
            .unwrap();

        // The summed matrix is [[2, 2], [3, 5]], whose row minima are 2 and 3.
        assert_eq!(graph.constant(), 2);
        let certificate = graph.certificate().unwrap();
        assert_eq!(certificate.edges.len(), 1);
        assert_eq!(certificate.check(&instance), Ok(()));
    }

    /// Each node has a free option, and the edge costs nothing on the
    /// diagonal, so AC* leaves c₀ at zero. Directional projection moves the
    /// unit cost of option 0 of the later node into option 0 of the earlier
    /// node, which then costs 1 whatever it chooses, and c₀ reaches the
    /// optimum.
    #[test]
    fn directional_projection_raises_the_bound_where_ac_does_not() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![0_i64, 1]).unwrap();
        let b = builder.add_node(vec![1, 0]).unwrap();
        let differ = builder.add_matrix(2, 2, vec![0, 1, 1, 0]).unwrap();
        builder.add_edge(a, b, differ).unwrap();
        let instance = builder.build().unwrap();
        let propagated = |classes| {
            let mut graph = WorkingGraph::new(&instance);
            let result = Engine::new(&mut graph, classes).run(&mut graph, Stop::AtFixpoint, INF);
            assert_eq!(result, Ok(Propagated::Fixpoint));
            graph
        };
        let fdac = Classes {
            directional_projection: true,
            existential_projection: None,
            ..PROJECTIONS
        };

        let ac = propagated(PROJECTIONS);
        let graph = propagated(fdac);

        assert_eq!(ac.constant(), 0);
        assert_eq!(graph.constant(), 1);
        let optimum = finite_assignments(&instance).iter().map(|priced| priced.cost).min();
        assert_eq!(optimum, Some(1));
        check_projected(&graph, fdac, INF).unwrap();
        let certificate = graph.certificate().unwrap();
        assert_eq!(certificate.bound, 1);
        assert_eq!(certificate.check(&instance), Ok(()));
    }

    #[test]
    #[should_panic(expected = "directional projection runs only with both projections")]
    fn directional_projection_without_edge_projection_is_refused() {
        let mut builder = Instance::builder();
        builder.add_node(vec![0_i64]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let classes = Classes {
            edge_projection: false,
            directional_projection: true,
            existential_projection: None,
            ..PROJECTIONS
        };
        Engine::new(&mut graph, classes);
    }

    /// Both projections and dead-end elimination, without hard propagation
    /// or reductions, so that every node and edge stays.
    const DEE_ON_AC: Classes = with_dee(PROJECTIONS);

    /// Two nodes a and b with the unary costs `a` and `b`, joined by an edge
    /// whose rows, options of a, are `rows`, and the two nodes.
    fn pair_instance<const A: usize, const B: usize>(
        a: [i64; A],
        b: [i64; B],
        rows: [[i64; B]; A],
    ) -> (Instance<i64>, NodeId, NodeId) {
        let mut builder = Instance::builder();
        let first = builder.add_node(a.to_vec()).unwrap();
        let second = builder.add_node(b.to_vec()).unwrap();
        let matrix = builder.add_matrix(A, B, rows.concat()).unwrap();
        builder.add_edge(first, second, matrix).unwrap();
        (builder.build().unwrap(), first, second)
    }

    /// Runs `classes` on `instance` to a fixpoint against `top`, after
    /// queueing every pair if `every_pair`, and returns the graph.
    fn run_recorded(
        instance: &Instance<i64>,
        classes: Classes,
        top: i64,
        every_pair: bool,
    ) -> WorkingGraph<'_, i64, Recorder<i64>> {
        let mut graph = WorkingGraph::with_observer(instance, WorkerId::default(), Recorder::default());
        let mut engine = Engine::new(&mut graph, classes);
        if every_pair {
            engine.check_every_pair();
        }
        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, top), Ok(Propagated::Fixpoint));
        graph
    }

    /// Option 1 of a costs 1 more than option 0 with every option of b, so
    /// it never helps, but EDAC* has nothing to move: c₀ stays zero.
    #[test]
    fn dead_end_elimination_removes_an_option_that_edac_keeps() {
        let (instance, a, _) = pair_instance([0, 0], [0, 0], [[0, 1], [1, 1]]);
        let edac = projections_with(Some(10_000));

        let kept = run_recorded(&instance, edac, INF, false);
        let pruned = run_recorded(&instance, with_dee(edac), INF, false);

        assert_eq!(kept.domain(a).count(), 2);
        assert_eq!(pruned.domain(a).iter().collect::<Vec<_>>(), [0]);
        assert_eq!(
            removals(&pruned)[0],
            (a, 1, Explanation::Dominance { witness: 0, top: INF })
        );
    }

    /// Option 1 of a costs less than option 0 only with option 0 of b, at
    /// cost 22, which a top of 11 rules out.
    #[test]
    fn a_finite_top_discards_the_partner_options_that_could_not_be_better() {
        let (instance, a, b) = pair_instance([0, 2], [0, 10], [[0, 5], [20, 0]]);

        let at_infinity = run_recorded(&instance, DEE_ON_AC, INF, false);
        let below_eleven = run_recorded(&instance, DEE_ON_AC, 11, false);

        assert_eq!(removals(&at_infinity), []);
        assert_eq!(
            removals(&below_eleven),
            [
                (a, 1, Explanation::Dominance { witness: 0, top: 11 }),
                (b, 1, Explanation::Bound { top: 11 })
            ]
        );
    }

    /// Option 0 of a dominates option 2, and costs at most 2 with any
    /// option of b, so every option whose own cost is at least 2 goes with
    /// it in the same check.
    #[test]
    fn a_dominance_also_removes_every_option_at_least_the_witness_worst_cost() {
        let (instance, a, _) = pair_instance([0, 3, 5], [0, 0], [[0, 2], [0, 0], [0, 0]]);

        let graph = run_recorded(&instance, DEE_ON_AC, INF, false);

        let at_a: Vec<_> = removals(&graph).into_iter().filter(|&(node, ..)| node == a).collect();
        assert_eq!(
            at_a,
            [
                (a, 1, Explanation::Dominance { witness: 0, top: INF }),
                (a, 2, Explanation::Dominance { witness: 0, top: INF })
            ]
        );
    }

    /// Option 0 of a costs ∞ with option 1 of b, so it cannot dominate
    /// option 1, but option 1 dominates it: the ∞ is never admissible.
    #[test]
    fn infinite_costs_neither_dominate_nor_reach_the_subtraction() {
        let (instance, a, b) = pair_instance([0, 0], [0, 0], [[0, INF], [0, 0]]);

        let graph = run_recorded(&instance, DEE_ON_AC, INF, false);

        assert_eq!(
            removals(&graph),
            [
                (a, 0, Explanation::Dominance { witness: 1, top: INF }),
                (b, 1, Explanation::Dominance { witness: 0, top: INF })
            ]
        );
    }

    /// Identical options dominate each other, and the lowest stays.
    #[test]
    fn identical_options_leave_the_lowest() {
        let mut builder = Instance::builder();
        let node = builder.add_node(vec![2_i64, 2, 2]).unwrap();
        let instance = builder.build().unwrap();

        let graph = run_recorded(&instance, DEE_ON_AC, INF, false);

        assert_eq!(graph.domain(node).iter().collect::<Vec<_>>(), [0]);
        assert_eq!(
            removals(&graph),
            [
                (node, 1, Explanation::Dominance { witness: 0, top: INF }),
                (node, 2, Explanation::Dominance { witness: 0, top: INF })
            ]
        );
    }

    /// The restricted pair of a, options 0 and 2, is no dominance, but
    /// option 0 dominates option 1, which only a check of every pair finds.
    #[test]
    fn checking_every_pair_finds_a_dominance_the_restricted_pair_misses() {
        let (instance, a, _) = pair_instance([0, 1, 1], [0, 0], [[0, 3], [0, 3], [3, 0]]);

        let restricted = run_recorded(&instance, DEE_ON_AC, INF, false);
        let every_pair = run_recorded(&instance, DEE_ON_AC, INF, true);

        assert_eq!(removals(&restricted), []);
        assert_eq!(
            removals(&every_pair),
            [(a, 1, Explanation::Dominance { witness: 0, top: INF })]
        );
    }

    #[test]
    #[should_panic(expected = "dead-end elimination runs only with both projections")]
    fn dead_end_elimination_without_the_projections_is_refused() {
        let mut builder = Instance::builder();
        builder.add_node(vec![0_i64]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        Engine::new(&mut graph, with_dee(HARD));
    }

    /// Two nodes x₀ and x₁ meet a later node y. Each x has a free option
    /// with a full support at y, so FDAC* holds with c₀ at zero. But no
    /// option of y is fully supported on both edges at once: option 0 costs 1
    /// with x₀ unless x₀ pays 1, and option 1 likewise with x₁. Each gadget
    /// costs 1 whatever it chooses. `gadgets` copies of it are joined to
    /// nothing else, and `y_options` gives y spare options that cost 5 and
    /// nothing on the edges.
    fn eac_gadgets(gadgets: usize, y_options: usize) -> Instance<i64> {
        let mut builder = Instance::builder();
        let mut y_unary = vec![0, 0];
        y_unary.resize(y_options, 5);
        let row = |cells: [i64; 2]| {
            let mut row = cells.to_vec();
            row.resize(y_options, 0);
            row
        };
        let x0y = [row([1, 0]), row([0, 0])].concat();
        let x1y = [row([0, 1]), row([0, 0])].concat();
        for _ in 0..gadgets {
            let x0 = builder.add_node(vec![0_i64, 1]).unwrap();
            let x1 = builder.add_node(vec![0, 1]).unwrap();
            let y = builder.add_node(y_unary.clone()).unwrap();
            let x0y = builder.add_matrix(2, y_options, x0y.clone()).unwrap();
            let x1y = builder.add_matrix(2, y_options, x1y.clone()).unwrap();
            builder.add_edge(x0, y, x0y).unwrap();
            builder.add_edge(x1, y, x1y).unwrap();
        }
        builder.build().unwrap()
    }

    /// Both projections, directional projection and, with a budget,
    /// existential projection, without hard propagation or reductions, so
    /// that every node and edge stays.
    const fn projections_with(existential_projection: Option<u64>) -> Classes {
        Classes {
            directional_projection: true,
            existential_projection,
            ..PROJECTIONS
        }
    }

    #[test]
    fn existential_projection_raises_the_bound_where_fdac_does_not() {
        let instance = eac_gadgets(1, 2);
        let propagated = |classes| {
            let mut graph = WorkingGraph::new(&instance);
            let mut engine = Engine::new(&mut graph, classes);
            assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
            (graph, engine.fell_back_to_fdac())
        };
        let edac = projections_with(Some(1));

        let (fdac, _) = propagated(projections_with(None));
        let (graph, fell_back) = propagated(edac);

        assert_eq!(fdac.constant(), 0);
        assert_eq!(graph.constant(), 1);
        assert!(!fell_back);
        let optimum = finite_assignments(&instance).iter().map(|priced| priced.cost).min();
        assert_eq!(optimum, Some(1));
        check_projected(&graph, edac, INF).unwrap();
        check_existential_supports(&graph).unwrap();
        let certificate = graph.certificate().unwrap();
        assert_eq!(certificate.bound, 1);
        assert_eq!(certificate.check(&instance), Ok(()));
    }

    #[test]
    fn an_exhausted_budget_falls_back_to_the_fdac_state() {
        let instance = eac_gadgets(1, 2);
        let propagated = |classes| {
            let mut graph = WorkingGraph::new(&instance);
            let mut engine = Engine::new(&mut graph, classes);
            let result = engine.run(&mut graph, Stop::AtFixpoint, INF);
            (graph, result, engine.fell_back_to_fdac())
        };

        let (fdac, _, _) = propagated(projections_with(None));
        let (exhausted, exhausted_result, exhausted_fell_back) = propagated(projections_with(Some(0)));
        let (sufficient, sufficient_result, sufficient_fell_back) = propagated(projections_with(Some(1)));

        assert_eq!(exhausted_result, Ok(Propagated::Fixpoint));
        assert!(exhausted_fell_back);
        check_projected(&exhausted, projections_with(Some(0)), INF).unwrap();
        assert_eq!(exhausted, fdac);
        assert_eq!(sufficient_result, Ok(Propagated::Fixpoint));
        assert!(!sufficient_fell_back);
        assert_eq!(sufficient.constant(), 1);
        check_existential_supports(&sufficient).unwrap();
    }

    /// With two gadgets and a budget of one repair, the root run repairs the
    /// first gadget and runs out at the second. A decision that removes a
    /// spare option of the second gadget's y wakes it, and the next run, with
    /// a fresh budget, repairs it. A budget carried over would leave c₀ at 1.
    #[test]
    fn the_budget_resets_for_each_run_and_repeats_after_undo() {
        let instance = eac_gadgets(2, 3);
        let second_y = NodeId::new(5);
        let mut graph = WorkingGraph::new(&instance);
        let mut engine = Engine::new(&mut graph, projections_with(Some(1)));

        assert_eq!(engine.run(&mut graph, Stop::AtFixpoint, INF), Ok(Propagated::Fixpoint));
        assert!(engine.fell_back_to_fdac());
        assert_eq!(graph.constant(), 1);
        let before = graph.mark();
        let mut decide_and_run = |graph: &mut WorkingGraph<'_, i64>| {
            graph.remove_option(second_y, 2, Reason::ANY_DECISION);
            let result = engine.run(graph, Stop::AtFixpoint, INF);
            (result, engine.fell_back_to_fdac())
        };
        let decided = decide_and_run(&mut graph);
        let propagated = graph.clone();
        graph.undo_to(before);
        let repeated = decide_and_run(&mut graph);

        assert_eq!(decided, (Ok(Propagated::Fixpoint), false));
        assert_eq!(propagated.constant(), 2);
        check_existential_supports(&propagated).unwrap();
        assert_eq!(repeated, decided);
        assert_eq!(graph, propagated);
    }

    #[test]
    #[should_panic(expected = "existential projection runs only with directional projection")]
    fn existential_projection_without_directional_projection_is_refused() {
        let mut builder = Instance::builder();
        builder.add_node(vec![0_i64]).unwrap();
        let instance = builder.build().unwrap();
        let mut graph = WorkingGraph::new(&instance);
        let classes = Classes {
            existential_projection: Some(1),
            ..PROJECTIONS
        };
        Engine::new(&mut graph, classes);
    }

    /// On this f64 instance, found by a property search, rounding keeps
    /// raising the unary costs of nodes that a wave has passed, and without
    /// the stopping rule the waves would never end. The run ends at a
    /// fixpoint anyway, the same on every run, in the weaker state that the
    /// rule allows: option 2 of node 0 has no exact full support at node 1,
    /// but option 2 of node 1 is one but for a unary cost a rounding error
    /// above zero.
    #[test]
    fn an_f64_run_that_rounding_would_keep_restarting_ends_at_a_weaker_fixpoint() {
        let mut builder = Instance::builder();
        let a = builder.add_node(vec![-0.4, 0.0, -0.3]).unwrap();
        let b = builder.add_node(vec![-0.4, -0.2, 0.4]).unwrap();
        let c = builder.add_node(vec![-0.4, -0.5, 0.3, -0.3]).unwrap();
        let ab = builder
            .add_matrix(3, 3, vec![-0.1, 0.2, 0.4, -0.3, -0.1, 0.3, 0.2, 0.2, -0.4])
            .unwrap();
        let ac = builder
            .add_matrix(
                3,
                4,
                vec![-0.2, -0.1, -0.4, 0.2, -0.5, -0.3, -0.2, 0.0, 0.5, 0.4, 0.5, -0.1],
            )
            .unwrap();
        let bc = builder
            .add_matrix(
                3,
                4,
                vec![0.0, 0.1, 0.0, f64::INFINITY, -0.1, 0.3, -0.3, 0.4, 0.3, -0.3, 0.5, -0.3],
            )
            .unwrap();
        builder.add_edge(a, b, ab).unwrap();
        builder.add_edge(a, c, ac).unwrap();
        builder.add_edge(b, c, bc).unwrap();
        let instance = builder.build().unwrap();
        let propagated = || {
            let mut graph = WorkingGraph::new(&instance);
            let result = Engine::new(&mut graph, CERTIFIED[2]).run(&mut graph, Stop::AtFixpoint, f64::INFINITY);
            (graph, result)
        };

        let (graph, result) = propagated();

        assert_eq!(result, Ok(Propagated::Fixpoint));
        assert_eq!(propagated().0, graph);
        let edge = GraphEdge::new(0);
        assert_eq!(graph.endpoints(edge), (a, b));
        let matrix = graph.reparametrised::<AtFirst>(edge);
        let full_cost = |other| matrix.cost(2, other) + graph.unary_cost(b, other);
        assert!(graph.domain(b).iter().all(|other| full_cost(other) > 0.0));
        assert_eq!(matrix.cost(2, 2), 0.0);
        let hair = graph.unary_cost(b, 2);
        assert!(hair > 0.0 && hair < 1e-12, "{hair}");
    }

    /// What a history that undo abandons ends with after its decisions.
    #[derive(Debug, Clone, Copy)]
    enum Ending {
        Nothing,
        /// An edge between the first two nodes that no live edge joins.
        CreatedEdge,
        /// RII at the first node of degree two.
        DegreeTwo,
    }

    fn endings() -> impl Strategy<Value = Ending> {
        prop_oneof![
            Just(Ending::Nothing),
            Just(Ending::CreatedEdge),
            Just(Ending::DegreeTwo)
        ]
    }

    /// Applies `ending` to `graph`, if a node allows it.
    fn end_history(graph: &mut WorkingGraph<'_, i64>, ending: Ending) {
        let live = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node));
        match ending {
            Ending::Nothing => {}
            Ending::CreatedEdge => {
                let unjoined = live
                    .clone()
                    .flat_map(|first| live.clone().map(move |second| (first, second)))
                    .find(|&(first, second)| {
                        first < second && graph.adjacent(first).iter().all(|entry| entry.neighbour != second)
                    });
                if let Some((first, second)) = unjoined {
                    let instance = graph.instance();
                    let (rows, cols) = (instance.domain_size(first), instance.domain_size(second));
                    graph.create_edge(
                        first,
                        second,
                        Matrix::new(rows, cols, vec![1; rows * cols]),
                        Vec::new(),
                        first,
                    );
                }
            }
            Ending::DegreeTwo => {
                if let Some(node) = live.clone().find(|&node| graph.degree(node) == 2) {
                    // A wipeout is undone with the rest of the history.
                    let _ = crate::reduction::eliminate_degree_two(graph, node);
                }
            }
        }
    }

    /// A step of a history that residual full supports live through.
    #[derive(Debug, Clone, Copy)]
    enum Move {
        /// Gives full supports across the drawn side of the drawn edge, if it
        /// is live.
        Give {
            edge: Index,
            side: Side,
        },
        Decide(Draw),
        Mark,
        /// Undoes to the latest mark not yet undone, if any.
        Undo,
        End(Ending),
    }

    fn moves() -> impl Strategy<Value = Move> {
        let sides = prop_oneof![Just(Side::First), Just(Side::Second)];
        prop_oneof![
            (any::<Index>(), sides).prop_map(|(edge, side)| Move::Give { edge, side }),
            any::<Draw>().prop_map(Move::Decide),
            Just(Move::Mark),
            Just(Move::Undo),
            endings().prop_map(Move::End),
        ]
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn residual_full_supports_answer_as_a_scan_does_through_any_history(
            instance in generated(|draw| draw),
            history in prop::collection::vec(moves(), 0..24),
        ) {
            let mut graph = WorkingGraph::new(&instance);
            let mut full_supports = FullSupports::default();
            let mut marks = Vec::new();
            for step in history {
                match step {
                    Move::Give { edge, side } => {
                        if graph.edge_count() > 0 {
                            let edge = GraphEdge::new(edge.index(graph.edge_count()));
                            if graph.is_live(edge) {
                                check_give_ignores_residues(&mut full_supports, &mut graph, edge, side)?;
                            }
                        }
                    }
                    Move::Decide(draw) => {
                        decide(&mut graph, draw);
                    }
                    Move::Mark => marks.push(graph.mark()),
                    Move::Undo => {
                        if let Some(mark) = marks.pop() {
                            graph.undo_to(mark);
                        }
                    }
                    Move::End(ending) => end_history(&mut graph, ending),
                }
                check_residual_full_supports(&mut full_supports, &graph)?;
            }
        }

        #[test]
        fn a_run_after_undo_with_pending_changes_matches_one_that_never_made_them(
            instance in generated(|draw| draw),
            steps in 0..20_u64,
            draws in prop::collection::vec(any::<Draw>(), 0..4),
            kept in any::<Index>(),
            ending in endings(),
        ) {
            let kept = kept.index(draws.len() + 1);
            for classes in CONFIGURATIONS.into_iter().chain(DEE) {
                for stop in [Stop::AtFixpoint, Stop::AfterSteps(steps)] {
                    for top in tops(&finite_assignments(&instance)) {
                        let [mut abandoning, mut reference] = [(); 2].map(|()| {
                            let mut graph = WorkingGraph::new(&instance);
                            let mut engine = Engine::new(&mut graph, classes);
                            let result = engine.run(&mut graph, Stop::AtFixpoint, top);
                            (graph, engine, result)
                        });
                        if abandoning.2.is_err() {
                            continue;
                        }
                        let (graph, engine, _) = &mut abandoning;
                        for &draw in &draws[..kept] {
                            decide(graph, draw);
                        }
                        let mark = graph.mark();
                        for &draw in &draws[kept..] {
                            decide(graph, draw);
                        }
                        end_history(graph, ending);
                        graph.undo_to(mark);
                        let restored = graph.clone();
                        let result = engine.run(graph, stop, top);

                        let (expected_graph, expected_engine, _) = &mut reference;
                        for &draw in &draws[..kept] {
                            decide(expected_graph, draw);
                        }
                        prop_assert_eq!(result, expected_engine.run(expected_graph, stop, top));
                        prop_assert_eq!(&*graph, &*expected_graph);
                        if classes == HARD && stop == Stop::AtFixpoint {
                            let mut fresh = restored;
                            let fresh_result = Engine::new(&mut fresh, HARD).run(&mut fresh, stop, top);
                            prop_assert_eq!(fresh_result.is_ok(), result.is_ok());
                            if result.is_ok() {
                                prop_assert_eq!(domains(&fresh), domains(graph));
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn hard_propagation_is_the_arc_consistency_closure(instance in generated(|draw| draw), draw in any::<Draw>()) {
            let mut graph = WorkingGraph::new(&instance);
            let mut engine = Engine::new(&mut graph, HARD);

            let result = engine.run(&mut graph, Stop::AtFixpoint, INF);

            check_closure(&graph, result, &naive_closure(&instance, domains(&WorkingGraph::new(&instance))))?;
            if result.is_err() {
                return Ok(());
            }
            let before = domains(&graph);
            if let Some((node, option)) = decide(&mut graph, draw) {
                let result = engine.run(&mut graph, Stop::AtFixpoint, INF);
                let mut decided = before;
                decided[node.index()].remove(option);
                check_closure(&graph, result, &naive_closure(&instance, decided))?;
            }
        }

        #[test]
        fn propagation_keeps_every_assignment_below_top(
            instance in generated(|draw| draw),
            steps in 0..20_u64,
            draw in any::<Draw>(),
        ) {
            let finite = finite_assignments(&instance);
            for classes in CONFIGURATIONS {
                for stop in [Stop::AtFixpoint, Stop::AfterSteps(steps)] {
                    for top in tops(&finite) {
                        let mut graph = WorkingGraph::new(&instance);
                        let mut engine = Engine::new(&mut graph, classes);

                        let result = engine.run(&mut graph, stop, top);

                        check_soundness(&graph, result, &finite, top)?;
                        if result.is_err() {
                            continue;
                        }
                        if let Some((node, option)) = decide(&mut graph, draw) {
                            let result = engine.run(&mut graph, stop, top);
                            let mut kept = finite.clone();
                            kept.retain(|priced| priced.assignment[node.index()] != option);
                            check_soundness(&graph, result, &kept, top)?;
                        }
                    }
                }
            }
        }

        #[test]
        fn runs_are_deterministic_and_repeat_after_undo(
            instance in generated(|draw| draw),
            steps in 0..20_u64,
            draw in any::<Draw>(),
        ) {
            for classes in CONFIGURATIONS.into_iter().chain(DEE) {
                for stop in [Stop::AtFixpoint, Stop::AfterSteps(steps)] {
                    for top in tops(&finite_assignments(&instance)) {
                        let mut runs = [WorkingGraph::new(&instance), WorkingGraph::new(&instance)].map(|mut graph| {
                            let mut engine = Engine::new(&mut graph, classes);
                            let result = engine.run(&mut graph, stop, top);
                            (graph, engine, result)
                        });
                        prop_assert_eq!(&runs[0].0, &runs[1].0);
                        prop_assert_eq!(runs[0].2, runs[1].2);
                        let (graph, engine, result) = &mut runs[0];
                        if result.is_err() {
                            continue;
                        }
                        let before = graph.mark();
                        if decide(graph, draw).is_none() {
                            continue;
                        }
                        let decided = engine.run(graph, stop, top);
                        let propagated = graph.clone();
                        graph.undo_to(before);
                        decide(graph, draw);
                        prop_assert_eq!(engine.run(graph, stop, top), decided);
                        prop_assert_eq!(&*graph, &propagated);
                    }
                }
            }
        }

        #[test]
        fn directional_projection_leaves_full_supports_over_created_edges(
            instance in generated(|draw| draw),
            draw in any::<Draw>(),
        ) {
            // CERTIFIED[2] gets the same check, with R0, RE and RI only.
            for top in tops(&finite_assignments(&instance)) {
                let mut graph = WorkingGraph::new(&instance);
                let mut engine = Engine::new(&mut graph, FDAC_ALL_RULES);
                if engine.run(&mut graph, Stop::AtFixpoint, top).is_err() {
                    continue;
                }
                check_projected(&graph, FDAC_ALL_RULES, top)?;
                if decide(&mut graph, draw).is_some() && engine.run(&mut graph, Stop::AtFixpoint, top).is_ok() {
                    check_projected(&graph, FDAC_ALL_RULES, top)?;
                }
            }
        }

        #[test]
        fn existential_projection_leaves_existential_supports_within_its_budget(
            instance in generated(|draw| draw),
            draw in any::<Draw>(),
        ) {
            // A finite top bounds c₀, and on i64 each repair raises c₀, so a
            // run with one cannot run out of budget. Without one, an
            // instance whose ∞ costs make it infeasible may.
            for classes in [CERTIFIED[4], EDAC_ALL_RULES] {
                for top in tops(&finite_assignments(&instance)) {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&mut graph, classes);
                    let check = |graph: &WorkingGraph<'_, i64>, fell_back: bool| {
                        check_projected(graph, classes, top)?;
                        prop_assert!(top == INF || !fell_back);
                        if !fell_back {
                            check_existential_supports(graph)?;
                        }
                        Ok(())
                    };
                    if engine.run(&mut graph, Stop::AtFixpoint, top).is_err() {
                        continue;
                    }
                    check(&graph, engine.fell_back_to_fdac())?;
                    if decide(&mut graph, draw).is_some() && engine.run(&mut graph, Stop::AtFixpoint, top).is_ok() {
                        check(&graph, engine.fell_back_to_fdac())?;
                    }
                }
            }
        }

        #[test]
        fn certificates_prove_a_bound_that_keeps_every_optimum(
            instance in generated(|draw| draw),
            draw in any::<Draw>(),
            pick in any::<Index>(),
        ) {
            let finite = finite_assignments(&instance);
            for classes in CERTIFIED {
                for top in tops(&finite) {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&mut graph, classes);

                    let result = engine.run(&mut graph, Stop::AtFixpoint, top);

                    check_soundness(&graph, result, &finite, top)?;
                    if result.is_err() {
                        continue;
                    }
                    check_bound(&graph, classes, &finite, top, pick)?;
                    if let Some((node, option)) = decide(&mut graph, draw) {
                        let result = engine.run(&mut graph, Stop::AtFixpoint, top);
                        let mut kept = finite.clone();
                        kept.retain(|priced| priced.assignment[node.index()] != option);
                        check_soundness(&graph, result, &kept, top)?;
                        if result.is_ok() {
                            check_bound(&graph, classes, &kept, top, pick)?;
                        }
                    }
                }
            }
        }

        #[test]
        fn a_run_to_the_fixpoint_prunes_every_option_reaching_a_finite_top_after_a_stopped_run(
            instance in generated(|draw| draw),
            steps in 0..20_u64,
        ) {
            // A stopped run drops the work it queued, which the next run does
            // not redo, but a finite top makes every run read the buckets.
            let finite = finite_assignments(&instance);
            for classes in CERTIFIED {
                for top in tops(&finite).into_iter().filter(|&top| top != INF) {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&mut graph, classes);
                    if engine.run(&mut graph, Stop::AfterSteps(steps), top).is_err() {
                        continue;
                    }

                    if engine.run(&mut graph, Stop::AtFixpoint, top).is_ok() {
                        check_pruned(&graph, top)?;
                    }
                }
            }
        }

        #[test]
        fn f64_rounding_prunes_no_optimum_with_the_default_tolerance(
            instance in generated(|draw| draw as f64 / 10.0),
            draw in any::<Draw>(),
        ) {
            // In the caller's scale, as the solver's incumbent costs are.
            let costs: Vec<(Assignment, f64)> = finite_assignments(&instance)
                .into_iter()
                .map(|priced| (priced.assignment.clone(), instance.total_cost(&priced.assignment)))
                .collect();
            let Some(optimum) = costs.iter().map(|&(_, cost)| cost).reduce(f64::min) else {
                return Ok(());
            };
            let optimal: Vec<Assignment> =
                costs.into_iter().filter(|&(_, cost)| cost == optimum).map(|(assignment, _)| assignment).collect();
            let upper_bound = optimum.next_up().minus(instance.offset());
            let top = f64::pruning_top(upper_bound, DEFAULT_EPSILON);
            for classes in [CERTIFIED[1], CERTIFIED[2], CERTIFIED[3], CERTIFIED[4]] {
                let mut graph = WorkingGraph::new(&instance);
                let mut engine = Engine::new(&mut graph, classes);

                let result = engine.run(&mut graph, Stop::AtFixpoint, top);

                prop_assert_eq!(result, Ok(Propagated::Fixpoint));
                prop_assert!(optimal.iter().all(|assignment| is_within_domains(&graph, assignment)));
                let kept = &optimal[0];
                if decide_where(&mut graph, draw, |node, option| kept[node.index()] != option).is_some() {
                    let result = engine.run(&mut graph, Stop::AtFixpoint, top);
                    prop_assert_eq!(result, Ok(Propagated::Fixpoint));
                    prop_assert!(is_within_domains(&graph, kept));
                }
            }
        }

        #[test]
        fn f64_directional_and_existential_projection_end_at_a_fixpoint_and_repeat(
            instance in generated(|draw| draw as f64 / 10.0),
            draw in any::<Draw>(),
        ) {
            for classes in [CERTIFIED[2], FDAC_ALL_RULES, CERTIFIED[3], CERTIFIED[4], EDAC_ALL_RULES] {
                let mut runs = [(); 2].map(|()| {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&mut graph, classes);
                    let result = engine.run(&mut graph, Stop::AtFixpoint, f64::INFINITY);
                    (graph, engine, result)
                });
                prop_assert_eq!(&runs[0].0, &runs[1].0);
                prop_assert_eq!(runs[0].2, runs[1].2);
                let (graph, engine, result) = &mut runs[0];
                // An infeasible instance wipes out; the rest end at the
                // fixpoint, never stopped.
                if result.is_err() {
                    continue;
                }
                prop_assert_eq!(*result, Ok(Propagated::Fixpoint));
                let before = graph.mark();
                if decide_where(graph, draw, |_, _| true).is_none() {
                    continue;
                }
                // The run after undo checks every residual support, which on
                // f64 can move a hair that a trusting run skips, so this run
                // checks them too.
                engine.distrust_supports();
                let decided = engine.run(graph, Stop::AtFixpoint, f64::INFINITY);
                prop_assert_ne!(decided, Ok(Propagated::Stopped));
                let propagated = graph.clone();
                graph.undo_to(before);
                decide_where(graph, draw, |_, _| true);
                prop_assert_eq!(engine.run(graph, Stop::AtFixpoint, f64::INFINITY), decided);
                prop_assert_eq!(&*graph, &propagated);
            }
        }

        #[test]
        fn dead_end_elimination_keeps_an_optimum_and_a_certified_bound(
            instance in generated(|draw| draw),
            draw in any::<Draw>(),
            pick in any::<Index>(),
        ) {
            let finite = finite_assignments(&instance);
            for classes in DEE {
                // RD and RM create edges, which leave no certificate.
                let is_certified = classes.reductions == Some(SEARCH_RULES);
                for every_pair in [false, true] {
                    for top in tops(&finite) {
                        let mut graph = WorkingGraph::new(&instance);
                        let mut engine = Engine::new(&mut graph, classes);
                        if every_pair {
                            engine.check_every_pair();
                        }

                        let result = engine.run(&mut graph, Stop::AtFixpoint, top);

                        check_keeps_an_optimum(&graph, result, &finite, top)?;
                        if result.is_err() {
                            continue;
                        }
                        if is_certified {
                            check_bound(&graph, classes, &finite, top, pick)?;
                        }
                        // A decision can remove a witness, so what stays is
                        // an optimum of the assignments that the run kept.
                        let mut kept = finite.clone();
                        kept.retain(|priced| is_within_domains(&graph, &priced.assignment));
                        if let Some((node, option)) = decide(&mut graph, draw) {
                            let result = engine.run(&mut graph, Stop::AtFixpoint, top);
                            kept.retain(|priced| priced.assignment[node.index()] != option);
                            check_keeps_an_optimum(&graph, result, &kept, top)?;
                            if is_certified && result.is_ok() {
                                check_bound(&graph, classes, &kept, top, pick)?;
                            }
                        }
                    }
                }
            }
        }

        #[test]
        fn every_dominance_removal_has_a_witness_that_costs_no_more(
            instance in generated(|draw| draw),
            draw in any::<Draw>(),
        ) {
            let finite = finite_assignments(&instance);
            for classes in DEE_WITHOUT_REDUCTIONS {
                for every_pair in [false, true] {
                    for top in tops(&finite) {
                        let mut graph = WorkingGraph::with_observer(&instance, WorkerId::default(), Recorder::default());
                        let initial = domains(&graph);
                        let mut engine = Engine::new(&mut graph, classes);
                        if every_pair {
                            engine.check_every_pair();
                        }
                        if engine.run(&mut graph, Stop::AtFixpoint, top).is_ok()
                            && decide_where(&mut graph, draw, |_, _| true).is_some()
                        {
                            // The check replays the decision as a removal.
                            let _ = engine.run(&mut graph, Stop::AtFixpoint, top);
                        }

                        check_dominance_witnesses(&graph, &initial, &finite)?;
                    }
                }
            }
        }

        #[test]
        fn f64_dead_end_elimination_keeps_a_near_optimum_and_repeats(
            instance in generated(|draw| draw as f64 / 10.0),
        ) {
            // In the caller's scale, as the solver's incumbent costs are.
            let costs: Vec<(Assignment, f64)> = finite_assignments(&instance)
                .into_iter()
                .map(|priced| (priced.assignment.clone(), instance.total_cost(&priced.assignment)))
                .collect();
            let Some(optimum) = costs.iter().map(|&(_, cost)| cost).reduce(f64::min) else {
                return Ok(());
            };
            let upper_bound = optimum.next_up().minus(instance.offset());
            let top = f64::pruning_top(upper_bound, DEFAULT_EPSILON);
            let near = optimum + DEFAULT_EPSILON * optimum.abs().max(1.0);
            for classes in DEE {
                let runs = [(); 2].map(|()| {
                    let mut graph = WorkingGraph::new(&instance);
                    let mut engine = Engine::new(&mut graph, classes);
                    let result = engine.run(&mut graph, Stop::AtFixpoint, top);
                    (graph, result)
                });
                prop_assert_eq!(&runs[0].0, &runs[1].0);
                let (graph, result) = &runs[0];
                prop_assert_eq!(*result, Ok(Propagated::Fixpoint));
                prop_assert!(costs.iter().any(|(assignment, cost)| *cost <= near && is_within_domains(graph, assignment)));
            }
        }
    }
}
