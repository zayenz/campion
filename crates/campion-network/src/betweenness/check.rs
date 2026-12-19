//! The check of a [`Betweenness`] against its instance, by a slower recomputation from
//! all-pairs distances and path counts that shares nothing with the solve but the instance.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{EdgeId, NodeId};

use super::{Betweenness, Options};
use crate::brute_force::{DistanceMatrix, lightest_lengths};
use crate::distance::Instance;

impl Instance<'_> {
    /// Confirms that `betweenness`, solved under `options`, agrees with a recomputation
    /// from every distance and every shortest-path count of this instance.
    ///
    /// The recomputation finds every distance by the Floyd-Warshall algorithm of
    /// [`DistanceMatrix::of`], counts the shortest paths σ(s, t) between every pair in a
    /// checked `u128`, and sums each node's pair dependencies
    /// σ(s, v) σ(v, t) / σ(s, t) and each edge's shares straight from those counts. It
    /// then scales them as [the module](super#normalisation) describes.
    ///
    /// It requires, in this order:
    ///
    /// 1. One value per node and one per edge.
    /// 2. Every shortest-path count to fit a `u128`; otherwise it cannot recompute, and
    ///    reports [`BetweennessViolation::CountOverflow`], which says nothing about the
    ///    result.
    /// 3. Each node's value, in ascending id order, and then each edge's, to lie within a
    ///    relative (n + 3)² · 2⁻⁵¹ of the recomputed one. That covers the solve's rounding
    ///    bound with exact counts, (n + 3)² · 2⁻⁵³, and the recomputation's own, which is
    ///    smaller. A value whose exact value is 0 must be 0.
    ///
    /// It counts exactly whatever `options.counting` says, so a result solved with
    /// [`Counting::Float`](super::Counting::Float) is sure to pass only while its counts
    /// stay below 2⁵³, where they are exact too.
    ///
    /// No small certificate proves a betweenness, so a pass means agreement with this
    /// recomputation, not a proof independent of it. It takes O(n³ + nm) time and O(n²)
    /// space, so it suits small and medium graphs and tests.
    pub fn check_betweenness(&self, betweenness: &Betweenness, options: &Options) -> Result<(), BetweennessViolation> {
        let (nodes, edges) = (self.node_count() as usize, self.edge_count() as usize);
        let (claimed_nodes, claimed_edges) = (betweenness.as_slice(), betweenness.edges());
        if claimed_nodes.len() != nodes {
            return Err(BetweennessViolation::Length {
                nodes,
                length: claimed_nodes.len(),
            });
        }
        if claimed_edges.len() != edges {
            return Err(BetweennessViolation::EdgeLength {
                edges,
                length: claimed_edges.len(),
            });
        }

        let found = recompute(self, options).ok_or(BetweennessViolation::CountOverflow)?;
        let tolerance = ((nodes + 3) * (nodes + 3)) as f64 * 2f64.powi(-51);
        // Written so that a NaN claim fails it.
        let agrees = |(claimed, found): (&f64, &f64)| (claimed - found).abs() <= tolerance * found;
        if let Some(index) = (claimed_nodes.iter().zip(found.as_slice())).position(|pair| !agrees(pair)) {
            return Err(BetweennessViolation::NodeMismatch {
                node: NodeId::new(index as u32),
                claimed: claimed_nodes[index],
                found: found.as_slice()[index],
            });
        }
        if let Some(index) = (claimed_edges.iter().zip(found.edges())).position(|pair| !agrees(pair)) {
            return Err(BetweennessViolation::EdgeMismatch {
                edge: EdgeId::new(index as u32),
                claimed: claimed_edges[index],
                found: found.edges()[index],
            });
        }
        Ok(())
    }
}

