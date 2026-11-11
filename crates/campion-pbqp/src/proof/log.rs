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
//! - **C = D + S**, which reads −Σ r·l ≥ c₀ + 1 − top over the reparametrised
//!   costs r, kept while D and S stay the same.
//! - **F**, the root's D with the cancellations of every negative
//!   reparametrised cost, all on removed options, which proves the root
//!   bound. It is the D of the root's children.
//!
//! Under the decisions P of a node, unit propagation sets false every option
//! that the node has removed: a decision's by its literal or exactly-one, an
//! ∞ unary's by its model unit, an ∞ support's by the marginals once its
//! partners are false, and a removal by the bound by its logged unit or
//! clause. The `at_most` marginals then set false every `y` of a removed
//! option, and only those can have a negative r. So C conflicts when c₀
//! reaches the top, and sets false every live option that c₀ plus its r
//! prices at the top. Each step is a RUP clause on that ground:
//!
//! - a removal by the bound, ¬P ∨ ¬x after C, a unit at the root;
//! - a node that fails or completes to a leaf, ¬P, after C when c₀ reached
//!   the top or at a leaf, whose fixed literals cost at least the top;
//! - an open node whose branches are all closed, ¬P, from its children's
//!   clauses, its C for the branches pruned by the bound, and exactly-one.
//!
//! The root's own ¬P is the empty clause, which ends the proof. Removals for
//! other reasons need no step below the root, since unit propagation repeats
//! them. Each node's clauses, D and C are deleted once its parent holds its
//! clause, and every C once a new solution makes it stale.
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

