//! Agreement between two labellings of the same items: the adjusted Rand index and
//! normalised mutual information.
//!
//! A labelling is a slice that gives each item a label, an arbitrary `usize` that need
//! not be contiguous, so a clustering's labels, a graph partition's block ids or
//! ground-truth classes all compare directly. Both measures are symmetric and depend only
//! on the partition into groups of equal label, so renumbering the labels on either side
//! changes neither value:
//!
//! ```
//! use campion_clustering::agreement::{adjusted_rand_index, normalised_mutual_information};
//!
//! let truth = [0, 0, 0, 1, 1, 1];
//! let found = [7, 7, 3, 3, 3, 3];
//! let ari = adjusted_rand_index(&truth, &found)?;
//! assert_eq!((ari.numerator(), ari.denominator()), (12, 37));
//! assert!((ari.to_f64() - 12.0 / 37.0).abs() < 1e-15);
//!
//! let renumbered = [0, 0, 1, 1, 1, 1];
//! assert_eq!(adjusted_rand_index(&truth, &renumbered)?, ari);
//! assert_eq!(
//!     normalised_mutual_information(&truth, &renumbered)?,
//!     normalised_mutual_information(&truth, &found)?,
//! );
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Definitions
//!
//! Both start from the contingency table of the two labellings, whose cell nᵢⱼ counts
//! the items with the i-th label of the first labelling and the j-th of the second, with
//! row sums aᵢ, column sums bⱼ and n items in all.
//!
//! The adjusted Rand index (Hubert and Arabie, 1985) is the Rand index corrected for
//! chance. With I = Σ C(nᵢⱼ, 2), A = Σ C(aᵢ, 2), B = Σ C(bⱼ, 2) and T = C(n, 2),
//!
//! ARI = (I − A·B/T) / ((A + B)/2 − A·B/T),
//!
//! which [`adjusted_rand_index`] returns as an exact [`Ratio`] from `i128` sums; its
//! [`Ratio::to_f64`] is the `f64` value. It is at most 1 and can be negative.
//!
//! Normalised mutual information divides the mutual information
//! I(U, V) = Σ (nᵢⱼ/n) ln(n·nᵢⱼ / (aᵢ·bⱼ)) by the arithmetic mean of the entropies
//! H(U) = Σ (aᵢ/n) ln(n/aᵢ) and H(V) = Σ (bⱼ/n) ln(n/bⱼ), as scikit-learn's
//! `normalized_mutual_info_score` does by default. [`normalised_mutual_information`]
//! returns it in `f64`, clamped to [0, 1] against rounding. Each term comes from exact
//! integer counts, and the sums run over labels in the order of their first appearance in
//! each labelling, which renumbering does not change, so a renumbered labelling gives the
//! same bits.
//!
//! # Degenerate cases
//!
//! - Labellings that are identical up to renumbering score 1 on both measures. This
//!   includes two empty labellings, two that put every item in one cluster and two that
//!   put every item in a cluster of its own, where the formulas above divide 0 by 0.
//! - A single cluster on one side only scores 0 on both measures: it carries no
//!   information about the other side.
//!
//! Labellings of different lengths are an [`AgreementError::LengthMismatch`].

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub use campion_graph::Ratio;

/// Returns the adjusted Rand index of two labellings of the same items, exactly.
///
/// # Errors
///
/// [`AgreementError::LengthMismatch`] if the labellings differ in length, and
/// [`AgreementError::TooLarge`] if the pair counts overflow `i128`, which needs more than
/// about three billion items.
pub fn adjusted_rand_index(first: &[usize], second: &[usize]) -> Result<Ratio, AgreementError> {
    let table = Contingency::new(first, second)?;
    let too_large = AgreementError::TooLarge { items: table.items };
    let agreeing = pair_count(table.cells.iter().map(|cell| cell.count)).ok_or(too_large)?;
    let first_pairs = pair_count(table.row_sums.iter().copied()).ok_or(too_large)?;
    let second_pairs = pair_count(table.column_sums.iter().copied()).ok_or(too_large)?;
    let all_pairs = pair_count([table.items]).ok_or(too_large)?;

    // ARI scaled by 2T on both sides: 2(T·I − A·B) / (T(A + B) − 2AB).
    let chance = first_pairs.checked_mul(second_pairs).ok_or(too_large)?;
    let numerator = all_pairs
        .checked_mul(agreeing)
        .and_then(|scaled| scaled.checked_sub(chance))
        .and_then(|difference| difference.checked_mul(2))
        .ok_or(too_large)?;
    let denominator = first_pairs
        .checked_add(second_pairs)
        .and_then(|sum| sum.checked_mul(all_pairs))
        .and_then(|scaled| scaled.checked_sub(chance.checked_mul(2)?))
        .ok_or(too_large)?;
    // T(A + B) − 2AB = A(T − B) + B(T − A) is zero only when A = B = 0 or A = B = T, that
    // is when both sides are all singletons or both a single cluster: identical.
    if denominator == 0 {
        return Ok(Ratio::from_integer(1));
    }
    Ratio::new(numerator, denominator).ok_or(too_large)
}

