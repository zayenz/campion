//! Communities by seeded, deterministic Leiden, which maximises modularity or the constant
//! Potts model locally and keeps every community connected.
//!
//! [`solve`] partitions the nodes of a [modularity instance](Instance), unweighted or
//! with non-negative integer weights, into connected communities, and returns them with
//! their exact quality:
//!
//! ```
//! use campion_graph::{Graph, Ratio};
//! use campion_network::leiden::{self, Options};
//! use campion_network::modularity::{Instance, Objective};
//!
//! // Two triangles joined by the edge 2-3.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
//! let instance = Instance::unweighted((&graph).into())?;
//!
//! let found = leiden::solve(&instance, &Options::default())?;
//! assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
//! // q·4m²·Q with m = 7, as Instance::modularity scores the partition.
//! assert_eq!(found.quality.scaled, 4 * 7 * 6 - 2 * 49);
//!
//! // CPM at resolution 1/2: each triangle holds 3 edges and 3 pairs of nodes, so q·CPM
//! // is 2·6 − 6, as Instance::cpm scores it.
//! let options = Options { objective: Objective::Cpm, resolution: Ratio::new(1, 2).unwrap(), seed: 0 };
//! let found = leiden::solve(&instance, &options)?;
//! assert_eq!(found.labels, [0, 0, 0, 1, 1, 1]);
//! assert_eq!((found.quality.scaled, found.quality.scale), (2 * 6 - 6, 2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # The method
//!
//! Leiden (Traag, Waltman and van Eck 2019) starts with every node in a community of its
//! own and repeats three phases:
//!
//! - **Local moving.** It moves single nodes between communities as
//!   [Louvain](crate::louvain#the-method) does, in passes over an order drawn from the
//!   seed, until a pass moves none.
//! - **Refinement.** It splits each community into subcommunities. Starting from every
//!   node alone, it visits the nodes in an order drawn from the seed, and merges each
//!   node that is still alone and well connected to its community into a well-connected
//!   subcommunity of the same community that it links to, drawn at random, or leaves it
//!   alone. Each subcommunity is connected.
//! - **Aggregation.** It merges each subcommunity into one node, and starts the next
//!   round of local moving from the communities, so that a community can still split
//!   along its subcommunities.
//!
//! A round ends when every community is a single aggregate node, which is connected. If
//! refinement merges nothing while some community has more than one node, the paper's
//! loop would repeat forever, so the round splits each community into its connected parts
//! and ends there. Rounds repeat, each from the base nodes in the communities found, until
//! one neither moves a node nor splits a community. So every community is connected, and
//! no single-node move improves the result. Every move raises the quality and a split
//! never lowers it, so this ends.
//!
//! # Exact gains
//!
//! The quality, scaled by q·4W² for modularity or by q for CPM at resolution γ = p/q, as
//! [`modularity`](crate::modularity#definitions) defines them, is an integer. Moving a node
//! of weight x, whose edges weigh w into community C of weight X without it, from a
//! community of its own into C, gains q·4W·w − 2p·x·X for modularity, where a node's
//! weight is its degree, and q·w − p·x·X for CPM, where it is its number of nodes. Local
//! moving compares these integers exactly, and so does refinement when it decides which
//! nodes and subcommunities are well connected and which merges do not lower the quality.
//!
//! # Determinism
//!
//! The seed draws each visiting order from `campion-random`'s SplitMix64 stream, the same
//! on every platform. Refinement draws among the merges of node v that do not lower the
//! quality, staying alone among them, with probability proportional to exp(ΔH/θ), where
//! ΔH is the gain as a change in Q or CPM and θ = 0.01, the paper's default. The draw
//! uses `f64` `exp`, which may round differently from one platform to another, so the same
//! input and seed always give the same communities on one platform, and may give others
//! on another. The communities are numbered from zero in order of their lowest node.
//!
//! # Multigraphs
//!
//! The instance decides how self-loops and parallel edges count, as
//! [`modularity`](crate::modularity#multigraphs) describes. Parallel edges act as one edge
//! with their summed weight, and edges of weight zero count for nothing, so they join no
//! community.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::Ratio;
use campion_random::SplitMix64;

