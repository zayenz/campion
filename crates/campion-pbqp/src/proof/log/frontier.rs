//! The parked tree of the proof log under HBFS, as the [log's
//! documentation](super) describes: the open nodes of suspended dives, which
//! mirror the open list, their closes, and the walk that closes what is left
//! when the solve ends.

use std::io::{self, Write};
use std::{iter, slice};

use campion_core::Outcome;
use campion_proof::{ConstraintId, Image, Literal, Pol, ProofWriter};

use super::residuals::Mark;
use super::search::{BranchBounds, Frame, Held, Nogood, Scope, clauses, refutation};
use super::{LoggedSolution, RootEnd, State, checked, require_order};
use crate::model::Assignment;
use crate::proof::{LoggedCost, ProofError, Variable};
use crate::search::Decision;

/// The index of a parked node in [`Frontier`]'s arena.
type ParkedId = usize;

/// The parked nodes of an HBFS solve, and the dive that runs.
#[derive(Debug)]
pub(super) struct Frontier<C> {
    /// The parked nodes, `None` in a free slot.
    nodes: Vec<Option<Parked<C>>>,
    free: Vec<ParkedId>,
    root: Option<ParkedId>,
    /// The point of the trail where the root opened, which each restore
    /// undoes to.
    root_mark: Option<Mark>,
    /// The node that a suspended dive parked last, until the frame below it
    /// parks as its parent.
    pending: Option<ParkedId>,
    /// The bound of the region that the propagating node's branch or restore
    /// entered.
    entering: Option<C>,
    /// The dive below a restored node, `None` in the root's dive.
    dive: Option<Dive<C>>,
}

impl<C> Default for Frontier<C> {
    fn default() -> Self {
        Self {
            nodes: Vec::new(),
            free: Vec::new(),
            root: None,
            root_mark: None,
            pending: None,
            entering: None,
            dive: None,
        }
    }
}

/// A dive that a restore started.
#[derive(Debug)]
struct Dive<C> {
    /// The parked node that the restored node, the dive's base, is a child
    /// of.
    parent: ParkedId,
    /// The base's decisions.
    path: Vec<Decision>,
    /// The base's bound, which the open list held.
    bound: C,
    /// The bound that DFS raised every branch bound of the dive to, the
    /// larger of the base's bound and its c₀, once the base opens.
    floor: Option<C>,
    /// The base's clause ¬P, once a branch that only the floor pruned needs
    /// it.
    floor_clause: Option<ConstraintId>,
}

/// How a parked node derives its D again.
#[derive(Debug)]
enum Derivation {
    /// The root keeps its D.
    Live(ConstraintId),
    /// The terms that take its parent's D to the node's.
    FromParent(Vec<(ConstraintId, u128)>),
    /// The terms that take the root's D to the node's, for the base of a
    /// dive.
    FromRoot(Vec<(ConstraintId, u128)>),
}

/// An open node that a suspended dive left, without its D.
#[derive(Debug)]
struct Parked<C> {
    parent: Option<ParkedId>,
    /// The last decision of its path, `None` at the root.
    decision: Option<Decision>,
    /// The bound of its region, `None` at the root.
    bound: Option<C>,
    /// Its c₀ when it opened.
    constant: C,
    derivation: Derivation,
    /// The clauses of its removals, which its descendants' D and clauses
    /// rest on.
    clauses: Vec<ConstraintId>,
    /// The clauses of its closed and pruned children.
    nogoods: Vec<Nogood>,
    /// The bounds of its branches, which the order checks read, `None`
    /// when nothing checks them.
    bounds: Option<BranchBounds>,
    /// The hints that refute every option of the node it branched on.
    exactly_one: Vec<ConstraintId>,
    /// Its branches in the open list.
    open: usize,
    /// Its restored or parked children whose clause is pending.
    in_progress: usize,
    /// Whether HBFS discarded one of its branches.
    is_discarded: bool,
    /// Its parked children.
    children: Vec<(Decision, ParkedId)>,
}

