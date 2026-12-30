//! The search state that exact search strategies explore.
//!
//! A [`SearchState`] owns a working graph, its propagation engine and the
//! graph's private trail. Strategies change it only through its interface:
//! they [`apply`](SearchState::apply) [`Decision`]s, run
//! [`propagate`](SearchState::propagate), take [`Checkpoint`]s and
//! [`undo_to`](SearchState::undo_to) them, and
//! [`replay`](SearchState::replay) saved paths. They never hold raw trail
//! marks.
//!
//! **Status.** Propagation ends [`Outcome::Stable`], [`Outcome::Failed`] or
//! [`Outcome::Partial`]. A failure names the edge
//! that the engine's last edge step worked on, which conflict-weighted node
//! ordering blames; the blame is a search statistic and never enters the
//! state, its trail, its checkpoints or a fork.
//!
//! - Decisions can be applied and propagation run while the state is stable,
//!   or has decisions that no run has propagated yet. A failed state has
//!   nothing left to propagate, and a partial one has dropped unfinished
//!   work, so both refuse.
//! - Only a stable or failed state can be checkpointed. A checkpoint taken
//!   before decisions are propagated would lose them on undo, because the
//!   run that took them in is undone too.
//! - After a partial result, the state permits only [`undo_to`] a valid
//!   earlier checkpoint. A state that propagated partially before any
//!   checkpoint can only be dropped.
//! - A write that leaves the [working range](crate::working#working-range)
//!   of a lexicographic cost also ends propagation partial. The graph keeps
//!   its [`RangeFault`](crate::working::RangeFault) through undo, and the
//!   search that owns the state stops every worker of its solve ([`dfs`]).
//!
//! **Checkpoints** belong to one state and name a point of its current
//! history. Undoing to a checkpoint drops every later one, and replay drops
//! those above the ancestor it starts from. A dropped checkpoint never becomes
//! valid again, even when another history reaches the same trail length, and
//! one state rejects another's checkpoints. The graph's history token does
//! not serve here: it changes on every undo after a propagation, while a
//! checkpoint stays valid for each return to it.
//!
//! **Cutoff.** Propagation prunes against an upper bound in the normalised
//! scale, ∞ without an incumbent, through [`PruningTop`] with the configured
//! f64 tolerance. The state remembers the cutoff, the tightest upper bound it
//! has pruned with since the root, and each checkpoint remembers its own. A
//! state pruned under a bound is sound under every tighter one, so
//! propagation accepts a tighter bound and rejects a looser one, which replay
//! serves by starting from an ancestor that the looser bound fits. Upper
//! bounds are compared exactly. Assumptions are fixed for the state's
//! lifetime; other assumptions need another state.
//!
//! **Fork.** [`fork`](SearchState::fork) returns a complete, independent state
//! without history, the snapshot primitive of frontier search and work
//! stealing. Like a checkpoint, it needs a stable
//! or failed state. The fork keeps the path, the status and the cutoff, gets
//! its own graph and engine, and is bound explicitly to its worker and
//! observer. It has no checkpoints, and rejects its parent's as theirs reject
//! its own. Its trail starts at the fork, which becomes the root that its
//! replay rebuilds from: a fork cannot undo past it, so replay refuses a path
//! that leaves the inherited one, a decision on a node eliminated at the fork,
//! and a bound above the cutoff in force at the fork. A fork of a failed state
//! stays failed.
//!
//! **Restrictions.** A portfolio worker takes in a removal that a peer shared
//! as a [`Restriction`]: option o of node n is removed, which holds at every
//! upper bound up to its guard's cutoff.
//! [`adopt`](SearchState::adopt) only queues it. The state imposes the queued
//! restrictions that its graph lacks, with a `Shared` reason, at the start of
//! [`propagate`](SearchState::propagate) and after the target decisions of
//! [`replay`](SearchState::replay). The root and each checkpoint record how
//! many restrictions the graph held, so an undo or replay past an adoption
//! leaves the restriction to the next propagation, which imposes it again;
//! the queue itself is never undone. A restriction whose node is eliminated
//! or whose option is already removed is skipped: unlike a decision, it is an
//! optional strengthening, so replay still refuses a decision on an
//! eliminated node. Propagation and replay refuse an upper bound above the
//! least adopted guard as they refuse one above the cutoff. A fork keeps the
//! queue. Restrictions are not assumptions: a solve's workers share their
//! assumptions, and a restriction lives only as long as the state.
//!
//! **Decision levels.** A [`DecisionLevel`] is a local history and a depth in
//! it. Only a branching decision opens a level: each successful
//! [`apply`](SearchState::apply) adds one to the depth. The assumptions lie at
//! depth 0 of a new state's first history. Propagation and checkpoints never
//! change the level, and a checkpoint records the level it was taken at, so
//! snapshot and materialisation points are not levels. Undo returns to the
//! checkpoint's level. A fork starts a new local history at depth 0, so the
//! path it inherits is its level 0. Batched [`replay`](SearchState::replay)
//! cannot recover the levels of the search it repeats, so it also starts a
//! new local history at depth 0 and claims no levels; a checkpoint it keeps
//! still undoes to its own level. Levels compare only within one state, as
//! checkpoints do.
//!
//! **Root reset.** [`drop_root_history`](SearchState::drop_root_history)
//! drops the trail of a stable state at its root, which DFS does right after
//! root propagation, so that search never carries a history it will not undo.
//! The graph's state is unchanged, and the
//! observer has already received every event up to it. The state gets a new
//! history token, keeps its engine's trust in its residual supports, drops its
//! checkpoints and starts a new local history. The point of the reset becomes
//! its root, as for a fork: replay cannot leave the decisions held there,
//! decide a node eliminated there or relax the cutoff in force there. A state
//! that never drops its history keeps every other semantics here unchanged.
//!
//! **Move journal.** With [`Settings::move_journal`], the state lists the Δ
//! and unary → c₀ moves since each checkpoint
//! ([`moves_since`](SearchState::moves_since)), the moves a per-node proof
//! logs. The journal is separate from the trail and the change feed,
//! undo takes moves back with the trail, and a root reset returns the moves
//! up to it. Without the setting no journal is kept.
//!
//! **Conflict analysis.** Every removal carries an
//! [`Explanation`](crate::working::Explanation) of what it rests on, ordered
//! by its [`InferenceId`](crate::working::InferenceId), and the guard of its
//! step: the cutoff it was derived under and whether it rests on the
//! assumptions. Learning is later research. A future full-path nogood
//! holds only under the state's assumptions and at cutoffs at or below the
//! one it was derived under, so it must carry both as guards.
//!
//! **Clique slot.** With [`select_clique_slot`](SearchState::select_clique_slot)
//! at the stable root, the state keeps the LAP clique bound of
//! [`clique_slot`], a redundant global slot beside c₀, which
//! [`evaluate_clique_slot`](SearchState::evaluate_clique_slot) reads at each
//! stable search node. Its matrices and workspaces are warm-start hints,
//! rebuilt from the current residuals at each evaluation, so undo and replay
//! leave them alone; a fork copies them.
//!
//! **Improving substitutions.** [`substitute`](SearchState::substitute) at
//! the stable root removes every option that a strictly improving
//! substitution to a test labelling displaces ([`substitution`]). It works
//! on a separate state of its own difference problem and leaves this
//! state's Δ alone.
//!
//! **Bucket elimination.** [`solve_by_buckets`](SearchState::solve_by_buckets)
//! solves the residual problem of the stable root exactly along a min-fill
//! order when it is narrow enough ([`bucket_elimination`]), and returns an
//! optimal assignment without changing the state.
//!
//! [`undo_to`]: SearchState::undo_to

