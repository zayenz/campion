//! The shortest augmenting path core, which sees only row and column indices and
//! finite choices. Rows are the smaller side.
//!
//! Each search starts from a free row and grows a shortest path tree over the
//! reduced costs until it reaches a free column. These invariants hold after the
//! initialisation, after every completed search, and after every repair of a
//! re-solve:
//!
//! 1. u_i + v_j ≤ c_ij on every choice of a matched row, with equality on matched
//!    pairs.
//! 2. A free column keeps its potential until it is matched. On a rectangular
//!    problem v_j ≤ 0 for every column, and v_j = 0 on every free column. A column's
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

use std::iter::zip;

use campion_core::Cost;

use super::{magnitude, times};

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
    /// Per row, how many columns the column reduction gave it.
    reductions: Vec<u32>,
    /// The free rows that the augmenting row reduction has yet to place.
    free_rows: Vec<usize>,
    scans: u64,
    searches: u64,
}

impl<C: Cost + Copy> Default for Search<C> {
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
            reductions: Vec::new(),
            free_rows: Vec::new(),
            scans: 0,
            searches: 0,
        }
    }
}

impl<C: Cost + Copy> Search<C> {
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
        refill(&mut self.reductions, rows, 0);
        self.free_rows.clear();
        self.free_rows.reserve(rows);
    }

    /// Matches rows cheaply before the searches, by Jonker and Volgenant's column
    /// reduction, reduction transfer and two passes of augmenting row reduction, as
    /// [Initialisation](super#initialisation) describes. A rectangular problem runs
    /// only the last, because the first two would give free columns potentials other
    /// than 0. `choices` must be in the range that
    /// [`confirm_range`](super::confirm_range) accepts.
    pub fn initialise(&mut self, choices: &impl Choices<C>) {
        let rows = self.column_of_row.len();
        if rows == self.row_of_column.len() {
            self.reduce_columns(choices);
            self.transfer_reductions(choices);
        }
        let floor = C::ZERO.minus(times(
            self.largest_magnitude(choices),
            (4 * rows as u64).saturating_sub(1),
        ));
        self.free_rows.clear();
        self.free_rows
            .extend((0..rows).filter(|&row| self.column_of_row[row].is_none()));
        for _ in 0..2 {
            self.reduce_free_rows(choices, floor);
        }
        for (potential, column) in zip(&mut self.row_potentials, &self.column_of_row) {
            if column.is_none() {
                *potential = C::ZERO;
            }
        }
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

    /// Returns a copy of the matching and the potentials, which
    /// [`restore`](Self::restore) puts back.
    pub fn basis(&self) -> Basis<C> {
        Basis {
            column_of_row: self.column_of_row.clone(),
            row_potentials: self.row_potentials.clone(),
            column_potentials: self.column_potentials.clone(),
        }
    }

    /// Replaces the matching and the potentials with `basis`, which must have the sizes
    /// of the last [`reset`](Self::reset). It copies into the buffers, so it allocates
    /// nothing.
    pub fn restore(&mut self, basis: &Basis<C>) {
        self.column_of_row.copy_from_slice(&basis.column_of_row);
        self.row_potentials.copy_from_slice(&basis.row_potentials);
        self.column_potentials.copy_from_slice(&basis.column_potentials);
        self.row_of_column.fill(None);
        for (row, &column) in self.column_of_row.iter().enumerate() {
            if let Some(column) = column {
                self.row_of_column[column as usize] = Some(row as u32);
            }
        }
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

    /// Gives each column the potential of its cheapest choice and matches it to that
    /// choice's row, unless the row already holds a cheaper column. Rows keep a
    /// potential of 0, so every pair stays feasible and every match tight.
    fn reduce_columns(&mut self, choices: &impl Choices<C>) {
        for column in (0..self.row_of_column.len()).rev() {
            let mut cheapest: Option<(usize, C)> = None;
            choices.for_each_choice_in_column(column, |row, cost| {
                if cheapest.is_none_or(|(_, lowest)| cost < lowest) {
                    cheapest = Some((row, cost));
                }
            });
            let Some((row, cost)) = cheapest else {
                continue;
            };
            self.column_potentials[column] = cost;
            self.reductions[row] += 1;
            match self.column_of_row[row] {
                None => self.match_pair(row, column),
                Some(held) if cost < self.column_potentials[held as usize] => {
                    self.row_of_column[held as usize] = None;
                    self.match_pair(row, column);
                }
                Some(_) => {}
            }
        }
    }

    /// Moves the slack of each row that only one column reduced onto that column: the
    /// row takes its least reduced cost into another column as its potential, and the
    /// column's potential falls by as much, so the match stays tight.
    fn transfer_reductions(&mut self, choices: &impl Choices<C>) {
        for row in 0..self.column_of_row.len() {
            let Some(held) = self.column_of_row[row].filter(|_| self.reductions[row] == 1) else {
                continue;
            };
            let held = held as usize;
            let mut slack = C::INFINITY;
            choices.for_each_choice(row, |column, cost| {
                let reduced = cost.minus(self.column_potentials[column]);
                if column != held && reduced < slack {
                    slack = reduced;
                }
            });
            if !slack.is_infinite() {
                self.column_potentials[held] = self.column_potentials[held].minus(slack);
                self.row_potentials[row] = slack;
            }
        }
    }

    /// Returns the largest magnitude of a finite choice.
    fn largest_magnitude(&self, choices: &impl Choices<C>) -> C {
        let mut largest = C::ZERO;
        for row in 0..self.column_of_row.len() {
            choices.for_each_choice(row, |_, cost| {
                let size = magnitude(cost);
                if size > largest {
                    largest = size;
                }
            });
        }
        largest
    }

    /// Runs one pass of augmenting row reduction over `free_rows`, and leaves there
    /// the rows for the next pass. Each row takes the column of its least reduced
    /// cost, and that column's potential falls until the row's second least is as low,
    /// but never below `floor`. A row that this displaces is placed again at once if
    /// the potential fell, and in the next pass otherwise, as Jonker and Volgenant do.
    /// At most r² rows are placed again at once, because the falls need not end on an
    /// infeasible problem.
    fn reduce_free_rows(&mut self, choices: &impl Choices<C>, floor: C) {
        let count = self.free_rows.len();
        let mut repeats = self.column_of_row.len().saturating_mul(self.column_of_row.len());
        let (mut position, mut deferred) = (0, 0);
        while position < count {
            let row = self.free_rows[position];
            position += 1;
            let Some(placement) = self.placement(choices, row, floor) else {
                continue;
            };
            let column = placement.column;
            if let Some(lowered) = placement.lowered_potential {
                self.column_potentials[column] = lowered;
            }
            let displaced = self.row_of_column[column];
            if let Some(displaced) = displaced {
                self.column_of_row[displaced as usize] = None;
            }
            self.match_pair(row, column);
            self.row_potentials[row] = placement.row_potential;

            // Both writes land on slots already read, so one list serves both passes.
            let Some(displaced) = displaced else {
                continue;
            };
            if placement.lowered_potential.is_some() && repeats > 0 {
                repeats -= 1;
                position -= 1;
                self.free_rows[position] = displaced as usize;
            } else {
                self.free_rows[deferred] = displaced as usize;
                deferred += 1;
            }
        }
        self.free_rows.truncate(deferred);
    }

    /// Returns where augmenting row reduction places `row`, or `None` if the row has
    /// no choice or its column's potential would fall below `floor`, which leaves it
    /// to the searches. On a tie it prefers a free column.
    fn placement(&self, choices: &impl Choices<C>, row: usize, floor: C) -> Option<Placement<C>> {
        let Reductions { first, second } = self.least_reductions(choices, row)?;
        let (column, lowest) = first;
        match second {
            Some((_, next)) if lowest < next => {
                let lowered = self.column_potentials[column].minus(next.minus(lowest));
                (lowered >= floor).then_some(Placement {
                    column,
                    row_potential: next,
                    lowered_potential: Some(lowered),
                })
            }
            Some((other, next)) if self.row_of_column[column].is_some() => Some(Placement {
                column: other,
                row_potential: next,
                lowered_potential: None,
            }),
            _ => Some(Placement {
                column,
                row_potential: lowest,
                lowered_potential: None,
            }),
        }
    }

    /// Returns the least and second least reduced costs of `row` into distinct
    /// columns, each with its column, or `None` if the row has no choice.
    fn least_reductions(&self, choices: &impl Choices<C>, row: usize) -> Option<Reductions<C>> {
        let mut first: Option<(usize, C)> = None;
        let mut second: Option<(usize, C)> = None;
        choices.for_each_choice(row, |column, cost| {
            let reduced = cost.minus(self.column_potentials[column]);
            match first {
                Some((best, lowest)) if best == column => first = Some((best, cheaper(lowest, reduced))),
                Some((_, lowest)) if reduced >= lowest => match second {
                    Some((runner_up, next)) if runner_up == column => {
                        second = Some((runner_up, cheaper(next, reduced)))
                    }
                    Some((_, next)) if reduced >= next => {}
                    _ => second = Some((column, reduced)),
                },
                _ => {
                    second = first;
                    first = Some((column, reduced));
                }
            }
        });
        first.map(|first| Reductions { first, second })
    }

    fn match_pair(&mut self, row: usize, column: usize) {
        self.column_of_row[row] = Some(column as u32);
        self.row_of_column[column] = Some(row as u32);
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

/// A matching and its potentials, kept apart from a [`Search`] so that a later
/// re-solve can start from them.
#[derive(Debug, Clone)]
pub(super) struct Basis<C> {
    column_of_row: Vec<Option<u32>>,
    row_potentials: Vec<C>,
    column_potentials: Vec<C>,
}

/// Where augmenting row reduction places a row.
#[derive(Debug, Clone, Copy)]
struct Placement<C> {
    column: usize,
    /// The row's potential, which makes its pair tight.
    row_potential: C,
    /// The column's new potential, if it fell.
    lowered_potential: Option<C>,
}

/// A row's least and second least reduced costs into distinct columns, each with
/// its column.
#[derive(Debug, Clone, Copy)]
struct Reductions<C> {
    first: (usize, C),
    second: Option<(usize, C)>,
}

/// Returns the lower of two costs.
fn cheaper<C: Cost + Copy>(first: C, second: C) -> C {
    if second < first { second } else { first }
}

/// Empties `values` and fills it with `len` copies of `value`, keeping its capacity.
pub(super) fn refill<T: Clone>(values: &mut Vec<T>, len: usize, value: T) {
    values.clear();
    values.resize(len, value);
}
