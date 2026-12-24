//! The proof log of an exact solve: what it derives from each kernel and
//! search event, as the [module documentation](super) describes.
//!
//! [`ProofLog`] receives the kernel events of the search graph and the search
//! events, through a shared reference that implements both observer traits.
//! Each search node, from the root down, holds the constraints below, which
//! it derives only when a step needs them:
//!
//! - **D**, objective minus the reparametrised costs at the node ≥ offset +
//!   c₀. D₀ is the normalisation step. A node's D is its parent's, or D₀ at
//!   the root, and takes in the node's moves since by one `pol` when a step
//!   reads it: when the node opens, when the root ends, or for a clique-slot
//!   step. Its multipliers are the whole Δ, so it holds everywhere; only
//!   which literals are false depends on the path.
//! - **S**, the last logged solution's objective ≤ cost − 1.
//! - **C = D + K·S**, which reads −Σ r·l ≥ c₀ + 1 − top over the residuals r,
//!   K times the objective minus D, kept while S stays the same. Each bound
//!   step takes the moves since into C by one `pol`, ahead of D, so a
//!   removal by the bound costs one `pol`, not two.
//!
//! K is 1 unless the search runs on an instance scaled by K for VAC. Then D₀
//! is multiplied by K before the root's moves, every D bounds K times the
//! objective, and residuals, c₀ and the top are in the search's scale. Only
//! the root's bound is divided by K, by [`State::divide_by_scale`].
//!
//! Each D is clean: no variable that the node's decisions P leave unassigned
//! has a negative residual. Only a removed option, a `y` of one, or a
//! literal whose entry a created edge forbids can go negative, so the `pol`
//! of each D also takes in cancellations, multiples of the marginals,
//! exactly-ones and clauses that set it false, which [`residuals`] tracks. Then C alone conflicts when c₀ reaches the top, and
//! sets false every live option that c₀ plus its residual prices at the top.
//! The root's D proves the root bound. Each step is a RUP whose hints name
//! the constraints that propagate it, so VeriPB propagates over few:
//!
//! - a removal by the bound, ¬P ∨ ¬x with C as its hint, a unit at the root;
//! - a removal by an ∞ support, ¬P ∨ ¬x, a unit at the root, from the
//!   option's `at_least` marginal and, for each partner, its `at_most`
//!   marginal and why the partner is false, or, for a live partner on a
//!   created edge, the clause of their entry, or, in a clause pair of the
//!   instance, from the clause of each forbidden partner, why each other
//!   partner is false and the partner node's `at_least` exactly-one;
//! - an entry that a created edge forbids between live options, ¬P ∨ ¬z, a
//!   unit at the root, from the triangle fact that z needs a triple, and why
//!   each triple is false;
//! - a node that fails, ¬P, from C when c₀ reached the top, or from the
//!   wiped-out node's `at_least` exactly-one and why each of its options is
//!   false;
//! - a node that completes to a leaf, ¬P, from C, the exactly-ones that fix
//!   each node with one live option, and, for each entry between fixed options
//!   with a positive residual, its row's `at_least` marginal and the
//!   `at_most` marginals of the row's other columns, which set it true;
//! - an open node whose branches are all closed, ¬P, from its children's
//!   clauses and the exactly-one of the node it branched on, and, if it
//!   pruned a branch by the bound, its C.
//!
//! A clause pair's marginals are not in the model. [`introduction`] derives
//! them for the rest of the proof: before D₀ if D₀ subtracts the pair's
//! excess over its shift, and otherwise at the first move on the pair, so
//! every move and cancellation finds them.
//!
//! RII eliminates a node i between its neighbours j < k into a created edge,
//! which [`literals`] maps to the literal set of {j, k}: their pair of the
//! instance, or a z-set of new literals if they had none. [`triangle`]
//! derives the facts of i, j and k the first time an elimination needs them,
//! and keeps them for the whole proof. D takes in multiples of the facts, by
//! [`State::take_in_created_edge`], that leave the residuals of z at the created
//! edge's costs, so that later moves on the edge are moves on its set, and
//! each entry at ∞ gets its clause, which the node keeps like its removal
//! clauses. A logged solution lists every new literal, as it lists every
//! literal the proof knows.
//!
//! RM merges i into a neighbour j that determines it, and creates an edge
//! from j to each other neighbour k. The log takes each in as RII's
//! elimination of i between j and k: the missing ∞ tuples leave each option
//! of j one option of i, so the created edge's costs are the least cost
//! through i, and the triangle's facts prove them.
//!
//! DEE removes an option b of node i for a witness a. [`dominance`] logs
//! ¬P ∨ ¬x_ib by `red` under `strengthening_to_core`, which the header
//! turns on for a solve with DEE, with a certificate that moves i and the
//! nodes RI folded into it, which [`residuals`] records by their parents. The
//! clause stays in the core for the rest of the proof, so it is not among
//! the node's clauses. Openness below the top is read against the kernel's
//! c₀, without the sibling cancellations that D moved out of it.
//!
//! The root's own ¬P is the empty clause, which ends the proof. Removals for
//! other reasons need no step below the root, since a decision's literal or
//! exactly-one, or an ∞ unary's model unit, sets them false. Each node's
//! clauses, D and C are deleted once its parent holds its clause, and every C
//! once a new solution makes it stale.
//!
//! The log mirrors DFS's stack from the search events: `Open` pushes a frame
//! with the node's D, C and clauses, `Branch` starts a node below the top
//! frame after DFS undid to it, `Fail` and `Leaf` end a node, and `Close`
//! pops a frame. `Restart` drops every frame, deleting its steps and its
//! children's clauses, and the root's next `Open` starts the new run from
//! the root's D; the logged solutions stay. `Cut` marks the top frame
//! incomplete: when it closes, it derives no ¬P, deletes its steps and its
//! children's clauses, and marks its parent incomplete in turn, so the
//! proof ends with the root's bound. Which node a strategy branches on and in which order its
//! values come is not logged: the clauses hold whatever the order.
//!
//! Under HBFS, a dive that reaches its backtrack limit suspends: each open
//! frame emits `Park`, and the log moves it into the parked tree of
//! [`frontier`], which mirrors the open list. A parked node keeps its
//! clauses and its children's, but not its D or C. It records the terms
//! that take its parent's D, or the root's for the base of a dive, to its
//! own, so it can derive D again. `Restore` replays from the root, which
//! keeps its D, and opens the restored node as the base of a new dive whose
//! frames work as above. When that dive closes its base, the base's ¬P goes
//! to its parked parent, and every parked node whose branches are then all
//! closed derives its own ¬P, from its children's clauses and the
//! exactly-one of the node it branched on, up to the root's empty clause.
//!
//! HBFS raises every branch bound in a dive to the floor, the larger of the
//! base's bound and its c₀, so it can prune a branch that the node's C does
//! not reach. Each prune therefore derives its clause at once: from the
//! base's ¬P when the floor reached the top, and otherwise from C. The
//! base's C proves the base's ¬P or, failing that, the parked ancestor whose
//! bound reached the top. The open nodes that HBFS discards at the end of an
//! exhausted solve stay parked, and a closing walk derives each one's D
//! again and refutes it under the last solution's bound. A stopped solve
//! whose reported bound exceeds the root's parks every open frame and runs
//! the same walk, under the guard `lb` and with that bound as the top.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::iter;
use std::num::NonZeroU32;

use campion_core::Outcome;
use campion_proof::{Bound, Conclusion, ConstraintId, Literal, Pol, ProofWriter};

