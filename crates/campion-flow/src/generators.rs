//! Seeded network generators, shared by tests and benchmarks, behind the `generators`
//! feature.
//!
//! The same parameters and seed give the same network on every platform and in every
//! release, edge ids included, so benchmark manifests can pin it by checksum. The
//! generators draw from `campion-random`'s seeded generator and compute in fixed-width
//! integers.
//!
//! - [`small_network`] gives tiny networks of every kind, for testing solvers against the
//!   [oracle](crate::brute_force).
//! - [`Netgen`] gives feasible benchmark networks in the manner of NETGEN.
//! - [`Gridgen`] gives feasible benchmark networks on a grid in the manner of GRIDGEN.
//! - [`Goto`] gives benchmark networks on a torus in the manner of GOTO, whose supply is
//!   the maximum flow, so a solve must saturate a minimum cut.
//!
//! ```
//! use campion_flow::generators::{Netgen, small_network};
//!
//! assert_eq!(small_network(4, 6, 42)?, small_network(4, 6, 42)?);
//!
//! let netgen = Netgen { nodes: 20, arcs: 60, sources: 3, sinks: 4, supply: 100, min_cost: 1, max_cost: 50, max_capacity: 40 };
//! let network = netgen.generate(7)?;
//! assert_eq!(network.graph().edge_count(), 60);
//! assert_eq!(network.supplies().iter().filter(|&&supply| supply > 0).sum::<i64>(), 100);
//! # Ok::<(), campion_flow::generators::GeneratorError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Digraph, GraphError, NodeId, flow};
use campion_random::SplitMix64;

use crate::network::{Arc, INFINITE_CAPACITY, Network, NetworkError};

/// Generates a network of `nodes` nodes and `edges` edges in which anything may happen, so
/// that a solver meets every outcome and every awkward case.
///
/// Each edge joins two nodes drawn uniformly and independently, so self-loops, parallel
/// edges and disconnected parts are common. About a quarter of the edges have a lower
/// bound of 1 or 2, a fifth have an infinite capacity and the rest a capacity up to 4
/// above their lower bound, and costs run from −4 to 8. A third of the networks have no
/// supplies; the rest have supplies from −3 to 3, with the first node's set to balance
/// them. So a network may be infeasible, or unbounded through a negative cycle of infinite
/// edges, and finite negative cycles are common.
///
/// Returns [`GeneratorError::NoNodes`] for edges without nodes.
pub fn small_network(nodes: u32, edges: u32, seed: u64) -> Result<Network<i64>, GeneratorError> {
    if nodes == 0 && edges > 0 {
        return Err(GeneratorError::NoNodes);
    }
    let mut random = SplitMix64::new(seed);
    let mut supplies = vec![0; nodes as usize];
    if nodes > 0 && !is_chosen(&mut random, 1, 3) {
        for supply in &mut supplies {
            *supply = in_range(&mut random, -3, 3);
        }
        let others: i64 = supplies[1..].iter().sum();
        supplies[0] = -others;
    }
    let mut tails = Vec::with_capacity(edges as usize);
    let mut heads = Vec::with_capacity(edges as usize);
    let mut arcs = Vec::with_capacity(edges as usize);
    for _ in 0..edges {
        tails.push(random.below(u64::from(nodes)) as u32);
        heads.push(random.below(u64::from(nodes)) as u32);
        let lower = if is_chosen(&mut random, 1, 4) {
            in_range(&mut random, 1, 2)
        } else {
            0
        };
        let capacity = if is_chosen(&mut random, 1, 5) {
            INFINITE_CAPACITY
        } else {
            lower + in_range(&mut random, 0, 4)
        };
        let cost = in_range(&mut random, -4, 8);
        arcs.push(Arc { lower, capacity, cost });
    }
    let graph = Digraph::from_edges(nodes, &tails, &heads)?;
    Ok(Network::new(graph, supplies, arcs)?)
}

