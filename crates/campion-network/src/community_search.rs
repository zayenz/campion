//! The levels, exact gains and local moving that Louvain and Leiden share.
//!
//! A [`Level`] is the graph whose nodes are moved: the instance's graph, or an aggregate
//! of its communities. Each level node has a weight in the quality's penalty term, its
//! degree for modularity and its number of base nodes for CPM, so that both objectives
//! score a move the same way. [`Scaling`] holds the integer factors that make every gain
//! and quality an exact `i128`, and [`LocalMoving`] moves a level's nodes between
//! communities while that raises the quality.
//!
//! Communities on a level are numbered below its node count.

use campion_graph::Ratio;
use campion_random::SplitMix64;

use crate::modularity::{Instance, Objective, Quality};

/// The integer factors of scaled gains and of the scaled quality, for one instance,
/// objective and resolution γ = p/q.
///
/// With X a community's node weight, the scaled quality is `inside`·ΣLc − p·Σ penalty(X),
/// where penalty(X) is X² for modularity and X(X − 1)/2 for CPM. Moving a node of weight
/// x, whose links weigh w into a community of node weight X, from a community of its own
/// into it, then gains `inside`·w − `gain_penalty`·x·X.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Scaling {
    objective: Objective,
    /// q·4W for modularity and q for CPM, the factor of the weight inside a community.
    inside: i128,
    /// p, the factor of the penalty.
    penalty: i128,
    /// 2p for modularity and p for CPM, the factor of a gain's node weight product.
    gain_penalty: i128,
    /// q·4W² for modularity and q for CPM, the scale of the quality.
    scale: i128,
}

impl Scaling {
    /// Returns the factors for `instance` under `objective` at `resolution`, which must not
    /// be negative, or `None` if a scaled term could overflow `i128`.
    ///
    /// For modularity a node weight or a community's is at most 2W, so no term exceeds
    /// q·4W² or 2p·(2W)². For CPM it is at most n, so no term exceeds q·W or p·n².
    pub(crate) fn new(instance: &Instance, objective: Objective, resolution: Ratio) -> Option<Self> {
        let (p, q) = (resolution.numerator(), resolution.denominator());
        debug_assert!(p >= 0, "the caller refuses a negative resolution");
        let total_weight = instance.total_weight();
        match objective {
            Objective::Modularity => {
                let inside = q.checked_mul(4)?.checked_mul(total_weight)?;
                let scale = inside.checked_mul(total_weight)?;
                let gain_penalty = p.checked_mul(2)?;
                // W is below 2⁹⁵, so 2W fits.
                let largest_weight = 2 * total_weight;
                gain_penalty.checked_mul(largest_weight)?.checked_mul(largest_weight)?;
                Some(Self {
                    objective,
                    inside,
                    penalty: p,
                    gain_penalty,
                    scale,
                })
            }
            Objective::Cpm => {
                q.checked_mul(total_weight)?;
                let node_count = i128::from(instance.node_count());
                p.checked_mul(node_count)?.checked_mul(node_count)?;
                Some(Self {
                    objective,
                    inside: q,
                    penalty: p,
                    gain_penalty: p,
                    scale: q,
                })
            }
        }
    }

    /// Returns the scaled gain of moving a node of `node_weight`, whose links weigh
    /// `weight_to` into a community of `community_weight` without it, from a community of
    /// its own into that one.
    pub(crate) fn gain(self, weight_to: i128, node_weight: i128, community_weight: i128) -> i128 {
        self.inside * weight_to - self.gain_penalty * node_weight * community_weight
    }

    /// Returns q·4W² for modularity and q for CPM, by which every gain and quality is
    /// scaled.
    pub(crate) fn scale(self) -> i128 {
        self.scale
    }

    /// Returns the quality of a partition with `internal_weight` inside its communities,
    /// whose node weights are `community_weights`.
    fn quality(self, internal_weight: i128, community_weights: &[i128]) -> Quality {
        let penalties: i128 = match self.objective {
            Objective::Modularity => community_weights.iter().map(|weight| weight * weight).sum(),
            Objective::Cpm => community_weights.iter().map(|weight| weight * (weight - 1) / 2).sum(),
        };
        Quality {
            scaled: self.inside * internal_weight - self.penalty * penalties,
            scale: self.scale,
        }
    }
}

