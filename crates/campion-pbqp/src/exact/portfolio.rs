//! Portfolios of exact and primal workers that share one incumbent;
//! see [Portfolios](super#portfolios).
//!
//! [`run`] is the one mechanism behind every exact solve: a plain
//! [`solve`](super::solve) is a portfolio of one worker, which runs on the
//! calling thread and spawns nothing.

use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::num::{NonZeroU64, NonZeroUsize};
use std::panic;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

use campion_core::{Bound, Direction, Outcome, Report, Solution as CoreSolution, SolutionChecker, Statistics};

use super::{
    Branching, Certificate, Config, ExactCost, Inputs, Observer, Searched, SolveError, Solved, Strategy, heuristic,
    offer_warm_start, run_worker, scaled_instance, validate,
};
use crate::model::Instance;
use crate::propagation::Stop;
use crate::search::board::Board;
use crate::search::components::Composition;
use crate::search::dfs::SharedRemoval;
use crate::search::events::{SearchEvent, SearchEventKind, SearchObserver};
use crate::search::{Control, Incumbent};
use crate::working::{NoObserver, WorkerId};
use crate::{fusion, lns, local_search};

pub(crate) mod primal;
mod text;

pub use text::ParsePortfolioError;

/// What a [`Worker`] runs: complete search under an exact configuration, or
/// a primal search that only offers solutions.
///
/// A primal worker runs until the solve stops, without limits of its own,
/// and shares the incumbent: see [Portfolios](super#portfolios).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerKind {
    /// Branch and bound, which can prove the result.
    Exact(Config),
    /// Local search, `pbqp.ls_descent` or `pbqp.ls_tabu`.
    LocalSearch(local_search::Config),
    /// Large neighbourhood search, `pbqp.lns`.
    Lns(lns::Config),
    /// Fusion over a solution pool, `pbqp.fusion`.
    Fusion(fusion::Config),
}

impl WorkerKind {
    /// Returns the exact configuration of an exact worker.
    pub const fn exact(&self) -> Option<&Config> {
        match self {
            Self::Exact(config) => Some(config),
            Self::LocalSearch(_) | Self::Lns(_) | Self::Fusion(_) => None,
        }
    }
}

impl From<Config> for WorkerKind {
    fn from(config: Config) -> Self {
        Self::Exact(config)
    }
}

impl From<local_search::Config> for WorkerKind {
    fn from(config: local_search::Config) -> Self {
        Self::LocalSearch(config)
    }
}

impl From<lns::Config> for WorkerKind {
    fn from(config: lns::Config) -> Self {
        Self::Lns(config)
    }
}

impl From<fusion::Config> for WorkerKind {
    fn from(config: fusion::Config) -> Self {
        Self::Fusion(config)
    }
}

/// One worker of a [`Portfolio`]: what it runs and the smallest thread count
/// that includes it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Worker {
    pub kind: WorkerKind,
    /// The smallest thread count that selects the worker.
    pub threads: NonZeroUsize,
}

impl Worker {
    /// A worker of `kind` that every thread count includes.
    pub fn new(kind: impl Into<WorkerKind>) -> Self {
        Self {
            kind: kind.into(),
            threads: NonZeroUsize::MIN,
        }
    }
}

/// An ordered list of workers, from which a thread count selects, and
/// whether its exact workers share the root regions they close.
///
/// It has a text form, which [`Display`] prints and
/// [`FromStr`](std::str::FromStr) parses; see [Portfolios](super#portfolios).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Portfolio {
    workers: Vec<Worker>,
    shares_regions: bool,
}

/// Why [`Portfolio::new`] refused a list of workers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortfolioError {
    /// The list has no worker.
    Empty,
    /// No worker has a smallest thread count of 1, so one thread would
    /// select none.
    NoSingleThreadWorker,
    /// The worker at `index`, from 0, seeds with an RN configuration that
    /// has no id, which the text form cannot name.
    UnnamedSeed { index: usize },
    /// The worker at `index`, from 0, searches under
    /// [`Strategy::ParallelHbfs`] or [`Strategy::DeterministicHbfs`], which
    /// need threads of their own, while a portfolio runs each worker on one
    /// thread.
    ParallelWorker { index: usize },
    /// `threads` threads would select a primal worker first, while the
    /// first worker of a selection runs on the calling thread and must be
    /// able to prove.
    FirstWorkerNotComplete { threads: NonZeroUsize },
}

