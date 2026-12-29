//! The compiler-layout generator, [`layout`], and the priority vectors it
//! folds, [`LayoutPriorities`].

use std::collections::HashMap;

use campion_core::{Cost, HeapLex, Lex};
use campion_random::SplitMix64;

use crate::builder::BuildError;
use crate::model::{Instance, NodeId};

/// How far back a skip operand may reach: an op takes it from one of the
/// `SKIP_WINDOW` ops before its chain predecessor.
const SKIP_WINDOW: usize = 8;

/// The longest run of single-option ops in the block. Runs average four ops.
const MAX_RUN: usize = 7;

/// The parameters of [`layout`] and [`layout_priorities`].
///
/// [`Layout::default`] gives about 3,000 variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The number of layers, each a copy of the block.
    pub layers: usize,
    /// The number of ops in the block that every layer repeats.
    pub block: usize,
    /// The chance, in percent, that an op of the block also takes an operand
    /// from one of the eight ops before its predecessor in the block. Each
    /// such skip closes a short cycle.
    pub skip_percent: u32,
    /// The share, in percent, of the block's ops that have a single option.
    pub singleton_percent: u32,
    /// The fewest options of a node with more than one.
    pub min_options: usize,
    /// The median options of a node with more than one.
    pub median_options: usize,
    /// The most options of a node.
    pub max_options: usize,
    /// The number of hubs, which are nodes outside the layers.
    pub hubs: usize,
    /// The degree of each hub, capped at the number of ops in the layers.
    pub hub_degree: usize,
    /// The most pairwise tables the generator draws, before the builder
    /// interns or normalises them. Zero counts as one.
    pub tables: usize,
    /// The chance, in percent, that a pairwise cell carries a violation.
    pub violation_percent: u32,
    /// The priorities after violations, as drawn.
    pub priorities: Vec<Priority>,
    /// The order in which `priorities` are compared, after violations.
    pub order: PriorityOrder,
}

impl Default for Layout {
    /// Seven layers of a 450-op block and three hubs of degree 64: 3,153
    /// nodes, with the default ranges that [`layout`] documents.
    fn default() -> Self {
        let counter = Priority { max: 1, percent: 6 };
        Self {
            layers: 7,
            block: 450,
            skip_percent: 5,
            singleton_percent: 10,
            min_options: 2,
            median_options: 8,
            max_options: 64,
            hubs: 3,
            hub_degree: 64,
            tables: 600,
            violation_percent: 36,
            priorities: vec![
                Priority { max: 1, percent: 6 },
                Priority { max: 31, percent: 6 },
                counter,
                counter,
                counter,
            ],
            order: PriorityOrder::Listed,
        }
    }
}

/// One priority of [`Layout`] after violations.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Priority {
    /// The largest value of the priority in one unary or pairwise entry.
    pub max: u64,
    /// The chance, in percent, that a unary vector or a library table carries
    /// the priority. One that does draws each entry from zero to `max`, and
    /// one that does not is zero there.
    pub percent: u32,
}

/// The order of comparison of [`Layout`]'s `priorities`, after violations,
/// which always come first.
///
/// The same seed draws the same values in either order, so the two orders
/// give the same instance under two objectives. With the default priorities,
/// `Listed` puts bandwidth before the counters, as the reporting compiler
/// does, and `Reversed` puts the counters first and the penalty last.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PriorityOrder {
    /// As listed.
    Listed,
    /// In reverse.
    Reversed,
}

/// How [`layout`] turns priority vectors into one cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Encoding {
    /// Folds every priority, so that the cost orders complete assignments as
    /// their priority vectors do.
    Full,
    /// Forbids every pairwise cell with a violation, with infinity, and folds
    /// the remaining priorities.
    Feasible,
}