use crate::community_search::{
    Level, LinkBuffers, LocalMoving, Scaling, clear_with_room, relabel, reset_to_singletons, shuffle_nodes,
};
use crate::modularity::{DEFAULT_RESOLUTION, Instance, Objective, Quality};

/// The randomness θ of refinement's draw, the default of the paper and of NetworkX.
const THETA: f64 = 0.01;

/// Finds connected communities of `instance` under `options`, as [the module](self)
/// describes.
///
/// # Errors
///
/// [`LeidenError::NegativeResolution`] for a resolution below zero, and
/// [`LeidenError::Overflow`] if a scaled gain could overflow `i128`.
pub fn solve(instance: &Instance, options: &Options) -> Result<Communities, LeidenError> {
    let mut workspace = LeidenWorkspace::new();
    workspace.solve(instance, options)?;
    Ok(workspace.found)
}

/// The settings of [`solve`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The quality to maximise. The default is modularity.
    pub objective: Objective,
    /// The resolution γ, at least zero. The default is 1.
    pub resolution: Ratio,
    /// The seed of the visiting orders and of refinement's draws. The default is 0.
    pub seed: u64,
}

impl Default for Options {
    fn default() -> Self {
        Self {
            objective: Objective::default(),
            resolution: DEFAULT_RESOLUTION,
            seed: 0,
        }
    }
}

/// A partition of a graph's nodes into connected communities, with its quality.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Communities {
    /// Each node's community, numbered from zero in order of each community's lowest node.
    pub labels: Vec<usize>,
    /// The quality of the partition at the resolution: the modularity scaled by q·4W², as
    /// [`Instance::modularity`] scores it, or the CPM quality scaled by q, as
    /// [`Instance::cpm`] does.
    pub quality: Quality,
}

/// The reason [`solve`] could not find communities.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeidenError {
    /// The resolution is below zero, where a node could gain by joining a community it has
    /// no edge to, which local moving does not consider.
    NegativeResolution { resolution: Ratio },
    /// A scaled gain could overflow `i128`: for modularity q·4W² or 8p·W² does, and for
    /// CPM q·W or p·n² does.
    Overflow,
}

impl Display for LeidenError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::NegativeResolution { resolution } => {
                write!(formatter, "the resolution {resolution} is negative")
            }
            Self::Overflow => write!(formatter, "a scaled quality gain could overflow 128 bits"),
        }
    }
}

impl Error for LeidenError {}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance with no more nodes and no more
/// edges allocates nothing. A result replaces the one before it, and after an error the
/// workspace holds no meaningful result.
#[derive(Debug, Clone, Default)]
pub struct LeidenWorkspace {
    /// The instance's graph, with parallel edges merged.
    base: Level,
    /// The aggregate being moved, and the next one built from it.
    aggregate: Level,
    next_aggregate: Level,
    /// Each base node's community.
    node_communities: Vec<usize>,
    /// Each base node's node on the level being moved.
    node_aggregates: Vec<usize>,
    /// Each node's community on the level being moved, and on the next level.
    partition: Vec<usize>,
    next_partition: Vec<usize>,
    /// Each node's subcommunity on the level being moved.
    subcommunities: Vec<usize>,
    moving: LocalMoving,
    refinement: Refinement,
    parts: ConnectedParts,
    linking: LinkBuffers,
    new_labels: Vec<usize>,
    /// Each final community's node weight, for scoring it.
    community_weights: Vec<i128>,
    found: Communities,
}

