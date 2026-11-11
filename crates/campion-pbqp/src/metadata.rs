use campion_core::Cost;

use crate::bitset::Bitset;
use crate::model::Matrix;

/// Facts about a matrix that the solver reads instead of scanning the costs.
///
/// The summaries that follow LLVM's `MatrixMetadata` ignore row 0 and column 0,
/// which are the spill options in register allocation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MatrixMetadata {
    /// For each row, the columns whose entry is ∞.
    pub(crate) row_infinities: Vec<Bitset>,
    /// For each column, the rows whose entry is ∞.
    pub(crate) col_infinities: Vec<Bitset>,
    /// Whether every entry is zero.
    pub(crate) is_zero: bool,
    /// Whether every entry has the same finite cost.
    pub(crate) is_constant: bool,
    pub(crate) has_infinity: bool,
    /// The most ∞ entries in one row, counting every row and column, which
    /// hard propagation compares with a live domain size.
    pub(crate) most_row_infinities: usize,
    /// The most ∞ entries in one column, counting every row and column.
    pub(crate) most_col_infinities: usize,
    /// Whether each row has at most one finite entry.
    pub(crate) is_row_functional: bool,
    /// Whether each column has at most one finite entry.
    pub(crate) is_col_functional: bool,
    /// The most ∞ entries in one row.
    pub(crate) worst_row: usize,
    /// The most ∞ entries in one column.
    pub(crate) worst_col: usize,
    /// The rows with an ∞ entry.
    pub(crate) unsafe_rows: Bitset,
    /// The columns with an ∞ entry.
    pub(crate) unsafe_cols: Bitset,
}

impl MatrixMetadata {
    /// Computes the metadata of `matrix`.
    ///
    /// A matrix with no rows or no columns has no entries, so it has no ∞, is
    /// zero and constant, is functional both ways, and has no unsafe rows or
    /// columns.
    pub(crate) fn of<C: Cost>(matrix: &Matrix<C>) -> Self {
        let (rows, cols) = (matrix.rows(), matrix.cols());
        let mut row_infinities = vec![Bitset::new(cols); rows];
        let mut col_infinities = vec![Bitset::new(rows); cols];
        let costs = matrix.costs();
        for (row, (line, row_costs)) in row_infinities.iter_mut().zip(costs.chunks(cols.max(1))).enumerate() {
            for (col, cost) in row_costs.iter().enumerate() {
                if cost.is_infinite() {
                    line.insert(col);
                    col_infinities[col].insert(row);
                }
            }
        }

        let first = costs.first().copied().unwrap_or(C::ZERO);
        let is_constant = !first.is_infinite() && costs.iter().all(|&cost| cost == first);
        Self {
            is_zero: is_constant && first == C::ZERO,
            is_constant,
            has_infinity: costs.iter().any(|cost| cost.is_infinite()),
            most_row_infinities: most_infinities(&row_infinities),
            most_col_infinities: most_infinities(&col_infinities),
            is_row_functional: is_functional(&row_infinities),
            is_col_functional: is_functional(&col_infinities),
            worst_row: worst_spill_free_count(&row_infinities),
            worst_col: worst_spill_free_count(&col_infinities),
            unsafe_rows: spill_free_union(&col_infinities, rows),
            unsafe_cols: spill_free_union(&row_infinities, cols),
            row_infinities,
            col_infinities,
        }
    }
}

/// Returns whether each line, given by its ∞ entries, has at most one finite
/// entry.
fn is_functional(infinities: &[Bitset]) -> bool {
    infinities.iter().all(|line| line.len() - line.count() <= 1)
}

/// Returns the most ∞ entries in one line.
fn most_infinities(infinities: &[Bitset]) -> usize {
    infinities.iter().map(Bitset::count).max().unwrap_or(0)
}

/// Returns the most ∞ entries in one line, leaving out line 0 and position 0.
fn worst_spill_free_count(infinities: &[Bitset]) -> usize {
    let counts = infinities.iter().skip(1);
    let counts = counts.map(|line| line.count() - usize::from(line.len() > 0 && line.contains(0)));
    counts.max().unwrap_or(0)
}

/// Returns the positions, other than 0, with an ∞ entry in some line other
/// than line 0. Each line has `len` positions.
fn spill_free_union(infinities: &[Bitset], len: usize) -> Bitset {
    let mut union = Bitset::new(len);
    for line in infinities.iter().skip(1) {
        union.union_with(line);
    }
    if len > 0 {
        union.remove(0);
    }
    union
}

#[cfg(test)]
mod tests {
    use super::*;

    const INF: i64 = i64::MAX;

    fn metadata(rows: usize, cols: usize, costs: Vec<i64>) -> MatrixMetadata {
        MatrixMetadata::of(&Matrix::new(rows, cols, costs))
    }

    fn bits(len: usize, indices: &[usize]) -> Bitset {
        let mut set = Bitset::new(len);
        for &index in indices {
            set.insert(index);
        }
        set
    }

