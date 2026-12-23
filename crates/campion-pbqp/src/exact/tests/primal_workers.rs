//! Tests that a primal worker starts no new stage once the portfolio's
//! control stops, whatever stopped it, and that every solution it published
//! before is complete and checked.
//!
//! The portfolio stops its primal workers only through the shared control:
//! an exact worker that proves, or the last exact worker to finish, calls
//! [`Control::stop`], the coordinator does too when the caller's observer
//! breaks, and the node and time limits are the control's own. These tests
//! drive the control at known events and assert what the worker did before
//! and after, never how long it took.

use std::time::Duration;

use campion_core::Solution as CoreSolution;

use super::portfolios::{Seen, Watcher, large_instance, threads};
use super::*;
use crate::exact::portfolio::primal;
use crate::generators::{Uniform, uniform};
use crate::search::events::{SearchEvent, SearchEventKind, SearchObserver};
use crate::{fusion, lns, local_search};

/// Every primal worker kind, each with seed 0.
fn primal_workers() -> [WorkerKind; 4] {
    let searching = |method| WorkerKind::LocalSearch(local_search::Config { method, seed: 0 });
    [
        searching(local_search::Method::Descent),
        searching(local_search::Method::Tabu),
        WorkerKind::Lns(lns::Config::default()),
        WorkerKind::Fusion(fusion::Config::default()),
    ]
}

/// Keeps the solutions that a primal worker publishes, in order, and applies
/// `at_first` to the control when the first one arrives.
struct Publications<'c> {
    control: &'c Control<'c>,
    at_first: fn(&Control),
    solutions: Vec<(i64, Assignment)>,
}

impl<'c> Publications<'c> {
    fn new(control: &'c Control<'c>, at_first: fn(&Control)) -> Self {
        Self {
            control,
            at_first,
            solutions: Vec::new(),
        }
    }
}

impl SearchObserver<i64> for Publications<'_> {
    fn observe(&mut self, event: SearchEvent<'_, i64>) {
        let SearchEventKind::Solution { cost, assignment } = event.kind else {
            return;
        };
        self.solutions.push((cost, assignment.to_vec()));
        if self.solutions.len() == 1 {
            (self.at_first)(self.control);
        }
    }
}

/// Runs `kind` on `instance` as a primal worker of a portfolio that shares
/// `control` and a fresh incumbent, which publishes to `publications`.
fn run_primal(
    instance: &Instance<i64>,
    kind: WorkerKind,
    control: &Control,
    publications: &mut Publications<'_>,
) -> Report<i64, Assignment> {
    let incumbent = Incumbent::new();
    let inputs = Inputs::default();
    let searched = primal::run(
        instance,
        WorkerId(1),
        &inputs,
        &incumbent,
        control,
        publications,
        |shared, offer| match kind {
            WorkerKind::LocalSearch(config) => local_search::solve_shared(instance, config, shared, offer),
            WorkerKind::Lns(config) => lns::solve_shared(instance, config, shared, offer).report,
            WorkerKind::Fusion(config) => fusion::solve_shared(instance, config, shared, offer).report,
            WorkerKind::Exact(_) => unreachable!("only primal workers run here"),
        },
    );
    searched.report
}

/// Asserts that each solution assigns every node of `instance` and that the
/// checker accepts it at its cost.
fn assert_complete_and_checked<'s>(
    instance: &Instance<i64>,
    solutions: impl IntoIterator<Item = (&'s i64, &'s Assignment)>,
) {
    for (&cost, assignment) in solutions {
        assert_eq!(assignment.len(), instance.node_count());
        let solution = CoreSolution::new(assignment.clone(), cost).expect("a published cost is finite");
        assert_eq!(instance.check(&solution), Ok(()));
    }
}

/// An exact worker that proved, or the last one to finish, stopped the
/// control before the primal worker began; or a time limit of zero has
/// passed; or the caller cancelled the solve. The worker's RN asks the
/// control before its first step, so nothing is published and no repair or
/// fusion runs.
#[test]
fn a_primal_worker_starts_nothing_once_the_control_has_stopped() {
    let instance = large_instance();
    let stopped = Control::new(Limits::default(), CancelSignal::default());
    stopped.stop();
    let zero_time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let timed_out = Control::new(zero_time, CancelSignal::default());
    let cancellation = Cancellation::new();
    cancellation.cancel();
    let cancelled = Control::new(Limits::default(), cancellation.signal());
    for control in [&stopped, &timed_out, &cancelled] {
        for kind in primal_workers() {
            let mut publications = Publications::new(control, |_| {});
            let report = run_primal(&instance, kind, control, &mut publications);
            assert_eq!(publications.solutions, [], "{kind:?}");
            assert_eq!(report.outcome, Outcome::Unknown { bound: None }, "{kind:?}");
            assert_eq!(report.statistics.nodes, 0, "{kind:?}");
        }
    }
}

/// The control stops when the worker publishes its first solution: RN's for
/// fusion and local search, descent's start for LNS. That is where the
/// caller's observer breaks, or where another worker proves or spends the
/// last of the node limit. The worker ends with that solution: it publishes
/// no other, and no repair or fusion starts after it.
#[test]
fn a_primal_worker_ends_at_the_solution_after_which_the_control_stops() {
    const NODE_LIMIT: u64 = 1_000;
    let stops: [fn(&Control); 2] = [|control| control.stop(), |control| control.add_nodes(NODE_LIMIT)];
    let instance = large_instance();
    for at_first in stops {
        for kind in primal_workers() {
            let limits = Limits {
                nodes: Some(NODE_LIMIT),
                ..Limits::default()
            };
            let control = Control::new(limits, CancelSignal::default());
            let mut publications = Publications::new(&control, at_first);
            let report = run_primal(&instance, kind, &control, &mut publications);

            let [(cost, assignment)] = publications.solutions.as_slice() else {
                panic!("{kind:?} published {:?}", publications.solutions);
            };
            assert_complete_and_checked(&instance, [(cost, assignment)]);
            let kept = report.outcome.solution().map(CoreSolution::cost);
            assert_eq!(kept, Some(*cost), "{kind:?}");
            assert_eq!(report.statistics.nodes, 0, "{kind:?}");
        }
    }
}

/// A small instance that branch and bound proves in a few nodes.
fn small_instance() -> Instance<i64> {
    let parameters = Uniform {
        nodes: 12,
        max_options: 3,
        edge_percent: 40,
        forbidden_percent: 0,
        max_magnitude: 50,
    };
    uniform(&parameters, 3, |draw| draw).unwrap()
}

/// The primal portfolio ends once its one exact worker has finished: when it
/// proves the optimum of a small instance, and when a discrepancy limit of 0
/// ends it on a larger one after one dive without a proof. Every solution
/// the caller heard of is complete and checked.
#[test]
fn the_primal_portfolio_ends_with_checked_solutions_once_its_exact_worker_ends() {
    let cases = [
        (small_instance(), None, Status::Optimal),
        (large_instance(), Some(0), Status::Feasible),
    ];
    for (instance, discrepancy_limit, status) in cases {
        let inputs = Inputs {
            threads: threads(4),
            discrepancy_limit,
            ..Inputs::default()
        };
        let mut watcher = Watcher::default();
        let solved = solve_portfolio_observed(&instance, &Portfolio::primal(), &inputs, &mut watcher).unwrap();

        assert_eq!(solved.report.outcome.status(), status);
        let seen = watcher.seen.iter().filter_map(|seen| match seen {
            Seen::Solution(cost, assignment) => Some((cost, assignment)),
            Seen::Bound(_) => None,
        });
        assert_complete_and_checked(&instance, seen);
    }
}
