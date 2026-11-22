//! Degeneracy, greedy colourings, chordal recognition and tree decompositions, the
//! `campion::graph` part of the bridge for orders, colouring and decompositions.
//!
//! Rust gives these as free functions with no workspace, so each returns an opaque
//! result that owns its arrays. Node ids cross as `uint32_t` values. Every result is the
//! one Rust computes, so it matches Rust's exactly.

use campion_graph::tree_decomposition::{self as elimination, Elimination};
use campion_graph::{NodeId, chordal, colouring, degeneracy};

use super::node_ids;

impl From<degeneracy::CoreDecomposition> for ffi::CoreDecomposition {
    fn from(found: degeneracy::CoreDecomposition) -> Self {
        Self {
            core_numbers: found.core_numbers,
            order: node_ids(&found.order),
            degeneracy: found.degeneracy,
        }
    }
}

impl ffi::Colouring {
    /// Pairs `found` with `clique`, whose size bounds the colours any colouring needs.
    fn new(found: colouring::Colouring, clique: &[NodeId]) -> Self {
        Self {
            colours: found.colours,
            colour_count: found.colour_count,
            clique: node_ids(clique),
        }
    }

    /// Returns the colouring of no nodes, which a graph that is not chordal reports.
    fn empty() -> Self {
        Self {
            colours: Vec::new(),
            colour_count: 0,
            clique: Vec::new(),
        }
    }
}

/// Colours `graph` with `algorithm` and pairs the colouring with the greedy clique.
fn greedy_colouring(graph: &campion_graph::Graph, algorithm: ffi::ColouringAlgorithm) -> ffi::Colouring {
    use ffi::ColouringAlgorithm as Algorithm;

    let colour = match algorithm {
        Algorithm::Dsatur => colouring::dsatur,
        Algorithm::LargestFirst => colouring::largest_first,
        Algorithm::SmallestLast => colouring::smallest_last,
        Algorithm::Rlf => colouring::rlf,
    };
    ffi::Colouring::new(colour(graph), &colouring::greedy_clique(graph))
}

impl From<Result<chordal::PerfectEliminationOrder, chordal::ChordlessCycle>> for ffi::ChordalOutcome {
    fn from(verdict: Result<chordal::PerfectEliminationOrder, chordal::ChordlessCycle>) -> Self {
        match verdict {
            Ok(order) => Self {
                order: node_ids(order.order()),
                colouring: ffi::Colouring::new(order.colouring(), &order.maximum_clique()),
                independent_set: node_ids(&order.maximum_independent_set()),
                cycle: Vec::new(),
            },
            Err(cycle) => Self {
                order: Vec::new(),
                colouring: ffi::Colouring::empty(),
                independent_set: Vec::new(),
                cycle: node_ids(&cycle.nodes),
            },
        }
    }
}

/// Eliminates the nodes of `graph` with `algorithm`.
fn eliminate(graph: &campion_graph::Graph, algorithm: ffi::DecompositionAlgorithm) -> Elimination {
    match algorithm {
        ffi::DecompositionAlgorithm::MinFill => elimination::min_fill(graph),
        ffi::DecompositionAlgorithm::MinDegree => elimination::min_degree(graph),
    }
}

impl From<Elimination> for ffi::TreeDecomposition {
    fn from(found: Elimination) -> Self {
        let decomposition = found.decomposition;
        let mut bag_offsets = Vec::with_capacity(decomposition.bags.len() + 1);
        bag_offsets.push(0);
        let mut bag_nodes = Vec::new();
        for bag in &decomposition.bags {
            bag_nodes.extend(bag.iter().map(|node| node.index() as u32));
            bag_offsets.push(bag_nodes.len());
        }
        // A bag index fits in a `u32`, because there is one bag per node.
        let ends = |end: usize| decomposition.edges.iter().map(|edge| edge[end] as u32).collect();
        Self {
            order: node_ids(&found.order),
            bag_nodes,
            bag_offsets,
            edge_sources: ends(0),
            edge_targets: ends(1),
            width: decomposition.width(),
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
    use campion_graph::chordal::recognise;
    use campion_graph::degeneracy::core_decomposition as peel;

    use super::{eliminate, greedy_colouring as colour};
    use crate::graph::ffi::Graph;
    use crate::guarded;

    /// Why `core_decomposition`, `greedy_colouring`, `recognise_chordal` or
    /// `tree_decomposition` returned no result. Every graph has one, so only a bug can
    /// cause this.
    pub enum OrderError {
        /// Campion panicked, which is a bug.
        Panic,
    }

    /// The core number of each node, a degeneracy order and the degeneracy.
    #[diplomat::opaque]
    pub struct CoreDecomposition {
        pub(super) core_numbers: Vec<u32>,
        pub(super) order: Vec<u32>,
        pub(super) degeneracy: u32,
    }

    impl CoreDecomposition {
        /// Per node, its core number.
        pub fn core_numbers<'a>(&'a self) -> &'a [u32] {
            &self.core_numbers
        }

        /// Every node once, in the order the peeling removed them. Core numbers never
        /// fall along it, and each node has at most `degeneracy` neighbours after it.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.order
        }