impl Display for PortfolioError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => write!(formatter, "a portfolio needs a worker"),
            Self::NoSingleThreadWorker => write!(formatter, "a portfolio needs a worker at threads=1"),
            Self::UnnamedSeed { index } => {
                write!(
                    formatter,
                    "worker {} seeds with an RN configuration that has no id",
                    index + 1
                )
            }
            Self::ParallelWorker { index } => {
                write!(
                    formatter,
                    "worker {} searches in parallel on threads of its own",
                    index + 1
                )
            }
            Self::FirstWorkerNotComplete { threads } => {
                write!(formatter, "threads={threads} would select a primal worker first")
            }
        }
    }
}

impl Error for PortfolioError {}

impl Portfolio {
    /// Returns the portfolio of `workers`, in order, without sharing.
    ///
    /// # Errors
    ///
    /// Refuses an empty list, a list without a worker at one thread, an
    /// exact worker whose RN seed has no [id](heuristic::Config::id), an
    /// exact worker under [`Strategy::ParallelHbfs`] or
    /// [`Strategy::DeterministicHbfs`], and a list from which some thread
    /// count would select a primal worker first.
    pub fn new(workers: Vec<Worker>) -> Result<Self, PortfolioError> {
        if workers.is_empty() {
            return Err(PortfolioError::Empty);
        }
        if !workers.iter().any(|worker| worker.threads == NonZeroUsize::MIN) {
            return Err(PortfolioError::NoSingleThreadWorker);
        }
        let exact = |worker: &Worker| worker.kind.exact().copied();
        if let Some(index) = workers
            .iter()
            .position(|worker| exact(worker).is_some_and(|config| config.seed.is_some_and(|seed| seed.id().is_none())))
        {
            return Err(PortfolioError::UnnamedSeed { index });
        }
        if let Some(index) = workers
            .iter()
            .position(|worker| exact(worker).is_some_and(|config| config.strategy.is_parallel()))
        {
            return Err(PortfolioError::ParallelWorker { index });
        }
        // Thread count t selects first the first worker whose smallest
        // thread count is at most t, so a primal worker comes first exactly
        // when every worker before it has a larger one, at t = its own.
        for (index, worker) in workers.iter().enumerate() {
            let is_first_at_own_threads = workers[..index].iter().all(|earlier| earlier.threads > worker.threads);
            if exact(worker).is_none() && is_first_at_own_threads {
                return Err(PortfolioError::FirstWorkerNotComplete {
                    threads: worker.threads,
                });
            }
        }
        Ok(Self {
            workers,
            shares_regions: false,
        })
    }

    /// The workers of `pbqp.portfolio_primal`, a benchmark-only list, each
    /// at one thread:
    ///
    /// 1. `pbqp.dfs_bab_wdeg_edac`, the default solver;
    /// 2. `pbqp.lns`;
    /// 3. `pbqp.ls_descent`;
    /// 4. `pbqp.fusion`.
    ///
    /// The primal workers start from their own RN and adopt the shared
    /// incumbent as they go.
    pub fn primal() -> Self {
        let workers = vec![
            Worker::new(Config::DFS_BAB_WDEG_EDAC),
            Worker::new(lns::Config::default()),
            Worker::new(local_search::Config::default()),
            Worker::new(fusion::Config::default()),
        ];
        Self::new(workers).expect("the primal portfolio is valid")
    }

    /// Returns the workers, in order.
    pub fn workers(&self) -> &[Worker] {
        &self.workers
    }

    /// Returns the portfolio whose exact workers share the root regions they
    /// close if `on`; see [Portfolios](super#portfolios).
    #[must_use]
    pub fn with_shared_regions(self, on: bool) -> Self {
        Self {
            shares_regions: on,
            ..self
        }
    }

    /// Returns whether the exact workers share the root regions they close.
    pub fn shares_regions(&self) -> bool {
        self.shares_regions
    }

    /// Returns the workers that run on `threads` threads: those whose
    /// smallest thread count is at most `threads`, in order, and at most
    /// `threads` of them.
    pub fn select(&self, threads: NonZeroUsize) -> Vec<Worker> {
        self.workers
            .iter()
            .filter(|worker| worker.threads <= threads)
            .take(threads.get())
            .copied()
            .collect()
    }
}