/// The parameters of a NETGEN-like network: its sizes, its total supply, and the ranges
/// of its costs and capacities.
///
/// It follows the idea of Klingman, Napier and Stutz's NETGEN (Management Science 20,
/// 1974): source, sink and transshipment nodes, a skeleton that keeps the network
/// feasible, and random arcs with random costs and capacities. It is written from that
/// description and does not reproduce NETGEN's stream of networks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Netgen {
    pub nodes: u32,
    pub arcs: u32,
    /// The nodes with a positive supply, which are the first nodes.
    pub sources: u32,
    /// The nodes with a positive demand, which are the last nodes.
    pub sinks: u32,
    /// The total supply of the sources, which the sinks demand. It is at least the
    /// number of sources and of sinks, so that each has a supply or demand of at least 1.
    pub supply: i64,
    pub min_cost: i64,
    pub max_cost: i64,
    /// The largest capacity of an arc outside the skeleton. Each such arc has a capacity
    /// from 1 to this.
    pub max_capacity: i64,
}

impl Netgen {
    /// Generates a feasible network with these parameters.
    ///
    /// The supply is split at random among the sources, and the demand among the sinks,
    /// so that each gets at least 1.
    /// The skeleton is a path through the transshipment nodes, in random order, that
    /// ends at the first sink; each source joins the path at a random node, and the
    /// first sink feeds the other sinks. That takes n − 1 arcs, each with the whole
    /// supply as capacity and the highest cost, so the skeleton carries every flow but
    /// cheaper routes are worth finding. The remaining arcs join two distinct nodes
    /// drawn at random, with a cost from `min_cost` to `max_cost` and a capacity from 1
    /// to `max_capacity`. No lower bound or capacity is infinite.
    ///
    /// Returns [`GeneratorError::Terminals`] unless there is at least one source and one
    /// sink and they fit among the nodes, [`GeneratorError::TooFewArcs`] for fewer arcs
    /// than the skeleton needs, [`GeneratorError::Ranges`] for a supply below the
    /// number of sources or sinks, a capacity below 1 or an empty range of costs, and the [`NetworkError`] of a network
    /// out of range.
    pub fn generate(&self, seed: u64) -> Result<Network<i64>, GeneratorError> {
        let Self {
            nodes,
            arcs,
            sources,
            sinks,
            ..
        } = *self;
        if sources == 0 || sinks == 0 || u64::from(sources) + u64::from(sinks) > u64::from(nodes) {
            return Err(GeneratorError::Terminals { nodes, sources, sinks });
        }
        if arcs < nodes - 1 {
            return Err(GeneratorError::TooFewArcs {
                arcs,
                skeleton: nodes - 1,
            });
        }
        if self.supply < i64::from(sources.max(sinks)) || self.max_capacity < 1 || self.min_cost > self.max_cost {
            return Err(GeneratorError::Ranges);
        }
        let mut random = SplitMix64::new(seed);
        let first_sink = nodes - sinks;
        let mut supplies = split(self.supply, sources, &mut random);
        supplies.resize(first_sink as usize, 0);
        supplies.extend(split(self.supply, sinks, &mut random).iter().map(|&demand| -demand));

        let mut ends = self.skeleton(&mut random);
        let skeleton_arc = Arc {
            lower: 0,
            capacity: self.supply,
            cost: self.max_cost,
        };
        let mut terms = vec![skeleton_arc; ends.len()];
        while ends.len() < arcs as usize {
            ends.push(distinct_pair(&mut random, nodes));
            terms.push(Arc {
                lower: 0,
                capacity: in_range(&mut random, 1, self.max_capacity),
                cost: in_range(&mut random, self.min_cost, self.max_cost),
            });
        }
        Ok(Network::new(digraph(nodes, &ends)?, supplies, terms)?)
    }