impl LeidenWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Finds connected communities of `instance` under `options`, as [`solve`] does, and
    /// returns them, which replace the previous ones.
    ///
    /// # Errors
    ///
    /// As for [`solve`].
    pub fn solve(&mut self, instance: &Instance, options: &Options) -> Result<&Communities, LeidenError> {
        let Options {
            objective,
            resolution,
            seed,
        } = *options;
        if resolution.numerator() < 0 {
            return Err(LeidenError::NegativeResolution { resolution });
        }
        let scaling = Scaling::new(instance, objective, resolution).ok_or(LeidenError::Overflow)?;
        let mut random = SplitMix64::new(seed);
        self.base.rebuild_from_instance(instance, objective, &mut self.linking);
        let node_count = self.base.node_count();
        self.aggregate.reserve_for(&self.base);
        self.next_aggregate.reserve_for(&self.base);
        clear_with_room(&mut self.next_partition, node_count);
        reset_to_singletons(&mut self.node_communities, node_count);

        while self.run_round(scaling, &mut random) {}

        relabel(&mut self.node_communities, &mut self.new_labels);
        self.found.labels.clear();
        self.found.labels.extend_from_slice(&self.node_communities);
        let communities = &self.node_communities;
        self.found.quality = (self.base).quality(communities, scaling, &mut self.community_weights);
        Ok(&self.found)
    }

    /// Runs one Leiden round from the base nodes' communities: moves, refines and
    /// aggregates until every community is one aggregate node, or splits the communities
    /// into their connected parts where refinement merges nothing. Carries the result to
    /// the base nodes, and returns whether any node moved or any community split.
    fn run_round(&mut self, scaling: Scaling, random: &mut SplitMix64) -> bool {
        self.partition.clear();
        self.partition.extend_from_slice(&self.node_communities);
        reset_to_singletons(&mut self.node_aggregates, self.base.node_count());
        let mut on_base = true;
        let mut changed = false;
        loop {
            let level = if on_base { &self.base } else { &self.aggregate };
            changed |= self.moving.move_nodes(level, &mut self.partition, scaling, random);
            let count = relabel(&mut self.partition, &mut self.new_labels);
            if count == level.node_count() {
                break;
            }
            let subcommunities = &mut self.subcommunities;
            let subcommunity_count = (self.refinement).refine(level, &self.partition, scaling, random, subcommunities);
            if subcommunity_count == level.node_count() {
                changed |= self.parts.split_disconnected(level, &mut self.partition, count);
                break;
            }
            (self.next_aggregate).rebuild_as_aggregate(level, subcommunities, subcommunity_count, &mut self.linking);
            self.descend(subcommunity_count);
            on_base = false;
        }
        for (community, &node) in self.node_communities.iter_mut().zip(&self.node_aggregates) {
            *community = self.partition[node];
        }
        changed
    }

    /// Makes the next aggregate, of `subcommunity_count` nodes built from the
    /// subcommunities, the level being moved: each of its nodes starts in its
    /// subcommunity's community, and each base node is carried to its subcommunity.
    fn descend(&mut self, subcommunity_count: usize) {
        self.next_partition.clear();
        self.next_partition.resize(subcommunity_count, 0);
        for (&subcommunity, &community) in self.subcommunities.iter().zip(&self.partition) {
            self.next_partition[subcommunity] = community;
        }
        std::mem::swap(&mut self.partition, &mut self.next_partition);
        for node in &mut self.node_aggregates {
            *node = self.subcommunities[*node];
        }
        std::mem::swap(&mut self.aggregate, &mut self.next_aggregate);
    }
}

/// The buffers of refinement on one level, with communities numbered below its node
/// count, and each subcommunity numbered as the node that starts it.
#[derive(Debug, Clone, Default)]
struct Refinement {
    /// The order in which the nodes are visited.
    order: Vec<usize>,
    /// Each community's node weight.
    community_weights: Vec<i128>,
    /// The weight of each node's links to the rest of its community.
    node_links_to_rest: Vec<i128>,
    /// Each subcommunity's node weight.
    subcommunity_weights: Vec<i128>,
    /// Each subcommunity's number of nodes.
    subcommunity_sizes: Vec<usize>,
    /// The weight of each subcommunity's links to the rest of its community.
    subcommunity_links_to_rest: Vec<i128>,
    /// The weight of the visited node's links to each subcommunity, zero for any not
    /// linked.
    weights_to: Vec<i128>,
    /// The subcommunities of its community that the visited node links to.
    linked_subcommunities: Vec<usize>,
    /// The visited node's merges that do not lower the quality, staying alone first.
    candidates: Vec<Candidate>,
    new_labels: Vec<usize>,
}