pub(crate) mod board;
pub(crate) mod bucket_elimination;
pub(crate) mod clique_slot;
pub(crate) mod components;
mod control;
mod decision;
pub(crate) mod dfs;
pub(crate) mod dhbfs;
pub(crate) mod events;
mod fragments;
mod frontier;
pub(crate) mod hbfs;
mod incumbent;
pub(crate) mod ordering;
pub(crate) mod phbfs;
mod pool;
mod replay;
pub(crate) mod residual;
pub(crate) mod substitution;
mod symmetry;

use std::sync::Arc;

use bucket_elimination::{BucketLimits, Buckets};
use clique_slot::{Slot, SlotValue};
pub(crate) use control::Control;
pub use decision::Decision;
pub(crate) use incumbent::{Incumbent, SharedCost, Solution};
use substitution::Substitution;

use crate::bitset::Bitset;
use crate::exact::ExactCost;
use crate::model::{Instance, NodeId};
use crate::propagation::virtual_arc_consistency::IntegerCost;
use crate::propagation::{
    Classes, DEFAULT_EPSILON, DacOrder, Engine, Propagated, PruningTop, Stop, virtual_arc_consistency,
};
use crate::working::{
    CostMove, DecisionId, GraphEdge, Mark, NoObserver, Observer, Reason, Scope, WorkerId, WorkingGraph,
};

// Parallel workers each own a search state.
const _: () = {
    const fn assert_send<T: Send>() {}
    assert_send::<SearchState<'static, i64>>();
    assert_send::<SearchState<'static, f64>>();
};

/// How a search state propagates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Settings {
    /// The propagator classes that run.
    pub(crate) classes: Classes,
    /// The tolerance of f64 pruning against the upper bound.
    pub(crate) epsilon: f64,
    /// Whether the state keeps a move journal (see the module
    /// documentation).
    pub(crate) move_journal: bool,
}

impl Settings {
    /// Settings that run `classes` with the default f64 tolerance and no
    /// move journal.
    pub(crate) fn new(classes: Classes) -> Self {
        Self {
            classes,
            epsilon: DEFAULT_EPSILON,
            move_journal: false,
        }
    }
}

/// How propagation of a search state ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// Propagation reached its fixpoint.
    Stable,
    /// No assignment within the state costs less than the upper bound.
    /// `blamed` is the edge of the latest edge step of the failing run
    /// ([`Engine::blamed_edge`]), or `None` if the run took none or a
    /// decision emptied a domain before any run.
    Failed { blamed: Option<GraphEdge> },
    /// A limit stopped propagation, which left sound but unfinished work,
    /// or a write left the working range of a lexicographic cost, which may
    /// leave the state unsound: the graph then holds a
    /// [`RangeFault`](crate::working::RangeFault), and the search ends.
    Partial,
}

/// How an evaluation of the clique slot ended
/// ([`SearchState::evaluate_clique_slot`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SlotOutcome<C> {
    /// The state is stable, and every completion within it costs at least
    /// `floor`, c₀ plus the slot.
    Stable { floor: C },
    /// No completion costs less than the upper bound: c₀ plus the slot
    /// reached the pruning top, or the propagation after a forced-pair
    /// removal failed, blaming `blamed` as [`Outcome::Failed`] does.
    Failed { blamed: Option<GraphEdge> },
    /// A limit stopped the propagation after a forced-pair removal.
    Partial,
}