/// A weighted graph without parallel edges, that local moving moves the nodes of: the
/// instance's graph, or an aggregate of its communities.
#[derive(Debug, Clone, Default)]
pub(crate) struct Level {
    /// Node i's links are at `offsets[i]..offsets[i + 1]` of `neighbours` and `weights`.
    offsets: Vec<usize>,
    /// The other end of each link. Each edge has a link from both ends.
    neighbours: Vec<usize>,
    /// The weight of each link, positive.
    weights: Vec<i128>,
    /// The weight of each node's self-loops.
    self_loops: Vec<i128>,
    /// Each node's weight in the penalty term: for modularity its degree, with its
    /// self-loops' weight twice, and for CPM its number of base nodes.
    node_weights: Vec<i128>,
}

/// An edge between two distinct nodes, before parallel edges are merged.
#[derive(Debug, Clone, Copy)]
struct LevelEdge {
    ends: [usize; 2],
    weight: i128,
}

/// The buffers that [`Level::link`] builds a level from.
#[derive(Debug, Clone, Default)]
pub(crate) struct LinkBuffers {
    edges: Vec<LevelEdge>,
    positions: Vec<usize>,
}

impl Level {
    pub(crate) fn node_count(&self) -> usize {
        self.self_loops.len()
    }

    pub(crate) fn node_weight(&self, node: usize) -> i128 {
        self.node_weights[node]
    }

