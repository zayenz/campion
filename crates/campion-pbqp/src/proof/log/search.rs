//! The search part of the proof log: the constraints each search node
//! holds, and the steps of the search events, as the [log's
//! documentation](super) describes.

use std::collections::BTreeMap;
use std::io::Write;
use std::num::NonZeroU32;

use campion_proof::{ConstraintId, Literal, Pol, ProofWriter};

use super::clique::SlotRecord;
use super::residuals::Mark;
use super::{LoggedSolution, PROPAGATING, Phase, RootEnd, State, checked, require_order};
use crate::model::NodeId;
use crate::proof::{LoggedCost, ProofError, Variable};
use crate::search::Decision;
use crate::search::events::{SearchEvent, SearchEventKind};

/// A constraint that a search node holds, and whether the node derived it,
/// so that it deletes it, or shares it with its parent or the conclusion.
#[derive(Debug, Clone, Copy)]
pub(super) struct Held {
    pub(super) id: ConstraintId,
    pub(super) is_owned: bool,
}

impl Held {
    pub(super) fn owned(id: ConstraintId) -> Self {
        Self { id, is_owned: true }
    }

    pub(super) fn shared(id: ConstraintId) -> Self {
        Self { id, is_owned: false }
    }

    /// Returns the id if the node derived it.
    pub(super) fn owned_id(self) -> Option<ConstraintId> {
        self.is_owned.then_some(self.id)
    }
}

/// What one search node derived, open or propagating.
///
/// D is `derived` plus the terms of `lag`. A bound step takes the node's
/// moves into C, which holds D's terms, and only into the lag of D, so that
/// a removal by the bound writes one `pol`; [`derive`](Self::derive) writes
/// D's own when a step reads D. Only the propagating node holds a lag, since
/// `derive` empties it when the node opens. The lag names only constraints
/// that outlive it: the clauses of the node and its ancestors, and what the
/// log keeps for the whole proof.
#[derive(Debug)]
pub(super) struct Scope {
    /// D at the node without the lag.
    derived: Held,
    /// The terms that D took in since `derived`, in the order taken.
    lag: Vec<(ConstraintId, u128)>,
    /// C, D + K·S, valid while S stays the same.
    bound_step: Option<Held>,
    /// The clauses of the node's removals below the root, which hold only
    /// while the node is open.
    pub(super) clauses: Vec<ConstraintId>,
    /// Under HBFS, every term that D took in since the node started from
    /// the D it shares, summed, so that a parked node can derive its D
    /// again.
    pub(super) recorded: Option<BTreeMap<ConstraintId, u128>>,
    /// What the node's last clique-slot evaluation rests on, while no cost
    /// has moved since.
    pub(super) slot: Option<SlotRecord>,
}

impl Scope {
    /// Returns the scope of a node that starts from `derived`, and records
    /// its terms if `records`.
    pub(super) fn new(derived: Held, records: bool) -> Self {
        Self {
            derived,
            lag: Vec::new(),
            bound_step: None,
            clauses: Vec::new(),
            recorded: records.then(BTreeMap::new),
            slot: None,
        }
    }

    /// Returns the scope of a child, which starts from this node's D and C.
    fn child(&self) -> Self {
        Self {
            derived: Held::shared(self.derived().id),
            lag: Vec::new(),
            bound_step: self.bound_step.map(|step| Held::shared(step.id)),
            clauses: Vec::new(),
            recorded: self.recorded.as_ref().map(|_| BTreeMap::new()),
            slot: None,
        }
    }

    /// Returns D of a node whose terms are all in `derived`, as an open
    /// node's are.
    pub(super) fn derived(&self) -> Held {
        debug_assert!(self.lag.is_empty(), "an open node's D took in its moves");
        self.derived
    }

