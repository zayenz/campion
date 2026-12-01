//! Exact modularity and CPM quality of a partition of a graph's nodes, and the agreement
//! of two partitions.
//!
//! An [`Instance`] holds a [`Graph`](campion_graph::Graph), unweighted or with
//! non-negative integer weights. A partition gives each node a block label, an arbitrary
//! `usize`, so blocks need not be numbered from zero. [`Instance::modularity`] and
//! [`Instance::cpm`] score it as an exact [`Quality`], a scaled integer with an `f64`
//! convenience:
//!
//! ```
//! use campion_graph::{Graph, Ratio};
//! use campion_network::modularity::{DEFAULT_RESOLUTION, Instance};
//!
//! // Two triangles joined by the edge 2-3.
//! let graph = Graph::from_edges(6, &[0, 1, 2, 3, 4, 5, 2], &[1, 2, 0, 4, 5, 3, 3])?;
//! let instance = Instance::unweighted((&graph).into())?;
//! let partition = [0, 0, 0, 1, 1, 1];
//!
//! // m = 7, and each triangle holds 3 edges and degrees summing to 7.
//! let modularity = instance.modularity(&partition, DEFAULT_RESOLUTION)?;
//! assert_eq!((modularity.scaled, modularity.scale), (4 * 7 * 6 - 2 * 49, 4 * 49));
//! assert!((modularity.to_f64() - 5.0 / 14.0).abs() < 1e-15);
//!
//! // CPM at resolution 1/2 penalises each block's 3 pairs of nodes by 1/2 each.
//! let cpm = instance.cpm(&partition, Ratio::new(1, 2).unwrap())?;
//! assert_eq!((cpm.scaled, cpm.scale), (2 * 6 - 6, 2));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Definitions
//!
//! Let W be the total weight of the edges, kᵢ the weight of node i's edges, Lc the
//! weight of the edges inside block c, dc the sum of kᵢ over block c and nc the number of
//! its nodes. With resolution γ = p/q in lowest terms, modularity and the constant Potts
//! model are
//!
//! Q = Σc (Lc/W − γ·dc²/(4W²)) and CPM = Σc (Lc − γ·nc(nc − 1)/2).
//!
//! So q·4W²·Q = q·4W·ΣLc − p·Σdc² and q·CPM = q·ΣLc − p·Σ nc(nc − 1)/2 are integers,
//! which a [`Quality`] holds exactly in `i128` with its scale, q·4W² or q. An unweighted
//! graph has W = m, the number of its edges. Gains and recorded costs compare these
//! scaled integers, which share a scale for one instance and resolution.
//!
//! A graph without edges, the empty graph included, has W = 0 and modularity 0, with
//! scale 0. Its CPM keeps the penalty of its blocks, which needs no division.
//!
//! # Multigraphs
//!
//! Without weights an instance takes the simple graph underneath, as the other network
//! measures do: self-loops are ignored and parallel edges count once.
//!
//! With weights every edge counts with its weight, parallel edges each, as in NetworkX's
//! `modularity` on a `MultiGraph` with those weights. A self-loop of weight w lies inside
//! its node's block and adds w to Lc and W once, and adds 2w to its node's kᵢ, since both
//! its ends are at the node. Zero weights are allowed, and an edge of weight zero counts
//! for nothing.
//!
//! Campion differs from NetworkX only without weights. NetworkX's `modularity` counts a
//! self-loop of a `Graph` or `MultiGraph` with weight 1, and each parallel edge of a
//! `MultiGraph`, where Campion drops the self-loop and counts the parallel edges once.
//! Giving every edge weight 1 reproduces NetworkX's counting.
//!
//! # Agreement
//!
//! A partition is a labelling of the nodes, so `campion-clustering`'s
//! [`adjusted_rand_index`], exact, and [`normalised_mutual_information`], in `f64`,
//! compare two partitions directly. Both depend only on the blocks, not their labels:
//!
//! ```
//! use campion_network::modularity::{adjusted_rand_index, normalised_mutual_information};
//!
//! let found = [4, 4, 4, 9, 9, 9];
//! let planted = [0, 0, 0, 1, 1, 1];
//! assert_eq!(adjusted_rand_index(&found, &planted)?.numerator(), 1);
//! assert_eq!(normalised_mutual_information(&found, &planted)?, 1.0);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::HashMap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

pub use campion_clustering::agreement::{AgreementError, adjusted_rand_index, normalised_mutual_information};
use campion_graph::{EdgeId, NodeId, Ratio, SimpleGraph};

use crate::pagerank::Links;

/// The usual resolution, γ = 1.
pub const DEFAULT_RESOLUTION: Ratio = Ratio::from_integer(1);

/// The quality that a community search maximises.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Objective {
    /// Modularity, as [`Instance::modularity`] scores it.
    #[default]
    Modularity,
    /// The constant Potts model, as [`Instance::cpm`] scores it.
    Cpm,
}

