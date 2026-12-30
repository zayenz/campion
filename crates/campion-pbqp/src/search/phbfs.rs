//! Parallel hybrid best-first search (Beldjilali et al. 2022).
//!
//! [`run`] makes the calling thread a master that owns the [`Pool`] of open
//! regions and the caller's observer, and spawns workers that each own a
//! search. The master never searches. Master and workers share nothing but
//! the incumbent and the limits; everything else crosses threads in messages.
//!
//! - **Hand-out.** An idle worker gets a [`Lease`]: the decisions that lead to
//!   the open region of least bound, ties to the greatest depth and then to
//!   the region queued last, and its bound. It rebuilds the region by batched
//!   replay from its root, dives below it with at most Z backtracks, as
//!   [`hbfs`](super::hbfs) does, and sends back a [`Probe`] with the branches
//!   still open on its stack, the bound of any region it abandoned and the
//!   incumbent's bound when it ended. Each worker adapts its own Z to its own
//!   replays.
//! - **Roots.** Each worker propagates its root once, when it starts, under
//!   the incumbent's bound that the master read before spawning them. Every
//!   root is then the same state, so a worker can replay any other worker's
//!   path. The root region itself is leased like any other, and its worker
//!   branches on it.
//! - **Termination.** The master alone changes the pool. A lease is
//!   outstanding until the master merges its probe, which queues the probe's
//!   open branches in the same step. So once nothing is queued, after the
//!   incumbent's bound has pruned the queue, and no lease is outstanding,
//!   every region is closed under a cutoff read from the incumbent, and the
//!   incumbent is optimal, or the instance infeasible without one.
//! - **Lower bounds.** The optimum is at least the least of the incumbent's
//!   cost and [`Pool::bound`], which covers the queued regions, the leased
//!   ones at their lease bounds until their probes return, and every region
//!   closed or returned under a cutoff, capped by that cutoff. The master
//!   reports it after each message when it rises.
//! - **Stops.** On a limit, a stop request or a panic, the master leases no
//!   more and waits for every outstanding lease. A stopped worker returns
//!   its stack as open branches, and a worker stopped before its root hands
//!   its lease back untouched, so the final bound covers every region.
//! - **Observer.** Workers send their solutions to the master, which passes
//!   on those cheaper than every one passed on before, and the global lower
//!   bounds. Solutions still arrive after a limit stops the search, since a
//!   worker may reach the limit before the master reads what it sent; only
//!   the observer's own stop request ends them. Workers' path events and
//!   their own lower bounds, which cover only their leased regions, stay on
//!   their threads.

use std::num::NonZeroUsize;
use std::panic;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use campion_core::{Bound, Outcome as SolveOutcome, Report as SolveReport, Solution as CoreSolution, Statistics};

use super::dfs::{Dfs, DiveEnd, DiveLimit, IncumbentView, Root, Setup};
use super::events::{SearchEvent, SearchEventKind, SearchObserver};
use super::hbfs::BacktrackLimit;
use super::incumbent::Incumbent;
use super::ordering::NodeOrder;
use super::pool::{Lease, LeaseId, Pool, Probe, Take};
use super::{Control, Decision};
use crate::certificate::Certificate;
use crate::exact::{ExactCost, Searched};
use crate::model::{Assignment, Instance};
use crate::working::{NoObserver, WorkerId};