use super::encoding::{Encoding, Equality, Layout, shift};
use super::{LoggedCost, ProofError, Variable};
use crate::exact::{self, Strategy};
use crate::model::{Assignment, Matrix, NodeId};
use crate::search::Decision;
use crate::search::events::{RootOutcome, SearchEvent, SearchObserver};
use crate::working::{
    CostMove, CreatedEdges, EdgeEvidence, EliminationRule, Event, EventKind, Explanation, GraphEdge, Observer,
    ProducedEdges, Side, Support,
};
use clique::ForcedRecord;
use frontier::Frontier;
use introduction::Introduced;
use literals::{LiteralSets, Oriented};
use residuals::{Death, Deaths, Fold, Folds, Residuals, Trail};
use search::{Frame, Held, Scope, refutation};
use triangle::{Roles, Triangle};

mod clique;
mod dominance;
mod frontier;
mod introduction;
mod literals;
mod residuals;
mod search;
#[cfg(test)]
mod tests;
mod triangle;

/// The proof log of one solve, shared by reference between the search graph's
/// kernel, as its [`Observer`], and the search, as its [`SearchObserver`].
///
/// The first error it meets, a write that failed or a step whose numbers
/// leave the supported range, stops the log and asks the search to stop;
/// [`finish`](Self::finish) returns it.
pub(crate) struct ProofLog<'a, W: Write, C: LoggedCost> {
    state: RefCell<State<'a, W, C>>,
}

impl<'a, W: Write, C: LoggedCost> ProofLog<'a, W, C> {
    /// Writes the proof's header and its first step, which normalises the
    /// objective, to `out`, for a search by `strategy`, with dead-end
    /// elimination if `is_dee`, on the instance with every cost multiplied
    /// by `scale`.
    pub(crate) fn start(
        encoding: &'a Encoding<'a, C>,
        out: W,
        strategy: Strategy,
        is_dee: bool,
        scale: NonZeroU32,
    ) -> Result<Self, ProofError> {
        Ok(Self {
            state: RefCell::new(State::start(encoding, out, strategy, is_dee, scale)?),
        })
    }

    /// Logs `assignment` as a solution of cost `cost`, unless the log holds
    /// one that costs no more. An exact solve logs its warm start so before
    /// the search starts, since the incumbent takes it without an event, and
    /// LNS each improving solution.
    pub(crate) fn log_solution(&self, assignment: &[usize], cost: C) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.log_solution(cost, assignment));
    }

    /// Writes the conclusion of the solve that ended with `outcome` and
    /// returns the proof's writer, or the first error the log met.
    pub(crate) fn finish<V>(self, outcome: &Outcome<C, Assignment, V>) -> Result<W, ProofError> {
        self.state.into_inner().finish(outcome)
    }
}

impl<W: Write, C: LoggedCost> Observer<C> for &ProofLog<'_, W, C> {
    fn observe(&mut self, event: Event<'_, C>) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.observe_kernel(event));
    }
}

impl<W: Write, C: LoggedCost> SearchObserver<C> for &ProofLog<'_, W, C> {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.observe_search(event));
    }

    fn observe_root(&mut self, outcome: RootOutcome) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.end_root(outcome));
    }

    fn is_stop_requested(&self) -> bool {
        self.state.borrow().error.is_some()
    }
}

/// What the proof concludes.
#[derive(Debug, Clone, Copy)]
enum RootEnd {
    /// The root has not propagated: the search stopped before it.
    Pending,
    /// The root is stable, and `hint` proves objective ≥ `lower`.
    Bound { lower: i128, hint: ConstraintId },
    /// The root failed, or the search closed it, and `hint` is a
    /// contradiction under the logged solutions.
    Contradiction { hint: ConstraintId },
}

/// Which part of the solve the log follows.
enum Phase {
    /// The root propagates, and `constant` follows its c₀.
    Root { constant: i128 },
    /// The search explores below a stable root.
    Search,
    /// Nothing is left to log: the root failed or the search closed it.
    Ended,
}

/// A logged solution: its cost and the constraint objective ≤ cost − 1 that
/// `soli` derived.
#[derive(Debug, Clone, Copy)]
struct LoggedSolution {
    cost: i128,
    id: ConstraintId,
}

struct State<'a, W: Write, C: LoggedCost> {
    encoding: &'a Encoding<'a, C>,
    proof: ProofWriter<W>,
    offset: i128,
    /// K, the factor that the search multiplied every cost by, 1 without
    /// VAC. Every D bounds K times the objective, and the residuals and c₀
    /// are in the search's scale.
    scale: NonZeroU32,
    /// D₀, objective minus the normalised costs ≥ offset, which every other
    /// step builds on and the log never deletes.
    normalisation: ConstraintId,
    /// The literal sets of the node pairs that steps name.
    sets: LiteralSets,
    /// What the proof introduced or derived for the literal sets.
    introduced: Introduced,
    /// The facts of every triangle that RII eliminated a node of, by its
    /// nodes i, j and k.
    triangles: BTreeMap<[NodeId; 3], Triangle>,
    solution: Option<LoggedSolution>,
    /// The objective ≤ cost − 1 of every logged solution, in the core set,
    /// which a dominance step proves under its witness.
    solutions: Vec<ConstraintId>,
    /// The moves that the propagating node's D and C have not taken in.
    moves: Moves,
    /// The residuals of the propagating node's D with its pending moves.
    residuals: Residuals,
    /// Why each removed option is false under the propagating node's path.
    deaths: Deaths,
    /// The nodes that RI folded under the propagating node's path.
    folds: Folds,
    /// The literal sets of each node's pairs, by node.
    pairs_of: Vec<Vec<usize>>,
    /// The undo journal of `residuals`, `deaths` and `folds`.
    trail: Trail,
    phase: Phase,
    /// The search node that propagates: the root until it opens, then each
    /// node from its branch until it opens or ends.
    node: Option<Scope>,
    /// The open search nodes, the root first.
    frames: Vec<Frame<C>>,
    /// The decisions P of the propagating node.
    path: Vec<Decision>,
    /// Under HBFS, the parked nodes.
    frontier: Option<Frontier<C>>,
    /// The AMO of each resource of the clique slot, by its sorted options.
    amos: BTreeMap<Vec<(NodeId, usize)>, ConstraintId>,
    /// The evidence of the forced-pair removal that the kernel is about to
    /// make.
    forced: Option<ForcedRecord>,
    end: RootEnd,
    error: Option<ProofError>,
}

const PROPAGATING: &str = "kernel events and node ends come while a search node propagates";

