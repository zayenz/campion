//! Hybrid best-first search on a [`SearchState`](super::SearchState)
//! (Allouche et al. 2015, Beldjilali et al. 2022, Algorithm 1).
//!
//! [`run`] interleaves best-first selection with depth-first dives. Each dive
//! is a [`Dfs`] limited to Z backtracks. When it would backtrack once more,
//! the branches still open on its stack go to an [`OpenList`], each as the
//! path that leads to it in a [`PathStore`] and the bound of its region. The
//! search then restores the open node of least bound, ties to the greatest
//! depth and then to the node suspended last, and dives below it.
//!
//! **Restoration.** An open node is rebuilt by batched replay of its path from
//! the root, with no snapshot cache. Its bound becomes the larger of the stored bound and the replayed
//! c₀.
//!
//! **Z.** Z starts at 1. After each dive, it doubles while the decisions
//! replayed by restores exceed 10 % of the search nodes, and halves while
//! they stay under 5 %, within 1 to 2¹⁴: toulbar2's node-count rule.
//!
//! **Lower bounds.** The regions in the open list join the frontier bound of
//! the dive, so the reported bound is the minimum of the incumbent's cost, the
//! least open bound, the bounds on the stack and those of abandoned regions.
//! It is reported only when it rises.

use std::ops::ControlFlow;

use super::board::Board;
use super::dfs::{Dfs, DiveEnd, DiveLimit, End, IncumbentView, Setup, SharedRemoval};
use super::events::SearchObserver;
use super::frontier::{Base, OpenList, OpenNode, PathStore, StoredPrefixes};
use super::ordering::NodeOrder;
use super::{Checkpoint, Control, Decision};
use crate::certificate::Certificate;
use crate::exact::{ExactCost, Searched};
use crate::model::Instance;
use crate::working::Observer;

/// The most backtracks that one dive may make.
const MAX_BACKTRACKS: u64 = 1 << 14;

/// Runs hybrid best-first search on `instance` under `assumptions` within the
/// limits of `control`, and returns the result, whose solution is the incumbent's. The
/// arguments are those of [`dfs::run`](super::dfs::run). With `board`, the
/// search adopts what other workers publish but publishes nothing, since an
/// `Assign` sibling of its dives may wait in the open list.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn run<'a, C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>>(
    instance: &'a Instance<C>,
    setup: Setup,
    order: S,
    assumptions: &[Decision],
    control: &Control,
    view: &mut IncumbentView<'a, C>,
    observer: &mut O,
    kernel: K,
    board: Option<&Board<SharedRemoval<C>>>,
) -> Searched<C> {
    let mut search = Dfs::new(instance, setup, order, assumptions, control, view, observer, kernel);
    if let Some(board) = board {
        search.share(board, false);
    }
    let mut hbfs = Hbfs {
        search,
        paths: PathStore::new(),
        open: OpenList::new(),
        backtrack_limit: BacktrackLimit::new(),
        path: Vec::new(),
        prefixes: StoredPrefixes::new(),
    };
    let (end, certificate) = hbfs.explore();
    let report = hbfs.search.finish(end);
    Searched {
        report,
        certificate,
        components: None,
        nested_splits: None,
        symmetry: None,
    }
}

/// One search, with its open nodes.
struct Hbfs<'s, 'a, C: ExactCost, S, O, K> {
    search: Dfs<'s, 'a, C, S, O, K>,
    paths: PathStore<Decision>,
    open: OpenList<C>,
    backtrack_limit: BacktrackLimit,
    /// The path of the node being restored or discarded.
    path: Vec<Decision>,
    /// The stored prefixes of the current path while a dive is suspended.
    prefixes: StoredPrefixes,
}

/// Z, the backtracks that the next dive may make, adapted to the decisions
/// that restores replay.
#[derive(Debug)]
pub(super) struct BacktrackLimit {
    /// Z.
    limit: u64,
    /// The decisions replayed by restores, which is each restored path's
    /// length.
    recomputed: u64,
}

impl BacktrackLimit {
    /// Z = 1, with nothing replayed yet.
    pub(super) fn new() -> Self {
        Self {
            limit: 1,
            recomputed: 0,
        }
    }

