//! The shortest augmenting path core, which sees only row and column indices and
//! finite choices. Rows are the smaller side.
//!
//! Each search starts from the next row and grows a shortest path tree over the
//! reduced costs until it reaches a free column. These invariants hold after every
//! completed search:
//!
//! 1. u_i + v_j ≤ c_ij on every choice of a matched row, with equality on matched
//!    pairs.
//! 2. v_j ≤ 0 for every column, and v_j = 0 on every free column. A column's
//!    potential changes only when it is scanned, and a scanned column other than
//!    the sink is matched.
//! 3. Free rows have u_i = 0.
//!
//! Negative costs need no shift. A search's first row has u_i = 0, so its distances
//! may be negative, but every later row is matched, so the reduced costs it adds are
//! not negative, and distances never fall below `lowest`.
//!
//! A search fails when nothing is left to reach. Every column that its rows can
//! reach has then been scanned, and each is matched to one of those rows, none of
//! them `start`. So the rows have one neighbour fewer than they have members, which
//! makes them a Hall violator.

use campion_core::Cost;

/// The rows, the columns and the finite costs between them.
pub(super) trait Choices<C> {
    fn row_count(&self) -> usize;

    fn column_count(&self) -> usize;

    /// Calls `visit` with the column and cost of each finite choice of `row`. A
    /// column may repeat, and the cheapest of its costs is the one that counts.
    fn for_each_choice(&self, row: usize, visit: impl FnMut(usize, C));
}

/// A matching of every row, and the potentials that prove it optimal.
pub(super) struct Duals<C> {
    pub row_potentials: Vec<C>,
    pub column_potentials: Vec<C>,
    pub column_of_row: Vec<u32>,
    pub row_of_column: Vec<Option<u32>>,
    pub scans: u64,
}

/// Matches every row at least cost. `choices` must be in the range that
/// [`confirm_range`](super::confirm_range) accepts, so that no value saturates.
///
/// Returns the duals, or the rows of the failed search in ascending order.
pub(super) fn solve<C: Cost>(choices: &impl Choices<C>) -> Result<Duals<C>, Vec<u32>> {
    let mut search = Search::new(choices.row_count(), choices.column_count());
    for start in 0..choices.row_count() {
        let Some(sink) = search.find_sink(choices, start) else {
            return Err(search.scanned_rows(start));
        };
        search.update_potentials(start);
        search.flip_path(sink);
        search.clear();
    }
    Ok(search.into_duals())
}

/// The matching and potentials so far, and the state of the current search.
struct Search<C> {
    row_potentials: Vec<C>,
    column_potentials: Vec<C>,
    column_of_row: Vec<Option<u32>>,
    row_of_column: Vec<Option<u32>>,
    /// Per column, its distance in this search, or infinity if it is untouched.
    distances: Vec<C>,
    /// Per column with a finite distance, the row that gave that distance.
    previous_row: Vec<u32>,
    is_scanned: Vec<bool>,
    /// The columns with a finite distance that are not yet scanned.
    reached: Vec<usize>,
    scanned_columns: Vec<usize>,
    /// The distance of the column scanned last.
    lowest: C,
    scans: u64,
}

impl<C: Cost> Search<C> {
    fn new(rows: usize, columns: usize) -> Self {
        Self {
            row_potentials: vec![C::ZERO; rows],
            column_potentials: vec![C::ZERO; columns],
            column_of_row: vec![None; rows],
            row_of_column: vec![None; columns],
            distances: vec![C::INFINITY; columns],
            previous_row: vec![0; columns],
            is_scanned: vec![false; columns],
            reached: Vec::new(),
            scanned_columns: Vec::new(),
            lowest: C::ZERO,
            scans: 0,
        }
    }

