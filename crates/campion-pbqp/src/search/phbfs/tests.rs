//! Scripted schedules of the master: each drives its steps through one
//! order of worker messages that threads could produce, with synthetic
//! probes, and checks what it hands out, when it finishes, what it reports
//! and what it claims. Decisions are synthetic too, since neither the master
//! nor its pool reads them, but every probe's bounds fit the solutions found.

use campion_core::{CancelSignal, Limits};

use super::*;
use crate::exact::{Branching, RootDac};
use crate::model::NodeId;
use crate::propagation::{Classes, Stop};
use crate::search::Settings;
use crate::search::frontier::Opened;

const INF: i64 = i64::MAX;

/// One node whose option k costs k, so that the assignment `[k]` is a
/// solution of cost k and the offset is 0.
fn instance() -> Instance<i64> {
    let mut builder = Instance::builder();
    builder.add_node((0..10).collect()).unwrap();
    builder.build().unwrap()
}

fn setup() -> Setup {
    Setup {
        branching: Branching::Binary,
        settings: Settings::new(Classes::SEARCH),
        root_dac: RootDac::Once,
        root_checks_every_pair: false,
        rii_at_root_only: false,
        vac: None,
        lap: false,
        subst: false,
        bucket_elimination: false,
        stop: Stop::AtFixpoint,
        dds: false,
        symmetry: false,
        worker: WorkerId(0),
    }
}

/// A synthetic decision, distinct for each `option`.
fn decision(option: usize) -> Decision {
    Decision::Assign {
        node: NodeId::new(0),
        option,
    }
}

/// A branch left open at `depth` with `bound`.
fn opened(depth: usize, option: usize, bound: i64) -> Opened<Decision, i64> {
    Opened {
        depth,
        decision: decision(option),
        bound,
    }
}

/// What the master's observer saw.
#[derive(Debug, Clone, PartialEq)]
enum Seen {
    Solution(i64),
    Bound(i64),
}

/// A recording observer that can assert a cap on every bound and request a
/// stop at a bound.
#[derive(Default)]
struct Recorder {
    seen: Vec<Seen>,
    /// Every bound must be at most this.
    cap: Option<i64>,
    stops_at_bound: bool,
    is_stopping: bool,
}

impl SearchObserver<i64> for Recorder {
    fn observe(&mut self, event: SearchEvent<'_, i64>) {
        match event.kind {
            SearchEventKind::Solution { cost, .. } => self.seen.push(Seen::Solution(cost)),
            SearchEventKind::LowerBound { bound } => {
                if let Some(cap) = self.cap {
                    assert!(bound <= cap, "bound {bound} above {cap}");
                }
                self.seen.push(Seen::Bound(bound));
                self.is_stopping |= self.stops_at_bound;
            }
            _ => {}
        }
    }

    fn is_stop_requested(&self) -> bool {
        self.is_stopping
    }
}

/// Dispatches and returns each worker that got a lease, with its lease.
fn dispatch(master: &mut Master<'_, '_, i64, Recorder>) -> Vec<(usize, Lease<Decision, i64>)> {
    let mut sent = Vec::new();
    master.dispatch(|worker, lease| sent.push((worker.0, lease)));
    sent
}

/// The message of `worker` that returns `lease` with the branches `open`
/// below the decisions `below`, under `cutoff`.
fn probe(
    worker: usize,
    lease: &Lease<Decision, i64>,
    below: &[usize],
    open: Vec<Opened<Decision, i64>>,
    cutoff: i64,
) -> Message<i64> {
    Message {
        worker: WorkerId(worker),
        report: Report::Probe(Probe {
            lease: lease.id,
            below: below.iter().map(|&option| decision(option)).collect(),
            open,
            abandoned: INF,
            cutoff,
        }),
    }
}

/// The message of `worker` that passes on its solution `[cost]`.
fn solution(worker: usize, cost: i64) -> Message<i64> {
    Message {
        worker: WorkerId(worker),
        report: Report::Solution {
            cost,
            assignment: vec![cost as usize],
        },
    }
}

/// Offers the solution `[cost]` to `incumbent`, as a worker does before it
/// passes the solution on.
fn offer(incumbent: &Incumbent<i64, usize>, cost: i64) {
    assert!(incumbent.offer(cost, &[cost as usize]));
}

/// What each of `workers` workers leaves.
fn explored(workers: usize) -> Vec<Explored> {
    (0..workers)
        .map(|_| Explored {
            nodes: 1,
            certificate: None,
        })
        .collect()
}

