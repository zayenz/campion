//! Seeded instance generators, shared by tests and benchmarks.
//!
//! [`uniform`] draws every cost independently, [`regalloc`] and [`isel`]
//! build instances shaped like PBQP register allocation and instruction
//! selection, and [`grid`] builds pairwise Markov random fields on a grid.
//!
//! The same parameters and seed give the same instance on every platform and
//! in every release, because the generators carry their own small random
//! number generator rather than depend on a library's stream.
//!
//! ```
//! use campion_pbqp::generators::{Uniform, uniform};
//!
//! let parameters = Uniform {
//!     nodes: 6,
//!     max_options: 4,
//!     edge_percent: 50,
//!     forbidden_percent: 10,
//!     max_magnitude: 100,
//! };
//! let instance = uniform(&parameters, 42, |draw| draw)?;
//! assert_eq!(instance.node_count(), 6);
//! assert_eq!(instance, uniform(&parameters, 42, |draw| draw)?);
//! # Ok::<(), campion_pbqp::BuildError>(())
//! ```

use campion_core::Cost;

use crate::builder::BuildError;
use crate::model::{Instance, NodeId};

/// The parameters of [`uniform`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Uniform {
    /// The number of nodes.
    pub nodes: usize,
    /// The largest domain. Each node draws its domain size from one to this.
    pub max_options: usize,
    /// The chance, in percent, that a pair of nodes has an edge.
    pub edge_percent: u32,
    /// The chance, in percent, that a cost is forbidden.
    pub forbidden_percent: u32,
    /// The largest absolute value of a draw.
    pub max_magnitude: u32,
}

/// Generates an instance with independent, uniformly drawn costs.
///
/// Each finite cost is `to_cost` of an integer draw between `-max_magnitude`
/// and `max_magnitude`. The choice of `to_cost` sets the cost type and scale.
/// An `f64` scale such as `draw / 8.0` keeps every sum exact, and one such as
/// `draw / 10.0` exercises rounding.
///
/// Returns the builder's error if the parameters give an unusable instance,
/// such as [`BuildError::EmptyDomain`] when `max_options` is zero.
pub fn uniform<C: Cost>(
    parameters: &Uniform,
    seed: u64,
    to_cost: impl Fn(i64) -> C,
) -> Result<Instance<C>, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let draw_costs = |random: &mut SplitMix64, count: usize| -> Vec<C> {
        (0..count)
            .map(|_| {
                if random.is_chosen(parameters.forbidden_percent) {
                    C::INFINITY
                } else {
                    to_cost(random.magnitude_up_to(parameters.max_magnitude))
                }
            })
            .collect()
    };

    let mut builder = Instance::builder();
    let mut domain_sizes = Vec::with_capacity(parameters.nodes);
    for _ in 0..parameters.nodes {
        let domain_size = random.domain_size_up_to(parameters.max_options);
        domain_sizes.push(domain_size);
        builder.add_node(draw_costs(&mut random, domain_size))?;
    }
    for first in 0..parameters.nodes {
        for second in first + 1..parameters.nodes {
            if !random.is_chosen(parameters.edge_percent) {
                continue;
            }
            let (rows, cols) = (domain_sizes[first], domain_sizes[second]);
            let matrix = builder.add_matrix(rows, cols, draw_costs(&mut random, rows * cols))?;
            builder.add_edge(NodeId::new(first), NodeId::new(second), matrix)?;
        }
    }
    builder.build()
}

/// The parameters of [`regalloc`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Regalloc {
    /// The number of nodes, one per live range.
    pub nodes: usize,
    /// The length of the program, at least one. Each live range starts at a
    /// point below this.
    pub program_points: u32,
    /// The longest live range, in points. Each one is at least one point long.
    pub max_live_range: u32,
    /// The number of double registers. Each aliases two single registers.
    pub registers: usize,
    /// The chance, in percent, that a node is of the single class.
    pub single_percent: u32,
    /// The chance, in percent, that a node can be rematerialised.
    pub remat_percent: u32,
    /// The chance, in percent, that two nodes of one class that do not
    /// interfere are joined by a copy.
    pub coalesce_percent: u32,
    /// The largest spill cost and coalescing benefit, at least one.
    pub max_cost: u32,
}