/// Runs hybrid best-first search on `instance` under `assumptions` with
/// `threads` workers, each searching with a clone of `order`, within the
/// limits of `control`, and returns the result, whose solution is the
/// incumbent's. The master runs on the calling thread and reports to
/// `observer`; `setup.worker` tags its events. The other arguments are those
/// of [`dfs::run`](super::dfs::run), less the kernel observer: no worker's
/// kernel events are observed.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn run<'a, C: ExactCost, S: NodeOrder + Clone + Send, O: SearchObserver<C>>(
    instance: &'a Instance<C>,
    setup: Setup,
    order: S,
    assumptions: &[Decision],
    control: &Control,
    view: &mut IncumbentView<'a, C>,
    observer: &mut O,
    threads: NonZeroUsize,
) -> Searched<C> {
    view.refresh();
    let root_cutoff = view.upper_bound();
    let incumbent = view.incumbent();
    // The receiver outlives the workers, so their sends never fail.
    let (report_sender, reports) = mpsc::channel();
    let mut master = Master::new(view, observer, control, setup, threads.get());
    thread::scope(|scope| {
        let (lease_senders, handles): (Vec<_>, Vec<_>) = (0..threads.get())
            .map(|index| {
                let (lease_sender, leases) = mpsc::channel();
                let worker = Worker {
                    instance,
                    setup: Setup {
                        worker: WorkerId(index),
                        ..setup
                    },
                    assumptions,
                    control,
                    incumbent,
                    root_cutoff: root_cutoff.clone(),
                    reports: report_sender.clone(),
                };
                let order = order.clone();
                (lease_sender, scope.spawn(move || worker.run(order, leases)))
            })
            .unzip();
        drop(report_sender);
        loop {
            master.dispatch(|worker, lease| {
                lease_senders[worker.0]
                    .send(lease)
                    .expect("a worker receives leases until the master drops its sender");
            });
            if master.is_finished() {
                break;
            }
            let message = reports.recv().expect("a worker with a lease reports before it ends");
            master.handle(message);
        }
        // Workers end once their lease channels close.
        drop(lease_senders);
        let explored: Vec<Explored> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|payload| panic::resume_unwind(payload)))
            .collect();
        master.finish(explored)
    })
}

/// What a worker sends the master.
#[derive(Debug)]
pub(super) struct Message<C> {
    pub(super) worker: WorkerId,
    pub(super) report: Report<C>,
}

#[derive(Debug)]
pub(super) enum Report<C> {
    /// The worker found a solution that the incumbent accepted.
    Solution { cost: C, assignment: Vec<usize> },
    /// The worker explored its lease.
    Probe(Probe<Decision, C>),
    /// The worker stopped before its root propagated, and hands its lease
    /// back unexplored.
    Untouched(LeaseId),
    /// The worker panicked, and its lease will not return.
    Panicked,
}

/// What a worker leaves when it ends: its search nodes, the root included,
/// and its root certificate, if it has one.
#[derive(Debug)]
pub(super) struct Explored {
    pub(super) nodes: u64,
    pub(super) certificate: Option<Certificate>,
}

/// The master of a parallel search: it leases regions to idle workers,
/// merges what they send back and reports to the caller's observer.
///
/// Its steps are separate methods so that tests can drive them in any order
/// a schedule of messages allows.
pub(super) struct Master<'m, 'a, C: ExactCost, O> {
    pool: Pool<Decision, C>,
    view: &'m mut IncumbentView<'a, C>,
    observer: &'m mut O,
    control: &'m Control<'m>,
    setup: Setup,
    /// The workers without a lease, the next to get one last.
    idle: Vec<WorkerId>,
    bound: GlobalBound<C>,
    /// Whether a limit, the observer or a panic stopped the search, after
    /// which the master leases nothing and reports no bound. Solutions are
    /// still passed on unless the observer asked to stop.
    is_stopping: bool,
    /// Whether a worker panicked, so that its lease never returns.
    has_panicked: bool,
}

impl<'m, 'a, C: ExactCost, O: SearchObserver<C>> Master<'m, 'a, C, O> {
    /// Returns the master of `workers` idle workers, from `WorkerId(0)`,
    /// whose pool holds the root.
    pub(super) fn new(
        view: &'m mut IncumbentView<'a, C>,
        observer: &'m mut O,
        control: &'m Control<'m>,
        setup: Setup,
        workers: usize,
    ) -> Self {
        Self {
            pool: Pool::new(),
            view,
            observer,
            control,
            setup,
            idle: (0..workers).rev().map(WorkerId).collect(),
            bound: GlobalBound::new(setup.worker),
            is_stopping: false,
            has_panicked: false,
        }
    }

