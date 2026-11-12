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
//!   the root, and takes in the node's moves since by one `pol` before each
//!   bound step and when the node opens. Its multipliers are the whole Δ, so
//!   it holds everywhere; only which literals are false depends on the path.
//! - **S**, the last logged solution's objective ≤ cost − 1.
//! - **C = D + S**, which reads −Σ r·l ≥ c₀ + 1 − top over the residuals r,
//!   objective minus D, kept while D and S stay the same.
//!
//! Each D is clean: no variable that the node's decisions P leave unassigned
//! has a negative residual. Only a removed option, or a `y` of one, can go
//! negative, so the `pol` of each D also takes in cancellations, multiples of
//! the marginals, exactly-ones and removal clauses that set it false, which
//! [`residuals`] tracks. Then C alone conflicts when c₀ reaches the top, and
//! sets false every live option that c₀ plus its residual prices at the top.
//! The root's D proves the root bound. Each step is a RUP whose hints name
//! the constraints that propagate it, so VeriPB propagates over few:
//!
//! - a removal by the bound, ¬P ∨ ¬x with C as its hint, a unit at the root;
//! - a removal by an ∞ support, ¬P ∨ ¬x, a unit at the root, from the
//!   option's `at_least` marginal and, for each partner, its `at_most`
//!   marginal and why the partner is false, or, in a clause pair, from the
//!   clause of each forbidden partner, why each other partner is false and
//!   the partner node's `at_least` exactly-one;
//! - a node that fails, ¬P, from C when c₀ reached the top, or from the
//!   wiped-out node's `at_least` exactly-one and why each of its options is
//!   false;
//! - a node that completes to a leaf, ¬P after C, unhinted, since the leaf's
//!   fixed literals reach the top through their marginals;
//! - an open node whose branches are all closed, ¬P, from its children's
//!   clauses and the exactly-one of the node it branched on, or, if it pruned
//!   a branch by the bound, unhinted after its C.
//!
//! A clause pair's marginals are not in the model. [`introduction`] derives
//! them for the rest of the proof: before D₀ if D₀ subtracts the pair's
//! excess over its shift, and otherwise at the first move on the pair, so
//! every move and cancellation finds them.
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
//! pops a frame. Which node a strategy branches on and in which order its
//! values come is not logged: the clauses hold whatever the order.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{self, Write};
use std::iter;

use campion_core::Cost;
use campion_proof::{Bound, Conclusion, ConstraintId, Literal, Pol, ProofWriter};

use super::encoding::{Encoding, Equality, Layout, shift};
use super::{ProofError, Unsupported, Variable};
use crate::model::{Assignment, NodeId};
use crate::search::Decision;
use crate::search::events::{RootOutcome, SearchEvent, SearchObserver};
use crate::working::{
    CostMove, EdgeEvidence, EliminationRule, Event, EventKind, Explanation, GraphEdge, Observer, Side, Support,
};
use introduction::Introduced;
use residuals::{Death, Deaths, Residuals, Trail};
use search::{Frame, Held, Scope, refutation};

mod introduction;
mod residuals;
mod search;

/// The proof log of one solve, shared by reference between the search graph's
/// kernel, as its [`Observer`], and the search, as its [`SearchObserver`].
///
/// The first error it meets, a write that failed or a step without a proof,
/// stops the log and asks the search to stop; [`finish`](Self::finish)
/// returns it.
pub(crate) struct ProofLog<'a, W: Write> {
    state: RefCell<State<'a, W>>,
}

impl<'a, W: Write> ProofLog<'a, W> {
    /// Writes the proof's header and its first step, which normalises the
    /// objective, to `out`.
    pub(crate) fn start(encoding: &'a Encoding<'a>, out: W) -> io::Result<Self> {
        Ok(Self {
            state: RefCell::new(State::start(encoding, out)?),
        })
    }