impl Default for Portfolio {
    /// The workers of `pbqp.portfolio`, each at one thread, so a thread count
    /// selects a prefix:
    ///
    /// 1. `pbqp.dfs_bab_wdeg_edac`, the default solver, so one thread repeats
    ///    it;
    /// 2. `pbqp.hbfs_wdeg_edac`, seeded by `pbqp.rn_early_llvm`;
    /// 3. `pbqp.dfs_bab_wdeg_edac_luby`, seeded by `pbqp.rn_early_ratio`;
    /// 4. `pbqp.dfs_bab_wdeg_fdac`, `pbqp.dfs_bab_wdeg_edac_rii` and
    ///    `pbqp.dfs_bab_edac`, without a seed;
    /// 7. `pbqp.dfs_bab_wdeg_edac` restarting with a Luby unit of 1,000,
    ///    without a seed;
    /// 8. `pbqp.hbfs_wdeg_edac` with d-way branching, without a seed.
    ///
    /// No two workers run the same seed: the later ones start from the
    /// shared incumbent. The exact workers share the root regions they close.
    fn default() -> Self {
        let unseeded = |config: Config| Config { seed: None, ..config };
        let workers = [
            Config::DFS_BAB_WDEG_EDAC,
            Config {
                seed: Some(heuristic::Config::RN_EARLY_LLVM),
                ..Config::HBFS_WDEG_EDAC
            },
            Config {
                seed: Some(heuristic::Config::RN_EARLY_RATIO),
                ..Config::DFS_BAB_WDEG_EDAC_LUBY
            },
            unseeded(Config::DFS_BAB_WDEG_FDAC),
            unseeded(Config::DFS_BAB_WDEG_EDAC_RII),
            unseeded(Config::DFS_BAB_EDAC),
            Config {
                strategy: Strategy::LubyDfs {
                    unit: NonZeroU64::new(1_000).unwrap(),
                },
                ..unseeded(Config::DFS_BAB_WDEG_EDAC)
            },
            Config {
                branching: Branching::DWay,
                ..unseeded(Config::HBFS_WDEG_EDAC)
            },
        ];
        Self {
            workers: workers.into_iter().map(Worker::new).collect(),
            shares_regions: true,
        }
    }
}

/// Runs `worker` as `WorkerId(index)` with the shared `incumbent` and
/// `control`, on `scaled` if it is an exact worker under VAC, sharing closed
/// regions through `board` if it is an exact worker and there is one, and
/// splitting its root under `composition`. An
/// exact worker that proves its result, or that is the last of `exact_left`
/// to finish, stops the solve, which ends the primal workers.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate input of the worker; a struct would only regroup them"
)]
fn run_one<C: ExactCost, O: SearchObserver<C>>(
    instance: &Instance<C>,
    scaled: Option<&Instance<C>>,
    worker: &Worker,
    stop: Stop,
    inputs: &Inputs,
    incumbent: &Incumbent<C, usize>,
    control: &Control,
    exact_left: &AtomicUsize,
    board: Option<&Board<SharedRemoval<C>>>,
    composition: Composition,
    index: usize,
    observer: &mut O,
) -> Searched<C> {
    let id = WorkerId(index);
    match worker.kind {
        WorkerKind::Exact(config) => {
            let solved = run_worker(
                instance,
                scaled,
                config,
                stop,
                inputs,
                incumbent,
                control,
                id,
                observer,
                NoObserver,
                board,
                composition,
            );
            let proves = matches!(solved.report.outcome, Outcome::Optimal { .. } | Outcome::Infeasible);
            if exact_left.fetch_sub(1, Ordering::Relaxed) == 1 || proves {
                control.stop();
            }
            solved
        }
        WorkerKind::LocalSearch(config) => {
            primal::run(instance, id, inputs, incumbent, control, observer, |shared, offer| {
                local_search::solve_shared(instance, config, shared, offer)
            })
        }
        WorkerKind::Lns(config) => primal::run(instance, id, inputs, incumbent, control, observer, |shared, offer| {
            lns::solve_shared(instance, config, shared, offer).report
        }),
        WorkerKind::Fusion(config) => {
            primal::run(instance, id, inputs, incumbent, control, observer, |shared, offer| {
                fusion::solve_shared(instance, config, shared, offer).report
            })
        }
    }
}