impl<'a, W: Write, C: LoggedCost> State<'a, W, C> {
    fn start(
        encoding: &'a Encoding<'a, C>,
        out: W,
        strategy: Strategy,
        is_dee: bool,
        scale: NonZeroU32,
    ) -> Result<Self, ProofError> {
        let instance = encoding.instance;
        let mut proof = ProofWriter::new(out, encoding.layout.constraint_count())?;
        if is_dee {
            proof.strengthening_to_core()?;
        }
        let node_shifts: Vec<i128> = instance
            .nodes()
            .iter()
            .map(|node| encoding.scalar(shift(instance.vector(node.original_costs()))))
            .collect();
        let sets = LiteralSets::new(encoding);
        let mut introduced = Introduced::new(encoding);
        let normalisation = write_normalisation(&mut proof, encoding, &node_shifts, &sets, &mut introduced)?;
        // The root's D starts from K·D₀, in the search's scale.
        let root = if scale == NonZeroU32::MIN {
            Held::shared(normalisation)
        } else {
            Held::owned(proof.pol(&Pol::from(normalisation).times(u128::from(scale.get())))?)
        };
        let mut trail = Trail::default();
        let mut deaths = Deaths::new(encoding);
        for (node, option, unit) in encoding.layout.forbidden_units() {
            deaths.record(node, option, Death::Clause(unit), &mut trail);
        }
        let is_hbfs = strategy == Strategy::Hbfs;
        debug_assert!(
            !is_hbfs || scale == NonZeroU32::MIN,
            "the solve refuses VAC under HBFS, whose steps add no factor"
        );
        let mut pairs_of = vec![Vec::new(); instance.node_count()];
        for (set, pair) in encoding.pairs.iter().enumerate() {
            pairs_of[pair.first.index()].push(set);
            pairs_of[pair.second.index()].push(set);
        }
        Ok(Self {
            encoding,
            proof,
            offset: encoding.scalar(instance.offset()),
            scale,
            normalisation,
            sets,
            introduced,
            triangles: BTreeMap::new(),
            solution: None,
            solutions: Vec::new(),
            moves: Moves::default(),
            residuals: Residuals::new(encoding, &node_shifts, i128::from(scale.get()))?,
            deaths,
            folds: Folds::new(instance.node_count()),
            pairs_of,
            trail,
            phase: Phase::Root { constant: 0 },
            node: Some(Scope::new(root, is_hbfs)),
            frames: Vec::new(),
            path: Vec::new(),
            frontier: is_hbfs.then(Frontier::default),
            amos: BTreeMap::new(),
            forced: None,
            end: RootEnd::Pending,
            error: None,
        })
    }

    /// Runs `step` unless an earlier step failed, and keeps its error.
    fn attempt(&mut self, step: impl FnOnce(&mut Self) -> Result<(), ProofError>) {
        if self.error.is_none()
            && let Err(error) = step(self)
        {
            self.error = Some(error);
        }
    }

    fn observe_kernel(&mut self, event: Event<'_, C>) -> Result<(), ProofError> {
        match event.kind {
            EventKind::CostMoved(cost_move) => {
                let (multiplied, amount) = self.multiplied(cost_move)?;
                if let (Phase::Root { constant }, Multiplied::ExactlyOne { .. }) = (&mut self.phase, multiplied) {
                    *constant = checked::add(*constant, amount)?;
                }
                if let Multiplied::Marginal { set, .. } = multiplied {
                    self.ensure_introduced(set)?;
                }
                self.moves.add(multiplied, amount)?;
                self.residuals.record(multiplied, amount, &mut self.trail)?;
                // The slot's last evaluation no longer matches the costs.
                if let Some(node) = &mut self.node {
                    node.slot = None;
                }
            }
            EventKind::CliqueSlot(evidence) => self.observe_slot(evidence)?,
            EventKind::OptionRemoved {
                node,
                option,
                explanation,
                constant,
                unary,
                ..
            } => {
                if let Phase::Root { constant: root } = self.phase {
                    debug_assert_eq!(
                        self.encoding.try_scalar(constant).ok(),
                        Some(root),
                        "the log follows c₀"
                    );
                }
                self.log_removal(node, option, &explanation, constant, unary)?;
            }
            EventKind::NodeEliminated {
                elimination, produced, ..
            } => match elimination.rule {
                EliminationRule::DegreeZero => {}
                EliminationRule::DegreeOne { used } => {
                    let fold = Fold {
                        parent: used.neighbour,
                        set: self.sets.of_edge(used.edge),
                    };
                    self.folds.record(elimination.node, fold, &mut self.trail);
                }
                EliminationRule::DegreeTwo {
                    used, produced: edge, ..
                } => {
                    let matrix = produced.iter().next().expect("RII creates one edge").matrix;
                    let neighbours = used.map(|adjacent| adjacent.neighbour);
                    self.log_triangle(elimination.node, neighbours, edge, matrix)?;
                }
                EliminationRule::Merge { used, produced: edges } => {
                    self.log_merge(elimination.node, used.neighbour, edges, produced)?;
                }
                EliminationRule::LateDecision { .. } | EliminationRule::EarlyDecision { .. } => {
                    unreachable!("exact search runs no RN step")
                }
            },
            // Only RII and RM create edges, and the elimination that each
            // creation belongs to follows it before any move, so the log
            // maps it there.
            EventKind::EdgeCreated { .. } | EventKind::EdgeDisconnected { .. } | EventKind::HistoryDropped { .. } => {}
        }
        Ok(())
    }

    /// Logs RM's merge of `node` into `target` as one RII step per created
    /// edge: the edge from `target` to each other neighbour k takes the
    /// costs at `node`'s determined option, which is the least cost through
    /// `node` because the missing ∞ tuples leave each option of `target` one
    /// option of `node`, so the triangle (`node`; `target`, k) proves it.
    fn log_merge(
        &mut self,
        node: NodeId,
        target: NodeId,
        edges: CreatedEdges,
        produced: ProducedEdges<'_, C>,
    ) -> Result<(), ProofError> {
        for (edge, created) in edges.iter().zip(produced.iter()) {
            let neighbours = [created.first, created.second];
            debug_assert!(neighbours.contains(&target), "RM's edges leave the target");
            self.log_triangle(node, neighbours, edge, created.matrix)?;
        }
        Ok(())
    }

    /// Logs the elimination of `node` between `neighbours`, the lower
    /// first, into the created `edge` with costs `matrix`: the triangle's
    /// facts unless an earlier elimination derived them, the clause of every
    /// entry that the matrix forbids, and the multiples of the facts that
    /// take the matrix into D.
    fn log_triangle(
        &mut self,
        node: NodeId,
        neighbours: [NodeId; 2],
        edge: GraphEdge,
        matrix: &Matrix<C>,
    ) -> Result<(), ProofError> {
        let roles = self.roles(node, neighbours, edge)?;
        let triangle = self.triangle(roles)?;
        let result = self.take_in_created_edge(&triangle, matrix);
        self.triangles.insert(roles.nodes, triangle);
        result
    }