/// Why a search state refused an operation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum StateError<C> {
    /// The state propagated partially, so only undo to an earlier checkpoint
    /// is allowed.
    Partial,
    /// The state failed, so it takes no decisions and has nothing to
    /// propagate.
    Failed,
    /// The state has decisions that no run has propagated yet.
    Unpropagated,
    /// The checkpoint belongs to another state, or undo or replay dropped it.
    StaleCheckpoint,
    /// The upper bound is above `in_force`, the cutoff that the state has
    /// already pruned with.
    RelaxedCutoff { in_force: C },
    /// The decision targets a node that a reduction eliminated.
    Eliminated { node: NodeId },
    /// The path leaves the decisions that the state held at its root, which
    /// a fork or a root reset cannot undo past.
    OutsideRoot,
    /// The state holds decisions beyond those at its root.
    NotAtRoot,
    /// The state keeps no move journal.
    #[cfg_attr(
        not(test),
        allow(
            dead_code,
            reason = "only SearchState::moves_since returns it until S6; rustc 1.88 counts that use and newer rustc does not, so `expect` fails on one of them"
        )
    )]
    NoMoveJournal,
}

/// A point in the history of one search state, to which it can undo.
#[derive(Debug, Clone)]
pub(crate) struct Checkpoint {
    owner: Arc<Owner>,
    serial: u64,
    level: DecisionLevel,
}

impl Checkpoint {
    /// Returns the decision level that the state was at when it took the
    /// checkpoint, and returns to on undo.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a levelled implication log is its first consumer")
    )]
    pub(crate) fn level(&self) -> DecisionLevel {
        self.level
    }
}

/// The decision level of a search state: how many branching decisions it has
/// applied in its current local history (see the module documentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct DecisionLevel {
    pub(crate) history: LocalHistory,
    pub(crate) depth: usize,
}

/// Names one local history of a search state: its start, a fork, or a
/// replay. Each state numbers its own, continuing its parent's numbering
/// after a fork, so sibling forks can share numbers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LocalHistory(u64);

/// A removal that another worker of the solve proved (see the module
/// documentation): option `option` of `node` is removed, which holds at
/// every upper bound up to `guard`'s cutoff, in the state's normalised,
/// possibly scaled, scale.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Restriction<C> {
    pub(crate) node: NodeId,
    pub(crate) option: usize,
    pub(crate) guard: Scope<C>,
}

/// The restrictions that a search state adopted.
#[derive(Debug, Clone)]
struct Restrictions<C> {
    /// The adopted restrictions, oldest first.
    adopted: Vec<Restriction<C>>,
    /// The node and option of each adopted restriction, sorted.
    keys: Vec<(NodeId, usize)>,
    /// How many of `adopted`, a prefix, the graph holds.
    in_force: usize,
    /// The least cutoff of an adopted guard, or ∞: the highest upper bound
    /// that the state may prune with.
    least_guard: C,
}

impl<C: PruningTop> Restrictions<C> {
    fn new() -> Self {
        Self {
            adopted: Vec::new(),
            keys: Vec::new(),
            in_force: 0,
            least_guard: C::INFINITY,
        }
    }
}

/// The identity of a search state, which its checkpoints share.
#[derive(Debug)]
struct Owner;

/// The status of a search state, which decides what it allows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Status {
    /// Decisions were applied since the last run, and one of them may have
    /// emptied a domain.
    Pending {
        has_empty_domain: bool,
    },
    Stable,
    Failed,
    Partial,
}

impl From<Outcome> for Status {
    fn from(outcome: Outcome) -> Self {
        match outcome {
            Outcome::Stable => Status::Stable,
            Outcome::Failed { .. } => Status::Failed,
            Outcome::Partial => Status::Partial,
        }
    }
}

/// The point that replay rebuilds from when no checkpoint fits: the start of
/// a new state's trail, before its assumptions, the point a fork was taken, or
/// the point where the state dropped its root history.
#[derive(Debug, Clone, Copy)]
struct Root<C> {
    mark: Mark,
    /// How many decisions, assumptions included, the state held.
    decision_count: usize,
    /// How many nodes were eliminated, which stay eliminated above the root.
    elimination_count: usize,
    /// Pending only at a new state's start, since a fork needs a stable or
    /// failed state and a root reset a stable one.
    status: Status,
    cutoff: C,
    /// How many adopted restrictions the graph held.
    restrictions_in_force: usize,
}

/// What a search state needs to undo to a checkpoint and resume from it.
#[derive(Debug, Clone, Copy)]
struct Record<C> {
    serial: u64,
    mark: Mark,
    /// How many decisions, assumptions included, the state held.
    decision_count: usize,
    /// Whether the state was failed rather than stable.
    is_failed: bool,
    cutoff: C,
    level: DecisionLevel,
    /// How many adopted restrictions the graph held.
    restrictions_in_force: usize,
}

/// The working graph, engine and decisions of one search, with checkpoints
/// into its history.
pub(crate) struct SearchState<'a, C: PruningTop, Obs = NoObserver> {
    graph: WorkingGraph<'a, C, Obs>,
    engine: Engine<C>,
    settings: Settings,
    root: Root<C>,
    /// The assumptions, then the decisions of the path.
    decisions: Vec<Decision>,
    assumption_count: usize,
    status: Status,
    /// The tightest upper bound that propagation has pruned with since the
    /// root.
    cutoff: C,
    /// The valid checkpoints, oldest and so lowest serial first.
    checkpoints: Vec<Record<C>>,
    owner: Arc<Owner>,
    next_serial: u64,
    next_decision: u64,
    level: DecisionLevel,
    next_history: u64,
    /// The LAP clique slot, once selected.
    slot: Option<C::Slot>,
    /// The restrictions adopted from other workers of the solve.
    restrictions: Restrictions<C>,
}