/// Generates an instance shaped like layout selection in a compiler for
/// layered models, such as transformers.
///
/// Each node is an op or a shared tensor, and each option is a layout mode.
/// The layers are copies of one block of `block` ops. Within a layer each op
/// takes its predecessor's result, and with `skip_percent` chance also an
/// earlier op's within a window of eight before that. The last op of each
/// layer feeds the first op of the next. Op `p` of layer `l` is node
/// `l * block + p`, and the hubs follow. Hub `h` feeds `hub_degree` ops spread
/// evenly over the layers from a drawn offset, so the graph is mostly chains,
/// with short cycles and a few high-degree nodes.
///
/// About `singleton_percent` of the block's ops have a single option. They
/// come in runs of one to seven, so they cut the chains less often than
/// scattered ones would. Every other op, and every hub, draws its number of
/// options with even chance from `min_options` to `median_options` or from
/// `median_options` to `max_options`, so `median_options` is their median.
/// These assume `min_options <= median_options <= max_options`.
///
/// Costs are priority vectors, compared in priority order. Violations come
/// first, followed by `priorities` in `order`. Each repeated op of the block
/// has the same unary vectors in every layer. Each kind of edge (a chain, skip
/// or link edge of the block, or a hub's edge to one op of the block) uses one
/// table of a library of at most `tables`. Kinds share tables in turn once the library is
/// full, and an edge uses the top-left corner of its table that fits its
/// domains. Violations are zero in unary vectors and in cell (0, 0) of each
/// table. Every other pairwise cell carries one violation with
/// `violation_percent` chance. Choosing every node's first option is
/// therefore free of violations. [`Priority`] gives the draw of each other
/// priority. The defaults, in listed order, are:
///
/// | Priority | Range per entry | Vectors and tables that carry it |
/// |---|---|---|
/// | violations | 0 or 1 | pairwise only, 36% of cells |
/// | penalty | 0 or 1 | 6% |
/// | bandwidth | 0 to 31 | 6% |
/// | three counters | 0 or 1 each | 6% each |
///
/// They are smaller than the reported compiler costs, so that the feasible
/// encoding of 17,000 variables fits `i64`.
///
/// With the default [`Layout`], every seed from 1 to 5 stays within these
/// tolerances of the reported structure, and the tests check them:
///
/// | Statistic | Tolerance |
/// |---|---|
/// | median options of a multi-option node | 6 to 12 |
/// | fewest options of a multi-option node | 2 |
/// | most options of a multi-option node | 56 to 64 |
/// | share of nodes of degree 2 | 80% to 90% |
/// | hub degrees | 64 each, for the 3 hubs |
/// | pairwise tables before interning | exactly `tables`, 600 |
/// | share of pairwise cells with a violation | 33% to 39% |
///
/// With seed 3, fixing the single-option nodes of the default leaves at least
/// three connected components.
///
/// `encoding` folds the vectors into one cost. Weight `k` is one more than
/// the largest change that the lower priorities can make to a folded total:
/// the sum, over those priorities, of their weight times the bound on how far
/// their complete-assignment totals can differ. That bound adds each unary
/// vector's spread and each edge's spread, so a repeated table counts once
/// per edge that uses it. The arithmetic uses `i128`. An overflow there, or a
/// folded cost that `C` cannot hold below infinity, returns
/// [`BuildError::CostRange`], as does the builder when sums could reach
/// infinity.
pub fn layout<C: Cost + TryFrom<i128>>(
    parameters: &Layout,
    encoding: Encoding,
    seed: u64,
) -> Result<Instance<C>, BuildError> {
    layout_priorities(parameters, seed).fold(encoding)
}

/// Generates the instance of [`layout`] with unfolded lexicographic costs,
/// as [`LayoutPriorities::lex`] describes.
///
/// # Errors
///
/// As for [`LayoutPriorities::lex`].
///
/// # Panics
///
/// Panics if `K` is less than the number of priorities, violations included.
pub fn layout_lex<const K: usize>(parameters: &Layout, seed: u64) -> Result<Instance<Lex<K>>, BuildError> {
    layout_priorities(parameters, seed).lex()
}

/// Generates the priority vectors that [`layout`] folds.
pub fn layout_priorities(parameters: &Layout, seed: u64) -> LayoutPriorities {
    let mut random = SplitMix64::new(seed);
    let block = draw_block(&mut random, parameters);
    let ops = parameters.layers * parameters.block;
    let hubs: Vec<Hub> = (0..parameters.hubs)
        .map(|_| draw_hub(&mut random, parameters, ops))
        .collect();

    let mut options: Vec<usize> = (0..ops).map(|op| block[op % parameters.block].options).collect();
    options.extend(hubs.iter().map(|hub| hub.options));
    let (edges, library_size) = connect(&block, parameters.layers, &hubs, parameters.tables);

    let priority_count = 1 + parameters.priorities.len();
    let mut shapes = vec![(0, 0); library_size];
    for edge in &edges {
        let shape = &mut shapes[edge.table];
        shape.0 = shape.0.max(options[edge.first]);
        shape.1 = shape.1.max(options[edge.second]);
    }
    let tables = shapes
        .into_iter()
        .map(|(rows, cols)| draw_table(&mut random, parameters, rows, cols))
        .collect();

    let unary_draw = |random: &mut SplitMix64, options| draw_unary(random, parameters, options);
    let mut vectors: Vec<Vec<u64>> = block.iter().map(|op| unary_draw(&mut random, op.options)).collect();
    vectors.extend(hubs.iter().map(|hub| unary_draw(&mut random, hub.options)));
    let unary = (0..ops)
        .map(|op| op % parameters.block)
        .chain((0..hubs.len()).map(|hub| parameters.block + hub))
        .collect();

    LayoutPriorities {
        priority_count,
        options,
        unary,
        vectors,
        tables,
        edges,
    }
}

