//! Depth-first branch and bound on a [`SearchState`] (D5, D17).
//!
//! [`run`] explores a tree of search nodes with an explicit stack, so a deep
//! binary tree cannot overflow the call stack. Each search node propagates
//! under its stopping policy, then branches on the node that the variable
//! ordering picks, or completes and offers a solution at a leaf. A branch
//! whose propagation fails is reported to the ordering, which may learn from
//! it. Each node on the stack holds one checkpoint and its remaining
//! branches, each with the lower bound of its region.
//!
//! **Offer before you prune** (D12, portfolio lessons §1). The search keeps no
//! private bound. It offers every solution to the shared incumbent, with its
//! cost from the checker, and prunes only with the bound it reads back from
//! the incumbent, adopting a changed incumbent by its epoch. The reported
//! solution is always the incumbent's, so an exhausted search proves it
//! optimal even when another worker improved it.
//!
//! **Partial outcomes.** A search node whose propagation stops on a budget can
//! only be undone (state-restoration.md §5.1), so the search abandons its
//! region. The region's bound joins the reported lower bound, and the search
//! no longer claims `Optimal` or `Infeasible`.
//!
//! **Lower bounds.** The optimum is at least the minimum of the incumbent's
//! cost, the bounds of the open regions and those of the abandoned ones,
//! because a region pruned under an earlier, higher cutoff holds nothing
//! cheaper than the incumbent. Reported bounds never decrease.

use std::sync::Arc;
use std::time::Instant;

use campion_core::{
    Cost, Limits, Outcome as SolveOutcome, Report, Solution as CoreSolution, SolutionChecker, Statistics,
};

use super::events::{RootOutcome, SearchEvent, SearchEventKind, SearchObserver};
use super::incumbent::{Incumbent, Solution};
use super::ordering::{Failure, NodeOrder};
use super::{Checkpoint, Decision, Outcome, SearchState, Settings};
use crate::certificate::Certificate;
use crate::exact::{Branching, ExactCost, Solved};
use crate::model::{Assignment, Instance, NodeId};
use crate::propagation::Stop;
use crate::working::{Observer, WorkerId};

/// The worker of a sequential search.
const WORKER: WorkerId = WorkerId(0);

/// How the search branches and propagates.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Setup {
    pub(crate) branching: Branching,
    pub(crate) settings: Settings,
    /// When propagation at a search node below the root stops. The root
    /// always propagates to its fixpoint.
    pub(crate) stop: Stop,
}

/// The limits of a solve and the instant they are measured from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Budget {
    pub(crate) limits: Limits,
    pub(crate) start: Instant,
}

/// Runs DFS branch and bound on `instance` under `assumptions` within
/// `budget`, and returns the result, whose solution is the incumbent's.
/// `order` picks the node to branch on and learns from each failed branch,
/// every kernel event goes to `kernel` and every search event to `observer`.
#[expect(
    clippy::too_many_arguments,
    reason = "each argument is a separate service of the search; a struct would only regroup them"
)]
pub(crate) fn run<'a, C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>>(
    instance: &'a Instance<C>,
    setup: Setup,
    order: S,
    assumptions: &[Decision],
    budget: Budget,
    view: &mut IncumbentView<'a, C>,
    observer: &mut O,
    kernel: K,
) -> Solved<C> {
    let mut search = Dfs {
        state: SearchState::with_observer(instance, setup.settings, WORKER, kernel, assumptions),
        view,
        observer,
        order,
        setup,
        budget,
        nodes: 0,
        stack: Vec::new(),
        abandoned: C::INFINITY,
        reported: None,
    };
    let (end, certificate) = search.explore();
    let report = search.finish(end);
    Solved { report, certificate }
}