use super::encoding::{Encoding, Equality, shift};
use super::{ProofError, Unsupported, Variable};
use crate::model::{Assignment, NodeId};
use crate::search::Decision;
use crate::search::events::{RootOutcome, SearchEvent, SearchObserver};
use crate::working::{CostMove, EliminationRule, Event, EventKind, Explanation, GraphEdge, Observer, Side};
use search::{Frame, Held, Scope, refutation};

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
    /// The root propagates, and the shadow follows its Δ-certificate for F.
    Root(Shadow),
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
    /// The normalisation shift of each node's table.
    node_shifts: Vec<i128>,
    /// D₀, objective minus the normalised costs ≥ offset, which every other
    /// step builds on and the log never deletes.
    normalisation: ConstraintId,
    /// The unit `1 ~x >= 1` of each option removed at the root or forbidden.
    removed: Vec<Vec<Option<ConstraintId>>>,
    solution: Option<LoggedSolution>,
    /// The moves since the propagating node's D was derived.
    moves: Moves,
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
        let normalisation = write_normalisation(&mut proof, encoding, &node_shifts)?;
        let mut removed: Vec<Vec<Option<ConstraintId>>> = (0..instance.node_count())
            .map(|node| vec![None; instance.domain_size(NodeId::new(node))])
            .collect();
        for (node, option, unit) in encoding.layout.forbidden_units() {
            removed[node.index()][option] = Some(unit);
        }
        Ok(Self {
            encoding,
            proof,
            offset: i128::from(instance.offset()),
            node_shifts,
            normalisation,
            removed,
            solution: None,
            moves: Moves::default(),
            phase: Phase::Root(Shadow::new(encoding)),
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
                if let Phase::Root(shadow) = &mut self.phase {
                    shadow.record(cost_move);
                }
                self.moves.record(cost_move);
            }
            EventKind::OptionRemoved {
                node,
                option,
                explanation,
                constant,
                unary,
                ..
            } => {
                if let Phase::Root(shadow) = &self.phase {
                    debug_assert_eq!(i128::from(constant), shadow.constant, "the shadow follows c₀");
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

    /// Logs the removal of `option` of `node`, whose c₀ plus reparametrised
    /// unary cost was `bound` then, if a later step needs it: at the root a
    /// unit for every reason but an ∞ unary cost, which the model has, and
    /// below it the clause ¬P ∨ ¬x for a removal by the bound.
    fn log_removal(
        &mut self,
        node: NodeId,
        option: usize,
        explanation: &Explanation<'_, i64>,
        bound: i64,
    ) -> io::Result<()> {
        let is_root = matches!(self.phase, Phase::Root(_));
        match explanation {
            Explanation::Bound { top } => {
                debug_assert!(bound >= *top, "the bound reached the top");
                let solution = self.solution_at(*top);
                self.derive_bound_step(solution)?;
            }
            // F's cancellations need the unit, which unit propagation from
            // the marginals, or from the assumption and exactly-one, proves.
            Explanation::InfiniteSupport(_) | Explanation::Assumption { .. } if is_root => {}
            // Unit propagation from the model's unit, the marginals, or the
            // decision or assumption and exactly-one repeats the removal in
            // every later step.
            Explanation::InfiniteUnary
            | Explanation::InfiniteSupport(_)
            | Explanation::Assumption { .. }
            | Explanation::Decision { .. } => {
                debug_assert!(
                    !matches!(explanation, Explanation::InfiniteUnary) || self.is_removed(node, option),
                    "the model forbids the option"
                );
                debug_assert!(
                    !(is_root && matches!(explanation, Explanation::Decision { .. })),
                    "search decides nothing before its root has propagated"
                );
                return Ok(());
            }
        }
        let removal = Literal::negative(Variable::Node { node, option });
        // An assigned option's ¬x is in ¬P already.
        let is_assigned = self.path.contains(&Decision::Assign { node, option });
        let extra = (!is_assigned).then_some((1, removal));
        let clause = self.proof.rup(refutation(&self.path).chain(extra), 1)?;
        if is_root {
            self.removed[node.index()][option] = Some(clause);
        } else {
            self.node.as_mut().expect(PROPAGATING).clauses.push(clause);
        }
        Ok(())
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
    /// derives its C under `solution`.
    fn derive_bound_step(&mut self, solution: LoggedSolution) -> io::Result<()> {
        let node = self.node.as_mut().expect(PROPAGATING);
        node.take_moves(&mut self.proof, self.moves.take(self.encoding))?;
        node.derive_bound_step(&mut self.proof, solution)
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
        let Phase::Root(shadow) = std::mem::replace(&mut self.phase, Phase::Ended) else {
            unreachable!("the root propagates once")
        };
        match outcome {
            RootOutcome::Stable => {
                let hint = self.derive_root_bound(&shadow)?;
                self.end = RootEnd::Bound {
                    lower: self.offset + shadow.constant,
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

    /// Derives F, which proves objective ≥ offset + c₀ at the root: its D,
    /// the moves since and the cancellations of every negative reparametrised
    /// cost. Its multipliers in total are the root's Δ-certificate. F becomes
    /// the root's D, which the root shares with the conclusion of a stopped
    /// search, so it never deletes it.
    fn derive_root_bound(&mut self, shadow: &Shadow) -> io::Result<ConstraintId> {
        let mut terms = self.moves.take(self.encoding);
        terms.extend(self.cancellations(shadow));
        let root = self.node.as_mut().expect("the root propagates");
        if terms.is_empty() {
            root.derived.is_owned = false;
            return Ok(root.derived.id);
        }
        let bound = self
            .proof
            .pol(&Pol::sum(iter::once((root.derived.id, 1)).chain(terms)))?;
        let replaced = std::mem::replace(root, Scope::new(Held::shared(bound)));
        self.proof.delete(replaced.into_owned())?;
        Ok(bound)
    }

    /// Returns the multiples of model and unit constraints that make every
    /// reparametrised cost at the root non-negative, so that VeriPB reads the
    /// bound off the objective.
    ///
    /// The kernel keeps every reparametrised cost over live options
    /// non-negative, so only removed options need them. For a removed option,
    /// `k` times its row's or column's `at_most` marginal raises each entry
    /// of the row or column by `k` and lowers the option's own cost by `k`,
    /// and its unit `~x >= 1`, which is `−x >= 0`, raises its own cost. None
    /// changes the degree.
    ///
    /// # Panics
    ///
    /// Panics if a live option or a pair of live options has a negative
    /// reparametrised cost, which would be a solver bug.
    fn cancellations(&self, shadow: &Shadow) -> Vec<(ConstraintId, u128)> {
        let encoding = self.encoding;
        let mut terms = Vec::new();
        let mut option_residuals = self.option_residuals(shadow);
        for (index, pair) in encoding.pairs.iter().enumerate() {
            let mut residuals = PairResiduals::new(encoding, shadow, index);
            for (option, residual) in option_residuals[pair.first.index()].iter_mut().enumerate() {
                if self.is_removed(pair.first, option) {
                    let raise = residuals.raise_row(option);
                    if raise > 0 {
                        terms.push((encoding.layout.row(index, option).at_most, raise.unsigned_abs()));
                        *residual -= raise;
                    }
                }
            }
            for (option, residual) in option_residuals[pair.second.index()].iter_mut().enumerate() {
                if self.is_removed(pair.second, option) {
                    let raise = residuals.raise_column(option);
                    if raise > 0 {
                        terms.push((encoding.layout.column(index, option).at_most, raise.unsigned_abs()));
                        *residual -= raise;
                    }
                }
            }
            assert!(
                residuals.is_non_negative(),
                "the kernel keeps the reparametrised costs of live option pairs non-negative"
            );
        }
        for (node, residuals) in option_residuals.iter().enumerate() {
            for (option, &residual) in residuals.iter().enumerate() {
                if residual < 0 {
                    let unit = self.removed[node][option]
                        .expect("the kernel keeps the reparametrised costs of live options non-negative");
                    terms.push((unit, residual.unsigned_abs()));
                }
            }
        }
        terms
    }

    /// Returns the reparametrised cost of each option's `x` in F before the
    /// cancellations: its objective coefficient minus its coefficient in F,
    /// which is c − s − h + Σ Δ for a finite cost c and −s − h + Σ Δ for a
    /// forbidden option, which the objective leaves out.
    fn option_residuals(&self, shadow: &Shadow) -> Vec<Vec<i128>> {
        let instance = self.encoding.instance;
        let mut residuals: Vec<Vec<i128>> = instance
            .nodes()
            .iter()
            .enumerate()
            .map(|(index, node)| {
                let reduction = self.node_shifts[index] + shadow.projected[index];
                let costs = instance.vector(node.original_costs());
                costs
                    .iter()
                    .map(|&cost| if cost.is_infinite() { 0 } else { i128::from(cost) } - reduction)
                    .collect()
            })
            .collect();
        for (pair, deltas) in self.encoding.pairs.iter().zip(&shadow.deltas) {
            for (node, deltas) in [(pair.first, &deltas[0]), (pair.second, &deltas[1])] {
                for (residual, delta) in residuals[node.index()].iter_mut().zip(deltas) {
                    *residual += delta;
                }
            }
        }
        residuals
    }

    fn is_removed(&self, node: NodeId, option: usize) -> bool {
        self.removed[node.index()][option].is_some()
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
/// exactly-one, which gives s·Σx ≥ s. Each pair with a negative shift s adds
/// |s| times every row's `at_most` marginal and its first node's `at_most`
/// exactly-one, which cancels the `x` terms and gives s·Σy ≥ s. Without a
/// negative shift there is nothing to add, and `rup >= 0` stands for D₀.
fn write_normalisation(
    proof: &mut ProofWriter<impl Write>,
    encoding: &Encoding<'_>,
    node_shifts: &[i128],
) -> io::Result<ConstraintId> {
    let layout = &encoding.layout;
    let mut terms = Vec::new();
    for (index, &shift) in node_shifts.iter().enumerate() {
        if shift < 0 {
            terms.push((layout.exactly_one(NodeId::new(index)).at_most, shift.unsigned_abs()));
        }
    }
    let mut pair_shifts = 0;
    for (index, pair) in encoding.pairs.iter().enumerate() {
        let shift = i128::from(pair.shift());
        pair_shifts += shift;
        if shift < 0 {
            let multiplier = shift.unsigned_abs();
            terms.extend((0..pair.rows()).map(|option| (layout.row(index, option).at_most, multiplier)));
            terms.push((layout.exactly_one(pair.first).at_most, multiplier));
        }
    }
    debug_assert_eq!(
        node_shifts.iter().sum::<i128>() + pair_shifts,
        i128::from(encoding.instance.offset()),
        "the shifts sum to the offset"
    );
    if terms.is_empty() {
        return proof.rup(iter::empty::<(i128, Literal<Variable>)>(), 0);
    }
    proof.pol(&Pol::sum(terms))
}

/// Which constraint one cost move multiplies: an exactly-one or a marginal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Multiplied {
    /// The node's exactly-one, by the amount moved into c₀.
    ExactlyOne { node: usize },
    /// The marginal of `option` at `side` of `pair`, by its Δ.
    Marginal { pair: usize, side: usize, option: usize },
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
    fn record(&mut self, cost_move: CostMove<i64>) {
        let (multiplied, amount) = Multiplied::of(cost_move);
        if amount != 0 {
            *self.0.entry(multiplied).or_default() += amount;
        }
    }

    /// Returns the constraints and multipliers of the moves, and forgets
    /// them. A rising Δ multiplies a marginal's `at_least` constraint,
    /// Σy − x ≥ 0, and a falling one its `at_most` constraint.
    fn take(&mut self, encoding: &Encoding<'_>) -> Vec<(ConstraintId, u128)> {
        let layout = &encoding.layout;
        std::mem::take(&mut self.0)
            .into_iter()
            .filter(|&(_, amount)| amount != 0)
            .map(|(multiplied, amount)| {
                let equality: Equality = match multiplied {
                    Multiplied::ExactlyOne { node } => layout.exactly_one(NodeId::new(node)),
                    Multiplied::Marginal { pair, side: 0, option } => layout.row(pair, option),
                    Multiplied::Marginal { pair, option, .. } => layout.column(pair, option),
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

/// The shadow of the root's Δ-certificate, in i128, from which F's
/// cancellations follow.
struct Shadow {
    /// The Δ of each pair at its first and its second node, per option.
    deltas: Vec<[Vec<i128>; 2]>,
    /// The amount moved from each node into c₀.
    projected: Vec<i128>,
    /// c₀, the sum of `projected`.
    constant: i128,
}

impl Shadow {
    fn new(encoding: &Encoding<'_>) -> Self {
        let instance = encoding.instance;
        let options = |node: NodeId| vec![0; instance.domain_size(node)];
        Self {
            deltas: encoding
                .pairs
                .iter()
                .map(|pair| [options(pair.first), options(pair.second)])
                .collect(),
            projected: vec![0; instance.node_count()],
            constant: 0,
        }
    }

    fn record(&mut self, cost_move: CostMove<i64>) {
        match Multiplied::of(cost_move) {
            (Multiplied::ExactlyOne { node }, amount) => {
                self.projected[node] += amount;
                self.constant += amount;
            }
            (Multiplied::Marginal { pair, side, option }, change) => {
                let deltas = self
                    .deltas
                    .get_mut(pair)
                    .expect("only RII and RM create edges, and the log refuses both before any move");
                deltas[side][option] += change;
            }
        }
    }
}

/// The reparametrised costs of one pair's `y` variables in F, row-major,
/// `None` where the pair is forbidden.
struct PairResiduals {
    cols: usize,
    entries: Vec<Option<i128>>,
}

impl PairResiduals {
    /// Returns C̃ − Δ₁(a) − Δ₂(b) for each entry of the pair at `index`, where
    /// C̃ is the summed table less its shift.
    fn new(encoding: &Encoding<'_>, shadow: &Shadow, index: usize) -> Self {
        let pair = &encoding.pairs[index];
        let [at_first, at_second] = &shadow.deltas[index];
        let shift = i128::from(pair.shift());
        let entries = (0..pair.rows())
            .flat_map(|row| (0..pair.cols()).map(move |col| (row, col)))
            .map(|(row, col)| {
                let cost = pair.cost(row, col);
                (!cost.is_infinite()).then(|| i128::from(cost) - shift - at_first[row] - at_second[col])
            })
            .collect();
        Self {
            cols: pair.cols(),
            entries,
        }
    }

    /// Raises every entry of `row` by the most negative one's magnitude, and
    /// returns that raise, or 0 if no entry is negative.
    fn raise_row(&mut self, row: usize) -> i128 {
        let start = row * self.cols;
        self.raise(start..start + self.cols, 1)
    }

    /// Raises every entry of `col` as [`raise_row`](Self::raise_row) does.
    fn raise_column(&mut self, col: usize) -> i128 {
        self.raise(col..self.entries.len(), self.cols)
    }

    /// Raises every finite entry at the indices of `range` stepped by `step`
    /// by the most negative one's magnitude, and returns that raise.
    fn raise(&mut self, range: std::ops::Range<usize>, step: usize) -> i128 {
        let indices = range.step_by(step);
        let lowest = indices
            .clone()
            .filter_map(|index| self.entries[index])
            .min()
            .unwrap_or(0);
        let raise = (-lowest).max(0);
        if raise > 0 {
            for index in indices {
                if let Some(residual) = &mut self.entries[index] {
                    *residual += raise;
                }
            }
        }
        raise
    }

    fn is_non_negative(&self) -> bool {
        self.entries.iter().flatten().all(|&residual| residual >= 0)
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