/// Solves `instance` with `workers`, worker i as `WorkerId(i)`, under `stop`
/// below the root, sharing one incumbent and the limits of `inputs`, and
/// reports the progress of all to `observer` on the calling thread. If
/// `shares_regions` and more than one worker is exact, the exact workers
/// share closed root regions through one board, which lives as long as the
/// solve.
///
/// Worker 0 runs on the calling thread, which also runs the observer; each
/// other worker runs on a thread of its own and sends its solutions and
/// bounds over a channel. A worker that proves its result stops the others.
/// A worker that meets a range fault stops them too, and the solve returns
/// [`SolveError::ComponentRange`]. A lone exact worker may split its root
/// into components ([`composition`]).
pub(crate) fn run<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    workers: &[Worker],
    shares_regions: bool,
    stop: Stop,
    inputs: &Inputs,
    observer: &mut O,
) -> Result<Solved<C>, SolveError> {
    let control = Control::new(inputs.limits, inputs.cancel_signal());
    let exact = workers.iter().filter_map(|worker| worker.kind.exact());
    validate(instance, inputs, exact.map(|config| config.strategy))?;
    let scaled = workers
        .iter()
        .map(|worker| match worker.kind.exact() {
            Some(&config) => scaled_instance(instance, config),
            None => Ok(None),
        })
        .collect::<Result<Vec<_>, _>>()?;
    let incumbent = Incumbent::new();
    let exact_count = workers.iter().filter(|worker| worker.kind.exact().is_some()).count();
    let exact_left = AtomicUsize::new(exact_count);
    let board = (shares_regions && exact_count > 1).then(Board::new);
    let composition = composition::<C>(workers, inputs);
    offer_warm_start(instance, inputs, &incumbent);
    let (first, others) = workers.split_first().expect("a solve has a worker");
    let (sender, receiver) = mpsc::channel();
    let mut coordinator = Coordinator::new(instance.direction(), observer, &control);
    let reports = thread::scope(|scope| {
        let handles: Vec<_> = (1..)
            .zip(others)
            .zip(&scaled[1..])
            .map(|((index, worker), scaled)| {
                let mut remote = Remote { sender: sender.clone() };
                let (incumbent, control, exact_left, board) = (&incumbent, &control, &exact_left, board.as_ref());
                scope.spawn(move || {
                    let _guard = StopOnPanic(control);
                    run_one(
                        instance,
                        scaled.as_ref(),
                        worker,
                        stop,
                        inputs,
                        incumbent,
                        control,
                        exact_left,
                        board,
                        composition,
                        index,
                        &mut remote,
                    )
                })
            })
            .collect();
        // The channel closes once every other worker has finished.
        drop(sender);
        let mut inline = Inline {
            coordinator: &mut coordinator,
            receiver: (!others.is_empty()).then_some(&receiver),
        };
        let first = {
            let _guard = StopOnPanic(&control);
            run_one(
                instance,
                scaled[0].as_ref(),
                first,
                stop,
                inputs,
                &incumbent,
                &control,
                &exact_left,
                board.as_ref(),
                composition,
                0,
                &mut inline,
            )
        };
        for message in &receiver {
            coordinator.forward(message);
        }
        let others = handles
            .into_iter()
            .map(|handle| handle.join().unwrap_or_else(|payload| panic::resume_unwind(payload)));
        let mut reports = vec![first];
        reports.extend(others);
        reports
    });
    if let Some(fault) = control.range_fault() {
        return Err(SolveError::ComponentRange {
            component: fault.component,
        });
    }
    Ok(combine(instance, reports, &incumbent, &control))
}

/// Returns how the search of `workers` composes its root's components
/// under `inputs` ([Components](super#components)): one exact worker under
/// [`Strategy::Dfs`], without a discrepancy limit, VAC or the LAP clique
/// bound, on a cost type that splits, composes them on one thread, or on
/// several if `inputs` allows more than one. Every other solve is unsplit.
fn composition<C: ExactCost>(workers: &[Worker], inputs: &Inputs) -> Composition {
    let [worker] = workers else {
        return Composition::Unsplit;
    };
    let splits = worker
        .kind
        .exact()
        .is_some_and(|config| config.strategy == Strategy::Dfs && config.vac.is_none() && !config.lap);
    if !splits || inputs.discrepancy_limit.is_some() || !<C as super::sealed::Sealed>::SPLITS {
        Composition::Unsplit
    } else if inputs.threads.get() > 1 {
        Composition::Parallel {
            threads: inputs.threads,
        }
    } else {
        Composition::Sequential
    }
}

/// Stops every worker if the thread that holds it panics, so that the others
/// end and the panic reaches the caller.
struct StopOnPanic<'c>(&'c Control<'c>);

impl Drop for StopOnPanic<'_> {
    fn drop(&mut self) {
        if thread::panicking() {
            self.0.stop();
        }
    }
}

