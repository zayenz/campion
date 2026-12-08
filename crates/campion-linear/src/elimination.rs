use std::error::Error;
use std::fmt;

use crate::System;

/// Eliminates `system` into reduced row echelon form, as [the crate](crate)
/// describes, or reports that it has no rational or no integer solution.
pub fn eliminate(system: &System) -> Result<Elimination, Overflow> {
    let mut workspace = EliminationWorkspace::new();
    Ok(match workspace.eliminate(system)? {
        Elimination::Reduced(reduced) => Elimination::Reduced(reduced.clone()),
        Elimination::NoRationalSolution => Elimination::NoRationalSolution,
        Elimination::NoIntegerSolution => Elimination::NoIntegerSolution,
    })
}

/// The outcome of an elimination: the reduced rows, owned from [`eliminate`]
/// and borrowed from [`EliminationWorkspace::eliminate`], or why there are
/// none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Elimination<R = System> {
    /// The reduced rows, of the shape [the crate](crate#reduced-rows)
    /// describes. They have the same rational solutions as the input.
    Reduced(R),
    /// A combination of the rows reads `0 = c` with `c ≠ 0`, so the system has
    /// no rational solution.
    NoRationalSolution,
    /// The system has rational solutions, but a reduced row's coefficients
    /// have a common divisor that does not divide its right-hand side, so it
    /// has no integer solution.
    NoIntegerSolution,
}

/// An entry of an elimination would leave `i128`, or a reduced row would not
/// fit in `i64`. Nothing is known about the system.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Overflow;

impl fmt::Display for Overflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("eliminating the system overflows")
    }
}

impl Error for Overflow {}

/// The buffers of [`eliminate`] and its last reduced rows, reused between
/// calls.
///
/// Once it has eliminated a system, eliminating one with no more rows, no more
/// terms and no more distinct columns allocates nothing. Its result borrows the
/// workspace until the next call.
///
/// ```
/// use campion_linear::{Elimination, EliminationWorkspace, System};
///
/// let mut workspace = EliminationWorkspace::new();
/// let mut system = System::new();
///
/// // 2x + 4y = 6 reduces to x + 2y = 3.
/// system.add_row(&[(0, 2), (1, 4)], 6)?;
/// let Elimination::Reduced(reduced) = workspace.eliminate(&system)? else { panic!("solvable") };
/// assert_eq!(reduced.row(0).terms, [(0, 1), (1, 2)]);
///
/// // The same buffers hold the next system: 2x + 4y = 3 has no integer solution.
/// system.clear();
/// system.add_row(&[(0, 2), (1, 4)], 3)?;
/// assert_eq!(workspace.eliminate(&system)?, Elimination::NoIntegerSolution);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Default)]
pub struct EliminationWorkspace {
    /// The distinct columns of the system, increasing. A column's index here is
    /// its position in a working row.
    columns: Vec<usize>,
    /// One working row per input row: its coefficient at each of `columns`,
    /// then its right-hand side.
    matrix: Vec<i128>,
    /// The nonzero entries of the current pivot row, from its pivot on, as
    /// `(position, value)`.
    pivot: Vec<(usize, i128)>,
    /// The reduced rows of the last call.
    reduced: System,
}

