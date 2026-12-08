use std::error::Error;
use std::fmt;

/// A system of linear equations over the integers, each row
/// `Σ coefficient · x[column] = rhs`, stored sparsely.
///
/// A row's terms are `(column, coefficient)` pairs with strictly increasing
/// columns and nonzero coefficients. Columns are any `usize` values: they need
/// not be numbered from zero or without gaps. A row with no terms reads
/// `0 = rhs`.
///
/// The same type holds the input of [`eliminate`](crate::eliminate) and its
/// reduced rows. [`clear`](Self::clear) keeps the buffers, so a caller can fill
/// one system again and again without allocating.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct System {
    /// The terms of every row, row after row.
    terms: Vec<(usize, i64)>,
    /// The end of each row's terms in `terms`.
    ends: Vec<usize>,
    /// Each row's right-hand side.
    rhs: Vec<i64>,
}

/// One row of a [`System`]: `Σ coefficient · x[column] = rhs` over its terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Row<'a> {
    /// The `(column, coefficient)` pairs, with strictly increasing columns and
    /// nonzero coefficients.
    pub terms: &'a [(usize, i64)],
    /// The right-hand side.
    pub rhs: i64,
}

/// Why [`System::add_row`] refused a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RowError {
    /// The columns are not strictly increasing, which includes a column given
    /// twice.
    UnsortedColumns,
    /// A coefficient is zero.
    ZeroCoefficient,
}

impl System {
    /// Creates a system with no rows.
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds the row `Σ coefficient · x[column] = rhs` over `terms`, or refuses
    /// it and leaves the system unchanged.
    pub fn add_row(&mut self, terms: &[(usize, i64)], rhs: i64) -> Result<(), RowError> {
        if !terms.windows(2).all(|pair| pair[0].0 < pair[1].0) {
            return Err(RowError::UnsortedColumns);
        }
        if terms.iter().any(|&(_, coefficient)| coefficient == 0) {
            return Err(RowError::ZeroCoefficient);
        }
        self.terms.extend_from_slice(terms);
        self.finish_row(rhs);
        Ok(())
    }

    /// Removes every row and keeps the buffers.
    pub fn clear(&mut self) {
        self.terms.clear();
        self.ends.clear();
        self.rhs.clear();
    }

    /// Returns the number of rows.
    pub fn len(&self) -> usize {
        self.rhs.len()
    }

    /// Returns whether the system has no rows.
    pub fn is_empty(&self) -> bool {
        self.rhs.is_empty()
    }

    /// Returns the row at `index`, counting from zero in the order the rows
    /// were added. Panics if there is no such row.
    pub fn row(&self, index: usize) -> Row<'_> {
        let start = index.checked_sub(1).map_or(0, |previous| self.ends[previous]);
        Row {
            terms: &self.terms[start..self.ends[index]],
            rhs: self.rhs[index],
        }
    }

    /// Returns the rows in order.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = Row<'_>> + '_ {
        (0..self.len()).map(|index| self.row(index))
    }

    /// Reserves room for `rows` more rows with `terms` more terms in all.
    pub(crate) fn reserve(&mut self, rows: usize, terms: usize) {
        self.terms.reserve(terms);
        self.ends.reserve(rows);
        self.rhs.reserve(rows);
    }

    /// Appends a term to the row being built, whose column must be greater
    /// than its last one and whose coefficient must not be zero.
    pub(crate) fn push_term(&mut self, term: (usize, i64)) {
        self.terms.push(term);
    }

    /// Ends the row being built, with right-hand side `rhs`.
    pub(crate) fn finish_row(&mut self, rhs: i64) {
        self.ends.push(self.terms.len());
        self.rhs.push(rhs);
    }
}

impl Row<'_> {
    /// Returns the column this row fixes and its value: `Some((column, rhs))`
    /// exactly when the row reads `x[column] = rhs`.
    ///
    /// In a reduced system every row with one term has this form, and fixes a
    /// column whose value every solution shares.
    pub fn fixing(&self) -> Option<(usize, i64)> {
        match self.terms {
            &[(column, 1)] => Some((column, self.rhs)),
            _ => None,
        }
    }
}

impl fmt::Display for RowError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::UnsortedColumns => "the row's columns are not strictly increasing",
            Self::ZeroCoefficient => "the row has a zero coefficient",
        })
    }
}

impl Error for RowError {}
