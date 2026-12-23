//! Tests that a caller stops an exact or portfolio solve from another thread
//! through its [`Cancellation`].
//!
//! The observer cancels on a thread that it spawns and joins at a reported
//! solution, so the solve sees the cancellation at its next check, at the
//! same point on every run. No test waits for time to pass.

use std::thread;

use campion_core::{Cancellation, Solution as CoreSolution};

use super::portfolios::{large_instance, threads};
use super::*;

/// Keeps every solution that the solve reports, and cancels `cancellation`
/// from another thread when solution number `cancel_at`, counted from 1,
/// arrives.
struct CancelAt<'c> {
    cancellation: &'c Cancellation,
    cancel_at: usize,
    solutions: Vec<(i64, Assignment)>,
}

impl<'c> CancelAt<'c> {
    fn new(cancellation: &'c Cancellation, cancel_at: usize) -> Self {
        Self {
            cancellation,
            cancel_at,
            solutions: Vec::new(),
        }
    }
}

impl Observer<i64> for CancelAt<'_> {
    fn on_solution(&mut self, cost: i64, assignment: &[usize]) -> ControlFlow<()> {
        self.solutions.push((cost, assignment.to_vec()));
        if self.solutions.len() == self.cancel_at {
            thread::scope(|scope| {
                scope.spawn(|| self.cancellation.cancel());
            });
        }
        ControlFlow::Continue(())
    }
}

/// Asserts that every one of `solutions` assigns every node of `instance`
/// and that the checker accepts it at its cost.
fn assert_complete_and_checked<'s>(
    instance: &Instance<i64>,
    solutions: impl IntoIterator<Item = &'s (i64, Assignment)>,
) {
    for (cost, assignment) in solutions {
        assert_eq!(assignment.len(), instance.node_count());
        let solution = CoreSolution::new(assignment.clone(), *cost).expect("a reported cost is finite");
        assert_eq!(instance.check(&solution), Ok(()));
    }
}

/// Returns the inputs of a solve that holds `cancellation`.
fn holding(cancellation: Option<Cancellation>) -> Inputs {
    Inputs {
        cancellation,
        ..Inputs::default()
    }
}

#[test]
fn another_thread_stops_an_exact_solve_at_its_next_check() {
    let instance = large_instance();
    let config = Config::DFS_BAB_WDEG_EDAC;
    let unheld = solve(&instance, config, &holding(None)).unwrap();
    assert_eq!(unheld.report.outcome.status(), Status::Optimal);
    let held = solve(&instance, config, &holding(Some(Cancellation::new()))).unwrap();
    // A handle that nobody cancels changes nothing but the elapsed time.
    assert_eq!(held.report.outcome, unheld.report.outcome);
    assert_eq!(held.report.statistics.nodes, unheld.report.statistics.nodes);
    assert_eq!((held.stop, held.components), (unheld.stop, unheld.components));

    // The first solution is the RN seed's, so the second is the first that
    // the search finds.
    let cancellation = Cancellation::new();
    let mut observer = CancelAt::new(&cancellation, 2);
    let cancelled = solve_observed(&instance, config, &holding(Some(cancellation.clone())), &mut observer).unwrap();
    assert_eq!(cancelled.stop, StopReason::External);
    assert_eq!(observer.solutions.len(), 2);
    assert_complete_and_checked(&instance, &observer.solutions);
    let outcome = &cancelled.report.outcome;
    assert_eq!(outcome.status(), Status::Feasible);
    let solution = outcome.solution().unwrap();
    let last = observer.solutions.last().unwrap();
    assert_eq!((solution.cost(), solution.assignment()), (last.0, &last.1));
    assert!(cancelled.report.statistics.nodes < unheld.report.statistics.nodes);
}

/// Only the portfolio's first worker is exact. It runs on the calling
/// thread, which runs the observer at the worker's own progress events, so
/// the first solution, and with it the cancellation, comes before the
/// worker's first branch, long before it could prove its result on this
/// instance.
#[test]
fn another_thread_stops_a_primal_portfolio() {
    let instance = large_instance();
    let cancellation = Cancellation::new();
    let mut observer = CancelAt::new(&cancellation, 1);
    let inputs = Inputs {
        threads: threads(4),
        cancellation: Some(cancellation.clone()),
        ..Inputs::default()
    };
    let solved = solve_portfolio_observed(&instance, &Portfolio::primal(), &inputs, &mut observer).unwrap();
    assert_eq!(solved.stop, StopReason::External);
    let outcome = &solved.report.outcome;
    assert!(matches!(outcome.status(), Status::Feasible | Status::Unknown));
    let kept = outcome
        .solution()
        .map(|solution| (solution.cost(), solution.assignment().clone()));
    assert_complete_and_checked(&instance, observer.solutions.iter().chain(&kept));
}