/// Generates an instance shaped like PBQP register allocation, as LLVM builds
/// it.
///
/// Each node is a live range: an interval of program points, of the double
/// class `d0, d1, ...` or the single class `s0, s1, ...`, where `dr` aliases
/// `s(2r)` and `s(2r+1)`. Option 0, labelled `spill`, costs a draw from one to
/// `max_cost`. The registers of the node's class follow at cost zero, and a node
/// that can be rematerialised ends with a `remat` option that costs less than
/// spilling.
///
/// Two nodes whose live ranges overlap interfere: their edge forbids the same
/// or aliasing registers with infinity and costs zero elsewhere. Interval
/// graphs are chordal, so the edges that contain infinity form a chordal graph.
/// Two nodes of one class that do not interfere may be joined by a copy, whose
/// edge gives equal registers a negative cost of at most `max_cost`. Spilling
/// every node is always allowed, so every instance is feasible.
///
/// Each cost is `to_cost` of an integer draw, as in [`uniform`].
pub fn regalloc<C: Cost>(
    parameters: &Regalloc,
    seed: u64,
    to_cost: impl Fn(i64) -> C,
) -> Result<Instance<C>, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let max_cost = u64::from(parameters.max_cost.max(1));

    let mut builder = Instance::builder();
    let mut live_ranges = Vec::with_capacity(parameters.nodes);
    for index in 0..parameters.nodes {
        let class = if random.is_chosen(parameters.single_percent) {
            RegisterClass::Single
        } else {
            RegisterClass::Double
        };
        let start = random.below(u64::from(parameters.program_points.max(1)));
        let end = start + 1 + random.below(u64::from(parameters.max_live_range.max(1)));
        let spill = 1 + random.below(max_cost);
        let registers = class.registers(parameters.registers);

        let mut costs = vec![to_cost(spill as i64)];
        costs.resize(1 + registers, to_cost(0));
        let mut labels = vec!["spill".to_owned()];
        labels.extend((0..registers).map(|register| class.label(register)));
        if random.is_chosen(parameters.remat_percent) {
            costs.push(to_cost(random.below(spill) as i64));
            labels.push("remat".to_owned());
        }
        let options = costs.len();
        let node = builder.add_node(costs)?;
        builder.label_node(node, format!("v{index}"))?;
        builder.label_options(node, labels)?;
        live_ranges.push(LiveRange {
            start,
            end,
            class,
            registers,
            options,
        });
    }

    for (first, a) in live_ranges.iter().enumerate() {
        for (second, b) in live_ranges.iter().enumerate().skip(first + 1) {
            let costs = if a.start < b.end && b.start < a.end {
                a.option_pairs(b)
                    .map(|pair| match pair {
                        (Some(x), Some(y)) if a.class.aliases(x, b.class, y) => C::INFINITY,
                        _ => to_cost(0),
                    })
                    .collect()
            } else if a.class == b.class && random.is_chosen(parameters.coalesce_percent) {
                let benefit = to_cost(-1 - random.below(max_cost) as i64);
                a.option_pairs(b)
                    .map(|pair| match pair {
                        (Some(x), Some(y)) if x == y => benefit,
                        _ => to_cost(0),
                    })
                    .collect()
            } else {
                continue;
            };
            let matrix = builder.add_matrix(a.options, b.options, costs)?;
            builder.add_edge(NodeId::new(first), NodeId::new(second), matrix)?;
        }
    }
    builder.build()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RegisterClass {
    Double,
    Single,
}

impl RegisterClass {
    fn registers(self, doubles: usize) -> usize {
        match self {
            Self::Double => doubles,
            Self::Single => 2 * doubles,
        }
    }

    fn label(self, register: usize) -> String {
        match self {
            Self::Double => format!("d{register}"),
            Self::Single => format!("s{register}"),
        }
    }

    /// Returns the single registers that `register` occupies, as a range.
    fn singles(self, register: usize) -> std::ops::Range<usize> {
        match self {
            Self::Double => 2 * register..2 * register + 2,
            Self::Single => register..register + 1,
        }
    }

    fn aliases(self, register: usize, other: Self, other_register: usize) -> bool {
        let (mine, theirs) = (self.singles(register), other.singles(other_register));
        mine.start < theirs.end && theirs.start < mine.end
    }
}

struct LiveRange {
    start: u64,
    end: u64,
    class: RegisterClass,
    registers: usize,
    options: usize,
}

impl LiveRange {
    /// Returns the register of `option`, or `None` for `spill` and `remat`.
    fn register(&self, option: usize) -> Option<usize> {
        (1..=self.registers).contains(&option).then(|| option - 1)
    }

    /// Returns the registers of each pair of options of `self` and `other`, in
    /// row-major order.
    fn option_pairs<'a>(&'a self, other: &'a Self) -> impl Iterator<Item = (Option<usize>, Option<usize>)> + 'a {
        (0..self.options)
            .flat_map(move |row| (0..other.options).map(move |col| (self.register(row), other.register(col))))
    }
}

/// The parameters of [`grid`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Grid {
    /// The number of columns.
    pub width: usize,
    /// The number of rows.
    pub height: usize,
    /// The number of labels, which is every node's domain size.
    pub labels: usize,
    /// The largest unary cost and pairwise weight, at least one.
    pub max_cost: u32,
    /// The cost of each pair of labels on an edge.
    pub pairwise: Pairwise,
}

/// The pairwise term of [`grid`]. Potts and truncated linear multiply a
/// distance between labels by a weight that each edge draws from one to
/// `max_cost`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pairwise {
    /// Costs the weight when the labels differ and zero when they are equal.
    Potts,
    /// Costs the weight times the difference of the labels, capped at
    /// `truncation`.
    TruncatedLinear {
        /// The largest difference that adds to the cost.
        truncation: usize,
    },
    /// Costs an independent draw from zero to `max_cost` for each pair of
    /// labels.
    Random,
}