    /// Logs the warm start as a solution. The incumbent takes it without an
    /// event, so the solve logs it before the search starts.
    pub(crate) fn log_warm_start(&self, warm_start: &Assignment, cost: i64) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.log_solution(cost, warm_start).map_err(ProofError::Io));
    }

    /// Writes the conclusion and returns the proof's writer, or the first
    /// error the log met.
    pub(crate) fn finish(self) -> Result<W, ProofError> {
        self.state.into_inner().finish()
    }
}

impl<W: Write> Observer<i64> for &ProofLog<'_, W> {
    fn observe(&mut self, event: Event<'_, i64>) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.observe_kernel(event));
    }
}

impl<W: Write> SearchObserver<i64> for &ProofLog<'_, W> {
    fn observe(&mut self, event: SearchEvent<'_, i64>) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.observe_search(event).map_err(ProofError::Io));
    }

    fn observe_root(&mut self, outcome: RootOutcome) {
        let mut state = self.state.borrow_mut();
        state.attempt(|state| state.end_root(outcome).map_err(ProofError::Io));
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

struct State<'a, W: Write> {
    encoding: &'a Encoding<'a>,
    proof: ProofWriter<W>,
    offset: i128,
    /// D₀, objective minus the normalised costs ≥ offset, which every other
    /// step builds on and the log never deletes.
    normalisation: ConstraintId,
    /// The clause pairs whose marginals the proof introduced.
    introduced: Introduced,
    solution: Option<LoggedSolution>,
    /// The moves since the propagating node's D was derived.
    moves: Moves,
    /// The residuals of the propagating node's D with its pending moves.
    residuals: Residuals,
    /// Why each removed option is false under the propagating node's path.
    deaths: Deaths,
    /// The undo journal of `residuals` and `deaths`.
    trail: Trail,
    phase: Phase,
    /// The search node that propagates: the root until it opens, then each
    /// node from its branch until it opens or ends.
    node: Option<Scope>,
    /// The open search nodes, the root first.
    frames: Vec<Frame>,
    /// The decisions P of the propagating node.
    path: Vec<Decision>,
    end: RootEnd,
    error: Option<ProofError>,
}

const PROPAGATING: &str = "kernel events and node ends come while a search node propagates";

