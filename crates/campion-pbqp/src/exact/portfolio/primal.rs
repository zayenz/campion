//! Primal workers of a portfolio: local search, LNS and fusion, which share
//! the incumbent and the control with branch and bound.
//!
//! A primal worker offers each solution it reports to the shared incumbent,
//! which prices it with the checker, and reads the incumbent back at its own
//! points: a descent at each restart, LNS before each repair and fusion once
//! a round. It stops when the control does: each of its stages asks the
//! control whether to go on before it starts and at bounded points inside,
//! as [`local_search::solve_shared`](crate::local_search::solve_shared),
//! [`lns::solve_shared`](crate::lns::solve_shared) and
//! [`fusion::solve_shared`](crate::fusion::solve_shared) list. Its repair
//! nodes count towards the summed node limit; local-search moves do not,
//! since they are no search nodes. It never proves: it reports `Feasible` or
//! `Unknown` without a bound, so that only complete search ends a solve as
//! optimal.

use std::cell::Cell;
use std::ops::ControlFlow;
use std::sync::Arc;

use campion_core::{Limits, Outcome, Report, Statistics};

use crate::exact::{ExactCost, Inputs, Observer, Searched, satisfies};
use crate::model::{Assignment, Instance};
use crate::search::dfs::IncumbentView;
use crate::search::events::SearchObserver;
use crate::search::{Control, Decision, Incumbent, Solution};
use crate::working::WorkerId;

/// The incumbent and control that a primal worker shares with the others,
/// and the repair nodes it added to the control.
pub(crate) struct Shared<'a, C: ExactCost> {
    incumbent: &'a Incumbent<C, usize>,
    control: &'a Control<'a>,
    nodes: Cell<u64>,
}

impl<'a, C: ExactCost> Shared<'a, C> {
    pub(crate) fn new(incumbent: &'a Incumbent<C, usize>, control: &'a Control<'a>) -> Self {
        Self {
            incumbent,
            control,
            nodes: Cell::new(0),
        }
    }

    /// Returns the shared control.
    pub(crate) fn control(&self) -> &'a Control<'a> {
        self.control
    }

    /// Returns the limits that the control still allows, or `None` once it
    /// must stop.
    pub(crate) fn remaining(&self) -> Option<Limits> {
        (!self.control.must_stop()).then(|| Limits {
            nodes: self.control.nodes_left(),
            time: self.control.time_left(),
        })
    }

    /// Counts `nodes` repair nodes towards the summed node limit.
    pub(crate) fn add_nodes(&self, nodes: u64) {
        self.control.add_nodes(nodes);
        self.nodes.set(self.nodes.get() + nodes);
    }

    /// Returns the incumbent's solution if its epoch differs from `seen`,
    /// and sets `seen` to it.
    pub(crate) fn newer_best(&self, seen: &mut u64) -> Option<Arc<Solution<C, usize>>> {
        let epoch = self.incumbent.epoch();
        if epoch == *seen {
            return None;
        }
        *seen = epoch;
        self.incumbent.best()
    }
}

/// Runs the primal `search` as `worker` of a portfolio, sharing `incumbent`
/// and `control`, offers its solutions that satisfy the assumptions of
/// `inputs`, which primal searches ignore, and reports to `observer` the
/// ones the incumbent accepts as improvements.
pub(crate) fn run<C: ExactCost, O: SearchObserver<C>>(
    instance: &Instance<C>,
    worker: WorkerId,
    inputs: &Inputs,
    incumbent: &Incumbent<C, usize>,
    control: &Control,
    observer: &mut O,
    search: impl FnOnce(&Shared<'_, C>, &mut dyn Observer<C>) -> Report<C, Assignment>,
) -> Searched<C> {
    let shared = Shared::new(incumbent, control);
    let mut view = IncumbentView::new(instance, incumbent);
    let mut offer = Offer {
        view: &mut view,
        worker,
        observer,
        assumptions: &inputs.assumptions,
    };
    let report = search(&shared, &mut offer);
    let outcome = match report.outcome {
        Outcome::Optimal { solution, .. } | Outcome::Feasible { solution, .. } => {
            Outcome::Feasible { solution, bound: None }
        }
        Outcome::Infeasible | Outcome::Unknown { .. } => Outcome::Unknown { bound: None },
    };
    Searched {
        report: Report {
            outcome,
            statistics: Statistics {
                nodes: shared.nodes.get(),
                elapsed: report.statistics.elapsed,
            },
        },
        certificate: None,
        components: None,
        nested_splits: None,
        symmetry: None,
    }
}

/// Offers each solution that RN or a primal search reports to the
/// incumbent, as a solution of `worker`, if it satisfies `assumptions`, which
/// those searches ignore. The incumbent prices it with the checker, and an
/// accepted improvement reaches `observer` as a search event. Bounds are
/// dropped: they hold for searches that ignore the assumptions, and only
/// complete search proves.
pub(crate) struct Offer<'v, 'a, C: ExactCost, O> {
    pub(crate) view: &'v mut IncumbentView<'a, C>,
    pub(crate) worker: WorkerId,
    pub(crate) observer: &'v mut O,
    pub(crate) assumptions: &'v [Decision],
}

impl<C: ExactCost, O: SearchObserver<C>> Observer<C> for Offer<'_, '_, C, O> {
    fn on_solution(&mut self, _cost: C, assignment: &[usize]) -> ControlFlow<()> {
        if satisfies(assignment, self.assumptions) {
            self.view.offer(&assignment.to_vec(), self.worker, self.observer);
        }
        ControlFlow::Continue(())
    }
}
