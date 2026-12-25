use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use crate::Cost;

/// The kind of result a solve reached, without its data.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The solver proved that its solution has the best cost for the problem's
    /// direction: the lowest if the problem minimises, the highest if it
    /// maximises.
    Optimal,
    /// The solver found a solution but did not prove it optimal.
    Feasible,
    /// The solver proved that every assignment has infinite cost.
    Infeasible,
    /// The solver stopped without a solution or a proof.
    Unknown,
}

/// An assignment with its finite cost.
///
/// `A` is the assignment type of the problem family. An assignment with
/// infinite cost is forbidden, so this type refuses to hold one.
#[derive(Debug, Clone, PartialEq)]
pub struct Solution<C, A> {
    assignment: A,
    cost: C,
}

impl<C: Cost, A> Solution<C, A> {
    /// Creates a solution, or returns `None` if `cost` is infinite or invalid.
    pub fn new(assignment: A, cost: C) -> Option<Self> {
        if cost.is_infinite() || !cost.is_valid() {
            return None;
        }
        Some(Self { assignment, cost })
    }

    /// Returns the assignment.
    pub fn assignment(&self) -> &A {
        &self.assignment
    }

    /// Takes the assignment without copying it.
    pub fn into_assignment(self) -> A {
        self.assignment
    }

    /// Returns the cost of the assignment.
    pub fn cost(&self) -> C {
        self.cost.clone()
    }
}

/// The way a problem's objective runs.
///
/// Every runnable solver declares the direction of its problem, so that shared
/// code compares costs and bounds without assuming either way. A problem with
/// no objective, whose solver only reports a summary such as a count, declares
/// [`Minimise`](Direction::Minimise) by convention; its outcomes carry no
/// bound, so nothing depends on the choice.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Direction {
    /// Lower costs are better.
    Minimise,
    /// Higher costs are better.
    Maximise,
}

impl Direction {
    /// Returns whether `cost` is strictly better than `other` in this
    /// direction: lower when minimising, higher when maximising.
    /// [`INFINITY`](Cost::INFINITY) is above every finite cost, so an infinite
    /// upper bound is trivially valid when maximising.
    pub fn is_better<C: Cost>(self, cost: C, other: C) -> bool {
        match self {
            Self::Minimise => cost < other,
            Self::Maximise => cost > other,
        }
    }
}

/// A proven bound on the optimal cost, with the solver's evidence for it.
///
/// The bound lies on the side of the optimum that the problem's [`Direction`]
/// cannot pass: a lower bound when the problem minimises and an upper bound
/// when it maximises.
#[derive(Debug, Clone, PartialEq)]
pub struct Bound<C, W = ()> {
    /// The bound on the optimal cost.
    pub value: C,
    /// The evidence for the bound, of a type the solver chooses, such as a
    /// colouring or dual values. `()` means the solver gives none.
    pub witness: W,
}

/// Makes a bound without a witness.
impl<C> From<C> for Bound<C> {
    fn from(value: C) -> Self {
        Self { value, witness: () }
    }
}

/// What a solve established about its problem.
///
/// A cost is the problem's objective value, whichever way the problem runs.
/// Costs and bounds are in the caller's original scale, whatever the solver
/// did to them internally.
///
/// A bound is the proven bound on the optimal cost in the problem's
/// [`Direction`]: a lower bound when the problem minimises and an upper bound
/// when it maximises. It is never worse than the reported solution's cost,
/// and an optimal solution's cost is its own bound. `W` is the type of the
/// solver's dual witness, the evidence for its bound, such as a colouring,
/// potentials, duals or a cut. It defaults to `()`, which carries none. A
/// solver whose witness is sometimes missing chooses `W = Option<X>`.
///
/// A witness may prove a weaker bound than the outcome's, for example the
/// bound at the root of a search that went on to raise it. Such a witness
/// states the bound it proves, for example as a [`Bound`] of its own, so
/// that it never claims to prove the outcome's bound.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome<C, A, W = ()> {
    /// The solution has the best cost of any assignment, in the problem's
    /// direction. `witness` is the evidence that no assignment does better,
    /// or for the weaker bound that it states.
    Optimal { solution: Solution<C, A>, witness: W },
    /// The best solution found. When a bound is present, minimisation gives
    /// bound ≤ optimum ≤ solution cost. Maximisation reverses both inequalities.
    Feasible {
        solution: Solution<C, A>,
        bound: Option<Bound<C, W>>,
    },
    /// Every assignment has infinite cost, which is forbidden in either
    /// direction.
    Infeasible,
    /// The solver found no solution. A bound, if present, is a lower bound
    /// for minimisation and an upper bound for maximisation.
    Unknown { bound: Option<Bound<C, W>> },
}