/// A graph, with or without weights, whose partitions [`modularity`](Self::modularity)
/// and [`cpm`](Self::cpm) score.
///
/// It copies the edges that count, with their weights, and each node's weighted degree,
/// in time and space linear in the graph's size, so that scoring many partitions builds
/// them once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    node_count: u32,
    /// The edges that count, as [the module](self#multigraphs) describes.
    edges: Vec<WeightedEdge>,
    /// Each node's kᵢ, with a self-loop's weight twice.
    degrees: Vec<i128>,
    /// W, the sum of the weights of the edges.
    total_weight: i128,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct WeightedEdge {
    ends: [NodeId; 2],
    weight: i128,
}

/// A quality score as an exact integer multiple: the score is `scaled / scale`.
///
/// For modularity the scale is q·4W², and zero exactly when W is, where the score is 0;
/// for CPM it is q. Both are fixed by the instance and resolution, so two partitions of
/// one instance compare by `scaled` alone.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quality {
    pub scaled: i128,
    pub scale: i128,
}

impl Quality {
    /// Returns the score in `f64`, or 0 when the scale is zero.
    pub fn to_f64(self) -> f64 {
        if self.scale == 0 {
            return 0.0;
        }
        self.scaled as f64 / self.scale as f64
    }
}

impl Instance {
    /// Takes the simple graph underneath `links`, each edge of weight 1.
    ///
    /// # Errors
    ///
    /// [`ModularityError::Directed`] for a digraph.
    pub fn unweighted(links: Links<'_>) -> Result<Self, ModularityError> {
        let Links::Undirected(graph) = links else {
            return Err(ModularityError::Directed);
        };
        let simple = SimpleGraph::new(graph);
        let edges = (0..graph.node_count()).map(NodeId::new).flat_map(|node| {
            let later = simple
                .neighbours(node)
                .iter()
                .filter(move |&&neighbour| neighbour > node);
            later.map(move |&neighbour| WeightedEdge {
                ends: [node, neighbour],
                weight: 1,
            })
        });
        Ok(Self::new(graph.node_count(), edges.collect()))
    }

    /// Takes every edge of `links` with its weight, indexed by [`EdgeId`].
    ///
    /// # Errors
    ///
    /// [`ModularityError::Directed`] for a digraph,
    /// [`ModularityError::WeightCount`] without one weight per edge, and
    /// [`ModularityError::NegativeWeight`] for the first negative weight.
    pub fn weighted(links: Links<'_>, weights: &[i64]) -> Result<Self, ModularityError> {
        let Links::Undirected(graph) = links else {
            return Err(ModularityError::Directed);
        };
        if weights.len() != graph.edge_count() as usize {
            return Err(ModularityError::WeightCount {
                edges: graph.edge_count() as usize,
                weights: weights.len(),
            });
        }
        if let Some(position) = weights.iter().position(|&weight| weight < 0) {
            return Err(ModularityError::NegativeWeight {
                edge: EdgeId::new(position as u32),
            });
        }
        let edges = (graph.edges().iter().zip(weights))
            .map(|(&ends, &weight)| WeightedEdge {
                ends,
                weight: i128::from(weight),
            })
            .collect();
        Ok(Self::new(graph.node_count(), edges))
    }

    /// Returns the number of nodes, which a partition must label.
    pub fn node_count(&self) -> u32 {
        self.node_count
    }