    /// Takes the created edge of `triangle`'s elimination, with costs
    /// `matrix`, into the pending moves of D, as the [module
    /// documentation](self) describes.
    ///
    /// D is first made clean. For an option a of i, r̂(a) is the largest
    /// M′(b, c) − R(y_ij(a, b)) − R(y_ik(a, c)) over the triples with an M′,
    /// or 0. D then takes row a's `at_most` marginal in {i, j} times r̂(a),
    /// Eq2(a, b) times r̂(a) + R(y_ij(a, b)), Eq3(a, c) times R(y_ik(a, c))
    /// and Eq4(b, c) times M′(b, c), all read before any is added. That
    /// empties the residuals of the triples' `y`, leaves each triple literal
    /// a non-negative one, and raises each z_bc's to the matrix's cost.
    fn take_in_created_edge(&mut self, triangle: &Triangle, matrix: &Matrix<C>) -> Result<(), ProofError> {
        self.clean_up()?;
        let surpluses = self.surpluses(triangle, matrix)?;
        self.raise_dead_entries(triangle, &surpluses)?;
        let roles = triangle.roles;
        let i = roles.nodes[0];
        let [di, dj, dk] = triangle.sizes;
        let mut raises = vec![0; di];
        for triple @ [a, b, c] in triangle.triples() {
            if let Some(surplus) = surpluses[b * dk + c] {
                let to_first = self.triple_entry(roles.to_first.set, roles.to_first.entry(a, b))?;
                let to_second = self.triple_entry(roles.to_second.set, roles.to_second.entry(a, c))?;
                let raise = checked::sub(checked::sub(surplus, to_first)?, to_second)?;
                raises[triple[0]] = raises[triple[0]].max(raise);
            }
        }
        let mut terms = Vec::new();
        let mut entries = Vec::new();
        for (a, &raise) in raises.iter().enumerate() {
            require_order::<C>("r̂ keeps a live option's residual non-negative", || {
                Ok(self.deaths.get(i, a).is_some() || raise <= self.residuals.option(i, a)?)
            })?;
            for b in (0..dj).filter(|&b| triangle.eq2(a, b).is_some()) {
                let (set, at) = (roles.to_first.set, roles.to_first.entry(a, b));
                let residual = self.triple_entry(set, at)?;
                let multiplier = checked::add(raise, residual)?;
                terms.push((triangle.eq2(a, b), multiplier));
                entries.push((set, at, checked::neg(multiplier)?));
            }
            for c in (0..dk).filter(|&c| triangle.eq3(a, c).is_some()) {
                let (set, at) = (roles.to_second.set, roles.to_second.entry(a, c));
                let residual = self.triple_entry(set, at)?;
                terms.push((triangle.eq3(a, c), residual));
                entries.push((set, at, checked::neg(residual)?));
            }
        }
        for (b, c) in (0..dj).flat_map(|b| (0..dk).map(move |c| (b, c))) {
            if let Some(surplus) = surpluses[b * dk + c] {
                terms.push((triangle.eq4(b, c), surplus));
                entries.push((roles.between, (b, c), surplus));
            }
        }
        for (a, &raise) in raises.iter().enumerate() {
            let row = Multiplied::Marginal {
                set: roles.to_first.set,
                side: roles.to_first.own_side(),
                option: a,
            };
            let lowered = checked::neg(raise)?;
            self.moves.add(row, lowered)?;
            self.residuals.record(row, lowered, &mut self.trail)?;
        }
        for (set, at, amount) in entries {
            self.residuals.raise_entry(set, at, amount, &mut self.trail)?;
        }
        for (id, amount) in terms {
            let id = id.expect("each term's fact exists");
            self.moves.add(Multiplied::Constraint { id }, amount)?;
        }
        Ok(())
    }

    /// Returns the residual of the entry of `set` that a triple names, which
    /// has a literal.
    fn triple_entry(&self, set: usize, entry: (usize, usize)) -> Result<i128, ProofError> {
        Ok(self
            .residuals
            .entry(set, entry)?
            .expect("a triple's entries have literals"))
    }

    /// Returns M′(b, c) by b·dₖ + c for live options b of j and c of k whose
    /// z_bc exists and costs finitely in `matrix`: the cost less the residual
    /// of z_bc, `None` otherwise. Writes the clause ¬P ∨ ¬z_bc of each entry
    /// at ∞ that no earlier step set false.
    fn surpluses(&mut self, triangle: &Triangle, matrix: &Matrix<C>) -> Result<Vec<Option<i128>>, ProofError> {
        let roles = triangle.roles;
        let [_, j, k] = roles.nodes;
        let [_, dj, dk] = triangle.sizes;
        let between = self.sets.get(self.encoding, roles.between);
        let mut surpluses = vec![None; dj * dk];
        for (b, c) in (0..dj).flat_map(|b| (0..dk).map(move |c| (b, c))) {
            let Some(residual) = self.residuals.entry(roles.between, (b, c))? else {
                continue;
            };
            if self.deaths.get(j, b).is_some() || self.deaths.get(k, c).is_some() {
                continue;
            }
            let cost = matrix.cost(b, c);
            if !cost.is_infinite() {
                let surplus = checked::sub(self.encoding.try_scalar(cost)?, residual)?;
                require_order::<C>("the matrix's cost is at least the residual of z", || Ok(surplus >= 0))?;
                surpluses[b * dk + c] = Some(surplus);
            } else if self.deaths.entry(roles.between, (b, c)).is_none() {
                let hints = self.entry_death_hints(triangle, [b, c]);
                let variable = between.entry(b, c).expect("the entry has a literal");
                let clause = self.log_clause(Some(Literal::negative(variable)), hints)?;
                self.deaths.record_entry(roles.between, (b, c), clause, &mut self.trail);
            }
        }
        Ok(surpluses)
    }

    /// Raises the residuals that would let r̂(a) exceed R(x_ia) for a live
    /// option a of i, by the clauses that set them false.
    ///
    /// For a live a, the kernel's costs bound M′(b, c) by R(x_ia) plus the
    /// residuals of y_ij(a, b) and y_ik(a, c), unless one of them is at ∞
    /// through an earlier RII's clause, which then takes in the excess.
    fn raise_dead_entries(&mut self, triangle: &Triangle, surpluses: &[Option<i128>]) -> Result<(), ProofError> {
        let roles = triangle.roles;
        let i = roles.nodes[0];
        let dk = triangle.sizes[2];
        for [a, b, c] in triangle.triples().filter(|&[a, ..]| self.deaths.get(i, a).is_none()) {
            let Some(surplus) = surpluses[b * dk + c] else {
                continue;
            };
            let first = (roles.to_first.set, roles.to_first.entry(a, b));
            let second = (roles.to_second.set, roles.to_second.entry(a, c));
            let mut excess = surplus;
            for (set, entry) in [first, second] {
                excess = checked::sub(excess, self.triple_entry(set, entry)?)?;
            }
            excess = checked::sub(excess, self.residuals.option(i, a)?)?;
            if excess <= 0 {
                continue;
            }
            let ((set, entry), id) = [first, second]
                .into_iter()
                .find_map(|(set, entry)| Some(((set, entry), self.deaths.entry(set, entry)?)))
                .expect("a live option's triple at ∞ has a literal that an earlier RII set false");
            self.residuals.raise_entry(set, entry, excess, &mut self.trail)?;
            self.moves.add(Multiplied::Constraint { id }, excess)?;
        }
        Ok(())
    }

    /// Returns the hints of the clause ¬P ∨ ¬z_bc for live options b of j and
    /// c of k whose entry the matrix of `triangle`'s elimination forbids:
    /// Eq4(b, c), and for each triple (a, b, c) why it is false: F1, row a's
    /// implication of x_ia and why x_ia is false for a removed a, or else F1
    /// or F4 and the clause that set y_ij(a, b) or y_ik(a, c) false.
    fn entry_death_hints(&self, triangle: &Triangle, [b, c]: [usize; 2]) -> Vec<ConstraintId> {
        let roles = triangle.roles;
        let i = roles.nodes[0];
        let layout = &self.encoding.layout;
        let mut hints = vec![triangle.eq4(b, c).expect("the entry has a literal")];
        for a in (0..triangle.sizes[0]).filter(|&a| triangle.contains([a, b, c])) {
            let triple = [a, b, c];
            let (to_first, to_second) = (roles.to_first.entry(a, b), roles.to_second.entry(a, c));
            if let Some(death) = self.deaths.get(i, a) {
                let (row, col) = to_first;
                let side = roles.to_first.own_side();
                hints.push(triangle.to_first(triple));
                hints.push(self.introduced.implication(layout, roles.to_first.set, row, col, side));
                hints.extend(death.reason(layout));
            } else if let Some(clause) = self.deaths.entry(roles.to_first.set, to_first) {
                hints.extend([triangle.to_first(triple), clause]);
            } else {
                let clause = self
                    .deaths
                    .entry(roles.to_second.set, to_second)
                    .expect("a live option's triple at ∞ has a literal that an earlier RII set false");
                hints.extend([triangle.to_second(triple), clause]);
            }
        }
        hints
    }