    /// Takes `terms`, moves and cancellations, into D, and into C by one
    /// `pol` if the node holds C, deleting the old C if the node derived it.
    pub(super) fn take_moves(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        terms: Vec<(ConstraintId, u128)>,
    ) -> Result<(), ProofError> {
        if terms.is_empty() {
            return Ok(());
        }
        if let Some(previous) = self.bound_step {
            let sum = plus_terms(previous.id, &terms);
            self.bound_step = Some(Held::owned(proof.pol(&sum)?));
            proof.delete(previous.owned_id())?;
        }
        self.add_to_lag(terms)
    }

    /// Takes `terms` and the lag into a new D, deleting the old D if the
    /// node derived it, and returns its id. C stays if `terms` is empty.
    /// Otherwise the node drops it rather than carry it: a later bound
    /// step derives it from the new D at the same one `pol`, and only if a
    /// step reads it.
    pub(super) fn derive(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        terms: Vec<(ConstraintId, u128)>,
    ) -> Result<ConstraintId, ProofError> {
        if !terms.is_empty() {
            proof.delete(self.forget_bound_step())?;
        }
        self.add_to_lag(terms)?;
        if self.lag.is_empty() {
            return Ok(self.derived.id);
        }
        let previous = self.derived;
        let lag = summed(std::mem::take(&mut self.lag))?;
        self.derived = Held::owned(proof.pol(&plus_terms(previous.id, &lag))?);
        proof.delete(previous.owned_id())?;
        Ok(self.derived.id)
    }

    /// Marks D as shared, so that the node never deletes it.
    pub(super) fn share_derived(&mut self) {
        self.derived.is_owned = false;
    }

    /// Adds `terms` to the lag, and to the record under HBFS.
    fn add_to_lag(&mut self, terms: Vec<(ConstraintId, u128)>) -> Result<(), ProofError> {
        for (id, amount) in terms {
            if let Some(recorded) = &mut self.recorded {
                let sum = recorded.entry(id).or_default();
                *sum = checked::add_factors(*sum, amount)?;
            }
            self.lag.push((id, amount));
        }
        Ok(())
    }

    /// Derives C, D + K·S, under `solution` and K = `scale` unless the node
    /// holds it, and returns its id. The lag stays, since C holds its terms
    /// without D's own `pol`.
    pub(super) fn derive_bound_step(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        solution: LoggedSolution,
        scale: NonZeroU32,
    ) -> Result<ConstraintId, ProofError> {
        if let Some(step) = self.bound_step {
            return Ok(step.id);
        }
        self.lag = summed(std::mem::take(&mut self.lag))?;
        let derived = plus_terms(self.derived.id, &self.lag);
        let scaled_solution = Pol::from(solution.id).times(u128::from(scale.get()));
        let step = proof.pol(&derived.plus(scaled_solution))?;
        self.bound_step = Some(Held::owned(step));
        Ok(step)
    }

    /// Drops C, and returns its id if the node derived it.
    pub(super) fn forget_bound_step(&mut self) -> Option<ConstraintId> {
        self.bound_step.take().and_then(Held::owned_id)
    }

    /// Returns every constraint the node derived, to delete once it is done.
    pub(super) fn into_owned(self) -> impl Iterator<Item = ConstraintId> {
        let held = [Some(self.derived), self.bound_step];
        held.into_iter()
            .flatten()
            .filter_map(Held::owned_id)
            .chain(self.clauses)
    }
}

/// Returns `dense` plus the sum of `terms`, in the shape that VeriPB checks
/// fastest: the sparse terms in a [balanced sum](Pol::balanced_sum), added to
/// the dense constraint once, as the second operand, since VeriPB 3.0.2
/// converts each coefficient of the second operand as it merges it.
fn plus_terms(dense: ConstraintId, terms: &[(ConstraintId, u128)]) -> Pol {
    if terms.is_empty() {
        return Pol::from(dense);
    }
    Pol::from(dense).plus(Pol::balanced_sum(terms))
}