/// The search's window on the shared incumbent: the only path for its offers
/// and the only source of its upper bound.
///
/// The incumbent keeps costs in the caller's scale, as the checker computes
/// them, while pruning works in the normalised scale. This view converts
/// between them in one place: the upper bound is the cost minus the
/// instance's offset, and a lower bound plus the offset is in the caller's
/// scale. On i64 both are exact. On f64 the two scales can round apart, which
/// the pruning tolerance absorbs (open question 8).
pub(crate) struct IncumbentView<'a, C> {
    incumbent: &'a Incumbent<C, usize>,
    instance: &'a Instance<C>,
    /// The solution adopted at the last refresh, if there was one.
    adopted: Option<Arc<Solution<C, usize>>>,
    /// The epoch of `adopted`, or 0 without one.
    adopted_epoch: u64,
    /// The cost of the last solution reported as an improvement.
    reported_cost: C,
}

impl<'a, C: ExactCost> IncumbentView<'a, C> {
    /// Returns a view of `incumbent`, a shared incumbent of `instance`, that
    /// has adopted its current solution.
    pub(crate) fn new(instance: &'a Instance<C>, incumbent: &'a Incumbent<C, usize>) -> Self {
        let mut view = Self {
            incumbent,
            instance,
            adopted: None,
            adopted_epoch: 0,
            reported_cost: C::INFINITY,
        };
        view.refresh();
        view
    }

    /// Adopts the incumbent's solution if its epoch changed. It takes the
    /// incumbent's lock only then, and the cost, assignment and epoch it
    /// adopts all come from one offer.
    fn refresh(&mut self) {
        if self.incumbent.epoch() == self.adopted_epoch {
            return;
        }
        self.adopted = self.incumbent.best();
        self.adopted_epoch = self.adopted.as_ref().map_or(0, |solution| solution.epoch);
    }

    /// Returns the adopted cost in the normalised scale, or ∞ without one.
    /// It never rises, because the incumbent's cost never does.
    fn upper_bound(&self) -> C {
        self.adopted
            .as_ref()
            .map_or(C::INFINITY, |solution| solution.cost.minus(self.instance.offset()))
    }

    /// Returns the normalised `bound` in the caller's scale, or `None` if it
    /// is ∞.
    fn to_original(&self, bound: C) -> Option<C> {
        (!bound.is_infinite()).then(|| bound.plus(self.instance.offset()))
    }

    /// Returns the incumbent's current solution, which may be newer than the
    /// adopted one.
    fn best(&self) -> Option<Arc<Solution<C, usize>>> {
        self.incumbent.best()
    }

    /// Returns the adopted solution's option of `node`, without copying its
    /// assignment.
    fn option_of(&self, node: NodeId) -> Option<usize> {
        self.adopted.as_ref().map(|solution| solution.assignment[node.index()])
    }

    /// Offers `assignment` to the incumbent at its checked cost, and reports
    /// it to `observer` if the incumbent accepted it and it is cheaper than
    /// every solution reported before. An equal-cost replacement is not an
    /// improvement.
    ///
    /// # Panics
    ///
    /// Panics if the checker rejects `assignment`, which would be a solver
    /// bug that could otherwise end the search on a wrong optimum.
    pub(crate) fn offer(&mut self, assignment: &Assignment, observer: &mut impl SearchObserver<C>) {
        let cost = self.checked_cost(assignment);
        if self.incumbent.offer(cost, assignment) && cost < self.reported_cost {
            self.reported_cost = cost;
            emit(observer, SearchEventKind::Solution { cost, assignment });
        }
    }

    /// Offers a warm start, which is never reported as an improvement.
    ///
    /// # Panics
    ///
    /// Panics if the checker rejects `assignment`; the caller validates it.
    pub(crate) fn offer_warm_start(&mut self, assignment: &Assignment) {
        let cost = self.checked_cost(assignment);
        self.incumbent.offer(cost, assignment);
    }

    fn checked_cost(&self, assignment: &Assignment) -> C {
        self.instance
            .recompute_cost(assignment)
            .unwrap_or_else(|violation| panic!("search offered an assignment that the checker rejects: {violation}"))
    }
}

/// One search, with the services it reports to.
struct Dfs<'s, 'a, C, S, O, K> {
    state: SearchState<'a, C, K>,
    view: &'s mut IncumbentView<'a, C>,
    observer: &'s mut O,
    order: S,
    setup: Setup,
    budget: Budget,
    /// The search nodes propagated, the root included.
    nodes: u64,
    /// The search nodes still open, the root first.
    stack: Vec<Frame<C>>,
    /// The lowest bound of a region that the search abandoned, or ∞.
    abandoned: C,
    /// The highest lower bound reported, normalised.
    reported: Option<C>,
}