    /// Returns the roles of the elimination of `node` between `neighbours`,
    /// the lower first, into the created edge `produced`. Maps the created
    /// edge to the set of the neighbours, which it adds if they have none,
    /// and introduces the three sets. `node` has a live edge to each
    /// neighbour, so their sets exist.
    fn roles(&mut self, node: NodeId, [first, second]: [NodeId; 2], produced: GraphEdge) -> io::Result<Roles> {
        let (between, is_new) = self.sets.between(first, second);
        if is_new {
            self.residuals.add_product(&self.sets.get(self.encoding, between));
        }
        self.sets.map_created(produced, between);
        let oriented = |sets: &LiteralSets, neighbour: NodeId| Oriented {
            set: sets.of_nodes(node.min(neighbour), node.max(neighbour)),
            is_swapped: node > neighbour,
        };
        let roles = Roles {
            nodes: [node, first, second],
            to_first: oriented(&self.sets, first),
            to_second: oriented(&self.sets, second),
            between,
        };
        for set in [roles.to_first.set, roles.to_second.set, between] {
            self.ensure_introduced(set)?;
        }
        Ok(roles)
    }

    /// Returns the facts of the triangle of `roles`, which it derives unless
    /// an earlier elimination did. The caller puts them back.
    fn triangle(&mut self, roles: Roles) -> io::Result<Triangle> {
        if let Some(triangle) = self.triangles.remove(&roles.nodes) {
            return Ok(triangle);
        }
        let mut context = triangle::Context {
            proof: &mut self.proof,
            encoding: self.encoding,
            sets: &self.sets,
            introduced: &mut self.introduced,
        };
        triangle::derive(&mut context, roles)
    }

    /// Introduces the literals and marginals of `set` unless the model or the
    /// proof has them.
    fn ensure_introduced(&mut self, set: usize) -> io::Result<()> {
        let literals = self.sets.get(self.encoding, set);
        if self.introduced.is_missing(set, &literals) {
            self.introduced
                .introduce(&mut self.proof, self.encoding, set, &literals)?;
        }
        Ok(())
    }

    /// Returns the constraint that `cost_move` multiplies and by how much:
    /// the amount moved into c₀, or the change of a Δ.
    fn multiplied(&self, cost_move: CostMove<C>) -> Result<(Multiplied, i128), ProofError> {
        let marginal = |edge: GraphEdge, side, option| {
            let side = match side {
                Side::First => 0,
                Side::Second => 1,
            };
            Multiplied::Marginal {
                set: self.sets.of_edge(edge),
                side,
                option,
            }
        };
        let scalar = |amount| self.encoding.try_scalar(amount);
        Ok(match cost_move {
            CostMove::UnaryProjected { node, amount } => {
                (Multiplied::ExactlyOne { node: node.index() }, scalar(amount)?)
            }
            CostMove::EdgeProjected {
                edge,
                side,
                option,
                amount,
            } => (marginal(edge, side, option), scalar(amount)?),
            CostMove::EdgeExtended {
                edge,
                side,
                option,
                amount,
            } => (marginal(edge, side, option), checked::neg(scalar(amount)?)?),
        })
    }

    /// Records the removal of `option` of `node`, under c₀ `constant` and
    /// with reparametrised unary cost `unary` then, with the step that a
    /// later hint or cancellation needs: the clause ¬P ∨ ¬x for a removal by
    /// the bound, with C as its hint, or by an ∞ support, a unit for an
    /// assumption, and the `red` clause ¬P ∨ ¬x of a dominance. A decision's
    /// removal needs none.
    fn log_removal(
        &mut self,
        node: NodeId,
        option: usize,
        explanation: &Explanation<'_, C>,
        constant: C,
        unary: C,
    ) -> Result<(), ProofError> {
        let forced = self.forced.take();
        // The model's unit removes a forbidden option, for whatever reason
        // the kernel removes it.
        if self.deaths.get(node, option).is_some() {
            return Ok(());
        }
        let death = match explanation {
            Explanation::Bound { top } => {
                require_order::<C>("the bound reached the top", || {
                    if unary.is_infinite() {
                        return Ok(true);
                    }
                    let bound = checked::add(self.encoding.try_scalar(constant)?, self.encoding.try_scalar(unary)?)?;
                    Ok(bound >= self.encoding.try_scalar(*top)?)
                })?;
                let solution = self.solution_at(*top);
                let bound_step = self.derive_bound_step(solution)?;
                Death::Clause(self.log_removal_clause(node, option, vec![bound_step])?)
            }
            Explanation::InfiniteSupport(support) => {
                let hints = self.support_hints(node, option, support);
                Death::Clause(self.log_removal_clause(node, option, hints)?)
            }
            // The root imposes the assumptions, and unit propagation from
            // the assumption's unit and exactly-one proves its removals.
            Explanation::Assumption { .. } => {
                debug_assert!(self.path.is_empty(), "only the root imposes assumptions");
                Death::Clause(self.log_removal_clause(node, option, Vec::new())?)
            }
            Explanation::Decision { .. } => self.decision_death(node, option),
            Explanation::InfiniteUnary => unreachable!("only the model makes a unary cost ∞, and forbids the option"),
            Explanation::CliqueBound { top } => {
                Death::Clause(self.log_forced_removal(node, option, forced, (constant, unary, *top))?)
            }
            Explanation::Substitution { .. } => unreachable!("proof mode refuses substitution pruning"),
            Explanation::Shared { .. } => unreachable!("proof mode refuses more than one worker, so nothing is shared"),
            Explanation::Dominance { witness, top } => {
                let constant = self.encoding.try_scalar(constant)?;
                Death::Clause(self.log_dominance(node, option, *witness, constant, *top)?)
            }
        };
        self.deaths.record(node, option, death, &mut self.trail);
        Ok(())
    }

    /// Writes the clause ¬P ∨ ¬x that removes `option` of `node`, a unit at
    /// the root, by RUP over `hints`, and keeps it while the node is open.
    fn log_removal_clause(
        &mut self,
        node: NodeId,
        option: usize,
        hints: Vec<ConstraintId>,
    ) -> io::Result<ConstraintId> {
        // An assigned option's ¬x is in ¬P already.
        let is_assigned = self.path.contains(&Decision::Assign { node, option });
        let removal = (!is_assigned).then_some(Literal::negative(Variable::Node { node, option }));
        self.log_clause(removal, hints)
    }

    /// Writes the clause ¬P ∨ `literal`, ¬P alone without one, by RUP over
    /// `hints`, and keeps it while the node is open. The root's clauses are
    /// units, or empty, and stay for the whole proof.
    fn log_clause(&mut self, literal: Option<Literal<Variable>>, hints: Vec<ConstraintId>) -> io::Result<ConstraintId> {
        let extra = literal.map(|literal| (1, literal));
        let clause = self.proof.rup_hinted(refutation(&self.path).chain(extra), 1, hints)?;
        if !matches!(self.phase, Phase::Root { .. }) {
            self.node.as_mut().expect(PROPAGATING).clauses.push(clause);
        }
        Ok(clause)
    }

