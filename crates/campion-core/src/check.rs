use std::error::Error;
use std::fmt::{self, Debug, Display, Formatter};

use crate::{Cost, Direction, Solution};

/// Checks claimed solutions against an original model.
///
/// A family implements [`recompute_cost`](SolutionChecker::recompute_cost)
/// without using its solvers, so that the check stays independent of them.
pub trait SolutionChecker {
    /// The cost type of the model.
    type Cost: Cost;
    /// The family's assignment type.
    type Assignment;
    /// The family's reasons to reject an assignment, such as an incomplete
    /// assignment or a forbidden choice.
    type Violation;

    /// Returns which way the model's objective runs.
    fn direction(&self) -> Direction;

    /// Returns the finite cost of `assignment` in the model, or the reason why
    /// the assignment is not a solution.
    fn recompute_cost(&self, assignment: &Self::Assignment) -> Result<Self::Cost, Self::Violation>;

    /// Confirms that the claimed assignment is a solution of the model and
    /// that its cost equals the claimed cost exactly.
    fn check(
        &self,
        claimed: &Solution<Self::Cost, Self::Assignment>,
    ) -> Result<(), CheckError<Self::Cost, Self::Violation>> {
        let recomputed = self
            .recompute_cost(claimed.assignment())
            .map_err(CheckError::Violation)?;
        if recomputed != claimed.cost() {
            return Err(CheckError::WrongCost {
                claimed: claimed.cost(),
                recomputed,
            });
        }
        Ok(())
    }
}

/// The reason [`SolutionChecker::check`] rejected a claimed solution.
#[derive(Debug, Clone, PartialEq)]
pub enum CheckError<C, V> {
    /// The assignment is not a solution of the model.
    Violation(V),
    /// The assignment is a solution, but the model gives it another cost.
    WrongCost { claimed: C, recomputed: C },
}

impl<C: Cost, V: Display> Display for CheckError<C, V> {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Violation(violation) => write!(formatter, "invalid solution: {violation}"),
            Self::WrongCost { claimed, recomputed } => write!(
                formatter,
                "solution claims cost {claimed:?} but the model gives {recomputed:?}"
            ),
        }
    }
}

impl<C: Cost, V: Debug + Display> Error for CheckError<C, V> {}

#[cfg(test)]
mod tests {
    use super::*;

    /// A model whose assignments are lists of costs to add up. It forbids
    /// empty lists.
    struct SumChecker;

    impl SolutionChecker for SumChecker {
        type Cost = i64;
        type Assignment = Vec<i64>;
        type Violation = &'static str;

        fn direction(&self) -> Direction {
            Direction::Minimise
        }

        fn recompute_cost(&self, assignment: &Vec<i64>) -> Result<i64, &'static str> {
            if assignment.is_empty() {
                return Err("empty assignment");
            }
            Ok(assignment.iter().sum())
        }
    }

    #[test]
    fn check_accepts_the_correct_cost() {
        let claimed = Solution::new(vec![2, 3], 5).unwrap();
        assert_eq!(SumChecker.check(&claimed), Ok(()));
    }

    #[test]
    fn check_reports_a_wrong_cost() {
        let claimed = Solution::new(vec![2, 3], 4).unwrap();
        let error = SumChecker.check(&claimed).unwrap_err();
        assert_eq!(
            error,
            CheckError::WrongCost {
                claimed: 4,
                recomputed: 5
            }
        );
        assert_eq!(error.to_string(), "solution claims cost 4 but the model gives 5");
    }

    #[test]
    fn check_passes_through_a_violation() {
        let claimed = Solution::new(vec![], 0).unwrap();
        let error = SumChecker.check(&claimed).unwrap_err();
        assert_eq!(error, CheckError::Violation("empty assignment"));
        assert_eq!(error.to_string(), "invalid solution: empty assignment");
    }
}
