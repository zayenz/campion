//! Communities by seeded, deterministic Louvain, which maximises modularity locally.
//!
//! [`solve`] partitions the nodes of a [modularity instance](Instance), unweighted or
//! with non-negative integer weights, into communities, and returns them with their exact
//! modularity:
//!
//! ```
//! use campion_graph::Graph;
//! use campion_network::louvain::{self, Options};
//! use campion_network::modularity::Instance;
//!
//! // Two triangles joined by the edge 2-3.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
//! let instance = Instance::unweighted((&graph).into())?;
//!
//! let found = louvain::solve(&instance, &Options::default())?;
//! assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
//! // q·4m²·Q with m = 7, as Instance::modularity scores the partition.
//! assert_eq!(found.modularity.scaled, 4 * 7 * 6 - 2 * 49);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The method
//!
//! Louvain (Blondel, Guillaume, Lambiotte and Lefebvre 2008) starts with every node in a
//! community of its own and repeats two phases:
//!
//! - **Local moving.** It visits the nodes in an order drawn from the seed, and moves
//!   each to the neighbouring community, or a new community of its own, that gains the
//!   most modularity, until a pass over every node moves none.
//! - **Aggregation.** It merges each community into one node, with a self-loop for the
//!   weight inside it and an edge to each other community for the weight between them,
//!   and moves those nodes in turn.
//!
//! It stops when local moving on the aggregate moves nothing. Moving an aggregate can
//! leave a single node better off elsewhere, so it then moves the original nodes again,
//! from the communities found, and aggregates again whenever they move. It ends when a
//! pass over the original nodes moves none, so no single-node move improves the result.
//! Every move raises the modularity, so this ends.
//!
//! # Exact gains
//!
//! With resolution γ = p/q, the modularity scaled by q·4W², as
//! [`modularity`](crate::modularity#definitions) defines it, is an integer. Moving node
//! i, of degree kᵢ, out of every community and into community C, whose other nodes have
//! degrees summing to d_C and to which i's edges weigh k_{i,C}, gains q·4W·k_{i,C} −
//! 2p·kᵢ·d_C over leaving it alone. The gains are compared as these integers, so a run
//! depends only on the instance and the options, not on rounding.
//!
//! A node stays in its community unless another gains strictly more. Of two other
//! communities that gain the same, it takes the lower numbered one.
//!
//! # Determinism
//!
//! The seed draws one visiting order for each round of local moving from `campion-random`'s
//! SplitMix64 stream, the same on every platform. The communities are numbered from zero
//! in order of their lowest node.
//!
//! # Multigraphs
//!
//! The instance decides how self-loops and parallel edges count, as
//! [`modularity`](crate::modularity#multigraphs) describes. Parallel edges act as one edge
//! with their summed weight, and edges of weight zero count for nothing.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::Ratio;
use campion_random::SplitMix64;

use crate::community_search::{Level, LinkBuffers, LocalMoving, Scaling, relabel, reset_to_singletons};
use crate::modularity::{DEFAULT_RESOLUTION, Instance, Objective, Quality};

/// Finds communities of `instance` under `options`, as [the module](self) describes.
///
/// # Errors
///
/// [`LouvainError::NegativeResolution`] for a resolution below zero, and
/// [`LouvainError::Overflow`] if a scaled gain could overflow `i128`.
pub fn solve(instance: &Instance, options: &Options) -> Result<Communities, LouvainError> {
    let mut workspace = LouvainWorkspace::new();
    workspace.solve(instance, options)?;
    Ok(workspace.found)
}

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The resolution γ, at least zero. The default is 1.
    pub resolution: Ratio,
    /// The seed of the visiting orders. The default is 0.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            resolution: DEFAULT_RESOLUTION,
            seed: 0,
        }
    }
}

/// A partition of a graph's nodes into communities, with its modularity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Communities {
    /// Each node's community, numbered from zero in order of each community's lowest node.
    pub labels: Vec<usize>,
    /// The modularity of the partition at the resolution, scaled by q·4W², as
    /// [`Instance::modularity`] scores it.
    pub modularity: Quality,
}

