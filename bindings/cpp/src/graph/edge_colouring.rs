//! Edge colouring, the `campion::graph` part of the bridge for it.
//!
//! A colour crosses as an `int64_t`, with -1 for a self-loop, which has none, because
//! every `uint32_t` is a colour. Every result is the one Rust computes, so it matches
//! Rust's exactly.

use campion_graph::edge_colouring;

impl From<edge_colouring::ParallelEdges> for ffi::EdgeColouringError {
    fn from(_: edge_colouring::ParallelEdges) -> Self {
        Self::ParallelEdges
    }
}

impl From<edge_colouring::EdgeColouring> for ffi::EdgeColouring {
    fn from(found: edge_colouring::EdgeColouring) -> Self {
        Self {
            colours: found
                .colours
                .iter()
                .map(|colour| colour.map_or(-1, i64::from))
                .collect(),
            colour_count: found.colour_count,
            maximum_degree: found.maximum_degree,
        }
    }
}

#[diplomat::bridge]
#[allow(
    clippy::needless_lifetimes,
    reason = "Diplomat requires named lifetimes on borrowed returns"
)]
#[diplomat::abi_rename = "campion_graph_{0}"]
#[diplomat::attr(auto, namespace = "graph")]
pub mod ffi {
    use campion_graph::edge_colouring;

    use crate::graph::ffi::Graph;
    use crate::guarded;

    /// Why `colour_edges` returned no colouring.
    pub enum EdgeColouringError {
        /// The graph has two edges that join the same nodes, and it is not bipartite. Such
        /// a graph can need more than its maximum degree plus one colours.
        ParallelEdges,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// A proper edge colouring, with a lower bound on the number of colours any edge
    /// colouring needs.
    #[diplomat::opaque]
    pub struct EdgeColouring {
        pub(super) colours: Vec<i64>,
        pub(super) colour_count: u32,
        pub(super) maximum_degree: u32,
    }

    impl EdgeColouring {
        /// Per edge, its colour, numbered from zero, or -1 for a self-loop. Edges that
        /// share a node have different colours.
        pub fn colours<'a>(&'a self) -> &'a [i64] {
            &self.colours
        }

        /// The number of colours, every one below it used.
        pub fn colour_count(&self) -> u32 {
            self.colour_count
        }

        /// The most edges other than self-loops at one node. When `colour_count` equals
        /// it, the colouring is optimal. When `colour_count` is one more, the colouring
        /// may or may not be.
        pub fn maximum_degree(&self) -> u32 {
            self.maximum_degree
        }
    }

    /// Colours the edges of `graph` so that no two of one colour share a node, with as many
    /// colours as its maximum degree if it is bipartite, and with at most one more
    /// otherwise.
    pub fn colour_edges(graph: &Graph) -> Result<Box<EdgeColouring>, EdgeColouringError> {
        guarded(EdgeColouringError::Panic, || {
            Ok(Box::new(edge_colouring::colour_edges(&graph.0)?.into()))
        })
    }
}