/// The progress that a worker on another thread sends to the coordinator.
#[derive(Debug)]
struct Message<C> {
    worker: WorkerId,
    progress: Progress<C>,
}

#[derive(Debug)]
enum Progress<C> {
    Solution { cost: C, assignment: Vec<usize> },
    Bound(C),
}

/// Passes the progress of every worker to the caller's observer, so that it
/// keeps the [`Observer`] contract across workers: solutions that strictly
/// improve and bounds that tighten, in the problem's direction.
pub(super) struct Coordinator<'o, C, O: ?Sized> {
    direction: Direction,
    observer: &'o mut O,
    control: &'o Control<'o>,
    /// The cost of the best solution passed on, if any.
    best: Option<C>,
    /// The tightest bound passed on, if any.
    tightest: Option<TightenedBound<C>>,
    /// Whether the observer asked to stop, after which it receives nothing.
    is_stopped: bool,
}

/// A bound passed on, and the worker that found it.
#[derive(Debug, Clone, Copy)]
struct TightenedBound<C> {
    bound: C,
    worker: WorkerId,
}

impl<'o, C: ExactCost, O: Observer<C> + ?Sized> Coordinator<'o, C, O> {
    pub(super) fn new(direction: Direction, observer: &'o mut O, control: &'o Control<'o>) -> Self {
        Self {
            direction,
            observer,
            control,
            best: None,
            tightest: None,
            is_stopped: false,
        }
    }

    fn forward(&mut self, message: Message<C>) {
        match message.progress {
            Progress::Solution { cost, assignment } => self.on_solution(cost, &assignment),
            Progress::Bound(bound) => self.on_bound(message.worker, bound),
        }
    }

    /// Passes on a solution better than every one passed on before.
    fn on_solution(&mut self, cost: C, assignment: &[usize]) {
        let is_improvement = self
            .best
            .clone()
            .is_none_or(|best| self.direction.is_better(cost.clone(), best));
        if self.is_stopped || !is_improvement {
            return;
        }
        self.best = Some(cost.clone());
        let flow = self.observer.on_solution(cost, assignment);
        self.stop_on_break(flow.is_break());
    }

    /// Passes on a bound of `worker` that is tighter than every bound passed
    /// on before. A worker's own bounds tighten strictly before conversion to
    /// the caller's scale, as the [`Observer`] contract allows, so a bound of
    /// the worker that gave the tightest is passed on even when rounding
    /// made it equal.
    fn on_bound(&mut self, worker: WorkerId, bound: C) {
        if self.is_stopped {
            return;
        }
        // A bound is tighter when it is worse as a cost: higher when minimising.
        let is_tightening = self.tightest.as_ref().is_none_or(|tightest| {
            self.direction.is_better(tightest.bound.clone(), bound.clone()) || worker == tightest.worker
        });
        if !is_tightening {
            return;
        }
        self.tightest = Some(TightenedBound {
            bound: bound.clone(),
            worker,
        });
        let flow = self.observer.on_bound(bound);
        self.stop_on_break(flow.is_break());
    }

    /// Stops every worker if the observer asked to stop.
    fn stop_on_break(&mut self, is_break: bool) {
        if is_break {
            self.is_stopped = true;
            self.control.interrupt();
        }
    }
}

/// The search observer of worker 0, on the calling thread: it passes the
/// worker's own progress to the coordinator, and the progress that other
/// workers sent so far at each search node and each progress event.
pub(super) struct Inline<'i, 'o, C, O: ?Sized> {
    coordinator: &'i mut Coordinator<'o, C, O>,
    /// The other workers' messages, or `None` when worker 0 runs alone.
    receiver: Option<&'i Receiver<Message<C>>>,
}

impl<'i, 'o, C, O: ?Sized> Inline<'i, 'o, C, O> {
    /// The search observer of worker 0 running alone.
    pub(super) fn alone(coordinator: &'i mut Coordinator<'o, C, O>) -> Self {
        Self {
            coordinator,
            receiver: None,
        }
    }
}

impl<C: ExactCost, O: Observer<C> + ?Sized> SearchObserver<C> for Inline<'_, '_, C, O> {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        match event.kind {
            SearchEventKind::Solution { cost, assignment } => self.coordinator.on_solution(cost, assignment),
            SearchEventKind::LowerBound { bound } => self.coordinator.on_bound(event.worker, bound),
            SearchEventKind::Open { .. } | SearchEventKind::Fail { .. } | SearchEventKind::Leaf { .. } => {}
            SearchEventKind::Branch { .. }
            | SearchEventKind::Prune { .. }
            | SearchEventKind::Cut { .. }
            | SearchEventKind::Close { .. }
            | SearchEventKind::Suspend { .. }
            | SearchEventKind::Park { .. }
            | SearchEventKind::Restart
            | SearchEventKind::Restore { .. }
            | SearchEventKind::Discard { .. } => return,
        }
        if let Some(receiver) = self.receiver {
            for message in receiver.try_iter() {
                self.coordinator.forward(message);
            }
        }
    }
}