/// Returns the betweenness of every node and edge of `instance` under `options`, from its
/// all-pairs distances and path counts, or `None` if a count does not fit a `u128`.
fn recompute(instance: &Instance<'_>, options: &Options) -> Option<Betweenness> {
    let matrix = DistanceMatrix::of(instance);
    let paths = ShortestPaths::of(instance, &matrix)?;
    let nodes = instance.node_count() as usize;
    let mut by_node = vec![0.0; nodes];
    let mut by_edge = vec![0.0; instance.edge_count() as usize];
    for source in 0..nodes {
        let dependencies = paths.dependencies_on(source);
        by_node
            .iter_mut()
            .zip(&dependencies)
            .for_each(|(value, dependency)| *value += dependency);
        for (value, ([first, second], length)) in by_edge.iter_mut().zip(instance.edge_lengths()) {
            let (first, second) = (first.index(), second.index());
            if first == second {
                continue;
            }
            *value += paths.step_share(source, first, second, length, &dependencies);
            if !instance.is_directed() {
                *value += paths.step_share(source, second, first, length, &dependencies);
            }
        }
    }
    if options.endpoints {
        add_endpoints(&matrix, &mut by_node);
    }
    scale(instance, options, &mut by_node, &mut by_edge);
    Some(Betweenness::new(by_node, by_edge))
}

/// The distances between every pair of nodes and the number of shortest paths for each.
struct ShortestPaths<'m> {
    matrix: &'m DistanceMatrix,
    /// The number of shortest paths from node s to node t at s · n + t: 1 from a node to
    /// itself, and 0 to a node it does not reach.
    counts: Vec<u128>,
}

impl<'m> ShortestPaths<'m> {
    /// Counts the shortest paths between every pair of nodes of `instance`, whose
    /// distances `matrix` holds, or returns `None` if a count does not fit a `u128`.
    fn of(instance: &Instance<'_>, matrix: &'m DistanceMatrix) -> Option<Self> {
        let nodes = instance.node_count() as usize;
        let lightest = lightest_lengths(instance);
        let distance = |from: usize, to: usize| matrix.distance(NodeId::new(from as u32), NodeId::new(to as u32));
        let mut counts = vec![0; nodes * nodes];
        for (source, row) in counts.chunks_mut(nodes.max(1)).enumerate() {
            // Lengths are positive, so every node's predecessors on a shortest path from
            // the source come before it in this order, and the source comes first.
            let mut order: Vec<usize> = (0..nodes).filter(|&to| distance(source, to).is_some()).collect();
            order.sort_by_key(|&to| distance(source, to));
            row[source] = 1;
            for &to in &order[1..] {
                let to_distance = distance(source, to);
                let mut count: u128 = 0;
                for from in 0..nodes {
                    let (Some(from_distance), Some(length)) = (distance(source, from), lightest[from * nodes + to])
                    else {
                        continue;
                    };
                    // Every distance and length is below 2⁶² by the range rule, so the sum
                    // fits.
                    if Some(from_distance + length) == to_distance {
                        count = count.checked_add(row[from])?;
                    }
                }
                row[to] = count;
            }
        }
        Some(Self { matrix, counts })
    }

    fn node_count(&self) -> usize {
        self.matrix.node_count() as usize
    }

    fn distance(&self, from: usize, to: usize) -> Option<u64> {
        self.matrix.distance(NodeId::new(from as u32), NodeId::new(to as u32))
    }

    fn count(&self, from: usize, to: usize) -> u128 {
        self.counts[from * self.node_count() + to]
    }

    /// Returns whether `via` lies on a shortest path from `from` to `to`.
    fn is_on_shortest_path(&self, from: usize, via: usize, to: usize) -> bool {
        let (Some(first), Some(second), Some(whole)) = (
            self.distance(from, via),
            self.distance(via, to),
            self.distance(from, to),
        ) else {
            return false;
        };
        first + second == whole
    }

    /// Returns each node v's dependency on `source`, the sum of σ(s, v) σ(v, t) / σ(s, t)
    /// over the targets t other than v that it lies on a shortest path to, and 0 for the
    /// source itself.
    fn dependencies_on(&self, source: usize) -> Vec<f64> {
        let nodes = self.node_count();
        let dependency = |via: usize| -> f64 {
            (0..nodes)
                .filter(|&to| to != via && self.is_on_shortest_path(source, via, to))
                // A shortest path through v splits into one to v and one from it in a
                // single way, so the product counts some of the σ(s, t) paths and fits.
                .map(|to| (self.count(source, via) * self.count(via, to)) as f64 / self.count(source, to) as f64)
                .sum()
        };
        (0..nodes)
            .map(|via| if via == source { 0.0 } else { dependency(via) })
            .collect()
    }

