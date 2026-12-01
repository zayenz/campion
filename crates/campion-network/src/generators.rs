//! Seeded network generators, shared by tests and benchmarks.
//!
//! As with `campion-graph`'s generators, the same parameters and seed give the same
//! output on every platform and in every release, edge ids included. The draws come from
//! `campion-random`'s seeded generator, and probabilities are exact [`Ratio`]s, so no
//! floating point decides an edge.
//!
//! [`planted_partition`] generates the planted-partition model, the stochastic block
//! model with one probability within blocks and another between them, and returns the
//! planted blocks with the graph:
//!
//! ```
//! use campion_graph::Ratio;
//! use campion_network::generators::planted_partition;
//!
//! let within = Ratio::new(9, 10).unwrap();
//! let between = Ratio::new(1, 20).unwrap();
//! let planted = planted_partition(&[4, 4, 5], within, between, 42)?;
//! assert_eq!(planted.graph.node_count(), 13);
//! assert_eq!(planted.blocks[..5], [0, 0, 0, 0, 1]);
//! assert_eq!(planted, planted_partition(&[4, 4, 5], within, between, 42)?);
//! # Ok::<(), campion_network::generators::GeneratorError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Graph, GraphBuilder, GraphError, NodeId, Ratio};
use campion_random::SplitMix64;

/// A graph with the blocks its edges were drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlantedPartition {
    pub graph: Graph,
    /// Each node's block, numbered from zero in node order.
    pub blocks: Vec<usize>,
}

/// Generates a simple graph whose nodes fall into consecutive blocks of the given
/// `sizes`, with each pair of nodes joined with probability `within` if they share a
/// block and `between` otherwise.
///
/// Block b holds the `sizes[b]` nodes after those of the blocks before it. The pairs are
/// drawn in order of their lower node, then their higher, one draw each, and the edges
/// keep that order with their lower end first.
///
/// # Errors
///
/// [`GeneratorError::NotAProbability`] if a probability lies outside [0, 1] or its
/// denominator exceeds a `u64`, [`GeneratorError::TooManyNodes`] if the sizes sum past a
/// `u32`, and [`GeneratorError::Graph`] if the graph would have too many edges.
pub fn planted_partition(
    sizes: &[u32],
    within: Ratio,
    between: Ratio,
    seed: u64,
) -> Result<PlantedPartition, GeneratorError> {
    let within = Probability::new(within)?;
    let between = Probability::new(between)?;
    let requested: u64 = sizes.iter().map(|&size| u64::from(size)).sum();
    let nodes = u32::try_from(requested).map_err(|_| GeneratorError::TooManyNodes { requested })?;
    let blocks: Vec<usize> = (sizes.iter().enumerate())
        .flat_map(|(block, &size)| std::iter::repeat_n(block, size as usize))
        .collect();

    let mut random = SplitMix64::new(seed);
    let mut builder = GraphBuilder::new();
    builder.add_nodes(nodes).map_err(GeneratorError::Graph)?;
    for first in 0..nodes {
        for second in first + 1..nodes {
            let shares_block = blocks[first as usize] == blocks[second as usize];
            let probability = if shares_block { within } else { between };
            if probability.is_drawn(&mut random) {
                (builder.add_edge(NodeId::new(first), NodeId::new(second))).map_err(GeneratorError::Graph)?;
            }
        }
    }
    Ok(PlantedPartition {
        graph: builder.build(),
        blocks,
    })
}

/// A probability as `numerator / denominator`, with the numerator at most the
/// denominator.
#[derive(Debug, Clone, Copy)]
struct Probability {
    numerator: u64,
    denominator: u64,
}

impl Probability {
    fn new(ratio: Ratio) -> Result<Self, GeneratorError> {
        let refused = GeneratorError::NotAProbability { probability: ratio };
        let numerator = u64::try_from(ratio.numerator()).map_err(|_| refused)?;
        let denominator = u64::try_from(ratio.denominator()).map_err(|_| refused)?;
        if numerator > denominator {
            return Err(refused);
        }
        Ok(Self { numerator, denominator })
    }

    /// Returns whether one uniform draw falls below the probability.
    fn is_drawn(self, random: &mut SplitMix64) -> bool {
        random.below(self.denominator) < self.numerator
    }
}

/// The reason a request could not be generated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// The value lies outside [0, 1], or its denominator exceeds a `u64`.
    NotAProbability { probability: Ratio },
    /// The graph would need `requested` nodes, more than a `u32` can count.
    TooManyNodes { requested: u64 },
    /// The graph could not be built.
    Graph(GraphError),
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotAProbability { probability } => write!(formatter, "{probability} is not a probability"),
            Self::TooManyNodes { requested } => write!(formatter, "{requested} nodes do not fit in 32 bits"),
            Self::Graph(error) => write!(formatter, "{error}"),
        }
    }
}

impl Error for GeneratorError {}