/// Generates a pairwise Markov random field on a `width` × `height` grid of
/// nodes with four neighbours each.
///
/// The node in row `r` and column `c` is node `r * width + c`, and every
/// node has `labels` options with costs drawn from zero to `max_cost`. Each
/// node has an edge to the node on its right and the node below it, in node
/// order, whose matrix follows `pairwise`. Grids have small pathwidth, so
/// for few labels the instances suit dynamic programming.
///
/// Each cost is `to_cost` of an integer draw, as in [`uniform`]. Returns
/// [`BuildError::EmptyDomain`] if the grid has a node and `labels` is zero.
pub fn grid<C: Cost>(parameters: &Grid, seed: u64, to_cost: impl Fn(i64) -> C) -> Result<Instance<C>, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let Grid {
        width,
        height,
        labels,
        pairwise,
        ..
    } = *parameters;
    let max_cost = u64::from(parameters.max_cost.max(1));

    let mut builder = Instance::builder();
    for _ in 0..width * height {
        let costs = (0..labels)
            .map(|_| to_cost(random.below(max_cost + 1) as i64))
            .collect();
        builder.add_node(costs)?;
    }
    for row in 0..height {
        for col in 0..width {
            let node = row * width + col;
            let right = (col + 1 < width).then_some(node + 1);
            let below = (row + 1 < height).then_some(node + width);
            for neighbour in [right, below].into_iter().flatten() {
                let costs = pairwise.costs(labels, max_cost, &mut random).map(&to_cost).collect();
                let matrix = builder.add_matrix(labels, labels, costs)?;
                builder.add_edge(NodeId::new(node), NodeId::new(neighbour), matrix)?;
            }
        }
    }
    builder.build()
}

impl Pairwise {
    /// Draws the costs of one edge's `labels` × `labels` matrix, in row-major
    /// order.
    fn costs(self, labels: usize, max_cost: u64, random: &mut SplitMix64) -> impl Iterator<Item = i64> + '_ {
        let weight = match self {
            Self::Potts | Self::TruncatedLinear { .. } => 1 + random.below(max_cost) as i64,
            Self::Random => 0,
        };
        let pairs = (0..labels).flat_map(move |a| (0..labels).map(move |b| (a, b)));
        pairs.map(move |(a, b)| match self {
            Self::Potts => weight * i64::from(a != b),
            Self::TruncatedLinear { truncation } => weight * a.abs_diff(b).min(truncation) as i64,
            Self::Random => random.below(max_cost + 1) as i64,
        })
    }
}

/// The parameters of [`isel`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Isel {
    /// The number of nodes, one per IR operation.
    pub nodes: usize,
    /// The number of value kinds, at least one.
    pub kinds: usize,
    /// The most specific patterns of a node. Each node draws from one to this.
    pub max_patterns: usize,
    /// The most operands of a node. Each node draws up to this many.
    pub max_operands: usize,
    /// The chance, in percent, that a value of one kind can be converted to
    /// another kind.
    pub convertible_percent: u32,
    /// The largest pattern and conversion cost, at least one.
    pub max_cost: u32,
}

