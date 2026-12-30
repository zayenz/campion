//! Local search on gain vectors: descent with restarts, and tabu search.
//!
//! [`solve`] improves the RN heuristic's solution by the method that
//! [`Config::method`] names. [`Method::Descent`] is iterated conditional
//! modes (ICM, Besag 1986), the min-conflicts descent of Minton et al. (1992),
//! with seeded restarts. [`Method::Tabu`] is the tabu search of TabuCol
//! (Galinier and Hao 1999), with randomised tenure and aspiration. Both search
//! from RN's assignment, also when that has an infinite cost, which
//! [`heuristic::solve`] does not report.
//!
//! **Scores.** Every option a of every node i keeps a gain,
//! c_i(a) + Σ_j C_ij(a, x_j) over the neighbours j and their current options
//! x_j, in the instance's normalised costs. A gain is a pair: the number of
//! ∞ terms and the sum of the finite ones, compared with the fewest ∞ terms
//! first and then the lowest sum, so violations count before any finite cost
//! without a big-M penalty. A move updates the gains of the moved node's
//! neighbours in O(degree · d). On i64 the finite sums are exact i128 sums;
//! on f64 they round, which can only change which move the search makes.
//! The gains are the n × d move-delta table of tabu search: moving i from x_i
//! to a changes the score by the gain of a less the gain of x_i.
//!
//! # Descent
//!
//! **Move rule.** A descent takes nodes from a first-in, first-out worklist:
//! every node in id order for the first descent, and after a restart the
//! changed nodes and their neighbours. It moves the node to its option of
//! least gain, ties to the lowest option, if that gain is strictly below the
//! gain of its current option, and then queues the node's neighbours that
//! are not queued. The descent ends when the worklist is empty, at an
//! assignment that no single move improves. Descent draws no random numbers.
//!
//! **Restart rule.** After each descent, an assignment of lower score than
//! the best one becomes the best, and the restart strength k returns to 2;
//! otherwise k grows by one, and wraps back to 2 once it exceeds the number
//! of movable nodes, those with at least two options of finite unary cost.
//! A restart returns to the best assignment, draws a root uniformly among
//! the movable nodes and takes the first k movable nodes in breadth-first
//! order from it, continuing from the next movable nodes after the root if
//! its component has fewer. Each of them moves to an option of finite unary
//! cost other than its current one, drawn uniformly. At the largest k a
//! restart draws every movable node anew.
//!
//! # Tabu search
//!
//! **Move rule.** Each iteration makes one move. A node pays when the gain of
//! its current option is not zero, and only a paying node moves, since moving
//! any other node cannot lower the score. Among the moves of paying nodes to
//! another option, an iteration makes the allowed move of least resulting
//! score, also when that score is above the current one, with ties drawn
//! uniformly. If no move is allowed, it makes the move of least resulting
//! score, with ties drawn uniformly. The search ends when no paying node has
//! a second option.
//!
//! **Tenure.** A node that moves may not move again for the next
//! L + ⌊0.6 · F⌋ iterations, where L is drawn uniformly from 0 to 9 and F is
//! the number of paying nodes before the move: TabuCol's tenure, with paying
//! nodes in place of conflicting ones. TabuCol only keeps the node from its
//! old option. On instances whose nodes have many options of equal gain, such
//! as CELAR's, that lets a few nodes walk among equal options without end, so
//! here the whole node is tabu.
//!
//! **Aspiration.** A tabu move is allowed when its resulting score is
//! strictly below every score the search has reached.
//!
//! **Best assignment.** A turn is an iteration whose move does not lower the
//! score, so the assignment before it is a local minimum of the search's
//! path. At each turn and when the search stops, an assignment of lower score
//! than the best one becomes the best.
//!
//! # Common rules
//!
//! **Budget.** Each move of a descent, each change of a restart and each
//! iteration of tabu search counts as one move. [`Limits::nodes`] caps the
//! moves and [`Limits::time`] the wall-clock time; both are checked before
//! every move, and the time also at least every 1024 nodes that a descent
//! takes from its worklist. With neither limit, descent stops after RN and
//! one descent, since restarts have no end of their own, and tabu search
//! stops at its first turn. The solve also stops when the observer stops it,
//! when no node is movable after the first descent, and when tabu search
//! ends.
//!
//! **Determinism.** The solve draws from one `SplitMix64` that
//! [`Config::seed`] seeds, so the same instance, configuration and move
//! limit give the same moves, solutions and outcome on every run. A time
//! limit stops it at a point that depends on the machine. Only a strictly
//! lower score replaces the best assignment. The incumbent, the solution the
//! outcome reports, breaks ties by (cost, lexicographic assignment): an assignment that a descent ends at or a turn of tabu search
//! passes, at the incumbent's cost and lexicographically smaller, replaces
//! it, without moving the best assignment or telling the observer.
//!
//! **Results.** Each best assignment of finite score gets its cost from the
//! checker, [`SolutionChecker::recompute_cost`] over the original tables,
//! never from the gain sums, and the observer hears of it if that cost is
//! below every cost reported before. The outcome is
//! [`Outcome::Optimal`] when RN's reductions solve the instance, as for
//! [`heuristic::solve`] but with the cost from the checker, or when a reported
//! assignment chooses only entries of normalised cost zero, which no
//! assignment beats; RN's [`Outcome::Infeasible`] stays infeasible. Otherwise
//! it is [`Outcome::Feasible`] with the incumbent and no lower bound, or
//! [`Outcome::Unknown`] if no assignment of finite cost was found.
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_pbqp::Instance;
//! use campion_pbqp::local_search::{self, Config, Method};
//!
//! // Four nodes that pay 5 for each pair that agrees, with two options each.
//! // The reductions leave the complete graph to RN.
//! let mut builder = Instance::<i64>::builder();
//! let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0, 1])).collect::<Result<_, _>>()?;
//! let differ = builder.add_matrix(2, 2, vec![5, 0, 0, 5])?;
//! for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
//!     builder.add_edge(nodes[first], nodes[second], differ)?;
//! }
//! let instance = builder.build()?;
//!
//! let limits = Limits { nodes: Some(1000), ..Limits::default() };
//! for method in [Method::Descent, Method::Tabu] {
//!     let report = local_search::solve(&instance, Config { method, seed: 7 }, limits);
//!     assert_eq!(report.outcome.status(), Status::Feasible);
//!     assert_eq!(report.outcome.solution().unwrap().cost(), 12);
//! }
//! assert_eq!(Method::Tabu.id(), "pbqp.ls_tabu");
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::collections::VecDeque;
use std::num::NonZeroU64;
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Cost, Limits, Outcome, Report, Solution, SolutionChecker, Statistics, StopReason};
use campion_random::SplitMix64;

