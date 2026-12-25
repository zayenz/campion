//! Batched replay of a saved path, guarded by retreat.

use super::{Decision, Outcome, SearchState, StateError, Status};
use crate::propagation::{Engine, PruningTop, Stop};
use crate::working::Observer;

impl<C: PruningTop, Obs: Observer<C>> SearchState<'_, C, Obs> {
    /// Rebuilds the state of `path` under the state's assumptions, pruning
    /// against `upper_bound`, and propagates it once until `stop` says to
    /// stop. It imposes the adopted restrictions after the decisions, as
    /// propagation does.
    ///
    /// Replay starts from the deepest checkpoint that the path extends, whose
    /// state was stable under a cutoff at or above `upper_bound`, and where no
    /// node that a remaining decision targets is eliminated. It undoes past
    /// each checkpoint that does not fit, and so drops it, and rebuilds from
    /// the root if none fits. It never skips a decision. It then applies the
    /// remaining decisions together and runs propagation once, so it may
    /// reach a state that differs from the one incremental search reached.
    /// The same graph at the ancestor, path and upper bound always give the
    /// same result, whatever ran before, even on f64. The
    /// replayed state is a new local history: replay creates no checkpoints,
    /// and the state is at decision level 0 of a new local history, even when
    /// no decision remained, because a batch cannot recover the levels of the
    /// search it repeats. A checkpoint that replay keeps still undoes to its
    /// own level.
    ///
    /// Every event that replay makes the graph emit is marked as
    /// recomputation.
    ///
    /// On a fork, whose root is the point it was taken, the path must extend
    /// the inherited path without deciding a node eliminated then, and the
    /// upper bound must be at most the cutoff in force then. A fork of a
    /// failed state replays nothing. An upper bound above the least adopted
    /// guard is refused, as propagation refuses it. A refused replay leaves the state
    /// unchanged.
    pub(crate) fn replay(&mut self, path: &[Decision], upper_bound: C, stop: Stop) -> Result<Outcome, StateError<C>> {
        if self.status == Status::Partial {
            return Err(StateError::Partial);
        }
        let target: Vec<Decision> = self.assumptions().iter().chain(path).copied().collect();
        self.check_within_root(&target, upper_bound.clone())?;
        self.check_guards(upper_bound.clone())?;
        self.graph.set_recomputing(true);
        let start = self.retreat(&target, upper_bound.clone());
        for &decision in &target[start..] {
            self.impose(decision);
        }
        self.impose_restrictions();
        self.start_local_history();
        // Whether the engine trusts its supports depends on what ran before.
        self.engine.distrust_supports();
        let outcome = self.run(upper_bound, stop);
        self.graph.set_recomputing(false);
        Ok(outcome)
    }

    /// Undoes to the deepest checkpoint from which `target`, assumptions
    /// first, can be replayed under `upper_bound`, dropping every checkpoint
    /// above it, or else rebuilds from the root. Returns how many decisions of
    /// `target` the state then holds.
    ///
    /// Decisions never eliminate nodes, so a target that is live at the
    /// checkpoint stays live while the decisions before it are imposed.
    fn retreat(&mut self, target: &[Decision], upper_bound: C) -> usize {
        let shared = self
            .decisions
            .iter()
            .zip(target)
            .take_while(|(held, wanted)| held == wanted)
            .count();
        while let Some(record) = self.checkpoints.last() {
            let fits = !record.is_failed && record.cutoff >= upper_bound && record.decision_count <= shared;
            let decision_count = record.decision_count;
            if fits {
                self.restore(self.checkpoints.len() - 1);
                let remaining = &target[decision_count..];
                if remaining
                    .iter()
                    .all(|decision| !self.graph.is_eliminated(decision.node()))
                {
                    return decision_count;
                }
            }
            self.checkpoints.pop();
        }
        self.rebuild_from_root();
        self.root.decision_count
    }

    /// Returns an error unless the root can serve `target`, assumptions first,
    /// under `upper_bound`: the root is not failed, its cutoff is at or above
    /// the bound, `target` starts with the decisions it holds, and no later
    /// decision targets a node eliminated there. Every checkpoint lies above
    /// the root, so none can serve what the root cannot. A new state's root
    /// always can.
    fn check_within_root(&self, target: &[Decision], upper_bound: C) -> Result<(), StateError<C>> {
        let root = self.root.clone();
        if root.status == Status::Failed {
            return Err(StateError::Failed);
        }
        if upper_bound > root.cutoff {
            return Err(StateError::RelaxedCutoff { in_force: root.cutoff });
        }
        let Some(remaining) = target.strip_prefix(&self.decisions[..root.decision_count]) else {
            return Err(StateError::OutsideRoot);
        };
        let eliminated_at_root = &self.graph.eliminations()[..root.elimination_count];
        let eliminated_target = remaining
            .iter()
            .map(|decision| decision.node())
            .find(|&node| eliminated_at_root.iter().any(|elimination| elimination.node == node));
        match eliminated_target {
            Some(node) => Err(StateError::Eliminated { node }),
            None => Ok(()),
        }
    }

    /// Returns the state to its root, with the decisions, status, cutoff and
    /// restrictions in force it had there. A new state's root is the point before its assumptions,
    /// where it gets a new engine as at construction. A fork keeps its engine,
    /// whose queues are empty.
    fn rebuild_from_root(&mut self) {
        let root = self.root.clone();
        self.graph.undo_to(root.mark);
        if let Status::Pending { .. } = root.status {
            self.engine = Engine::new(&mut self.graph, self.settings.classes);
        }
        self.decisions.truncate(root.decision_count);
        self.status = root.status;
        self.cutoff = root.cutoff;
        self.restrictions.in_force = root.restrictions_in_force;
    }
}