/// A subcommunity that the visited node may join, with the weight of the node's links to
/// it and the scaled gain of joining it.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    subcommunity: usize,
    weight_to: i128,
    gain: i128,
}

impl Refinement {
    /// Splits each of `level`'s `communities` into connected subcommunities, as
    /// [the module](self#the-method) describes, writes each node's subcommunity to
    /// `subcommunities`, numbered from zero in order of first appearance, and returns how
    /// many there are.
    fn refine(
        &mut self,
        level: &Level,
        communities: &[usize],
        scaling: Scaling,
        random: &mut SplitMix64,
        subcommunities: &mut Vec<usize>,
    ) -> usize {
        self.prepare(level, communities, random);
        reset_to_singletons(subcommunities, level.node_count());
        for position in 0..self.order.len() {
            let node = self.order[position];
            if self.subcommunity_sizes[node] != 1 || !self.is_well_connected(level, communities, node, scaling) {
                continue;
            }
            self.gather_candidates(level, communities, subcommunities, node, scaling);
            let chosen = match self.candidates.as_slice() {
                [alone] => *alone,
                candidates => draw(candidates, scaling, random),
            };
            if chosen.subcommunity != node {
                self.merge(level, subcommunities, node, chosen);
            }
        }
        relabel(subcommunities, &mut self.new_labels)
    }

    /// Sums each community's node weight and each node's links inside its community, puts
    /// every node in a subcommunity of its own and draws the visiting order.
    fn prepare(&mut self, level: &Level, communities: &[usize], random: &mut SplitMix64) {
        let node_count = level.node_count();
        self.community_weights.clear();
        self.community_weights.resize(node_count, 0);
        self.node_links_to_rest.clear();
        for node in 0..node_count {
            let community = communities[node];
            self.community_weights[community] += level.node_weight(node);
            let inside = level
                .links(node)
                .filter(|&(neighbour, _)| communities[neighbour] == community);
            self.node_links_to_rest.push(inside.map(|(_, weight)| weight).sum());
        }
        self.subcommunity_weights.clear();
        self.subcommunity_weights
            .extend((0..node_count).map(|node| level.node_weight(node)));
        self.subcommunity_sizes.clear();
        self.subcommunity_sizes.resize(node_count, 1);
        self.subcommunity_links_to_rest.clear();
        self.subcommunity_links_to_rest
            .extend_from_slice(&self.node_links_to_rest);
        self.weights_to.clear();
        self.weights_to.resize(node_count, 0);
        // A node links to at most every other subcommunity.
        self.linked_subcommunities.reserve(node_count);
        self.candidates.reserve(node_count);
        shuffle_nodes(&mut self.order, node_count, random);
    }

    /// Returns whether `node` is well connected to the rest of its community: moving it
    /// there from a community of its own does not lower the quality.
    fn is_well_connected(&self, level: &Level, communities: &[usize], node: usize, scaling: Scaling) -> bool {
        let node_weight = level.node_weight(node);
        let rest = self.community_weights[communities[node]] - node_weight;
        scaling.gain(self.node_links_to_rest[node], node_weight, rest) >= 0
    }