#[cfg(test)]
impl<'a, C: PruningTop> SearchState<'a, C> {
    /// Returns the unobserved search state of `instance` under `assumptions`,
    /// which no run has propagated yet.
    pub(crate) fn new(instance: &'a Instance<C>, settings: Settings, assumptions: &[Decision]) -> Self {
        Self::with_observer(instance, settings, WorkerId::default(), NoObserver, assumptions)
    }
}

impl<'a, C: PruningTop, Obs: Observer<C>> SearchState<'a, C, Obs> {
    /// Returns the search state of `instance` under `assumptions` for
    /// `worker`, whose graph sends its events to `observer`. No run has
    /// propagated it yet.
    ///
    /// # Panics
    ///
    /// Panics if the instance is too large for the trail, as
    /// [`WorkingGraph::with_observer`] does.
    pub(crate) fn with_observer(
        instance: &'a Instance<C>,
        settings: Settings,
        worker: WorkerId,
        observer: Obs,
        assumptions: &[Decision],
    ) -> Self {
        let mut graph = WorkingGraph::with_observer(instance, worker, observer);
        if settings.move_journal {
            graph.enable_move_journal();
        }
        let status = Status::Pending {
            has_empty_domain: false,
        };
        let root = Root {
            mark: graph.mark(),
            decision_count: 0,
            elimination_count: 0,
            status,
            cutoff: C::INFINITY,
            restrictions_in_force: 0,
        };
        let engine = Engine::new(&mut graph, settings.classes);
        let mut state = Self {
            graph,
            engine,
            settings,
            root,
            decisions: Vec::new(),
            assumption_count: assumptions.len(),
            status,
            cutoff: C::INFINITY,
            checkpoints: Vec::new(),
            owner: Arc::new(Owner),
            next_serial: 0,
            next_decision: 0,
            level: DecisionLevel {
                history: LocalHistory(0),
                depth: 0,
            },
            next_history: 1,
            slot: None,
            restrictions: Restrictions::new(),
        };
        // Replay's rebuild from the root repeats this order.
        for &assumption in assumptions {
            state.impose(assumption);
        }
        state
    }

