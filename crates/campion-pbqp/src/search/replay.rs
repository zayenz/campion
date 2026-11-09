//! Batched replay of a saved path, guarded by retreat
//! (state-restoration.md §5.4).

use super::{Decision, Outcome, SearchState, StateError, Status};
use crate::propagation::{Engine, PruningTop, Stop};
use crate::working::Observer;

impl<C: PruningTop, Obs: Observer<C>> SearchState<'_, C, Obs> {
    /// Rebuilds the state of `path` under the state's assumptions, pruning
    /// against `upper_bound`, and propagates it once until `stop` says to
    /// stop.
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
    /// replayed state is a new local history: replay creates no checkpoints.
    ///
    /// Every event that replay makes the graph emit is marked as
    /// recomputation.
    pub(crate) fn replay(&mut self, path: &[Decision], upper_bound: C, stop: Stop) -> Result<Outcome, StateError<C>> {
        if self.status == Status::Partial {
            return Err(StateError::Partial);
        }
        let target: Vec<Decision> = self.assumptions().iter().chain(path).copied().collect();
        self.graph.set_recomputing(true);
        let start = self.retreat(&target, upper_bound);
        for &decision in &target[start..] {
            self.impose(decision);
        }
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
        while let Some(&record) = self.checkpoints.last() {
            let fits = !record.is_failed && record.cutoff >= upper_bound && record.decision_count <= shared;
            if fits {
                self.restore(self.checkpoints.len() - 1);
                let remaining = &target[record.decision_count..];
                if remaining
                    .iter()
                    .all(|decision| !self.graph.is_eliminated(decision.node()))
                {
                    return record.decision_count;
                }
            }
            self.checkpoints.pop();
        }
        self.rebuild_from_root();
        0
    }

    /// Returns the state to its root as construction left it, before the
    /// assumptions, with a new engine and no cutoff or decisions.
    fn rebuild_from_root(&mut self) {
        self.graph.undo_to(self.root);
        self.engine = Engine::new(&mut self.graph, self.settings.classes);
        self.decisions.clear();
        self.status = Status::Pending {
            has_empty_domain: false,
        };
        self.cutoff = C::INFINITY;
    }
}
