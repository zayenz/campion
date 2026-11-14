//! The shortest augmenting path core, which sees only row and column indices and
//! finite choices. Rows are the smaller side.
//!
//! Each search starts from a free row and grows a shortest path tree over the
//! reduced costs until it reaches a free column. These invariants hold after every
//! completed search, and after every repair of a re-solve:
//!
//! 1. u_i + v_j ≤ c_ij on every choice of a matched row, with equality on matched
//!    pairs.
//! 2. v_j ≤ 0 for every column, and v_j = 0 on every free column. A column's
//!    potential changes when it is scanned, and a scanned column other than the
//!    sink is matched. A repair that frees a column resets its potential to 0.
//! 3. Free rows have u_i = 0.
//!
//! Negative costs need no shift. A search's first row has u_i = 0, so its distances
//! may be negative, but every later row is matched, so the reduced costs it adds are
//! not negative, and distances never fall below `lowest`.
//!
//! A search fails when nothing is left to reach. Every column that its rows can
//! reach has then been scanned, and each is matched to one of those rows, none of
//! them `start`. So the rows have one neighbour fewer than they have members, which
//! makes them a Hall violator. That argument needs no invariant, so it holds after
//! any repair.
//!
//! A re-solve keeps the matching and potentials, and repairs them after the costs
//! of some rows and columns change. It frees a pair whenever keeping it would break
//! an invariant: a freed row gets u = 0 and a freed column v = 0, and raising v to 0
//! frees in turn every row whose reduced cost into that column would turn negative.
//! The invariants are then those of a solve from scratch, and searches from the
//! freed rows complete the matching.

use campion_core::Cost;

/// The rows, the columns and the finite costs between them.
pub(super) trait Choices<C> {
    /// Calls `visit` with the column and cost of each finite choice of `row`. A
    /// column may repeat, and the cheapest of its costs is the one that counts.
    fn for_each_choice(&self, row: usize, visit: impl FnMut(usize, C));

    /// Calls `visit` with the row and cost of each finite choice into `column`. A
    /// row may repeat.
    fn for_each_choice_in_column(&self, column: usize, visit: impl FnMut(usize, C));

    /// Returns the cheapest finite cost between `row` and `column`, if there is one.
    fn cheapest_cost(&self, row: usize, column: usize) -> Option<C>;
}

/// The matching and potentials so far, and the buffers of the searches. Each
/// workspace owns one and reuses it between solves.
#[derive(Debug, Clone)]
pub(super) struct Search<C> {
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
    /// The rows of the failed search, in ascending order.
    violator: Vec<u32>,
    /// The freed columns whose potentials a repair has yet to reset.
    freed_columns: Vec<usize>,
    scans: u64,
    searches: u64,
}

impl<C: Cost> Default for Search<C> {
    fn default() -> Self {
        Self {
            row_potentials: Vec::new(),
            column_potentials: Vec::new(),
            column_of_row: Vec::new(),
            row_of_column: Vec::new(),
            distances: Vec::new(),
            previous_row: Vec::new(),
            is_scanned: Vec::new(),
            reached: Vec::new(),
            scanned_columns: Vec::new(),
            lowest: C::ZERO,
            violator: Vec::new(),
            freed_columns: Vec::new(),
            scans: 0,
            searches: 0,
        }
    }
}

impl<C: Cost> Search<C> {
    /// Empties the matching and the potentials, and sizes every buffer for `rows`
    /// and `columns`. Each list reserves its limit, so that a later search or repair
    /// never grows it.
    pub fn reset(&mut self, rows: usize, columns: usize) {
        refill(&mut self.row_potentials, rows, C::ZERO);
        refill(&mut self.column_potentials, columns, C::ZERO);
        refill(&mut self.column_of_row, rows, None);
        refill(&mut self.row_of_column, columns, None);
        refill(&mut self.distances, columns, C::INFINITY);
        refill(&mut self.previous_row, columns, 0);
        refill(&mut self.is_scanned, columns, false);
        for list in [&mut self.reached, &mut self.scanned_columns, &mut self.freed_columns] {
            list.clear();
            list.reserve(columns);
        }
        self.violator.clear();
        self.violator.reserve(rows);
    }

    /// Runs one search from each free row, in ascending order, and returns whether
    /// every row is matched. If a search fails, its rows become the
    /// [`violator`](Self::violator), and it and the later free rows stay free.
    /// `choices` must be in the range that [`confirm_range`](super::confirm_range)
    /// accepts, so that no value saturates.
    pub fn augment_free_rows(&mut self, choices: &impl Choices<C>) -> bool {
        self.scans = 0;
        self.searches = 0;
        self.violator.clear();
        for start in 0..self.column_of_row.len() {
            if self.column_of_row[start].is_some() {
                continue;
            }
            self.searches += 1;
            let Some(sink) = self.find_sink(choices, start) else {
                self.record_violator(start);
                self.clear();
                return false;
            };
            self.update_potentials(start);
            self.flip_path(sink);
            self.clear();
        }
        true
    }