    pub(crate) fn graph(&self) -> &WorkingGraph<'a, C, Obs> {
        &self.graph
    }

    pub(crate) fn assumptions(&self) -> &[Decision] {
        &self.decisions[..self.assumption_count]
    }

    /// Returns the decisions applied after the assumptions, oldest first.
    pub(crate) fn path(&self) -> &[Decision] {
        &self.decisions[self.assumption_count..]
    }

    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "a levelled implication log is its first consumer")
    )]
    pub(crate) fn level(&self) -> DecisionLevel {
        self.level
    }

    /// Applies `decision`, which opens the next decision level, and returns
    /// the id that each option it removed carries as its reason. The next
    /// [`propagate`](Self::propagate) takes it in, and fails if it emptied
    /// the node's domain.
    ///
    /// # Panics
    ///
    /// Panics if the node has no option with the decision's index.
    pub(crate) fn apply(&mut self, decision: Decision) -> Result<DecisionId, StateError<C>> {
        self.check_open()?;
        let node = decision.node();
        if self.graph.is_eliminated(node) {
            return Err(StateError::Eliminated { node });
        }
        let id = self.impose(decision);
        self.level.depth += 1;
        Ok(id)
    }

    /// Propagates until `stop` says to stop, pruning against `upper_bound`,
    /// in the normalised scale, which becomes the cutoff if it is tighter.
    ///
    /// Imposes the adopted restrictions that the graph lacks first.
    ///
    /// Refuses an upper bound above the cutoff or above the least adopted
    /// guard, leaving the state unchanged.
    pub(crate) fn propagate(&mut self, upper_bound: C, stop: Stop) -> Result<Outcome, StateError<C>> {
        self.check_open()?;
        self.check_upper_bound(upper_bound.clone())?;
        self.impose_restrictions();
        Ok(self.run(upper_bound, stop))
    }

    /// Adopts `restriction`, which the next propagation or replay imposes,
    /// and again the next one after each undo past it. Returns whether it was
    /// new: a restriction of a node and option already adopted is dropped.
    ///
    /// The caller adopts only a restriction whose guard holds at every upper
    /// bound that it will prune with; propagation refuses a higher one.
    pub(crate) fn adopt(&mut self, restriction: Restriction<C>) -> bool {
        let restrictions = &mut self.restrictions;
        let key = (restriction.node, restriction.option);
        let Err(position) = restrictions.keys.binary_search(&key) else {
            return false;
        };
        restrictions.keys.insert(position, key);
        if restriction.guard.cutoff < restrictions.least_guard {
            restrictions.least_guard = restriction.guard.cutoff.clone();
        }
        restrictions.adopted.push(restriction);
        true
    }

    /// Returns whether an adopted restriction removes `option` of `node`.
    pub(crate) fn is_restricted(&self, node: NodeId, option: usize) -> bool {
        self.restrictions.keys.binary_search(&(node, option)).is_ok()
    }

    /// Returns whether the graph lacks an adopted restriction, which the
    /// next propagation imposes.
    pub(crate) fn has_pending_restrictions(&self) -> bool {
        self.restrictions.in_force < self.restrictions.adopted.len()
    }

    /// Sets the order along which directional projection moves cost, so
    /// that the next [`propagate`](Self::propagate) brings the whole graph to
    /// its fixpoint in that order ([`Engine::set_dac_order`]).
    ///
    /// # Panics
    ///
    /// Panics if the state's classes do not include directional projection.
    pub(crate) fn set_dac_order(&mut self, order: DacOrder) {
        self.engine.set_dac_order(order);
    }

    /// Limits the nodes that propagation prunes against the cutoff without
    /// a change waking them to `scope`, or lifts the limit with `None`
    /// ([`Engine::set_pruning_scope`]), and returns the scope before. The
    /// scope is not trailed: it holds until the next call, whatever is
    /// undone, so a caller that nests scopes restores the one it replaced.
    pub(crate) fn set_pruning_scope(&mut self, scope: Option<Bitset>) -> Option<Bitset> {
        self.engine.set_pruning_scope(scope)
    }

    /// Stops RII in later propagation ([`Engine::stop_degree_two`]). The
    /// change is not trailed: it holds whatever is undone. Only a rebuild
    /// from before the assumptions, which gets a new engine, runs RII again
    /// as the settings say.
    pub(crate) fn stop_degree_two(&mut self) {
        self.engine.stop_degree_two();
    }

    /// Has the next [`propagate`](Self::propagate) check every node over
    /// every pair of its live options for dead-end elimination
    /// ([`Engine::check_every_pair`]).
    ///
    /// # Panics
    ///
    /// Panics if the state's classes do not include dead-end elimination.
    pub(crate) fn check_every_pair(&mut self) {
        self.engine.check_every_pair();
    }

    /// Returns a checkpoint of the current point, which a stable or failed
    /// state can take. The checkpoint records the decision level and opens
    /// none.
    pub(crate) fn checkpoint(&mut self) -> Result<Checkpoint, StateError<C>> {
        self.check_settled()?;
        let is_failed = self.status == Status::Failed;
        let serial = self.next_serial;
        self.next_serial += 1;
        self.checkpoints.push(Record {
            serial,
            mark: self.graph.mark(),
            decision_count: self.decisions.len(),
            is_failed,
            cutoff: self.cutoff.clone(),
            level: self.level,
            restrictions_in_force: self.restrictions.in_force,
        });
        Ok(Checkpoint {
            owner: Arc::clone(&self.owner),
            serial,
            level: self.level,
        })
    }

    /// Returns a complete, independent copy of the state without history, for
    /// `worker`, whose graph sends its events to `observer`. A stable or
    /// failed state can fork.
    ///
    /// The fork has the state's graph, path, status and cutoff, an engine of
    /// its own with empty queues, and no checkpoints. It starts a new local
    /// history at decision level 0. Neither state's later
    /// changes, undo or drop reach the other. Session services are rebound,
    /// never copied: the incumbent and statistics join the arguments when
    /// search adds them.
    pub(crate) fn fork<Fob: Observer<C>>(
        &self,
        worker: WorkerId,
        observer: Fob,
    ) -> Result<SearchState<'a, C, Fob>, StateError<C>> {
        self.check_settled()?;
        let graph = self.graph.fork(worker, observer);
        let engine = self.engine.fork(&self.graph, &graph);
        let root = Root {
            mark: graph.mark(),
            decision_count: self.decisions.len(),
            elimination_count: graph.eliminations().len(),
            status: self.status,
            cutoff: self.cutoff.clone(),
            restrictions_in_force: self.restrictions.in_force,
        };
        Ok(SearchState {
            graph,
            engine,
            settings: self.settings,
            root,
            decisions: self.decisions.clone(),
            assumption_count: self.assumption_count,
            status: self.status,
            cutoff: self.cutoff.clone(),
            checkpoints: Vec::new(),
            owner: Arc::new(Owner),
            next_serial: 0,
            // Decision ids stay unique along the fork's path.
            next_decision: self.next_decision,
            level: DecisionLevel {
                history: LocalHistory(self.next_history),
                depth: 0,
            },
            next_history: self.next_history + 1,
            slot: self.slot.clone(),
            restrictions: self.restrictions.clone(),
        })
    }

    /// Returns the state exactly to `checkpoint`: its graph, decisions,
    /// status, cutoff and decision level. Every later checkpoint becomes
    /// stale; `checkpoint` stays valid.
    pub(crate) fn undo_to(&mut self, checkpoint: &Checkpoint) -> Result<(), StateError<C>> {
        let index = self.record_index(checkpoint)?;
        self.restore(index);
        Ok(())
    }

    /// Returns the Δ and unary → c₀ moves made since `checkpoint`, oldest
    /// first, from the move journal.
    #[cfg_attr(not(test), expect(dead_code, reason = "a proof logger (S6) is its first consumer"))]
    pub(crate) fn moves_since(&self, checkpoint: &Checkpoint) -> Result<&[CostMove<C>], StateError<C>> {
        let index = self.record_index(checkpoint)?;
        self.graph
            .moves_since(self.checkpoints[index].mark)
            .ok_or(StateError::NoMoveJournal)
    }

    /// Drops the undo history of a stable state at its root, and returns the
    /// moves that the move journal listed up to it, if it is enabled (see
    /// the module documentation). The graph's state, decisions, status and
    /// cutoff are unchanged. The state gets a new history token, every
    /// checkpoint becomes stale, the reset point becomes the root, and a new
    /// local history starts at decision level 0.
    ///
    /// Refuses unless the state is stable and holds only the decisions it
    /// held at its root: its assumptions, or the path a fork inherited.
    pub(crate) fn drop_root_history(&mut self) -> Result<Option<Vec<CostMove<C>>>, StateError<C>> {
        self.check_stable()?;
        if self.decisions.len() != self.root.decision_count.max(self.assumption_count) {
            return Err(StateError::NotAtRoot);
        }
        // A stable run delivered every change, so the graph can drop them.
        let before = self.graph.history();
        let moves = self.graph.drop_history();
        self.engine.carry_trust(before, self.graph.history());
        self.checkpoints.clear();
        self.root = Root {
            mark: self.graph.mark(),
            decision_count: self.decisions.len(),
            elimination_count: self.graph.eliminations().len(),
            status: Status::Stable,
            cutoff: self.cutoff.clone(),
            restrictions_in_force: self.restrictions.in_force,
        };
        self.start_local_history();
        Ok(moves)
    }

    /// Returns c₀ + c̃(a), the lower bound of the child that assigns `option`
    /// to `node`, in the normalised scale.
    pub(crate) fn child_bound(&self, node: NodeId, option: usize) -> C {
        debug_assert!(
            !self.graph.is_eliminated(node) && self.graph.domain(node).contains(option),
            "a child bound is of a live option of a node that is not eliminated"
        );
        self.graph.constant().plus(self.graph.unary_cost(node, option))
    }

    /// Returns the exact cost of the explicitly assigned part, in the
    /// normalised scale: the unary costs of the nodes that `Assign` decisions
    /// and assumptions fix, in node order, then the costs of the instance
    /// edges between two of them, in edge order. It is ∞ if two decisions
    /// assign one node different options.
    ///
    /// It is computed from the instance's tables, never from c₀, which also
    /// bounds the unassigned part.
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "frontier search and work stealing (S3) are its first consumers")
    )]
    pub(crate) fn prefix_cost(&self) -> C {
        let instance = self.graph.instance();
        let Some(assigned) = assigned_options(&self.decisions, instance.node_count()) else {
            return C::INFINITY;
        };
        let nodes = assigned.iter().enumerate().filter_map(|(node, &option)| {
            let costs = instance.vector(instance.node(NodeId::new(node)).costs());
            option.map(|option| costs[option].clone())
        });
        let edges = instance.edges().iter().filter_map(|edge| {
            let row = assigned[edge.first().index()]?;
            let col = assigned[edge.second().index()]?;
            Some(instance.matrix(edge.matrix()).cost(row, col))
        });
        nodes.chain(edges).fold(C::ZERO, C::plus)
    }

    /// Selects the cliques of the LAP clique slot on the stable state, as
    /// [`clique_slot`] describes, and keeps them for the rest of the state's
    /// life. DFS does this once, at the root.
    ///
    /// Refuses unless the state is stable.
    pub(crate) fn select_clique_slot(&mut self) -> Result<(), StateError<C>> {
        self.check_stable()?;
        self.slot = Some(C::Slot::select(&self.graph));
        Ok(())
    }

    /// Returns the clique slot, if one was selected.
    pub(crate) fn clique_slot(&self) -> Option<&C::Slot> {
        self.slot.as_ref()
    }

    /// Returns the clique slot of the stable state over the nodes of `scope`
    /// alone, without pruning: a lower bound of what those nodes add to c₀.
    /// It is 0 without a slot, and where the nodes of a clique have no
    /// assignment, which their own search then finds.
    pub(crate) fn clique_slot_within(&mut self, scope: &Bitset) -> C {
        let value = self.slot.as_mut().map(|slot| slot.evaluate(&self.graph, Some(scope)));
        match value {
            Some(SlotValue::Bound(value)) => value,
            // The matrix of a whole clique can leave the workspace's range,
            // which hides that some of its nodes have no assignment.
            Some(SlotValue::Infeasible) | None => C::ZERO,
        }
    }

    /// Evaluates the clique slot on the stable state, pruning with
    /// `upper_bound` as [`propagate`](Self::propagate) does. The state fails
    /// if c₀ plus the slot reaches the pruning top. Otherwise each option
    /// that the slot's forced-pair costs price at the top is removed, with
    /// [`Reason::CliqueBound`], the state propagates under `stop` and the
    /// slot is evaluated again, until no option is removed. Each round
    /// removes an option, so the loop ends. If that propagation fails or
    /// stops, the slot's duals are reset to 0, which the state's non-negative
    /// residuals prove, since they no longer match the moved costs. Without a
    /// slot the floor is c₀. Under a pruning scope the slot covers the nodes
    /// in scope alone, and only they lose options.
    ///
    /// Refuses unless the state is stable, and an upper bound above the
    /// cutoff or the least adopted guard, leaving the state unchanged.
    pub(crate) fn evaluate_clique_slot(&mut self, upper_bound: C, stop: Stop) -> Result<SlotOutcome<C>, StateError<C>> {
        self.check_stable()?;
        self.check_upper_bound(upper_bound.clone())?;
        self.cutoff = upper_bound.clone();
        let top = C::pruning_top(upper_bound.clone(), self.settings.epsilon);
        loop {
            let Some(slot) = &mut self.slot else {
                return Ok(SlotOutcome::Stable {
                    floor: self.graph.constant(),
                });
            };
            let scope = self.engine.pruning_scope();
            let floor = match slot.evaluate(&self.graph, scope) {
                SlotValue::Bound(value) => self.graph.constant().plus(value),
                SlotValue::Infeasible => C::INFINITY,
            };
            if self.graph.is_observed() {
                self.graph.report_clique_slot(slot.evidence());
            }
            if floor >= top {
                self.status = Status::Failed;
                return Ok(SlotOutcome::Failed { blamed: None });
            }
            slot.record_forced_prunes(&self.graph, scope, floor.clone(), top.clone());
            if slot.pruned().is_empty() {
                return Ok(SlotOutcome::Stable { floor });
            }
            let mut has_empty_domain = false;
            for index in 0..slot.pruned().len() {
                let (node, option) = slot.pruned()[index];
                if self.graph.is_observed() && self.graph.domain(node).contains(option) {
                    self.graph.report_clique_slot(slot.forced_evidence(node, option));
                }
                self.graph
                    .remove_option(node, option, Reason::CliqueBound { top: top.clone() });
                has_empty_domain |= self.graph.domain(node).count() == 0;
            }
            // The engine may not notice a domain that a removal emptied.
            if has_empty_domain {
                self.status = Status::Failed;
                return Ok(SlotOutcome::Failed { blamed: None });
            }
            let outcome = self.run(upper_bound.clone(), stop);
            let slot = self.slot.as_mut().expect("the slot was evaluated");
            match outcome {
                Outcome::Stable => {}
                // The run moved costs after the evaluation, so its duals no
                // longer match the residuals.
                Outcome::Failed { blamed } => {
                    slot.forget_duals();
                    return Ok(SlotOutcome::Failed { blamed });
                }
                Outcome::Partial => {
                    slot.forget_duals();
                    return Ok(SlotOutcome::Partial);
                }
            }
        }
    }

    /// Returns where the record of `checkpoint` lies among the valid
    /// checkpoints, or an error if it belongs to another state or is stale.
    fn record_index(&self, checkpoint: &Checkpoint) -> Result<usize, StateError<C>> {
        let is_own = Arc::ptr_eq(&checkpoint.owner, &self.owner);
        self.checkpoints
            .binary_search_by_key(&checkpoint.serial, |record| record.serial)
            .ok()
            .filter(|_| is_own)
            .ok_or(StateError::StaleCheckpoint)
    }

    /// Returns an error unless propagation left the state stable or failed,
    /// which checkpoints and forks need.
    fn check_settled(&self) -> Result<(), StateError<C>> {
        match self.status {
            Status::Stable | Status::Failed => Ok(()),
            Status::Pending { .. } => Err(StateError::Unpropagated),
            Status::Partial => Err(StateError::Partial),
        }
    }

    /// Returns an error unless the state is stable.
    fn check_stable(&self) -> Result<(), StateError<C>> {
        match self.status {
            Status::Stable => Ok(()),
            Status::Failed => Err(StateError::Failed),
            Status::Pending { .. } => Err(StateError::Unpropagated),
            Status::Partial => Err(StateError::Partial),
        }
    }

    /// Returns an error unless the state takes decisions and propagation.
    fn check_open(&self) -> Result<(), StateError<C>> {
        match self.status {
            Status::Pending { .. } | Status::Stable => Ok(()),
            Status::Failed => Err(StateError::Failed),
            Status::Partial => Err(StateError::Partial),
        }
    }

    /// Returns an error if `upper_bound` is above the cutoff, or above the
    /// least adopted guard, beyond which a restriction might not hold.
    fn check_upper_bound(&self, upper_bound: C) -> Result<(), StateError<C>> {
        if upper_bound > self.cutoff {
            return Err(StateError::RelaxedCutoff {
                in_force: self.cutoff.clone(),
            });
        }
        self.check_guards(upper_bound)
    }

    /// Returns an error if `upper_bound` is above the least adopted guard.
    fn check_guards(&self, upper_bound: C) -> Result<(), StateError<C>> {
        let least_guard = self.restrictions.least_guard.clone();
        if upper_bound > least_guard {
            return Err(StateError::RelaxedCutoff { in_force: least_guard });
        }
        Ok(())
    }

    /// Imposes the adopted restrictions that the graph lacks, oldest first,
    /// skipping one whose node is eliminated or whose option is already
    /// removed.
    fn impose_restrictions(&mut self) {
        let restrictions = &mut self.restrictions;
        for &Restriction {
            node,
            option,
            ref guard,
        } in &restrictions.adopted[restrictions.in_force..]
        {
            if self.graph.is_eliminated(node) || !self.graph.domain(node).contains(option) {
                continue;
            }
            self.graph
                .remove_option(node, option, Reason::Shared { guard: guard.clone() });
            let empties = self.graph.domain(node).count() == 0;
            let had_empty_domain = matches!(self.status, Status::Pending { has_empty_domain: true });
            self.status = Status::Pending {
                has_empty_domain: had_empty_domain || empties,
            };
        }
        restrictions.in_force = restrictions.adopted.len();
    }

    /// Imposes `decision` on the graph under a fresh id, as an assumption if
    /// the state holds fewer decisions than it has assumptions, adds it to
    /// the decisions and returns the id.
    fn impose(&mut self, decision: Decision) -> DecisionId {
        let id = DecisionId::new(self.next_decision);
        self.next_decision += 1;
        let reason = if self.decisions.len() < self.assumption_count {
            Reason::Assumption { id }
        } else {
            Reason::Decision { id }
        };
        let empties = decision.impose(&mut self.graph, reason);
        let had_empty_domain = matches!(self.status, Status::Pending { has_empty_domain: true });
        self.decisions.push(decision);
        self.status = Status::Pending {
            has_empty_domain: had_empty_domain || empties,
        };
        id
    }

    /// Propagates until `stop` says to stop, pruning against `upper_bound`,
    /// which is at most the cutoff, and sets the status from the result.
    fn run(&mut self, upper_bound: C, stop: Stop) -> Outcome {
        let outcome = match self.status {
            // The engine may not notice a domain that a decision emptied.
            Status::Pending { has_empty_domain: true } => Outcome::Failed { blamed: None },
            _ => self.run_engine(upper_bound, stop),
        };
        self.status = outcome.into();
        outcome
    }

    /// Runs the engine as [`run`](Self::run) does, and tightens the cutoff to
    /// `upper_bound`.
    fn run_engine(&mut self, upper_bound: C, stop: Stop) -> Outcome {
        if upper_bound < self.cutoff {
            self.cutoff = upper_bound.clone();
        }
        let top = C::pruning_top(upper_bound, self.settings.epsilon);
        let result = self.engine.run(&mut self.graph, stop, top.clone());
        // A run that faulted may also have wiped out or pushed c₀ past the
        // top, which an unsound state does not show.
        if self.graph.range_fault().is_some() {
            return Outcome::Partial;
        }
        let failed = Outcome::Failed {
            blamed: self.engine.blamed_edge(),
        };
        match result {
            Err(_) => failed,
            // With every node eliminated, propagation cannot wipe out.
            Ok(_) if self.graph.constant() >= top => failed,
            Ok(Propagated::Fixpoint) => Outcome::Stable,
            Ok(Propagated::Stopped) => Outcome::Partial,
        }
    }

    /// Undoes to the checkpoint record at `index`, and drops every later one.
    fn restore(&mut self, index: usize) {
        self.checkpoints.truncate(index + 1);
        let record = self.checkpoints[index].clone();
        self.graph.undo_to(record.mark);
        self.decisions.truncate(record.decision_count);
        self.status = if record.is_failed {
            Status::Failed
        } else {
            Status::Stable
        };
        self.cutoff = record.cutoff;
        self.level = record.level;
        self.restrictions.in_force = record.restrictions_in_force;
    }

    /// Starts a new local history at decision level 0.
    fn start_local_history(&mut self) {
        self.level = DecisionLevel {
            history: LocalHistory(self.next_history),
            depth: 0,
        };
        self.next_history += 1;
    }
}