use crate::exact::{ExactCost, Observer, Shared, Unobserved};
use crate::heuristic;
use crate::model::{Assignment, Instance, NodeId};
use crate::search::Control;
use crate::working::{AtFirst, Side, WorkingGraph};

mod state;
mod tabu;

pub(crate) use state::GainCost;
use state::{Score, State, live_unary_cost};

/// A local-search method.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Method {
    /// Descent with restarts, `pbqp.ls_descent`.
    #[default]
    Descent,
    /// Tabu search, `pbqp.ls_tabu`.
    Tabu,
}

impl Method {
    /// Returns the method's registry id.
    pub const fn id(self) -> &'static str {
        match self {
            Self::Descent => "pbqp.ls_descent",
            Self::Tabu => "pbqp.ls_tabu",
        }
    }
}

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// The search method.
    pub method: Method,
    /// Seeds the random draws of the search and of a random start.
    pub seed: u64,
}

/// Improves the RN heuristic's solution of `instance` by the local search
/// that `config` names, within `limits`; see the [module documentation](self)
/// for the rules and the claims.
///
/// The statistics count the moves as search nodes.
pub fn solve<C: ExactCost>(instance: &Instance<C>, config: Config, limits: Limits) -> Report<C, Assignment> {
    solve_observed(instance, config, limits, &mut Unobserved)
}

/// [`solve`] that reports each improving solution to `observer`, and the
/// lower bound of an optimal one, and that the observer can stop.
pub fn solve_observed<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    observer: &mut O,
) -> Report<C, Assignment> {
    solve_observed_with_stop(instance, config, limits, observer).0
}

/// [`solve_observed`] that also returns why the search stopped:
/// [`StopReason::Completed`] when it proved its solution optimal or its rules
/// ended it, [`StopReason::External`] when the observer stopped it, and
/// otherwise the limit that stopped it.
pub(crate) fn solve_observed_with_stop<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    observer: &mut O,
) -> (Report<C, Assignment>, StopReason) {
    solve_from_rn(instance, config, limits, None, observer)
}

/// [`solve`] that `stop`, if any, can also end: RN asks it before each of its
/// steps ([`heuristic::run_until`]) and the search before each move, as it
/// does its limits. A stop does not let the search go on past RN and one
/// descent, or tabu search past its first turn, without a limit. If RN
/// stops, the outcome is [`Outcome::Unknown`] without a bound.
pub(crate) fn solve_until<C: ExactCost>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    stop: Option<&Control>,
) -> Report<C, Assignment> {
    solve_from_rn(instance, config, limits, stop, &mut Unobserved).0
}

/// [`solve_observed_with_stop`] that `stop`, if any, can also end, as
/// [`solve_until`] describes.
fn solve_from_rn<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    stop: Option<&Control>,
    observer: &mut O,
) -> (Report<C, Assignment>, StopReason) {
    let start = Instant::now();
    let Some(rn) = heuristic::run_until(instance, heuristic::Config::RN_LLVM, stop) else {
        return (stopped_in_rn(start), StopReason::External);
    };
    let outcome = match rn.outcome(instance) {
        // RN's own cost is not reported: the checker recomputes it, and an
        // assignment it rejects goes to the search like any other start.
        Outcome::Optimal { solution, .. } => checked_solution(instance, solution.assignment()).map(|solution| {
            if observer
                .on_solution(solution.cost(), solution.assignment())
                .is_continue()
            {
                let _ = observer.on_bound(solution.cost());
            }
            Outcome::Optimal { solution, witness: () }
        }),
        Outcome::Infeasible => Some(Outcome::Infeasible),
        Outcome::Feasible { .. } | Outcome::Unknown { .. } => None,
    };
    if let Some(outcome) = outcome {
        let statistics = Statistics {
            nodes: 0,
            elapsed: start.elapsed(),
        };
        return (Report { outcome, statistics }, StopReason::Completed);
    }

    let graph = WorkingGraph::new(instance);
    let mut random = SplitMix64::new(config.seed);
    let initial = rn.assignment.unwrap_or_else(|_| random_assignment(&graph, &mut random));
    let budget = Budget::new(limits, stop, start);
    search_from(&graph, initial, random, config.method, budget, None, observer)
}

/// [`solve_observed`] as a primal worker of a portfolio, which runs until
/// `shared` stops it, without limits of its own. RN asks the shared control
/// before each of its steps and the search before each move whether to go
/// on. At each restart, a descent first adopts the shared incumbent's
/// solution if it is new and cheaper than its own incumbent, makes it the
/// best assignment and descends from it in place of the restart; tabu search
/// has no restarts and adopts nothing.
pub(crate) fn solve_shared<C: ExactCost, O: Observer<C> + ?Sized>(
    instance: &Instance<C>,
    config: Config,
    shared: &Shared<'_, C>,
    observer: &mut O,
) -> Report<C, Assignment> {
    let start = Instant::now();
    let Some(rn) = heuristic::run_until(instance, heuristic::Config::RN_LLVM, Some(shared.control())) else {
        return stopped_in_rn(start);
    };
    let graph = WorkingGraph::new(instance);
    let mut random = SplitMix64::new(config.seed);
    let initial = rn.assignment.unwrap_or_else(|_| random_assignment(&graph, &mut random));
    let budget = Budget::until_stopped(shared.control(), start);
    search_from(&graph, initial, random, config.method, budget, Some(shared), observer).0
}

