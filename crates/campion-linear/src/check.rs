use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

use crate::System;

impl System {
    /// Confirms that `multipliers`, `(row, multiplier)` pairs, combine the rows
    /// into `0 = c` with `c ≠ 0`, which proves that the system has no rational
    /// solution. The pairs may come in any order and name a row more than once.
    ///
    /// The check uses only the rows, in checked `i128` arithmetic. It refuses
    /// with [`Violation::Range`] multipliers whose sums leave `i128`, even if
    /// they would combine into `0 = c`.
    pub fn check_multipliers(&self, multipliers: &[(usize, i64)]) -> Result<(), Violation> {
        // The product of two `i64` values fits in `i128`; only the sums can
        // overflow.
        let mut coefficients: BTreeMap<usize, i128> = BTreeMap::new();
        let mut rhs: i128 = 0;
        for &(row, multiplier) in multipliers {
            if row >= self.len() {
                return Err(Violation::UnknownRow { row });
            }
            let row = self.row(row);
            let multiplier = i128::from(multiplier);
            for &(column, coefficient) in row.terms {
                let sum = coefficients.entry(column).or_insert(0);
                *sum = sum
                    .checked_add(multiplier * i128::from(coefficient))
                    .ok_or(Violation::Range)?;
            }
            rhs = rhs
                .checked_add(multiplier * i128::from(row.rhs))
                .ok_or(Violation::Range)?;
        }
        if let Some((&column, _)) = coefficients.iter().find(|&(_, &sum)| sum != 0) {
            return Err(Violation::NonzeroCoefficient { column });
        }
        if rhs == 0 {
            return Err(Violation::ZeroRhs);
        }
        Ok(())
    }
}

/// Why [`System::check_multipliers`] refused multipliers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The system has no such row.
    UnknownRow { row: usize },
    /// The combined row keeps a nonzero coefficient in this column, the
    /// smallest such.
    NonzeroCoefficient { column: usize },
    /// The combined row reads `0 = 0`, which contradicts nothing.
    ZeroRhs,
    /// A sum of the combination leaves `i128`.
    Range,
}

impl fmt::Display for Violation {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRow { row } => write!(formatter, "the system has no row {row}"),
            Self::NonzeroCoefficient { column } => {
                write!(formatter, "the combined row keeps column {column}")
            }
            Self::ZeroRhs => formatter.write_str("the combined row reads 0 = 0"),
            Self::Range => formatter.write_str("the combined row leaves i128"),
        }
    }
}

impl Error for Violation {}