impl<'a, W: Write> State<'a, W> {
    fn start(encoding: &'a Encoding<'a>, out: W) -> io::Result<Self> {
        let instance = encoding.instance;
        let mut proof = ProofWriter::new(out, encoding.layout.constraint_count())?;
        let node_shifts: Vec<i128> = instance
            .nodes()
            .iter()
            .map(|node| i128::from(shift(instance.vector(node.original_costs()))))
            .collect();
        let mut introduced = Introduced::new(encoding);
        let normalisation = write_normalisation(&mut proof, encoding, &node_shifts, &mut introduced)?;
        let mut trail = Trail::default();
        let mut deaths = Deaths::new(encoding);
        for (node, option, unit) in encoding.layout.forbidden_units() {
            deaths.record(node, option, Death::Clause(unit), &mut trail);
        }
        Ok(Self {
            encoding,
            proof,
            offset: i128::from(instance.offset()),
            normalisation,
            introduced,
            solution: None,
            moves: Moves::default(),
            residuals: Residuals::new(encoding, &node_shifts),
            deaths,
            trail,
            phase: Phase::Root { constant: 0 },
            node: Some(Scope::new(Held::shared(normalisation))),
            frames: Vec::new(),
            path: Vec::new(),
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

    fn observe_kernel(&mut self, event: Event<'_, i64>) -> Result<(), ProofError> {
        match event.kind {
            EventKind::CostMoved(cost_move) => {
                let (multiplied, amount) = Multiplied::of(cost_move);
                if let (Phase::Root { constant }, Multiplied::ExactlyOne { .. }) = (&mut self.phase, multiplied) {
                    *constant += amount;
                }
                if let Multiplied::Marginal { pair, .. } = multiplied
                    && self.introduced.is_missing(self.encoding, pair)
                {
                    self.introduced.introduce(&mut self.proof, self.encoding, pair)?;
                }
                self.moves.add(multiplied, amount);
                self.residuals.record(multiplied, amount, &mut self.trail);
            }
            EventKind::OptionRemoved {
                node,
                option,
                explanation,
                constant,
                unary,
                ..
            } => {
                if let Phase::Root { constant: root } = self.phase {
                    debug_assert_eq!(i128::from(constant), root, "the log follows c₀");
                }
                self.log_removal(node, option, &explanation, constant.plus(unary))?;
            }
            EventKind::NodeEliminated { elimination, .. } => match elimination.rule {
                EliminationRule::DegreeZero | EliminationRule::DegreeOne { .. } => {}
                EliminationRule::DegreeTwo { .. } => return Err(ProofError::Unsupported(Unsupported::Rii)),
                EliminationRule::Merge { .. } => return Err(ProofError::Unsupported(Unsupported::Rm)),
                EliminationRule::LateDecision { .. } | EliminationRule::EarlyDecision { .. } => {
                    unreachable!("exact search runs no RN step")
                }
            },
            // Only RII and RM create edges, and the elimination that each
            // creation belongs to follows it before any move, so the log
            // refuses it there.
            EventKind::EdgeCreated { .. } | EventKind::EdgeDisconnected { .. } | EventKind::HistoryDropped { .. } => {}
        }
        Ok(())
    }

    /// Records the removal of `option` of `node`, whose c₀ plus
    /// reparametrised unary cost was `bound` then, with the step that a later
    /// hint or cancellation needs: the clause ¬P ∨ ¬x for a removal by the
    /// bound, with C as its hint, or by an ∞ support, and a unit for an
    /// assumption. A decision's removal needs none.
    fn log_removal(
        &mut self,
        node: NodeId,
        option: usize,
        explanation: &Explanation<'_, i64>,
        bound: i64,
    ) -> io::Result<()> {
        // The model's unit removes a forbidden option, for whatever reason
        // the kernel removes it.
        if self.deaths.get(node, option).is_some() {
            return Ok(());
        }
        let death = match explanation {
            Explanation::Bound { top } => {
                debug_assert!(bound >= *top, "the bound reached the top");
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
        let removal = Literal::negative(Variable::Node { node, option });
        // An assigned option's ¬x is in ¬P already.
        let is_assigned = self.path.contains(&Decision::Assign { node, option });
        let extra = (!is_assigned).then_some((1, removal));
        let clause = self.proof.rup_hinted(refutation(&self.path).chain(extra), 1, hints)?;
        // The root's units stay for the whole proof.
        if !matches!(self.phase, Phase::Root { .. }) {
            self.node.as_mut().expect(PROPAGATING).clauses.push(clause);
        }
        Ok(clause)
    }

    /// Returns the hints that refute `option` of `node` when it has no
    /// support in `support`'s pair: for a tuple pair, its row's or column's
    /// `at_least` marginal, which needs a true `y`, and for each partner at
    /// finite cost with it the partner's `at_most` marginal and the reason
    /// why the partner is false; for a clause pair, the clause of each
    /// forbidden partner, the reason of each other partner, and the
    /// partner node's `at_least` exactly-one. A clause pair's hints need no
    /// `y`, so they serve whether the proof introduced it or not.
    fn support_hints(&self, node: NodeId, option: usize, support: &Support<'_, i64>) -> Vec<ConstraintId> {
        let EdgeEvidence::Setup(edge) = support.edge else {
            unreachable!("only RII and RM create edges, and the log refuses both")
        };
        let index = edge.index();
        let pair = &self.encoding.pairs[index];
        if pair.is_clause_pair() {
            return self.clause_support_hints(node, option, index);
        }
        let layout = &self.encoding.layout;
        let (own, partners): (Equality, Vec<usize>) = if node == pair.first {
            let partners = (0..pair.cols()).filter(|&col| pair.finite_entry(option, col).is_some());
            (layout.row(index, option), partners.collect())
        } else {
            let partners = (0..pair.rows()).filter(|&row| pair.finite_entry(row, option).is_some());
            (layout.column(index, option), partners.collect())
        };
        let mut hints = vec![own.at_least];
        for partner in partners {
            let (marginal, partner_node) = if node == pair.first {
                (layout.column(index, partner), pair.second)
            } else {
                (layout.row(index, partner), pair.first)
            };
            let death = self
                .deaths
                .get(partner_node, partner)
                .expect("an option loses its support only once its finite partners are removed");
            hints.push(marginal.at_most);
            hints.extend(death.reason(layout));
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
    fn solution_at(&self, top: i64) -> LoggedSolution {
        let solution = self
            .solution
            .expect("only a logged solution gives the upper bound that prunes");
        debug_assert_eq!(
            i128::from(top),
            solution.cost - self.offset,
            "the top is the last solution's cost, normalised"
        );
        solution
    }

    /// Takes the moves since the propagating node's D into a new D, and
    /// derives its C under `solution`, whose id it returns.
    fn derive_bound_step(&mut self, solution: LoggedSolution) -> io::Result<ConstraintId> {
        let terms = self.take_moves();
        let node = self.node.as_mut().expect(PROPAGATING);
        node.take_moves(&mut self.proof, terms)?;
        node.derive_bound_step(&mut self.proof, solution)
    }

    /// Returns the constraints and multipliers that take the moves since the
    /// propagating node's D, and the cancellations that keep it clean, into
    /// a new D, and forgets the moves.
    fn take_moves(&mut self) -> Vec<(ConstraintId, u128)> {
        let cancellations = self
            .residuals
            .cancellations(self.moves.touched(), &self.deaths, &mut self.trail);
        for (multiplied, amount) in cancellations {
            self.moves.add(multiplied, amount);
        }
        self.moves.take(&self.encoding.layout, &self.introduced)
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
    /// equal-cost replacement, which `soli` would refuse. The previous
    /// solution and every C that rests on it are deleted.
    fn log_solution(&mut self, cost: i64, assignment: &[usize]) -> io::Result<()> {
        let cost = i128::from(cost);
        if self.solution.is_some_and(|solution| cost >= solution.cost) {
            return Ok(());
        }
        let literals = assignment.iter().enumerate().map(|(node, &option)| {
            Literal::positive(Variable::Node {
                node: NodeId::new(node),
                option,
            })
        });
        let id = self.proof.log_improving_solution(literals, cost)?;
        let previous = self.solution.replace(LoggedSolution { cost, id });
        let scopes = self
            .node
            .iter_mut()
            .chain(self.frames.iter_mut().map(|frame| &mut frame.scope));
        let stale: Vec<ConstraintId> = scopes.filter_map(Scope::forget_bound_step).collect();
        self.proof
            .delete(previous.map(|solution| solution.id).into_iter().chain(stale))
    }

    fn end_root(&mut self, outcome: RootOutcome) -> io::Result<()> {
        let Phase::Root { constant } = std::mem::replace(&mut self.phase, Phase::Ended) else {
            unreachable!("the root propagates once")
        };
        match outcome {
            RootOutcome::Stable => {
                let hint = self.derive_root_bound()?;
                self.end = RootEnd::Bound {
                    lower: self.offset + constant,
                    hint,
                };
                self.phase = Phase::Search;
            }
            RootOutcome::Failed => {
                // Every literal of a wiped-out node is false by its unit, and
                // a failure on the bound leaves C with no room.
                if let Some(solution) = self.solution {
                    self.derive_bound_step(solution)?;
                }
                let hint = self.proof.rup(iter::empty::<(i128, Literal<Variable>)>(), 1)?;
                self.end = RootEnd::Contradiction { hint };
            }
        }
        Ok(())
    }

    /// Derives the root's D with the moves since, which proves objective ≥
    /// offset + c₀ at the root: it is clean and the root assigns nothing, so
    /// no residual is negative, and its multipliers in total are the root's
    /// Δ-certificate. The root shares it with the conclusion of a stopped
    /// search, so it never deletes it.
    fn derive_root_bound(&mut self) -> io::Result<ConstraintId> {
        let terms = self.take_moves();
        let root = self.node.as_mut().expect("the root propagates");
        root.take_moves(&mut self.proof, terms)?;
        root.derived.is_owned = false;
        Ok(root.derived.id)
    }

    fn finish(self) -> Result<W, ProofError> {
        if let Some(error) = self.error {
            return Err(error);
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
/// id (D3).
///
/// Each node with a negative shift s adds |s| times its `at_most`
/// exactly-one, which gives s·Σx ≥ s. Each tuple pair with a negative shift
/// s adds |s| times every row's `at_most` marginal and its first node's
/// `at_most` exactly-one, which cancels the `x` terms and gives s·Σy ≥ s.
/// The objective's constant holds each clause pair's common cost, so a
/// clause pair whose common cost exceeds its shift by e is introduced here
/// and adds −e·Σy ≥ −e the same way. Without any such term there is nothing
/// to add, and `rup >= 0` stands for D₀.
fn write_normalisation(
    proof: &mut ProofWriter<impl Write>,
    encoding: &Encoding<'_>,
    node_shifts: &[i128],
    introduced: &mut Introduced,
) -> io::Result<ConstraintId> {
    let layout = &encoding.layout;
    let mut terms = Vec::new();
    let mut degree: i128 = 0;
    for (index, &shift) in node_shifts.iter().enumerate() {
        degree += shift;
        if shift < 0 {
            terms.push((layout.exactly_one(NodeId::new(index)).at_most, shift.unsigned_abs()));
        }
    }
    for (index, pair) in encoding.pairs.iter().enumerate() {
        // The amount that the pair's −Σy ≥ −1 is multiplied by.
        let multiplier = match pair.excess() {
            None => -i128::from(pair.shift()),
            Some(excess) if excess > 0 => {
                introduced.introduce(proof, encoding, index)?;
                excess
            }
            Some(_) => 0,
        };
        degree -= multiplier;
        if multiplier > 0 {
            let multiplier = multiplier.unsigned_abs();
            let rows =
                (0..pair.rows()).map(|option| (introduced.marginal(layout, index, 0, option).at_most, multiplier));
            terms.extend(rows);
            terms.push((layout.exactly_one(pair.first).at_most, multiplier));
        }
    }
    debug_assert_eq!(
        degree + i128::from(encoding.objective_constant()),
        i128::from(encoding.instance.offset()),
        "D₀ and the objective's constant sum to the offset"
    );
    if terms.is_empty() {
        return proof.rup(iter::empty::<(i128, Literal<Variable>)>(), 0);
    }
    proof.pol(&Pol::sum(terms))
}

/// Which constraint one term of a D multiplies: an exactly-one or a marginal,
/// for a cost move or a cancellation, or a removal's clause or unit, for a
/// cancellation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Multiplied {
    /// The node's exactly-one, by the amount moved into c₀.
    ExactlyOne { node: usize },
    /// The marginal of `option` at `side` of `pair`, by its Δ.
    Marginal { pair: usize, side: usize, option: usize },
    /// The clause or unit `id`, ¬P ∨ ¬x, by the deficit of x it cancels.
    Reason { id: ConstraintId },
}

impl Multiplied {
    /// Returns the constraint that `cost_move` multiplies and by how much:
    /// the amount moved into c₀, or the change of a Δ. The kernel numbers
    /// its setup edges by node pair in the encoding's order, so an edge's
    /// index is its pair's.
    fn of(cost_move: CostMove<i64>) -> (Self, i128) {
        let marginal = |edge: GraphEdge, side, option| {
            let side = match side {
                Side::First => 0,
                Side::Second => 1,
            };
            Self::Marginal {
                pair: edge.index(),
                side,
                option,
            }
        };
        match cost_move {
            CostMove::UnaryProjected { node, amount } => (Self::ExactlyOne { node: node.index() }, i128::from(amount)),
            CostMove::EdgeProjected {
                edge,
                side,
                option,
                amount,
            } => (marginal(edge, side, option), i128::from(amount)),
            CostMove::EdgeExtended {
                edge,
                side,
                option,
                amount,
            } => (marginal(edge, side, option), -i128::from(amount)),
        }
    }
}

/// The net multiplier of each constraint over the moves since the
/// propagating node's D was derived. A deterministic order keeps the proof
/// the same from run to run.
#[derive(Debug, Default)]
struct Moves(BTreeMap<Multiplied, i128>);

impl Moves {
    fn add(&mut self, multiplied: Multiplied, amount: i128) {
        if amount != 0 {
            *self.0.entry(multiplied).or_default() += amount;
        }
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
                    Multiplied::Marginal { pair, side, option } => introduced.marginal(layout, pair, side, option),
                    Multiplied::Reason { id } => {
                        debug_assert!(amount > 0, "a cancellation adds a reason");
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Instance;
    use crate::reduction::{determining_edge, eliminate_degree_two, merge_into_neighbour};
    use crate::working::{WorkerId, WorkingGraph};

    const INF: i64 = i64::MAX;

    /// Builds an instance from node cost vectors and edges (first, second,
    /// row-major costs).
    fn build(nodes: &[Vec<i64>], edges: &[(usize, usize, Vec<i64>)]) -> Instance<i64> {
        let mut builder = Instance::builder();
        let ids: Vec<NodeId> = nodes
            .iter()
            .map(|costs| builder.add_node(costs.clone()).unwrap())
            .collect();
        for (first, second, costs) in edges {
            let rows = nodes[*first].len();
            let cols = nodes[*second].len();
            let matrix = builder.add_matrix(rows, cols, costs.clone()).unwrap();
            builder.add_edge(ids[*first], ids[*second], matrix).unwrap();
        }
        builder.build().unwrap()
    }

    /// Runs `reduce` on a graph whose kernel events go to a proof log of
    /// `instance`, and returns the log's result.
    fn log_reduction(
        instance: &Instance<i64>,
        reduce: impl FnOnce(&mut WorkingGraph<'_, i64, &ProofLog<'_, Vec<u8>>>),
    ) -> Result<Vec<u8>, ProofError> {
        let encoding = Encoding::new(instance, &[]);
        let log = ProofLog::start(&encoding, Vec::new()).unwrap();
        let mut graph = WorkingGraph::with_observer(instance, WorkerId::default(), &log);
        reduce(&mut graph);
        drop(graph);
        log.finish()
    }

    #[test]
    fn the_log_refuses_rii() {
        let path = build(
            &[vec![0, 1], vec![1, 0], vec![0, 2]],
            &[(0, 1, vec![0, 3, 3, 0]), (1, 2, vec![0, 3, 3, 0])],
        );

        let result = log_reduction(&path, |graph| {
            eliminate_degree_two(graph, NodeId::new(1)).unwrap();
        });

        assert!(
            matches!(result, Err(ProofError::Unsupported(Unsupported::Rii))),
            "{result:?}"
        );
    }

    #[test]
    fn the_log_refuses_rm() {
        // Node 1 determines node 0, as in the reduction tests' clique.
        let clique = build(
            &[vec![1, 0], vec![0, 2], vec![0, 1], vec![2, 0]],
            &[
                (0, 1, vec![0, INF, INF, 0]),
                (0, 2, vec![0, 2, 1, 0]),
                (0, 3, vec![1, 0, 0, 3]),
                (1, 2, vec![0, 1, 1, 0]),
                (2, 3, vec![0, 1, 2, 0]),
            ],
        );

        let result = log_reduction(&clique, |graph| {
            let node = NodeId::new(0);
            let used = determining_edge(graph, node).unwrap();
            merge_into_neighbour(graph, node, used).unwrap();
        });

        assert!(
            matches!(result, Err(ProofError::Unsupported(Unsupported::Rm))),
            "{result:?}"
        );
    }
}