    /// Returns the share of the shortest paths from `source` s that take the step from
    /// `from` a to `to` b of `length`, given each node's dependency δ on s: 0 unless the
    /// step keeps a path from s shortest, and otherwise σ(s, a) / σ(s, b) · (1 + δ(b)),
    /// which is the sum of σ(s, a) σ(b, t) / σ(s, t) over the targets t that b lies on a
    /// shortest path to, b included.
    fn step_share(&self, source: usize, from: usize, to: usize, length: u64, dependencies: &[f64]) -> f64 {
        let (Some(from_distance), Some(to_distance)) = (self.distance(source, from), self.distance(source, to)) else {
            return 0.0;
        };
        if from_distance + length != to_distance {
            return 0.0;
        }
        self.count(source, from) as f64 / self.count(source, to) as f64 * (1.0 + dependencies[to])
    }
}

/// Adds to each node of `matrix` 1 for every other node it reaches and every other node
/// that reaches it.
fn add_endpoints(matrix: &DistanceMatrix, by_node: &mut [f64]) {
    let nodes = || (0..matrix.node_count()).map(NodeId::new);
    for (node, value) in nodes().zip(by_node) {
        let reached = nodes().filter(|&to| to != node && matrix.distance(node, to).is_some());
        let reaching = nodes().filter(|&from| from != node && matrix.distance(from, node).is_some());
        *value += (reached.count() + reaching.count()) as f64;
    }
}

/// Scales the sums over ordered pairs of `instance` as [the module](super#normalisation)
/// describes for `options`.
fn scale(instance: &Instance<'_>, options: &Options, by_node: &mut [f64], by_edge: &mut [f64]) {
    let nodes = f64::from(instance.node_count());
    let per_pair = |pairs_of: f64| {
        if pairs_of < 2.0 {
            return 1.0;
        }
        1.0 / (pairs_of * (pairs_of - 1.0))
    };
    let (node_scale, edge_scale) = match (options.normalized, instance.is_directed()) {
        (true, _) => (
            per_pair(if options.endpoints { nodes } else { nodes - 1.0 }),
            per_pair(nodes),
        ),
        (false, true) => (1.0, 1.0),
        (false, false) => (0.5, 0.5),
    };
    by_node.iter_mut().for_each(|value| *value *= node_scale);
    by_edge.iter_mut().for_each(|value| *value *= edge_scale);
}

/// The first reason [`Instance::check_betweenness`] found that a [`Betweenness`]
/// disagrees with its recomputation, or that it could not recompute it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BetweennessViolation {
    /// The result does not have one value per node.
    Length { nodes: usize, length: usize },
    /// The result does not have one value per edge.
    EdgeLength { edges: usize, length: usize },
    /// A shortest-path count exceeds `u128::MAX`, so the check cannot recompute the values.
    /// This says nothing about the result.
    CountOverflow,
    /// This node's value is farther from the recomputed one than rounding allows.
    NodeMismatch { node: NodeId, claimed: f64, found: f64 },
    /// This edge's value is farther from the recomputed one than rounding allows.
    EdgeMismatch { edge: EdgeId, claimed: f64, found: f64 },
}

impl Display for BetweennessViolation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Length { nodes, length } => {
                write!(formatter, "the result has {length} node values for {nodes} nodes")
            }
            Self::EdgeLength { edges, length } => {
                write!(formatter, "the result has {length} edge values for {edges} edges")
            }
            Self::CountOverflow => write!(
                formatter,
                "a shortest-path count does not fit in 128 bits, so the check cannot recompute the betweenness"
            ),
            Self::NodeMismatch { node, claimed, found } => write!(
                formatter,
                "node {} has betweenness {found}, not the claimed {claimed}",
                node.index()
            ),
            Self::EdgeMismatch { edge, claimed, found } => write!(
                formatter,
                "edge {} has betweenness {found}, not the claimed {claimed}",
                edge.index()
            ),
        }
    }
}

impl Error for BetweennessViolation {}