/// How exploration ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// A limit or the observer stopped the search before the root
    /// propagated.
    BeforeRoot,
    /// A limit or the observer stopped the search with regions still open.
    Stopped,
    /// Every region is closed or abandoned.
    Exhausted,
}

/// A search node on the stack.
struct Frame<C> {
    checkpoint: Checkpoint,
    /// How many decisions the path holds at this node.
    depth: usize,
    /// The branches still to explore, the next one last.
    branches: Vec<Branch<C>>,
    /// The lowest bound of the regions still open at the node's ancestors.
    ancestors_bound: C,
    /// The node's c₀ when it opened, normalised.
    constant: C,
}

/// One branch of a search node, with the lower bound of its region in the
/// normalised scale.
#[derive(Debug, Clone, Copy)]
struct Branch<C> {
    decision: Decision,
    bound: C,
}

impl<C: Cost> Frame<C> {
    /// Returns the lowest bound of the regions still open at this node and
    /// its ancestors.
    fn open_bound(&self) -> C {
        self.branches
            .iter()
            .map(|branch| branch.bound)
            .fold(self.ancestors_bound, lower)
    }
}

impl<C: ExactCost, S: NodeOrder, O: SearchObserver<C>, K: Observer<C>> Dfs<'_, '_, C, S, O, K> {
    /// Propagates the root, then explores until every region is closed or
    /// abandoned or a limit or the observer stops the search. Returns how it ended and the
    /// root certificate.
    ///
    /// The proof log mirrors the stack from the search events, so their
    /// order is a contract: `Open` pushes a frame and `Close` pops it,
    /// `Branch` comes after the undo to its frame's checkpoint, and `Fail`
    /// or `Leaf` ends a search node that does not open.
    fn explore(&mut self) -> (End, Option<Certificate>) {
        if self.must_stop() {
            return (End::BeforeRoot, None);
        }
        // The root always reaches its fixpoint, so it can be checkpointed and
        // gives the strongest root bound and certificate.
        let root = match self.propagate(Stop::AtFixpoint) {
            Outcome::Stable => RootOutcome::Stable,
            Outcome::Failed { .. } => RootOutcome::Failed,
            Outcome::Partial => unreachable!("propagation to the fixpoint is never partial"),
        };
        self.observer.observe_root(root);
        let certificate = C::root_certificate(self.state.graph());
        match root {
            RootOutcome::Stable => {
                // The certificate holds the root baseline, and search never
                // undoes past the root, so its history goes before the root
                // checkpoint.
                self.state
                    .drop_root_history()
                    .expect("a stable root holds only its assumptions");
                self.expand();
            }
            RootOutcome::Failed => self.emit_fail(),
        }
        self.report_lower_bound();
        while self.close_exhausted_frames() {
            // Checked before a branch leaves its frame, so that a stopped
            // search keeps it in the frontier.
            if self.must_stop() {
                return (End::Stopped, certificate);
            }
            self.explore_next_branch();
            self.report_lower_bound();
        }
        (End::Exhausted, certificate)
    }

    /// Pops the frames on top of the stack that have no branch left, and
    /// returns whether a frame remains.
    fn close_exhausted_frames(&mut self) -> bool {
        while let Some(frame) = self.stack.last() {
            if !frame.branches.is_empty() {
                return true;
            }
            let path = &self.state.path()[..frame.depth];
            let constant = frame.constant;
            let upper_bound = self.view.upper_bound();
            emit(
                self.observer,
                SearchEventKind::Close {
                    path,
                    constant,
                    upper_bound,
                },
            );
            self.stack.pop();
        }
        false
    }

