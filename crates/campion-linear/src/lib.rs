//! Exact integer linear algebra. So far this is fraction-free Gauss-Jordan
//! elimination of a sparse system `A x = b` into reduced row echelon form.
//!
//! [`eliminate`] takes a [`System`] of rows `Σ coefficient · x[column] = rhs`
//! and returns its reduced rows, or reports that it has no rational or no
//! integer solution. [`EliminationWorkspace`] does the same for a caller that
//! eliminates many systems, reusing its buffers.
//!
//! ```
//! use campion_linear::{Elimination, System, eliminate};
//!
//! // Columns 0, 1 and 2 are x, y and z: y − x = 4 and 2z − x − y = 0.
//! let mut system = System::new();
//! system.add_row(&[(0, -1), (1, 1)], 4)?;
//! system.add_row(&[(0, -1), (1, -1), (2, 2)], 0)?;
//! let Elimination::Reduced(reduced) = eliminate(&system)? else { panic!("solvable") };
//! // x − z = −2 and y − z = 2, with z free.
//! assert_eq!(reduced.row(0).terms, [(0, 1), (2, -1)]);
//! assert_eq!(reduced.row(0).rhs, -2);
//! assert_eq!(reduced.row(1).terms, [(1, 1), (2, -1)]);
//! assert_eq!(reduced.row(1).rhs, 2);
//!
//! // With x + z = 8 every column is determined, and each row fixes one.
//! system.add_row(&[(0, 1), (2, 1)], 8)?;
//! let Elimination::Reduced(reduced) = eliminate(&system)? else { panic!("solvable") };
//! let fixings: Vec<_> = reduced.rows().map(|row| row.fixing()).collect();
//! assert_eq!(fixings, [Some((0, 3)), Some((1, 7)), Some((2, 5))]);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Reduced rows
//!
//! Elimination takes a pivot in each column in increasing column order where
//! the rows allow one; the other columns are free. Each reduced row
//!
//! - has its pivot as its first term, with a positive coefficient, and no
//!   other reduced row mentions that pivot;
//! - has only free columns, greater than its pivot, as its other terms;
//! - has coefficients whose greatest common divisor is one.
//!
//! The rows are ordered by pivot and are linear combinations of the input rows,
//! so they hold in every solution, and they have the same rational solutions as
//! the input. A row with one term reads `x[column] = rhs` and fixes that column
//! ([`Row::fixing`]); exactly the columns whose value every rational solution
//! shares have such a row. Rows that reduce to `0 = 0` are dropped.
//!
//! The rows are the reduced row echelon form over the rationals, each scaled to
//! the smallest integer row with a positive pivot. That form is unique, so the
//! result depends only on the rows' solutions, not on their order or on how
//! they are combined. Only whether an intermediate entry overflows depends on
//! the order. A caller chooses which columns become pivots by how it numbers
//! them: lower columns are preferred.
//!
//! # Outcomes
//!
//! - [`Elimination::Reduced`]: the reduced rows.
//! - [`Elimination::NoRationalSolution`]: a combination of the rows reads
//!   `0 = c` with `c ≠ 0`.
//! - [`Elimination::NoIntegerSolution`]: the system has rational solutions,
//!   but the coefficients of some reduced row have a common divisor that does
//!   not divide its right-hand side.
//!
//! A system with no rational solution is reported as such even when a row also
//! fails the divisibility test.
//!
//! Elimination is not complete over the integers. `Reduced` does not mean that
//! an integer solution exists: `2x + z = 0` and `2y + z = 1` reduce to
//! themselves, yet the first needs `z` even and the second `z` odd. Only a
//! Hermite or Smith normal form finds such congruences.
//!
//! # Explaining a rational inconsistency
//!
//! Ordinary elimination tracks nothing beyond its rows. After it reports
//! [`Elimination::NoRationalSolution`], a caller that needs to explain or
//! verify the contradiction asks [`EliminationWorkspace::explain`] (or
//! [`explain`]), which eliminates the system again and keeps each working
//! row's integer multipliers of the input rows. It returns sparse multipliers
//! `λ` with `λᵀA = 0` and `λᵀb ≠ 0`. They need not give `λᵀb = 1`, since the
//! single row `0 = 2` has no integer multiplier that does, and the rows they
//! use need not be a minimal contradictory set. [`System::check_multipliers`]
//! confirms them against the original rows, independently of the elimination.
//!
//! Multipliers that overflow give [`CertificateOverflow`], not [`Overflow`]:
//! the system still has no rational solution. A
//! [`Elimination::NoIntegerSolution`] carries no certificate, because the
//! divisibility test behind it is incomplete over the integers.
//!
//! # Arithmetic and size
//!
//! Inputs and reduced rows are `i64`; elimination works in `i128`. Every
//! operation is checked: an entry that would leave `i128`, or a reduced row
//! that does not fit in `i64`, gives [`Overflow`] rather than a wrapped or
//! saturated value. An overflow says nothing about the system, so a caller
//! that cannot afford one skips the system.
//!
//! Elimination keeps one dense working row of every column per input row and
//! takes time cubic in the system's size, so the caller bounds the size. It
//! compacts the columns first: their values do not affect the cost.
//!
//! Explaining widens every working row by one entry per input row: the square
//! of the row count in more `i128` entries, about 6.65 MiB for 660 rows. Each
//! working row is then a positive multiple of elimination's, often a larger
//! one because it also clears the denominators of its multipliers, so
//! explaining can overflow where elimination did not.

mod check;
mod elimination;
mod system;

pub use check::Violation;
pub use elimination::{CertificateOverflow, Elimination, EliminationWorkspace, Overflow, eliminate, explain};
pub use system::{Row, RowError, System};