    /// Returns the ends of the n − 1 skeleton arcs, as [`generate`](Self::generate)
    /// describes them.
    fn skeleton(&self, random: &mut SplitMix64) -> Vec<(u32, u32)> {
        let first_sink = self.nodes - self.sinks;
        let mut path: Vec<u32> = (self.sources..first_sink).collect();
        shuffle(random, &mut path);
        path.push(first_sink);
        let mut ends = Vec::with_capacity(self.nodes as usize - 1);
        for source in 0..self.sources {
            let entry = path[random.below(path.len() as u64) as usize];
            ends.push((source, entry));
        }
        ends.extend(path.windows(2).map(|pair| (pair[0], pair[1])));
        ends.extend((first_sink + 1..self.nodes).map(|sink| (first_sink, sink)));
        ends
    }
}

/// The parameters of a GRIDGEN-like network: a grid of `rows` by `columns` nodes, the
/// number of arcs, the sources and sinks, the total supply, and the ranges of costs and
/// capacities.
///
/// It follows the idea of Lee and Orlin's GRIDGEN, from the First DIMACS Implementation
/// Challenge (1991): a grid whose arcs run both ways, sources in the first column and
/// sinks in the last, and random arcs added across it, so that paths are long. It is
/// written from that description and does not reproduce GRIDGEN's stream of networks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Gridgen {
    pub rows: u32,
    pub columns: u32,
    pub arcs: u32,
    /// The nodes with a positive supply, which are in the first column.
    pub sources: u32,
    /// The nodes with a positive demand, which are in the last column.
    pub sinks: u32,
    /// The total supply of the sources, which the sinks demand. It is at least the
    /// number of sources and of sinks, so that each has a supply or demand of at least 1.
    pub supply: i64,
    pub min_cost: i64,
    pub max_cost: i64,
    /// The largest capacity of an arc off the grid. Each such arc has a capacity from 1
    /// to this.
    pub max_capacity: i64,
}

impl Gridgen {
    /// Generates a feasible network with these parameters.
    ///
    /// The nodes are numbered row by row. Node by node, the grid has an arc to the node on
    /// the right and one back, then an arc to the node below and one back: 2(r(c − 1) +
    /// c(r − 1)) arcs for r rows and c columns. Each has a cost from `min_cost` to
    /// `max_cost` and the whole supply as capacity, so the grid carries every flow. The
    /// remaining arcs join two distinct nodes drawn at random, with a cost in the same
    /// range and a capacity from 1 to `max_capacity`. The sources are distinct random
    /// rows of the first column and the sinks of the last, and the supply is split at
    /// random among the sources, and the demand among the sinks, so that each gets at
    /// least 1. No lower bound or capacity is infinite.
    ///
    /// Returns [`GeneratorError::Shape`] for fewer than two rows or columns or a grid too
    /// large for a `u32`, [`GeneratorError::Terminals`] unless there is at least one
    /// source and one sink and each column has room for them,
    /// [`GeneratorError::TooFewArcs`] for fewer arcs than the grid needs,
    /// [`GeneratorError::Ranges`] as [`Netgen::generate`] does, and the [`NetworkError`]
    /// of a network out of range.
    pub fn generate(&self, seed: u64) -> Result<Network<i64>, GeneratorError> {
        let Self {
            rows,
            columns,
            arcs,
            sources,
            sinks,
            ..
        } = *self;
        let (wide_rows, wide_columns) = (u64::from(rows), u64::from(columns));
        let grid_arcs = 2 * (wide_rows * wide_columns.saturating_sub(1) + wide_columns * wide_rows.saturating_sub(1));
        let (nodes, grid_arcs) = grid_counts(rows, columns, grid_arcs)?;
        if sources == 0 || sinks == 0 || sources > rows || sinks > rows {
            return Err(GeneratorError::Terminals { nodes, sources, sinks });
        }
        if arcs < grid_arcs {
            return Err(GeneratorError::TooFewArcs {
                arcs,
                skeleton: grid_arcs,
            });
        }
        if self.supply < i64::from(sources.max(sinks)) || self.max_capacity < 1 || self.min_cost > self.max_cost {
            return Err(GeneratorError::Ranges);
        }
        let mut random = SplitMix64::new(seed);
        let supplies = self.supplies(nodes, &mut random);
        let mut ends = Vec::with_capacity(arcs as usize);
        let mut terms = Vec::with_capacity(arcs as usize);
        for node in 0..nodes {
            let (row, column) = (node / columns, node % columns);
            let right = (column + 1 < columns).then_some(node + 1);
            let below = (row + 1 < rows).then_some(node + columns);
            for neighbour in [right, below].into_iter().flatten() {
                for pair in [(node, neighbour), (neighbour, node)] {
                    ends.push(pair);
                    terms.push(Arc {
                        lower: 0,
                        capacity: self.supply,
                        cost: in_range(&mut random, self.min_cost, self.max_cost),
                    });
                }
            }
        }
        while ends.len() < arcs as usize {
            ends.push(distinct_pair(&mut random, nodes));
            terms.push(Arc {
                lower: 0,
                capacity: in_range(&mut random, 1, self.max_capacity),
                cost: in_range(&mut random, self.min_cost, self.max_cost),
            });
        }
        Ok(Network::new(digraph(nodes, &ends)?, supplies, terms)?)
    }