    /// Returns the hints that refute `option` of `node` when it has no
    /// support on `support`'s edge: in its literal set, the option's line's
    /// `at_least` marginal, which needs a true literal, and for each partner
    /// with a literal on the line, the partner's `at_most` marginal and why
    /// the partner is false, or, for a live partner, the clause that set the
    /// literal false when RII created the edge with ∞ there. A clause pair of
    /// the instance gets the [`clause_support_hints`](Self::clause_support_hints)
    /// instead, which need no `y`, so they serve whether the proof introduced
    /// it or not.
    fn support_hints(&self, node: NodeId, option: usize, support: &Support<'_, C>) -> Vec<ConstraintId> {
        let set = match &support.edge {
            EdgeEvidence::Setup(edge) if self.encoding.pairs[edge.index()].is_clause_pair() => {
                return self.clause_support_hints(node, option, edge.index());
            }
            EdgeEvidence::Setup(edge) => edge.index(),
            EdgeEvidence::Created(edge) => {
                let (first, second) = edge.endpoints();
                self.sets.of_nodes(first, second)
            }
        };
        let literals = self.sets.get(self.encoding, set);
        let layout = &self.encoding.layout;
        let side = usize::from(node != literals.first);
        let partner_node = literals.node(1 - side);
        let partners = if side == 0 { literals.cols } else { literals.rows };
        let mut hints = vec![self.introduced.marginal(layout, set, side, option).at_least];
        for partner in 0..partners {
            let entry = if side == 0 {
                (option, partner)
            } else {
                (partner, option)
            };
            if literals.entry(entry.0, entry.1).is_none() {
                continue;
            }
            match self.deaths.get(partner_node, partner) {
                Some(death) => {
                    hints.push(self.introduced.marginal(layout, set, 1 - side, partner).at_most);
                    hints.extend(death.reason(layout));
                }
                None => hints.push(
                    self.deaths
                        .entry(set, entry)
                        .expect("an option loses its support only once its partners are removed or at ∞"),
                ),
            }
        }
        hints
    }

    /// Returns the [`support_hints`](Self::support_hints) of `option` of
    /// `node` in the clause pair `pair`.
    fn clause_support_hints(&self, node: NodeId, option: usize, pair: usize) -> Vec<ConstraintId> {
        let node_pair = &self.encoding.pairs[pair];
        let layout = &self.encoding.layout;
        let (partner_node, partners) = if node == node_pair.first {
            (node_pair.second, node_pair.cols())
        } else {
            (node_pair.first, node_pair.rows())
        };
        let mut hints = Vec::with_capacity(partners + 1);
        for partner in 0..partners {
            let (row, col) = if node == node_pair.first {
                (option, partner)
            } else {
                (partner, option)
            };
            if node_pair.finite_entry(row, col).is_none() {
                hints.push(self.encoding.clause(pair, row, col));
                continue;
            }
            let death = self
                .deaths
                .get(partner_node, partner)
                .expect("an option loses its support only once its finite partners are removed");
            hints.extend(death.reason(layout));
        }
        hints.push(layout.exactly_one(partner_node).at_least);
        hints
    }

    /// Returns why a decision of the propagating node's path removed `option`
    /// of `node`: the decision removed it, or assigned another option.
    fn decision_death(&self, node: NodeId, option: usize) -> Death {
        if self.path.contains(&Decision::Remove { node, option }) {
            return Death::Path;
        }
        debug_assert!(
            self.path
                .iter()
                .any(|decision| matches!(decision, Decision::Assign { node: assigned, .. } if *assigned == node)),
            "a decision removes its option or the other options of its node"
        );
        Death::Sibling { node }
    }

    /// Returns the last logged solution, which gives the pruning top `top`.
    fn solution_at(&self, top: C) -> LoggedSolution {
        let solution = self
            .solution
            .expect("only a logged solution gives the upper bound that prunes");
        debug_assert!(
            top.is_infinite()
                || self.encoding.try_scalar(top).ok()
                    == (solution.cost.checked_sub(self.offset)).map(|upper| exact::scale_cutoff(upper, self.scale)),
            "the top is the last solution's cost, normalised, as the cutoff of the search's scale"
        );
        solution
    }

    /// Takes the propagating node's moves into its D and C, and derives its
    /// C under `solution` unless it holds it, whose id it returns.
    fn derive_bound_step(&mut self, solution: LoggedSolution) -> Result<ConstraintId, ProofError> {
        let terms = self.take_moves()?;
        let node = self.node.as_mut().expect(PROPAGATING);
        node.take_moves(&mut self.proof, terms)?;
        node.derive_bound_step(&mut self.proof, solution, self.scale)
    }

    /// Returns the constraints and multipliers that take the propagating
    /// node's moves, and the cancellations that keep D clean, into its D and
    /// C, and forgets the moves.
    fn take_moves(&mut self) -> Result<Vec<(ConstraintId, u128)>, ProofError> {
        self.clean_up()?;
        Ok(self.moves.take(&self.encoding.layout, &self.introduced))
    }

    /// Adds to the moves the cancellations that make D clean again after
    /// them, which the steps that follow rest on.
    fn clean_up(&mut self) -> Result<(), ProofError> {
        let touched: Vec<Multiplied> = self.moves.touched().collect();
        let cancellations = self
            .residuals
            .cancellations(touched.iter().copied(), &self.deaths, &mut self.trail)?;
        for (multiplied, amount) in cancellations {
            self.moves.add(multiplied, amount)?;
        }
        require_order::<C>("the cancellations leave D clean", || {
            self.residuals.is_clean_on(&touched, &self.deaths)
        })?;
        debug_assert!(self.residuals.is_clean(&self.deaths), "the cancellations leave D clean");
        Ok(())
    }

    /// Returns the hints that refute every option of `node`: its `at_least`
    /// exactly-one and the reason of each removed option. A node's branches
    /// add the clauses of its live options.
    fn exactly_one_hints(&self, node: NodeId) -> Vec<ConstraintId> {
        let layout = &self.encoding.layout;
        let reasons = self.deaths.of(node).flatten().filter_map(|death| death.reason(layout));
        let mut hints: Vec<ConstraintId> = iter::once(layout.exactly_one(node).at_least).chain(reasons).collect();
        hints.sort_unstable();
        hints.dedup();
        hints
    }

    /// Logs a solution of `cost`, in the caller's scale, unless it does not
    /// improve on the last one: after a warm start the incumbent reports an
    /// equal-cost replacement, which `soli` would refuse. Every C that rests
    /// on the previous solution is deleted, but not the previous solution's
    /// objective ≤ cost − 1: it is in the core, and VeriPB checks a core
    /// deletion against the whole core, which takes minutes once RII has
    /// moved millions of triple definitions there.
    fn log_solution(&mut self, cost: C, assignment: &[usize]) -> Result<(), ProofError> {
        let cost = self.encoding.try_scalar(cost)?;
        if self.solution.is_some_and(|solution| cost >= solution.cost) {
            return Ok(());
        }
        let literals = self.solution_literals(assignment);
        let id = self.proof.log_improving_solution(literals, cost)?;
        self.solution = Some(LoggedSolution { cost, id });
        self.solutions.push(id);
        let scopes = self
            .node
            .iter_mut()
            .chain(self.frames.iter_mut().map(|frame| &mut frame.scope));
        let stale: Vec<ConstraintId> = scopes.filter_map(Scope::forget_bound_step).collect();
        Ok(self.proof.delete(stale)?)
    }