    /// Returns `node`'s links as its neighbours with their weights.
    pub(crate) fn links(&self, node: usize) -> impl Iterator<Item = (usize, i128)> + '_ {
        let range = self.offsets[node]..self.offsets[node + 1];
        self.neighbours[range.clone()]
            .iter()
            .copied()
            .zip(self.weights[range].iter().copied())
    }

    /// Rebuilds the level as `instance`'s graph, with node weights for `objective`.
    pub(crate) fn rebuild_from_instance(
        &mut self,
        instance: &Instance,
        objective: Objective,
        buffers: &mut LinkBuffers,
    ) {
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
        self.node_weights.clear();
        for node in 0..self.node_count() {
            let weight = match objective {
                Objective::Modularity => {
                    let linked: i128 = self.links(node).map(|(_, weight)| weight).sum();
                    linked + 2 * self.self_loops[node]
                }
                Objective::Cpm => 1,
            };
            self.node_weights.push(weight);
        }
    }

    /// Rebuilds the level as `source` with each of its nodes merged into its community
    /// of `communities`, numbered below `count`, whose node weight is the sum of theirs.
    pub(crate) fn rebuild_as_aggregate(
        &mut self,
        source: &Level,
        communities: &[usize],
        count: usize,
        buffers: &mut LinkBuffers,
    ) {
        self.reset_self_loops(count);
        self.node_weights.clear();
        self.node_weights.resize(count, 0);
        buffers.edges.clear();
        for node in 0..source.node_count() {
            let community = communities[node];
            self.self_loops[community] += source.self_loops[node];
            self.node_weights[community] += source.node_weights[node];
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
    pub(crate) fn reserve_for(&mut self, base: &Level) {
        clear_with_room(&mut self.offsets, base.offsets.len());
        clear_with_room(&mut self.neighbours, base.neighbours.len());
        clear_with_room(&mut self.weights, base.weights.len());
        clear_with_room(&mut self.self_loops, base.self_loops.len());
        clear_with_room(&mut self.node_weights, base.node_weights.len());
    }

    fn reset_self_loops(&mut self, node_count: usize) {
        self.self_loops.clear();
        self.self_loops.resize(node_count, 0);
    }

    /// Builds the links from `buffers.edges` and the self-loops, merging parallel edges
    /// into one link of their summed weight.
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

    /// Returns the quality of `communities`, numbered below the node count, using
    /// `community_weights` as a buffer.
    pub(crate) fn quality(
        &self,
        communities: &[usize],
        scaling: Scaling,
        community_weights: &mut Vec<i128>,
    ) -> Quality {
        community_weights.clear();
        community_weights.resize(self.node_count(), 0);
        let mut internal_weight = 0;
        for node in 0..self.node_count() {
            let community = communities[node];
            community_weights[community] += self.node_weights[node];
            internal_weight += self.self_loops[node];
            let inside = self
                .links(node)
                .filter(|&(neighbour, _)| neighbour > node && communities[neighbour] == community);
            internal_weight += inside.map(|(_, weight)| weight).sum::<i128>();
        }
        scaling.quality(internal_weight, community_weights)
    }
}

pub(crate) fn clear_with_room<T>(buffer: &mut Vec<T>, length: usize) {
    buffer.clear();
    buffer.reserve(length);
}

/// Puts each of `node_count` nodes in a community of its own, numbered as the node.
pub(crate) fn reset_to_singletons(communities: &mut Vec<usize>, node_count: usize) {
    communities.clear();
    communities.extend(0..node_count);
}

/// Renumbers `communities` from zero in order of first appearance, using `new_labels` as a
/// buffer, and returns how many there are. Each must be below `communities.len()`.
pub(crate) fn relabel(communities: &mut [usize], new_labels: &mut Vec<usize>) -> usize {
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

/// Fills `order` with the nodes below `node_count` in an order drawn from `random`.
pub(crate) fn shuffle_nodes(order: &mut Vec<usize>, node_count: usize, random: &mut SplitMix64) {
    order.clear();
    order.extend(0..node_count);
    // Fisher-Yates, from the last position down.
    for last in (1..node_count).rev() {
        let drawn = random.below(last as u64 + 1) as usize;
        order.swap(last, drawn);
    }
}

/// The buffers of local moving on one level, with communities numbered below its node
/// count.
#[derive(Debug, Clone, Default)]
pub(crate) struct LocalMoving {
    /// The order in which a pass visits the nodes.
    order: Vec<usize>,
    /// Each community's node weight.
    community_weights: Vec<i128>,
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
    ///
    /// A node stays in its community unless another gains strictly more, and of two other
    /// communities that gain the same, it takes the lower numbered one.
    pub(crate) fn move_nodes(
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
        self.community_weights.clear();
        self.community_weights.resize(node_count, 0);
        self.community_sizes.clear();
        self.community_sizes.resize(node_count, 0);
        for (&community, &weight) in communities.iter().zip(&level.node_weights) {
            self.community_weights[community] += weight;
            self.community_sizes[community] += 1;
        }
        self.empty_communities.clear();
        let empty = (0..node_count)
            .rev()
            .filter(|&community| self.community_sizes[community] == 0);
        self.empty_communities.extend(empty);
        self.weights_to.clear();
        self.weights_to.resize(node_count, 0);
        shuffle_nodes(&mut self.order, node_count, random);
    }

    /// Moves `node` to the community that gains the most, and returns whether that is
    /// another than its own.
    fn move_node(&mut self, level: &Level, communities: &mut [usize], node: usize, scaling: Scaling) -> bool {
        let node_weight = level.node_weights[node];
        let own = communities[node];
        self.leave(own, node_weight);
        self.gather_weights_to(level, communities, node);

        let gain = |community: usize| {
            scaling.gain(
                self.weights_to[community],
                node_weight,
                self.community_weights[community],
            )
        };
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
        self.join(best, node_weight);
        communities[node] = best;
        best != own
    }

    fn leave(&mut self, community: usize, node_weight: i128) {
        self.community_weights[community] -= node_weight;
        self.community_sizes[community] -= 1;
        if self.community_sizes[community] == 0 {
            self.empty_communities.push(community);
        }
    }

    /// Joins `community`, which is either not empty or the last empty one.
    fn join(&mut self, community: usize, node_weight: i128) {
        if self.community_sizes[community] == 0 {
            let reused = self.empty_communities.pop();
            debug_assert_eq!(reused, Some(community));
        }
        self.community_weights[community] += node_weight;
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
