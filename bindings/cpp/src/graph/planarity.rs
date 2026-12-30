//! Planarity testing, the `campion::graph` part of the bridge for embeddings and
//! Kuratowski subdivisions.
//!
//! Arc and edge ids cross as `uint32_t` values and are those of the input graph. Every
//! result is the one Rust computes, so it matches Rust's exactly.

use campion_graph::planarity::{self, KuratowskiGraph};

use super::edge_ids;

/// The proof of a planarity verdict, in the form C++ reads.
enum Proof {
    Planar(ffi::Embedding),
    NonPlanar(ffi::KuratowskiSubdivision),
}

impl From<planarity::PlanarityOutcome> for ffi::PlanarityOutcome {
    fn from(outcome: planarity::PlanarityOutcome) -> Self {
        Self(match outcome {
            planarity::PlanarityOutcome::Planar(embedding) => Proof::Planar(embedding.into()),
            planarity::PlanarityOutcome::NonPlanar(subdivision) => Proof::NonPlanar(subdivision.into()),
        })
    }
}

impl From<planarity::Embedding> for ffi::Embedding {
    fn from(embedding: planarity::Embedding) -> Self {
        Self {
            rotation: embedding.rotation.iter().map(|arc| arc.index() as u32).collect(),
            face_count: embedding.face_count,
        }
    }
}

impl From<planarity::KuratowskiSubdivision> for ffi::KuratowskiSubdivision {
    fn from(subdivision: planarity::KuratowskiSubdivision) -> Self {
        Self {
            graph: match subdivision.graph {
                KuratowskiGraph::K5 => ffi::KuratowskiGraph::K5,
                KuratowskiGraph::K33 => ffi::KuratowskiGraph::K33,
            },
            edges: edge_ids(&subdivision.edges),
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
    use super::Proof;
    use crate::graph::ffi::Graph;
    use crate::guarded;

    /// Why `planarity` or `is_planar` returned no result. Every graph has one, so only a
    /// bug can cause this.
    pub enum PlanarityError {
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// A drawing in the plane without crossings, given by the order in which the edges
    /// leave each node.
    #[diplomat::opaque]
    pub struct Embedding {
        pub(super) rotation: Vec<u32>,
        pub(super) face_count: u32,
    }

    impl Embedding {
        /// Every arc once: those leaving node 0 in clockwise order, then those leaving
        /// node 1, and so on. Arc `2 * e` runs along edge `e` from its source to its
        /// target, and arc `2 * e + 1` back.
        pub fn rotation<'a>(&'a self) -> &'a [u32] {
            &self.rotation
        }

        /// The number of faces, the outer face included.
        pub fn face_count(&self) -> u32 {
            self.face_count
        }
    }

    /// The two graphs of which every non-planar graph holds a subdivision.
    pub enum KuratowskiGraph {
        /// The complete graph on five nodes.
        K5,
        /// The complete bipartite graph of three nodes and three.
        K33,
    }

    /// A part of a graph that is a subdivision of K5 or K3,3, and so proves the graph not
    /// planar.
    #[diplomat::opaque]
    pub struct KuratowskiSubdivision {
        pub(super) graph: KuratowskiGraph,
        pub(super) edges: Vec<u32>,
    }

    impl KuratowskiSubdivision {
        /// Which of the two graphs the edges subdivide.
        pub fn graph(&self) -> KuratowskiGraph {
            self.graph
        }

        /// The edges of the subdivision, in ascending order.
        pub fn edges<'a>(&'a self) -> &'a [u32] {
            &self.edges
        }
    }

    /// The verdict of a planarity test with its proof: an embedding of a planar graph, or
    /// a Kuratowski subdivision in any other.
    #[diplomat::opaque]
    pub struct PlanarityOutcome(pub(super) Proof);

    impl PlanarityOutcome {
        /// Whether the graph is planar, and so whether it has an `embedding` rather than a
        /// `subdivision`.
        pub fn is_planar(&self) -> bool {
            matches!(self.0, Proof::Planar(_))
        }

        /// The embedding, or none if the graph is not planar.
        pub fn embedding<'a>(&'a self) -> Option<&'a Embedding> {
            match &self.0 {
                Proof::Planar(embedding) => Some(embedding),
                Proof::NonPlanar(_) => None,
            }
        }

        /// The subdivision, or none if the graph is planar.
        pub fn subdivision<'a>(&'a self) -> Option<&'a KuratowskiSubdivision> {
            match &self.0 {
                Proof::Planar(_) => None,
                Proof::NonPlanar(subdivision) => Some(subdivision),
            }
        }
    }

    /// Decides whether `graph` is planar with the left-right test, and returns an
    /// embedding if it is, and a subdivision of K5 or K3,3 in it otherwise. Extracting the
    /// subdivision can take quadratic time, which `is_planar` avoids.
    pub fn planarity(graph: &Graph) -> Result<Box<PlanarityOutcome>, PlanarityError> {
        guarded(PlanarityError::Panic, || {
            Ok(Box::new(campion_graph::planarity::solve(&graph.0).into()))
        })
    }

    /// Returns whether `graph` can be drawn in the plane without crossings.
    pub fn is_planar(graph: &Graph) -> Result<bool, PlanarityError> {
        guarded(PlanarityError::Panic, || {
            Ok(campion_graph::planarity::is_planar(&graph.0))
        })
    }
}
