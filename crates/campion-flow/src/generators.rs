//! Seeded network generators, shared by tests and benchmarks, behind the `generators`
//! feature.
//!
//! The same parameters and seed give the same network on every platform and in every
//! release, edge ids included, so benchmark manifests can pin it by checksum. The
//! generators carry their own small random number generator and compute in fixed-width
//! integers.
//!
//! - [`small_network`] gives tiny networks of every kind, for testing solvers against the
//!   [oracle](crate::brute_force).
//! - [`Netgen`] gives feasible benchmark networks in the manner of NETGEN.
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

use campion_graph::{Digraph, GraphError};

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
    let mut random = SplitMix64 { state: seed };
    let mut supplies = vec![0; nodes as usize];
    if nodes > 0 && !random.is_chosen(1, 3) {
        for supply in &mut supplies {
            *supply = random.in_range(-3, 3);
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
        let lower = if random.is_chosen(1, 4) {
            random.in_range(1, 2)
        } else {
            0
        };
        let capacity = if random.is_chosen(1, 5) {
            INFINITE_CAPACITY
        } else {
            lower + random.in_range(0, 4)
        };
        let cost = random.in_range(-4, 8);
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
        let mut random = SplitMix64 { state: seed };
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
            let tail = random.below(u64::from(nodes)) as u32;
            // Shifting a draw from n − 1 nodes past the tail makes the head distinct.
            let head = (tail + 1 + random.below(u64::from(nodes - 1)) as u32) % nodes;
            ends.push((tail, head));
            terms.push(Arc {
                lower: 0,
                capacity: random.in_range(1, self.max_capacity),
                cost: random.in_range(self.min_cost, self.max_cost),
            });
        }
        let tails: Vec<u32> = ends.iter().map(|&(tail, _)| tail).collect();
        let heads: Vec<u32> = ends.iter().map(|&(_, head)| head).collect();
        let graph = Digraph::from_edges(nodes, &tails, &heads)?;
        Ok(Network::new(graph, supplies, terms)?)
    }

    /// Returns the ends of the n − 1 skeleton arcs, as [`generate`](Self::generate)
    /// describes them.
    fn skeleton(&self, random: &mut SplitMix64) -> Vec<(u32, u32)> {
        let first_sink = self.nodes - self.sinks;
        let mut path: Vec<u32> = (self.sources..first_sink).collect();
        random.shuffle(&mut path);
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

/// Splits `total` into `parts` amounts of at least 1 at random cut points; `total` is at
/// least `parts`.
fn split(total: i64, parts: u32, random: &mut SplitMix64) -> Vec<i64> {
    let spare = total - i64::from(parts);
    let mut cuts: Vec<i64> = (1..parts).map(|_| random.in_range(0, spare)).collect();
    cuts.extend([0, spare]);
    cuts.sort_unstable();
    cuts.windows(2).map(|pair| pair[1] - pair[0] + 1).collect()
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// Edges were asked for in a network without nodes.
    NoNodes,
    /// There is no source or no sink, or more of them than nodes.
    Terminals { nodes: u32, sources: u32, sinks: u32 },
    /// The arcs are fewer than the skeleton's.
    TooFewArcs { arcs: u32, skeleton: u32 },
    /// The supply is below the number of sources or sinks, the largest capacity is below 1 or the least cost is above
    /// the largest.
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

/// The SplitMix64 generator of Steele, Lea and Flood (OOPSLA 2014), as in the other
/// families' generators.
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

    /// Returns a value below `bound`, which must not be zero, without bias, by throwing
    /// away the draws under `2^64 % bound`.
    fn below(&mut self, bound: u64) -> u64 {
        let first_accepted = bound.wrapping_neg() % bound;
        loop {
            let draw = self.next();
            if draw >= first_accepted {
                return draw % bound;
            }
        }
    }

    /// Returns a value from `low` to `high`, both included, which must not be empty.
    fn in_range(&mut self, low: i64, high: i64) -> i64 {
        let offset = match high.abs_diff(low).checked_add(1) {
            Some(span) => self.below(span),
            None => self.next(),
        };
        low.wrapping_add_unsigned(offset)
    }

    /// Returns true with a chance of `numerator` in `denominator`.
    fn is_chosen(&mut self, numerator: u64, denominator: u64) -> bool {
        self.below(denominator) < numerator
    }

    /// Puts `items` in a uniformly random order, by Fisher and Yates's method.
    fn shuffle(&mut self, items: &mut [u32]) {
        for last in (1..items.len()).rev() {
            let chosen = self.below(last as u64 + 1) as usize;
            items.swap(last, chosen);
        }
    }
}
