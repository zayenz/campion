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

/// Explains why `system` has no rational solution, as
/// [`EliminationWorkspace::explain`] does, with the multipliers owned.
pub fn explain(system: &System) -> Result<Option<Vec<(usize, i64)>>, CertificateOverflow> {
    let mut workspace = EliminationWorkspace::new();
    Ok(workspace.explain(system)?.map(<[_]>::to_vec))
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
    /// no rational solution. [`EliminationWorkspace::explain`] returns the
    /// multipliers of such a combination.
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

/// An entry of the multipliers, or of the rows eliminated beside them, would
/// leave `i128`, or a multiplier would not fit in `i64`. A
/// [`NoRationalSolution`](Elimination::NoRationalSolution) from
/// [`eliminate`] still stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CertificateOverflow;

impl fmt::Display for CertificateOverflow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("the multipliers explaining the inconsistency overflow")
    }
}

impl Error for CertificateOverflow {}

/// The buffers of [`eliminate`] and [`explain`] and their last result, reused
/// between calls.
///
/// Once it has eliminated a system, eliminating one with no more rows, no more
/// terms and no more distinct columns allocates nothing. Once it has explained
/// a system, explaining one with no more rows, terms or distinct columns
/// allocates nothing either. Its result, reduced rows or multipliers, borrows
/// the workspace until the next call.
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
    /// The number of entries after the right-hand side in every working row:
    /// one multiplier per input row while explaining, none while eliminating.
    multiplier_count: usize,
    /// One working row per input row: its coefficient at each of `columns`,
    /// then its right-hand side, then its multiplier of each input row. With
    /// multipliers `λ`, a working row `[a | b]` equals `λᵀ[A | b]` exactly:
    /// every operation acts on the whole row, and dividing a row by the gcd of
    /// all its entries keeps its multipliers integers.
    matrix: Vec<i128>,
    /// The nonzero entries of the current pivot row, from its pivot on, as
    /// `(position, value)`.
    pivot: Vec<(usize, i128)>,
    /// The reduced rows of the last elimination.
    reduced: System,
    /// The multipliers of the last explanation, as `(input row, multiplier)`.
    multipliers: Vec<(usize, i64)>,
}

/// Whether the working rows track their multipliers of the input rows.
#[derive(Debug, Clone, Copy)]
enum Multipliers {
    Untracked,
    Tracked,
}