/// Returns the report of a solve that started at `start` and stopped in RN:
/// no solution, no bound and no moves.
fn stopped_in_rn<C>(start: Instant) -> Report<C, Assignment> {
    let statistics = Statistics {
        nodes: 0,
        elapsed: start.elapsed(),
    };
    Report {
        outcome: Outcome::Unknown { bound: None },
        statistics,
    }
}

/// Improves on `start`, or on a random start as [`solve_from_random`] draws
/// it if there is none, by `method` with a generator seeded with 0, within
/// `moves` moves and until `stop` stops it, and reports each improving
/// solution to `observer`: the local-search seed of an exact search
/// ([`LocalSearchSeed`](crate::exact::LocalSearchSeed)). `graph` is the
/// [`restricted_graph`](crate::search::restricted_graph) of the search's
/// assumptions, and every reported solution keeps to its live options.
pub(crate) fn improve<C: ExactCost, O: Observer<C> + ?Sized>(
    graph: &WorkingGraph<'_, C>,
    start: Option<Assignment>,
    method: Method,
    moves: NonZeroU64,
    stop: &Control,
    observer: &mut O,
) {
    let started = Instant::now();
    let mut random = SplitMix64::new(0);
    let initial = start.unwrap_or_else(|| random_assignment(graph, &mut random));
    let limits = Limits {
        nodes: Some(moves.get()),
        ..Limits::default()
    };
    let budget = Budget::new(limits, Some(stop), started);
    search_from(graph, initial, random, method, budget, None, observer);
}

/// [`solve_until`] from a random start in place of RN's assignment: at every
/// node an option drawn uniformly among those of finite unary cost, or
/// option 0 if there is none, from the generator that [`Config::seed`] seeds.
/// Its outcome is never RN's proof, and is otherwise the one [`solve`]
/// reports.
pub(crate) fn solve_from_random<C: ExactCost>(
    instance: &Instance<C>,
    config: Config,
    limits: Limits,
    stop: Option<&Control>,
) -> Report<C, Assignment> {
    let start = Instant::now();
    let graph = WorkingGraph::new(instance);
    let mut random = SplitMix64::new(config.seed);
    let initial = random_assignment(&graph, &mut random);
    let budget = Budget::new(limits, stop, start);
    search_from(&graph, initial, random, config.method, budget, None, &mut Unobserved).0
}

/// Runs `method` from `initial` on `graph` within `budget`, adopting the
/// incumbent of `shared` at descent's restarts, and reports as
/// [`solve_observed_with_stop`] does.
fn search_from<C: ExactCost, O: Observer<C> + ?Sized>(
    graph: &WorkingGraph<'_, C>,
    initial: Assignment,
    random: SplitMix64,
    method: Method,
    budget: Budget<'_>,
    shared: Option<&Shared<'_, C>>,
    observer: &mut O,
) -> (Report<C, Assignment>, StopReason) {
    let start = budget.start;
    let ended = match method {
        Method::Descent => Descent::new(graph, initial, random, budget, shared, observer).run(),
        Method::Tabu => tabu::Tabu::new(graph, initial, random, budget, observer).run(),
    };
    let statistics = Statistics {
        nodes: ended.moves,
        elapsed: start.elapsed(),
    };
    let report = Report {
        outcome: ended.outcome,
        statistics,
    };
    (report, ended.stop)
}

/// Why a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// A limit or the control stopped it, or it had nothing left to try.
    Stopped,
    /// The observer stopped it.
    Interrupted,
    /// It reported an assignment that no assignment beats.
    Optimal,
}

/// What a search returns: its outcome, its moves and why it stopped.
struct Ended<C> {
    outcome: Outcome<C, Assignment>,
    moves: u64,
    stop: StopReason,
}

impl<C: ExactCost> Ended<C> {
    /// Returns the result of a search whose `incumbent` is final, which
    /// ended with `ending` after spending `budget`.
    fn new(incumbent: Incumbent<C>, ending: Ending, budget: &Budget<'_>) -> Self {
        let stop = match ending {
            Ending::Optimal => StopReason::Completed,
            Ending::Interrupted => StopReason::External,
            Ending::Stopped => budget.stopped_by.unwrap_or(StopReason::Completed),
        };
        Self {
            outcome: incumbent.into_outcome(ending),
            moves: budget.moves,
            stop,
        }
    }
}

/// The solution a search reports: the last one it told the observer of, or
/// an assignment of the same cost from the checker that is lexicographically
/// smaller (canonical incumbent tie-breaking).
struct Incumbent<C> {
    solution: Option<Solution<C, Assignment>>,
}

impl<C: ExactCost> Incumbent<C> {
    fn new() -> Self {
        Self { solution: None }
    }