    /// Returns the supply of each of the `nodes` nodes: the sources' in random rows of the
    /// first column, and the sinks' demands, negated, in random rows of the last, as
    /// [`generate`](Self::generate) describes them.
    fn supplies(&self, nodes: u32, random: &mut SplitMix64) -> Vec<i64> {
        let mut supplies = vec![0; nodes as usize];
        let sources = self.distinct_rows(self.sources, random);
        for (row, supply) in sources.into_iter().zip(split(self.supply, self.sources, random)) {
            supplies[(row * self.columns) as usize] = supply;
        }
        let sinks = self.distinct_rows(self.sinks, random);
        for (row, demand) in sinks.into_iter().zip(split(self.supply, self.sinks, random)) {
            supplies[(row * self.columns + self.columns - 1) as usize] = -demand;
        }
        supplies
    }

    /// Returns `count` distinct rows in random order.
    fn distinct_rows(&self, count: u32, random: &mut SplitMix64) -> Vec<u32> {
        let mut rows: Vec<u32> = (0..self.rows).collect();
        shuffle(random, &mut rows);
        rows.truncate(count as usize);
        rows
    }
}

/// The parameters of a GOTO-like network: a torus of `rows` by `columns` nodes, the
/// number of arcs, and the largest cost and capacity.
///
/// It follows the idea of Goldberg and Kharitonov's GOTO ("grid on torus"), from DIMACS
/// Series in Discrete Mathematics and Theoretical Computer Science 12 (1993), as Király
/// and Kovács describe it (arXiv:1207.6381, section 4.1): a torus with random arcs
/// added, one source and one sink, and a supply as large as the capacities allow. That
/// supply makes a solve saturate a minimum cut along many paths. It is written from that
/// description and does not reproduce GOTO's stream of networks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Goto {
    pub rows: u32,
    pub columns: u32,
    pub arcs: u32,
    /// The largest cost of an arc. Each arc has a cost from 1 to this.
    pub max_cost: i64,
    /// The largest capacity of an arc. Each arc has a capacity from 1 to this.
    pub max_capacity: i64,
}