/// The priority vectors of a [`layout`] instance before folding.
///
/// Node and edge indices are those of the folded instance. A vector holds
/// violations first and then the parameters' `priorities` in their `order`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LayoutPriorities {
    priority_count: usize,
    /// The number of options of each node.
    options: Vec<usize>,
    /// The index in `vectors` of each node's unary vectors.
    unary: Vec<usize>,
    /// Unary vectors, option-major, `priority_count` values per option.
    vectors: Vec<Vec<u64>>,
    tables: Vec<Table>,
    edges: Vec<LayoutEdge>,
}

/// An edge of [`LayoutPriorities`]. Its first node indexes the rows of its
/// table and its second node the columns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutEdge {
    /// The lower node index.
    pub first: usize,
    /// The higher node index.
    pub second: usize,
    /// The library table whose corner the edge uses.
    pub table: usize,
}

/// A library table, row-major, `priority_count` values per cell.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Table {
    cols: usize,
    cells: Vec<u64>,
}

impl LayoutPriorities {
    /// Returns the length of each priority vector.
    pub fn priority_count(&self) -> usize {
        self.priority_count
    }

    /// Returns the number of nodes.
    pub fn node_count(&self) -> usize {
        self.options.len()
    }

    /// Returns the number of options of `node`.
    pub fn options(&self, node: usize) -> usize {
        self.options[node]
    }

    /// Returns the priority vector of `option` of `node`.
    pub fn unary(&self, node: usize, option: usize) -> &[u64] {
        let start = option * self.priority_count;
        &self.vectors[self.unary[node]][start..start + self.priority_count]
    }

    /// Returns the edges, in the folded instance's order.
    pub fn edges(&self) -> &[LayoutEdge] {
        &self.edges
    }

    /// Returns the number of tables in the library.
    pub fn table_count(&self) -> usize {
        self.tables.len()
    }

    /// Returns the priority vector of edge `edge` when its first node takes
    /// option `row` and its second option `col`.
    pub fn pairwise(&self, edge: usize, row: usize, col: usize) -> &[u64] {
        let table = &self.tables[self.edges[edge].table];
        let start = (row * table.cols + col) * self.priority_count;
        &table.cells[start..start + self.priority_count]
    }

    /// Folds the vectors into an instance, as [`layout`] describes.
    pub fn fold<C: Cost + TryFrom<i128>>(&self, encoding: Encoding) -> Result<Instance<C>, BuildError> {
        let folded = match encoding {
            Encoding::Full => 0,
            Encoding::Feasible => 1,
        };
        let weights = self.weights(folded)?;
        let fold = |vector: &[u64]| -> Result<C, BuildError> {
            if encoding == Encoding::Feasible && vector[0] > 0 {
                return Ok(C::INFINITY);
            }
            let mut total: i128 = 0;
            for (&weight, &value) in weights.iter().zip(&vector[folded..]) {
                let term = weight.checked_mul(i128::from(value)).ok_or(BuildError::CostRange)?;
                total = total.checked_add(term).ok_or(BuildError::CostRange)?;
            }
            narrow(total)
        };
        self.instance(fold)
    }

    /// Returns the vectors as lexicographic costs, unfolded: each priority
    /// is a component, in order, followed by zeros up to `K`. Folding the
    /// result with [`lex::fold`](crate::lex::fold) gives the
    /// [`Full`](Encoding::Full) encoding's costs.
    ///
    /// # Errors
    ///
    /// Returns a [`BuildError`] if the builder refuses the instance, as when
    /// a priority breaks the [range rule](crate::BuildError::ComponentRange).
    ///
    /// # Panics
    ///
    /// Panics if `K` is less than [`priority_count`](Self::priority_count).
    pub fn lex<const K: usize>(&self) -> Result<Instance<Lex<K>>, BuildError> {
        assert!(
            K >= self.priority_count,
            "{} priorities need a lexicographic width of at least {}, not {K}",
            self.priority_count,
            self.priority_count
        );
        self.instance(|vector| Ok(Lex::padded(&signed(vector)?).expect("the width was checked")))
    }