    /// Returns a literal for every variable that the proof knows so far, true
    /// exactly where `assignment` puts it: each option, each entry of a
    /// literal set that the model has or the proof introduced, and each triple
    /// of a derived triangle. VeriPB then finds every constraint satisfied by
    /// the solution itself and need not propagate it, which on a large model
    /// takes seconds per solution. Options come first, then the sets by id
    /// and the triangles by their nodes, each entry in order.
    fn solution_literals(&self, assignment: &[usize]) -> Vec<Literal<Variable>> {
        let instance = self.encoding.instance;
        let takes = |node: NodeId, option: usize| assignment[node.index()] == option;
        let valued = |variable: Variable, is_true: bool| Literal {
            variable,
            negated: !is_true,
        };
        let mut literals = Vec::new();
        for node in (0..instance.node_count()).map(NodeId::new) {
            let options = 0..instance.domain_size(node);
            literals.extend(options.map(|option| valued(Variable::Node { node, option }, takes(node, option))));
        }
        for set in self.sets.ids() {
            let entries = self.sets.get(self.encoding, set);
            if self.introduced.is_missing(set, &entries) {
                continue;
            }
            for row in 0..entries.rows {
                for col in 0..entries.cols {
                    if let Some(variable) = entries.entry(row, col) {
                        let is_true = takes(entries.first, row) && takes(entries.second, col);
                        literals.push(valued(variable, is_true));
                    }
                }
            }
        }
        for triangle in self.triangles.values() {
            let [i, j, k] = triangle.roles.nodes;
            literals.extend(triangle.triples().map(|[a, b, c]| {
                let is_true = takes(i, a) && takes(j, b) && takes(k, c);
                valued(triangle.literal([a, b, c]), is_true)
            }));
        }
        literals
    }

    /// Returns a node whose every option is removed, if there is one.
    fn wiped_out_node(&self) -> Option<NodeId> {
        (0..self.encoding.instance.node_count())
            .map(NodeId::new)
            .find(|&node| self.deaths.is_wiped_out(node))
    }

    fn end_root(&mut self, outcome: RootOutcome) -> Result<(), ProofError> {
        let Phase::Root { constant } = std::mem::replace(&mut self.phase, Phase::Ended) else {
            unreachable!("the root propagates once")
        };
        match outcome {
            RootOutcome::Stable => {
                let root_bound = self.derive_root_bound()?;
                // The residuals are the root's only now: search moves them.
                let hint = self.divide_by_scale(root_bound)?;
                let scale = i128::from(self.scale.get());
                let unscaled = constant / scale + i128::from(constant % scale > 0);
                self.end = RootEnd::Bound {
                    lower: checked::add(self.offset, unscaled)?,
                    hint,
                };
                self.phase = Phase::Search;
            }
            RootOutcome::Failed => {
                if let Some(hint) = self.refute_root_by_slot(constant)? {
                    self.end = RootEnd::Contradiction { hint };
                    return Ok(());
                }
                // Every literal of a wiped-out node is false by its unit, and
                // a failure on the bound leaves C with no room.
                if let Some(solution) = self.solution {
                    require_order::<C>("a failed root is wiped out or reached the top", || {
                        let top = exact::scale_cutoff(checked::sub(solution.cost, self.offset)?, self.scale);
                        Ok(constant >= top || self.wiped_out_node().is_some())
                    })?;
                    self.derive_bound_step(solution)?;
                }
                let hint = self.proof.rup(iter::empty::<(i128, Literal<Variable>)>(), 1)?;
                self.end = RootEnd::Contradiction { hint };
            }
        }
        Ok(())
    }

    /// Refutes the failed root, whose c₀ is `constant`, by its clique slot's
    /// last evaluation, unless its c₀ reached the top or it wiped out a node,
    /// and returns the empty clause, or `None` without such a failure.
    fn refute_root_by_slot(&mut self, constant: i128) -> Result<Option<ConstraintId>, ProofError> {
        let top = self
            .solution
            .map(|solution| {
                checked::sub(solution.cost, self.offset).map(|upper| exact::scale_cutoff(upper, self.scale))
            })
            .transpose()?;
        if top.is_some_and(|top| constant >= top) || self.wiped_out_node().is_some() {
            return Ok(None);
        }
        let Some(record) = self.node.as_mut().and_then(|root| root.slot.take()) else {
            return Ok(None);
        };
        let derived = self.derive_current()?;
        let (hints, step) = self.slot_refutation(&record, derived, constant)?;
        let hint = self
            .proof
            .rup_hinted(iter::empty::<(i128, Literal<Variable>)>(), 1, hints)?;
        self.proof.delete(step)?;
        Ok(Some(hint))
    }

    /// Derives the root's D with the moves since, which proves objective ≥
    /// offset + c₀ at the root: it is clean and the root assigns nothing, so
    /// no residual is negative, and its multipliers in total are the root's
    /// Δ-certificate. The root shares it with the conclusion of a stopped
    /// search, so it never deletes it.
    fn derive_root_bound(&mut self) -> Result<ConstraintId, ProofError> {
        let derived = self.derive_current()?;
        self.node.as_mut().expect("the root propagates").share_derived();
        Ok(derived)
    }

    /// Derives objective ≥ offset + ⌈c₀/K⌉ from the root's D, `root_bound`,
    /// which bounds K times the objective by K·offset + c₀, or returns
    /// `root_bound` when K is 1.
    ///
    /// A literal's coefficient in D is K times its objective coefficient
    /// less its residual r, so adding its axiom r mod K times leaves a
    /// multiple of K, and dividing by K rounds only the degree up. The root
    /// assigns nothing and D is clean, so no residual is negative, and every
    /// coefficient after the division is at most the objective's.
    fn divide_by_scale(&mut self, root_bound: ConstraintId) -> Result<ConstraintId, ProofError> {
        if self.scale == NonZeroU32::MIN {
            return Ok(root_bound);
        }
        let scale = i128::from(self.scale.get());
        let encoding = self.encoding;
        let options = self
            .residuals
            .options()?
            .into_iter()
            .map(|(node, option, residual)| (Variable::Node { node, option }, residual));
        let entries = self
            .residuals
            .entries()?
            .into_iter()
            .map(|(set, (row, col), residual)| {
                let variable = self
                    .sets
                    .get(encoding, set)
                    .entry(row, col)
                    .expect("an entry with a residual has a literal");
                (variable, residual)
            });
        let axioms = options.chain(entries).filter_map(|(variable, residual)| {
            let multiplier = residual.rem_euclid(scale).unsigned_abs();
            (multiplier > 0).then(|| Pol::axiom(Literal::positive(variable)).times(multiplier))
        });
        // VeriPB adds each term to the sum so far, so the dense D goes last.
        let sum = axioms
            .reduce(Pol::plus)
            .map_or_else(|| Pol::from(root_bound), |axioms| axioms.plus(root_bound));
        Ok(self.proof.pol(&sum.divided_by(u128::from(self.scale.get())))?)
    }

    fn finish<V>(mut self, outcome: &Outcome<C, Assignment, V>) -> Result<W, ProofError> {
        if let Some(error) = self.error {
            return Err(error);
        }
        if self.frontier.is_some() && matches!(self.phase, Phase::Search) {
            self.conclude_frontier(outcome)?;
        }
        let upper = self
            .solution
            .map_or(Bound::Infinity, |solution| Bound::Value(solution.cost));
        let (lower, hint) = match self.end {
            // The search stopped before the root had propagated, perhaps
            // after some moves, which D₀ leaves out.
            RootEnd::Pending => (Bound::Value(self.offset), self.normalisation),
            RootEnd::Bound { lower, hint } => (Bound::Value(lower), hint),
            RootEnd::Contradiction { hint } => (upper, hint),
        };
        Ok(self.proof.finish(Conclusion::Bounds { lower, hint, upper })?)
    }
}