        /// The largest core number, or zero for a graph with no nodes.
        pub fn degeneracy(&self) -> u32 {
            self.degeneracy
        }
    }

    /// Finds the core number of every node of `graph` and a degeneracy order with
    /// Batagelj and Zaversnik's peeling, in the simple graph underneath.
    pub fn core_decomposition(graph: &Graph) -> Result<Box<CoreDecomposition>, OrderError> {
        guarded(OrderError::Panic, || Ok(Box::new(peel(&graph.0).into())))
    }

    /// A greedy colouring heuristic.
    pub enum ColouringAlgorithm {
        /// Brélaz's DSATUR, which colours next the node whose neighbours have the most
        /// distinct colours.
        Dsatur,
        /// Welsh and Powell's order, by falling degree.
        LargestFirst,
        /// Matula and Beck's order, the reverse of the degeneracy order.
        SmallestLast,
        /// Leighton's recursive largest first, one colour at a time.
        Rlf,
    }

    /// A proper colouring: each node's colour and the number of colours, with a clique
    /// whose size is a lower bound on the number of colours any colouring needs.
    #[diplomat::opaque]
    pub struct Colouring {
        pub(super) colours: Vec<u32>,
        pub(super) colour_count: u32,
        pub(super) clique: Vec<u32>,
    }

    impl Colouring {
        /// Per node, its colour, numbered from zero. Adjacent nodes have different
        /// colours.
        pub fn colours<'a>(&'a self) -> &'a [u32] {
            &self.colours
        }

        /// The number of colours, every one below it used, or zero for a graph with no
        /// nodes.
        pub fn colour_count(&self) -> u32 {
            self.colour_count
        }

        /// A clique of the graph. When `colour_count` equals its size, the colouring is
        /// optimal.
        pub fn clique<'a>(&'a self) -> &'a [u32] {
            &self.clique
        }
    }

    /// Colours `graph` with `algorithm`, and finds a clique greedily: it starts at a node
    /// of largest degree and keeps adding the node of largest degree joined to every
    /// node so far, ties going to the lowest id. The clique's nodes are in the order it
    /// added them.
    pub fn greedy_colouring(graph: &Graph, algorithm: ColouringAlgorithm) -> Result<Box<Colouring>, OrderError> {
        guarded(OrderError::Panic, || Ok(Box::new(colour(&graph.0, algorithm))))
    }

    /// The verdict of chordal recognition. On a chordal graph, `cycle` is empty, and
    /// otherwise only `cycle` has meaning.
    #[diplomat::opaque]
    pub struct ChordalOutcome {
        pub(super) order: Vec<u32>,
        pub(super) colouring: Colouring,
        pub(super) independent_set: Vec<u32>,
        pub(super) cycle: Vec<u32>,
    }

    impl ChordalOutcome {
        /// Whether the graph is chordal, which is whether `cycle` is empty.
        pub fn is_chordal(&self) -> bool {
            self.cycle.is_empty()
        }

        /// A perfect elimination order: every node once, each with its neighbours after
        /// it joined to each other.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.order
        }

        /// The optimal colouring that the reverse of `order` gives, whose clique is a
        /// largest clique, in ascending order.
        pub fn colouring<'a>(&'a self) -> &'a Colouring {
            &self.colouring
        }

        /// A largest independent set, in ascending order, by Gavril's algorithm.
        pub fn independent_set<'a>(&'a self) -> &'a [u32] {
            &self.independent_set
        }

        /// A cycle of four or more nodes with no chord, in walking order, which proves
        /// the graph is not chordal.
        pub fn cycle<'a>(&'a self) -> &'a [u32] {
            &self.cycle
        }
    }

    /// Decides whether `graph` is chordal by maximum cardinality search, and gives a
    /// perfect elimination order with its clique, colouring and independent set, or a
    /// chordless cycle.
    pub fn recognise_chordal(graph: &Graph) -> Result<Box<ChordalOutcome>, OrderError> {
        guarded(OrderError::Panic, || Ok(Box::new(recognise(&graph.0).into())))
    }

    /// A greedy elimination heuristic for a tree decomposition.
    pub enum DecompositionAlgorithm {
        /// Eliminates next the node that adds the fewest fill edges.
        MinFill,
        /// Eliminates next the node with the fewest remaining neighbours.
        MinDegree,
    }

    /// A tree decomposition from an elimination order. Bag `i` holds `order()[i]` and
    /// its later neighbours in the fill graph, in ascending order, which are
    /// `bag_nodes()[bag_offsets()[i]]` up to, but not including,
    /// `bag_nodes()[bag_offsets()[i + 1]]`. Tree edge `j` joins bags
    /// `edge_sources()[j]` and `edge_targets()[j]`.
    #[diplomat::opaque]
    pub struct TreeDecomposition {
        pub(super) order: Vec<u32>,
        pub(super) bag_nodes: Vec<u32>,
        pub(super) bag_offsets: Vec<usize>,
        pub(super) edge_sources: Vec<u32>,
        pub(super) edge_targets: Vec<u32>,
        pub(super) width: u32,
    }

    impl TreeDecomposition {
        /// Every node once, in the order of elimination.
        pub fn order<'a>(&'a self) -> &'a [u32] {
            &self.order
        }

        pub fn bag_nodes<'a>(&'a self) -> &'a [u32] {
            &self.bag_nodes
        }

        /// One offset per bag and one more, starting with 0.
        pub fn bag_offsets<'a>(&'a self) -> &'a [usize] {
            &self.bag_offsets
        }

        pub fn edge_sources<'a>(&'a self) -> &'a [u32] {
            &self.edge_sources
        }

        pub fn edge_targets<'a>(&'a self) -> &'a [u32] {
            &self.edge_targets
        }

        /// The size of the largest bag minus one, or zero if there are no bags.
        pub fn width(&self) -> u32 {
            self.width
        }
    }

    /// Eliminates the nodes of `graph` with `algorithm`, ties going to the lowest id, and
    /// returns the order and its tree decomposition.
    pub fn tree_decomposition(
        graph: &Graph,
        algorithm: DecompositionAlgorithm,
    ) -> Result<Box<TreeDecomposition>, OrderError> {
        guarded(OrderError::Panic, || {
            Ok(Box::new(eliminate(&graph.0, algorithm).into()))
        })
    }
}
