//! The search part of the proof log: the constraints each search node
//! holds, and the steps of the search events, as the [log's
//! documentation](super) describes.

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::iter;
use std::num::NonZeroU32;

use campion_proof::{ConstraintId, Literal, Pol, ProofWriter};

use super::residuals::Mark;
use super::{LoggedSolution, PROPAGATING, Phase, RootEnd, State, checked};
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
#[derive(Debug)]
pub(super) struct Scope {
    /// D at the node.
    pub(super) derived: Held,
    /// C, D + K·S, valid while D and S stay the same.
    bound_step: Option<Held>,
    /// The clauses of the node's removals below the root, which hold only
    /// while the node is open.
    pub(super) clauses: Vec<ConstraintId>,
    /// Under HBFS, every term that D took in since the node started from
    /// the D it shares, summed, so that a parked node can derive its D
    /// again.
    pub(super) recorded: Option<BTreeMap<ConstraintId, u128>>,
}

impl Scope {
    /// Returns the scope of a node that starts from `derived`, and records
    /// its terms if `records`.
    pub(super) fn new(derived: Held, records: bool) -> Self {
        Self {
            derived,
            bound_step: None,
            clauses: Vec::new(),
            recorded: records.then(BTreeMap::new),
        }
    }

    /// Returns the scope of a child, which starts from this node's D and C.
    fn child(&self) -> Self {
        Self {
            derived: Held::shared(self.derived.id),
            bound_step: self.bound_step.map(|step| Held::shared(step.id)),
            clauses: Vec::new(),
            recorded: self.recorded.as_ref().map(|_| BTreeMap::new()),
        }
    }

    /// Takes `terms`, moves and cancellations, into a new D, and deletes the
    /// old D and C if the node derived them.
    pub(super) fn take_moves(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        terms: Vec<(ConstraintId, u128)>,
    ) -> Result<(), ProofError> {
        if terms.is_empty() {
            return Ok(());
        }
        if let Some(recorded) = &mut self.recorded {
            for &(id, amount) in &terms {
                let sum = recorded.entry(id).or_default();
                *sum = checked::add_factors(*sum, amount)?;
            }
        }
        let previous = self.derived;
        // VeriPB adds each term to the sum so far, so the dense D goes last,
        // after the sparse terms.
        let sum = Pol::sum(terms.into_iter().chain(iter::once((previous.id, 1))));
        self.derived = Held::owned(proof.pol(&sum)?);
        let stale = previous.owned_id().into_iter().chain(self.forget_bound_step());
        Ok(proof.delete(stale)?)
    }

    /// Derives C, D + K·S, under `solution` and K = `scale` unless the node
    /// holds it, and returns its id.
    pub(super) fn derive_bound_step(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        solution: LoggedSolution,
        scale: NonZeroU32,
    ) -> io::Result<ConstraintId> {
        if let Some(step) = self.bound_step {
            return Ok(step.id);
        }
        let scaled_solution = Pol::from(solution.id).times(u128::from(scale.get()));
        let step = proof.pol(&Pol::from(self.derived.id).plus(scaled_solution))?;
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

/// An open search node, as DFS's stack holds it.
#[derive(Debug)]
pub(super) struct Frame<C> {
    pub(super) scope: Scope,
    /// The clauses ¬P of the node's closed children, and under HBFS of its
    /// pruned ones.
    pub(super) nogoods: Vec<ConstraintId>,
    /// The node that the frame branches on.
    pub(super) branched: NodeId,
    /// Whether DFS skipped a branch whose bound reached the top, which the
    /// node's C then sets false when the node closes.
    has_pruned: bool,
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
            SearchEventKind::Solution { cost, assignment } => return Ok(self.log_solution(cost, assignment)?),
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
                    .has_pruned = true;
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
        scope.take_moves(&mut self.proof, terms)?;
        let mark = self.trail.mark();
        let bound = match &mut self.frontier {
            Some(frontier) => frontier.open(self.frames.is_empty(), constant, mark),
            None => None,
        };
        self.frames.push(Frame {
            scope,
            nogoods: Vec::new(),
            branched,
            has_pruned: false,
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
    /// which leaves its C no room, or by a wipeout.
    fn fail(&mut self, path: &[Decision], constant: C, upper_bound: C) -> Result<(), ProofError> {
        let hints = if constant >= upper_bound {
            let solution = self.solution_at(upper_bound);
            vec![self.derive_bound_step(solution)?]
        } else {
            let node = (0..self.encoding.instance.node_count())
                .map(NodeId::new)
                .find(|&node| self.deaths.is_wiped_out(node))
                .expect("a failure below the top wipes out a node");
            self.exactly_one_hints(node)
        };
        self.end_node(path, hints)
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
        self.hand_up(refuted)
    }

    /// Derives ¬P for the top frame at `path`, whose branches are all closed,
    /// and hands the clause to its parent: from its children's clauses and
    /// the exactly-one of the node it branched on, and, if it pruned a
    /// branch, its C, which sets the pruned option false as it does for a
    /// removal by the bound.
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
            has_pruned,
            is_incomplete,
            mark,
            ..
        } = self.frames.pop().expect("a close follows its open");
        // The removals below the node go before their clauses do.
        self.undo_to(mark);
        if is_incomplete {
            if let Some(parent) = self.frames.last_mut() {
                parent.is_incomplete = true;
            }
            return Ok(self.proof.delete(scope.into_owned().chain(nogoods))?);
        }
        let mut hints: Vec<ConstraintId> = nogoods
            .iter()
            .copied()
            .chain(self.exactly_one_hints(branched))
            .collect();
        if has_pruned {
            let solution = self
                .solution
                .expect("only a logged solution gives the bound that prunes");
            hints.push(scope.derive_bound_step(&mut self.proof, solution, self.scale)?);
        }
        let refuted = self.proof.rup_hinted(refutation(path), 1, hints)?;
        self.proof.delete(scope.into_owned().chain(nogoods))?;
        self.hand_up(refuted)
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
                let root = Scope::new(scope.derived, false);
                scope.derived.is_owned = false;
                self.node = Some(root);
            }
            self.proof.delete(scope.into_owned().chain(nogoods))?;
        }
        self.path.clear();
        Ok(())
    }

    /// Returns the log to the state of a node when it opened, as DFS returned
    /// the kernel to its checkpoint.
    pub(super) fn undo_to(&mut self, mark: Mark) {
        self.trail
            .undo_to(mark, &mut self.residuals, &mut self.deaths, &mut self.folds);
        self.moves.clear();
    }

    /// Keeps a closed node's clause in its parent: the top frame, or under
    /// HBFS the parked node that the dive restored below. Ends the proof if
    /// the node is the root, whose clause is the empty one.
    fn hand_up(&mut self, refuted: ConstraintId) -> Result<(), ProofError> {
        if let Some(parent) = self.frames.last_mut() {
            parent.nogoods.push(refuted);
            return Ok(());
        }
        if let Some(parent) = self.frontier.as_mut().and_then(super::frontier::Frontier::end_dive) {
            return self.hand_to_parked(parent, refuted);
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
