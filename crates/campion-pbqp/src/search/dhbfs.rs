//! Deterministic parallel hybrid best-first search in bulk-synchronous
//! rounds.
//!
//! [`run`] makes the calling thread a master that owns the [`Pool`] of open
//! regions, as in [`phbfs`](super::phbfs), but it hands out work in rounds.
//! Each round leases at most k open regions, the k best in the pool's order:
//! least bound, ties to the greatest depth and then to the region queued
//! last. Workers probe them as tasks, and the master merges every task's
//! result at the round's barrier, in task order, before the next round.
//!
//! - **Tasks.** Task i of a round explores its lease with lane i: the
//!   ordering, with its dom/wdeg weights and last conflict, and the Z that
//!   task i of the round before left. It explores at most a node budget,
//!   [`PROBE_NODES`] or less under a node limit, and prunes with the
//!   incumbent the round started with, tightened only by its own solutions.
//!   It sends back its probe, its best solution and its nodes.
//! - **Barrier.** In task order, the master offers each task's solution to
//!   the shared incumbent, whose ties go to the lexicographically smaller
//!   assignment, merges its probe into the pool and adds its nodes. Each
//!   solution is offered before its probe merges, so every cutoff in the pool
//!   is the cost of a solution that the incumbent holds or beats.
//! - **Limits.** The master checks the limits, the caller's cancellation and
//!   the observer's stop only before a round, and splits the nodes left over
//!   the round's tasks, so a run never passes the node limit. A time limit,
//!   a cancellation or a stop only decides after which round the search
//!   ends. Workers run under their own [`Control`] with no limits and no
//!   cancellation, so a clock or signal they sample decides nothing.
//! - **Roots.** The root is the only lease of round 0, and its propagation
//!   counts as one node of the root task. Each worker propagates its root
//!   before its first task, under the incumbent's bound when the search
//!   started, so every root is the same state; only the root task's counts.
//! - **Range faults.** A worker's own control records a range fault of its
//!   search, which then stops; a worker left without a root by one abandons
//!   every later task. The task reports the fault, and the master's merge
//!   passes it to the solve's control, which ends the search after the
//!   round ([`Control::stop_on_range_fault`]).
//! - **Termination and bounds** are those of [`phbfs`](super::phbfs) and its
//!   [`GlobalBound`]: between rounds no lease is outstanding, so an empty pool
//!   proves the incumbent optimal, or the instance infeasible without one.
//!
//! **Determinism.** For a given k, instance, inputs and node limit, every
//! round leases the same regions with the same lanes, budgets and incumbent,
//! whatever the thread count and whichever thread runs a task. A task is a
//! function of those inputs alone:
//!
//! - it starts by undoing to the root and replaying its path, which gives the
//!   same state whatever the thread ran before (the replay contract of
//!   [`SearchState`](super::SearchState));
//! - its worker's private incumbent is first reset to the round's
//!   incumbent, dropping whatever earlier tasks on that worker found, even
//!   in the same round ([`Incumbent::reset`]);
//! - its ordering and Z travel with its lane, and the lane forgets what it
//!   learned about created edges, whose generations are local to one
//!   thread's graph ([`NodeOrder::forget_created_edges`]);
//! - its worker counts nodes on a control of its own without limits, so no
//!   shared count or clock reaches it, and the search makes no random choice.
//!
//! The barrier then merges results in task order, so the pool, its ties and
//! the incumbent evolve identically, and so do the result, the node count
//! and what the observer sees.

use std::num::NonZeroUsize;
use std::panic;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use campion_core::{CancelSignal, Limits, Report as SolveReport, Statistics};

use super::dfs::{Dfs, IncumbentView, Root, Setup};
use super::events::SearchObserver;
use super::hbfs::BacktrackLimit;
use super::incumbent::{Incumbent, Solution};
use super::ordering::NodeOrder;
use super::phbfs::{GlobalBound, probe};
use super::pool::{Lease, Pool, Probe, Take};
use super::{Control, Decision};
use crate::certificate::Certificate;
use crate::exact::{ExactCost, Searched};
use crate::model::Instance;
use crate::working::{NoObserver, RangeFault, WorkerId};