    /// Tells the observer of `assignment`, and makes it the incumbent, if the
    /// checker gives it a cost below the incumbent's; at an equal cost it
    /// only keeps the smaller assignment. Breaks with [`Ending::Optimal`] if
    /// a reported assignment chooses only entries of normalised cost zero,
    /// and with [`Ending::Interrupted`] if the observer stops the solve.
    fn offer<O: Observer<C> + ?Sized>(
        &mut self,
        graph: &WorkingGraph<'_, C>,
        assignment: &Assignment,
        observer: &mut O,
    ) -> ControlFlow<Ending> {
        let Some(solution) = checked_solution(graph.instance(), assignment) else {
            return ControlFlow::Continue(());
        };
        if let Some(incumbent) = &self.solution {
            if solution.cost() == incumbent.cost() {
                if solution.assignment() < incumbent.assignment() {
                    self.solution = Some(solution);
                }
                return ControlFlow::Continue(());
            }
            if incumbent.cost() < solution.cost() {
                return ControlFlow::Continue(());
            }
        }
        let cost = solution.cost();
        let flow = observer.on_solution(cost.clone(), solution.assignment());
        let is_optimal = has_zero_cost(graph, solution.assignment());
        self.solution = Some(solution);
        match (is_optimal, flow) {
            (true, ControlFlow::Continue(())) => {
                let _ = observer.on_bound(cost);
                ControlFlow::Break(Ending::Optimal)
            }
            (true, ControlFlow::Break(())) => ControlFlow::Break(Ending::Optimal),
            (false, ControlFlow::Break(())) => ControlFlow::Break(Ending::Interrupted),
            (false, ControlFlow::Continue(())) => ControlFlow::Continue(()),
        }
    }

    /// Returns whether a solution of `cost` would be cheaper than the
    /// incumbent, or whether there is no incumbent.
    fn is_beaten_by(&self, cost: C) -> bool {
        self.solution.as_ref().is_none_or(|incumbent| cost < incumbent.cost())
    }

    /// Makes `assignment` the incumbent if it is lexicographically smaller
    /// and the checker gives it the incumbent's cost. The observer is not
    /// told, since the cost did not improve.
    fn keep_smaller_tie(&mut self, graph: &WorkingGraph<'_, C>, assignment: &Assignment) {
        let Some(incumbent) = &self.solution else {
            return;
        };
        if assignment >= incumbent.assignment() {
            return;
        }
        let tie = checked_solution(graph.instance(), assignment).filter(|tie| tie.cost() == incumbent.cost());
        if tie.is_some() {
            self.solution = tie;
        }
    }

    /// Returns the outcome of a search that ended with `ending`.
    fn into_outcome(self, ending: Ending) -> Outcome<C, Assignment> {
        match (ending, self.solution) {
            (Ending::Optimal, Some(solution)) => Outcome::Optimal { solution, witness: () },
            (_, Some(solution)) => Outcome::Feasible { solution, bound: None },
            (_, None) => Outcome::Unknown { bound: None },
        }
    }
}

/// Returns `assignment` with the cost that the checker gives it, or `None` if
/// the checker rejects it.
fn checked_solution<C: ExactCost>(instance: &Instance<C>, assignment: &Assignment) -> Option<Solution<C, Assignment>> {
    instance
        .recompute_cost(assignment)
        .ok()
        .and_then(|cost| Solution::new(assignment.clone(), cost))
}

/// The state of one descent-with-restarts search.
struct Descent<'g, 'o, C: ExactCost, O: ?Sized> {
    graph: &'g WorkingGraph<'g, C>,
    state: State<'g, C>,
    best: Assignment,
    best_score: Score<C::Sum>,
    /// The nodes moved since the state last equalled the best assignment.
    moved: Vec<NodeId>,
    incumbent: Incumbent<C>,
    worklist: Worklist,
    restarts: Restarts,
    random: SplitMix64,
    budget: Budget<'g>,
    /// The portfolio's incumbent and stop, for a primal worker.
    shared: Option<&'g Shared<'g, C>>,
    /// The epoch of the shared incumbent's solution at the last look.
    seen_epoch: u64,
    observer: &'o mut O,
}

impl<'g, 'o, C: ExactCost, O: Observer<C> + ?Sized> Descent<'g, 'o, C, O> {
    fn new(
        graph: &'g WorkingGraph<'g, C>,
        initial: Assignment,
        random: SplitMix64,
        budget: Budget<'g>,
        shared: Option<&'g Shared<'g, C>>,
        observer: &'o mut O,
    ) -> Self {
        let state = State::new(graph, initial);
        let mut worklist = Worklist::new(graph.node_count());
        for node in 0..graph.node_count() {
            worklist.push(NodeId::new(node));
        }
        Self {
            graph,
            best: state.assignment().clone(),
            best_score: state.score().clone(),
            state,
            moved: Vec::new(),
            incumbent: Incumbent::new(),
            worklist,
            restarts: Restarts::new(graph),
            random,
            budget,
            shared,
            seen_epoch: 0,
            observer,
        }
    }

    /// Runs the search and returns its outcome, its moves and why it
    /// stopped.
    fn run(mut self) -> Ended<C> {
        let ending = self.search();
        Ended::new(self.incumbent, ending, &self.budget)
    }

    /// Offers the start, then alternates descents and restarts until the
    /// search ends.
    fn search(&mut self) -> Ending {
        if let ControlFlow::Break(ending) = self.offer_best() {
            return ending;
        }
        loop {
            let descent = self.descend();
            if let ControlFlow::Break(ending) = self.consider_current() {
                return ending;
            }
            let can_restart = self.budget.is_bounded() && self.restarts.has_movable();
            if descent.is_break() || !can_restart {
                return Ending::Stopped;
            }
            if !self.adopt_shared_best() && self.restart().is_break() {
                return Ending::Stopped;
            }
        }
    }

