//! Local search: descent with restarts on gain vectors (D10).
//!
//! [`solve`] improves the RN heuristic's solution by iterated conditional
//! modes (ICM, Besag 1986), the min-conflicts descent of Minton et al. (1992),
//! with seeded restarts. It searches from RN's assignment, also when that has
//! an infinite cost, which [`heuristic::solve`] does not report.
//!
//! **Scores.** Every option a of every node i keeps a gain,
//! c_i(a) + Σ_j C_ij(a, x_j) over the neighbours j and their current options
//! x_j, in the instance's normalised costs. A gain is a pair: the number of
//! ∞ terms and the sum of the finite ones, compared with the fewest ∞ terms
//! first and then the lowest sum, so violations count before any finite cost
//! without a big-M penalty. A move updates the gains of the moved node's
//! neighbours in O(degree · d). On i64 the finite sums are exact i128 sums;
//! on f64 they round, which can only change which move the search makes.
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
//! **Budget.** Each move of a descent and each change of a restart counts as
//! one move. [`Limits::nodes`] caps the moves and [`Limits::time`] the
//! wall-clock time; both are checked before every move, and the time at
//! least every 1024 nodes that a descent takes from its worklist. With
//! neither limit the solve stops after RN and one descent, since restarts
//! have no end of their own. The solve also stops when the observer stops
//! it, and when no node is movable after the first descent.
//!
//! **Determinism.** The solve draws from one `SplitMix64` that
//! [`Config::seed`] seeds (D18), so the same instance, seed and move limit
//! give the same moves, solutions and outcome on every run. A time limit
//! stops it at a point that depends on the machine. Only a strictly lower
//! score replaces the best assignment that restarts return to. The
//! incumbent, the solution the outcome reports, breaks ties by (cost,
//! lexicographic assignment) as D18 requires: a descent that ends at the
//! incumbent's cost with a lexicographically smaller assignment replaces
//! it, without moving the best assignment or telling the observer.
//!
//! **Results.** Each best assignment of finite score gets its cost from the
//! checker, [`SolutionChecker::recompute_cost`] over the original tables,
//! never from the gain sums, and the observer hears of it if that cost is
//! below every cost reported before. The outcome is
//! [`Outcome::Optimal`] when RN's reductions solve the instance, as for
//! [`heuristic::solve`] but with the cost from the checker, or when a reported assignment chooses only entries
//! of normalised cost zero, which no assignment beats; RN's
//! [`Outcome::Infeasible`] stays infeasible. Otherwise it is
//! [`Outcome::Feasible`] with the incumbent and no lower bound,
//! or [`Outcome::Unknown`] if no assignment of finite cost was found.
//!
//! ```
//! use campion_core::{Limits, Status};
//! use campion_pbqp::Instance;
//! use campion_pbqp::local_search::{self, Config};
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
//! let report = local_search::solve(&instance, Config { seed: 7 }, limits);
//! assert_eq!(report.outcome.status(), Status::Feasible);
//! assert_eq!(report.outcome.solution().unwrap().cost(), 12);
//! assert_eq!(local_search::ID, "pbqp.ls_descent");
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, SolutionChecker, Statistics};
use campion_random::SplitMix64;

use crate::exact::{ExactCost, Observer, Unobserved};
use crate::heuristic;
use crate::model::{Assignment, Instance, NodeId};
use crate::working::{AtFirst, Side, WorkingGraph};

mod state;

pub(crate) use state::GainCost;
use state::{Score, State};

/// The registry id of descent with restarts.
pub const ID: &str = "pbqp.ls_descent";

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Config {
    /// Seeds the random draws of the restarts and of a random start.
    pub seed: u64,
}