    /// Leases a region to each idle worker while one is queued, passing
    /// each lease to `send`, unless the search is stopping. The queue is
    /// first closed if the incumbent's bound prunes it.
    ///
    /// Only [`handle`](Self::handle) starts stopping, so the first dispatch
    /// leases the root even if a limit is already reached. A worker that
    /// propagated its root then branches on it, as sequential search does
    /// after its root node, and one stopped first hands the lease back.
    pub(super) fn dispatch(&mut self, mut send: impl FnMut(WorkerId, Lease<Decision, C>)) {
        let upper_bound = self.upper_bound();
        let top = C::pruning_top(upper_bound.clone(), self.setup.settings.epsilon);
        if self.is_stopping {
            self.pool.close_pruned(upper_bound, top);
        } else {
            while let Some(&worker) = self.idle.last() {
                match self.pool.take(upper_bound.clone(), top.clone()) {
                    Take::Lease(lease) => {
                        self.idle.pop();
                        send(worker, lease);
                    }
                    Take::Wait | Take::Done => break,
                }
            }
        }
        self.report_bound();
    }

    /// Takes in a worker's message: passes on its solution, merges its probe
    /// or requeues its untouched lease, or stops the search on its panic.
    pub(super) fn handle(&mut self, message: Message<C>) {
        match message.report {
            Report::Solution { cost, assignment } => {
                // A worker sends a solution before it notices a stop, so a
                // limit leaves it to report, as sequential search would.
                if !self.observer.is_stop_requested() {
                    self.view
                        .report_solution(cost, &assignment, message.worker, self.observer);
                }
            }
            Report::Probe(probe) => {
                self.pool.merge(probe);
                self.idle.push(message.worker);
            }
            Report::Untouched(lease) => {
                self.pool.requeue(lease);
                self.idle.push(message.worker);
            }
            Report::Panicked => {
                self.has_panicked = true;
                self.is_stopping = true;
                self.control.stop();
            }
        }
        // A stop that the observer requests while it sees the bound starts
        // here, before the next dispatch.
        self.report_bound();
        self.check_stop();
    }

    /// Returns whether the search is over: every region is closed, or the
    /// search is stopping and no lease is outstanding, or a worker panicked.
    pub(super) fn is_finished(&self) -> bool {
        self.has_panicked || self.pool.is_exhausted() || (self.is_stopping && !self.pool.has_leases())
    }

    /// Returns the result of a finished search whose workers left
    /// `explored`. Its solution is the incumbent's. A search that closed
    /// every region without abandoning one proves its result, and stops the
    /// other workers of the solve.
    pub(super) fn finish(mut self, explored: Vec<Explored>) -> Searched<C> {
        // An exhausted pool has explored its root.
        let is_proof = !self.has_panicked && self.pool.is_exhausted() && !self.pool.has_abandoned();
        if is_proof {
            self.control.stop();
        }
        let outcome = self.bound.outcome(&self.pool, is_proof, self.view, self.observer);
        let statistics = Statistics {
            nodes: explored.iter().map(|worker| worker.nodes).sum(),
            elapsed: self.control.elapsed(),
        };
        Searched {
            report: SolveReport { outcome, statistics },
            // Every root is the same state, so any certificate serves.
            certificate: explored.into_iter().find_map(|worker| worker.certificate),
            components: None,
            nested_splits: None,
            symmetry: None,
        }
    }

    /// Starts stopping if a limit is reached or the observer asks to stop,
    /// and then stops the workers too.
    fn check_stop(&mut self) {
        if !self.is_stopping && (self.control.must_stop() || self.observer.is_stop_requested()) {
            self.is_stopping = true;
            self.control.stop();
        }
    }

    /// Reports the global lower bound if it rose, unless the search is
    /// stopping or the root has not been explored.
    fn report_bound(&mut self) {
        if !self.is_stopping && self.pool.is_root_explored() {
            self.bound.report_rise(&self.pool, self.view, self.observer);
        }
    }

    /// Returns the incumbent's bound, normalised, adopted now.
    fn upper_bound(&mut self) -> C {
        self.view.refresh();
        self.view.upper_bound()
    }
}