/// Generates an instance shaped like PBQP instruction selection over a DAG.
///
/// Each node is an IR operation, labelled `n0, n1, ...`, whose operands are
/// distinct earlier nodes, so the edges form a DAG over node order. Each
/// option is a pattern that covers the operation. Option 0, labelled
/// `generic`, accepts and produces any kind and costs more than `max_cost`.
/// The specific patterns follow, each with a cost from zero to `max_cost`, a
/// result kind and a kind for each operand, in producer order. The label
/// `k1(k0,k2)` names a pattern that produces kind 1 from operands of kinds 0
/// and 2.
///
/// Each producer has an edge to its consumer, whose matrix prices the
/// producer's result kind against the operand kind the consumer expects:
/// zero when they are equal or either pattern is generic, the conversion cost
/// when the instance can convert one kind to the other, and infinity
/// otherwise. Each ordered pair of different kinds is convertible, at a cost
/// from one to `max_cost`, with `convertible_percent` chance. Choosing every
/// generic pattern is always allowed, so every instance is feasible.
///
/// Each cost is `to_cost` of an integer draw, as in [`uniform`].
pub fn isel<C: Cost>(parameters: &Isel, seed: u64, to_cost: impl Fn(i64) -> C) -> Result<Instance<C>, BuildError> {
    let mut random = SplitMix64 { state: seed };
    let kinds = parameters.kinds.max(1);
    let max_cost = u64::from(parameters.max_cost.max(1));

    let conversions: Vec<Option<i64>> = (0..kinds * kinds)
        .map(|pair| {
            let convertible = pair / kinds != pair % kinds && random.is_chosen(parameters.convertible_percent);
            convertible.then(|| 1 + random.below(max_cost) as i64)
        })
        .collect();
    let edge_cost = |result: Option<usize>, operand: Option<usize>| match (result, operand) {
        (Some(result), Some(operand)) if result != operand => {
            conversions[result * kinds + operand].map_or(C::INFINITY, &to_cost)
        }
        _ => to_cost(0),
    };

    let mut builder = Instance::builder();
    let mut results: Vec<Vec<Option<usize>>> = Vec::with_capacity(parameters.nodes);
    for index in 0..parameters.nodes {
        let operand_count = random.below(parameters.max_operands.min(index) as u64 + 1);
        let mut producers: Vec<usize> = (0..operand_count)
            .map(|_| random.below(index as u64) as usize)
            .collect();
        producers.sort_unstable();
        producers.dedup();

        let generic = Pattern {
            result: None,
            operands: vec![None; producers.len()],
        };
        let mut patterns = vec![generic];
        let mut costs = vec![to_cost((max_cost + 1 + random.below(max_cost)) as i64)];
        for _ in 0..random.domain_size_up_to(parameters.max_patterns) {
            patterns.push(Pattern {
                result: Some(random.below(kinds as u64) as usize),
                operands: producers
                    .iter()
                    .map(|_| Some(random.below(kinds as u64) as usize))
                    .collect(),
            });
            costs.push(to_cost(random.below(max_cost + 1) as i64));
        }
        let node = builder.add_node(costs)?;
        builder.label_node(node, format!("n{index}"))?;
        builder.label_options(node, patterns.iter().map(Pattern::label).collect())?;

        for (slot, &producer) in producers.iter().enumerate() {
            let produced = &results[producer];
            let costs = produced
                .iter()
                .flat_map(|&result| patterns.iter().map(move |pattern| (result, pattern.operands[slot])))
                .map(|(result, operand)| edge_cost(result, operand))
                .collect();
            let matrix = builder.add_matrix(produced.len(), patterns.len(), costs)?;
            builder.add_edge(NodeId::new(producer), node, matrix)?;
        }
        results.push(patterns.into_iter().map(|pattern| pattern.result).collect());
    }
    builder.build()
}

/// An option of [`isel`]: its result kind and the kind of each operand, where
/// `None` is the generic pattern's any kind.
struct Pattern {
    result: Option<usize>,
    operands: Vec<Option<usize>>,
}

impl Pattern {
    fn label(&self) -> String {
        let Some(result) = self.result else {
            return "generic".to_owned();
        };
        let operands: Vec<String> = self.operands.iter().flatten().map(|kind| format!("k{kind}")).collect();
        format!("k{result}({})", operands.join(","))
    }
}

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014).
struct SplitMix64 {
    state: u64,
}

impl SplitMix64 {
    fn next(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut mixed = self.state;
        mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        mixed ^ (mixed >> 31)
    }

    /// Returns a value below `bound`. The modulo bias is far too small to
    /// matter for the bounds that generators use.
    fn below(&mut self, bound: u64) -> u64 {
        self.next() % bound
    }

    fn is_chosen(&mut self, percent: u32) -> bool {
        self.below(100) < u64::from(percent)
    }

    /// Returns a size from one to `max`, or zero if `max` is zero.
    fn domain_size_up_to(&mut self, max: usize) -> usize {
        if max == 0 {
            return 0;
        }
        self.below(max as u64) as usize + 1
    }