/// Improves the RN heuristic's solution of `instance` by descent with
/// restarts under `config`, within `limits`; see the
/// [module documentation](self) for the rules and the claims.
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
    let start = Instant::now();
    let rn = heuristic::run(instance, heuristic::Config::RN_LLVM);
    let outcome = match rn.outcome(instance) {
        // RN's own cost is not reported: the checker recomputes it, and an
        // assignment it rejects goes to the search like any other start.
        Outcome::Optimal { solution, .. } => instance
            .recompute_cost(solution.assignment())
            .ok()
            .and_then(|cost| Solution::new(solution.assignment().clone(), cost))
            .map(|solution| {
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
        return Report { outcome, statistics };
    }

    let graph = WorkingGraph::new(instance);
    let mut random = SplitMix64::new(config.seed);
    let initial = rn.assignment.unwrap_or_else(|_| random_assignment(&graph, &mut random));
    let budget = Budget {
        limits,
        start,
        moves: 0,
        pops: 0,
    };
    let (outcome, moves) = Search::new(&graph, initial, random, budget, observer).run();
    let statistics = Statistics {
        nodes: moves,
        elapsed: start.elapsed(),
    };
    Report { outcome, statistics }
}

/// Why a search ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ending {
    /// A limit or the observer stopped it, or it had nothing left to try.
    Stopped,
    /// It reported an assignment that no assignment beats.
    Optimal,
}

/// The state of one descent-with-restarts search.
struct Search<'g, 'o, C: ExactCost, O: ?Sized> {
    graph: &'g WorkingGraph<'g, C>,
    state: State<'g, C>,
    best: Assignment,
    best_score: Score<C::Sum>,
    /// The nodes moved since the state last equalled the best assignment.
    moved: Vec<NodeId>,
    /// The last solution reported to the observer.
    incumbent: Option<Solution<C, Assignment>>,
    worklist: Worklist,
    restarts: Restarts,
    random: SplitMix64,
    budget: Budget,
    observer: &'o mut O,
}

