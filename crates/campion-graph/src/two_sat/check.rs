use std::error::Error;
use std::fmt::{self, Display, Formatter};

use super::{Formula, ImplicationCycle, Literal};

impl Formula {
    /// Checks that `assignment` has a value per variable and makes a literal of every
    /// clause true.
    pub fn check_assignment(&self, assignment: &[bool]) -> Result<(), Violation> {
        if assignment.len() != self.variable_count as usize {
            return Err(Violation::ValueCount {
                variables: self.variable_count,
                values: assignment.len(),
            });
        }
        let is_broken = |literals: &[Literal; 2]| !literals.iter().any(|literal| literal.is_true(assignment));
        match self.clauses.iter().position(is_broken) {
            Some(clause) => Err(Violation::BrokenClause { clause }),
            None => Ok(()),
        }
    }

    /// Checks that `cycle` proves the formula unsatisfiable, by the conditions of
    /// [the module](super#checking).
    pub fn check_cycle(&self, cycle: &ImplicationCycle) -> Result<(), Violation> {
        let Some(first) = cycle.steps.first() else {
            return Err(Violation::EmptyCycle);
        };
        let successors = cycle.steps.iter().skip(1).chain([first]);
        for (position, (step, next)) in cycle.steps.iter().zip(successors).enumerate() {
            let &[a, b] = self.clauses.get(step.clause).ok_or(Violation::UnknownClause {
                step: position,
                clause: step.clause,
            })?;
            let implication = (!step.literal, next.literal);
            if (a, b) != implication && (b, a) != implication {
                return Err(Violation::NoImplication { step: position });
            }
        }
        if !cycle.steps.iter().any(|step| step.literal == !first.literal) {
            return Err(Violation::NoNegation);
        }
        Ok(())
    }
}

/// The reason a claimed assignment or [`ImplicationCycle`] is refused. Steps and clauses
/// are counted from zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The assignment has `values` values for `variables` variables.
    ValueCount { variables: u32, values: usize },
    /// The assignment makes both literals of `clause` false.
    BrokenClause { clause: usize },
    /// The cycle has no step.
    EmptyCycle,
    /// Step `step` names `clause`, which the formula does not have.
    UnknownClause { step: usize, clause: usize },
    /// The clause of step `step` does not hold the negation of its literal and the next
    /// step's literal.
    NoImplication { step: usize },
    /// The negation of the first step's literal is the literal of no step.
    NoNegation,
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::ValueCount { variables, values } => {
                write!(formatter, "{values} values do not pair up with {variables} variables")
            }
            Self::BrokenClause { clause } => write!(formatter, "the assignment breaks clause {clause}"),
            Self::EmptyCycle => write!(formatter, "the cycle has no step"),
            Self::UnknownClause { step, clause } => {
                write!(formatter, "step {step} names clause {clause}, which the formula lacks")
            }
            Self::NoImplication { step } => {
                write!(
                    formatter,
                    "the clause of step {step} does not imply the next step's literal"
                )
            }
            Self::NoNegation => write!(formatter, "the cycle does not pass through the negation of its start"),
        }
    }
}

impl Error for Violation {}