    /// Returns the vectors as lexicographic costs of a run-time width, one
    /// component per priority, in order.
    ///
    /// # Errors
    ///
    /// Returns a [`BuildError`] if the builder refuses the instance, as
    /// [`lex`](Self::lex) does.
    pub fn heap_lex(&self) -> Result<Instance<HeapLex>, BuildError> {
        self.instance(|vector| Ok(HeapLex::new(signed(vector)?)))
    }

    /// Returns the instance whose cost for each priority vector is `cost`'s.
    fn instance<C: Cost>(&self, cost: impl Fn(&[u64]) -> Result<C, BuildError>) -> Result<Instance<C>, BuildError> {
        let mut builder = Instance::builder();
        for node in 0..self.node_count() {
            let costs = (0..self.options[node])
                .map(|option| cost(self.unary(node, option)))
                .collect::<Result<_, _>>()?;
            builder.add_node(costs)?;
        }
        for (index, edge) in self.edges.iter().enumerate() {
            let (rows, cols) = (self.options[edge.first], self.options[edge.second]);
            let costs = (0..rows)
                .flat_map(|row| (0..cols).map(move |col| (row, col)))
                .map(|(row, col)| cost(self.pairwise(index, row, col)))
                .collect::<Result<_, _>>()?;
            let matrix = builder.add_matrix(rows, cols, costs)?;
            builder.add_edge(NodeId::new(edge.first), NodeId::new(edge.second), matrix)?;
        }
        builder.build()
    }

    /// Returns the weight of each priority from `first` on, as [`layout`]
    /// describes.
    fn weights(&self, first: usize) -> Result<Vec<i128>, BuildError> {
        let spreads = self.spreads();
        let mut weights = vec![0; self.priority_count.saturating_sub(first)];
        let mut lower: i128 = 0;
        for (weight, &spread) in weights.iter_mut().zip(&spreads[first..]).rev() {
            *weight = lower.checked_add(1).ok_or(BuildError::CostRange)?;
            let reach = weight.checked_mul(spread).ok_or(BuildError::CostRange)?;
            lower = lower.checked_add(reach).ok_or(BuildError::CostRange)?;
        }
        Ok(weights)
    }

    /// Returns, for each priority, how far two complete assignments' totals
    /// can differ at most: the sum of each unary vector's and each edge's
    /// spread between its largest and smallest value.
    fn spreads(&self) -> Vec<i128> {
        let mut spreads = vec![0; self.priority_count];
        for node in 0..self.node_count() {
            let vectors = (0..self.options[node]).map(|option| self.unary(node, option));
            add_spread(&mut spreads, vectors);
        }
        for (index, edge) in self.edges.iter().enumerate() {
            let (rows, cols) = (self.options[edge.first], self.options[edge.second]);
            let vectors = (0..rows).flat_map(|row| (0..cols).map(move |col| self.pairwise(index, row, col)));
            add_spread(&mut spreads, vectors);
        }
        spreads
    }
}

/// Adds to each priority's spread the spread of one entry's `vectors`. The
/// sum stays far below `i128`'s range: each term is below 2^64.
fn add_spread<'a>(spreads: &mut [i128], vectors: impl Iterator<Item = &'a [u64]>) {
    let mut lowest = vec![u64::MAX; spreads.len()];
    let mut highest = vec![0; spreads.len()];
    for vector in vectors {
        for (priority, &value) in vector.iter().enumerate() {
            lowest[priority] = lowest[priority].min(value);
            highest[priority] = highest[priority].max(value);
        }
    }
    for (priority, spread) in spreads.iter_mut().enumerate() {
        *spread += i128::from(highest[priority].saturating_sub(lowest[priority]));
    }
}

/// Returns a priority vector as lexicographic components, or
/// [`BuildError::CostRange`] if a priority does not fit `i64`.
fn signed(vector: &[u64]) -> Result<Vec<i64>, BuildError> {
    vector
        .iter()
        .map(|&value| i64::try_from(value).map_err(|_| BuildError::CostRange))
        .collect()
}

/// Returns `total` as a finite `C`, or [`BuildError::CostRange`].
fn narrow<C: Cost + TryFrom<i128>>(total: i128) -> Result<C, BuildError> {
    C::try_from(total)
        .ok()
        .filter(|cost| !cost.is_infinite())
        .ok_or(BuildError::CostRange)
}