    /// Returns the ends and weight of each edge that counts, as
    /// [the module](self#multigraphs) describes.
    pub(crate) fn weighted_edges(&self) -> impl Iterator<Item = ([NodeId; 2], i128)> + '_ {
        self.edges.iter().map(|edge| (edge.ends, edge.weight))
    }

    /// Returns W, the sum of the weights of the edges.
    pub(crate) fn total_weight(&self) -> i128 {
        self.total_weight
    }

    /// Returns the modularity of `partition` at `resolution`, scaled by q·4W², as
    /// [the module](self#definitions) defines it.
    ///
    /// # Errors
    ///
    /// [`ModularityError::PartitionLength`] unless `partition` labels each node, and
    /// [`ModularityError::Overflow`] if a scaled term overflows `i128`.
    pub fn modularity(&self, partition: &[usize], resolution: Ratio) -> Result<Quality, ModularityError> {
        let blocks = self.block_sums(partition)?;
        let overflow = ModularityError::Overflow;
        let (p, q) = (resolution.numerator(), resolution.denominator());
        let scale = (self.total_weight.checked_mul(self.total_weight))
            .and_then(|square| square.checked_mul(4))
            .and_then(|scaled| scaled.checked_mul(q))
            .ok_or(overflow)?;
        let squared_degrees = (blocks.iter())
            .try_fold(0i128, |sum, block| {
                sum.checked_add(block.degree.checked_mul(block.degree)?)
            })
            .ok_or(overflow)?;
        let inside = (q.checked_mul(4))
            .and_then(|scaled| scaled.checked_mul(self.total_weight))
            .and_then(|scaled| scaled.checked_mul(internal_weight(&blocks)))
            .ok_or(overflow)?;
        let expected = p.checked_mul(squared_degrees).ok_or(overflow)?;
        let scaled = inside.checked_sub(expected).ok_or(overflow)?;
        Ok(Quality { scaled, scale })
    }

    /// Returns the CPM quality of `partition` at `resolution`, scaled by q, as
    /// [the module](self#definitions) defines it.
    ///
    /// # Errors
    ///
    /// [`ModularityError::PartitionLength`] unless `partition` labels each node, and
    /// [`ModularityError::Overflow`] if a scaled term overflows `i128`.
    pub fn cpm(&self, partition: &[usize], resolution: Ratio) -> Result<Quality, ModularityError> {
        let blocks = self.block_sums(partition)?;
        let overflow = ModularityError::Overflow;
        let (p, q) = (resolution.numerator(), resolution.denominator());
        // A block has at most 2³² nodes, so its pairs, and their sum, fit.
        let pairs: i128 = blocks.iter().map(|block| block.nodes * (block.nodes - 1) / 2).sum();
        let inside = q.checked_mul(internal_weight(&blocks)).ok_or(overflow)?;
        let penalty = p.checked_mul(pairs).ok_or(overflow)?;
        let scaled = inside.checked_sub(penalty).ok_or(overflow)?;
        Ok(Quality { scaled, scale: q })
    }

    fn new(node_count: u32, edges: Vec<WeightedEdge>) -> Self {
        // A weight is below 2⁶³ and there are fewer than 2³² edges, so the sums fit.
        let mut degrees = vec![0; node_count as usize];
        for edge in &edges {
            for end in edge.ends {
                degrees[end.index()] += edge.weight;
            }
        }
        let total_weight = edges.iter().map(|edge| edge.weight).sum();
        Self {
            node_count,
            edges,
            degrees,
            total_weight,
        }
    }

    /// Sums each block's internal weight, degrees and nodes, with the blocks numbered in
    /// order of their label's first appearance.
    fn block_sums(&self, partition: &[usize]) -> Result<Vec<BlockSums>, ModularityError> {
        if partition.len() != self.node_count as usize {
            return Err(ModularityError::PartitionLength {
                nodes: self.node_count as usize,
                labels: partition.len(),
            });
        }
        let mut block_of_label = HashMap::new();
        let mut blocks: Vec<BlockSums> = Vec::new();
        let node_blocks: Vec<usize> = partition
            .iter()
            .map(|&label| {
                *block_of_label.entry(label).or_insert_with(|| {
                    blocks.push(BlockSums::default());
                    blocks.len() - 1
                })
            })
            .collect();
        for (&block, &degree) in node_blocks.iter().zip(&self.degrees) {
            blocks[block].degree += degree;
            blocks[block].nodes += 1;
        }
        for edge in &self.edges {
            let [first, second] = edge.ends.map(|end| node_blocks[end.index()]);
            if first == second {
                blocks[first].internal_weight += edge.weight;
            }
        }
        Ok(blocks)
    }
}

/// The sums over one block of a partition. Each is at most its sum over the whole graph,
/// which fits.
#[derive(Debug, Clone, Copy, Default)]
struct BlockSums {
    /// Lc, the weight of the edges inside the block.
    internal_weight: i128,
    /// dc, the sum of the block's degrees.
    degree: i128,
    /// nc, the number of the block's nodes.
    nodes: i128,
}

/// Returns ΣLc, which is at most W, so it fits.
fn internal_weight(blocks: &[BlockSums]) -> i128 {
    blocks.iter().map(|block| block.internal_weight).sum()
}

/// The reason an instance could not be built or a partition scored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModularityError {
    /// The graph is a digraph, and modularity here is for undirected graphs.
    Directed,
    /// The slice does not have one weight per edge.
    WeightCount { edges: usize, weights: usize },
    /// The weight of this edge, the first refused, is negative.
    NegativeWeight { edge: EdgeId },
    /// The partition labels `labels` nodes, and the graph has `nodes`.
    PartitionLength { nodes: usize, labels: usize },
    /// A scaled term overflows `i128`.
    Overflow,
}

impl Display for ModularityError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Directed => write!(formatter, "modularity needs an undirected graph"),
            Self::WeightCount { edges, weights } => {
                write!(formatter, "the graph has {edges} edges but {weights} weights")
            }
            Self::NegativeWeight { edge } => write!(formatter, "edge {} has a negative weight", edge.index()),
            Self::PartitionLength { nodes, labels } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes but the partition labels {labels}"
                )
            }
            Self::Overflow => write!(formatter, "a scaled quality term overflows 128 bits"),
        }
    }
}

impl Error for ModularityError {}
