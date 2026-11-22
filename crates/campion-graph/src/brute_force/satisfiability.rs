//! The oracle of 2-SAT.

use super::BruteForceError;
use crate::two_sat::{Formula, Literal};

/// The most variables whose assignments [`is_satisfiable`] agrees to enumerate.
pub const MAX_SATISFIABILITY_VARIABLES: u32 = 20;

/// Returns whether some assignment satisfies `formula`, by trying them all.
///
/// ```
/// use campion_graph::brute_force;
/// use campion_graph::two_sat::{Formula, Literal};
///
/// let x = Literal::positive(0);
/// assert!(brute_force::is_satisfiable(&Formula::new(1, vec![[x, x]])?)?);
/// assert!(!brute_force::is_satisfiable(&Formula::new(1, vec![[x, x], [!x, !x]])?)?);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyVariables`] without searching if there are more than
/// [`MAX_SATISFIABILITY_VARIABLES`] variables.
pub fn is_satisfiable(formula: &Formula) -> Result<bool, BruteForceError> {
    let variables = formula.variable_count();
    if variables > MAX_SATISFIABILITY_VARIABLES {
        return Err(BruteForceError::TooManyVariables { variables });
    }
    // Bit `v` of `values` is the value of variable `v`.
    let is_true = |values: u32, literal: Literal| (values >> literal.variable() & 1 == 1) != literal.is_negative();
    Ok((0..1_u32 << variables).any(|values| {
        formula
            .clauses()
            .iter()
            .all(|&[first, second]| is_true(values, first) || is_true(values, second))
    }))
}