    #[test]
    fn masks_a_non_square_matrix_both_ways() {
        let metadata = metadata(2, 3, vec![0, INF, 1, 2, 3, INF]);

        assert_eq!(metadata.row_infinities, [bits(3, &[1]), bits(3, &[2])]);
        assert_eq!(metadata.col_infinities, [bits(2, &[]), bits(2, &[0]), bits(2, &[1])]);
        assert!(metadata.has_infinity);
        assert!(!metadata.is_zero && !metadata.is_constant);
        assert!(!metadata.is_row_functional && !metadata.is_col_functional);
        assert_eq!((metadata.worst_row, metadata.worst_col), (1, 1));
        assert_eq!((metadata.most_row_infinities, metadata.most_col_infinities), (1, 1));
        assert_eq!(metadata.unsafe_rows, bits(2, &[1]));
        assert_eq!(metadata.unsafe_cols, bits(3, &[2]));
    }

    #[test]
    fn masks_more_than_64_columns() {
        let mut costs = vec![0; 2 * 70];
        costs[70 + 65] = INF;
        costs[70 + 69] = INF;
        let metadata = metadata(2, 70, costs);

        assert_eq!(metadata.row_infinities[1], bits(70, &[65, 69]));
        assert_eq!(metadata.col_infinities[65], bits(2, &[1]));
        assert_eq!((metadata.worst_row, metadata.worst_col), (2, 1));
        assert_eq!(metadata.unsafe_rows, bits(2, &[1]));
        assert_eq!(metadata.unsafe_cols, bits(70, &[65, 69]));
    }

    #[test]
    fn an_all_infinite_row_is_the_worst_row() {
        let metadata = metadata(3, 3, vec![0, 0, 0, INF, INF, INF, 0, 0, INF]);

        assert_eq!(metadata.row_infinities[1], bits(3, &[0, 1, 2]));
        assert_eq!((metadata.worst_row, metadata.worst_col), (2, 2));
        assert_eq!(metadata.unsafe_rows, bits(3, &[1, 2]));
        assert_eq!(metadata.unsafe_cols, bits(3, &[1, 2]));
        assert!(!metadata.is_row_functional && !metadata.is_col_functional);
    }

    #[test]
    fn a_row_functional_matrix_need_not_be_column_functional() {
        let matrix = Matrix::new(3, 2, vec![0, INF, 5, INF, INF, INF]);
        let metadata = MatrixMetadata::of(&matrix);
        let transposed = MatrixMetadata::of(&matrix.transposed());

        assert!(metadata.is_row_functional && !metadata.is_col_functional);
        assert!(!transposed.is_row_functional && transposed.is_col_functional);
    }

    #[test]
    fn infinities_in_the_spill_row_and_column_are_not_counted() {
        let metadata = metadata(3, 3, vec![INF, INF, INF, INF, 0, 0, INF, 0, 0]);

        assert!(metadata.has_infinity);
        assert_eq!(metadata.row_infinities[0], bits(3, &[0, 1, 2]));
        assert_eq!((metadata.worst_row, metadata.worst_col), (0, 0));
        assert_eq!(metadata.unsafe_rows, bits(3, &[]));
        assert_eq!(metadata.unsafe_cols, bits(3, &[]));
    }

    #[test]
    fn the_most_infinities_count_the_spill_row_and_column() {
        let metadata = metadata(2, 3, vec![INF, INF, INF, INF, 0, 0]);

        assert_eq!((metadata.worst_row, metadata.worst_col), (0, 0));
        assert_eq!((metadata.most_row_infinities, metadata.most_col_infinities), (3, 2));
    }

    #[test]
    fn tells_zero_constant_and_infinite_matrices_apart() {
        let zero = metadata(2, 3, vec![0; 6]);
        assert!(zero.is_zero && zero.is_constant && !zero.has_infinity);

        let constant = metadata(2, 3, vec![5; 6]);
        assert!(!constant.is_zero && constant.is_constant && !constant.has_infinity);

        let forbidden = metadata(2, 2, vec![INF; 4]);
        assert!(!forbidden.is_zero && !forbidden.is_constant && forbidden.has_infinity);
        assert!(forbidden.is_row_functional && forbidden.is_col_functional);
    }

    #[test]
    fn an_empty_matrix_is_zero_and_functional_without_infinities() {
        for (rows, cols) in [(0, 2), (2, 0), (0, 0)] {
            let metadata = metadata(rows, cols, vec![]);

            assert_eq!(metadata.row_infinities, vec![bits(cols, &[]); rows]);
            assert_eq!(metadata.col_infinities, vec![bits(rows, &[]); cols]);
            assert!(metadata.is_zero && metadata.is_constant && !metadata.has_infinity);
            assert!(metadata.is_row_functional && metadata.is_col_functional);
            assert_eq!((metadata.worst_row, metadata.worst_col), (0, 0));
            assert_eq!((metadata.most_row_infinities, metadata.most_col_infinities), (0, 0));
            assert_eq!(metadata.unsafe_rows, bits(rows, &[]));
            assert_eq!(metadata.unsafe_cols, bits(cols, &[]));
        }
    }
}