/// The global lower bound of a parallel search's master, shared by this
/// master and that of [`dhbfs`](super::dhbfs): the highest bound it has
/// reported, and the outcome its pool supports.
///
/// The optimum is at least the global bound, the least of the incumbent's
/// cost and [`Pool::bound`]. Reported bounds rise strictly. A search that
/// closed every region without abandoning one proves the incumbent optimal,
/// or the instance infeasible without one; otherwise the result keeps the
/// incumbent with the highest of the reported bounds and the final global
/// bound, once the root is explored.
#[derive(Debug)]
pub(super) struct GlobalBound<C> {
    /// The worker that tags the master's events.
    worker: WorkerId,
    /// The highest lower bound reported, normalised.
    reported: Option<C>,
}

impl<C: ExactCost> GlobalBound<C> {
    /// Returns the bound of a master that has reported none, whose events
    /// `worker` tags.
    pub(super) fn new(worker: WorkerId) -> Self {
        Self { worker, reported: None }
    }

    /// Reports the global bound of `pool` and the incumbent of `view` to
    /// `observer` if it rose above every reported bound.
    pub(super) fn report_rise(
        &mut self,
        pool: &Pool<Decision, C>,
        view: &mut IncumbentView<'_, C>,
        observer: &mut impl SearchObserver<C>,
    ) {
        let bound = global_bound(pool, view);
        if self.reported.as_ref().is_some_and(|reported| bound <= *reported) {
            return;
        }
        if let Some(original) = view.to_original(bound.clone()) {
            self.reported = Some(bound);
            observer.observe(SearchEvent {
                worker: self.worker,
                kind: SearchEventKind::LowerBound { bound: original },
            });
        }
    }

    /// Returns the outcome of a finished search over `pool`, which proves
    /// its result if `is_proof`. Its solution is the incumbent of `view`. A
    /// proved optimum first reports its bound to `observer`.
    pub(super) fn outcome(
        &mut self,
        pool: &Pool<Decision, C>,
        is_proof: bool,
        view: &mut IncumbentView<'_, C>,
        observer: &mut impl SearchObserver<C>,
    ) -> SolveOutcome<C, Assignment> {
        let solution = view.best().map(|best| {
            CoreSolution::new(best.assignment.clone(), best.cost.clone()).expect("the incumbent holds finite costs")
        });
        match (is_proof, solution) {
            (true, Some(solution)) => {
                self.report_rise(pool, view, observer);
                SolveOutcome::Optimal { solution, witness: () }
            }
            (true, None) => SolveOutcome::Infeasible,
            (false, solution) => {
                let lower_bound = self.final_lower_bound(pool, view);
                match solution {
                    Some(solution) => SolveOutcome::Feasible {
                        solution,
                        bound: lower_bound.map(Bound::from),
                    },
                    None => SolveOutcome::Unknown {
                        bound: lower_bound.map(Bound::from),
                    },
                }
            }
        }
    }

    /// Returns the lower bound of a search over `pool` that ended without a
    /// proof, in the caller's scale: the highest of the reported bounds and
    /// the final global bound, or `None` if the root was never explored.
    fn final_lower_bound(&self, pool: &Pool<Decision, C>, view: &mut IncumbentView<'_, C>) -> Option<C> {
        if !pool.is_root_explored() {
            return None;
        }
        let bound = global_bound(pool, view);
        let bound = self.reported.clone().map_or(
            bound.clone(),
            |reported| if reported > bound { reported } else { bound },
        );
        view.to_original(bound)
    }
}

/// Returns the least of the incumbent's bound, adopted now, and the bound
/// of `pool`, normalised.
fn global_bound<C: ExactCost>(pool: &Pool<Decision, C>, view: &mut IncumbentView<'_, C>) -> C {
    view.refresh();
    let upper_bound = view.upper_bound();
    let pool = pool.bound();
    if pool < upper_bound { pool } else { upper_bound }
}

/// What a worker needs besides its ordering and its leases.
struct Worker<'w, 'a, C: ExactCost> {
    instance: &'a Instance<C>,
    setup: Setup,
    assumptions: &'w [Decision],
    control: &'w Control<'w>,
    incumbent: &'a Incumbent<C, usize>,
    /// The bound that every worker propagates its root under.
    root_cutoff: C,
    reports: Sender<Message<C>>,
}