    /// Makes the shared incumbent's solution the best assignment and this
    /// search's incumbent, without offering it, if it changed since the last
    /// look and costs less than the incumbent, and queues the nodes it
    /// changes and their neighbours for the next descent. Returns whether it
    /// did.
    fn adopt_shared_best(&mut self) -> bool {
        let Some(best) = self.shared.and_then(|shared| shared.newer_best(&mut self.seen_epoch)) else {
            return false;
        };
        if !self.incumbent.is_beaten_by(best.cost.clone()) {
            return false;
        }
        for node in (0..self.graph.node_count()).map(NodeId::new) {
            let option = best.assignment[node.index()];
            if self.state.assignment()[node.index()] != option {
                self.state.move_to(node, option);
                self.worklist.push(node);
                for entry in self.graph.adjacent(node) {
                    self.worklist.push(entry.neighbour);
                }
            }
        }
        self.best.clone_from(&best.assignment);
        self.best_score.clone_from(self.state.score());
        self.moved.clear();
        self.restarts.reset();
        self.incumbent.solution = Solution::new(best.assignment.clone(), best.cost.clone());
        true
    }

    /// Moves nodes from the worklist to their option of least gain while
    /// that improves on their current one, until the worklist is empty or
    /// the budget is spent.
    fn descend(&mut self) -> ControlFlow<()> {
        while let Some(node) = self.worklist.pop() {
            self.budget.tick()?;
            let gains = self.state.gains(node);
            let current = self.state.assignment()[node.index()];
            let least = least_gain(gains);
            if gains[least] < gains[current] {
                self.move_node(node, least)?;
                for entry in self.graph.adjacent(node) {
                    self.worklist.push(entry.neighbour);
                }
            }
        }
        ControlFlow::Continue(())
    }

    /// Makes the current assignment the best one if its score is lower,
    /// offers it, and adjusts the restart strength. An assignment whose
    /// score may tie the best one can still become the incumbent (see
    /// [`Incumbent::keep_smaller_tie`]) but leaves the best and the restarts
    /// as they are.
    fn consider_current(&mut self) -> ControlFlow<Ending> {
        if *self.state.score() < self.best_score {
            self.best.clone_from(self.state.assignment());
            self.best_score.clone_from(self.state.score());
            self.moved.clear();
            self.restarts.reset();
            self.offer_best()
        } else {
            if self.best_score.is_finite() && self.state.score().may_tie::<C>(&self.best_score) {
                self.incumbent.keep_smaller_tie(self.graph, self.state.assignment());
            }
            self.restarts.strengthen();
            ControlFlow::Continue(())
        }
    }

    /// Offers the best assignment to the incumbent if it has a finite score.
    fn offer_best(&mut self) -> ControlFlow<Ending> {
        if !self.best_score.is_finite() {
            return ControlFlow::Continue(());
        }
        self.incumbent.offer(self.graph, &self.best, self.observer)
    }

    /// Returns to the best assignment and moves a ball of movable nodes
    /// around a random root to other random options, queueing them and
    /// their neighbours for the next descent.
    fn restart(&mut self) -> ControlFlow<()> {
        self.return_to_best();
        for node in self.restarts.ball(self.graph, &mut self.random) {
            let current = self.state.assignment()[node.index()];
            let option = draw_finite_option(self.graph, node, Some(current), &mut self.random)
                .expect("a movable node has a second option of finite unary cost");
            self.move_node(node, option)?;
            self.worklist.push(node);
            for entry in self.graph.adjacent(node) {
                self.worklist.push(entry.neighbour);
            }
        }
        ControlFlow::Continue(())
    }

    /// Moves back every node that changed since the state last equalled the
    /// best assignment. These moves restore, so they do not count.
    fn return_to_best(&mut self) {
        let mut moved = std::mem::take(&mut self.moved);
        for node in moved.drain(..) {
            let option = self.best[node.index()];
            if self.state.assignment()[node.index()] != option {
                self.state.move_to(node, option);
            }
        }
        self.moved = moved;
        debug_assert_eq!(self.state.assignment(), &self.best);
    }

    /// Moves `node` to `option` as one counted move, unless the budget is
    /// spent.
    fn move_node(&mut self, node: NodeId, option: usize) -> ControlFlow<()> {
        self.budget.spend()?;
        self.state.move_to(node, option);
        self.moved.push(node);
        ControlFlow::Continue(())
    }
}

/// The moves and the time a search may use.
struct Budget<'c> {
    limits: Limits,
    /// The portfolio's or the exact solve's control, which can stop the
    /// search too.
    stop: Option<&'c Control<'c>>,
    /// The limit that stopped the search, or [`StopReason::External`] if the
    /// control did.
    stopped_by: Option<StopReason>,
    /// Whether the search runs until `stop` stops it, as a primal worker of
    /// a portfolio does.
    runs_until_stopped: bool,
    start: Instant,
    moves: u64,
    /// The nodes taken from worklists so far.
    pops: u64,
}

impl<'c> Budget<'c> {
    /// How many worklist nodes may pass between two looks at the clock and
    /// the control.
    const TIME_CHECK_INTERVAL: u64 = 1024;

    /// The budget of `limits` from `start`, which `stop`, if any, can also
    /// end.
    fn new(limits: Limits, stop: Option<&'c Control<'c>>, start: Instant) -> Self {
        Self {
            limits,
            stop,
            stopped_by: None,
            runs_until_stopped: false,
            start,
            moves: 0,
            pops: 0,
        }
    }

    /// The budget of a primal worker from `start`, without limits of its own,
    /// which runs until `stop` stops it.
    fn until_stopped(stop: &'c Control<'c>, start: Instant) -> Self {
        Self {
            runs_until_stopped: true,
            ..Self::new(Limits::default(), Some(stop), start)
        }
    }

    /// Returns whether a limit, or for a primal worker the control, will end
    /// the search, which restarts and tabu search need in order to go on
    /// past their first local minimum. A control alone does not: a search
    /// that it may interrupt still ends after one descent, or at tabu
    /// search's first turn.
    fn is_bounded(&self) -> bool {
        self.limits.time.is_some() || self.limits.nodes.is_some() || self.runs_until_stopped
    }