/// The most search nodes that one task explores. It bounds the length of a
/// round, and so how far past a time limit a run can go.
pub(crate) const PROBE_NODES: u64 = 1_000;

/// Runs hybrid best-first search on `instance` under `assumptions` in rounds
/// of at most `tasks` tasks, on at most `threads` worker threads, each
/// searching with a clone of `order`, within the limits of `control`, and
/// returns the result, whose solution is the incumbent's. The master runs on
/// the calling thread and reports to `observer`; `setup.worker` tags its
/// events. The other arguments are those of [`dfs::run`](super::dfs::run),
/// less the kernel observer: no worker's kernel events are observed.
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
    tasks: NonZeroUsize,
) -> Searched<C> {
    view.refresh();
    let root_cutoff = view.upper_bound();
    // More threads than tasks would idle.
    let workers = threads.min(tasks).get();
    let mut rounds = Rounds::new(view, observer, control, setup, &order, tasks);
    // The receiver outlives the workers, so their sends never fail.
    let (report_sender, reports) = mpsc::channel();
    thread::scope(|scope| {
        let (task_senders, handles): (Vec<_>, Vec<_>) = (0..workers)
            .map(|index| {
                let (task_sender, tasks) = mpsc::channel();
                let worker = Worker {
                    instance,
                    setup: Setup {
                        worker: WorkerId(index),
                        ..setup
                    },
                    assumptions,
                    root_cutoff: root_cutoff.clone(),
                    reports: report_sender.clone(),
                };
                let order = order.clone();
                (task_sender, scope.spawn(move || worker.run(order, tasks)))
            })
            .unzip();
        drop(report_sender);
        while let Some(round) = rounds.next_round() {
            // A panicked worker's handle resumes its panic below.
            let Some(reports) = execute(round, &task_senders, &reports) else {
                break;
            };
            rounds.merge(reports);
        }
        // Workers end once their task channels close.
        drop(task_senders);
        let certificates: Vec<Option<Certificate>> = handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|payload| panic::resume_unwind(payload)))
            .collect();
        // Every root is the same state, so any certificate serves.
        rounds.finish(certificates.into_iter().flatten().next())
    })
}

/// What task position i carries from round to round, whichever thread runs
/// it: its ordering, its Z and its search nodes, which Z adapts to.
#[derive(Debug)]
pub(super) struct Lane<S> {
    order: S,
    backtrack_limit: BacktrackLimit,
    nodes: u64,
}

/// One task of a round: a lease to explore with a lane, within a node
/// budget, under the round's incumbent.
#[derive(Debug)]
pub(super) struct Task<C, S> {
    /// The task's position in its round, which is also its lane's.
    index: usize,
    lease: Lease<Decision, C>,
    lane: Lane<S>,
    /// The most search nodes the task explores, at least 1: its root or
    /// restored node and those of its dive.
    node_budget: u64,
    incumbent: Option<Arc<Solution<C, usize>>>,
}

/// What a task found: its probe, its best solution if it found a better one
/// than the round's incumbent, the search nodes it explored and the range
/// fault that stopped its worker, if one did.
#[derive(Debug)]
pub(super) struct TaskReport<C, S> {
    index: usize,
    lane: Lane<S>,
    probe: Probe<Decision, C>,
    solution: Option<Arc<Solution<C, usize>>>,
    nodes: u64,
    range_fault: Option<RangeFault>,
}

/// What a worker sends the master.
#[derive(Debug)]
enum Message<C, S> {
    /// The worker finished a task and is idle.
    Done { worker: usize, report: TaskReport<C, S> },
    /// The worker panicked, and its task will not return.
    Panicked,
}

