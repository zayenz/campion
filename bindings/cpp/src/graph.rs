//! The `campion::graph` part of the bridge.
//!
//! Node and edge ids cross as plain `uint32_t` values. Each cost type has its own
//! result type, and the solve function is overloaded on the weight span.
//!
//! The forest's edges are the same as Rust's for both cost types. An `i64` total
//! is exact. An `f64` total is summed in edge id order, as in Rust, so it is
//! exact when the forest's weights are integers whose magnitudes sum to less
//! than 2^53.

use campion_graph::spanning;

impl From<campion_graph::GraphError> for ffi::GraphError {
    fn from(error: campion_graph::GraphError) -> Self {
        use campion_graph::GraphError as Refusal;

        match error {
            Refusal::UnknownNode { .. } => Self::UnknownNode,
            Refusal::EndpointCounts { .. } => Self::EndpointCounts,
            Refusal::TooManyEdges => Self::TooManyEdges,
            Refusal::TooManyNodes => unreachable!("a uint32_t node count always fits"),
        }
    }
}

impl From<spanning::ForestError> for ffi::ForestError {
    fn from(error: spanning::ForestError) -> Self {
        use spanning::ForestError as Refusal;

        match error {
            Refusal::WeightCount { .. } => Self::WeightCount,
            Refusal::InvalidWeight { .. } => Self::InvalidWeight,
            Refusal::Overflow => Self::Overflow,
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
    use campion_graph::spanning;

    use crate::guarded;

    /// Why `Graph::create` refused its input.
    pub enum GraphError {
        /// An end of an edge is not below the node count.
        UnknownNode,
        /// `sources` and `targets` have different lengths.
        EndpointCounts,
        /// There are more than 2^31 - 1 edges.
        TooManyEdges,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// Why `minimum_spanning_forest` returned no forest.
    ///
    /// To forbid an edge, use `INF` as an `int64_t` weight and
    /// `std::numeric_limits<double>::infinity()` as a `double` weight. `INF` in a
    /// `double` span is an ordinary large number.
    #[diplomat::attr(
        cpp,
        custom_extra_code(
            source = "/// The `int64_t` weight that forbids an edge.\ninline constexpr int64_t INF = INT64_MAX;",
            location = "post_def_block"
        )
    )]
    pub enum ForestError {
        /// The weight span does not have one weight per edge.
        WeightCount,
        /// A weight is NaN or negative infinity.
        InvalidWeight,
        /// The forest's non-negative weights, or the magnitudes of its negative
        /// weights, sum to the magnitude of infinity or more. Each part is judged
        /// alone, so a forest is refused even when its total would fit.
        Overflow,
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// An undirected multigraph, which never changes once it is built.
    ///
    /// Edge `i` joins `sources[i]` and `targets[i]`, so edge ids follow input
    /// order. Parallel edges and self-loops are kept.
    #[diplomat::opaque]
    pub struct Graph(campion_graph::Graph);

    impl Graph {
        pub fn create(node_count: u32, sources: &[u32], targets: &[u32]) -> Result<Box<Graph>, GraphError> {
            guarded(GraphError::Panic, || {
                let graph = campion_graph::Graph::from_edges(node_count, sources, targets)?;
                Ok(Box::new(Graph(graph)))
            })
        }

        pub fn node_count(&self) -> u32 {
            self.0.node_count()
        }

        pub fn edge_count(&self) -> u32 {
            self.0.edge_count()
        }
    }

    #[diplomat::macro_rules]
    macro_rules! bind_cost_type {
        ($cost:ty, $forest:ident, $solve:ident) => {
            /// A minimum spanning forest: its edge ids in ascending order and
            /// their total weight.
            #[diplomat::opaque]
            pub struct $forest {
                edges: Vec<u32>,
                weight: $cost,
            }

            impl $forest {
                pub fn edges<'a>(&'a self) -> &'a [u32] {
                    &self.edges
                }

                pub fn weight(&self) -> $cost {
                    self.weight
                }
            }

            /// Finds the minimum spanning forest of `graph` with Kruskal's
            /// algorithm. `weights` has one weight per edge, indexed by edge id.
            #[diplomat::attr(cpp, rename = "minimum_spanning_forest")]
            pub fn $solve(graph: &Graph, weights: &[$cost]) -> Result<Box<$forest>, ForestError> {
                guarded(ForestError::Panic, || {
                    let forest = spanning::minimum_spanning_forest(&graph.0, weights)?;
                    Ok(Box::new($forest {
                        edges: forest.edges.iter().map(|edge| edge.index() as u32).collect(),
                        weight: forest.weight,
                    }))
                })
            }
        };
    }

    bind_cost_type!(i64, Int64Forest, minimum_spanning_forest_int64);
    bind_cost_type!(f64, Float64Forest, minimum_spanning_forest_float64);
}