    fn magnitude_up_to(&mut self, max: u32) -> i64 {
        let max = i64::from(max);
        self.below(2 * max as u64 + 1) as i64 - max
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SMALL: Uniform = Uniform {
        nodes: 5,
        max_options: 3,
        edge_percent: 50,
        forbidden_percent: 20,
        max_magnitude: 9,
    };

    #[test]
    fn a_seed_repeats_its_instance() {
        let draw = |draw| draw;
        assert_eq!(uniform(&SMALL, 7, draw), uniform(&SMALL, 7, draw));
        assert_ne!(uniform(&SMALL, 7, draw), uniform(&SMALL, 8, draw));
    }

    #[test]
    fn the_random_stream_is_stable() {
        let mut random = SplitMix64 { state: 1234567 };
        assert_eq!(random.next(), 6457827717110365317);
        assert_eq!(random.next(), 3203168211198807973);
    }

    #[test]
    fn parameters_bound_the_instance() {
        let instance = uniform(&SMALL, 3, |draw| draw).unwrap();
        assert_eq!(instance.node_count(), 5);
        for node in instance.nodes() {
            let costs = instance.vector(node.original_costs());
            assert!((1..=3).contains(&costs.len()));
            assert!(costs.iter().all(|&cost| cost == i64::MAX || cost.abs() <= 9));
        }
    }

    #[test]
    fn percentages_reach_their_extremes() {
        let complete = Uniform {
            edge_percent: 100,
            forbidden_percent: 0,
            ..SMALL
        };
        let instance = uniform(&complete, 3, |draw| draw).unwrap();
        assert_eq!(instance.edge_count(), 10);
        assert!(instance.nodes().iter().all(|node| {
            let costs = instance.vector(node.original_costs());
            costs.iter().all(|&cost| cost != i64::MAX)
        }));

        let forbidden = Uniform {
            edge_percent: 0,
            forbidden_percent: 100,
            ..SMALL
        };
        let instance = uniform(&forbidden, 3, |draw| draw).unwrap();
        assert_eq!(instance.edge_count(), 0);
    }

    #[test]
    fn no_options_is_a_builder_error() {
        let empty = Uniform {
            max_options: 0,
            ..SMALL
        };
        assert_eq!(uniform(&empty, 3, |draw| draw), Err(BuildError::EmptyDomain));
    }

    const REGALLOC: Regalloc = Regalloc {
        nodes: 12,
        program_points: 20,
        max_live_range: 6,
        registers: 2,
        single_percent: 50,
        remat_percent: 30,
        coalesce_percent: 30,
        max_cost: 50,
    };

    fn regalloc_instances() -> Vec<Instance<i64>> {
        (0..20)
            .map(|seed| regalloc(&REGALLOC, seed, |draw| draw).unwrap())
            .collect()
    }

    fn labels(instance: &Instance<i64>, node: NodeId) -> &[String] {
        instance.node(node).option_labels().unwrap()
    }

    /// Returns the single registers that an option occupies, read from its
    /// label, or `None` for `spill` and `remat`.
    fn singles(label: &str) -> Option<std::ops::Range<usize>> {
        let register: usize = label[1..].parse().ok()?;
        match &label[..1] {
            "d" => Some(2 * register..2 * register + 2),
            "s" => Some(register..register + 1),
            _ => None,
        }
    }

    fn is_forbidding(instance: &Instance<i64>, edge: &crate::model::Edge) -> bool {
        instance.matrix(edge.original_matrix()).costs().contains(&i64::MAX)
    }

    /// Checks chordality by maximum cardinality search: the graph is chordal
    /// exactly when the earlier-visited neighbours of each node, other than
    /// the latest of them, are all adjacent to that latest one.
    fn is_chordal(adjacent: &[Vec<bool>]) -> bool {
        let count = adjacent.len();
        let mut weight = vec![0; count];
        let mut order = Vec::with_capacity(count);
        for _ in 0..count {
            let next = (0..count)
                .filter(|node| !order.contains(node))
                .max_by_key(|&node| weight[node])
                .unwrap();
            order.push(next);
            for node in 0..count {
                weight[node] += usize::from(adjacent[next][node]);
            }
        }
        order.iter().enumerate().all(|(position, &node)| {
            let earlier: Vec<usize> = order[..position]
                .iter()
                .copied()
                .filter(|&other| adjacent[node][other])
                .collect();
            earlier
                .split_last()
                .is_none_or(|(&latest, others)| others.iter().all(|&other| adjacent[latest][other]))
        })
    }

    #[test]
    fn a_seed_repeats_its_regalloc_instance() {
        let draw = |draw| draw;
        assert_eq!(regalloc(&REGALLOC, 7, draw), regalloc(&REGALLOC, 7, draw));
        assert_ne!(regalloc(&REGALLOC, 7, draw), regalloc(&REGALLOC, 8, draw));
    }

    #[test]
    fn a_fixed_seed_gives_a_pinned_regalloc_instance() {
        let tiny = Regalloc {
            nodes: 4,
            program_points: 6,
            max_live_range: 3,
            registers: 1,
            single_percent: 50,
            remat_percent: 50,
            coalesce_percent: 100,
            max_cost: 9,
        };
        let mut file = Vec::new();
        crate::formats::pbqp::write(&regalloc(&tiny, 3, |draw| draw).unwrap(), &mut file).unwrap();
        let expected = "\
pbqp 1
cost int
nodes 4
matrices 0
edges 3
node 0 \"v0\" 6 0 \"spill\" \"d0\"
node 1 \"v1\" 6 0 0 0 \"spill\" \"s0\" \"s1\" \"remat\"
node 2 \"v2\" 5 0 0 \"spill\" \"s0\" \"s1\"
node 3 \"v3\" 5 0 1 \"spill\" \"d0\" \"remat\"
edge 0 3 inline 0 0 0 0 inf 0
edge 1 2 inline 0 0 0 0 -5 0 0 0 -5 0 0 0
edge 1 3 inline 0 0 0 0 inf 0 0 inf 0 0 0 0
";
        assert_eq!(String::from_utf8(file).unwrap(), expected);
    }

    #[test]
    fn forbidding_edges_form_a_chordal_graph() {
        let square = [[0, 1], [1, 2], [2, 3], [3, 0]];
        let mut adjacent = vec![vec![false; 4]; 4];
        for [a, b] in square {
            (adjacent[a][b], adjacent[b][a]) = (true, true);
        }
        assert!(!is_chordal(&adjacent), "the check must reject a chordless cycle");

        let mut forbidding = 0;
        for instance in regalloc_instances() {
            let mut adjacent = vec![vec![false; instance.node_count()]; instance.node_count()];
            for edge in instance.edges().iter().filter(|edge| is_forbidding(&instance, edge)) {
                let (a, b) = (edge.first().index(), edge.second().index());
                (adjacent[a][b], adjacent[b][a]) = (true, true);
                forbidding += 1;
            }
            assert!(is_chordal(&adjacent));
        }
        assert!(forbidding > 100);
    }

    #[test]
    fn spilling_every_node_is_allowed() {
        for instance in regalloc_instances() {
            for (index, node) in instance.nodes().iter().enumerate() {
                assert_eq!(labels(&instance, NodeId::new(index))[0], "spill");
                assert!(instance.vector(node.original_costs())[0] > 0);
            }
            for edge in instance.edges() {
                let matrix = instance.matrix(edge.original_matrix());
                assert!((0..matrix.rows()).all(|row| matrix.cost(row, 0) != i64::MAX));
                assert!((0..matrix.cols()).all(|col| matrix.cost(0, col) != i64::MAX));
            }
        }
    }

    #[test]
    fn register_classes_have_different_options() {
        let mut options_of_class = std::collections::BTreeMap::new();
        for instance in regalloc_instances() {
            for index in 0..instance.node_count() {
                let registers: Vec<String> = labels(&instance, NodeId::new(index))
                    .iter()
                    .filter(|label| singles(label).is_some())
                    .cloned()
                    .collect();
                let class = &registers[0][..1];
                let known = options_of_class
                    .entry(class.to_owned())
                    .or_insert_with(|| registers.clone());
                assert_eq!(*known, registers);
            }
        }
        assert_eq!(options_of_class["d"], ["d0", "d1"]);
        assert_eq!(options_of_class["s"], ["s0", "s1", "s2", "s3"]);
    }

    #[test]
    fn interfering_nodes_cannot_share_or_alias_a_register() {
        let mut aliasing_classes = 0;
        for instance in regalloc_instances() {
            for edge in instance.edges().iter().filter(|edge| is_forbidding(&instance, edge)) {
                let (rows, cols) = (labels(&instance, edge.first()), labels(&instance, edge.second()));
                aliasing_classes += usize::from(rows[1][..1] != cols[1][..1]);
                let matrix = instance.matrix(edge.original_matrix());
                for (row, row_label) in rows.iter().enumerate() {
                    for (col, col_label) in cols.iter().enumerate() {
                        let overlap = match (singles(row_label), singles(col_label)) {
                            (Some(a), Some(b)) => a.start < b.end && b.start < a.end,
                            _ => false,
                        };
                        let expected = if overlap { i64::MAX } else { 0 };
                        assert_eq!(matrix.cost(row, col), expected, "{row_label} and {col_label}");
                    }
                }
            }
        }
        assert!(aliasing_classes > 0);
    }

    #[test]
    fn rematerialisation_costs_less_than_spilling() {
        let mut remat_options = 0;
        for instance in regalloc_instances() {
            for (index, node) in instance.nodes().iter().enumerate() {
                let costs = instance.vector(node.original_costs());
                if labels(&instance, NodeId::new(index)).last().unwrap() == "remat" {
                    assert!(*costs.last().unwrap() < costs[0]);
                    remat_options += 1;
                }
            }
        }
        assert!(remat_options > 0);
    }

    #[test]
    fn coalescing_edges_reward_equal_registers() {
        let mut coalescing = 0;
        for instance in regalloc_instances() {
            for edge in instance.edges().iter().filter(|edge| !is_forbidding(&instance, edge)) {
                let (rows, cols) = (labels(&instance, edge.first()), labels(&instance, edge.second()));
                let matrix = instance.matrix(edge.original_matrix());
                let benefit = matrix.cost(1, 1);
                assert!(benefit < 0);
                for (row, row_label) in rows.iter().enumerate() {
                    for (col, col_label) in cols.iter().enumerate() {
                        let equal = row_label == col_label && singles(row_label).is_some();
                        assert_eq!(matrix.cost(row, col), if equal { benefit } else { 0 });
                    }
                }
                coalescing += 1;
            }
        }
        assert!(coalescing > 0);
    }

    const GRID: Grid = Grid {
        width: 5,
        height: 4,
        labels: 4,
        max_cost: 30,
        pairwise: Pairwise::Potts,
    };

    const TERMS: [Pairwise; 3] = [
        Pairwise::Potts,
        Pairwise::TruncatedLinear { truncation: 2 },
        Pairwise::Random,
    ];

    fn grid_file(parameters: &Grid, seed: u64) -> String {
        let mut file = Vec::new();
        crate::formats::pbqp::write(&grid(parameters, seed, |draw| draw).unwrap(), &mut file).unwrap();
        String::from_utf8(file).unwrap()
    }

    #[test]
    fn a_seed_repeats_its_grid_instance() {
        let draw = |draw| draw;
        for pairwise in TERMS {
            let parameters = Grid { pairwise, ..GRID };
            assert_eq!(grid(&parameters, 7, draw), grid(&parameters, 7, draw));
            assert_ne!(grid(&parameters, 7, draw), grid(&parameters, 8, draw));
        }
    }

    #[test]
    fn a_fixed_seed_gives_a_pinned_grid_instance_per_term() {
        let tiny = Grid {
            width: 2,
            height: 2,
            labels: 3,
            max_cost: 9,
            pairwise: Pairwise::Potts,
        };
        // The weights 5 of two Potts or truncated linear edges coincide, so
        // the writer shares their matrix.
        let expected = [
            "\
pbqp 1
cost int
nodes 4
matrices 1
edges 4
node 0 3 1 9
node 1 7 6 5
node 2 2 0 2
node 3 2 0 1
matrix m0 3 3
0 5 5
5 0 5
5 5 0
edge 0 1 inline 0 2 2 2 0 2 2 2 0
edge 0 2 m0
edge 1 3 m0
edge 2 3 inline 0 7 7 7 0 7 7 7 0
",
            "\
pbqp 1
cost int
nodes 4
matrices 1
edges 4
node 0 3 1 9
node 1 7 6 5
node 2 2 0 2
node 3 2 0 1
matrix m0 3 3
0 5 10
5 0 5
10 5 0
edge 0 1 inline 0 2 4 2 0 2 4 2 0
edge 0 2 m0
edge 1 3 m0
edge 2 3 inline 0 7 14 7 0 7 14 7 0
",
            "\
pbqp 1
cost int
nodes 4
matrices 0
edges 4
node 0 3 1 9
node 1 7 6 5
node 2 2 0 2
node 3 2 0 1
edge 0 1 inline 2 1 2 8 0 7 8 7 8
edge 0 2 inline 6 1 7 8 5 4 7 3 2
edge 1 3 inline 9 9 7 8 9 6 3 4 6
edge 2 3 inline 4 7 2 9 6 8 9 5 7
",
        ];
        for (pairwise, expected) in TERMS.into_iter().zip(expected) {
            assert_eq!(grid_file(&Grid { pairwise, ..tiny }, 3), expected, "{pairwise:?}");
        }
    }

    #[test]
    fn grid_edges_join_exactly_the_four_neighbours() {
        for (width, height) in [(1, 1), (1, 4), (4, 1), (3, 5), (6, 6)] {
            let instance = grid(&Grid { width, height, ..GRID }, 5, |draw| draw).unwrap();
            assert_eq!(instance.node_count(), width * height);
            assert_eq!(instance.edge_count(), (width - 1) * height + width * (height - 1));
            let mut pairs = std::collections::BTreeSet::new();
            for edge in instance.edges() {
                let (a, b) = (edge.first().index(), edge.second().index());
                let (row_distance, col_distance) = ((a / width).abs_diff(b / width), (a % width).abs_diff(b % width));
                assert_eq!(row_distance + col_distance, 1, "{a} and {b} in a {width}x{height} grid");
                assert!(pairs.insert((a.min(b), a.max(b))));
            }
        }
    }

    #[test]
    fn grid_costs_stay_within_their_range() {
        for pairwise in TERMS {
            let instance = grid(&Grid { pairwise, ..GRID }, 5, |draw| draw).unwrap();
            for node in instance.nodes() {
                let costs = instance.vector(node.original_costs());
                assert_eq!(costs.len(), 4);
                assert!(costs.iter().all(|cost| (0..=30).contains(cost)));
            }
            if pairwise == Pairwise::Random {
                for edge in instance.edges() {
                    let costs = instance.matrix(edge.original_matrix()).costs();
                    assert!(costs.iter().all(|cost| (0..=30).contains(cost)));
                }
            }
        }
    }

    #[test]
    fn grid_matrices_follow_their_pairwise_term() {
        let truncation = 2;
        for pairwise in [Pairwise::Potts, Pairwise::TruncatedLinear { truncation }] {
            let instance = grid(&Grid { pairwise, ..GRID }, 5, |draw| draw).unwrap();
            for edge in instance.edges() {
                let matrix = instance.matrix(edge.original_matrix());
                let weight = matrix.cost(0, 1);
                assert!((1..=30).contains(&weight));
                for a in 0..4_usize {
                    for b in 0..4 {
                        let distance = match pairwise {
                            Pairwise::Potts => usize::from(a != b),
                            _ => a.abs_diff(b).min(truncation),
                        };
                        assert_eq!(matrix.cost(a, b), weight * distance as i64, "{pairwise:?} at {a}, {b}");
                    }
                }
            }
        }
    }

    #[test]
    fn no_labels_is_a_builder_error() {
        let empty = Grid { labels: 0, ..GRID };
        assert_eq!(grid(&empty, 3, |draw| draw), Err(BuildError::EmptyDomain));
    }

    const ISEL: Isel = Isel {
        nodes: 12,
        kinds: 3,
        max_patterns: 3,
        max_operands: 2,
        convertible_percent: 50,
        max_cost: 20,
    };

    fn isel_instances() -> Vec<Instance<i64>> {
        (0..20).map(|seed| isel(&ISEL, seed, |draw| draw).unwrap()).collect()
    }

    /// Returns the result kind and operand kinds of a specific pattern, read
    /// from its label, or `None` for `generic`.
    fn pattern_kinds(label: &str) -> Option<(&str, Vec<&str>)> {
        let (result, operands) = label.strip_suffix(')')?.split_once('(')?;
        Some((result, operands.split(',').filter(|kind| !kind.is_empty()).collect()))
    }

    #[test]
    fn a_seed_repeats_its_isel_instance() {
        let draw = |draw| draw;
        assert_eq!(isel(&ISEL, 7, draw), isel(&ISEL, 7, draw));
        assert_ne!(isel(&ISEL, 7, draw), isel(&ISEL, 8, draw));
    }

    #[test]
    fn a_fixed_seed_gives_a_pinned_isel_instance() {
        let tiny = Isel {
            nodes: 4,
            kinds: 2,
            max_patterns: 2,
            max_operands: 2,
            convertible_percent: 50,
            max_cost: 9,
        };
        let mut file = Vec::new();
        crate::formats::pbqp::write(&isel(&tiny, 1, |draw| draw).unwrap(), &mut file).unwrap();
        let expected = "\
pbqp 1
cost int
nodes 4
matrices 0
edges 3
node 0 \"n0\" 13 3 \"generic\" \"k1()\"
node 1 \"n1\" 11 4 6 \"generic\" \"k0()\" \"k0()\"
node 2 \"n2\" 12 5 \"generic\" \"k0(k0)\"
node 3 \"n3\" 14 2 0 \"generic\" \"k1(k0,k0)\" \"k1(k0,k1)\"
edge 1 2 inline 0 0 0 0 0 0
edge 0 3 inline 0 0 0 0 4 4
edge 1 3 inline 0 0 0 0 0 inf 0 0 inf
";
        assert_eq!(String::from_utf8(file).unwrap(), expected);
    }

    #[test]
    fn isel_edges_follow_a_dag_over_node_order() {
        for instance in isel_instances() {
            let mut pairs = std::collections::BTreeSet::new();
            for edge in instance.edges() {
                let (producer, consumer) = (edge.first().index(), edge.second().index());
                assert!(producer < consumer);
                assert!(
                    pairs.insert((producer, consumer)),
                    "a parallel edge {producer} {consumer}"
                );
            }
            for consumer in 0..instance.node_count() {
                let operands = pairs.iter().filter(|&&(_, other)| other == consumer).count();
                assert!(operands <= ISEL.max_operands);
            }
        }
    }

    #[test]
    fn isel_edges_price_kinds_and_forbid_incompatible_ones() {
        let (mut conversions, mut forbidden) = (0, 0);
        for instance in isel_instances() {
            let mut conversion_costs = std::collections::BTreeMap::new();
            for consumer in 0..instance.node_count() {
                let id = NodeId::new(consumer);
                let mut edges: Vec<_> = instance.edges().iter().filter(|edge| edge.second() == id).collect();
                edges.sort_by_key(|edge| edge.first());
                for (slot, edge) in edges.into_iter().enumerate() {
                    let (rows, cols) = (labels(&instance, edge.first()), labels(&instance, id));
                    let matrix = instance.matrix(edge.original_matrix());
                    for (row, row_label) in rows.iter().enumerate() {
                        for (col, col_label) in cols.iter().enumerate() {
                            let cost = matrix.cost(row, col);
                            let (Some((result, _)), Some((_, operands))) =
                                (pattern_kinds(row_label), pattern_kinds(col_label))
                            else {
                                assert_eq!(cost, 0, "{row_label} and {col_label}");
                                continue;
                            };
                            if result == operands[slot] {
                                assert_eq!(cost, 0, "{row_label} and {col_label}");
                                continue;
                            }
                            let known = conversion_costs.entry((result, operands[slot])).or_insert(cost);
                            assert_eq!(*known, cost, "one conversion has one cost");
                            if cost == i64::MAX {
                                forbidden += 1;
                            } else {
                                assert!((1..=20).contains(&cost));
                                conversions += 1;
                            }
                        }
                    }
                }
            }
        }
        assert!(conversions > 0 && forbidden > 0);
    }

    #[test]
    fn choosing_every_generic_pattern_has_finite_cost() {
        use campion_core::SolutionChecker;

        for instance in isel_instances() {
            for (index, node) in instance.nodes().iter().enumerate() {
                let costs = instance.vector(node.original_costs());
                assert_eq!(labels(&instance, NodeId::new(index))[0], "generic");
                assert!(
                    costs[1..]
                        .iter()
                        .all(|&cost| (0..=20).contains(&cost) && cost < costs[0])
                );
            }
            let generic = vec![0; instance.node_count()];
            assert!(instance.recompute_cost(&generic).is_ok());
        }
    }
}