/// Returns the normalised mutual information of two labellings of the same items, with
/// the arithmetic mean of their entropies as the normaliser.
///
/// # Errors
///
/// [`AgreementError::LengthMismatch`] if the labellings differ in length.
pub fn normalised_mutual_information(first: &[usize], second: &[usize]) -> Result<f64, AgreementError> {
    let table = Contingency::new(first, second)?;
    if table.is_bijection() {
        return Ok(1.0);
    }
    if table.row_sums.len() == 1 || table.column_sums.len() == 1 {
        return Ok(0.0);
    }
    let items = table.items as f64;
    let mutual_information: f64 = table
        .cells
        .iter()
        .map(|cell| {
            let joint = table.items as u128 * cell.count as u128;
            let independent = table.row_sums[cell.row] as u128 * table.column_sums[cell.column] as u128;
            cell.count as f64 / items * (joint as f64 / independent as f64).ln()
        })
        .sum();
    let mean_entropy = (entropy(&table.row_sums, table.items) + entropy(&table.column_sums, table.items)) / 2.0;
    Ok((mutual_information / mean_entropy).clamp(0.0, 1.0))
}

/// The reason two labellings could not be compared.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgreementError {
    /// The first labelling has `first` items and the second `second`.
    LengthMismatch { first: usize, second: usize },
    /// The pair counts of `items` items overflow `i128`.
    TooLarge { items: usize },
}

impl Display for AgreementError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::LengthMismatch { first, second } => write!(
                formatter,
                "the first labelling has {first} items and the second {second}"
            ),
            Self::TooLarge { items } => write!(formatter, "the pair counts of {items} items overflow"),
        }
    }
}

impl Error for AgreementError {}

/// The contingency table of two labellings, with rows for the first labelling's labels
/// and columns for the second's, each numbered in the order of first appearance.
struct Contingency {
    items: usize,
    /// The non-zero cells, ordered by row and then column.
    cells: Vec<Cell>,
    row_sums: Vec<usize>,
    column_sums: Vec<usize>,
}

struct Cell {
    row: usize,
    column: usize,
    count: usize,
}

impl Contingency {
    fn new(first: &[usize], second: &[usize]) -> Result<Self, AgreementError> {
        if first.len() != second.len() {
            return Err(AgreementError::LengthMismatch {
                first: first.len(),
                second: second.len(),
            });
        }
        let (rows, row_sums) = renumber(first);
        let (columns, column_sums) = renumber(second);
        let mut counts: HashMap<(usize, usize), usize> = HashMap::new();
        for (&row, &column) in rows.iter().zip(&columns) {
            *counts.entry((row, column)).or_default() += 1;
        }
        let mut cells: Vec<Cell> = counts
            .into_iter()
            .map(|((row, column), count)| Cell { row, column, count })
            .collect();
        cells.sort_unstable_by_key(|cell| (cell.row, cell.column));
        Ok(Self {
            items: first.len(),
            cells,
            row_sums,
            column_sums,
        })
    }

    /// Returns whether each label on one side meets exactly one label on the other, so
    /// that the labellings are identical up to renumbering.
    fn is_bijection(&self) -> bool {
        // Every row and every column holds at least one cell, so equal counts leave
        // exactly one cell in each.
        self.cells.len() == self.row_sums.len() && self.cells.len() == self.column_sums.len()
    }
}

/// Returns each item's label renumbered from 0 in the order of first appearance, and
/// the number of items with each renumbered label.
fn renumber(labels: &[usize]) -> (Vec<usize>, Vec<usize>) {
    let mut numbers: HashMap<usize, usize> = HashMap::new();
    let mut sizes = Vec::new();
    let renumbered = labels
        .iter()
        .map(|&label| {
            let number = *numbers.entry(label).or_insert_with(|| {
                sizes.push(0);
                sizes.len() - 1
            });
            sizes[number] += 1;
            number
        })
        .collect();
    (renumbered, sizes)
}

/// Returns Σ C(count, 2), or `None` on overflow.
fn pair_count(counts: impl IntoIterator<Item = usize>) -> Option<i128> {
    counts.into_iter().try_fold(0_i128, |sum, count| {
        let count = i128::try_from(count).ok()?;
        sum.checked_add(count.checked_mul(count - 1)? / 2)
    })
}

/// Returns Σ (size/n) ln(n/size) over the group sizes, in their order.
fn entropy(sizes: &[usize], items: usize) -> f64 {
    sizes
        .iter()
        .map(|&size| size as f64 / items as f64 * (items as f64 / size as f64).ln())
        .sum()
}