impl<C: IntegerCost, Obs: Observer<C>> SearchState<'_, C, Obs> {
    /// Runs up to [`STAGES`](virtual_arc_consistency::STAGES) stages of
    /// virtual arc consistency on the stable state, each followed by a run
    /// of the classes under `stop`, pruning with `upper_bound` as
    /// [`propagate`](Self::propagate) does. Stops early when a stage moves
    /// no cost or a run does not end stable, and returns how the last run
    /// ended, [`Outcome::Stable`] if none ran. Every stage moves costs
    /// through the kernel, so [`undo_to`](Self::undo_to) undoes it.
    ///
    /// Refuses unless the state is stable, and an upper bound above the
    /// cutoff or the least adopted guard, leaving the state unchanged.
    pub(crate) fn enforce_virtual_arc_consistency(
        &mut self,
        upper_bound: C,
        stop: Stop,
    ) -> Result<Outcome, StateError<C>> {
        self.check_stable()?;
        self.check_upper_bound(upper_bound)?;
        let top = C::pruning_top(upper_bound, self.settings.epsilon);
        for _ in 0..virtual_arc_consistency::STAGES {
            if !virtual_arc_consistency::enforce(&mut self.graph, top) {
                break;
            }
            let outcome = self.run(upper_bound, stop);
            if outcome != Outcome::Stable {
                return Ok(outcome);
            }
        }
        Ok(Outcome::Stable)
    }
}