/// The master of a deterministic search: it leases each round's regions,
/// merges the round's reports and reports to the caller's observer.
///
/// Its steps are separate methods so that tests can drive rounds without
/// threads.
pub(super) struct Rounds<'m, 'a, C: ExactCost, S, O> {
    pool: Pool<Decision, C>,
    view: &'m mut IncumbentView<'a, C>,
    observer: &'m mut O,
    control: &'m Control<'m>,
    setup: Setup,
    bound: GlobalBound<C>,
    /// The lane of each task position, `None` while its task runs.
    lanes: Vec<Option<Lane<S>>>,
}

impl<'m, 'a, C: ExactCost, S: NodeOrder + Clone, O: SearchObserver<C>> Rounds<'m, 'a, C, S, O> {
    /// Returns the master of rounds of at most `tasks` tasks, each lane with
    /// a clone of `order` and Z = 1, whose pool holds the root.
    pub(super) fn new(
        view: &'m mut IncumbentView<'a, C>,
        observer: &'m mut O,
        control: &'m Control<'m>,
        setup: Setup,
        order: &S,
        tasks: NonZeroUsize,
    ) -> Self {
        let lanes = (0..tasks.get())
            .map(|_| {
                Some(Lane {
                    order: order.clone(),
                    backtrack_limit: BacktrackLimit::new(),
                    nodes: 0,
                })
            })
            .collect();
        Self {
            pool: Pool::new(),
            view,
            observer,
            control,
            setup,
            bound: GlobalBound::new(setup.worker),
            lanes,
        }
    }

    /// Returns the tasks of the next round, or `None` if the search is over:
    /// every region is closed, a limit is reached or the observer asked to
    /// stop. The round leases the best queued regions, after the incumbent's
    /// bound has pruned the queue, at most one per lane and one per node
    /// left, and splits the nodes left over them.
    pub(super) fn next_round(&mut self) -> Option<Vec<Task<C, S>>> {
        if self.pool.is_exhausted() || self.control.must_stop() || self.observer.is_stop_requested() {
            return None;
        }
        self.view.refresh();
        let upper_bound = self.view.upper_bound();
        let top = C::pruning_top(upper_bound.clone(), self.setup.settings.epsilon);
        let nodes_left = self.control.nodes_left();
        let most = nodes_left.map_or(self.lanes.len(), |left| {
            usize::try_from(left).map_or(self.lanes.len(), |left| left.min(self.lanes.len()))
        });
        let mut leases = Vec::with_capacity(most);
        while leases.len() < most {
            match self.pool.take(upper_bound.clone(), top.clone()) {
                Take::Lease(lease) => leases.push(lease),
                // Between rounds no lease is outstanding, so the pool is
                // exhausted once nothing is queued.
                Take::Wait | Take::Done => break,
            }
        }
        if leases.is_empty() {
            return None;
        }
        let incumbent = self.view.best();
        let budgets = node_budgets(leases.len(), nodes_left);
        let tasks = leases
            .into_iter()
            .zip(budgets)
            .enumerate()
            .map(|(index, (lease, node_budget))| Task {
                index,
                lease,
                lane: self.lanes[index].take().expect("every lane is home between rounds"),
                node_budget,
                incumbent: incumbent.clone(),
            })
            .collect();
        Some(tasks)
    }

    /// Merges the reports of a round, in task order: offers each solution
    /// to the incumbent and passes it on if accepted, merges each probe into
    /// the pool, takes back each lane, counts each task's nodes and passes
    /// on its range fault. Then reports the global lower bound if it rose.
    pub(super) fn merge(&mut self, reports: Vec<TaskReport<C, S>>) {
        for report in reports {
            if let Some(solution) = report.solution {
                let is_accepted = self.view.incumbent().offer(solution.cost.clone(), &solution.assignment);
                if is_accepted && !self.observer.is_stop_requested() {
                    self.view.report_solution(
                        solution.cost.clone(),
                        &solution.assignment,
                        self.setup.worker,
                        self.observer,
                    );
                }
            }
            self.pool.merge(report.probe);
            self.lanes[report.index] = Some(report.lane);
            self.control.add_nodes(report.nodes);
            if let Some(fault) = report.range_fault {
                self.control.stop_on_range_fault(fault);
            }
        }
        if self.pool.is_root_explored() {
            self.bound.report_rise(&self.pool, self.view, self.observer);
        }
    }

