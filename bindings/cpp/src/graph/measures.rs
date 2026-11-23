//! Triangle counts, clustering and the k-truss decomposition, the `campion::graph` part of
//! the bridge for network measures.
//!
//! Each measure counts on the simple graph underneath either kind of graph, so a
//! `Digraph` counts as its underlying undirected graph, and each is overloaded on the
//! graph type. Every result is the one Rust computes, so it matches Rust's exactly.
//! Exact ratios cross as `int64_t` numerators and denominators, which hold Rust's `i128`
//! parts whole: see [`ffi::Ratio`].

use campion_graph::{triangles, truss};

use super::node_ids;

impl From<campion_graph::Ratio> for ffi::Ratio {
    fn from(ratio: campion_graph::Ratio) -> Self {
        // A simple graph has fewer than 2^31 edges, and each connected triple is a pair of
        // them sharing a node, so there are fewer than 2^61 triples. A reduced local
        // clustering or transitivity has parts no larger than these.
        let part = |value: i128| i64::try_from(value).expect("a clustering ratio's parts fit in an i64");
        Self {
            numerator: part(ratio.numerator()),
            denominator: part(ratio.denominator()),
        }
    }
}

impl From<triangles::Clustering> for ffi::Clustering {
    fn from(found: triangles::Clustering) -> Self {
        let local: Vec<ffi::Ratio> = found.local.into_iter().map(ffi::Ratio::from).collect();
        Self {
            local_numerators: local.iter().map(|ratio| ratio.numerator).collect(),
            local_denominators: local.iter().map(|ratio| ratio.denominator).collect(),
            average: found.average,
            transitivity: found.transitivity.into(),
        }
    }
}

impl From<truss::TrussDecomposition> for ffi::TrussDecomposition {
    fn from(found: truss::TrussDecomposition) -> Self {
        Self {
            truss_numbers: found
                .truss_numbers
                .iter()
                .map(|number| number.map_or(-1, i64::from))
                .collect(),
            order: node_ids(found.order.as_flattened()),
            max_truss: found.max_truss,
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
    use campion_graph::{SimpleGraph, triangles, truss};

    use crate::graph::ffi::{Digraph, Graph};
    use crate::guarded;

    /// Why `triangle_counts`, `clustering` or `truss_decomposition` returned no result.
    /// Every graph has one, so only a bug can cause this.
    pub enum MeasureError {
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// An exact ratio in lowest terms, with a positive denominator.
    pub struct Ratio {
        pub numerator: i64,
        pub denominator: i64,
    }

    /// The number of triangles that hold each node, and the number in the graph.
    #[diplomat::opaque]
    pub struct TriangleCounts(pub(super) triangles::TriangleCounts);

    impl TriangleCounts {
        /// Per node, the number of triangles that hold it.
        pub fn per_node<'a>(&'a self) -> &'a [u64] {
            &self.0.per_node
        }

        /// The number of triangles in the graph.
        pub fn total(&self) -> u64 {
            self.0.total
        }
    }

    /// Counts the triangles of the simple graph underneath `graph` with Ortmann and
    /// Brandes's edge iterator.
    #[diplomat::attr(cpp, rename = "triangle_counts")]
    pub fn triangle_counts_undirected(graph: &Graph) -> Result<Box<TriangleCounts>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(TriangleCounts(triangles::count(&SimpleGraph::new(&graph.0)))))
        })
    }

    /// Counts the triangles of the undirected simple graph underneath `graph`, which
    /// forgets each edge's direction.
    #[diplomat::attr(cpp, rename = "triangle_counts")]
    pub fn triangle_counts_directed(graph: &Digraph) -> Result<Box<TriangleCounts>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(TriangleCounts(triangles::count(&SimpleGraph::underlying(
                &graph.0,
            )))))
        })
    }

    /// Each node's local clustering and the transitivity as exact ratios, and the average
    /// clustering as a `double`. Node `v`'s local clustering is
    /// `local_numerators()[v] / local_denominators()[v]`.
    #[diplomat::opaque]
    pub struct Clustering {
        pub(super) local_numerators: Vec<i64>,
        pub(super) local_denominators: Vec<i64>,
        pub(super) average: f64,
        pub(super) transitivity: Ratio,
    }

    impl Clustering {
        pub fn local_numerators<'a>(&'a self) -> &'a [i64] {
            &self.local_numerators
        }

        pub fn local_denominators<'a>(&'a self) -> &'a [i64] {
            &self.local_denominators
        }

        /// The mean local clustering, summed as `double`s in node-id order, or zero for a
        /// graph with no nodes.
        pub fn average(&self) -> f64 {
            self.average
        }

        /// Three times the number of triangles over the number of connected triples, or
        /// zero for a graph with no connected triple.
        pub fn transitivity(&self) -> Ratio {
            Ratio {
                numerator: self.transitivity.numerator,
                denominator: self.transitivity.denominator,
            }
        }
    }

    /// Finds the clustering of the simple graph underneath `graph`.
    #[diplomat::attr(cpp, rename = "clustering")]
    pub fn clustering_undirected(graph: &Graph) -> Result<Box<Clustering>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(triangles::clustering(&SimpleGraph::new(&graph.0)).into()))
        })
    }

    /// Finds the clustering of the undirected simple graph underneath `graph`, which
    /// forgets each edge's direction.
    #[diplomat::attr(cpp, rename = "clustering")]
    pub fn clustering_directed(graph: &Digraph) -> Result<Box<Clustering>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(
                triangles::clustering(&SimpleGraph::underlying(&graph.0)).into(),
            ))
        })
    }

    /// Each edge's truss number, the peeling order of the distinct pairs of adjacent
    /// nodes, and the largest truss number.
    #[diplomat::opaque]
    pub struct TrussDecomposition {
        pub(super) truss_numbers: Vec<i64>,
        pub(super) order: Vec<u32>,
        pub(super) max_truss: u32,
    }

    impl TrussDecomposition {
        /// Per edge, the largest k of a k-truss that holds it, shared by parallel edges,
        /// or -1 for a self-loop, which no truss holds.
        pub fn truss_numbers<'a>(&'a self) -> &'a [i64] {
            &self.truss_numbers
        }

        /// The distinct pairs in the order the peeling removed them, two nodes per pair,
        /// lower node first: pair `i` is `order()[2 * i]` and `order()[2 * i + 1]`.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.order
        }

        /// The largest truss number, or zero for a graph with no edge between two nodes.
        pub fn max_truss(&self) -> u32 {
            self.max_truss
        }
    }

    /// Decomposes the simple graph underneath `graph` into k-trusses with Wang and
    /// Cheng's peeling.
    #[diplomat::attr(cpp, rename = "truss_decomposition")]
    pub fn truss_decomposition_undirected(graph: &Graph) -> Result<Box<TrussDecomposition>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(truss::truss_decomposition(&SimpleGraph::new(&graph.0)).into()))
        })
    }

    /// Decomposes the undirected simple graph underneath `graph`, which forgets each
    /// edge's direction, into k-trusses.
    #[diplomat::attr(cpp, rename = "truss_decomposition")]
    pub fn truss_decomposition_directed(graph: &Digraph) -> Result<Box<TrussDecomposition>, MeasureError> {
        guarded(MeasureError::Panic, || {
            Ok(Box::new(
                truss::truss_decomposition(&SimpleGraph::underlying(&graph.0)).into(),
            ))
        })
    }
}