/// Returns the option that the `Assign` decisions among `decisions` give each
/// of `node_count` nodes, or `None` if two give one node different options.
fn assigned_options(decisions: &[Decision], node_count: usize) -> Option<Vec<Option<usize>>> {
    let mut assigned = vec![None; node_count];
    for &decision in decisions {
        if let Decision::Assign { node, option } = decision {
            match assigned[node.index()] {
                Some(earlier) if earlier != option => return None,
                _ => assigned[node.index()] = Some(option),
            }
        }
    }
    Some(assigned)
}

impl<'a, C: ExactCost, Obs: Observer<C>> SearchState<'a, C, Obs> {
    /// Removes from the stable state every option that a strictly improving
    /// substitution to the test labelling displaces, preferring the options
    /// of `incumbent`, an assignment of every node, as [`substitution`]
    /// describes, and returns what it did. The next
    /// [`propagate`](Self::propagate) takes up the removals. DFS does this
    /// once, at the root. The pass asks `must_stop` before each of its
    /// rounds and removes nothing once it says yes.
    ///
    /// Refuses unless the state is stable.
    pub(crate) fn substitute(
        &mut self,
        incumbent: Option<&[usize]>,
        must_stop: impl Fn() -> bool,
    ) -> Result<Substitution, StateError<C>> {
        self.check_stable()?;
        Ok(substitution::substitute(
            &mut self.graph,
            self.settings.classes,
            incumbent,
            must_stop,
        ))
    }

    /// Solves the residual problem of the stable state by bucket elimination
    /// along its min-fill order if it is narrow under `limits`, as
    /// [`bucket_elimination`] describes, and never changes the state. The
    /// elimination asks `must_stop` before each bucket and every 2¹⁶ tuples
    /// within one, and stops once it says yes.
    ///
    /// Refuses unless the state is stable.
    pub(crate) fn solve_by_buckets(
        &self,
        limits: BucketLimits,
        must_stop: impl Fn() -> bool,
    ) -> Result<Buckets<C>, StateError<C>> {
        self.check_stable()?;
        Ok(bucket_elimination::solve(&self.graph, limits, must_stop))
    }
}

#[cfg(test)]
mod tests;