/// Writes D₀, objective minus the normalised costs ≥ offset, and returns its
/// id.
///
/// Each node with a negative shift s adds |s| times its `at_most`
/// exactly-one, which gives s·Σx ≥ s. Each tuple pair with a negative shift
/// s adds |s| times every row's `at_most` marginal and its first node's
/// `at_most` exactly-one, which cancels the `x` terms and gives s·Σy ≥ s.
/// The objective's constant holds each clause pair's common cost, so a
/// clause pair whose common cost exceeds its shift by e is introduced here
/// and adds −e·Σy ≥ −e the same way. Without any such term there is nothing
/// to add, and `rup >= 0` stands for D₀.
fn write_normalisation<C: LoggedCost>(
    proof: &mut ProofWriter<impl Write>,
    encoding: &Encoding<'_, C>,
    node_shifts: &[i128],
    sets: &LiteralSets,
    introduced: &mut Introduced,
) -> Result<ConstraintId, ProofError> {
    let layout = &encoding.layout;
    let mut terms = Vec::new();
    let mut degree: i128 = 0;
    for (index, &shift) in node_shifts.iter().enumerate() {
        degree = checked::add(degree, shift)?;
        if shift < 0 {
            terms.push((layout.exactly_one(NodeId::new(index)).at_most, shift.unsigned_abs()));
        }
    }
    for (index, pair) in encoding.pairs.iter().enumerate() {
        // The amount that the pair's −Σy ≥ −1 is multiplied by.
        let multiplier = match encoding.excess(pair) {
            None => checked::neg(encoding.scalar(pair.shift()))?,
            Some(excess) if excess > 0 => {
                introduced.introduce(proof, encoding, index, &sets.get(encoding, index))?;
                excess
            }
            Some(_) => 0,
        };
        degree = checked::sub(degree, multiplier)?;
        if multiplier > 0 {
            let multiplier = multiplier.unsigned_abs();
            let rows =
                (0..pair.rows()).map(|option| (introduced.marginal(layout, index, 0, option).at_most, multiplier));
            terms.extend(rows);
            terms.push((layout.exactly_one(pair.first).at_most, multiplier));
        }
    }
    debug_assert_eq!(
        degree + encoding.objective_constant(),
        encoding.scalar(encoding.instance.offset()),
        "D₀ and the objective's constant sum to the offset"
    );
    if terms.is_empty() {
        return Ok(proof.rup(iter::empty::<(i128, Literal<Variable>)>(), 0)?);
    }
    Ok(proof.pol(&Pol::sum(terms))?)
}

/// Which constraint one term of a D multiplies: an exactly-one or a marginal,
/// for a cost move, a cancellation or RII, or another constraint, for a
/// cancellation or RII.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Multiplied {
    /// The node's exactly-one, by the amount moved into c₀.
    ExactlyOne { node: usize },
    /// The marginal of `option` at `side` of the literal set `set`, by its
    /// Δ.
    Marginal { set: usize, side: usize, option: usize },
    /// The constraint `id`, by a positive amount: a removal's clause or unit
    /// by the deficit it cancels, or a triangle fact of RII.
    Constraint { id: ConstraintId },
}

/// The net multiplier of each constraint over the moves since the
/// propagating node's last take. A deterministic order keeps the proof the
/// same from run to run.
#[derive(Debug, Default)]
struct Moves(BTreeMap<Multiplied, i128>);

impl Moves {
    fn add(&mut self, multiplied: Multiplied, amount: i128) -> Result<(), ProofError> {
        if amount != 0 {
            let net = self.0.entry(multiplied).or_default();
            *net = checked::add(*net, amount)?;
        }
        Ok(())
    }

    /// Returns the constraints that a move multiplied since the last take.
    fn touched(&self) -> impl Iterator<Item = Multiplied> + '_ {
        self.0.keys().copied()
    }

    /// Returns the constraints and multipliers of the moves, and forgets
    /// them. A rising Δ multiplies a marginal's `at_least` constraint,
    /// Σy − x ≥ 0, and a falling one its `at_most` constraint.
    fn take(&mut self, layout: &Layout, introduced: &Introduced) -> Vec<(ConstraintId, u128)> {
        std::mem::take(&mut self.0)
            .into_iter()
            .filter(|&(_, amount)| amount != 0)
            .map(|(multiplied, amount)| {
                let equality: Equality = match multiplied {
                    Multiplied::ExactlyOne { node } => layout.exactly_one(NodeId::new(node)),
                    Multiplied::Marginal { set, side, option } => introduced.marginal(layout, set, side, option),
                    Multiplied::Constraint { id } => {
                        debug_assert!(amount > 0, "a constraint is added, never subtracted");
                        return (id, amount.unsigned_abs());
                    }
                };
                let constraint = if amount > 0 {
                    equality.at_least
                } else {
                    equality.at_most
                };
                (constraint, amount.unsigned_abs())
            })
            .collect()
    }

    fn clear(&mut self) {
        self.0.clear();
    }
}

/// Rests a step on the order fact that `holds` computes, `fact`: under
/// [`LoggedCost::CHECKS_ORDER`] it is checked, and a fact that fails stops
/// the log with [`ProofError::FoldReach`] before the step is written (see
/// [Lexicographic costs](super#lexicographic-costs)). A widened cost keeps
/// the kernel's order, so otherwise the fact is a debug assertion, and
/// `holds` runs only in debug builds.
fn require_order<C: LoggedCost>(
    fact: &str,
    holds: impl FnOnce() -> Result<bool, ProofError>,
) -> Result<(), ProofError> {
    if C::CHECKS_ORDER {
        return if holds()? { Ok(()) } else { Err(ProofError::FoldReach) };
    }
    if cfg!(debug_assertions) {
        assert!(holds()?, "{fact}");
    }
    Ok(())
}

/// Returns the error for a step whose order fact, `fact`, fails: under
/// [`LoggedCost::CHECKS_ORDER`] the fold did not keep the kernel's order, so
/// the log stops with [`ProofError::FoldReach`].
///
/// # Panics
///
/// Panics otherwise: a widened cost keeps the kernel's order, so the fact
/// failing is a bug.
fn order_failure<C: LoggedCost>(fact: std::fmt::Arguments<'_>) -> ProofError {
    assert!(C::CHECKS_ORDER, "{fact}");
    ProofError::FoldReach
}

/// Checked arithmetic on the numbers of proof steps.
///
/// The encoding's own numbers lie within the cost type's range, but the
/// numbers a step derives from them, such as a residual times the scale or a
/// bound summed over every objective term, need not fit even in `i128`. Each
/// such operation goes through these helpers, so a step that would leave the
/// range is [`ProofError::CoefficientRange`] and is never written.
mod checked {
    use super::ProofError;

    pub(super) fn add(a: i128, b: i128) -> Result<i128, ProofError> {
        a.checked_add(b).ok_or(ProofError::CoefficientRange)
    }

    pub(super) fn sub(a: i128, b: i128) -> Result<i128, ProofError> {
        a.checked_sub(b).ok_or(ProofError::CoefficientRange)
    }

    pub(super) fn mul(a: i128, b: i128) -> Result<i128, ProofError> {
        a.checked_mul(b).ok_or(ProofError::CoefficientRange)
    }

    pub(super) fn neg(a: i128) -> Result<i128, ProofError> {
        a.checked_neg().ok_or(ProofError::CoefficientRange)
    }

    pub(super) fn sum(terms: impl IntoIterator<Item = i128>) -> Result<i128, ProofError> {
        terms.into_iter().try_fold(0, add)
    }

    /// Adds two factors of a `pol` step.
    pub(super) fn add_factors(a: u128, b: u128) -> Result<u128, ProofError> {
        a.checked_add(b).ok_or(ProofError::CoefficientRange)
    }
}