    /// Counts one move, or breaks if a limit is reached.
    fn spend(&mut self) -> ControlFlow<()> {
        self.check()?;
        self.moves += 1;
        ControlFlow::Continue(())
    }

    /// Counts one node taken from a worklist, and breaks if this is a
    /// node at which the clock is read and a limit is reached.
    fn tick(&mut self) -> ControlFlow<()> {
        self.pops += 1;
        if self.pops.is_multiple_of(Self::TIME_CHECK_INTERVAL) {
            self.check()?;
        }
        ControlFlow::Continue(())
    }

    /// Breaks if a limit is reached or the control stops the search, and
    /// records which.
    fn check(&mut self) -> ControlFlow<()> {
        let statistics = Statistics {
            nodes: self.moves,
            elapsed: self.start.elapsed(),
        };
        let stopped_by = self.limits.reached_by(&statistics).or_else(|| {
            self.stop
                .is_some_and(Control::must_stop)
                .then_some(StopReason::External)
        });
        match stopped_by {
            Some(reason) => {
                self.stopped_by = Some(reason);
                ControlFlow::Break(())
            }
            None => ControlFlow::Continue(()),
        }
    }
}

/// A first-in, first-out queue of nodes that holds each node at most once.
struct Worklist {
    queue: VecDeque<NodeId>,
    is_queued: Vec<bool>,
}

impl Worklist {
    fn new(node_count: usize) -> Self {
        Self {
            queue: VecDeque::with_capacity(node_count),
            is_queued: vec![false; node_count],
        }
    }

    /// Queues `node` unless it is queued.
    fn push(&mut self, node: NodeId) {
        if !self.is_queued[node.index()] {
            self.is_queued[node.index()] = true;
            self.queue.push_back(node);
        }
    }

    fn pop(&mut self) -> Option<NodeId> {
        let node = self.queue.pop_front()?;
        self.is_queued[node.index()] = false;
        Some(node)
    }
}

/// The restart rule: which nodes a restart may change, and how many.
struct Restarts {
    /// The nodes with at least two live options of finite unary cost, by id.
    movable: Box<[NodeId]>,
    is_movable: Box<[bool]>,
    /// The size of the next ball, the strength k.
    strength: usize,
    /// Scratch marks of the nodes a breadth-first search reached, all false
    /// between searches.
    is_reached: Vec<bool>,
}

impl Restarts {
    /// The strength after an improvement.
    const FIRST_STRENGTH: usize = 2;

    fn new<C: ExactCost>(graph: &WorkingGraph<'_, C>) -> Self {
        let is_movable: Box<[bool]> = (0..graph.node_count())
            .map(|node| finite_options(graph, NodeId::new(node)).nth(1).is_some())
            .collect();
        let movable = (0..graph.node_count())
            .filter(|&node| is_movable[node])
            .map(NodeId::new)
            .collect();
        Self {
            movable,
            is_movable,
            strength: Self::FIRST_STRENGTH,
            is_reached: vec![false; graph.node_count()],
        }
    }

    fn has_movable(&self) -> bool {
        !self.movable.is_empty()
    }

    fn reset(&mut self) {
        self.strength = Self::FIRST_STRENGTH;
    }

    /// Raises the strength by one, wrapping back to the first strength once
    /// it would exceed the number of movable nodes.
    fn strengthen(&mut self) {
        self.strength = if self.strength >= self.movable.len() {
            Self::FIRST_STRENGTH
        } else {
            self.strength + 1
        };
    }

    /// Draws a root among the movable nodes and returns up to `strength`
    /// movable nodes in breadth-first order from it. When the search runs out
    /// of nodes, it goes on from the next unreached movable node after the
    /// root, in id order, wrapping around.
    fn ball<C: ExactCost>(&mut self, graph: &WorkingGraph<'_, C>, random: &mut SplitMix64) -> Vec<NodeId> {
        let root = random.below(self.movable.len() as u64) as usize;
        let starts = self.movable[root..].iter().chain(&self.movable[..root]);
        let mut ball = Vec::with_capacity(self.strength);
        let mut reached: Vec<NodeId> = Vec::new();
        let mut next = 0;
        for &start in starts {
            if ball.len() == self.strength {
                break;
            }
            if self.is_reached[start.index()] {
                continue;
            }
            self.is_reached[start.index()] = true;
            reached.push(start);
            while next < reached.len() && ball.len() < self.strength {
                let node = reached[next];
                next += 1;
                if self.is_movable[node.index()] {
                    ball.push(node);
                }
                for entry in graph.adjacent(node) {
                    if !self.is_reached[entry.neighbour.index()] {
                        self.is_reached[entry.neighbour.index()] = true;
                        reached.push(entry.neighbour);
                    }
                }
            }
        }
        for node in reached {
            self.is_reached[node.index()] = false;
        }
        ball
    }
}

/// Returns whether `node` is movable: whether it has at least two options of
/// finite unary cost, so that a search can change its option.
pub(crate) fn is_movable<C: Cost>(instance: &Instance<C>, node: NodeId) -> bool {
    let costs = instance.vector(instance.node(node).costs());
    costs.iter().filter(|cost| !cost.is_infinite()).count() >= 2
}

/// Returns the first option of least gain.
fn least_gain<S: PartialOrd>(gains: &[S]) -> usize {
    (1..gains.len()).fold(
        0,
        |least, option| if gains[option] < gains[least] { option } else { least },
    )
}

/// Returns an assignment that chooses, at every node, an option drawn
/// uniformly among the live ones of finite unary cost, or option 0 if there is
/// none.
fn random_assignment<C: ExactCost>(graph: &WorkingGraph<'_, C>, random: &mut SplitMix64) -> Assignment {
    (0..graph.node_count())
        .map(|node| draw_finite_option(graph, NodeId::new(node), None, random).unwrap_or(0))
        .collect()
}

