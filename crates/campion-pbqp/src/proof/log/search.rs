//! The search part of the proof log: the constraints each search node
//! holds, and the steps of the search events, as the [log's
//! documentation](super) describes.

use std::io::{self, Write};
use std::iter;

use campion_proof::{ConstraintId, Literal, Pol, ProofWriter};

use super::{LoggedSolution, PROPAGATING, Phase, RootEnd, State};
use crate::proof::Variable;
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
    fn owned_id(self) -> Option<ConstraintId> {
        self.is_owned.then_some(self.id)
    }
}

/// What one search node derived, open or propagating.
#[derive(Debug)]
pub(super) struct Scope {
    /// D at the node.
    pub(super) derived: Held,
    /// C, D + S, valid while D and S stay the same.
    bound_step: Option<Held>,
    /// The clauses that hold only while the node is open: its removals by
    /// the bound and, once it opens, its children's clauses.
    pub(super) clauses: Vec<ConstraintId>,
}

impl Scope {
    pub(super) fn new(derived: Held) -> Self {
        Self {
            derived,
            bound_step: None,
            clauses: Vec::new(),
        }
    }

    /// Returns the scope of a child, which starts from this node's D and C.
    fn child(&self) -> Self {
        Self {
            derived: Held::shared(self.derived.id),
            bound_step: self.bound_step.map(|step| Held::shared(step.id)),
            clauses: Vec::new(),
        }
    }

    /// Takes `moves` into a new D, and deletes the old D and C if the node
    /// derived them.
    pub(super) fn take_moves(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        moves: Vec<(ConstraintId, u128)>,
    ) -> io::Result<()> {
        if moves.is_empty() {
            return Ok(());
        }
        let previous = self.derived;
        self.derived = Held::owned(proof.pol(&Pol::sum(iter::once((previous.id, 1)).chain(moves)))?);
        let stale = previous.owned_id().into_iter().chain(self.forget_bound_step());
        proof.delete(stale)
    }

    /// Derives C under `solution` unless the node holds it.
    pub(super) fn derive_bound_step(
        &mut self,
        proof: &mut ProofWriter<impl Write>,
        solution: LoggedSolution,
    ) -> io::Result<()> {
        if self.bound_step.is_none() {
            let step = proof.pol(&Pol::from(self.derived.id).plus(solution.id))?;
            self.bound_step = Some(Held::owned(step));
        }
        Ok(())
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
pub(super) struct Frame {
    pub(super) scope: Scope,
    /// Whether DFS skipped a branch whose bound reached the top, which the
    /// node's C then sets false when the node closes.
    has_pruned: bool,
}

impl<W: Write> State<'_, W> {
    pub(super) fn observe_search(&mut self, event: SearchEvent<'_, i64>) -> io::Result<()> {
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
            SearchEventKind::Open { .. } => self.open(),
            SearchEventKind::Branch { path, decision, .. } => {
                self.branch(path, decision);
                Ok(())
            }
            SearchEventKind::Prune { .. } => {
                self.frames
                    .last_mut()
                    .expect("a pruned branch leaves an open node")
                    .has_pruned = true;
                Ok(())
            }
            SearchEventKind::Fail {
                path,
                constant,
                upper_bound,
            } => self.end_node(path, (constant >= upper_bound).then_some(upper_bound)),
            SearchEventKind::Leaf { path, upper_bound, .. } => self.end_node(path, Some(upper_bound)),
            SearchEventKind::Close { path, .. } => self.close(path),
            SearchEventKind::Solution { .. } | SearchEventKind::LowerBound { .. } => unreachable!("handled above"),
        }
    }

    /// Pushes the propagating node as a frame, with its D up to date: its
    /// children's moves start from it.
    fn open(&mut self) -> io::Result<()> {
        let mut scope = self.node.take().expect(PROPAGATING);
        scope.take_moves(&mut self.proof, self.moves.take(self.encoding))?;
        self.frames.push(Frame {
            scope,
            has_pruned: false,
        });
        Ok(())
    }

    /// Starts the node that applies `decision` below the open node at `path`.
    fn branch(&mut self, path: &[Decision], decision: Decision) {
        debug_assert!(self.node.is_none(), "the previous search node ended");
        let frame = self.frames.last().expect("a branch leaves an open node");
        self.node = Some(frame.scope.child());
        // DFS undid the moves since the frame opened before it branched.
        self.moves.clear();
        self.path.clear();
        self.path.extend_from_slice(path);
        self.path.push(decision);
    }

    /// Derives ¬P for the propagating node at `path`, which failed or is a
    /// leaf, after its C if c₀ or the leaf's cost reached `top`, and hands
    /// the clause to its parent.
    fn end_node(&mut self, path: &[Decision], top: Option<i64>) -> io::Result<()> {
        if let Some(top) = top {
            let solution = self.solution_at(top);
            self.derive_bound_step(solution)?;
        }
        let refuted = self.proof.rup(refutation(path), 1)?;
        let node = self.node.take().expect(PROPAGATING);
        self.proof.delete(node.into_owned())?;
        self.hand_up(refuted);
        Ok(())
    }

    /// Derives ¬P for the top frame at `path`, whose branches are all closed,
    /// and hands the clause to its parent.
    fn close(&mut self, path: &[Decision]) -> io::Result<()> {
        let Frame { mut scope, has_pruned } = self.frames.pop().expect("a close follows its open");
        if has_pruned {
            let solution = self
                .solution
                .expect("only a logged solution gives the bound that prunes");
            scope.derive_bound_step(&mut self.proof, solution)?;
        }
        let refuted = self.proof.rup(refutation(path), 1)?;
        self.proof.delete(scope.into_owned())?;
        self.hand_up(refuted);
        Ok(())
    }

    /// Keeps a closed node's clause in its parent, or ends the proof if the
    /// node is the root, whose clause is the empty one.
    fn hand_up(&mut self, refuted: ConstraintId) {
        match self.frames.last_mut() {
            Some(parent) => parent.scope.clauses.push(refuted),
            None => {
                self.end = RootEnd::Contradiction { hint: refuted };
                self.phase = Phase::Ended;
            }
        }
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