impl<'g, 'o, C: ExactCost, O: Observer<C> + ?Sized> Search<'g, 'o, C, O> {
    fn new(
        graph: &'g WorkingGraph<'g, C>,
        initial: Assignment,
        random: SplitMix64,
        budget: Budget,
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
            best_score: state.score(),
            state,
            moved: Vec::new(),
            incumbent: None,
            worklist,
            restarts: Restarts::new(graph),
            random,
            budget,
            observer,
        }
    }

    /// Runs the search and returns its outcome and its moves.
    fn run(mut self) -> (Outcome<C, Assignment>, u64) {
        let ending = self.search();
        let outcome = match (ending, self.incumbent) {
            (Ending::Optimal, Some(solution)) => Outcome::Optimal { solution, witness: () },
            (_, Some(solution)) => Outcome::Feasible { solution, bound: None },
            (_, None) => Outcome::Unknown { bound: None },
        };
        (outcome, self.budget.moves)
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
            let can_restart = self.budget.allows_restarts() && self.restarts.has_movable();
            if descent.is_break() || !can_restart || self.restart().is_break() {
                return Ending::Stopped;
            }
        }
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
    /// [`Self::keep_smaller_tie`]) but leaves the best and the restarts as
    /// they are.
    fn consider_current(&mut self) -> ControlFlow<Ending> {
        if self.state.score() < self.best_score {
            self.best.clone_from(self.state.assignment());
            self.best_score = self.state.score();
            self.moved.clear();
            self.restarts.reset();
            self.offer_best()
        } else {
            if self.best_score.is_finite() && self.state.score().may_tie::<C>(&self.best_score) {
                let tie = self.state.assignment().clone();
                self.keep_smaller_tie(tie);
            }
            self.restarts.strengthen();
            ControlFlow::Continue(())
        }
    }

    /// Makes `assignment` the incumbent if the checker gives it the
    /// incumbent's cost and it is lexicographically smaller, the incumbent
    /// tie-break of D18. The observer is not told, since the cost did not
    /// improve.
    fn keep_smaller_tie(&mut self, assignment: Assignment) {
        let Some(incumbent) = &self.incumbent else {
            return;
        };
        if assignment >= *incumbent.assignment() {
            return;
        }
        let tie = self
            .graph
            .instance()
            .recompute_cost(&assignment)
            .ok()
            .filter(|cost| *cost == incumbent.cost())
            .and_then(|cost| Solution::new(assignment, cost));
        if let Some(tie) = tie {
            self.incumbent = Some(tie);
        }
    }

    /// Reports the best assignment to the observer if it has a finite score
    /// and the checker gives it a cost below the incumbent's. Breaks with
    /// [`Ending::Optimal`] if it chooses only entries of normalised cost
    /// zero, and with [`Ending::Stopped`] if the observer stops the solve.
    fn offer_best(&mut self) -> ControlFlow<Ending> {
        if !self.best_score.is_finite() {
            return ControlFlow::Continue(());
        }
        let instance = self.graph.instance();
        let checked = instance
            .recompute_cost(&self.best)
            .ok()
            .and_then(|cost| Solution::new(self.best.clone(), cost));
        let Some(solution) = checked else {
            return ControlFlow::Continue(());
        };
        if let Some(incumbent) = &self.incumbent {
            if incumbent.cost() == solution.cost() {
                self.keep_smaller_tie(self.best.clone());
                return ControlFlow::Continue(());
            }
            if incumbent.cost() < solution.cost() {
                return ControlFlow::Continue(());
            }
        }
        let cost = solution.cost();
        let flow = self.observer.on_solution(cost, solution.assignment());
        let is_optimal = has_zero_cost(self.graph, solution.assignment());
        self.incumbent = Some(solution);
        match (is_optimal, flow) {
            (true, ControlFlow::Continue(())) => {
                let _ = self.observer.on_bound(cost);
                ControlFlow::Break(Ending::Optimal)
            }
            (true, ControlFlow::Break(())) => ControlFlow::Break(Ending::Optimal),
            (false, ControlFlow::Break(())) => ControlFlow::Break(Ending::Stopped),
            (false, ControlFlow::Continue(())) => ControlFlow::Continue(()),
        }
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
struct Budget {
    limits: Limits,
    start: Instant,
    moves: u64,
    /// The nodes taken from worklists so far.
    pops: u64,
}

impl Budget {
    /// How many worklist nodes may pass between two looks at the clock.
    const TIME_CHECK_INTERVAL: u64 = 1024;

    /// Returns whether a limit is set, which restarts need to end.
    fn allows_restarts(&self) -> bool {
        self.limits.time.is_some() || self.limits.nodes.is_some()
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

    fn check(&self) -> ControlFlow<()> {
        let statistics = Statistics {
            nodes: self.moves,
            elapsed: self.start.elapsed(),
        };
        if self.limits.is_reached_by(&statistics) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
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
    /// The nodes with at least two options of finite unary cost, by id.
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
            .map(|node| {
                let node = NodeId::new(node);
                let domain = 0..graph.instance().domain_size(node);
                domain
                    .filter(|&option| !graph.unary_cost(node, option).is_infinite())
                    .count()
                    >= 2
            })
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

/// Returns the first option of least gain.
fn least_gain<S: PartialOrd>(gains: &[S]) -> usize {
    (1..gains.len()).fold(
        0,
        |least, option| if gains[option] < gains[least] { option } else { least },
    )
}

/// Returns an assignment that chooses, at every node, an option drawn
/// uniformly among those of finite unary cost, or option 0 if there is none.
fn random_assignment<C: ExactCost>(graph: &WorkingGraph<'_, C>, random: &mut SplitMix64) -> Assignment {
    (0..graph.node_count())
        .map(|node| draw_finite_option(graph, NodeId::new(node), None, random).unwrap_or(0))
        .collect()
}

/// Returns an option of `node` other than `except`, drawn uniformly among
/// those of finite unary cost, or `None` if there is none.
fn draw_finite_option<C: ExactCost>(
    graph: &WorkingGraph<'_, C>,
    node: NodeId,
    except: Option<usize>,
    random: &mut SplitMix64,
) -> Option<usize> {
    let options = || {
        (0..graph.instance().domain_size(node))
            .filter(|&option| Some(option) != except && !graph.unary_cost(node, option).is_infinite())
    };
    let count = options().count();
    if count == 0 {
        return None;
    }
    options().nth(random.below(count as u64) as usize)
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
    use campion_core::Cost;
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

    fn observed_solve<C: ExactCost>(
        instance: &Instance<C>,
        seed: u64,
        limits: Limits,
    ) -> (Report<C, Assignment>, Observed<C>) {
        let mut observed = Observed {
            solutions: Vec::new(),
            bounds: Vec::new(),
        };
        let report = solve_observed(instance, Config { seed }, limits, &mut observed);
        (report, observed)
    }

    /// Instances from [`uniform`], small enough for brute force, with
    /// forbidden entries so that RN can end on an infinite cost.
    fn generated<C: Cost>(to_cost: fn(i64) -> C) -> impl Strategy<Value = Instance<C>> {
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

    /// Checks every claim of a solve with `seed` and a move limit against
    /// brute force, RN and the checker, and that a second run repeats it.
    fn check_solve<C: ExactCost>(instance: &Instance<C>, seed: u64, move_limit: u64) -> Result<(), TestCaseError> {
        let optimum = proven_optimum(
            instance,
            &brute_force::solve(instance, Limits::default()).unwrap().outcome,
        );
        let limits = Limits {
            nodes: Some(move_limit),
            ..Limits::default()
        };
        let (report, observed) = observed_solve(instance, seed, limits);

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

        let (again, observed_again) = observed_solve(instance, seed, limits);
        prop_assert_eq!(&again.outcome, &report.outcome);
        prop_assert_eq!(again.statistics.nodes, report.statistics.nodes);
        prop_assert_eq!(observed_again, observed);

        let unlimited = solve(instance, Config { seed }, Limits::default());
        if let Some(solution) = unlimited.outcome.solution() {
            prop_assert!(instance.check(solution).is_ok());
        }
        Ok(())
    }

    proptest! {
        #![proptest_config(property_config())]

        #[test]
        fn claims_hold_and_repeat_on_i64(instance in generated(|draw| draw), seed in any::<u64>(), moves in 0..400_u64) {
            check_solve(&instance, seed, moves)?;
        }

        #[test]
        fn claims_hold_and_repeat_on_dyadic_f64(
            instance in generated(|draw| draw as f64 / 8.0),
            seed in any::<u64>(),
            moves in 0..400_u64,
        ) {
            check_solve(&instance, seed, moves)?;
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
        let (report, observed) = observed_solve(&instance, 0, limits);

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
        let solution = solve(&instance, Config { seed: 0 }, limits)
            .outcome
            .solution()
            .cloned()
            .unwrap();
        assert_eq!(solution.assignment(), &vec![1, 0, 0, 1]);
        assert_eq!(Some(solution.cost()), instance.recompute_cost(&vec![1, 1, 0, 0]).ok());
    }

    #[test]
    fn a_seed_and_move_limit_repeat_a_run_with_restarts() {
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
        let (report, observed) = observed_solve(&instance, 11, limits);
        // One descent over 50 nodes moves far fewer than 20 000 times, so
        // the run restarted until the limit, and restarts improved on the
        // first descent.
        assert_eq!(report.statistics.nodes, 20_000);
        assert!(observed.solutions.len() > 2);

        let (again, observed_again) = observed_solve(&instance, 11, limits);
        assert_eq!(again.outcome, report.outcome);
        assert_eq!(again.statistics.nodes, report.statistics.nodes);
        assert_eq!(observed_again, observed);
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
        let (report, observed) = observed_solve(&instance, 0, limits);
        assert_eq!(report.outcome.status(), campion_core::Status::Optimal);
        assert_eq!(observed.bounds, vec![0]);
    }
}