    /// Returns the limit of the next dive.
    pub(super) fn dive_limit(&self) -> DiveLimit {
        DiveLimit::backtracks(self.limit)
    }

    /// Counts the decisions of a restored path of `depth` decisions.
    pub(super) fn count_restore(&mut self, depth: usize) {
        self.recomputed += depth as u64;
    }

    /// Doubles Z while restores replay more than 10 % of the search's
    /// `nodes`, and halves it while they replay less than 5 %, within 1 to
    /// 2¹⁴.
    pub(super) fn adapt(&mut self, nodes: u64) {
        if self.recomputed * 10 > nodes && self.limit < MAX_BACKTRACKS {
            self.limit = (self.limit * 2).min(MAX_BACKTRACKS);
        } else if self.recomputed * 20 < nodes && self.limit >= 2 {
            self.limit /= 2;
        }
    }
}

impl<C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>> Hbfs<'_, '_, C, S, O, K> {
    /// Propagates the root, then dives and restores until no open region is
    /// left or a limit or the observer stops the search. Returns how it ended
    /// and the root certificate.
    fn explore(&mut self) -> (End, Option<Certificate>) {
        let Some(root) = self.search.start() else {
            return (End::BeforeRoot, None);
        };
        let mut base = Base::ROOT;
        loop {
            match self.search.dive(self.backtrack_limit.dive_limit()) {
                DiveEnd::Exhausted => {}
                DiveEnd::Stopped => return (End::Stopped, root.certificate),
                DiveEnd::Suspended => self.suspend(base),
            }
            self.backtrack_limit.adapt(self.search.nodes());
            match self.next_node() {
                ControlFlow::Continue(node) => base = self.restore(&root.checkpoint, node),
                ControlFlow::Break(end) => return (end, root.certificate),
            }
        }
    }

    /// Moves the branches still open on the suspended dive's stack, which
    /// started at `base`, to the open list. Sibling nodes share the stored
    /// prefix of their parent.
    fn suspend(&mut self, base: Base) {
        let depth = self.search.open_depth().expect("a suspended dive has a frame");
        self.prefixes
            .store(&mut self.paths, base, &self.search.path()[base.depth..depth]);
        let (paths, open, prefixes) = (&mut self.paths, &mut self.open, &self.prefixes);
        self.search.suspend(|branch| prefixes.push_open(paths, open, branch));
        self.update_elsewhere();
    }

    /// Takes the open node to restore next, or returns how the search ends:
    /// exhausted when no open node is left or the incumbent's bound prunes
    /// every one, or stopped by a limit or the observer.
    fn next_node(&mut self) -> ControlFlow<End, OpenNode<C>> {
        let Some(least) = self.open.least_bound() else {
            return ControlFlow::Break(End::Exhausted);
        };
        if self.search.is_pruned(least) {
            self.discard_all();
            return ControlFlow::Break(End::Exhausted);
        }
        if self.search.must_stop() {
            return ControlFlow::Break(End::Stopped);
        }
        let node = self.open.pop().expect("the open list has a node");
        self.update_elsewhere();
        ControlFlow::Continue(node)
    }

    /// Drops every open node, each of which the incumbent's bound prunes.
    fn discard_all(&mut self) {
        while let Some(node) = self.open.pop() {
            self.paths.write_path(node.path, &mut self.path);
            self.search.discard(&self.path, node.bound);
        }
        self.update_elsewhere();
    }

    /// Restores `node` from `root`, the root's checkpoint, and returns the
    /// base of the dive below it.
    fn restore(&mut self, root: &Checkpoint, node: OpenNode<C>) -> Base {
        self.backtrack_limit.count_restore(node.depth);
        self.paths.write_path(node.path, &mut self.path);
        self.search.restore(root, &self.path, node.bound);
        self.search.report_lower_bound();
        Base {
            path: Some(node.path),
            depth: node.depth,
        }
    }

    /// Gives the search the least bound of the open list.
    fn update_elsewhere(&mut self) {
        let least = self.open.least_bound().unwrap_or(C::INFINITY);
        self.search.set_elsewhere(least);
    }
}