/// An op of the block.
struct BlockOp {
    options: usize,
    /// The position of the op's skip operand, if it has one.
    skip: Option<usize>,
}

/// A hub and the ops it feeds: `degree` ops `stride` apart from `offset`.
struct Hub {
    options: usize,
    offset: usize,
    stride: usize,
    degree: usize,
}

/// The kind of an edge, which picks its table.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum EdgeKind {
    /// From the op before this block position.
    Chain(usize),
    /// From the skip operand of this block position.
    Skip(usize),
    /// From the last op of a layer to the first of the next.
    Link,
    /// From the op at this block position to this hub.
    Hub { hub: usize, position: usize },
}

/// Returns every edge in the folded instance's order and the size of the
/// table library. The kinds of edge are numbered in order of first use, and
/// kind `k` uses table `k` modulo `tables`.
fn connect(block: &[BlockOp], layers: usize, hubs: &[Hub], tables: usize) -> (Vec<LayoutEdge>, usize) {
    let ops = layers * block.len();
    let tables = tables.max(1);
    let mut kinds: HashMap<EdgeKind, usize> = HashMap::new();
    let mut edges = Vec::new();
    let mut add = |first: usize, second: usize, kind: EdgeKind| {
        let next = kinds.len();
        let id = *kinds.entry(kind).or_insert(next);
        edges.push(LayoutEdge {
            first,
            second,
            table: id % tables,
        });
    };
    for layer in 0..layers {
        let start = layer * block.len();
        for (position, op) in block.iter().enumerate() {
            if position > 0 {
                add(start + position - 1, start + position, EdgeKind::Chain(position));
            } else if layer > 0 {
                add(start - 1, start, EdgeKind::Link);
            }
            if let Some(skip) = op.skip {
                add(start + skip, start + position, EdgeKind::Skip(position));
            }
        }
    }
    for (index, hub) in hubs.iter().enumerate() {
        for target in (0..hub.degree).map(|step| hub.offset + step * hub.stride) {
            let position = target % block.len();
            add(target, ops + index, EdgeKind::Hub { hub: index, position });
        }
    }
    let library_size = kinds.len().min(tables);
    (edges, library_size)
}

/// Draws the ops of the block. Single-option ops come in runs of one to
/// [`MAX_RUN`], each started with a quarter of `singleton_percent` chance at
/// an op outside a run, so they make up about `singleton_percent` of the ops.
fn draw_block(random: &mut SplitMix64, parameters: &Layout) -> Vec<BlockOp> {
    let mut run = 0;
    let mut block = Vec::with_capacity(parameters.block);
    for position in 0..parameters.block {
        if run == 0 && random.below(4 * 100) < u64::from(parameters.singleton_percent) {
            run = 1 + random.below(MAX_RUN as u64) as usize;
        }
        let options = if run > 0 {
            run -= 1;
            1
        } else {
            draw_options(random, parameters)
        };
        let skip = draw_skip(random, parameters.skip_percent, position);
        block.push(BlockOp { options, skip });
    }
    block
}

/// Draws the number of options of a node with more than one.
fn draw_options(random: &mut SplitMix64, parameters: &Layout) -> usize {
    let (low, high) = if random.below(2) == 0 {
        (parameters.min_options, parameters.median_options)
    } else {
        (parameters.median_options, parameters.max_options)
    };
    low + random.below(high.saturating_sub(low) as u64 + 1) as usize
}

fn draw_skip(random: &mut SplitMix64, percent: u32, position: usize) -> Option<usize> {
    if position < 2 || !is_chosen(random, percent) {
        return None;
    }
    let reach = (position - 1).min(SKIP_WINDOW);
    Some(position - 2 - random.below(reach as u64) as usize)
}

fn draw_hub(random: &mut SplitMix64, parameters: &Layout, ops: usize) -> Hub {
    let options = draw_options(random, parameters);
    let degree = parameters.hub_degree.min(ops);
    let stride = ops.checked_div(degree).unwrap_or(0);
    let offset = if stride == 0 {
        0
    } else {
        random.below(stride as u64) as usize
    };
    Hub {
        options,
        offset,
        stride,
        degree,
    }
}

/// Draws a `rows` × `cols` table, as [`layout`] describes.
fn draw_table(random: &mut SplitMix64, parameters: &Layout, rows: usize, cols: usize) -> Table {
    let width = 1 + parameters.priorities.len();
    let mut cells = vec![0; rows * cols * width];
    for cell in 1..rows * cols {
        cells[cell * width] = u64::from(is_chosen(random, parameters.violation_percent));
    }
    draw_priorities(random, parameters, &mut cells, rows * cols);
    Table { cols, cells }
}

