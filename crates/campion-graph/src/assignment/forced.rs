//! Forced-pair costs from an optimal matching and its potentials, as
//! [Forced-pair costs](super#forced-pair-costs) describes. Rows are the smaller side,
//! as in [`Search`], whose matching and potentials this reads and never changes.
//!
//! The rectangular problem is taken as square, with one padding row per free column.
//! Every padding row costs 0 to every column and has potential 0, so the padding rows
//! are alike, and one hub node stands for all of them. A search reaches the hub through
//! any free column, at that column's distance, and leaves it for a matched column x at
//! a reduced cost of −v_x.
//!
//! A detour search runs Dijkstra on reduced costs from one origin, with every row
//! matched. From a row l it measures, for each other row i, the detour that re-covers
//! i's column when l's column is forced on i. From the hub it measures the same for a
//! free column, which serves every free column at once. Row i is reached only through
//! its own column, which ends its detour, so no search has to exclude it.

use campion_core::Cost;

use super::search::{Choices, Search, refill};

/// Where a detour search starts.
#[derive(Debug, Clone, Copy)]
enum Origin {
    /// A row, whose column is the one being forced.
    Row(usize),
    /// The padding hub, which stands for the row of every free column.
    Padding,
}

/// The node that a detour search scans next.
#[derive(Debug, Clone, Copy)]
enum Nearest {
    /// The column at this position of `reached`.
    Column(usize),
    Padding,
}

/// The buffers of the detour searches. Each workspace owns one and reuses it.
#[derive(Debug, Clone)]
pub(super) struct DetourSearch<C> {
    /// Per row, the reduced length of the cheapest detour that re-covers its column
    /// in the last search, or infinity if none does.
    detours: Vec<C>,
    /// Per column, its distance in this search, or infinity if it is untouched.
    distances: Vec<C>,
    is_scanned: Vec<bool>,
    /// The matched columns with a finite distance that are not yet scanned.
    reached: Vec<usize>,
    scanned_columns: Vec<usize>,
    /// The distance of the padding hub, or infinity if no free column is reached.
    padding: C,
    is_padding_scanned: bool,
}

impl<C: Cost + Copy> Default for DetourSearch<C> {
    fn default() -> Self {
        Self {
            detours: Vec::new(),
            distances: Vec::new(),
            is_scanned: Vec::new(),
            reached: Vec::new(),
            scanned_columns: Vec::new(),
            padding: C::INFINITY,
            is_padding_scanned: false,
        }
    }
}