/// The root's probe returns one branch, which goes to one worker while the
/// other gets nothing. With nothing queued and that lease out, the search
/// is not over. The lease returns two branches, and only once both return
/// exhausted is the incumbent optimal.
#[test]
fn a_lease_in_flight_keeps_the_search_open_until_it_returns() {
    let instance = instance();
    let incumbent = Incumbent::new();
    let mut view = IncumbentView::new(&instance, &incumbent);
    let control = Control::new(Limits::default(), CancelSignal::default());
    let mut recorder = Recorder::default();
    let mut master = Master::new(&mut view, &mut recorder, &control, setup(), 2);

    let sent = dispatch(&mut master);
    assert_eq!(sent.len(), 1, "only the root is queued");
    let (holder, root) = &sent[0];
    assert!(root.path.is_empty());
    assert!(!master.is_finished());

    master.handle(probe(*holder, root, &[], vec![opened(0, 1, 2)], INF));
    let sent = dispatch(&mut master);
    assert_eq!(sent.len(), 1, "one branch is queued for two idle workers");
    let (holder, region) = &sent[0];
    assert_eq!(region.path, [decision(1)]);
    assert!(dispatch(&mut master).is_empty(), "the idle worker gets nothing");
    assert!(!master.is_finished(), "a lease in flight may return branches");

    master.handle(probe(
        *holder,
        region,
        &[2],
        vec![opened(2, 3, 3), opened(1, 4, 4)],
        INF,
    ));
    let sent = dispatch(&mut master);
    assert_eq!(sent.len(), 2);
    assert_eq!(sent[0].1.path, [decision(1), decision(2), decision(3)]);
    assert_eq!(sent[1].1.path, [decision(1), decision(4)]);
    offer(&incumbent, 3);
    master.handle(solution(sent[0].0, 3));
    master.handle(probe(sent[0].0, &sent[0].1, &[], Vec::new(), 3));
    assert!(dispatch(&mut master).is_empty());
    assert!(!master.is_finished(), "the other lease is still out");
    master.handle(probe(sent[1].0, &sent[1].1, &[], Vec::new(), 3));
    assert!(dispatch(&mut master).is_empty());
    assert!(master.is_finished());

    let solved = master.finish(explored(2));
    let expected = CoreSolution::new(vec![3], 3).unwrap();
    assert_eq!(
        solved.report.outcome,
        SolveOutcome::Optimal {
            solution: expected,
            witness: ()
        }
    );
    assert_eq!(solved.report.statistics.nodes, 2);
    assert_eq!(recorder.seen, [Seen::Bound(2), Seen::Bound(3), Seen::Solution(3)]);
    assert!(control.must_stop(), "a proof stops the other workers of the solve");
}

/// A stop while a lease is in flight waits for the lease, and then claims
/// neither optimality nor infeasibility: the returned branch is still open.
#[test]
fn a_stop_with_a_lease_in_flight_claims_no_proof() {
    let instance = instance();
    let incumbent = Incumbent::new();
    let mut view = IncumbentView::new(&instance, &incumbent);
    let control = Control::new(Limits::default(), CancelSignal::default());
    let mut recorder = Recorder::default();
    let mut master = Master::new(&mut view, &mut recorder, &control, setup(), 2);

    let (holder, root) = dispatch(&mut master).remove(0);
    master.handle(probe(holder, &root, &[], vec![opened(0, 1, 2)], INF));
    let (holder, region) = dispatch(&mut master).remove(0);
    control.stop();
    // The solution arrives before the master sees the stop.
    offer(&incumbent, 5);
    master.handle(solution(holder, 5));
    assert!(dispatch(&mut master).is_empty());
    assert!(!master.is_finished(), "the stop waits for the lease");
    // The stopped worker returns its stack.
    master.handle(probe(holder, &region, &[], vec![opened(1, 2, 4)], 5));
    assert!(dispatch(&mut master).is_empty());
    assert!(master.is_finished());

    let outcome = master.finish(explored(2)).report.outcome;
    let solution = CoreSolution::new(vec![5], 5).unwrap();
    let bound = Some(Bound::from(4));
    assert_eq!(outcome, SolveOutcome::Feasible { solution, bound });
    assert_eq!(recorder.seen, [Seen::Bound(2), Seen::Solution(5)]);
}

/// A worker can reach a limit before the master reads the solutions it
/// sent. The master sees the stop with the first of them, and still passes
/// on the rest, as sequential search reports every solution it finds before
/// the limit.
#[test]
fn solutions_sent_before_a_limit_are_passed_on() {
    let instance = instance();
    let incumbent = Incumbent::new();
    let mut view = IncumbentView::new(&instance, &incumbent);
    let control = Control::new(Limits::default(), CancelSignal::default());
    let mut recorder = Recorder::default();
    let mut master = Master::new(&mut view, &mut recorder, &control, setup(), 1);

    let (holder, root) = dispatch(&mut master).remove(0);
    offer(&incumbent, 6);
    offer(&incumbent, 5);
    control.stop();
    master.handle(solution(holder, 6));
    master.handle(solution(holder, 5));
    master.handle(probe(holder, &root, &[], vec![opened(0, 1, 4)], 5));
    assert!(master.is_finished());

    let outcome = master.finish(explored(1)).report.outcome;
    let solution = CoreSolution::new(vec![5], 5).unwrap();
    assert_eq!(
        outcome,
        SolveOutcome::Feasible {
            solution,
            bound: Some(Bound::from(4))
        }
    );
    assert_eq!(recorder.seen, [Seen::Solution(6), Seen::Solution(5)]);
}