/// The search observer of a worker on another thread, which sends its
/// solutions and bounds to the coordinator.
struct Remote<C> {
    sender: Sender<Message<C>>,
}

impl<C: Clone> SearchObserver<C> for Remote<C> {
    fn observe(&mut self, event: SearchEvent<'_, C>) {
        let progress = match event.kind {
            SearchEventKind::Solution { cost, assignment } => Progress::Solution {
                cost,
                assignment: assignment.to_vec(),
            },
            SearchEventKind::LowerBound { bound } => Progress::Bound(bound),
            _ => return,
        };
        let message = Message {
            worker: event.worker,
            progress,
        };
        self.sender
            .send(message)
            .expect("the coordinator receives until every worker has finished");
    }
}

/// Returns the result of a solve of `instance` whose workers reported
/// `reports`, worker i at index i:
///
/// - `Optimal` or `Infeasible` if a worker proved it, taking the lowest
///   such worker. An optimum is the incumbent's final solution: the proof
///   holds for any incumbent no dearer than the prover's cutoffs, and an
///   equal-cost replacement may come after it.
/// - Otherwise the incumbent's solution, if any, with the tightest bound of
///   any worker in the instance's direction, never better than the
///   solution's cost. Each worker covers the whole tree, so each bound holds
///   for the whole problem.
///
/// The statistics sum the workers' nodes, and the witness is the root bound
/// of the certificate with the highest bound, the lowest worker on ties.
fn combine<C: ExactCost>(
    instance: &Instance<C>,
    reports: Vec<Searched<C>>,
    incumbent: &Incumbent<C, usize>,
    control: &Control,
) -> Solved<C> {
    let direction = instance.direction();
    let solution = incumbent.best().map(|best| {
        CoreSolution::new(best.assignment.clone(), best.cost.clone()).expect("the incumbent holds finite costs")
    });
    let proved = reports
        .iter()
        .map(|solved| &solved.report.outcome)
        .find(|outcome| matches!(outcome, Outcome::Optimal { .. } | Outcome::Infeasible));
    let outcome = match (proved, solution) {
        (Some(Outcome::Infeasible), solution) => {
            debug_assert!(solution.is_none(), "an infeasible solve has no solution");
            Outcome::Infeasible
        }
        (Some(_), Some(solution)) => Outcome::Optimal { solution, witness: () },
        (Some(_), None) => unreachable!("an optimal worker leaves its solution in the incumbent"),
        (None, solution) => {
            let tightest = reports
                .iter()
                .filter_map(|solved| solved.report.outcome.bound())
                .reduce(|tightest, bound| {
                    if direction.is_better(tightest.clone(), bound.clone()) {
                        bound
                    } else {
                        tightest
                    }
                });
            let value = match (&solution, tightest.clone()) {
                // A bound past the solution's cost is clamped to it.
                (Some(solution), Some(bound)) if direction.is_better(solution.cost(), bound.clone()) => {
                    Some(solution.cost())
                }
                _ => tightest,
            };
            let bound = value.map(Bound::from);
            match solution {
                Some(solution) => Outcome::Feasible { solution, bound },
                None => Outcome::Unknown { bound },
            }
        }
    };
    let nodes = reports.iter().map(|solved| solved.report.statistics.nodes).sum();
    // Only a lone worker splits its root, or below it.
    let components = reports.iter().find_map(|solved| solved.components);
    let nested_splits = reports.iter().find_map(|solved| solved.nested_splits);
    let mut certificate = None;
    for solved in reports {
        let Some(candidate) = solved.certificate else {
            continue;
        };
        if certificate
            .as_ref()
            .is_none_or(|best: &Certificate| candidate.bound() > best.bound())
        {
            certificate = Some(candidate);
        }
    }
    let report = Report {
        outcome,
        statistics: Statistics {
            nodes,
            elapsed: control.elapsed(),
        },
    };
    Solved::new(
        report,
        certificate,
        instance,
        control.reason(),
        components,
        nested_splits,
    )
}