/// Returns an option of `node` other than `except`, drawn uniformly among
/// the live ones of finite unary cost, or `None` if there is none.
fn draw_finite_option<C: ExactCost>(
    graph: &WorkingGraph<'_, C>,
    node: NodeId,
    except: Option<usize>,
    random: &mut SplitMix64,
) -> Option<usize> {
    let options = || finite_options(graph, node).filter(|&option| Some(option) != except);
    let count = options().count();
    if count == 0 {
        return None;
    }
    options().nth(random.below(count as u64) as usize)
}

/// Returns the live options of `node` whose unary cost is finite.
fn finite_options<C: ExactCost>(graph: &WorkingGraph<'_, C>, node: NodeId) -> impl Iterator<Item = usize> {
    (0..graph.instance().domain_size(node)).filter(move |&option| !live_unary_cost(graph, node, option).is_infinite())
}

/// Returns whether `assignment` chooses only unary and edge entries of
/// normalised cost zero, so that no assignment costs less. The test compares
/// each entry with zero and sums nothing.
fn has_zero_cost<C: ExactCost>(graph: &WorkingGraph<'_, C>, assignment: &[usize]) -> bool {
    (0..graph.node_count()).map(NodeId::new).all(|node| {
        let own = assignment[node.index()];
        graph.unary_cost(node, own) == C::ZERO
            && graph
                .adjacent(node)
                .iter()
                .filter(|entry| entry.side == Side::First)
                .all(|entry| {
                    let other = assignment[entry.neighbour.index()];
                    graph.matrix::<AtFirst>(entry.edge).cost(own, other) == C::ZERO
                })
    })
}

#[cfg(test)]
mod tests {
    use campion_testkit::{property_config, proven_optimum};
    use proptest::prelude::*;
    use proptest::test_runner::TestCaseError;

    use super::*;
    use crate::brute_force;
    use crate::generators::{Uniform, uniform};

    const INF: i64 = i64::MAX;

    /// What a solve reported to its observer.
    #[derive(Debug, PartialEq)]
    struct Observed<C> {
        solutions: Vec<(C, Assignment)>,
        bounds: Vec<C>,
    }

    impl<C> Observer<C> for Observed<C> {
        fn on_solution(&mut self, cost: C, assignment: &[usize]) -> ControlFlow<()> {
            self.solutions.push((cost, assignment.to_vec()));
            ControlFlow::Continue(())
        }

        fn on_bound(&mut self, bound: C) -> ControlFlow<()> {
            self.bounds.push(bound);
            ControlFlow::Continue(())
        }
    }

    fn observed_solve<C: ExactCost + Copy>(
        instance: &Instance<C>,
        config: Config,
        limits: Limits,
    ) -> (Report<C, Assignment>, Observed<C>) {
        let mut observed = Observed {
            solutions: Vec::new(),
            bounds: Vec::new(),
        };
        let report = solve_observed(instance, config, limits, &mut observed);
        (report, observed)
    }