    /// Takes the next branch of the top frame and explores it, unless the
    /// incumbent's bound prunes it. A failed branch is reported to the
    /// ordering; a pruned or abandoned one is not.
    fn explore_next_branch(&mut self) {
        let frame = self.stack.last_mut().expect("a frame remains");
        let branch = frame.branches.pop().expect("the top frame has a branch left");
        self.view.refresh();
        let frame = self.stack.last().expect("a frame remains");
        if branch.bound >= self.pruning_top() {
            let path = &self.state.path()[..frame.depth];
            let constant = frame.constant;
            let upper_bound = self.view.upper_bound();
            emit(
                self.observer,
                SearchEventKind::Prune {
                    path,
                    decision: branch.decision,
                    bound: branch.bound,
                    constant,
                    upper_bound,
                },
            );
            return;
        }
        self.state
            .undo_to(&frame.checkpoint)
            .expect("the checkpoint of a frame on the stack is valid");
        let path = self.state.path();
        let decision = branch.decision;
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            SearchEventKind::Branch {
                path,
                decision,
                constant,
                upper_bound,
            },
        );
        self.state
            .apply(decision)
            .expect("a stable state takes a decision on a live node");
        match self.propagate(self.setup.stop) {
            Outcome::Stable => self.expand(),
            Outcome::Failed { blamed } => {
                let failure = Failure {
                    node: decision.node(),
                    blamed,
                };
                self.order.record_failure(self.state.graph(), failure);
                self.emit_fail();
            }
            Outcome::Partial => self.abandoned = lower(self.abandoned, branch.bound),
        }
    }

    /// Counts a search node and propagates it under `stop`, pruning with the
    /// incumbent's bound adopted just before.
    fn propagate(&mut self, stop: Stop) -> Outcome {
        self.nodes += 1;
        self.view.refresh();
        self.state
            .propagate(self.view.upper_bound(), stop)
            .expect("the incumbent's bound never rises above the cutoff")
    }

    /// Branches on the node that the ordering picks in the stable state, or
    /// completes and offers its solution if every node is decided.
    fn expand(&mut self) {
        let graph = self.state.graph();
        let candidates = (0..graph.node_count())
            .map(NodeId::new)
            .filter(|&node| !graph.is_eliminated(node) && graph.domain(node).count() > 1);
        let Some(node) = self.order.select(graph, candidates) else {
            self.offer_leaf();
            return;
        };
        let branches = self.branches(node);
        let checkpoint = self.state.checkpoint().expect("a stable state takes a checkpoint");
        let ancestors_bound = self.stack.last().map_or(C::INFINITY, Frame::open_bound);
        let constant = self.state.graph().constant();
        self.stack.push(Frame {
            checkpoint,
            depth: self.state.path().len(),
            branches,
            ancestors_bound,
            constant,
        });
        let path = self.state.path();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            SearchEventKind::Open {
                path,
                constant,
                upper_bound,
            },
        );
    }

    /// Returns the branches on `node`, the first to explore last. Values
    /// come in order: the incumbent's option first, then by child bound.
    fn branches(&self, node: NodeId) -> Vec<Branch<C>> {
        let preferred = self.view.option_of(node);
        let mut values: Vec<(usize, C)> = self
            .state
            .graph()
            .domain(node)
            .iter()
            .map(|option| (option, self.state.child_bound(node, option)))
            .collect();
        // The sort is stable and the domain ascending, so ties keep the lower
        // option first (D18).
        values.sort_by(|(option, bound), (other, other_bound)| {
            let is_other = |option| Some(option) != preferred;
            is_other(*option).cmp(&is_other(*other)).then_with(|| {
                bound
                    .partial_cmp(other_bound)
                    .expect("child bounds are comparable costs")
            })
        });
        let assign = |&(option, bound): &(usize, C)| Branch {
            decision: Decision::Assign { node, option },
            bound,
        };
        match self.setup.branching {
            Branching::DWay => values.iter().rev().map(assign).collect(),
            Branching::Binary => {
                let (first, rest) = values.split_first().expect("a branching node has live options");
                let remove = Branch {
                    decision: Decision::Remove { node, option: first.0 },
                    bound: rest.iter().map(|&(_, bound)| bound).fold(C::INFINITY, lower),
                };
                vec![remove, assign(first)]
            }
        }
    }

    /// Completes the leaf's assignment by backpropagation and offers it.
    fn offer_leaf(&mut self) {
        let graph = self.state.graph();
        let mut assignment: Vec<usize> = (0..graph.node_count())
            .map(|node| {
                let mut options = graph.domain(NodeId::new(node)).iter();
                options.next().expect("a stable state leaves every node a live option")
            })
            .collect();
        graph.backpropagate(&mut assignment);
        self.view.offer(&assignment, self.observer);
        self.view.refresh();
        let path = self.state.path();
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            SearchEventKind::Leaf {
                path,
                constant,
                upper_bound,
            },
        );
    }

    fn emit_fail(&mut self) {
        let path = self.state.path();
        let constant = self.state.graph().constant();
        let upper_bound = self.view.upper_bound();
        emit(
            self.observer,
            SearchEventKind::Fail {
                path,
                constant,
                upper_bound,
            },
        );
    }

    /// Reports the frontier bound if it rose above every reported bound.
    fn report_lower_bound(&mut self) {
        self.view.refresh();
        let bound = self.frontier_bound();
        if self.reported.is_some_and(|reported| bound <= reported) {
            return;
        }
        if let Some(original) = self.view.to_original(bound) {
            self.reported = Some(bound);
            emit(self.observer, SearchEventKind::LowerBound { bound: original });
        }
    }

    /// Returns the lowest of the incumbent's bound and the bounds of the open
    /// and abandoned regions, normalised. It bounds the optimum only after a
    /// refresh that follows the search's last offer: a closed leaf's region
    /// is as cheap as its solution, which only the incumbent may know.
    fn frontier_bound(&self) -> C {
        let open = self.stack.last().map_or(C::INFINITY, Frame::open_bound);
        lower(lower(self.view.upper_bound(), open), self.abandoned)
    }

    /// Returns the top that a branch's bound must stay below to be explored.
    fn pruning_top(&self) -> C {
        C::pruning_top(self.view.upper_bound(), self.setup.settings.epsilon)
    }

    fn statistics(&self) -> Statistics {
        Statistics {
            nodes: self.nodes,
            elapsed: self.budget.start.elapsed(),
        }
    }

    /// Returns whether a limit is reached or the observer asks the search to
    /// stop.
    fn must_stop(&self) -> bool {
        self.budget.limits.is_reached_by(&self.statistics()) || self.observer.is_stop_requested()
    }

    /// Returns the report of a search that ended with `end`. Its solution is
    /// the incumbent's.
    fn finish(mut self, end: End) -> Report<C, Assignment> {
        let solution = self.view.best().map(|best| {
            CoreSolution::new(best.assignment.clone(), best.cost).expect("the incumbent holds finite costs")
        });
        let is_proof = end == End::Exhausted && self.abandoned.is_infinite();
        let outcome = match (is_proof, solution) {
            (true, Some(solution)) => {
                self.report_lower_bound();
                SolveOutcome::Optimal(solution)
            }
            (true, None) => SolveOutcome::Infeasible,
            (false, solution) => {
                let lower_bound = self.final_lower_bound(end);
                match solution {
                    Some(solution) => SolveOutcome::Feasible { solution, lower_bound },
                    None => SolveOutcome::Unknown { lower_bound },
                }
            }
        };
        Report {
            outcome,
            statistics: self.statistics(),
        }
    }

    /// Returns the lower bound of a search that ended without a proof, in
    /// the caller's scale: the highest of the reported bounds and the final
    /// frontier bound.
    fn final_lower_bound(&mut self, end: End) -> Option<C> {
        if end == End::BeforeRoot {
            return None;
        }
        self.view.refresh();
        let bound = self.frontier_bound();
        let bound = self.reported.map_or(bound, |reported| higher(reported, bound));
        self.view.to_original(bound)
    }
}

fn emit<C>(observer: &mut impl SearchObserver<C>, kind: SearchEventKind<'_, C>) {
    observer.observe(SearchEvent { worker: WORKER, kind });
}

fn lower<C: Cost>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

fn higher<C: Cost>(first: C, second: C) -> C {
    if second > first { second } else { first }
}
