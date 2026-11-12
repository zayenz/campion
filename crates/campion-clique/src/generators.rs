//! Seeded graph generators, shared by tests and benchmarks, behind the `generators`
//! feature.
//!
//! The same parameters and seed give the same graph on every platform and in every
//! release, edge ids included, so benchmark manifests can pin it by checksum. The
//! generator carries its own small random number generator and computes in fixed-width
//! integers.
//!
//! ```
//! use campion_clique::generators::gnp;
//!
//! let graph = gnp(8, 50, 42)?;
//! assert_eq!(graph.node_count(), 8);
//! assert_eq!(graph, gnp(8, 50, 42)?);
//! assert_eq!(gnp(8, 100, 42)?.edge_count(), 28);
//! # Ok::<(), campion_clique::generators::GeneratorError>(())
//! ```

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{Graph, GraphBuilder, GraphError, NodeId};

/// Generates a simple undirected graph in which each pair of nodes is an edge with a
/// chance of `edge_percent` percent, independently, the G(n, p) model.
///
/// The pairs are drawn in order of their higher end, then their lower, and each edge has
/// its lower end first, so edges are sorted that way. Returns
/// [`GeneratorError::PercentAbove100`] if `edge_percent` exceeds 100, and the
/// [`GraphError`] of a graph with too many edges.
pub fn gnp(nodes: u32, edge_percent: u32, seed: u64) -> Result<Graph, GeneratorError> {
    if edge_percent > 100 {
        return Err(GeneratorError::PercentAbove100 { percent: edge_percent });
    }
    let mut builder = GraphBuilder::new();
    builder.add_nodes(nodes)?;
    let mut random = SplitMix64 { state: seed };
    for higher in 1..nodes {
        for lower in 0..higher {
            if random.is_chosen(edge_percent) {
                builder.add_edge(NodeId::new(lower), NodeId::new(higher))?;
            }
        }
    }
    Ok(builder.build())
}

/// The reason a generator could not satisfy its parameters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GeneratorError {
    /// A chance of `percent` percent is above 100.
    PercentAbove100 { percent: u32 },
    /// The graph could not be built.
    Graph(GraphError),
}

impl From<GraphError> for GeneratorError {
    fn from(error: GraphError) -> Self {
        Self::Graph(error)
    }
}

impl Display for GeneratorError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::PercentAbove100 { percent } => write!(formatter, "a chance of {percent} percent is above 100"),
            Self::Graph(error) => error.fmt(formatter),
        }
    }
}

impl Error for GeneratorError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::PercentAbove100 { .. } => None,
            Self::Graph(error) => Some(error),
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

    /// Returns true with a chance of `percent` percent. The modulo bias is far too small
    /// to matter.
    fn is_chosen(&mut self, percent: u32) -> bool {
        self.next() % 100 < u64::from(percent)
    }
}
