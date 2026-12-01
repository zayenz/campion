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

use crate::modularity::{DEFAULT_RESOLUTION, Instance, Quality};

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
    community_degrees: Vec<i128>,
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
        let scaling = Scaling::new(instance.total_weight(), options.resolution)?;
        let mut random = SplitMix64::new(options.seed);
        self.base.rebuild_from_instance(instance, &mut self.linking);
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
        self.found.modularity = (self.base).modularity(communities, scaling, &mut self.community_degrees);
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

/// The integer factors of scaled gains and of the scaled modularity, for one instance and
/// resolution.
#[derive(Debug, Clone, Copy)]
struct Scaling {
    /// q·4W, the factor of the weight inside a community.
    inside: i128,
    /// p, the factor of the squared degree sums.
    expected: i128,
    /// 2p, the factor of a gain's degree product.
    twice_expected: i128,
    /// q·4W², the scale of modularity.
    scale: i128,
}

impl Scaling {
    /// Returns the factors, once sure that no scaled term can overflow. A degree or a
    /// degree sum is at most 2W, so no term exceeds q·4W² or 2p·(2W)².
    fn new(total_weight: i128, resolution: Ratio) -> Result<Self, LouvainError> {
        let (p, q) = (resolution.numerator(), resolution.denominator());
        if p < 0 {
            return Err(LouvainError::NegativeResolution { resolution });
        }
        let overflow = LouvainError::Overflow;
        let inside = (q.checked_mul(4))
            .and_then(|factor| factor.checked_mul(total_weight))
            .ok_or(overflow)?;
        let scale = inside.checked_mul(total_weight).ok_or(overflow)?;
        let twice_expected = p.checked_mul(2).ok_or(overflow)?;
        // W is below 2⁹⁵, so 2W fits.
        let largest_degree = 2 * total_weight;
        (twice_expected.checked_mul(largest_degree))
            .and_then(|term| term.checked_mul(largest_degree))
            .ok_or(overflow)?;
        Ok(Self {
            inside,
            expected: p,
            twice_expected,
            scale,
        })
    }

    /// Returns the scaled gain of moving a node of `degree`, whose edges weigh
    /// `weight_to` into a community whose other nodes' degrees sum to `community_degree`,
    /// over leaving it alone.
    fn gain(self, weight_to: i128, degree: i128, community_degree: i128) -> i128 {
        self.inside * weight_to - self.twice_expected * degree * community_degree
    }

    /// Returns the modularity of a partition with `internal_weight` inside its
    /// communities and `squared_degrees`, the sum of each community's squared degree sum.
    fn quality(self, internal_weight: i128, squared_degrees: i128) -> Quality {
        Quality {
            scaled: self.inside * internal_weight - self.expected * squared_degrees,
            scale: self.scale,
        }
    }
}

/// A weighted graph without parallel edges, that local moving moves the nodes of: the
/// instance's graph, or an aggregate of its communities.
#[derive(Debug, Clone, Default)]
struct Level {
    /// Node i's links are at `offsets[i]..offsets[i + 1]` of `neighbours` and `weights`.
    offsets: Vec<usize>,
    /// The other end of each link. Each edge has a link from both ends.
    neighbours: Vec<usize>,
    /// The weight of each link, positive.
    weights: Vec<i128>,
    /// The weight of each node's self-loops.
    self_loops: Vec<i128>,
    /// Each node's degree, with its self-loops' weight twice.
    degrees: Vec<i128>,
}

/// An edge between two distinct nodes, before parallel edges are merged.
#[derive(Debug, Clone, Copy)]
struct LevelEdge {
    ends: [usize; 2],
    weight: i128,
}

/// The buffers that [`Level::link`] builds a level from.
#[derive(Debug, Clone, Default)]
struct LinkBuffers {
    edges: Vec<LevelEdge>,
    positions: Vec<usize>,
}

impl Level {
    fn node_count(&self) -> usize {
        self.degrees.len()
    }

