//! The events of exact search, and the observer that receives them.
//!
//! Search events are separate from the kernel's [`Event`](crate::working::Event)s,
//! so an observer of the search, such as a callback adapter, does not receive
//! the kernel's traffic of every EPT. A proof logger can implement both
//! observer traits. The observer is a type parameter of the search, so calls to
//! it are statically dispatched, and [`NoObserver`] makes an unobserved solve
//! pay nothing.
//!
//! **Scales.** Path events ([`Open`](SearchEventKind::Open),
//! [`Branch`](SearchEventKind::Branch), [`Prune`](SearchEventKind::Prune),
//! [`Cut`](SearchEventKind::Cut), [`Fail`](SearchEventKind::Fail), [`Leaf`](SearchEventKind::Leaf),
//! [`Close`](SearchEventKind::Close), and the frontier events
//! [`Suspend`](SearchEventKind::Suspend), [`Park`](SearchEventKind::Park),
//! [`Restore`](SearchEventKind::Restore) and
//! [`Discard`](SearchEventKind::Discard)) carry their costs and the upper
//! bound in the normalised scale, like kernel events. [`Solution`](SearchEventKind::Solution)
//! and [`LowerBound`](SearchEventKind::LowerBound) carry costs in the caller's
//! scale, like the result.

use super::Decision;
use crate::model::NodeId;
use crate::working::{NoObserver, WorkerId};

/// Receives every event of a search.
pub(crate) trait SearchObserver<C> {
    fn observe(&mut self, event: SearchEvent<'_, C>);

    /// The root propagated to its fixpoint with `outcome`. The search calls
    /// it once, before the root branches, offers a leaf or fails, and not at
    /// all if it stops before the root propagates. Every kernel event of the
    /// root came before it.
    fn observe_root(&mut self, outcome: RootOutcome) {
        let _ = outcome;
    }

    /// Returns whether the search must stop, as if a limit were reached.
    /// The search asks before each search node.
    fn is_stop_requested(&self) -> bool {
        false
    }
}

/// How the root's propagation to its fixpoint ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RootOutcome {
    /// The root is stable, and the search goes on below it.
    Stable,
    /// Nothing within the root's domains costs less than the upper bound, so
    /// the search ends.
    Failed,
}

impl<C> SearchObserver<C> for NoObserver {
    #[inline]
    fn observe(&mut self, _event: SearchEvent<'_, C>) {}
}

impl<C, O: SearchObserver<C> + ?Sized> SearchObserver<C> for &mut O {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        (**self).observe(event);
    }

    fn observe_root(&mut self, outcome: RootOutcome) {
        (**self).observe_root(outcome);
    }

    fn is_stop_requested(&self) -> bool {
        (**self).is_stop_requested()
    }
}

/// Two observers of one search: each event goes to the first, then to the
/// second, and the search stops when either asks.
impl<C: Clone, A: SearchObserver<C>, B: SearchObserver<C>> SearchObserver<C> for (A, B) {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        self.0.observe(event.clone());
        self.1.observe(event);
    }

    fn observe_root(&mut self, outcome: RootOutcome) {
        self.0.observe_root(outcome);
        self.1.observe_root(outcome);
    }

    fn is_stop_requested(&self) -> bool {
        self.0.is_stop_requested() || self.1.is_stop_requested()
    }
}