    /// Repairs the matching and potentials after the costs of `columns` and `rows`
    /// changed, and then augments, as [`augment_free_rows`](Self::augment_free_rows)
    /// does. A changed column loses its pair, a changed row gets the highest
    /// potential that its choices allow, and every pair that is no longer tight is
    /// freed.
    pub fn reoptimise(
        &mut self,
        choices: &impl Choices<C>,
        columns: impl Iterator<Item = usize>,
        rows: impl Iterator<Item = usize>,
    ) -> bool {
        for column in columns {
            self.release_column(choices, column);
        }
        for row in rows {
            self.reprice_row(choices, row);
        }
        self.release_loose_pairs(choices);
        self.augment_free_rows(choices)
    }

    pub fn row_potentials(&self) -> &[C] {
        &self.row_potentials
    }

    pub fn column_potentials(&self) -> &[C] {
        &self.column_potentials
    }

    pub fn column_of_row(&self) -> &[Option<u32>] {
        &self.column_of_row
    }

    pub fn row_of_column(&self) -> &[Option<u32>] {
        &self.row_of_column
    }

    /// Returns the rows of the failed search, in ascending order, or nothing if
    /// every search of the last augment succeeded.
    pub fn violator(&self) -> &[u32] {
        &self.violator
    }

    /// Returns how many rows the searches of the last augment scanned.
    pub fn scans(&self) -> u64 {
        self.scans
    }

    /// Returns how many searches the last augment ran, whether or not they found a
    /// path.
    pub fn searches(&self) -> u64 {
        self.searches
    }

    /// Frees `column` and its row, if it has one. The column's potential becomes 0,
    /// and every row that this leaves with a negative reduced cost into it is freed
    /// too, along with its column in turn.
    fn release_column(&mut self, choices: &impl Choices<C>, column: usize) {
        self.unmatch_column(column);
        self.freed_columns.push(column);
        while let Some(column) = self.freed_columns.pop() {
            self.column_potentials[column] = C::ZERO;
            choices.for_each_choice_in_column(column, |row, cost| {
                let Some(matched) = self.column_of_row[row] else {
                    return;
                };
                if cost.minus(self.row_potentials[row]) < C::ZERO {
                    self.unmatch_column(matched as usize);
                    self.freed_columns.push(matched as usize);
                }
            });
        }
    }

    /// Unmatches `column`, if it is matched, and gives its row a potential of 0.
    fn unmatch_column(&mut self, column: usize) {
        if let Some(row) = self.row_of_column[column].take() {
            self.column_of_row[row as usize] = None;
            self.row_potentials[row as usize] = C::ZERO;
        }
    }

    /// Gives a matched row the highest potential that keeps its reduced costs from
    /// being negative, or frees it if it has no finite choice left. A free row keeps
    /// its potential of 0.
    fn reprice_row(&mut self, choices: &impl Choices<C>, row: usize) {
        let Some(column) = self.column_of_row[row] else {
            return;
        };
        let mut price = C::INFINITY;
        choices.for_each_choice(row, |column, cost| {
            let reduced = cost.minus(self.column_potentials[column]);
            if reduced < price {
                price = reduced;
            }
        });
        if price.is_infinite() {
            self.release_column(choices, column as usize);
        } else {
            self.row_potentials[row] = price;
        }
    }

    /// Frees every matched pair that no longer has a finite choice with a reduced
    /// cost of 0, as a rise in its cost or a forbidden pair leaves it. Freeing a
    /// pair changes no potential of a pair that stays matched, so one pass suffices.
    fn release_loose_pairs(&mut self, choices: &impl Choices<C>) {
        for row in 0..self.column_of_row.len() {
            let Some(column) = self.column_of_row[row] else {
                continue;
            };
            let column = column as usize;
            let potentials = (self.row_potentials[row], self.column_potentials[column]);
            let is_tight = choices
                .cheapest_cost(row, column)
                .is_some_and(|cost| cost.minus(potentials.0).minus(potentials.1) == C::ZERO);
            if !is_tight {
                self.release_column(choices, column);
            }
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

    /// Records the rows of a failed search from `start`, in ascending order. Each
    /// row but `start` is the match of a scanned column.
    fn record_violator(&mut self, start: usize) {
        let matched = self.scanned_columns.iter().map(|&column| {
            self.row_of_column[column].expect("a search goes on from a scanned column only if it is matched")
        });
        self.violator.clear();
        self.violator.extend(matched.chain([start as u32]));
        self.violator.sort_unstable();
    }
}

/// Empties `values` and fills it with `len` copies of `value`, keeping its capacity.
pub(super) fn refill<T: Clone>(values: &mut Vec<T>, len: usize, value: T) {
    values.clear();
    values.resize(len, value);
}