    /// Returns `node`'s links as its neighbours with their weights.
    fn links(&self, node: usize) -> impl Iterator<Item = (usize, i128)> + '_ {
        let range = self.offsets[node]..self.offsets[node + 1];
        self.neighbours[range.clone()]
            .iter()
            .copied()
            .zip(self.weights[range].iter().copied())
    }

    /// Rebuilds the level as `instance`'s graph.
    fn rebuild_from_instance(&mut self, instance: &Instance, buffers: &mut LinkBuffers) {
        self.reset_self_loops(instance.node_count() as usize);
        buffers.edges.clear();
        for ([first, second], weight) in instance.weighted_edges() {
            if weight == 0 {
                continue;
            }
            let ends = [first.index(), second.index()];
            if ends[0] == ends[1] {
                self.self_loops[ends[0]] += weight;
            } else {
                buffers.edges.push(LevelEdge { ends, weight });
            }
        }
        self.link(buffers);
    }

    /// Rebuilds the level as `source` with each of its nodes merged into its community
    /// of `communities`, numbered below `count`.
    fn rebuild_as_aggregate(&mut self, source: &Level, communities: &[usize], count: usize, buffers: &mut LinkBuffers) {
        self.reset_self_loops(count);
        buffers.edges.clear();
        for node in 0..source.node_count() {
            let community = communities[node];
            self.self_loops[community] += source.self_loops[node];
            for (neighbour, weight) in source.links(node).filter(|&(neighbour, _)| neighbour > node) {
                let other = communities[neighbour];
                if other == community {
                    self.self_loops[community] += weight;
                } else {
                    buffers.edges.push(LevelEdge {
                        ends: [community, other],
                        weight,
                    });
                }
            }
        }
        self.link(buffers);
    }

    /// Empties the level and makes room for any aggregate of `base`, which has no more
    /// nodes and no more links, so that building one allocates nothing.
    fn reserve_for(&mut self, base: &Level) {
        clear_with_room(&mut self.offsets, base.offsets.len());
        clear_with_room(&mut self.neighbours, base.neighbours.len());
        clear_with_room(&mut self.weights, base.weights.len());
        clear_with_room(&mut self.self_loops, base.self_loops.len());
        clear_with_room(&mut self.degrees, base.degrees.len());
    }

    fn reset_self_loops(&mut self, node_count: usize) {
        self.self_loops.clear();
        self.self_loops.resize(node_count, 0);
    }

    /// Builds the links and degrees from `buffers.edges` and the self-loops, merging
    /// parallel edges into one link of their summed weight.
    fn link(&mut self, buffers: &mut LinkBuffers) {
        let node_count = self.self_loops.len();
        let LinkBuffers { edges, positions } = buffers;
        self.offsets.clear();
        self.offsets.resize(node_count + 1, 0);
        for edge in edges.iter() {
            for end in edge.ends {
                self.offsets[end + 1] += 1;
            }
        }
        for node in 0..node_count {
            self.offsets[node + 1] += self.offsets[node];
        }
        self.neighbours.clear();
        self.neighbours.resize(2 * edges.len(), 0);
        self.weights.clear();
        self.weights.resize(2 * edges.len(), 0);
        positions.clear();
        positions.extend_from_slice(&self.offsets[..node_count]);
        for edge in edges.iter() {
            let [first, second] = edge.ends;
            for (from, to) in [(first, second), (second, first)] {
                self.neighbours[positions[from]] = to;
                self.weights[positions[from]] = edge.weight;
                positions[from] += 1;
            }
        }
        self.merge_parallel_links(positions);
        self.degrees.clear();
        for node in 0..node_count {
            let linked: i128 = self.links(node).map(|(_, weight)| weight).sum();
            self.degrees.push(linked + 2 * self.self_loops[node]);
        }
    }

    /// Merges each node's links to one neighbour into the first of them, in place.
    fn merge_parallel_links(&mut self, positions: &mut Vec<usize>) {
        let node_count = self.self_loops.len();
        // Where the node being merged last wrote its link to each neighbour. A position
        // before that node's first link is an earlier node's.
        positions.clear();
        positions.resize(node_count, usize::MAX);
        let mut written = 0;
        for node in 0..node_count {
            let (start, end) = (self.offsets[node], self.offsets[node + 1]);
            self.offsets[node] = written;
            for read in start..end {
                let (neighbour, weight) = (self.neighbours[read], self.weights[read]);
                let position = positions[neighbour];
                if position != usize::MAX && position >= self.offsets[node] {
                    self.weights[position] += weight;
                } else {
                    self.neighbours[written] = neighbour;
                    self.weights[written] = weight;
                    positions[neighbour] = written;
                    written += 1;
                }
            }
        }
        self.offsets[node_count] = written;
        self.neighbours.truncate(written);
        self.weights.truncate(written);
    }

    /// Returns the modularity of `communities`, numbered below the node count, using
    /// `community_degrees` as a buffer.
    fn modularity(&self, communities: &[usize], scaling: Scaling, community_degrees: &mut Vec<i128>) -> Quality {
        community_degrees.clear();
        community_degrees.resize(self.node_count(), 0);
        let mut internal_weight = 0;
        for node in 0..self.node_count() {
            let community = communities[node];
            community_degrees[community] += self.degrees[node];
            internal_weight += self.self_loops[node];
            let inside = self
                .links(node)
                .filter(|&(neighbour, _)| neighbour > node && communities[neighbour] == community);
            internal_weight += inside.map(|(_, weight)| weight).sum::<i128>();
        }
        let squared_degrees = community_degrees.iter().map(|degree| degree * degree).sum();
        scaling.quality(internal_weight, squared_degrees)
    }
}

fn clear_with_room<T>(buffer: &mut Vec<T>, length: usize) {
    buffer.clear();
    buffer.reserve(length);
}

/// Puts each of `node_count` nodes in a community of its own, numbered as the node.
fn reset_to_singletons(communities: &mut Vec<usize>, node_count: usize) {
    communities.clear();
    communities.extend(0..node_count);
}