impl Goto {
    /// Generates a feasible network with these parameters, whose supply no network with
    /// these arcs could raise.
    ///
    /// The nodes are numbered row by row. Node by node, the torus has an arc to the node on
    /// the right and one to the node below, both wrapping around: 2n arcs for n nodes, so
    /// every node reaches every other. The remaining arcs join two distinct nodes drawn at
    /// random. Every arc has a cost from 1 to `max_cost` and a capacity from 1 to
    /// `max_capacity`. The source is node 0 and the sink the node in the middle of the
    /// torus, in row r / 2 and column c / 2. The source supplies, and the sink demands, the
    /// value of a maximum flow between them. No lower bound or capacity is infinite.
    ///
    /// Returns [`GeneratorError::Shape`] for fewer than two rows or columns or a torus too
    /// large for a `u32`, [`GeneratorError::TooFewArcs`] for fewer arcs than the torus
    /// needs, [`GeneratorError::Ranges`] for a largest cost or capacity below 1 or
    /// capacities too large to total, and the [`NetworkError`] of a network out of
    /// range.
    pub fn generate(&self, seed: u64) -> Result<Network<i64>, GeneratorError> {
        let Self {
            rows, columns, arcs, ..
        } = *self;
        let (nodes, torus_arcs) = grid_counts(rows, columns, 2 * u64::from(rows) * u64::from(columns))?;
        if arcs < torus_arcs {
            return Err(GeneratorError::TooFewArcs {
                arcs,
                skeleton: torus_arcs,
            });
        }
        if self.max_cost < 1 || self.max_capacity < 1 {
            return Err(GeneratorError::Ranges);
        }
        let mut random = SplitMix64::new(seed);
        let mut ends = Vec::with_capacity(arcs as usize);
        for node in 0..nodes {
            let (row, column) = (node / columns, node % columns);
            ends.push((node, row * columns + (column + 1) % columns));
            ends.push((node, (row + 1) % rows * columns + column));
        }
        while ends.len() < arcs as usize {
            ends.push(distinct_pair(&mut random, nodes));
        }
        let terms: Vec<Arc<i64>> = (0..arcs)
            .map(|_| Arc {
                lower: 0,
                capacity: in_range(&mut random, 1, self.max_capacity),
                cost: in_range(&mut random, 1, self.max_cost),
            })
            .collect();
        let graph = digraph(nodes, &ends)?;
        let sink = rows / 2 * columns + columns / 2;
        let supply = maximum_flow_value(&graph, &terms, sink)?;
        let mut supplies = vec![0; nodes as usize];
        supplies[0] = supply;
        supplies[sink as usize] = -supply;
        Ok(Network::new(graph, supplies, terms)?)
    }
}

/// Returns the value of a maximum flow from node 0 to `sink` through the capacities of
/// `arcs`, or [`GeneratorError::Ranges`] if they are too large to total.
fn maximum_flow_value(graph: &Digraph, arcs: &[Arc<i64>], sink: u32) -> Result<i64, GeneratorError> {
    let capacities: Vec<i64> = arcs.iter().map(|arc| arc.capacity).collect();
    let instance = match flow::Instance::directed(graph, &capacities, NodeId::new(0), NodeId::new(sink)) {
        Ok(instance) => instance,
        Err(flow::FlowError::Overflow) => return Err(GeneratorError::Ranges),
        Err(error) => unreachable!("the capacities and terminals fit the graph: {error}"),
    };
    match flow::maximum_flow(&instance) {
        flow::FlowOutcome::Optimal(found) => Ok(found.value),
        flow::FlowOutcome::Infeasible { .. } => unreachable!("every capacity is finite"),
    }
}

/// Returns the node count of a grid or torus of `rows` by `columns` nodes, and `arcs`,
/// its arc count, both narrowed to a `u32`. Returns [`GeneratorError::Shape`] for fewer
/// than two rows or columns, or a count past a `u32`.
fn grid_counts(rows: u32, columns: u32, arcs: u64) -> Result<(u32, u32), GeneratorError> {
    let shape = GeneratorError::Shape { rows, columns };
    if rows < 2 || columns < 2 {
        return Err(shape);
    }
    let nodes = u64::from(rows) * u64::from(columns);
    match (u32::try_from(nodes), u32::try_from(arcs)) {
        (Ok(nodes), Ok(arcs)) => Ok((nodes, arcs)),
        _ => Err(shape),
    }
}