impl<C> Parked<C> {
    /// Returns whether every branch of the node is closed.
    fn is_closed(&self) -> bool {
        self.open == 0 && self.in_progress == 0 && !self.is_discarded
    }
}

/// A parked node on the closing walk's path, with its D and C derived again.
struct Walked {
    id: ParkedId,
    derived: Held,
    bound_step: ConstraintId,
    /// The parked children still to walk.
    pending: Vec<ParkedId>,
    /// The decisions of the children that the walk enters, whose clauses
    /// the node's refutation rests on.
    entered: Vec<Decision>,
    /// The clauses of the walked children.
    refuted: Vec<ConstraintId>,
}

impl<C: LoggedCost> Frontier<C> {
    /// Keeps `bound` for the node that the next `Open` pushes.
    pub(super) fn enter(&mut self, bound: C) {
        self.entering = Some(bound);
    }

    /// Notes the `Open` of a node with c₀ `constant` at trail point `mark`,
    /// which is the dive's first if `is_first`, and returns the bound of the
    /// region it entered.
    pub(super) fn open(&mut self, is_first: bool, constant: C, mark: Mark) -> Option<C> {
        if is_first {
            match &mut self.dive {
                Some(dive) => dive.floor = Some(dive.bound.max(constant)),
                None => self.root_mark = Some(mark),
            }
        }
        self.entering.take()
    }

    /// Ends the restored dive whose base ended, and returns the base's
    /// parent, or `None` in the root's dive.
    pub(super) fn end_dive(&mut self) -> Option<ParkedId> {
        self.dive.take().map(|dive| dive.parent)
    }

    fn node(&self, id: ParkedId) -> &Parked<C> {
        self.nodes[id].as_ref().expect("a parked node stays until it closes")
    }

    fn node_mut(&mut self, id: ParkedId) -> &mut Parked<C> {
        self.nodes[id].as_mut().expect("a parked node stays until it closes")
    }

    fn insert(&mut self, parked: Parked<C>) -> ParkedId {
        match self.free.pop() {
            Some(id) => {
                self.nodes[id] = Some(parked);
                id
            }
            None => {
                self.nodes.push(Some(parked));
                self.nodes.len() - 1
            }
        }
    }

    /// Takes the closed node `id` out of the tree.
    fn remove(&mut self, id: ParkedId) -> Parked<C> {
        let parked = self.nodes[id].take().expect("a parked node closes once");
        self.free.push(id);
        match parked.parent {
            Some(parent) => self.node_mut(parent).children.retain(|&(_, child)| child != id),
            None => self.root = None,
        }
        parked
    }

    fn link(&mut self, parent: ParkedId, child: ParkedId) {
        let decision = self.node(child).decision.expect("a child has a decision");
        self.node_mut(child).parent = Some(parent);
        self.node_mut(parent).children.push((decision, child));
    }

    /// Returns the parked node at `path`. Every proper prefix of an open
    /// node's path is one.
    fn find(&self, path: &[Decision]) -> ParkedId {
        let mut id = self.root.expect("an open node's ancestors are parked");
        for decision in path {
            id = self
                .node(id)
                .children
                .iter()
                .find(|(child, _)| child == decision)
                .expect("an open node's ancestors are parked")
                .1;
        }
        id
    }

    /// Returns the decisions of the parked node `id`.
    fn path(&self, mut id: ParkedId) -> Vec<Decision> {
        let mut path = Vec::new();
        while let Some(decision) = self.node(id).decision {
            path.push(decision);
            id = self.node(id).parent.expect("a node below the root has a parent");
        }
        path.reverse();
        path
    }

    /// Returns the root's D, which each restored node starts from.
    fn root_derived(&self) -> ConstraintId {
        let root = self.root.expect("a restore follows the root's park");
        match self.node(root).derivation {
            Derivation::Live(id) => id,
            Derivation::FromParent(_) | Derivation::FromRoot(_) => unreachable!("the root keeps its D"),
        }
    }
}