impl EliminationWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Eliminates `system`, as [`eliminate`] does.
    pub fn eliminate(&mut self, system: &System) -> Result<Elimination<&System>, Overflow> {
        self.load(system)?;
        let pivots = self.reduce()?;
        if self.contradicts(pivots) {
            return Ok(Elimination::NoRationalSolution);
        }
        if !self.divide_by_coefficient_gcds(pivots) {
            return Ok(Elimination::NoIntegerSolution);
        }
        self.write_reduced(pivots)?;
        Ok(Elimination::Reduced(&self.reduced))
    }

    /// The length of a working row: one entry per column and the right-hand
    /// side.
    fn width(&self) -> usize {
        self.columns.len() + 1
    }

    /// Fills `columns` and `matrix` from `system`, and reserves room for the
    /// pivot and the reduced rows before any outcome can return early, so that
    /// a workspace warmed on a larger system allocates nothing. Fails if the
    /// matrix size does not fit in `usize`.
    fn load(&mut self, system: &System) -> Result<(), Overflow> {
        self.columns.clear();
        self.columns.extend(
            system
                .rows()
                .flat_map(|row| row.terms.iter().map(|&(column, _)| column)),
        );
        self.columns.sort_unstable();
        self.columns.dedup();

        let width = self.width();
        let size = system.len().checked_mul(width).ok_or(Overflow)?;
        self.matrix.clear();
        self.matrix.resize(size, 0);
        self.pivot.clear();
        self.pivot.reserve(width);
        // There are at most as many reduced rows as input rows or columns, each
        // with at most every column, so the terms fit in `size`. The bound never
        // shrinks as the system grows, so a warm workspace already has room.
        let bound = system.len().min(width - 1);
        self.reduced.clear();
        self.reduced.reserve(bound, bound * (width - 1));
        for (row, entries) in system.rows().zip(self.matrix.chunks_exact_mut(width)) {
            for &(column, coefficient) in row.terms {
                let position = self.columns.binary_search(&column).expect("every column was collected");
                entries[position] = i128::from(coefficient);
            }
            entries[width - 1] = i128::from(row.rhs);
        }
        Ok(())
    }

    /// Runs Gauss-Jordan elimination over `matrix`, taking pivots in column
    /// order, and returns the number of pivots. The pivot rows come first, in
    /// pivot order, each with a positive pivot that no other row mentions; the
    /// remaining rows have no nonzero coefficient.
    fn reduce(&mut self) -> Result<usize, Overflow> {
        let width = self.width();
        let rows = self.matrix.len() / width;
        let mut pivots = 0;
        for column in 0..width - 1 {
            let Some(found) = (pivots..rows).find(|&row| self.matrix[row * width + column] != 0) else {
                continue;
            };
            swap_rows(&mut self.matrix, width, pivots, found);
            let pivot_row = &mut self.matrix[pivots * width..(pivots + 1) * width];
            divide_by_gcd(pivot_row)?;
            if pivot_row[column] < 0 {
                negate(pivot_row)?;
            }
            // Every earlier column is zero in the pivot row: a pivot column was
            // cleared, and a free one was zero in every row not yet a pivot.
            self.pivot.clear();
            self.pivot.extend(
                (column..width)
                    .map(|position| (position, pivot_row[position]))
                    .filter(|&(_, value)| value != 0),
            );
            for (index, entries) in self.matrix.chunks_exact_mut(width).enumerate() {
                if index != pivots && entries[column] != 0 {
                    clear_pivot_column(entries, &self.pivot)?;
                }
            }
            pivots += 1;
        }
        Ok(pivots)
    }

    /// Returns whether a row after the pivot rows, all of whose coefficients
    /// are zero, has a nonzero right-hand side.
    fn contradicts(&self, pivots: usize) -> bool {
        let width = self.width();
        self.matrix
            .chunks_exact(width)
            .skip(pivots)
            .any(|entries| entries[width - 1] != 0)
    }

    /// Divides each pivot row by the gcd of its coefficients, or returns false
    /// if that gcd does not divide some row's right-hand side.
    fn divide_by_coefficient_gcds(&mut self, pivots: usize) -> bool {
        let width = self.width();
        for entries in self.matrix.chunks_exact_mut(width).take(pivots) {
            let (coefficients, rhs) = entries.split_at(width - 1);
            let divisor = i128::try_from(gcd_of(coefficients)).expect("the gcd is at most the positive pivot");
            if rhs[0] % divisor != 0 {
                return false;
            }
            entries.iter_mut().for_each(|entry| *entry /= divisor);
        }
        true
    }

    /// Writes the pivot rows into `reduced`, which `load` emptied and reserved,
    /// in the input's columns.
    fn write_reduced(&mut self, pivots: usize) -> Result<(), Overflow> {
        let width = self.width();
        for entries in self.matrix.chunks_exact(width).take(pivots) {
            for (&column, &value) in self.columns.iter().zip(entries) {
                if value != 0 {
                    self.reduced.push_term((column, to_i64(value)?));
                }
            }
            self.reduced.finish_row(to_i64(entries[width - 1])?);
        }
        Ok(())
    }
}

/// Subtracts a multiple of the pivot row from `entries`, scaled first by a
/// positive factor where needed, so that its entry in the pivot's column
/// becomes zero, and keeps its entries without a common divisor when it
/// scaled them.
fn clear_pivot_column(entries: &mut [i128], pivot: &[(usize, i128)]) -> Result<(), Overflow> {
    let (column, pivot_value) = pivot[0];
    let divisor = i128::try_from(gcd(pivot_value.unsigned_abs(), entries[column].unsigned_abs()))
        .expect("the gcd is at most the positive pivot");
    let (scale, multiple) = (pivot_value / divisor, entries[column] / divisor);
    if scale != 1 {
        for entry in entries.iter_mut() {
            *entry = entry.checked_mul(scale).ok_or(Overflow)?;
        }
    }
    for &(position, value) in pivot {
        let subtrahend = multiple.checked_mul(value).ok_or(Overflow)?;
        entries[position] = entries[position].checked_sub(subtrahend).ok_or(Overflow)?;
    }
    if scale != 1 {
        divide_by_gcd(entries)?;
    }
    Ok(())
}

/// Swaps the working rows `first` and `second`, where `first <= second`.
fn swap_rows(matrix: &mut [i128], width: usize, first: usize, second: usize) {
    if first == second {
        return;
    }
    let (head, tail) = matrix.split_at_mut(second * width);
    head[first * width..(first + 1) * width].swap_with_slice(&mut tail[..width]);
}

/// Divides `entries` by the gcd of them all, if any is nonzero.
fn divide_by_gcd(entries: &mut [i128]) -> Result<(), Overflow> {
    let divisor = i128::try_from(gcd_of(entries)).map_err(|_| Overflow)?;
    if divisor > 1 {
        entries.iter_mut().for_each(|entry| *entry /= divisor);
    }
    Ok(())
}

/// Negates every entry.
fn negate(entries: &mut [i128]) -> Result<(), Overflow> {
    for entry in entries {
        *entry = entry.checked_neg().ok_or(Overflow)?;
    }
    Ok(())
}

/// Returns the gcd of the magnitudes of `entries`, or zero if all are zero.
fn gcd_of(entries: &[i128]) -> u128 {
    entries
        .iter()
        .fold(0, |divisor, entry| gcd(divisor, entry.unsigned_abs()))
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

fn to_i64(value: i128) -> Result<i64, Overflow> {
    i64::try_from(value).map_err(|_| Overflow)
}