    /// Returns the result of a finished search, with `certificate`, a root
    /// certificate of a worker. Its solution is the incumbent's. A search
    /// that closed every region without abandoning one proves its result.
    pub(super) fn finish(mut self, certificate: Option<Certificate>) -> Searched<C> {
        // An exhausted pool has explored its root.
        let is_proof = self.pool.is_exhausted() && !self.pool.has_abandoned();
        if is_proof {
            self.control.stop();
        }
        let outcome = self.bound.outcome(&self.pool, is_proof, self.view, self.observer);
        let statistics = Statistics {
            nodes: self.control.nodes(),
            elapsed: self.control.elapsed(),
        };
        Searched {
            report: SolveReport { outcome, statistics },
            certificate,
            components: None,
            nested_splits: None,
            symmetry: None,
        }
    }
}

/// Returns the node budget of each of `tasks` tasks, at most
/// [`PROBE_NODES`], that together explore at most `nodes_left` nodes, the
/// earlier tasks taking the remainder. Each budget is at least 1 when there
/// are at most `nodes_left` tasks.
fn node_budgets(tasks: usize, nodes_left: Option<u64>) -> impl Iterator<Item = u64> {
    let count = tasks as u64;
    (0..count).map(move |index| {
        let share = nodes_left.map_or(PROBE_NODES, |left| left / count + u64::from(index < left % count));
        share.min(PROBE_NODES)
    })
}

/// Runs `tasks` on the workers that `senders` reach, each idle worker
/// taking the next task, and returns their reports in task order, or `None`
/// if a worker panicked. The order in which tasks finish never matters.
fn execute<C, S>(
    tasks: Vec<Task<C, S>>,
    senders: &[Sender<Task<C, S>>],
    reports: &Receiver<Message<C, S>>,
) -> Option<Vec<TaskReport<C, S>>> {
    let count = tasks.len();
    let mut pending = tasks.into_iter();
    let send = |worker: usize, task| {
        senders[worker]
            .send(task)
            .expect("a worker receives tasks until the master drops its sender");
    };
    for (worker, task) in pending.by_ref().take(senders.len()).enumerate() {
        send(worker, task);
    }
    let mut slots: Vec<Option<TaskReport<C, S>>> = std::iter::repeat_with(|| None).take(count).collect();
    for _ in 0..count {
        match reports.recv().expect("a worker with a task reports before it ends") {
            Message::Done { worker, report } => {
                if let Some(task) = pending.next() {
                    send(worker, task);
                }
                let index = report.index;
                slots[index] = Some(report);
            }
            Message::Panicked => return None,
        }
    }
    Some(
        slots
            .into_iter()
            .map(|slot| slot.expect("every task reports once"))
            .collect(),
    )
}

/// What a worker needs besides its ordering and its tasks.
struct Worker<'w, 'a, C, S> {
    instance: &'a Instance<C>,
    setup: Setup,
    assumptions: &'w [Decision],
    /// The bound that every worker propagates its root under.
    root_cutoff: C,
    reports: Sender<Message<C, S>>,
}