/// One event of a search, tagged with the worker that made it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct SearchEvent<'e, C> {
    pub(crate) worker: WorkerId,
    pub(crate) kind: SearchEventKind<'e, C>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum SearchEventKind<'e, C> {
    /// The search node at `path` propagated to a stable state and will
    /// branch on `node`. `constant` is its c₀ and `upper_bound` the bound it
    /// pruned with, both normalised.
    Open {
        path: &'e [Decision],
        node: NodeId,
        constant: C,
        upper_bound: C,
    },
    /// The search applies `decision` below the node at `path`, entering the
    /// region whose lower bound is `bound`. `constant` is the node's c₀ and
    /// `upper_bound` the cutoff in force, all normalised.
    Branch {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    /// The search skips the branch `decision` of the node at `path`,
    /// because the branch's `bound` reached the pruning top of
    /// `upper_bound`, or a restriction shared by another worker covers it.
    /// `constant` is the c₀ the node opened with, all normalised.
    Prune {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    /// The search skips the branch `decision` of the node at `path`, whose
    /// region has lower bound `bound`, normalised, because the path through
    /// it has more discrepancies than the limit allows. The region is left
    /// unexplored, so the node's region is not closed when its `Close`
    /// comes, and neither is any ancestor's.
    Cut {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
    },
    /// Propagation at `path` proved that nothing there costs less than
    /// `upper_bound`, or, at the root, bucket elimination did
    /// ([`Config::bucket_elimination`](crate::exact::Config::bucket_elimination)).
    /// `constant` is c₀ then, both normalised.
    Fail {
        path: &'e [Decision],
        constant: C,
        upper_bound: C,
    },
    /// The search node at `path` is stable with one live option at every
    /// node that is not eliminated, or is the root whose optimum bucket
    /// elimination found, and its solution was offered.
    /// `constant` is its c₀ and `upper_bound` the cutoff after the offer,
    /// both normalised.
    Leaf {
        path: &'e [Decision],
        constant: C,
        upper_bound: C,
    },
    /// Every branch of the node at `path` is closed. `constant` is the c₀
    /// the node opened with and `upper_bound` the cutoff in force, both
    /// normalised.
    Close {
        path: &'e [Decision],
        constant: C,
        upper_bound: C,
    },
    /// The branch `decision` of the node at `path`, whose region has lower
    /// bound `bound`, leaves the node for the open list of a frontier search
    /// without being explored. `constant` is the c₀ the node opened with and
    /// `upper_bound` the cutoff in force, all normalised. The node's `Park`
    /// follows its suspended branches.
    Suspend {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    /// The open node at `path` leaves a suspended dive without a `Close`,
    /// since its region is not closed: its unexplored branches went to the
    /// open list, each with a `Suspend`, and its explored ones closed or
    /// were parked. `constant` is the c₀ the node opened with and
    /// `upper_bound` the cutoff in force, both normalised.
    Park {
        path: &'e [Decision],
        constant: C,
        upper_bound: C,
    },
    /// A frontier search takes the open node that applies `decision` below
    /// `path`, with lower bound `bound`, and rebuilds its state from the root.
    /// The rebuild is the node's one counted search node, and it ends like a
    /// branch: with `Open`, `Fail` or `Leaf`, or abandoned. `upper_bound` is
    /// the cutoff in force, all normalised.
    Restore {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
        upper_bound: C,
    },
    /// A frontier search drops the open node that applies `decision` below
    /// `path`, because its `bound` reached the pruning top of `upper_bound`,
    /// all normalised.
    Discard {
        path: &'e [Decision],
        decision: Decision,
        bound: C,
        upper_bound: C,
    },
    /// A restarting search abandons every node still open, without a
    /// `Close` or `Park`, undoes to the root and opens the root again, so
    /// that its next path event is the root's `Open`. The new run starts
    /// with no clause of the abandoned one.
    Restart,
    /// The search found a solution that improved on every solution it
    /// reported before, and the incumbent accepted it. `cost` is in the
    /// caller's scale.
    Solution { cost: C, assignment: &'e [usize] },
    /// The optimum is at least `bound`, in the caller's scale, which is
    /// higher than every bound reported before.
    LowerBound { bound: C },
}

/// Keeps every search event it receives, with the borrowed data copied.
#[cfg(test)]
#[derive(Debug)]
pub(crate) struct SearchRecorder<C>(pub(crate) Vec<RecordedSearch<C>>);

#[cfg(test)]
impl<C> Default for SearchRecorder<C> {
    fn default() -> Self {
        Self(Vec::new())
    }
}

/// A search event that a [`SearchRecorder`] kept.
#[cfg(test)]
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum RecordedSearch<C> {
    Open {
        path: Vec<Decision>,
        node: NodeId,
        constant: C,
        upper_bound: C,
    },
    Branch {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    Prune {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    Cut {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
    },
    Fail {
        path: Vec<Decision>,
        constant: C,
        upper_bound: C,
    },
    Leaf {
        path: Vec<Decision>,
        constant: C,
        upper_bound: C,
    },
    Close {
        path: Vec<Decision>,
        constant: C,
        upper_bound: C,
    },
    Suspend {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
        constant: C,
        upper_bound: C,
    },
    Park {
        path: Vec<Decision>,
        constant: C,
        upper_bound: C,
    },
    Restore {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
        upper_bound: C,
    },
    Discard {
        path: Vec<Decision>,
        decision: Decision,
        bound: C,
        upper_bound: C,
    },
    Solution {
        cost: C,
        assignment: Vec<usize>,
    },
    LowerBound {
        bound: C,
    },
    Restart,
}

#[cfg(test)]
impl<C: Clone> SearchObserver<C> for SearchRecorder<C> {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        self.0.push(match event.kind {
            SearchEventKind::Open {
                path,
                node,
                constant,
                upper_bound,
            } => RecordedSearch::Open {
                path: path.to_vec(),
                node,
                constant,
                upper_bound,
            },
            SearchEventKind::Branch {
                path,
                decision,
                bound,
                constant,
                upper_bound,
            } => RecordedSearch::Branch {
                path: path.to_vec(),
                decision,
                bound,
                constant,
                upper_bound,
            },
            SearchEventKind::Prune {
                path,
                decision,
                bound,
                constant,
                upper_bound,
            } => RecordedSearch::Prune {
                path: path.to_vec(),
                decision,
                bound,
                constant,
                upper_bound,
            },
            SearchEventKind::Cut { path, decision, bound } => RecordedSearch::Cut {
                path: path.to_vec(),
                decision,
                bound,
            },
            SearchEventKind::Fail {
                path,
                constant,
                upper_bound,
            } => RecordedSearch::Fail {
                path: path.to_vec(),
                constant,
                upper_bound,
            },
            SearchEventKind::Leaf {
                path,
                constant,
                upper_bound,
            } => RecordedSearch::Leaf {
                path: path.to_vec(),
                constant,
                upper_bound,
            },
            SearchEventKind::Close {
                path,
                constant,
                upper_bound,
            } => RecordedSearch::Close {
                path: path.to_vec(),
                constant,
                upper_bound,
            },
            SearchEventKind::Suspend {
                path,
                decision,
                bound,
                constant,
                upper_bound,
            } => RecordedSearch::Suspend {
                path: path.to_vec(),
                decision,
                bound,
                constant,
                upper_bound,
            },
            SearchEventKind::Park {
                path,
                constant,
                upper_bound,
            } => RecordedSearch::Park {
                path: path.to_vec(),
                constant,
                upper_bound,
            },
            SearchEventKind::Restore {
                path,
                decision,
                bound,
                upper_bound,
            } => RecordedSearch::Restore {
                path: path.to_vec(),
                decision,
                bound,
                upper_bound,
            },
            SearchEventKind::Discard {
                path,
                decision,
                bound,
                upper_bound,
            } => RecordedSearch::Discard {
                path: path.to_vec(),
                decision,
                bound,
                upper_bound,
            },
            SearchEventKind::Solution { cost, assignment } => RecordedSearch::Solution {
                cost,
                assignment: assignment.to_vec(),
            },
            SearchEventKind::LowerBound { bound } => RecordedSearch::LowerBound { bound },
            SearchEventKind::Restart => RecordedSearch::Restart,
        });
    }
}