/// The reason [`solve`] could not find communities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LouvainError {
    /// The resolution is below zero, where a node could gain by joining a community it has
    /// no edge to, which local moving does not consider.
    NegativeResolution { resolution: Ratio },
    /// q·4W² or 8p·W² overflows `i128`, so a scaled gain could.
    Overflow,
}

impl Display for LouvainError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeResolution { resolution } => {
                write!(formatter, "the resolution {resolution} is negative")
            }
            Self::Overflow => write!(formatter, "a scaled modularity gain could overflow 128 bits"),
        }
    }
}

impl Error for LouvainError {}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance with no more nodes and no more
/// edges allocates nothing. A result replaces the one before it, and after an error the
/// workspace holds no meaningful result.
#[derive(Debug, Clone, Default)]
pub struct LouvainWorkspace {
    /// The instance's graph, with parallel edges merged.
    base: Level,
    /// The aggregate being moved, and the next one built from it.
    aggregate: Level,
    next_aggregate: Level,
    /// Each base node's community.
    node_communities: Vec<usize>,
    /// Each aggregate node's community.
    aggregate_communities: Vec<usize>,
    moving: LocalMoving,
    linking: LinkBuffers,
    new_labels: Vec<usize>,
    /// Each final community's degree sum, for scoring it.
    community_weights: Vec<i128>,
    found: Communities,
}

impl LouvainWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds communities of `instance` under `options`, as [`solve`] does, and returns
    /// them, which replace the previous ones.
    ///
    /// # Errors
    ///
    /// As for [`solve`].
    pub fn solve(&mut self, instance: &Instance, options: &Options) -> Result<&Communities, LouvainError> {
        let resolution = options.resolution;
        if resolution.numerator() < 0 {
            return Err(LouvainError::NegativeResolution { resolution });
        }
        let objective = Objective::Modularity;
        let scaling = Scaling::new(instance, objective, resolution).ok_or(LouvainError::Overflow)?;
        let mut random = SplitMix64::new(options.seed);
        self.base.rebuild_from_instance(instance, objective, &mut self.linking);
        self.aggregate.reserve_for(&self.base);
        self.next_aggregate.reserve_for(&self.base);
        reset_to_singletons(&mut self.node_communities, self.base.node_count());

        while self
            .moving
            .move_nodes(&self.base, &mut self.node_communities, scaling, &mut random)
        {
            self.move_aggregates(scaling, &mut random);
        }

        relabel(&mut self.node_communities, &mut self.new_labels);
        self.found.labels.clear();
        self.found.labels.extend_from_slice(&self.node_communities);
        let communities = &self.node_communities;
        self.found.modularity = (self.base).quality(communities, scaling, &mut self.community_weights);
        Ok(&self.found)
    }

    /// Aggregates the base nodes' communities, moves the aggregate's nodes, and repeats on
    /// each new aggregate until one moves nothing, carrying each move to the base nodes.
    fn move_aggregates(&mut self, scaling: Scaling, random: &mut SplitMix64) {
        let count = relabel(&mut self.node_communities, &mut self.new_labels);
        self.aggregate
            .rebuild_as_aggregate(&self.base, &self.node_communities, count, &mut self.linking);
        loop {
            reset_to_singletons(&mut self.aggregate_communities, self.aggregate.node_count());
            let communities = &mut self.aggregate_communities;
            if !self.moving.move_nodes(&self.aggregate, communities, scaling, random) {
                return;
            }
            let count = relabel(communities, &mut self.new_labels);
            for community in &mut self.node_communities {
                *community = communities[*community];
            }
            self.next_aggregate
                .rebuild_as_aggregate(&self.aggregate, communities, count, &mut self.linking);
            std::mem::swap(&mut self.aggregate, &mut self.next_aggregate);
        }
    }
}
