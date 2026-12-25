//! One exact repair under assumptions, shared by LNS and
//! [fusion](crate::fusion): the repair solve, its warm start and the
//! solution-only reporting that the [module documentation](super) describes.

use std::ops::ControlFlow;
use std::time::{Duration, Instant};

use campion_core::{Limits, Outcome, Solution};

use crate::exact::{self, Decision, ExactCost, Inputs, Observer};
use crate::model::{Assignment, Instance};
use crate::propagation::Stop;
use crate::search::events::{RootOutcome, SearchEvent, SearchObserver};
use crate::search::{Control, Incumbent};
use crate::tree_decomposition::TreeDecomposition;
use crate::working::{NoObserver, RangeFault};

/// What one repair solves.
pub(crate) struct Repair<'s, C> {
    /// Decisions that fix or restrict the nodes the repair may not change.
    pub(crate) assumptions: Vec<Decision>,
    /// The solution the repair prunes against, which must satisfy the
    /// assumptions, or `None` to search without one.
    pub(crate) warm_start: Option<&'s Solution<C, Assignment>>,
    /// Whether the search runs RII, for a part of width at most 2.
    pub(crate) rii: bool,
    pub(crate) discrepancy_limit: Option<u64>,
    pub(crate) limits: Limits,
    /// The control of the portfolio that runs the search as a primal worker,
    /// which stops the repair when it stops.
    pub(crate) parent: Option<&'s Control<'s>>,
}

/// How a repair ended.
pub(crate) struct Repaired<C> {
    /// The solution of the repair's outcome, if any.
    pub(crate) solution: Option<Solution<C, Assignment>>,
    /// It ended `Optimal` or `Infeasible`, so it cut no branch.
    pub(crate) exhausted: bool,
    pub(crate) nodes: u64,
    /// The time from the start of the repair to the end of its root's
    /// propagation, or to its end if the root never propagated.
    pub(crate) setup: Duration,
    /// Whether the observer asked to stop, or a range fault stopped the
    /// repair.
    pub(crate) is_stopped: bool,
}

/// Solves `repair` by [`exact::Config::DFS_BAB_WDEG_EDAC`] without an RN
/// seed, and reports to `observer` each solution it finds that is cheaper
/// than `reported`, the cheapest cost reported so far. Its bounds hold only
/// under the assumptions, so none is reported.
///
/// A repair that meets a range fault ([`exact::SolveError::ComponentRange`])
/// ends stopped and without a solution, and passes the fault to the parent
/// control, if any, which stops the portfolio with that error.
pub(crate) fn repair<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    repair: Repair<'_, C>,
    reported: Option<C>,
    observer: &mut O,
) -> Repaired<C> {
    let started = Instant::now();
    let inputs = Inputs {
        assumptions: repair.assumptions,
        warm_start: repair.warm_start.map(|solution| solution.assignment().clone()),
        limits: repair.limits,
        discrepancy_limit: repair.discrepancy_limit,
        ..Inputs::default()
    };
    let config = exact::Config {
        seed: None,
        rii: if repair.rii {
            exact::Rii::Search
        } else {
            exact::Rii::Off
        },
        ..exact::Config::DFS_BAB_WDEG_EDAC
    };
    let mut clock = RootClock {
        root: None,
        parent: repair.parent,
    };
    let mut forward = Forward {
        observer,
        best: reported,
        is_stopped: false,
    };
    let solved = match exact::solve_shared(
        instance,
        config,
        Stop::AtFixpoint,
        &inputs,
        &Incumbent::new(),
        &mut clock,
        &mut forward,
        NoObserver,
    ) {
        Ok(solved) => solved,
        Err(exact::SolveError::ComponentRange { component }) => {
            if let Some(parent) = repair.parent {
                parent.stop_on_range_fault(RangeFault { component });
            }
            return Repaired {
                solution: None,
                exhausted: false,
                nodes: 0,
                setup: clock.root.unwrap_or_else(Instant::now) - started,
                is_stopped: true,
            };
        }
        Err(error) => panic!(
            "the assumptions name options of the instance, the warm start is a solution that satisfies them, and DFS takes a discrepancy limit: {error}"
        ),
    };
    let outcome = solved.report.outcome;
    Repaired {
        exhausted: matches!(outcome, Outcome::Optimal { .. } | Outcome::Infeasible),
        solution: outcome.solution().cloned(),
        nodes: solved.report.statistics.nodes,
        setup: clock.root.unwrap_or_else(Instant::now) - started,
        is_stopped: forward.is_stopped,
    }
}

/// Returns whether `first` precedes `second` in canonical incumbent order:
/// a lower cost, or an equal cost and a lexicographically smaller assignment.
pub(crate) fn precedes<C: ExactCost>(first: &Solution<C, Assignment>, second: &Solution<C, Assignment>) -> bool {
    first.cost() < second.cost() || (first.cost() == second.cost() && first.assignment() < second.assignment())
}

/// Returns whether `decomposition`, restricted to the nodes that `is_freed`
/// marks, has width at most 2.
pub(crate) fn has_width_at_most_two(decomposition: &TreeDecomposition, is_freed: &[bool]) -> bool {
    decomposition
        .bags
        .iter()
        .all(|bag| bag.iter().filter(|node| is_freed[node.index()]).count() <= 3)
}

/// Records when a repair's root finished propagating, and stops the repair
/// when the parent control, if any, stops.
struct RootClock<'c> {
    root: Option<Instant>,
    parent: Option<&'c Control<'c>>,
}

impl<C> SearchObserver<C> for RootClock<'_> {
    fn observe(&mut self, _event: SearchEvent<'_, C>) {}

    fn observe_root(&mut self, _outcome: RootOutcome) {
        self.root = Some(Instant::now());
    }

    fn is_stop_requested(&self) -> bool {
        self.parent.is_some_and(Control::must_stop)
    }
}

/// Passes a repair's solutions that are cheaper than any reported before to
/// the observer of the whole search, and drops its bounds, which hold only
/// under the repair's assumptions. A repair reports a solution of the warm
/// start's cost whose assignment is lexicographically smaller, which is no
/// improvement.
struct Forward<'o, O: ?Sized, C> {
    observer: &'o mut O,
    /// The cost of the cheapest solution reported so far, if any.
    best: Option<C>,
    /// Whether the observer asked to stop.
    is_stopped: bool,
}

impl<C: ExactCost, O: Observer<C> + ?Sized> Observer<C> for Forward<'_, O, C> {
    fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
        if self.best.as_ref().is_some_and(|best| cost >= *best) {
            return ControlFlow::Continue(());
        }
        self.best = Some(cost.clone());
        let flow = self.observer.on_solution(cost, assignment);
        self.is_stopped |= flow.is_break();
        flow
    }
}