impl<W: Write, C: LoggedCost> State<'_, W, C> {
    /// Parks the top frame, which a suspended dive leaves.
    pub(super) fn park(&mut self) -> Result<(), ProofError> {
        let frame = self.frames.pop().expect("a park follows its open");
        self.park_frame(frame)
    }

    /// Turns `frame`, popped from the top, into a parked node. It keeps its
    /// clauses and exactly-one hints, and the terms of its D, which it
    /// deletes along with its C unless it is the root. The frame parked just
    /// before is its child, and the dive's base is the child of the node
    /// that the dive restored below.
    fn park_frame(&mut self, frame: Frame<C>) -> Result<(), ProofError> {
        self.undo_to(frame.mark);
        let exactly_one = self.exactly_one_hints(frame.branched);
        let bounds = (C::CHECKS_ORDER || cfg!(debug_assertions))
            .then(|| self.branch_bounds(frame.branched, frame.constant))
            .transpose()?;
        let frontier = self.frontier.as_mut().expect("only HBFS parks");
        let is_first = self.frames.is_empty();
        let is_root = is_first && frontier.dive.is_none();
        let mut scope: Scope = frame.scope;
        let mut stale: Vec<ConstraintId> = scope.forget_bound_step().into_iter().collect();
        let terms = scope
            .recorded
            .take()
            .expect("HBFS records D's terms")
            .into_iter()
            .collect();
        let derivation = if is_root {
            Derivation::Live(scope.derived().id)
        } else {
            stale.extend(scope.derived().owned_id());
            if is_first {
                Derivation::FromRoot(terms)
            } else {
                Derivation::FromParent(terms)
            }
        };
        self.proof.delete(stale)?;
        let id = frontier.insert(Parked {
            parent: None,
            decision: frame.decision,
            bound: frame.bound,
            constant: frame.constant,
            derivation,
            clauses: scope.clauses,
            nogoods: frame.nogoods,
            bounds,
            exactly_one,
            open: frame.suspended,
            in_progress: usize::from(frontier.pending.is_some()),
            is_discarded: false,
            children: Vec::new(),
        });
        if let Some(child) = frontier.pending.take() {
            frontier.link(id, child);
        }
        if !is_first {
            frontier.pending = Some(id);
        } else if let Some(dive) = frontier.dive.take() {
            frontier.link(dive.parent, id);
        } else {
            frontier.root = Some(id);
        }
        Ok(())
    }

    /// Starts the restored node that applies `decision` below the parked
    /// node at `prefix`, with bound `bound`, from the root: the log undoes to
    /// the root, and the replay's kernel events derive the node's D and
    /// clauses as for a branch.
    pub(super) fn restore(&mut self, prefix: &[Decision], decision: Decision, bound: C) {
        debug_assert!(
            self.node.is_none() && self.frames.is_empty(),
            "a restore starts a new dive"
        );
        let frontier = self.frontier.as_mut().expect("only HBFS restores");
        let parent = frontier.find(prefix);
        let node = frontier.node_mut(parent);
        node.open -= 1;
        node.in_progress += 1;
        let mut path = prefix.to_vec();
        path.push(decision);
        frontier.dive = Some(Dive {
            parent,
            path: path.clone(),
            bound,
            floor: None,
            floor_clause: None,
        });
        frontier.entering = Some(bound);
        let root_mark = frontier.root_mark.expect("the root opened");
        let root_derived = frontier.root_derived();
        self.undo_to(root_mark);
        self.node = Some(Scope::new(Held::shared(root_derived), true));
        self.path = path;
    }

    /// Notes that HBFS discarded a branch of the parked node at `prefix`,
    /// which the closing walk covers when the solve ends.
    pub(super) fn discard(&mut self, prefix: &[Decision]) {
        let frontier = self.frontier.as_mut().expect("only HBFS discards");
        let parent = frontier.find(prefix);
        let node = frontier.node_mut(parent);
        node.open -= 1;
        node.is_discarded = true;
    }

    /// Keeps the clause `nogood` of a child of the parked node `id`, and
    /// closes the node if that was its last branch: its clause ¬P follows
    /// from its children's clauses and exactly-one alone. The closes cascade
    /// towards the root, whose clause ends the proof.
    pub(super) fn hand_to_parked(&mut self, mut id: ParkedId, mut nogood: Nogood) -> Result<(), ProofError> {
        loop {
            let frontier = self.frontier.as_mut().expect("only HBFS parks");
            let node = frontier.node_mut(id);
            node.nogoods.push(nogood);
            node.in_progress -= 1;
            if !node.is_closed() {
                return Ok(());
            }
            let path = frontier.path(id);
            let node = frontier.remove(id);
            let hints: Vec<ConstraintId> = clauses(&node.nogoods).chain(node.exactly_one.iter().copied()).collect();
            let refuted = self.proof.rup_hinted(refutation(&path), 1, hints)?;
            self.proof
                .delete(node.clauses.into_iter().chain(clauses(&node.nogoods)))?;
            match (node.parent, node.decision) {
                (Some(parent), Some(decision)) => {
                    id = parent;
                    nogood = Nogood {
                        decision,
                        clause: refuted,
                    };
                }
                _ => {
                    self.end_proof(refuted);
                    return Ok(());
                }
            }
        }
    }

    /// Derives the clause of the branch `decision` of the top frame at
    /// `path`, which the top `top` pruned, and keeps it with the frame's
    /// children's clauses: from the frame's C, or from the floor clause if
    /// the dive's floor reached the top.
    pub(super) fn refute_pruned(&mut self, path: &[Decision], decision: Decision, top: C) -> Result<(), ProofError> {
        let mark = self.frames.last().expect("a pruned branch leaves an open node").mark;
        self.undo_to(mark);
        let frontier = self.frontier.as_ref().expect("only HBFS refutes a prune");
        let is_floor = frontier
            .dive
            .as_ref()
            .and_then(|dive| dive.floor)
            .is_some_and(|floor| floor >= top);
        let hints = if is_floor {
            vec![self.floor_clause(top)?]
        } else {
            let solution = self.solution_at(top);
            require_order::<C>("a pruned branch's bound reached the top", || {
                let frame = self.frames.last().expect("a pruned branch leaves an open node");
                let bounds = self.branch_bounds(frame.branched, frame.constant)?;
                bounds.reaches(decision, self.scaled_top(solution)?)
            })?;
            let frame = self.frames.last_mut().expect("a pruned branch leaves an open node");
            let mut hints = vec![frame.scope.derive_bound_step(&mut self.proof, solution, self.scale)?];
            if let Decision::Remove { node, .. } = decision {
                hints.extend(self.exactly_one_hints(node));
            }
            hints
        };
        let clause = refutation(path).chain(refutation(slice::from_ref(&decision)));
        let refuted = self.proof.rup_hinted(clause, 1, hints)?;
        self.frames
            .last_mut()
            .expect("a pruned branch leaves an open node")
            .nogoods
            .push(Nogood {
                decision,
                clause: refuted,
            });
        Ok(())
    }

    /// Returns the clause ¬P of the dive's base, which the base keeps, and
    /// derives it the first time: from the base's C if its c₀ reached the
    /// top `top`, or else through the ancestor whose bound did.
    fn floor_clause(&mut self, top: C) -> Result<ConstraintId, ProofError> {
        let frontier = self.frontier.as_ref().expect("only HBFS has a floor");
        let dive = frontier.dive.as_ref().expect("a floor belongs to a restored dive");
        if let Some(clause) = dive.floor_clause {
            return Ok(clause);
        }
        let solution = self.solution_at(top);
        let base = self.frames.first().expect("the dive's base is open");
        let base_reaches = base.constant >= top;
        if base_reaches {
            require_order::<C>("the dive base's c₀ reached the top", || {
                Ok(self.encoding.try_scalar(base.constant)? >= self.scaled_top(solution)?)
            })?;
        }
        let base = self.frames.first_mut().expect("the dive's base is open");
        let (hints, temporary) = if base_reaches {
            (
                vec![base.scope.derive_bound_step(&mut self.proof, solution, self.scale)?],
                Vec::new(),
            )
        } else {
            self.refute_through_ancestors(top, solution)?
        };
        let dive = self
            .frontier
            .as_mut()
            .and_then(|frontier| frontier.dive.as_mut())
            .expect("a floor belongs to a restored dive");
        let clause = self.proof.rup_hinted(refutation(&dive.path), 1, hints)?;
        self.proof.delete(temporary)?;
        dive.floor_clause = Some(clause);
        self.frames[0].scope.clauses.push(clause);
        Ok(clause)
    }

    /// Returns the hints of the dive base's clause ¬P when an ancestor
    /// justifies the floor, and the constraints to delete after it. From the
    /// root down, it derives each parked ancestor's D again, until the
    /// first whose c₀ or whose child on the path has a bound at the top
    /// `top`. Its C then refutes the path: the larger bounds above it reach
    /// no further, so the child's bound is its c₀ plus the residual, not the
    /// floor of its dive.
    fn refute_through_ancestors(
        &mut self,
        top: C,
        solution: LoggedSolution,
    ) -> Result<(Vec<ConstraintId>, Vec<ConstraintId>), ProofError> {
        let frontier = self.frontier.as_ref().expect("only HBFS has a floor");
        let dive = frontier.dive.as_ref().expect("a floor belongs to a restored dive");
        let mut chain = Vec::new();
        let mut next = Some(dive.parent);
        while let Some(id) = next {
            chain.push(id);
            next = frontier.node(id).parent;
        }
        chain.reverse();
        let root_derived = frontier.root_derived();
        let mut derived = Held::shared(root_derived);
        for (index, &id) in chain.iter().enumerate() {
            let node = frontier.node(id);
            let next = derive_again(&mut self.proof, &node.derivation, derived.id, root_derived)?;
            // A node without terms shares its parent's D, which stays.
            if next.id != derived.id {
                self.proof.delete(derived.owned_id())?;
                derived = next;
            }
            let (bound, decision) = match chain.get(index + 1) {
                Some(&child) => {
                    let child = frontier.node(child);
                    (child.bound, child.decision)
                }
                None => (Some(dive.bound), dive.path.last().copied()),
            };
            let bound = bound.expect("a child has a bound");
            if node.constant < top && bound < top {
                continue;
            }
            let decision_reaches = node.constant < top;
            require_order::<C>("an ancestor's c₀ or its child's bound reached the top", || {
                let folded_top = self.scaled_top(solution)?;
                if !decision_reaches {
                    return Ok(self.encoding.try_scalar(node.constant)? >= folded_top);
                }
                let bounds = node.bounds.as_ref().expect("checked nodes keep their bounds");
                bounds.reaches(decision.expect("a child has a decision"), folded_top)
            })?;
            let bound_step = self.proof.pol(&Pol::from(derived.id).plus(solution.id))?;
            let mut hints = vec![bound_step];
            if node.constant < top
                && let Some(Decision::Remove { .. }) = decision
            {
                hints.extend(&node.exactly_one);
            }
            let temporary = iter::once(bound_step).chain(derived.owned_id()).collect();
            return Ok((hints, temporary));
        }
        unreachable!("the base's bound reached the top, so an ancestor's did")
    }

    /// Closes what the parked tree holds when the solve ends, if anything:
    /// the discarded branches of an exhausted solve, or, for a stopped solve
    /// whose reported lower bound exceeds the root bound, every branch not
    /// yet closed, which the conclusion then reads that bound from.
    pub(super) fn conclude_frontier<V>(&mut self, outcome: &Outcome<C, Assignment, V>) -> Result<(), ProofError> {
        match outcome {
            Outcome::Optimal { .. } | Outcome::Infeasible => {
                let solution = self.solution.expect("only an incumbent's bound discards");
                let hint = self.close_parked(checked::sub(solution.cost, self.offset)?, solution.id, None)?;
                self.end_proof(hint);
            }
            Outcome::Feasible { .. } | Outcome::Unknown { .. } => {
                let RootEnd::Bound { lower: root, .. } = self.end else {
                    return Ok(());
                };
                // A lexicographic bound folds to no bound that the walk's
                // checks could rest on, so the proof keeps the root's bound,
                // as the module documentation says.
                if C::CHECKS_ORDER {
                    return Ok(());
                }
                let lower = outcome
                    .bound()
                    .map(|bound| self.encoding.try_scalar(bound))
                    .transpose()?;
                let Some(lower) = lower.filter(|&lower| lower > root) else {
                    return Ok(());
                };
                debug_assert!(self.node.is_none(), "a search stops between nodes");
                while let Some(frame) = self.frames.pop() {
                    self.park_frame(frame)?;
                }
                let hint = self.conclude_stopped(lower)?;
                self.end = RootEnd::Bound { lower, hint };
            }
        }
        Ok(())
    }

    /// Derives objective ≥ `lower` for a stopped solve and returns its id.
    ///
    /// With the objective Σc·l + K, the guard `lb` comes in by two `red`
    /// steps: B, M′·lb + Σc·l ≥ `lower` − K, and A, M·~lb − Σc·l ≥ 1 −
    /// `lower` + K, whose weights make each true when its literal is.
    /// A with lb true is the bound objective ≤ `lower` − 1, under which the
    /// closing walk derives the unit ~lb, and B plus M′ times it is the
    /// objective's bound.
    fn conclude_stopped(&mut self, lower: i128) -> Result<ConstraintId, ProofError> {
        let objective: Vec<(i128, Literal<Variable>)> = self.encoding.objective().collect();
        let degree = checked::sub(lower, self.encoding.objective_constant())?;
        let negative = checked::sum(objective.iter().map(|&(cost, _)| cost.min(0)))?;
        let positive = checked::sum(objective.iter().map(|&(cost, _)| cost.max(0)))?;
        let guard_weight = checked::sub(degree, negative)?.max(1);
        let bound_weight = checked::sub(checked::add(positive, 1)?, degree)?.max(1);
        let negated = objective
            .iter()
            .map(|&(cost, literal)| Ok((checked::neg(cost)?, literal)))
            .collect::<Result<Vec<_>, ProofError>>()?;
        let guard = Literal::negative(Variable::Bound);
        let reached = self.proof.red(
            iter::once((guard_weight, Literal::positive(Variable::Bound))).chain(objective),
            degree,
            [(Variable::Bound, Image::True)],
        )?;
        let bounded = self.proof.red(
            iter::once((bound_weight, guard)).chain(negated),
            checked::sub(1, degree)?,
            [(Variable::Bound, Image::False)],
        )?;
        let unit = self.close_parked(checked::sub(lower, self.offset)?, bounded, Some(guard))?;
        Ok(self
            .proof
            .pol(&Pol::from(reached).plus(Pol::from(unit).times(guard_weight.unsigned_abs())))?)
    }

    /// Derives the clause ¬P ∨ `guard` of the parked root, the empty clause
    /// without a guard, under the bound constraint `bound`, which reads
    /// objective ≤ offset + `top` − 1 with the guard false, and returns its
    /// id.
    ///
    /// The walk goes down from the root, and derives each node's D again and
    /// its C, D plus `bound`. A node whose c₀ reaches `top` is refuted by its
    /// C. Otherwise it walks the parked children whose bound is below `top`,
    /// and refutes the node from its C, its children's clauses and
    /// exactly-one. Its C covers every other branch, open, discarded,
    /// unexplored or parked: the walk reached the node through bounds below
    /// `top`, so the floor of its dive is below `top` too, and a branch whose
    /// bound reaches `top` has a child bound that does.
    fn close_parked(
        &mut self,
        top: i128,
        bound: ConstraintId,
        guard: Option<Literal<Variable>>,
    ) -> Result<ConstraintId, ProofError> {
        let frontier = self.frontier.take().expect("only HBFS parks");
        let proof = &mut self.proof;
        let encoding = self.encoding;
        let root = frontier.root.expect("the root is parked");
        let root_derived = frontier.root_derived();
        let mut path = Vec::new();
        let enter = |proof: &mut ProofWriter<W>,
                     id: ParkedId,
                     parent: ConstraintId,
                     path: &[Decision]|
         -> Result<Result<Walked, ConstraintId>, ProofError> {
            let node = frontier.node(id);
            let derived = derive_again(proof, &node.derivation, parent, root_derived)?;
            let bound_step = proof.pol(&Pol::from(derived.id).plus(bound))?;
            if encoding.try_scalar(node.constant)? >= top {
                let refuted = proof.rup_hinted(guarded(path, guard), 1, [bound_step])?;
                proof.delete(iter::once(bound_step).chain(derived.owned_id()))?;
                return Ok(Err(refuted));
            }
            let mut pending = Vec::new();
            let mut entered = Vec::new();
            for &(decision, child) in &node.children {
                if let Some(bound) = frontier.node(child).bound
                    && encoding.try_scalar(bound)? < top
                {
                    pending.push(child);
                    entered.push(decision);
                }
            }
            Ok(Ok(Walked {
                id,
                derived,
                bound_step,
                pending,
                entered,
                refuted: Vec::new(),
            }))
        };
        let mut stack = match enter(proof, root, root_derived, &path)? {
            Ok(walked) => vec![walked],
            Err(refuted) => return Ok(refuted),
        };
        loop {
            let walked = stack.last_mut().expect("the walk ends at the root");
            if let Some(child) = walked.pending.pop() {
                let parent = walked.derived.id;
                path.push(frontier.node(child).decision.expect("a child has a decision"));
                match enter(proof, child, parent, &path)? {
                    Ok(walked) => stack.push(walked),
                    Err(refuted) => {
                        path.pop();
                        walked.refuted.push(refuted);
                    }
                }
                continue;
            }
            let walked = stack.pop().expect("the walk ends at the root");
            let node = frontier.node(walked.id);
            require_order::<C>("the walk refutes every branch of a walked node", || {
                let bounds = node.bounds.as_ref().expect("checked nodes keep their bounds");
                let covered: Vec<Decision> = node
                    .nogoods
                    .iter()
                    .map(|nogood| nogood.decision)
                    .chain(walked.entered.iter().copied())
                    .collect();
                bounds.are_refuted(top, &covered)
            })?;
            let hints = iter::once(walked.bound_step)
                .chain(clauses(&node.nogoods))
                .chain(walked.refuted)
                .chain(node.exactly_one.iter().copied());
            let refuted = proof.rup_hinted(guarded(&path, guard), 1, hints)?;
            let done = iter::once(walked.bound_step)
                .chain(walked.derived.owned_id())
                .chain(node.clauses.iter().copied())
                .chain(clauses(&node.nogoods));
            proof.delete(done)?;
            match stack.last_mut() {
                Some(parent) => {
                    path.pop();
                    parent.refuted.push(refuted);
                }
                None => return Ok(refuted),
            }
        }
    }
}

/// Returns the clause ¬P of `path`, with `guard` if there is one.
fn guarded(
    path: &[Decision],
    guard: Option<Literal<Variable>>,
) -> impl Iterator<Item = (i128, Literal<Variable>)> + '_ {
    refutation(path).chain(guard.map(|literal| (1, literal)))
}

/// Derives a parked node's D again from `derivation`, its parent's D `parent`
/// and the root's D `root`.
fn derive_again(
    proof: &mut ProofWriter<impl Write>,
    derivation: &Derivation,
    parent: ConstraintId,
    root: ConstraintId,
) -> io::Result<Held> {
    let (terms, from) = match derivation {
        Derivation::Live(id) => return Ok(Held::shared(*id)),
        Derivation::FromParent(terms) => (terms, parent),
        Derivation::FromRoot(terms) => (terms, root),
    };
    if terms.is_empty() {
        return Ok(Held::shared(from));
    }
    // As in a node's own D, the dense D goes last.
    let sum = Pol::sum(terms.iter().copied().chain(iter::once((from, 1))));
    Ok(Held::owned(proof.pol(&sum)?))
}
