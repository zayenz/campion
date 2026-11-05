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

    /// Returns the cost of the assignment.
    pub fn cost(&self) -> C {
        self.cost
    }
}

/// What a solve established about its problem.
///
/// A cost is the problem's objective value, whichever way the problem runs.
/// Costs and bounds are in the caller's original scale, whatever the solver
/// did to them internally.
#[derive(Debug, Clone, PartialEq)]
pub enum Outcome<C, A> {
    /// The solution has the best cost of any assignment, in the problem's
    /// direction.
    Optimal(Solution<C, A>),
    /// The solution is the best the solver found. The optimal cost is at least
    /// `lower_bound`, if the solver has one.
    Feasible {
        solution: Solution<C, A>,
        lower_bound: Option<C>,
    },
    /// Every assignment has infinite cost.
    Infeasible,
    /// The solver found nothing conclusive. The optimal cost is at least
    /// `lower_bound`, if the solver has one.
    Unknown { lower_bound: Option<C> },
}

impl<C: Cost, A> Outcome<C, A> {
    /// Returns the kind of this outcome.
    pub fn status(&self) -> Status {
        match self {
            Self::Optimal(_) => Status::Optimal,
            Self::Feasible { .. } => Status::Feasible,
            Self::Infeasible => Status::Infeasible,
            Self::Unknown { .. } => Status::Unknown,
        }
    }

    /// Returns the solution, if the solver found one.
    pub fn solution(&self) -> Option<&Solution<C, A>> {
        match self {
            Self::Optimal(solution) | Self::Feasible { solution, .. } => Some(solution),
            Self::Infeasible | Self::Unknown { .. } => None,
        }
    }

    /// Returns the best proven lower bound on the optimal cost. An optimal
    /// solution's cost is its own bound, whichever way the problem runs. An
    /// infeasible outcome has none, because it has no cost.
    pub fn lower_bound(&self) -> Option<C> {
        match self {
            Self::Optimal(solution) => Some(solution.cost()),
            Self::Feasible { lower_bound, .. } | Self::Unknown { lower_bound } => *lower_bound,
            Self::Infeasible => None,
        }
    }
}

/// What a family's solve returns, and what its runner adapter consumes.
#[derive(Debug, Clone, PartialEq)]
pub struct Report<C, A> {
    /// The result of the solve.
    pub outcome: Outcome<C, A>,
    /// The effort the solve spent.
    pub statistics: Statistics,
}

/// The effort a solve has spent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Statistics {
    /// The search nodes visited. A solve in deterministic mode repeats this
    /// number exactly.
    pub nodes: u64,
    /// The wall-clock time spent, which differs between runs.
    pub elapsed: Duration,
}

/// The budget a caller gives a solve. The default is unlimited.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limits {
    /// The wall-clock time the solve may use.
    pub time: Option<Duration>,
    /// The search nodes the solve may visit. Unlike a time limit, this limit
    /// stops a deterministic solve at the same point on every run.
    pub nodes: Option<u64>,
}

impl Limits {
    /// Returns whether a solve with these statistics must stop, because it has
    /// reached either limit or gone beyond it.
    pub fn is_reached_by(&self, statistics: &Statistics) -> bool {
        self.time.is_some_and(|time| statistics.elapsed >= time)
            || self.nodes.is_some_and(|nodes| statistics.nodes >= nodes)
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
    fn optimal_outcome_uses_its_cost_as_lower_bound() {
        let outcome = Outcome::Optimal(solution(7));
        assert_eq!(outcome.status(), Status::Optimal);
        assert_eq!(outcome.solution(), Some(&solution(7)));
        assert_eq!(outcome.lower_bound(), Some(7));
    }

    #[test]
    fn feasible_outcome_gives_its_solution_and_bound() {
        let outcome = Outcome::Feasible {
            solution: solution(7),
            lower_bound: Some(5),
        };
        assert_eq!(outcome.status(), Status::Feasible);
        assert_eq!(outcome.solution(), Some(&solution(7)));
        assert_eq!(outcome.lower_bound(), Some(5));
    }

    #[test]
    fn infeasible_outcome_has_no_solution_or_bound() {
        let outcome: Outcome<i64, Vec<usize>> = Outcome::Infeasible;
        assert_eq!(outcome.status(), Status::Infeasible);
        assert_eq!(outcome.solution(), None);
        assert_eq!(outcome.lower_bound(), None);
    }

    #[test]
    fn unknown_outcome_gives_only_its_bound() {
        let outcome: Outcome<i64, Vec<usize>> = Outcome::Unknown { lower_bound: Some(5) };
        assert_eq!(outcome.status(), Status::Unknown);
        assert_eq!(outcome.solution(), None);
        assert_eq!(outcome.lower_bound(), Some(5));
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