/// The root's probe returns region A of bound 2 and region B of bound 1.
/// While A is out, B's probe closes B and the bound rises to 2, at most A's
/// bound, and the observer asks to stop. Whether A then returns stopped or
/// untouched, the final bound covers it.
#[test]
fn a_bound_raised_while_a_region_is_out_is_capped_by_it() {
    for is_untouched in [false, true] {
        let instance = instance();
        let incumbent = Incumbent::new();
        let mut view = IncumbentView::new(&instance, &incumbent);
        let control = Control::new(Limits::default(), CancelSignal::default());
        let mut recorder = Recorder {
            cap: Some(2),
            ..Recorder::default()
        };
        let mut master = Master::new(&mut view, &mut recorder, &control, setup(), 2);

        let (holder, root) = dispatch(&mut master).remove(0);
        master.handle(probe(holder, &root, &[], vec![opened(0, 1, 2), opened(0, 2, 1)], INF));
        let [(b_holder, b), (a_holder, a)] = <[_; 2]>::try_from(dispatch(&mut master)).unwrap();
        assert_eq!((b.path.as_slice(), b.bound), ([decision(2)].as_slice(), 1));
        assert_eq!((a.path.as_slice(), a.bound), ([decision(1)].as_slice(), 2));
        master.observer.stops_at_bound = true;
        master.handle(probe(b_holder, &b, &[], Vec::new(), INF));
        assert!(dispatch(&mut master).is_empty(), "the stop leases nothing");
        assert!(!master.is_finished(), "the stop waits for A");
        let report = if is_untouched {
            Report::Untouched(a.id)
        } else {
            Report::Probe(Probe {
                lease: a.id,
                below: Vec::new(),
                open: vec![opened(1, 3, 2), opened(1, 4, 6)],
                abandoned: INF,
                cutoff: INF,
            })
        };
        master.handle(Message {
            worker: WorkerId(a_holder),
            report,
        });
        assert!(dispatch(&mut master).is_empty());
        assert!(master.is_finished());

        let outcome = master.finish(explored(2)).report.outcome;
        assert_eq!(
            outcome,
            SolveOutcome::Unknown {
                bound: Some(Bound::from(2))
            }
        );
        assert_eq!(recorder.seen, [Seen::Bound(1), Seen::Bound(2)]);
    }
}

/// Region A of bound 2 is out when B's worker finds a solution of cost 1,
/// below A's bound. Once B closes, the bound stays at 1 rather than rising
/// to A's. In the second schedule, A's probe has read that solution as its
/// cutoff, below every bound the master has seen, and arrives before it.
#[test]
fn an_incumbent_below_a_leased_bound_caps_every_bound() {
    for is_cutoff_first in [false, true] {
        let instance = instance();
        let incumbent = Incumbent::new();
        let mut view = IncumbentView::new(&instance, &incumbent);
        let control = Control::new(Limits::default(), CancelSignal::default());
        let mut recorder = Recorder {
            cap: Some(1),
            ..Recorder::default()
        };
        let mut master = Master::new(&mut view, &mut recorder, &control, setup(), 2);

        let (holder, root) = dispatch(&mut master).remove(0);
        master.handle(probe(holder, &root, &[], vec![opened(0, 1, 2), opened(0, 2, 1)], INF));
        let [(b_holder, b), (a_holder, a)] = <[_; 2]>::try_from(dispatch(&mut master)).unwrap();
        offer(&incumbent, 1);
        if is_cutoff_first {
            // A's worker returns a branch of bound 3, now pruned.
            master.handle(probe(a_holder, &a, &[], vec![opened(1, 3, 3)], 1));
            assert!(dispatch(&mut master).is_empty(), "the pruned branch is not leased");
            master.handle(solution(b_holder, 1));
            master.handle(probe(b_holder, &b, &[], Vec::new(), 1));
        } else {
            master.handle(solution(b_holder, 1));
            master.handle(probe(b_holder, &b, &[], Vec::new(), 1));
            assert!(dispatch(&mut master).is_empty());
            assert!(!master.is_finished(), "A is still out");
            master.handle(probe(a_holder, &a, &[], Vec::new(), 1));
        }
        assert!(dispatch(&mut master).is_empty());
        assert!(master.is_finished());

        let outcome = master.finish(explored(2)).report.outcome;
        let expected = CoreSolution::new(vec![1], 1).unwrap();
        assert_eq!(
            outcome,
            SolveOutcome::Optimal {
                solution: expected,
                witness: ()
            }
        );
        assert_eq!(recorder.seen, [Seen::Bound(1), Seen::Solution(1)]);
    }
}