    /// Scans rows from `start` until the nearest unscanned column is free, and
    /// returns that column, or `None` if nothing is left to reach.
    fn find_sink(&mut self, choices: &impl Choices<C>, start: usize) -> Option<usize> {
        self.lowest = C::ZERO;
        let mut row = start;
        loop {
            self.scan_row(choices, row);
            let column = self.take_nearest()?;
            match self.row_of_column[column] {
                Some(matched) => row = matched as usize,
                None => return Some(column),
            }
        }
    }

    fn scan_row(&mut self, choices: &impl Choices<C>, row: usize) {
        self.scans += 1;
        let base = self.lowest.minus(self.row_potentials[row]);
        choices.for_each_choice(row, |column, cost| {
            if self.is_scanned[column] {
                return;
            }
            let distance = base.plus(cost).minus(self.column_potentials[column]);
            if distance < self.distances[column] {
                if self.distances[column].is_infinite() {
                    self.reached.push(column);
                }
                self.distances[column] = distance;
                self.previous_row[column] = row as u32;
            }
        });
    }

    /// Moves the nearest reached column to the scanned ones and returns it.
    fn take_nearest(&mut self) -> Option<usize> {
        let position = self.nearest_position()?;
        let column = self.reached.swap_remove(position);
        self.lowest = self.distances[column];
        self.is_scanned[column] = true;
        self.scanned_columns.push(column);
        Some(column)
    }

    /// Returns the position in `reached` of the column of lowest distance,
    /// preferring a free column on a tie, because that ends the search.
    fn nearest_position(&self) -> Option<usize> {
        let mut nearest = None;
        let mut lowest = C::INFINITY;
        for (position, &column) in self.reached.iter().enumerate() {
            let distance = self.distances[column];
            if distance < lowest || (distance == lowest && self.row_of_column[column].is_none()) {
                nearest = Some(position);
                lowest = distance;
            }
        }
        nearest
    }

    /// Moves the potentials so that the scanned rows and columns stay tight and the
    /// path to the sink becomes tight. The sink's change is zero, and it has no row.
    fn update_potentials(&mut self, start: usize) {
        self.row_potentials[start] = self.row_potentials[start].plus(self.lowest);
        for &column in &self.scanned_columns {
            let change = self.lowest.minus(self.distances[column]);
            self.column_potentials[column] = self.column_potentials[column].minus(change);
            if let Some(row) = self.row_of_column[column] {
                let row = row as usize;
                self.row_potentials[row] = self.row_potentials[row].plus(change);
            }
        }
    }

    /// Swaps the matched and unmatched pairs along the path to `sink`. The walk
    /// ends at the search's start, the one row of the path with no column to give up.
    fn flip_path(&mut self, sink: usize) {
        let mut column = sink;
        loop {
            let row = self.previous_row[column];
            self.row_of_column[column] = Some(row);
            match self.column_of_row[row as usize].replace(column as u32) {
                Some(displaced) => column = displaced as usize,
                None => return,
            }
        }
    }

    /// Resets only what the search touched, so that sparse work follows the search
    /// rather than the column count.
    fn clear(&mut self) {
        for &column in self.scanned_columns.iter().chain(&self.reached) {
            self.distances[column] = C::INFINITY;
            self.is_scanned[column] = false;
        }
        self.scanned_columns.clear();
        self.reached.clear();
    }

    /// Returns the rows of a search from `start`, in ascending order. Each row but
    /// `start` is the match of a scanned column.
    fn scanned_rows(&self, start: usize) -> Vec<u32> {
        let matched = self.scanned_columns.iter().map(|&column| {
            self.row_of_column[column].expect("a search goes on from a scanned column only if it is matched")
        });
        let mut rows: Vec<u32> = matched.chain([start as u32]).collect();
        rows.sort_unstable();
        rows
    }

    fn into_duals(self) -> Duals<C> {
        let column_of_row = self
            .column_of_row
            .into_iter()
            .map(|column| column.expect("every search matched its row"))
            .collect();
        Duals {
            row_potentials: self.row_potentials,
            column_potentials: self.column_potentials,
            column_of_row,
            row_of_column: self.row_of_column,
            scans: self.scans,
        }
    }
}