/// Returns `terms` with one term per constraint, its factors summed, in the
/// order of the constraints.
fn summed(mut terms: Vec<(ConstraintId, u128)>) -> Result<Vec<(ConstraintId, u128)>, ProofError> {
    terms.sort_unstable_by_key(|&(id, _)| id);
    let mut sums: Vec<(ConstraintId, u128)> = Vec::with_capacity(terms.len());
    for (id, amount) in terms {
        match sums.last_mut() {
            Some((last, sum)) if *last == id => *sum = checked::add_factors(*sum, amount)?,
            _ => sums.push((id, amount)),
        }
    }
    Ok(sums)
}

/// The clause ¬P of a closed or pruned child of a node, with the child's
/// last decision.
#[derive(Debug, Clone, Copy)]
pub(super) struct Nogood {
    pub(super) decision: Decision,
    pub(super) clause: ConstraintId,
}

/// Returns the clauses of `nogoods`.
pub(super) fn clauses(nogoods: &[Nogood]) -> impl Iterator<Item = ConstraintId> + '_ {
    nogoods.iter().map(|nogood| nogood.clause)
}

/// The bounds in the proof's numbers of an open node's branches, from its
/// c₀ and the residuals against it of the options of the node it branches
/// on, as the node opened: what the node's C refutes, which the order
/// checks of lexicographic costs compare with the top.
#[derive(Debug, Clone)]
pub(super) struct BranchBounds {
    constant: i128,
    /// The residual of each option, `None` for a removed one.
    residuals: Vec<Option<i128>>,
}

impl BranchBounds {
    /// Returns the bound of the branch `decision`: c₀ plus the residual of
    /// the option it assigns, or the least such bound over the live options
    /// but the one it removes, `None` if there is no such option.
    pub(super) fn of(&self, decision: Decision) -> Result<Option<i128>, ProofError> {
        match decision {
            Decision::Assign { option, .. } => self.option(option),
            Decision::Remove { option: removed, .. } => {
                let mut lowest: Option<i128> = None;
                for option in (0..self.residuals.len()).filter(|&option| option != removed) {
                    if let Some(bound) = self.option(option)? {
                        lowest = Some(lowest.map_or(bound, |lowest| lowest.min(bound)));
                    }
                }
                Ok(lowest)
            }
        }
    }

    /// Returns whether the bound of the branch `decision` reaches `top`, so
    /// that C refutes the branch, with exactly-one for a removal.
    pub(super) fn reaches(&self, decision: Decision, top: i128) -> Result<bool, ProofError> {
        Ok(self.of(decision)?.is_none_or(|bound| bound >= top))
    }