impl<C: ExactCost> Worker<'_, '_, C> {
    /// Propagates the root, then explores each lease it receives with
    /// `order` and reports what it found, until its lease channel closes.
    fn run<S: NodeOrder>(self, order: S, leases: Receiver<Lease<Decision, C>>) -> Explored {
        let worker = self.setup.worker;
        let _guard = ReportPanic {
            reports: self.reports.clone(),
            worker,
        };
        let mut view = IncumbentView::new(self.instance, self.incumbent);
        let mut forward = Forward {
            reports: self.reports.clone(),
        };
        let mut search = Dfs::new(
            self.instance,
            self.setup,
            order,
            self.assumptions,
            self.control,
            &mut view,
            &mut forward,
            NoObserver,
        );
        let root = search.propagate_root(self.root_cutoff);
        let mut backtrack_limit = BacktrackLimit::new();
        for lease in leases {
            let report = match &root {
                Some(root) => {
                    backtrack_limit.count_restore(lease.path.len());
                    let probe = probe(&mut search, root, lease, backtrack_limit.dive_limit());
                    backtrack_limit.adapt(search.nodes());
                    Report::Probe(probe)
                }
                None => Report::Untouched(lease.id),
            };
            self.reports
                .send(Message { worker, report })
                .expect("the master receives until every worker has ended");
        }
        Explored {
            nodes: search.nodes(),
            certificate: root.and_then(|root| root.certificate),
        }
    }
}

/// Explores `lease` in `search`, whose root is `root`: branches on the root
/// or restores the leased node, dives below it within `limit`, and returns
/// what remains open. The root or the restored node is one search node
/// before the dive's.
pub(super) fn probe<C: ExactCost, S: NodeOrder, O: SearchObserver<C>>(
    search: &mut Dfs<'_, '_, C, S, O, NoObserver>,
    root: &Root,
    lease: Lease<Decision, C>,
    limit: DiveLimit,
) -> Probe<Decision, C> {
    let base_depth = lease.path.len();
    if lease.path.is_empty() {
        search.branch_root(root);
    } else {
        search.restore(&root.checkpoint, &lease.path, lease.bound);
        search.report_lower_bound();
    }
    let mut below = Vec::new();
    let mut open = Vec::new();
    match search.dive(limit) {
        DiveEnd::Exhausted => {}
        // A stopped dive keeps its stack, which goes back like a suspended
        // one's, so that the final bound covers it.
        DiveEnd::Suspended | DiveEnd::Stopped => {
            let depth = search.open_depth().expect("a dive that ends early has a frame");
            below.extend_from_slice(&search.path()[base_depth..depth]);
            search.suspend(|branch| open.push(branch));
        }
    }
    Probe {
        lease: lease.id,
        below,
        open,
        abandoned: search.take_abandoned(),
        cutoff: search.upper_bound(),
    }
}

/// The search observer of a worker: it sends the solutions that the
/// incumbent accepted to the master and drops every other event.
struct Forward<C> {
    reports: Sender<Message<C>>,
}

impl<C: Clone> SearchObserver<C> for Forward<C> {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        if let SearchEventKind::Solution { cost, assignment } = event.kind {
            let report = Report::Solution {
                cost,
                assignment: assignment.to_vec(),
            };
            self.reports
                .send(Message {
                    worker: event.worker,
                    report,
                })
                .expect("the master receives until every worker has ended");
        }
    }
}

/// Tells the master if the worker that holds it panics, so that the master
/// stops waiting for its lease.
struct ReportPanic<C> {
    reports: Sender<Message<C>>,
    worker: WorkerId,
}

impl<C> Drop for ReportPanic<C> {
    fn drop(&mut self) {
        if thread::panicking() {
            // The master may be gone already; then nobody waits.
            let _ = self.reports.send(Message {
                worker: self.worker,
                report: Report::Panicked,
            });
        }
    }
}

#[cfg(test)]
mod tests;