impl EliminationWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Eliminates `system`, as [`eliminate`] does.
    pub fn eliminate(&mut self, system: &System) -> Result<Elimination<&System>, Overflow> {
        self.load(system, Multipliers::Untracked)?;
        let pivots = self.reduce()?;
        if self.contradicting_row(pivots).is_some() {
            return Ok(Elimination::NoRationalSolution);
        }
        if !self.divide_by_coefficient_gcds(pivots) {
            return Ok(Elimination::NoIntegerSolution);
        }
        self.write_reduced(pivots)?;
        Ok(Elimination::Reduced(&self.reduced))
    }

    /// Explains why `system` has no rational solution: returns integer
    /// multipliers `λ` of the input rows with `λᵀA = 0` and `λᵀb ≠ 0`, or
    /// `None` if the system has a rational solution.
    ///
    /// The multipliers are `(input row, multiplier)` pairs with strictly
    /// increasing rows and nonzero multipliers. They combine the rows into
    /// `0 = c` for some `c ≠ 0`, not necessarily one: the single row `0 = 2`
    /// has no integer multiplier that gives `0 = 1`. The rows they use need not
    /// be a minimal contradictory set. [`System::check_multipliers`] confirms
    /// them against the original rows.
    ///
    /// Elimination itself tracks no multipliers, so a consistent system never
    /// pays for them. This eliminates `system` again with one multiplier per
    /// input row beside every working row, so call it after [`eliminate`]
    /// reported [`NoRationalSolution`](Elimination::NoRationalSolution). The
    /// multipliers grow with the rows and can overflow where elimination did
    /// not; that gives [`CertificateOverflow`] and leaves the answer standing.
    ///
    /// ```
    /// use campion_linear::{Elimination, EliminationWorkspace, System};
    ///
    /// // x + y = 1 and x + y = 2 contradict each other.
    /// let mut system = System::new();
    /// system.add_row(&[(0, 1), (1, 1)], 1)?;
    /// system.add_row(&[(0, 1), (1, 1)], 2)?;
    ///
    /// let mut workspace = EliminationWorkspace::new();
    /// assert_eq!(workspace.eliminate(&system)?, Elimination::NoRationalSolution);
    /// let multipliers = workspace.explain(&system)?.expect("the rows contradict");
    /// assert_eq!(system.check_multipliers(multipliers), Ok(()));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn explain(&mut self, system: &System) -> Result<Option<&[(usize, i64)]>, CertificateOverflow> {
        self.load(system, Multipliers::Tracked)
            .map_err(|Overflow| CertificateOverflow)?;
        let pivots = self.reduce().map_err(|Overflow| CertificateOverflow)?;
        let Some(row) = self.contradicting_row(pivots) else {
            return Ok(None);
        };
        self.write_multipliers(row).map_err(|Overflow| CertificateOverflow)?;
        Ok(Some(&self.multipliers))
    }

    /// The length of a working row: one entry per column, the right-hand side
    /// and the multipliers.
    fn width(&self) -> usize {
        self.columns.len() + 1 + self.multiplier_count
    }

    /// The position of the right-hand side in a working row, after the
    /// coefficients.
    fn rhs_position(&self) -> usize {
        self.columns.len()
    }

    /// Fills `columns` and `matrix` from `system`, with an identity block of
    /// multipliers when they are tracked. Reserves room for the pivot, and for
    /// the reduced rows or the multipliers that the call writes, before any
    /// outcome can return early, so that a workspace warmed on a larger system
    /// allocates nothing. Fails if the matrix size does not fit in `usize`.
    fn load(&mut self, system: &System, tracking: Multipliers) -> Result<(), Overflow> {
        self.columns.clear();
        self.columns.extend(
            system
                .rows()
                .flat_map(|row| row.terms.iter().map(|&(column, _)| column)),
        );
        self.columns.sort_unstable();
        self.columns.dedup();
        self.multiplier_count = match tracking {
            Multipliers::Untracked => 0,
            Multipliers::Tracked => system.len(),
        };

        let width = self.width();
        let rhs_position = self.rhs_position();
        let size = system.len().checked_mul(width).ok_or(Overflow)?;
        self.matrix.clear();
        self.matrix.resize(size, 0);
        self.pivot.clear();
        self.pivot.reserve(width);
        match tracking {
            Multipliers::Untracked => {
                // There are at most as many reduced rows as input rows or
                // columns, each with at most every column, so the terms fit in
                // `size`. The bound never shrinks as the system grows, so a
                // warm workspace already has room.
                let bound = system.len().min(self.columns.len());
                self.reduced.clear();
                self.reduced.reserve(bound, bound * self.columns.len());
            }
            Multipliers::Tracked => {
                self.multipliers.clear();
                self.multipliers.reserve(system.len());
            }
        }
        for (index, (row, entries)) in system.rows().zip(self.matrix.chunks_exact_mut(width)).enumerate() {
            for &(column, coefficient) in row.terms {
                let position = self.columns.binary_search(&column).expect("every column was collected");
                entries[position] = i128::from(coefficient);
            }
            entries[rhs_position] = i128::from(row.rhs);
            if let Multipliers::Tracked = tracking {
                entries[rhs_position + 1 + index] = 1;
            }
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
        for column in 0..self.columns.len() {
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

    /// Returns the first working row after the pivot rows, all of whose
    /// coefficients are zero, that has a nonzero right-hand side.
    fn contradicting_row(&self, pivots: usize) -> Option<usize> {
        let rhs_position = self.rhs_position();
        self.matrix
            .chunks_exact(self.width())
            .enumerate()
            .skip(pivots)
            .find(|(_, entries)| entries[rhs_position] != 0)
            .map(|(row, _)| row)
    }

    /// Divides each pivot row by the gcd of its coefficients, or returns false
    /// if that gcd does not divide some row's right-hand side.
    fn divide_by_coefficient_gcds(&mut self, pivots: usize) -> bool {
        let width = self.width();
        let rhs_position = self.rhs_position();
        for entries in self.matrix.chunks_exact_mut(width).take(pivots) {
            let (coefficients, rhs) = entries.split_at(rhs_position);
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
        let rhs_position = self.rhs_position();
        for entries in self.matrix.chunks_exact(width).take(pivots) {
            for (&column, &value) in self.columns.iter().zip(entries) {
                if value != 0 {
                    self.reduced.push_term((column, to_i64(value)?));
                }
            }
            self.reduced.finish_row(to_i64(entries[rhs_position])?);
        }
        Ok(())
    }

    /// Writes the nonzero multipliers of the working row `row` into
    /// `multipliers`, which `load` emptied and reserved, by increasing input
    /// row.
    fn write_multipliers(&mut self, row: usize) -> Result<(), Overflow> {
        let width = self.width();
        let entries = &self.matrix[row * width..(row + 1) * width];
        for (input_row, &value) in entries[self.rhs_position() + 1..].iter().enumerate() {
            if value != 0 {
                self.multipliers.push((input_row, to_i64(value)?));
            }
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