    /// Returns whether C at `top` and the clauses of the branches `covered`
    /// set every live option false: its bound reaches `top`, a covered
    /// branch assigns it, or a covered branch removes another option, whose
    /// clause sets that option true.
    pub(super) fn are_refuted(&self, top: i128, covered: &[Decision]) -> Result<bool, ProofError> {
        for option in 0..self.residuals.len() {
            let is_covered = covered.iter().any(|&decision| match decision {
                Decision::Assign { option: assigned, .. } => assigned == option,
                Decision::Remove { option: removed, .. } => removed != option,
            });
            if !is_covered && self.option(option)?.is_some_and(|bound| bound < top) {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Returns c₀ plus the residual of `option`, `None` if it is removed.
    fn option(&self, option: usize) -> Result<Option<i128>, ProofError> {
        self.residuals[option]
            .map(|residual| checked::add(self.constant, residual))
            .transpose()
    }
}

/// An open search node, as DFS's stack holds it.
#[derive(Debug)]
pub(super) struct Frame<C> {
    pub(super) scope: Scope,
    /// The clauses ¬P of the node's closed children, and under HBFS of its
    /// pruned ones.
    pub(super) nogoods: Vec<Nogood>,
    /// The node that the frame branches on.
    pub(super) branched: NodeId,
    /// The branches whose bound reached the top, which DFS skipped and the
    /// node's C then sets false when the node closes.
    pruned: Vec<Decision>,
    /// Whether the discrepancy limit cut a branch of the node or of a node
    /// below it, which leaves the node without a clause.
    is_incomplete: bool,
    /// The point of the trail where the node opened, which each branch and
    /// the close undo to.
    pub(super) mark: Mark,
    /// The last decision of the node's path, `None` at the root.
    pub(super) decision: Option<Decision>,
    /// The node's c₀ when it opened.
    pub(super) constant: C,
    /// Under HBFS, the bound of the region that the node's branch or restore
    /// entered, `None` at the root.
    pub(super) bound: Option<C>,
    /// Under HBFS, how many of the node's branches a suspended dive sent to
    /// the open list.
    pub(super) suspended: usize,
}

impl<W: Write, C: LoggedCost> State<'_, W, C> {
    pub(super) fn observe_search(&mut self, event: SearchEvent<'_, C>) -> Result<(), ProofError> {
        match event.kind {
            SearchEventKind::Solution { cost, assignment } => return self.log_solution(cost, assignment),
            SearchEventKind::LowerBound { .. } => return Ok(()),
            _ => {}
        }
        // A failed root is followed by its `Fail`, which the root's
        // contradiction already covers.
        if !matches!(self.phase, Phase::Search) {
            return Ok(());
        }
        match event.kind {
            SearchEventKind::Open { node, constant, .. } => self.open(node, constant),
            SearchEventKind::Branch {
                path, decision, bound, ..
            } => {
                self.branch(path, decision);
                if let Some(frontier) = &mut self.frontier {
                    frontier.enter(bound);
                }
                Ok(())
            }
            SearchEventKind::Prune {
                path,
                decision,
                upper_bound,
                ..
            } => {
                if self.frontier.is_some() {
                    return self.refute_pruned(path, decision, upper_bound);
                }
                self.frames
                    .last_mut()
                    .expect("a pruned branch leaves an open node")
                    .pruned
                    .push(decision);
                Ok(())
            }
            SearchEventKind::Cut { .. } => {
                self.frames
                    .last_mut()
                    .expect("a cut branch leaves an open node")
                    .is_incomplete = true;
                Ok(())
            }
            SearchEventKind::Fail {
                path,
                constant,
                upper_bound,
            } => self.fail(path, constant, upper_bound),
            SearchEventKind::Leaf { path, upper_bound, .. } => self.leaf(path, upper_bound),
            SearchEventKind::Close { path, .. } => self.close(path),
            SearchEventKind::Suspend { .. } => {
                self.frames
                    .last_mut()
                    .expect("a suspended branch leaves an open node")
                    .suspended += 1;
                Ok(())
            }
            SearchEventKind::Park { .. } => self.park(),
            SearchEventKind::Restore {
                path, decision, bound, ..
            } => {
                self.restore(path, decision, bound);
                Ok(())
            }
            SearchEventKind::Discard { path, .. } => {
                self.discard(path);
                Ok(())
            }
            SearchEventKind::Restart => self.restart(),
            SearchEventKind::Solution { .. } | SearchEventKind::LowerBound { .. } => unreachable!("handled above"),
        }
    }

    /// Pushes the propagating node, whose c₀ is `constant`, as a frame that
    /// branches on `branched`, with its D up to date and clean: its
    /// children's moves start from it.
    fn open(&mut self, branched: NodeId, constant: C) -> Result<(), ProofError> {
        let terms = self.take_moves()?;
        let mut scope = self.node.take().expect(PROPAGATING);
        scope.derive(&mut self.proof, terms)?;
        let mark = self.trail.mark();
        let bound = match &mut self.frontier {
            Some(frontier) => frontier.open(self.frames.is_empty(), constant, mark),
            None => None,
        };
        self.frames.push(Frame {
            scope,
            nogoods: Vec::new(),
            branched,
            pruned: Vec::new(),
            is_incomplete: false,
            mark,
            decision: self.path.last().copied(),
            constant,
            bound,
            suspended: 0,
        });
        Ok(())
    }

    /// Starts the node that applies `decision` below the open node at `path`.
    fn branch(&mut self, path: &[Decision], decision: Decision) {
        debug_assert!(self.node.is_none(), "the previous search node ended");
        let frame = self.frames.last_mut().expect("a branch leaves an open node");
        self.node = Some(frame.scope.child());
        let mark = frame.mark;
        self.undo_to(mark);
        self.path.clear();
        self.path.extend_from_slice(path);
        self.path.push(decision);
    }

    /// Ends the propagating node at `path`, which failed: on the bound,
    /// which leaves its C no room, by a wipeout, or on the clique slot, by
    /// the slot's step of its last evaluation.
    fn fail(&mut self, path: &[Decision], constant: C, upper_bound: C) -> Result<(), ProofError> {
        // A lexicographic c₀ at the top may fold below it; a wipeout then
        // still ends the node.
        let reaches_top = constant >= upper_bound
            && (!C::CHECKS_ORDER || self.encoding.try_scalar(constant)? >= self.encoding.try_scalar(upper_bound)?);
        let mut slot_step = None;
        let hints = if reaches_top {
            let solution = self.solution_at(upper_bound);
            vec![self.derive_bound_step(solution)?]
        } else if let Some(node) = self.wiped_out_node() {
            self.exactly_one_hints(node)
        } else if let Some(record) = self.node.as_mut().expect(PROPAGATING).slot.take() {
            let derived = self.derive_current()?;
            let (hints, step) = self.slot_refutation(&record, derived, self.encoding.try_scalar(constant)?)?;
            slot_step = step;
            hints
        } else {
            assert!(C::CHECKS_ORDER, "a failure below the top wipes out a node");
            return Err(ProofError::FoldReach);
        };
        self.end_node(path, hints)?;
        Ok(self.proof.delete(slot_step)?)
    }

    /// Ends the propagating node at `path`, a leaf whose fixed literals cost
    /// at least `upper_bound` after its C.
    fn leaf(&mut self, path: &[Decision], upper_bound: C) -> Result<(), ProofError> {
        let solution = self.solution_at(upper_bound);
        let mut hints = self.leaf_hints()?;
        hints.push(self.derive_bound_step(solution)?);
        self.end_node(path, hints)
    }

    /// Returns the hints that set the literals of a leaf for its C: the
    /// exactly-one hints of every node with one live option, which set its
    /// options, and, for every entry between two such options that has a
    /// positive residual, its row's `at_least` marginal and the `at_most`
    /// marginals of the row's other columns, which set it true. The kernel
    /// prices the leaf from exactly these literals.
    fn leaf_hints(&self) -> Result<Vec<ConstraintId>, ProofError> {
        let instance = self.encoding.instance;
        let fixed: Vec<Option<usize>> = (0..instance.node_count())
            .map(|node| self.deaths.only_live(NodeId::new(node)))
            .collect();
        let fixed_nodes = (0..instance.node_count()).filter(|&node| fixed[node].is_some());
        let mut hints: Vec<ConstraintId> = fixed_nodes
            .flat_map(|node| self.exactly_one_hints(NodeId::new(node)))
            .collect();
        let layout = &self.encoding.layout;
        for (set, (row, col), residual) in self.residuals.entries()? {
            let entries = self.sets.get(self.encoding, set);
            let is_fixed = fixed[entries.first.index()] == Some(row) && fixed[entries.second.index()] == Some(col);
            if residual <= 0 || !is_fixed || self.introduced.is_missing(set, &entries) {
                continue;
            }
            hints.push(self.introduced.marginal(layout, set, 0, row).at_least);
            let others = (0..entries.cols).filter(|&other| other != col && entries.entry(row, other).is_some());
            hints.extend(others.map(|other| self.introduced.marginal(layout, set, 1, other).at_most));
        }
        hints.sort_unstable();
        hints.dedup();
        Ok(hints)
    }

    /// Derives ¬P for the propagating node at `path` by RUP over `hints`,
    /// and hands the clause to its parent.
    fn end_node(&mut self, path: &[Decision], hints: Vec<ConstraintId>) -> Result<(), ProofError> {
        let refuted = self.proof.rup_hinted(refutation(path), 1, hints)?;
        let node = self.node.take().expect(PROPAGATING);
        self.proof.delete(node.into_owned())?;
        self.hand_up(path, refuted)
    }

    /// Derives ¬P for the top frame at `path`, whose branches are all closed,
    /// and hands the clause to its parent: from its children's clauses and
    /// the exactly-one of the node it branched on, and, if it pruned a
    /// branch, its C, which sets the pruned option false as it does for a
    /// removal by the bound. A branch that only the clique slot's floor
    /// pruned takes the slot's step of the node's last evaluation instead,
    /// which refutes the whole node.
    ///
    /// A frame that the discrepancy limit left incomplete derives nothing
    /// and leaves its parent incomplete, so no clause claims a region that
    /// the search did not cover. Its steps go, as at a restart, and the
    /// proof concludes the root's bound, as for a stopped search.
    fn close(&mut self, path: &[Decision]) -> Result<(), ProofError> {
        let Frame {
            mut scope,
            nogoods,
            branched,
            pruned,
            is_incomplete,
            mark,
            constant,
            ..
        } = self.frames.pop().expect("a close follows its open");
        // The removals below the node go before their clauses do.
        self.undo_to(mark);
        if is_incomplete {
            if let Some(parent) = self.frames.last_mut() {
                parent.is_incomplete = true;
            }
            return Ok(self.proof.delete(scope.into_owned().chain(clauses(&nogoods)))?);
        }
        let mut hints: Vec<ConstraintId> = clauses(&nogoods).chain(self.exactly_one_hints(branched)).collect();
        let mut slot_step = None;
        if !pruned.is_empty() {
            let solution = self
                .solution
                .expect("only a logged solution gives the bound that prunes");
            let slot = match scope.slot.take() {
                Some(record) if !self.reaches_pruned(branched, constant, solution, &pruned)? => Some(record),
                _ => None,
            };
            if let Some(record) = slot {
                let constant = self.encoding.try_scalar(constant)?;
                let (slot_hints, step) = self.slot_refutation(&record, scope.derived().id, constant)?;
                hints.extend(slot_hints);
                slot_step = step;
            } else {
                require_order::<C>("a pruned branch's bound reached the top", || {
                    self.reaches_pruned(branched, constant, solution, &pruned)
                })?;
                hints.push(scope.derive_bound_step(&mut self.proof, solution, self.scale)?);
            }
        }
        let refuted = self.proof.rup_hinted(refutation(path), 1, hints)?;
        let owned = scope.into_owned().chain(clauses(&nogoods)).chain(slot_step);
        self.proof.delete(owned)?;
        self.hand_up(path, refuted)
    }

    /// Returns whether C under `solution` refutes every branch of `pruned`
    /// on `branched` of the node whose c₀ is `constant`.
    fn reaches_pruned(
        &self,
        branched: NodeId,
        constant: C,
        solution: LoggedSolution,
        pruned: &[Decision],
    ) -> Result<bool, ProofError> {
        let bounds = self.branch_bounds(branched, constant)?;
        let top = self.scaled_top(solution)?;
        for &decision in pruned {
            if !bounds.reaches(decision, top)? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Drops every open frame of the abandoned run, as DFS dropped its
    /// stack, and makes the root the propagating node again, so that the
    /// root's next `Open` starts the new run from the root's D. Each frame's
    /// steps and its children's clauses are deleted; the logged solutions
    /// stay. The new run derives every clause it needs again, so the clauses
    /// of the last run, which exhausts the tree, alone close the root.
    fn restart(&mut self) -> Result<(), ProofError> {
        debug_assert!(self.node.is_none(), "a search restarts between nodes");
        let mark = self.frames.first().expect("a restart abandons an open root").mark;
        // The removals below the root go before their clauses do.
        self.undo_to(mark);
        while let Some(Frame { mut scope, nogoods, .. }) = self.frames.pop() {
            if self.frames.is_empty() {
                let mut root = Scope::new(scope.derived(), false);
                // DFS returns to the root's slot floor, which its last
                // evaluation proves.
                root.slot = scope.slot.take();
                scope.share_derived();
                self.node = Some(root);
            }
            self.proof.delete(scope.into_owned().chain(clauses(&nogoods)))?;
        }
        self.path.clear();
        Ok(())
    }

    /// Returns the bounds of the branches on `branched` of the node whose c₀
    /// is `constant`, in the log's state of that node.
    pub(super) fn branch_bounds(&self, branched: NodeId, constant: C) -> Result<BranchBounds, ProofError> {
        let residuals = (0..self.encoding.instance.domain_size(branched))
            .map(|option| {
                let is_live = self.deaths.get(branched, option).is_none();
                is_live
                    .then(|| self.residuals.kernel_option(branched, option))
                    .transpose()
            })
            .collect::<Result<_, _>>()?;
        Ok(BranchBounds {
            constant: self.encoding.try_scalar(constant)?,
            residuals,
        })
    }

    /// Returns the top of `solution` in the proof's numbers, normalised and
    /// in the search's scale: what a bound must reach for C to refute it.
    pub(super) fn scaled_top(&self, solution: LoggedSolution) -> Result<i128, ProofError> {
        Ok(crate::exact::scale_cutoff(
            checked::sub(solution.cost, self.offset)?,
            self.scale,
        ))
    }

    /// Returns the log to the state of a node when it opened, as DFS returned
    /// the kernel to its checkpoint.
    pub(super) fn undo_to(&mut self, mark: Mark) {
        self.trail
            .undo_to(mark, &mut self.residuals, &mut self.deaths, &mut self.folds);
        self.moves.clear();
    }

    /// Keeps the clause `refuted` of the closed node at `path` in its parent:
    /// the top frame, or under HBFS the parked node that the dive restored
    /// below. Ends the proof if the node is the root, whose clause is the
    /// empty one.
    fn hand_up(&mut self, path: &[Decision], refuted: ConstraintId) -> Result<(), ProofError> {
        let nogood = |path: &[Decision]| Nogood {
            decision: *path.last().expect("a node below another has a decision"),
            clause: refuted,
        };
        if let Some(parent) = self.frames.last_mut() {
            parent.nogoods.push(nogood(path));
            return Ok(());
        }
        if let Some(parent) = self.frontier.as_mut().and_then(super::frontier::Frontier::end_dive) {
            return self.hand_to_parked(parent, nogood(path));
        }
        self.end_proof(refuted);
        Ok(())
    }

    /// Ends the proof with the root's clause, the empty one.
    pub(super) fn end_proof(&mut self, refuted: ConstraintId) {
        self.end = RootEnd::Contradiction { hint: refuted };
        self.phase = Phase::Ended;
    }
}

/// Returns the clause ¬P of the decisions `path`: `~x` for an assignment and
/// `x` for a removal.
pub(super) fn refutation(path: &[Decision]) -> impl Iterator<Item = (i128, Literal<Variable>)> + '_ {
    path.iter().map(|&decision| {
        let literal = match decision {
            Decision::Assign { node, option } => Literal::negative(Variable::Node { node, option }),
            Decision::Remove { node, option } => Literal::positive(Variable::Node { node, option }),
        };
        (1, literal)
    })
}