impl<C: Cost, A, W> Outcome<C, A, W> {
    /// Returns the kind of this outcome.
    pub fn status(&self) -> Status {
        match self {
            Self::Optimal { .. } => Status::Optimal,
            Self::Feasible { .. } => Status::Feasible,
            Self::Infeasible => Status::Infeasible,
            Self::Unknown { .. } => Status::Unknown,
        }
    }

    /// Returns the solution, if the solver found one.
    pub fn solution(&self) -> Option<&Solution<C, A>> {
        match self {
            Self::Optimal { solution, .. } | Self::Feasible { solution, .. } => Some(solution),
            Self::Infeasible | Self::Unknown { .. } => None,
        }
    }

    /// Returns the proven bound on the optimal cost in the problem's
    /// direction. An optimal solution's cost is its own bound. An infeasible
    /// outcome has none, because it has no cost.
    pub fn bound(&self) -> Option<C> {
        match self {
            Self::Optimal { solution, .. } => Some(solution.cost()),
            Self::Feasible { bound, .. } | Self::Unknown { bound } => bound.as_ref().map(|bound| bound.value.clone()),
            Self::Infeasible => None,
        }
    }

    /// Returns the solver's evidence for its bound, if the outcome has one.
    pub fn witness(&self) -> Option<&W> {
        match self {
            Self::Optimal { witness, .. } => Some(witness),
            Self::Feasible { bound, .. } | Self::Unknown { bound } => bound.as_ref().map(|bound| &bound.witness),
            Self::Infeasible => None,
        }
    }

    /// Takes the solution and the evidence for the bound without copying them.
    pub fn into_solution_and_witness(self) -> (Option<Solution<C, A>>, Option<W>) {
        match self {
            Self::Optimal { solution, witness } => (Some(solution), Some(witness)),
            Self::Feasible { solution, bound } => (Some(solution), bound.map(|b| b.witness)),
            Self::Unknown { bound } => (None, bound.map(|b| b.witness)),
            Self::Infeasible => (None, None),
        }
    }

    /// Converts the witness with `convert`, keeping everything else.
    pub fn map_witness<V>(self, convert: impl FnOnce(W) -> V) -> Outcome<C, A, V> {
        match self {
            Self::Optimal { solution, witness } => Outcome::Optimal {
                solution,
                witness: convert(witness),
            },
            Self::Feasible { solution, bound } => Outcome::Feasible {
                solution,
                bound: bound.map(|bound| Bound {
                    value: bound.value,
                    witness: convert(bound.witness),
                }),
            },
            Self::Infeasible => Outcome::Infeasible,
            Self::Unknown { bound } => Outcome::Unknown {
                bound: bound.map(|bound| Bound {
                    value: bound.value,
                    witness: convert(bound.witness),
                }),
            },
        }
    }

    /// Converts the solution's assignment with `convert`, keeping everything
    /// else.
    pub fn map_assignment<B>(self, convert: impl FnOnce(A) -> B) -> Outcome<C, B, W> {
        // The cost stays the same, so the converted solution stays finite.
        let converted = |solution: Solution<C, A>| Solution {
            assignment: convert(solution.assignment),
            cost: solution.cost,
        };
        match self {
            Self::Optimal { solution, witness } => Outcome::Optimal {
                solution: converted(solution),
                witness,
            },
            Self::Feasible { solution, bound } => Outcome::Feasible {
                solution: converted(solution),
                bound,
            },
            Self::Infeasible => Outcome::Infeasible,
            Self::Unknown { bound } => Outcome::Unknown { bound },
        }
    }
}