/// Splits `total` into `parts` amounts of at least 1 at random cut points; `total` is at
/// least `parts`.
fn split(total: i64, parts: u32, random: &mut SplitMix64) -> Vec<i64> {
    let spare = total - i64::from(parts);
    let mut cuts: Vec<i64> = (1..parts).map(|_| in_range(random, 0, spare)).collect();
    cuts.extend([0, spare]);
    cuts.sort_unstable();
    cuts.windows(2).map(|pair| pair[1] - pair[0] + 1).collect()
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// Edges were asked for in a network without nodes.
    NoNodes,
    /// There is no source or no sink, or more of them than their nodes.
    Terminals { nodes: u32, sources: u32, sinks: u32 },
    /// The arcs are fewer than the skeleton's: the path of [`Netgen`], the grid of
    /// [`Gridgen`] or the torus of [`Goto`].
    TooFewArcs { arcs: u32, skeleton: u32 },
    /// A grid or torus has fewer than two rows or columns, or more nodes or arcs than a
    /// `u32` holds.
    Shape { rows: u32, columns: u32 },
    /// The supply is below the number of sources or sinks, the largest capacity is below 1,
    /// or the least cost is above the largest. For [`Goto`], the largest cost or capacity is
    /// below 1, or the capacities are too large to total.
    Ranges,
    /// The graph could not be built.
    Graph(GraphError),
    /// The network is out of range.
    Network(NetworkError),
}

impl From<GraphError> for GeneratorError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}

impl From<NetworkError> for GeneratorError {
    fn from(error: NetworkError) -> Self {
        Self::Network(error)
    }
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoNodes => write!(formatter, "edges were asked for without nodes"),
            Self::Terminals { nodes, sources, sinks } => {
                write!(
                    formatter,
                    "{sources} sources and {sinks} sinks do not fit {nodes} nodes"
                )
            }
            Self::TooFewArcs { arcs, skeleton } => {
                write!(formatter, "{arcs} arcs are fewer than the {skeleton} of the skeleton")
            }
            Self::Shape { rows, columns } => write!(formatter, "a grid of {rows} by {columns} nodes is not supported"),
            Self::Ranges => write!(formatter, "the supply, capacity or cost range is invalid"),
            Self::Graph(error) => error.fmt(formatter),
            Self::Network(error) => error.fmt(formatter),
        }
    }
}

impl Error for GeneratorError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Graph(error) => Some(error),
            Self::Network(error) => Some(error),
            _ => None,
        }
    }
}

/// Returns two distinct nodes of `nodes`, at least two, drawn at random: a tail, then a head.
fn distinct_pair(random: &mut SplitMix64, nodes: u32) -> (u32, u32) {
    let tail = random.below(u64::from(nodes)) as u32;
    // Shifting a draw from n − 1 nodes past the tail makes the head distinct.
    let head = (tail + 1 + random.below(u64::from(nodes - 1)) as u32) % nodes;
    (tail, head)
}

/// Builds the digraph of `nodes` nodes whose edges have the `ends` of each, in order.
fn digraph(nodes: u32, ends: &[(u32, u32)]) -> Result<Digraph, GraphError> {
    let tails: Vec<u32> = ends.iter().map(|&(tail, _)| tail).collect();
    let heads: Vec<u32> = ends.iter().map(|&(_, head)| head).collect();
    Digraph::from_edges(nodes, &tails, &heads)
}

/// Returns a value from `low` to `high`, both included, which must not be empty.
fn in_range(random: &mut SplitMix64, low: i64, high: i64) -> i64 {
    let offset = match high.abs_diff(low).checked_add(1) {
        Some(span) => random.below(span),
        None => random.next_u64(),
    };
    low.wrapping_add_unsigned(offset)
}

/// Returns true with a chance of `numerator` in `denominator`.
fn is_chosen(random: &mut SplitMix64, numerator: u64, denominator: u64) -> bool {
    random.below(denominator) < numerator
}

/// Puts `items` in a uniformly random order, by Fisher and Yates's method.
fn shuffle(random: &mut SplitMix64, items: &mut [u32]) {
    for last in (1..items.len()).rev() {
        let chosen = random.below(last as u64 + 1) as usize;
        items.swap(last, chosen);
    }
}