/// Draws the unary vectors of a node with `options` options.
fn draw_unary(random: &mut SplitMix64, parameters: &Layout, options: usize) -> Vec<u64> {
    let mut vectors = vec![0; options * (1 + parameters.priorities.len())];
    draw_priorities(random, parameters, &mut vectors, options);
    vectors
}

/// Draws the priorities after violations into each of the `entries` vectors
/// that `values` holds, each priority at its place in the parameters' order.
fn draw_priorities(random: &mut SplitMix64, parameters: &Layout, values: &mut [u64], entries: usize) {
    let count = parameters.priorities.len();
    for (index, priority) in parameters.priorities.iter().enumerate() {
        let slot = match parameters.order {
            PriorityOrder::Listed => 1 + index,
            PriorityOrder::Reversed => count - index,
        };
        if is_chosen(random, priority.percent) {
            for entry in 0..entries {
                values[entry * (1 + count) + slot] = draw_value(random, priority.max);
            }
        }
    }
}

fn draw_value(random: &mut SplitMix64, max: u64) -> u64 {
    match max.checked_add(1) {
        Some(bound) => random.below(bound),
        None => random.next_u64(),
    }
}

fn is_chosen(random: &mut SplitMix64, percent: u32) -> bool {
    random.below(100) < u64::from(percent)
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use campion_core::SolutionChecker;

    use super::*;

    /// Two layers of three ops and a hub of degree two: at most 3^7
    /// assignments, few enough to enumerate.
    fn tiny() -> Layout {
        Layout {
            layers: 2,
            block: 3,
            skip_percent: 100,
            singleton_percent: 30,
            min_options: 2,
            median_options: 2,
            max_options: 3,
            hubs: 1,
            hub_degree: 2,
            tables: 4,
            violation_percent: 36,
            priorities: vec![Priority { max: 3, percent: 100 }, Priority { max: 2, percent: 50 }],
            order: PriorityOrder::Listed,
        }
    }

    fn pbqp_file(instance: &Instance<i64>) -> String {
        let mut file = Vec::new();
        crate::formats::pbqp::write(instance, &mut file).unwrap();
        String::from_utf8(file).unwrap()
    }

    #[test]
    fn a_seed_repeats_its_layout_instance() {
        let parameters = Layout::default();
        assert_eq!(layout_priorities(&parameters, 7), layout_priorities(&parameters, 7));
        assert_ne!(layout_priorities(&parameters, 7), layout_priorities(&parameters, 8));
        let folded = |seed| layout::<i64>(&tiny(), Encoding::Full, seed).unwrap();
        assert_eq!(folded(7), folded(7));
    }

    #[test]
    fn a_fixed_seed_gives_a_pinned_layout_instance_per_encoding() {
        // Node 2 has one option. The weights are 243, 9 and 1, so each cell
        // of 243 is a violation, which the feasible encoding forbids.
        let full = "\
pbqp 1
cost int
nodes 7
matrices 4
edges 9
node 0 18 1
node 1 0 28
node 2 27
node 3 18 1
node 4 0 28
node 5 27
node 6 9 27 0
matrix m0 2 2
0 0
243 18
matrix m1 2 1
11
9
matrix m2 2 1
27
243
matrix m3 2 3
0 0 0
243 18 243
edge 0 1 m0
edge 1 2 m1
edge 0 2 m2
edge 2 3 inline 20 20
edge 3 4 m0
edge 4 5 m1
edge 3 5 m2
edge 0 6 m3
edge 3 6 m3
";
        let feasible = full.replace("243", "inf");
        for (encoding, expected) in [(Encoding::Full, full), (Encoding::Feasible, &feasible)] {
            let file = pbqp_file(&layout(&tiny(), encoding, 6).unwrap());
            assert_eq!(file, expected, "{encoding:?}");
        }
    }

    fn degrees(priorities: &LayoutPriorities) -> Vec<usize> {
        let mut degrees = vec![0; priorities.node_count()];
        for edge in priorities.edges() {
            degrees[edge.first] += 1;
            degrees[edge.second] += 1;
        }
        degrees
    }

    /// Returns the share, in percent, of the pairwise cells that carry a
    /// violation, over every edge.
    fn violating_percent(priorities: &LayoutPriorities) -> f64 {
        let (mut cells, mut violating) = (0, 0);
        for (index, edge) in priorities.edges().iter().enumerate() {
            for row in 0..priorities.options(edge.first) {
                for col in 0..priorities.options(edge.second) {
                    cells += 1;
                    violating += usize::from(priorities.pairwise(index, row, col)[0] > 0);
                }
            }
        }
        100.0 * violating as f64 / cells as f64
    }

    #[test]
    fn the_orders_compare_the_same_draws_in_reverse() {
        let order = |order| layout_priorities(&Layout { order, ..tiny() }, 6);
        let (listed, reversed) = (order(PriorityOrder::Listed), order(PriorityOrder::Reversed));
        let is_reversed = |a: &[u64], b: &[u64]| a[0] == b[0] && a[1..].iter().eq(b[1..].iter().rev());
        for node in 0..listed.node_count() {
            for option in 0..listed.options(node) {
                assert!(is_reversed(listed.unary(node, option), reversed.unary(node, option)));
            }
        }
        for (index, edge) in listed.edges().iter().enumerate() {
            for row in 0..listed.options(edge.first) {
                for col in 0..listed.options(edge.second) {
                    assert!(is_reversed(
                        listed.pairwise(index, row, col),
                        reversed.pairwise(index, row, col)
                    ));
                }
            }
        }
    }

    #[test]
    fn default_parameters_give_the_reported_structure() {
        let parameters = Layout::default();
        for seed in 1..=5 {
            let priorities = layout_priorities(&parameters, seed);
            let mut domains: Vec<usize> = (0..priorities.node_count())
                .map(|node| priorities.options(node))
                .filter(|&options| options > 1)
                .collect();
            domains.sort_unstable();
            assert!((6..=12).contains(&domains[domains.len() / 2]), "median at seed {seed}");
            assert_eq!(domains[0], 2, "seed {seed}");
            assert!((56..=64).contains(domains.last().unwrap()), "seed {seed}");

            let degrees = degrees(&priorities);
            let two = degrees.iter().filter(|&&degree| degree == 2).count();
            let share = 100.0 * two as f64 / degrees.len() as f64;
            assert!((80.0..=90.0).contains(&share), "degree-2 share {share} at seed {seed}");
            let ops = parameters.layers * parameters.block;
            assert_eq!(degrees[ops..], [64; 3], "seed {seed}");

            assert_eq!(priorities.table_count(), parameters.tables, "seed {seed}");
            assert!(priorities.edges().iter().all(|edge| edge.table < parameters.tables));
            let violating = violating_percent(&priorities);
            assert!(
                (33.0..=39.0).contains(&violating),
                "violating share {violating} at seed {seed}"
            );
        }
    }

    /// Returns the sizes of the connected components that remain once the
    /// single-option nodes are fixed, largest first.
    fn components_without_singletons(priorities: &LayoutPriorities) -> Vec<usize> {
        fn root(parent: &mut [usize], mut node: usize) -> usize {
            while parent[node] != node {
                parent[node] = parent[parent[node]];
                node = parent[node];
            }
            node
        }
        let mut parent: Vec<usize> = (0..priorities.node_count()).collect();
        for edge in priorities.edges() {
            if priorities.options(edge.first) > 1 && priorities.options(edge.second) > 1 {
                let (a, b) = (root(&mut parent, edge.first), root(&mut parent, edge.second));
                parent[a] = b;
            }
        }
        let mut sizes = HashMap::new();
        for node in (0..priorities.node_count()).filter(|&node| priorities.options(node) > 1) {
            *sizes.entry(root(&mut parent, node)).or_insert(0) += 1;
        }
        let mut sizes: Vec<usize> = sizes.into_values().collect();
        sizes.sort_unstable_by(|a, b| b.cmp(a));
        sizes
    }

    #[test]
    fn fixing_single_option_nodes_leaves_several_components() {
        let sizes = components_without_singletons(&layout_priorities(&Layout::default(), 3));
        let total: usize = sizes.iter().sum();
        assert!(sizes.len() >= 3, "{sizes:?}");
        assert!(2 * sizes[0] > total, "one component holds most nodes: {sizes:?}");
    }

    /// Returns every assignment of the instance, with its total priority
    /// vector and its folded cost, or `None` if the fold forbids it.
    fn enumerate(priorities: &LayoutPriorities, instance: &Instance<i64>) -> Vec<(Vec<u64>, Option<i64>)> {
        let count = priorities.node_count();
        let mut assignment = vec![0; count];
        let mut results = Vec::new();
        loop {
            let mut total = vec![0; priorities.priority_count()];
            let mut add = |vector: &[u64]| total.iter_mut().zip(vector).for_each(|(sum, value)| *sum += value);
            for (node, &option) in assignment.iter().enumerate() {
                add(priorities.unary(node, option));
            }
            for (index, edge) in priorities.edges().iter().enumerate() {
                add(priorities.pairwise(index, assignment[edge.first], assignment[edge.second]));
            }
            results.push((total, instance.recompute_cost(&assignment).ok()));

            let Some(node) = (0..count).find(|&node| assignment[node] + 1 < priorities.options(node)) else {
                return results;
            };
            assignment[node] += 1;
            assignment[..node].fill(0);
        }
    }

    /// Checks that sorting by priority vector sorts the costs, with equal
    /// vectors at equal costs and smaller vectors at smaller costs.
    fn assert_same_order(mut pairs: Vec<(Vec<u64>, i64)>) {
        pairs.sort();
        for window in pairs.windows(2) {
            let ((a, cost_a), (b, cost_b)) = (&window[0], &window[1]);
            if a == b {
                assert_eq!(cost_a, cost_b, "{a:?}");
            } else {
                assert!(cost_a < cost_b, "{a:?} at {cost_a} and {b:?} at {cost_b}");
            }
        }
    }

    /// The tiny parameters in each priority order, with each seed.
    fn tiny_cases() -> impl Iterator<Item = (Layout, u64)> {
        let orders = [PriorityOrder::Listed, PriorityOrder::Reversed];
        (0..30).flat_map(move |seed| orders.map(|order| (Layout { order, ..tiny() }, seed)))
    }

    #[test]
    fn the_full_encoding_orders_assignments_by_their_priority_vectors() {
        for (parameters, seed) in tiny_cases() {
            let priorities = layout_priorities(&parameters, seed);
            let instance = priorities.fold::<i64>(Encoding::Full).unwrap();
            let pairs = enumerate(&priorities, &instance)
                .into_iter()
                .map(|(total, cost)| (total, cost.expect("the full encoding forbids nothing")))
                .collect();
            assert_same_order(pairs);
        }
    }

    #[test]
    fn the_feasible_encoding_forbids_exactly_the_violating_assignments() {
        let mut forbidden = 0;
        for (parameters, seed) in tiny_cases() {
            let priorities = layout_priorities(&parameters, seed);
            let instance = priorities.fold::<i64>(Encoding::Feasible).unwrap();
            let mut allowed = Vec::new();
            for (total, cost) in enumerate(&priorities, &instance) {
                assert_eq!(cost.is_none(), total[0] > 0, "{total:?} at seed {seed}");
                match cost {
                    Some(cost) => allowed.push((total[1..].to_vec(), cost)),
                    None => forbidden += 1,
                }
            }
            assert_same_order(allowed);
        }
        assert!(forbidden > 0);
    }

    #[test]
    fn the_generic_fold_of_the_lex_encoding_is_the_full_encoding() {
        let cases = tiny_cases().chain([(Layout::default(), 3)]);
        for (parameters, seed) in cases {
            let lex = layout_lex::<8>(&parameters, seed).unwrap();
            let full = layout::<i128>(&parameters, Encoding::Full, seed).unwrap();
            assert_eq!(crate::lex::fold(&lex).unwrap(), full, "seed {seed}");
        }
    }

    #[test]
    #[should_panic(expected = "3 priorities need a lexicographic width of at least 3, not 2")]
    fn the_lex_encoding_needs_room_for_every_priority() {
        let _ = layout_lex::<2>(&tiny(), 1);
    }

    #[test]
    fn overflowing_folds_are_range_errors() {
        let huge = Priority {
            max: u64::MAX,
            percent: 100,
        };
        let one = Layout {
            priorities: vec![huge],
            ..tiny()
        };
        let many = Layout {
            priorities: vec![huge; 3],
            ..tiny()
        };
        for encoding in [Encoding::Full, Encoding::Feasible] {
            assert_eq!(
                layout::<i64>(&one, encoding, 4),
                Err(BuildError::CostRange),
                "narrowing"
            );
            assert_eq!(layout::<i64>(&many, encoding, 4), Err(BuildError::CostRange), "weights");
        }
        assert_eq!(narrow::<i64>(i128::from(i64::MAX - 1)), Ok(i64::MAX - 1));
        assert_eq!(narrow::<i64>(i128::from(i64::MAX)), Err(BuildError::CostRange));
        assert_eq!(narrow::<i64>(i128::from(i64::MAX) + 1), Err(BuildError::CostRange));
    }
}