impl<C: ExactCost, S: NodeOrder> Worker<'_, '_, C, S> {
    /// Explores each task it receives and reports what it found, until its
    /// task channel closes, and returns its root certificate, if it
    /// propagated its root and the cost type has one. The worker's search
    /// holds `order` only between tasks.
    fn run(self, order: S, tasks: Receiver<Task<C, S>>) -> Option<Certificate> {
        let worker = self.setup.worker.0;
        let _guard = ReportPanic {
            reports: self.reports.clone(),
        };
        let incumbent = Incumbent::new();
        let mut view = IncumbentView::new(self.instance, &incumbent);
        // No limit and no cancellation, so the search never stops on its own
        // and reads no shared count or signal.
        let control = Control::new(Limits::default(), CancelSignal::default());
        let mut quiet = NoObserver;
        let mut search = Dfs::new(
            self.instance,
            self.setup,
            order,
            self.assumptions,
            &control,
            &mut view,
            &mut quiet,
            NoObserver,
        );
        let mut root: Option<Root> = None;
        for task in tasks {
            if root.is_none() {
                // Only a range fault stops a worker's own control.
                root = search.propagate_root(self.root_cutoff.clone());
            }
            let report = match &root {
                Some(root) => explore(&mut search, &incumbent, root, task),
                None => abandon(task),
            };
            let report = TaskReport {
                range_fault: control.range_fault(),
                ..report
            };
            self.reports
                .send(Message::Done { worker, report })
                .expect("the master receives until every worker has ended");
        }
        root.and_then(|root| root.certificate)
    }
}

/// Explores `task` in `search`, whose root is `root` and whose incumbent is
/// `incumbent`, and returns its report. The task's lane is the search's
/// ordering while it runs.
fn explore<C: ExactCost, S: NodeOrder>(
    search: &mut Dfs<'_, '_, C, S, NoObserver, NoObserver>,
    incumbent: &Incumbent<C, usize>,
    root: &Root,
    task: Task<C, S>,
) -> TaskReport<C, S> {
    let Task {
        index,
        lease,
        mut lane,
        node_budget,
        incumbent: round_incumbent,
    } = task;
    // An earlier task of this round may have run on this worker and left a
    // better solution, so the private incumbent takes exactly the round's.
    incumbent.reset(
        round_incumbent
            .as_deref()
            .map(|best| (best.cost.clone(), best.assignment.as_slice())),
    );
    let first_epoch = incumbent.epoch();
    let first_node = search.nodes();
    // The root's propagation is the root task's first node.
    let is_root = lease.path.is_empty();
    search.swap_order(&mut lane.order);
    lane.backtrack_limit.count_restore(lease.path.len());
    let limit = lane.backtrack_limit.dive_limit().with_nodes(node_budget - 1);
    let probe = probe(search, root, lease, limit);
    let nodes = search.nodes() - first_node + u64::from(is_root);
    lane.nodes += nodes;
    lane.backtrack_limit.adapt(lane.nodes);
    search.swap_order(&mut lane.order);
    lane.order.forget_created_edges();
    let solution = if incumbent.epoch() == first_epoch {
        None
    } else {
        incumbent.best()
    };
    TaskReport {
        index,
        lane,
        probe,
        solution,
        nodes,
        range_fault: None,
    }
}

/// Returns the report of `task` on a worker without a root, which abandons
/// the leased region.
fn abandon<C: ExactCost, S>(task: Task<C, S>) -> TaskReport<C, S> {
    TaskReport {
        index: task.index,
        lane: task.lane,
        probe: Probe {
            lease: task.lease.id,
            below: Vec::new(),
            open: Vec::new(),
            abandoned: task.lease.bound,
            cutoff: C::INFINITY,
        },
        solution: None,
        nodes: 0,
        range_fault: None,
    }
}

/// Tells the master if the worker that holds it panics, so that the master
/// stops waiting for its task.
struct ReportPanic<C, S> {
    reports: Sender<Message<C, S>>,
}

impl<C, S> Drop for ReportPanic<C, S> {
    fn drop(&mut self) {
        if thread::panicking() {
            // The master may be gone already; then nobody waits.
            let _ = self.reports.send(Message::Panicked);
        }
    }
}

#[cfg(test)]
mod tests;