/// Renumbers `communities` from zero in order of first appearance, using `new_labels` as a
/// buffer, and returns how many there are. Each must be below `communities.len()`.
fn relabel(communities: &mut [usize], new_labels: &mut Vec<usize>) -> usize {
    new_labels.clear();
    new_labels.resize(communities.len(), usize::MAX);
    let mut count = 0;
    for community in communities.iter_mut() {
        if new_labels[*community] == usize::MAX {
            new_labels[*community] = count;
            count += 1;
        }
        *community = new_labels[*community];
    }
    count
}

/// The buffers of local moving on one level, with communities numbered below its node
/// count.
#[derive(Debug, Clone, Default)]
struct LocalMoving {
    /// The order in which a pass visits the nodes.
    order: Vec<usize>,
    /// Each community's degree sum.
    community_degrees: Vec<i128>,
    /// Each community's number of nodes.
    community_sizes: Vec<usize>,
    /// The communities without nodes, as a stack whose top a node takes to be alone.
    empty_communities: Vec<usize>,
    /// The weight of the visited node's links to each community, zero for any not linked.
    weights_to: Vec<i128>,
    /// The communities that the visited node links to.
    linked_communities: Vec<usize>,
}

impl LocalMoving {
    /// Moves `level`'s nodes between `communities`, one at a time in an order drawn from
    /// `random`, each to the community that gains the most, until a pass moves none.
    /// Returns whether any node moved.
    fn move_nodes(
        &mut self,
        level: &Level,
        communities: &mut [usize],
        scaling: Scaling,
        random: &mut SplitMix64,
    ) -> bool {
        self.prepare(level, communities, random);
        let mut moved_any = false;
        loop {
            let mut moved = false;
            for position in 0..self.order.len() {
                moved |= self.move_node(level, communities, self.order[position], scaling);
            }
            if !moved {
                return moved_any;
            }
            moved_any = true;
        }
    }

    /// Sums the communities, finds the empty ones and draws the visiting order.
    fn prepare(&mut self, level: &Level, communities: &[usize], random: &mut SplitMix64) {
        let node_count = level.node_count();
        self.community_degrees.clear();
        self.community_degrees.resize(node_count, 0);
        self.community_sizes.clear();
        self.community_sizes.resize(node_count, 0);
        for (&community, &degree) in communities.iter().zip(&level.degrees) {
            self.community_degrees[community] += degree;
            self.community_sizes[community] += 1;
        }
        self.empty_communities.clear();
        let empty = (0..node_count)
            .rev()
            .filter(|&community| self.community_sizes[community] == 0);
        self.empty_communities.extend(empty);
        self.weights_to.clear();
        self.weights_to.resize(node_count, 0);

        self.order.clear();
        self.order.extend(0..node_count);
        // Fisher-Yates, from the last position down.
        for last in (1..node_count).rev() {
            let drawn = random.below(last as u64 + 1) as usize;
            self.order.swap(last, drawn);
        }
    }

    /// Moves `node` to the community that gains the most, and returns whether that is
    /// another than its own.
    fn move_node(&mut self, level: &Level, communities: &mut [usize], node: usize, scaling: Scaling) -> bool {
        let degree = level.degrees[node];
        let own = communities[node];
        self.leave(own, degree);
        self.gather_weights_to(level, communities, node);

        let gain =
            |community: usize| scaling.gain(self.weights_to[community], degree, self.community_degrees[community]);
        let (mut best, mut best_gain) = (own, gain(own));
        for &community in &self.linked_communities {
            let candidate = gain(community);
            if candidate > best_gain || (candidate == best_gain && best != own && community < best) {
                (best, best_gain) = (community, candidate);
            }
        }
        // A community of its own gains 0. Its own community is not empty here, since an
        // empty one would gain 0 too, so an empty one is free.
        if best_gain < 0 {
            best = *self
                .empty_communities
                .last()
                .expect("a level has as many communities as nodes");
        }

        for &community in &self.linked_communities {
            self.weights_to[community] = 0;
        }
        self.join(best, degree);
        communities[node] = best;
        best != own
    }

    fn leave(&mut self, community: usize, degree: i128) {
        self.community_degrees[community] -= degree;
        self.community_sizes[community] -= 1;
        if self.community_sizes[community] == 0 {
            self.empty_communities.push(community);
        }
    }

    /// Joins `community`, which is either not empty or the last empty one.
    fn join(&mut self, community: usize, degree: i128) {
        if self.community_sizes[community] == 0 {
            let reused = self.empty_communities.pop();
            debug_assert_eq!(reused, Some(community));
        }
        self.community_degrees[community] += degree;
        self.community_sizes[community] += 1;
    }

    /// Sums the weight of `node`'s links to each community it links to.
    fn gather_weights_to(&mut self, level: &Level, communities: &[usize], node: usize) {
        self.linked_communities.clear();
        for (neighbour, weight) in level.links(node) {
            let community = communities[neighbour];
            if self.weights_to[community] == 0 {
                self.linked_communities.push(community);
            }
            self.weights_to[community] += weight;
        }
    }
}