    /// Lists the merges of `node`, alone in its subcommunity, that do not lower the
    /// quality: staying alone, and joining each well-connected subcommunity of its
    /// community that it links to.
    fn gather_candidates(
        &mut self,
        level: &Level,
        communities: &[usize],
        subcommunities: &[usize],
        node: usize,
        scaling: Scaling,
    ) {
        let community = communities[node];
        self.linked_subcommunities.clear();
        for (neighbour, weight) in level.links(node) {
            if communities[neighbour] != community {
                continue;
            }
            let subcommunity = subcommunities[neighbour];
            if self.weights_to[subcommunity] == 0 {
                self.linked_subcommunities.push(subcommunity);
            }
            self.weights_to[subcommunity] += weight;
        }

        self.candidates.clear();
        self.candidates.push(Candidate {
            subcommunity: node,
            weight_to: 0,
            gain: 0,
        });
        let node_weight = level.node_weight(node);
        let community_weight = self.community_weights[community];
        for &subcommunity in &self.linked_subcommunities {
            let weight = self.subcommunity_weights[subcommunity];
            let weight_to = std::mem::take(&mut self.weights_to[subcommunity]);
            let gain = scaling.gain(weight_to, node_weight, weight);
            let rest = community_weight - weight;
            let is_well_connected = scaling.gain(self.subcommunity_links_to_rest[subcommunity], weight, rest) >= 0;
            if is_well_connected && gain >= 0 {
                self.candidates.push(Candidate {
                    subcommunity,
                    weight_to,
                    gain,
                });
            }
        }
    }

    /// Moves `node`, alone in its subcommunity, into the `chosen` one.
    fn merge(&mut self, level: &Level, subcommunities: &mut [usize], node: usize, chosen: Candidate) {
        let target = chosen.subcommunity;
        self.subcommunity_sizes[node] = 0;
        self.subcommunity_weights[node] = 0;
        self.subcommunity_sizes[target] += 1;
        self.subcommunity_weights[target] += level.node_weight(node);
        // The links between them become internal, and the node's other links in its
        // community now leave the merged subcommunity.
        self.subcommunity_links_to_rest[target] += self.subcommunity_links_to_rest[node] - 2 * chosen.weight_to;
        subcommunities[node] = target;
    }
}

/// Draws one of `candidates` with probability proportional to exp(ΔH/θ), where ΔH is its
/// gain as a change in the quality.
fn draw(candidates: &[Candidate], scaling: Scaling, random: &mut SplitMix64) -> Candidate {
    // A level with links has W > 0, so the scale is positive.
    let scale = scaling.scale() as f64;
    let best = (candidates.iter().map(|candidate| candidate.gain).max()).expect("staying alone is a candidate");
    let likelihood = |candidate: &Candidate| ((candidate.gain - best) as f64 / scale / THETA).exp();
    let total: f64 = candidates.iter().map(likelihood).sum();
    // A uniform draw from [0, 1), from the top 53 bits.
    let uniform = (random.next_u64() >> 11) as f64 / (1_u64 << 53) as f64;
    let mut remaining = uniform * total;
    for candidate in candidates {
        remaining -= likelihood(candidate);
        if remaining < 0.0 {
            return *candidate;
        }
    }
    *candidates.last().expect("staying alone is a candidate")
}

/// The buffers that split communities into their connected parts.
#[derive(Debug, Clone, Default)]
struct ConnectedParts {
    /// Each node's part, numbered from zero in order of each part's lowest node.
    parts: Vec<usize>,
    /// The nodes reached but not yet expanded.
    stack: Vec<usize>,
}

impl ConnectedParts {
    /// Replaces each of `level`'s `communities`, `count` of them numbered in order of
    /// their lowest node, by its connected parts over links inside it, numbered the same
    /// way. Returns whether any community split.
    fn split_disconnected(&mut self, level: &Level, communities: &mut [usize], count: usize) -> bool {
        self.parts.clear();
        self.parts.resize(level.node_count(), usize::MAX);
        self.stack.reserve(level.node_count());
        let mut part_count = 0;
        for start in 0..level.node_count() {
            if self.parts[start] != usize::MAX {
                continue;
            }
            self.parts[start] = part_count;
            self.stack.push(start);
            while let Some(node) = self.stack.pop() {
                for (neighbour, _) in level.links(node) {
                    if self.parts[neighbour] == usize::MAX && communities[neighbour] == communities[start] {
                        self.parts[neighbour] = part_count;
                        self.stack.push(neighbour);
                    }
                }
            }
            part_count += 1;
        }
        communities.copy_from_slice(&self.parts);
        part_count > count
    }
}