/// What a family's solve returns, and what its runner adapter consumes.
#[derive(Debug, Clone, PartialEq)]
pub struct Report<C, A, W = ()> {
    /// The result of the solve.
    pub outcome: Outcome<C, A, W>,
    /// The effort the solve spent.
    pub statistics: Statistics,
}

/// The effort a solve has spent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Statistics {
    /// The work units spent, in the unit that [`Limits::nodes`] caps, such as
    /// search nodes or iterations. A solve in deterministic mode repeats this
    /// number exactly.
    pub nodes: u64,
    /// The wall-clock time spent, which differs between runs.
    pub elapsed: Duration,
}

/// Why a solve ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StopReason {
    /// The solver reached its own end: it proved its result, or its rules
    /// ended it, as when a heuristic has nothing left to try. A solve that
    /// proved its result completed, even if a limit or a request to stop
    /// came at the same time.
    Completed,
    /// The time limit stopped it.
    TimeLimit,
    /// The node limit stopped it.
    NodeLimit,
    /// A request from outside the solver stopped it, such as an observer
    /// that asked to stop or a cancelled [`Cancellation`].
    External,
}

/// The budget a caller gives a solve. The default is unlimited.
///
/// A solver that can be stopped from another thread takes a [`Cancellation`]
/// beside its limits, so that `Limits` stays small and `Copy`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limits {
    /// The wall-clock time the solve may use.
    pub time: Option<Duration>,
    /// The work units the solve may spend, in the unit its documentation
    /// names, such as search nodes or iterations. Unlike a time limit, this
    /// limit stops a deterministic solve at the same point on every run.
    pub nodes: Option<u64>,
}

impl Limits {
    /// Returns whether a solve with these statistics must stop, because it has
    /// reached either limit or gone beyond it.
    pub fn is_reached_by(&self, statistics: &Statistics) -> bool {
        self.reached_by(statistics).is_some()
    }

    /// Returns the limit that a solve with these statistics has reached or
    /// gone beyond, as [`StopReason::NodeLimit`] or
    /// [`StopReason::TimeLimit`], or `None` if it may go on. When both are
    /// reached, it returns the node limit, the one at which a deterministic
    /// solve stops on every run.
    pub fn reached_by(&self, statistics: &Statistics) -> Option<StopReason> {
        if self.nodes.is_some_and(|nodes| statistics.nodes >= nodes) {
            Some(StopReason::NodeLimit)
        } else if self.time.is_some_and(|time| statistics.elapsed >= time) {
            Some(StopReason::TimeLimit)
        } else {
            None
        }
    }
}

/// A handle that stops a running solve from another thread.
///
/// Every clone shares one flag, so a caller keeps one clone, passes another
/// to the solve, and calls [`cancel`](Self::cancel) from any thread. Once
/// cancelled, a handle stays cancelled, and it stops every solve that holds
/// it. Two handles are equal when cancelling one cancels the other.
///
/// A solver that honours a handle checks it where it checks its time limit,
/// so a cancelled solve ends as one whose time limit passed at that moment:
/// with a complete incumbent or none, and [`StopReason::External`]. The
/// solver's internals poll a borrowed [`CancelSignal`] rather than the handle.
///
/// ```
/// use campion_core::Cancellation;
///
/// let cancellation = Cancellation::new();
/// let signal = cancellation.signal();
/// std::thread::scope(|scope| {
///     scope.spawn(|| cancellation.cancel());
/// });
/// assert!(signal.is_cancelled());
/// ```
#[derive(Debug, Clone, Default)]
pub struct Cancellation {
    flag: Arc<AtomicBool>,
}

impl Cancellation {
    /// Returns a handle that nothing has cancelled.
    pub fn new() -> Self {
        Self::default()
    }