    /// Instances from [`uniform`], small enough for brute force, with
    /// forbidden entries so that RN can end on an infinite cost.
    fn generated<C: Cost + Copy>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
        (4..=8_usize, 2..=4_usize, 40..=100_u32, 0..=25_u32, any::<u64>()).prop_map(
            move |(nodes, max_options, edge_percent, forbidden_percent, seed)| {
                let parameters = Uniform {
                    nodes,
                    max_options,
                    edge_percent,
                    forbidden_percent,
                    max_magnitude: 5,
                };
                uniform(&parameters, seed, to_cost).unwrap()
            },
        )
    }

    /// Either method with any seed.
    fn configs() -> impl Strategy<Value = Config> {
        let method = prop_oneof![Just(Method::Descent), Just(Method::Tabu)];
        (method, any::<u64>()).prop_map(|(method, seed)| Config { method, seed })
    }

    /// Checks every claim of a solve under `config` and a move limit against
    /// brute force, RN and the checker, and that a second run repeats it.
    fn check_solve<C: ExactCost + Copy>(
        instance: &Instance<C>,
        config: Config,
        move_limit: u64,
    ) -> Result<(), TestCaseError> {
        let optimum = proven_optimum(
            instance,
            &brute_force::solve(instance, Limits::default()).unwrap().outcome,
        );
        let limits = Limits {
            nodes: Some(move_limit),
            ..Limits::default()
        };
        let (report, observed) = observed_solve(instance, config, limits);

        for (cost, assignment) in &observed.solutions {
            let solution = Solution::new(assignment.clone(), *cost).unwrap();
            prop_assert!(instance.check(&solution).is_ok());
        }
        prop_assert!(observed.solutions.windows(2).all(|pair| pair[1].0 < pair[0].0));
        let last = observed.solutions.last();
        let solution = report.outcome.solution();
        prop_assert_eq!(solution.map(Solution::cost), last.map(|(cost, _)| *cost));
        if let (Some(solution), Some((_, assignment))) = (solution, last) {
            prop_assert!(instance.check(solution).is_ok());
            prop_assert!(solution.assignment() <= assignment);
        }
        if let Some(rn) = heuristic::solve(instance, heuristic::Config::RN_LLVM)
            .outcome
            .solution()
        {
            prop_assert!(solution.is_some_and(|solution| solution.cost() <= rn.cost()));
        }
        prop_assert!(report.statistics.nodes <= move_limit);
        match &report.outcome {
            Outcome::Optimal { solution, .. } => {
                prop_assert_eq!(Some(solution.cost()), optimum);
                prop_assert_eq!(&observed.bounds, &vec![solution.cost()]);
            }
            Outcome::Infeasible => prop_assert_eq!(optimum, None),
            Outcome::Feasible { bound, .. } | Outcome::Unknown { bound } => {
                prop_assert!(bound.is_none());
                prop_assert!(observed.bounds.is_empty());
                if let Some(solution) = solution {
                    prop_assert!(optimum.is_some_and(|optimum| optimum <= solution.cost()));
                }
            }
        }

        let (again, observed_again) = observed_solve(instance, config, limits);
        prop_assert_eq!(&again.outcome, &report.outcome);
        prop_assert_eq!(again.statistics.nodes, report.statistics.nodes);
        prop_assert_eq!(observed_again, observed);

        let unlimited = solve(instance, config, Limits::default());
        if let Some(solution) = unlimited.outcome.solution() {
            prop_assert!(instance.check(solution).is_ok());
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn claims_hold_and_repeat_on_i64(instance in generated(|draw| draw), config in configs(), moves in 0..400_u64) {
            check_solve(&instance, config, moves)?;
        }

        #[test]
        fn claims_hold_and_repeat_on_dyadic_f64(
            instance in generated(|draw| draw as f64 / 8.0),
            config in configs(),
            moves in 0..400_u64,
        ) {
            check_solve(&instance, config, moves)?;
        }
    }

    #[test]
    fn an_equal_cost_tie_keeps_the_lexicographically_smaller_assignment() {
        // The module example: four nodes that pay 5 for each agreeing pair.
        // RN ends at [1, 1, 0, 0] for cost 12; with seed 0 the first restart
        // descends to [1, 0, 0, 1], also cost 12, within four moves.
        let mut builder = Instance::<i64>::builder();
        let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0, 1]).unwrap()).collect();
        let differ = builder.add_matrix(2, 2, vec![5, 0, 0, 5]).unwrap();
        for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
            builder.add_edge(nodes[first], nodes[second], differ).unwrap();
        }
        let instance = builder.build().unwrap();
        let limits = Limits {
            nodes: Some(4),
            ..Limits::default()
        };
        let (report, observed) = observed_solve(&instance, Config::default(), limits);

        let rn = heuristic::solve(&instance, heuristic::Config::RN_LLVM).outcome;
        assert_eq!(rn.solution().unwrap().assignment(), &vec![1, 1, 0, 0]);
        let solution = report.outcome.solution().unwrap();
        assert_eq!(solution.cost(), 12);
        assert_eq!(solution.assignment(), &vec![1, 0, 0, 1]);
        // The tie did not improve the cost, so the observer heard only of RN's.
        assert_eq!(observed.solutions, vec![(12, vec![1, 1, 0, 0])]);
    }

    #[test]
    fn an_f64_tie_with_drifted_sums_keeps_the_lexicographically_smaller_assignment() {
        // The same instance scaled by 0.3: the descent's sum for [1, 0, 0, 1]
        // drifts to 3.6000000000000005, but the checker gives both 3.6.
        let mut builder = Instance::<f64>::builder();
        let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0.0, 0.3]).unwrap()).collect();
        let differ = builder.add_matrix(2, 2, vec![1.5, 0.0, 0.0, 1.5]).unwrap();
        for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
            builder.add_edge(nodes[first], nodes[second], differ).unwrap();
        }
        let instance = builder.build().unwrap();
        let limits = Limits {
            nodes: Some(4),
            ..Limits::default()
        };
        let solution = solve(&instance, Config::default(), limits)
            .outcome
            .solution()
            .cloned()
            .unwrap();
        assert_eq!(solution.assignment(), &vec![1, 0, 0, 1]);
        assert_eq!(Some(solution.cost()), instance.recompute_cost(&vec![1, 1, 0, 0]).ok());
    }

    #[test]
    fn a_seed_and_move_limit_repeat_a_long_run() {
        let parameters = Uniform {
            nodes: 50,
            max_options: 4,
            edge_percent: 15,
            forbidden_percent: 0,
            max_magnitude: 100,
        };
        let instance = uniform(&parameters, 2, |draw| draw).unwrap();
        let limits = Limits {
            nodes: Some(20_000),
            ..Limits::default()
        };
        for method in [Method::Descent, Method::Tabu] {
            let config = Config { method, seed: 11 };
            let (report, observed) = observed_solve(&instance, config, limits);
            // One descent over 50 nodes moves far fewer than 20 000 times, so
            // descent restarted and tabu search went on past local minima
            // until the limit, and both improved on the first local minimum.
            assert_eq!(report.statistics.nodes, 20_000);
            assert!(observed.solutions.len() > 2);

            let (again, observed_again) = observed_solve(&instance, config, limits);
            assert_eq!(again.outcome, report.outcome);
            assert_eq!(again.statistics.nodes, report.statistics.nodes);
            assert_eq!(observed_again, observed);
        }
    }

    #[test]
    fn an_assignment_of_normalised_cost_zero_is_optimal() {
        // Colouring the complete graph on four nodes with four colours needs
        // an RN step, and a proper colouring costs nothing.
        let mut builder = Instance::<i64>::builder();
        let nodes: Vec<_> = (0..4).map(|_| builder.add_node(vec![0; 4]).unwrap()).collect();
        let differ: Vec<i64> = (0..16).map(|entry| if entry % 5 == 0 { INF } else { 0 }).collect();
        let differ = builder.add_matrix(4, 4, differ).unwrap();
        for (first, second) in [(0, 1), (0, 2), (0, 3), (1, 2), (1, 3), (2, 3)] {
            builder.add_edge(nodes[first], nodes[second], differ).unwrap();
        }
        let instance = builder.build().unwrap();
        let limits = Limits {
            nodes: Some(1000),
            ..Limits::default()
        };
        for method in [Method::Descent, Method::Tabu] {
            let (report, observed) = observed_solve(&instance, Config { method, seed: 0 }, limits);
            assert_eq!(report.outcome.status(), campion_core::Status::Optimal);
            assert_eq!(observed.bounds, vec![0]);
        }
    }
}