impl<C: Cost + Copy> DetourSearch<C> {
    /// Calls `visit` once with each column of `search` and what prices forcing a row
    /// onto it. `search` must hold an optimal matching of `choices` that costs
    /// `optimum`, with its potentials. If a row is free, the instance is infeasible,
    /// and this visits nothing.
    ///
    /// Every matched column comes first, from one search each, and then every free
    /// column, from one search from the padding hub. Each search costs O(rc) on a
    /// matrix and O(m + r²) on a graph, for r rows, c columns and m choices.
    pub fn for_each_column(
        &mut self,
        search: &Search<C>,
        choices: &impl Choices<C>,
        optimum: C,
        mut visit: impl FnMut(usize, ForcedColumn<'_, C>),
    ) {
        let (rows, columns) = (search.column_of_row().len(), search.row_of_column().len());
        if search.column_of_row().contains(&None) {
            return;
        }
        self.reset(rows, columns);
        for row in 0..rows {
            self.measure_detours(search, choices, Origin::Row(row));
            let column = matched_column(search, row);
            visit(column, self.forced_column(search, column, optimum));
        }
        if columns > rows {
            self.measure_detours(search, choices, Origin::Padding);
            for column in (0..columns).filter(|&column| search.row_of_column()[column].is_none()) {
                visit(column, self.forced_column(search, column, optimum));
            }
        }
    }

    /// Sizes every buffer for `rows` and `columns`. Each keeps its capacity, so that
    /// an instance no larger than one seen before allocates nothing.
    fn reset(&mut self, rows: usize, columns: usize) {
        refill(&mut self.detours, rows, C::INFINITY);
        refill(&mut self.distances, columns, C::INFINITY);
        refill(&mut self.is_scanned, columns, false);
        for list in [&mut self.reached, &mut self.scanned_columns] {
            list.clear();
            list.reserve(columns);
        }
    }

    fn forced_column<'a>(&'a self, search: &'a Search<C>, column: usize, optimum: C) -> ForcedColumn<'a, C> {
        ForcedColumn {
            potential: search.column_potentials()[column],
            row_potentials: search.row_potentials(),
            detours: &self.detours,
            optimum,
        }
    }

    /// Runs Dijkstra from `origin` until nothing is left to reach, and fills
    /// `detours` from the distances of the rows' columns. A free column only lowers
    /// the hub's distance, so the search scans at most r columns and the hub.
    fn measure_detours(&mut self, search: &Search<C>, choices: &impl Choices<C>, origin: Origin) {
        self.padding = C::INFINITY;
        self.is_padding_scanned = false;
        match origin {
            Origin::Row(row) => {
                // The forced column leaves the problem, so the search never enters it.
                self.mark_scanned(matched_column(search, row));
                self.scan_row(search, choices, row, C::ZERO);
            }
            Origin::Padding => self.padding = C::ZERO,
        }
        while let Some(nearest) = self.nearest() {
            match nearest {
                Nearest::Column(position) => {
                    let column = self.reached.swap_remove(position);
                    self.mark_scanned(column);
                    let row = search.row_of_column()[column].expect("only matched columns are reached");
                    self.scan_row(search, choices, row as usize, self.distances[column]);
                }
                Nearest::Padding => self.scan_padding(search),
            }
        }

        for (detour, &column) in self.detours.iter_mut().zip(search.column_of_row()) {
            *detour = self.distances[column.expect("every row is matched") as usize];
        }
        if let Origin::Row(row) = origin {
            // Forcing a row onto its own column frees nothing.
            self.detours[row] = C::ZERO;
        }
        self.clear();
    }

    /// Relaxes every unscanned column of `row`, which lies at `lowest`, with the
    /// arithmetic of the augmenting search.
    fn scan_row(&mut self, search: &Search<C>, choices: &impl Choices<C>, row: usize, lowest: C) {
        let base = lowest.minus(search.row_potentials()[row]);
        choices.for_each_choice(row, |column, cost| {
            if self.is_scanned[column] {
                return;
            }
            let distance = base.plus(cost).minus(search.column_potentials()[column]);
            if search.row_of_column()[column].is_some() {
                self.relax(column, distance);
            } else if !self.is_padding_scanned && distance < self.padding {
                self.padding = distance;
            }
        });
    }

    /// Relaxes every unscanned matched column from the hub, which costs −v to enter.
    fn scan_padding(&mut self, search: &Search<C>) {
        self.is_padding_scanned = true;
        for row in 0..search.column_of_row().len() {
            let column = matched_column(search, row);
            if !self.is_scanned[column] {
                self.relax(column, self.padding.minus(search.column_potentials()[column]));
            }
        }
    }

    fn relax(&mut self, column: usize, distance: C) {
        if distance < self.distances[column] {
            if self.distances[column].is_infinite() {
                self.reached.push(column);
            }
            self.distances[column] = distance;
        }
    }

    fn mark_scanned(&mut self, column: usize) {
        self.is_scanned[column] = true;
        self.scanned_columns.push(column);
    }

    /// Returns the unscanned node of lowest finite distance, if there is one.
    fn nearest(&self) -> Option<Nearest> {
        let mut nearest = None;
        let mut lowest = C::INFINITY;
        for (position, &column) in self.reached.iter().enumerate() {
            if self.distances[column] < lowest {
                nearest = Some(Nearest::Column(position));
                lowest = self.distances[column];
            }
        }
        if !self.is_padding_scanned && self.padding < lowest {
            nearest = Some(Nearest::Padding);
        }
        nearest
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
}

/// What prices forcing a row onto one column, after the detour search for it.
#[derive(Debug, Clone, Copy)]
pub(super) struct ForcedColumn<'a, C> {
    /// The column's potential.
    potential: C,
    row_potentials: &'a [C],
    detours: &'a [C],
    optimum: C,
}

impl<C: Cost + Copy> ForcedColumn<'_, C> {
    /// Returns the least cost of a complete assignment that pairs `row` with this
    /// column at `pair_cost`, or infinity if there is none. The order of the sums
    /// keeps every partial sum within the bound that
    /// [`confirm_range`](super::confirm_range) proves.
    pub fn forced_cost(&self, row: usize, pair_cost: C) -> C {
        // The optimum rises by the pair's reduced cost, c − u − v, plus the detour. The
        // pair's cost comes last, and an infinite detour absorbs the rest.
        let Self {
            potential,
            row_potentials,
            detours,
            optimum,
        } = *self;
        pair_cost.plus(optimum.plus(detours[row].minus(row_potentials[row]).minus(potential)))
    }
}

fn matched_column<C: Cost + Copy>(search: &Search<C>, row: usize) -> usize {
    search.column_of_row()[row].expect("every row is matched") as usize
}