    /// Asks every solve that holds this handle, or a clone of it, to stop.
    pub fn cancel(&self) {
        // The flag publishes no other data, so it needs no ordering.
        self.flag.store(true, Ordering::Relaxed);
    }

    /// Returns whether this handle, or a clone of it, has been cancelled.
    pub fn is_cancelled(&self) -> bool {
        self.flag.load(Ordering::Relaxed)
    }

    /// Returns the borrowed signal that a solver's internals poll.
    pub fn signal(&self) -> CancelSignal<'_> {
        CancelSignal { flag: Some(&self.flag) }
    }
}

impl PartialEq for Cancellation {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.flag, &other.flag)
    }
}

impl Eq for Cancellation {}

/// The borrowed side of a [`Cancellation`], which a solver's internals poll.
///
/// It is `Copy`, so a solver passes it to every part that checks its limits
/// without cloning the handle. The default signal belongs to no handle and is
/// never cancelled.
#[derive(Debug, Clone, Copy, Default)]
pub struct CancelSignal<'a> {
    flag: Option<&'a AtomicBool>,
}

impl CancelSignal<'_> {
    /// Returns whether the handle of this signal has been cancelled.
    pub fn is_cancelled(self) -> bool {
        self.flag.is_some_and(|flag| flag.load(Ordering::Relaxed))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solution(cost: i64) -> Solution<i64, Vec<usize>> {
        Solution::new(vec![1, 0], cost).unwrap()
    }

    fn after_nodes(nodes: u64) -> Statistics {
        Statistics {
            nodes,
            ..Statistics::default()
        }
    }

    fn after_seconds(seconds: u64) -> Statistics {
        Statistics {
            elapsed: Duration::from_secs(seconds),
            ..Statistics::default()
        }
    }

    #[test]
    fn solution_keeps_its_assignment_and_cost() {
        let solution = solution(7);
        assert_eq!(solution.assignment(), &[1, 0]);
        assert_eq!(solution.cost(), 7);
    }

    #[test]
    fn solution_accepts_a_negative_cost() {
        assert_eq!(solution(-7).cost(), -7);
    }

    #[test]
    fn solution_refuses_infinite_and_invalid_costs() {
        assert_eq!(Solution::new((), i64::MAX), None);
        assert_eq!(Solution::new((), f64::INFINITY), None);
        assert_eq!(Solution::new((), f64::NEG_INFINITY), None);
        assert_eq!(Solution::new((), f64::NAN), None);
    }

    #[test]
    fn optimal_outcome_uses_its_cost_as_bound() {
        let outcome = Outcome::Optimal {
            solution: solution(7),
            witness: "proof",
        };
        assert_eq!(outcome.status(), Status::Optimal);
        assert_eq!(outcome.solution(), Some(&solution(7)));
        assert_eq!(outcome.bound(), Some(7));
        assert_eq!(outcome.witness(), Some(&"proof"));
    }

    #[test]
    fn feasible_outcome_gives_its_solution_and_bound() {
        let outcome = Outcome::Feasible {
            solution: solution(7),
            bound: Some(Bound {
                value: 5,
                witness: "colouring",
            }),
        };
        assert_eq!(outcome.status(), Status::Feasible);
        assert_eq!(outcome.solution(), Some(&solution(7)));
        assert_eq!(outcome.bound(), Some(5));
        assert_eq!(outcome.witness(), Some(&"colouring"));
    }

    #[test]
    fn infeasible_outcome_has_no_solution_bound_or_witness() {
        let outcome: Outcome<i64, Vec<usize>> = Outcome::Infeasible;
        assert_eq!(outcome.status(), Status::Infeasible);
        assert_eq!(outcome.solution(), None);
        assert_eq!(outcome.bound(), None);
        assert_eq!(outcome.witness(), None);
    }

    #[test]
    fn unknown_outcome_gives_only_its_bound() {
        let outcome: Outcome<i64, Vec<usize>> = Outcome::Unknown {
            bound: Some(Bound::from(5)),
        };
        assert_eq!(outcome.status(), Status::Unknown);
        assert_eq!(outcome.solution(), None);
        assert_eq!(outcome.bound(), Some(5));
        assert_eq!(outcome.witness(), Some(&()));
    }

    #[test]
    fn map_assignment_keeps_the_cost_and_bound() {
        let outcome = Outcome::Feasible {
            solution: solution(7),
            bound: Some(Bound::from(5)),
        };
        let mapped = outcome.map_assignment(|assignment| assignment.len());
        assert_eq!(
            mapped,
            Outcome::Feasible {
                solution: Solution::new(2, 7).unwrap(),
                bound: Some(Bound::from(5)),
            }
        );
    }

    #[test]
    fn map_witness_keeps_the_solution_and_bound() {
        let outcome: Outcome<i64, Vec<usize>, &str> = Outcome::Unknown {
            bound: Some(Bound {
                value: 5,
                witness: "colouring",
            }),
        };
        let mapped = outcome.map_witness(str::len);
        assert_eq!(mapped.bound(), Some(5));
        assert_eq!(mapped.witness(), Some(&9));
        let optimal = Outcome::Optimal {
            solution: solution(7),
            witness: "proof",
        };
        assert_eq!(
            optimal.map_witness(|_| ()),
            Outcome::Optimal {
                solution: solution(7),
                witness: (),
            }
        );
    }

    #[test]
    fn direction_decides_which_cost_is_better() {
        assert!(Direction::Minimise.is_better(3_i64, 5));
        assert!(!Direction::Minimise.is_better(5_i64, 3));
        assert!(Direction::Maximise.is_better(5_i64, 3));
        assert!(!Direction::Maximise.is_better(3_i64, 5));
        assert!(!Direction::Minimise.is_better(3_i64, 3));
        assert!(!Direction::Maximise.is_better(3_i64, 3));
        assert!(Direction::Maximise.is_better(i64::INFINITY, 3));
    }

    #[test]
    fn default_limits_are_never_reached() {
        let spent = Statistics {
            nodes: u64::MAX,
            elapsed: Duration::MAX,
        };
        assert!(!Limits::default().is_reached_by(&spent));
    }

    #[test]
    fn node_limit_is_reached_at_the_limit() {
        let limits = Limits {
            nodes: Some(10),
            ..Limits::default()
        };
        assert!(!limits.is_reached_by(&after_nodes(9)));
        assert!(limits.is_reached_by(&after_nodes(10)));
        assert!(limits.is_reached_by(&after_nodes(11)));
    }

    #[test]
    fn node_limit_wins_when_both_limits_are_reached() {
        let limits = Limits {
            time: Some(Duration::from_secs(10)),
            nodes: Some(10),
        };
        let spent = Statistics {
            nodes: 10,
            elapsed: Duration::from_secs(10),
        };
        assert_eq!(limits.reached_by(&spent), Some(StopReason::NodeLimit));
        assert_eq!(limits.reached_by(&after_seconds(10)), Some(StopReason::TimeLimit));
        assert_eq!(limits.reached_by(&after_nodes(9)), None);
    }

    #[test]
    fn cancelling_one_clone_cancels_every_clone_and_signal() {
        let cancellation = Cancellation::new();
        let clone = cancellation.clone();
        let signal = cancellation.signal();
        assert!(!clone.is_cancelled());
        assert!(!signal.is_cancelled());
        clone.cancel();
        assert!(cancellation.is_cancelled());
        assert!(signal.is_cancelled());
        assert_eq!(cancellation, clone);
        assert_ne!(cancellation, Cancellation::new());
        assert!(!CancelSignal::default().is_cancelled());
    }

    #[test]
    fn time_limit_is_reached_at_the_limit() {
        let limits = Limits {
            time: Some(Duration::from_secs(10)),
            ..Limits::default()
        };
        assert!(!limits.is_reached_by(&after_seconds(9)));
        assert!(limits.is_reached_by(&after_seconds(10)));
        assert!(limits.is_reached_by(&after_seconds(11)));
    }
}
