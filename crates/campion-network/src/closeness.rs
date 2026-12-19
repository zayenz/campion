//! Every node's closeness and harmonic closeness, by a search from every node of a
//! [`Graph`](campion_graph::Graph) or a [`Digraph`](campion_graph::Digraph).
//!
//! [`solve`] takes a [`distance::Instance`](crate::distance::Instance), with or without
//! weights, and returns the [`Closeness`] of every node, both variants at once, which
//! [`Instance::check_closeness`] recomputes by a slower route:
//!
//! ```
//! use campion_graph::{Graph, NodeId, Ratio};
//! use campion_network::closeness;
//! use campion_network::distance::Instance;
//!
//! // A path 0-1-2 and a node 3 on its own.
//! let graph = Graph::from_edges(4, &[0, 1], &[1, 2])?;
//!
//! let found = closeness::solve(&Instance::undirected(&graph));
//! // Node 1 is 1 from each of the two nodes that reach it, out of three others.
//! assert_eq!(found.of(NodeId::new(1)), Ratio::new(2 * 2, 3 * 2).unwrap());
//! assert_eq!(found.of(NodeId::new(0)), Ratio::new(2 * 2, 3 * 3).unwrap());
//! assert_eq!(found.of(NodeId::new(3)), Ratio::from_integer(0));
//! assert_eq!(found.harmonic(), [1.5, 2.0, 1.5, 0.0]);
//! assert_eq!(found.distance_total(), 8);
//! assert_eq!(Instance::undirected(&graph).check_closeness(&found), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Distances are those of [the distance module](crate::distance#multigraphs): self-loops
//! never help, and parallel edges count once without weights and by the lightest with
//! weights. A weight that is not strictly positive and finite is refused when the
//! instance is made, as a [`WeightError`](crate::distance::WeightError).
//!
//! # The measures
//!
//! Both measures of a node v take the distances d(u, v) *to* v from the nodes u ≠ v that
//! reach it. On a digraph these are incoming distances, as NetworkX takes them by default.
//!
//! - The closeness of v, with the Wasserman-Faust correction for nodes that do not reach
//!   it, as NetworkX's `closeness_centrality` defines it, is
//!   ((r − 1) / (n − 1)) · ((r − 1) / S), where n is the number of nodes, r the number
//!   that reach v, v included, and S the sum of their distances to v. It is 0 when no
//!   other node reaches v, and so on a graph of one node. It is an exact [`Ratio`], and
//!   [`Ratio::to_f64`] gives the `f64` convenience. Its parts cannot overflow: a distance
//!   is below 2⁶² by the [range rule](crate::distance#weights), so S is below 2⁹⁴ and
//!   S · (n − 1) below 2¹²⁶.
//! - The harmonic closeness of v, as NetworkX's `harmonic_centrality` defines it, is the
//!   sum of 1 / d(u, v). An exact value could need a denominator as large as the least
//!   common multiple of every distance, so it is an `f64`, summed in ascending order of u.
//!   Each term rounds twice, once converting d(u, v) and once dividing, and the sum of up
//!   to n − 1 positive terms rounds once per addition, so the relative error is below
//!   n · 2⁻⁵².
//!
//! [`Closeness::distance_total`] is the exact sum of every finite distance d(u, v) over
//! ordered pairs u ≠ v, so an undirected pair counts twice. It is the run record's cost.
//! An empty graph has no values and a total of 0.
//!
//! [`ClosenessWorkspace`] repeats a solve without allocating. The solve runs to
//! completion, so it takes no limits.
//!
//! # The algorithm
//!
//! The solve searches from every node u in ascending id order, breadth first or by
//! Dijkstra's algorithm with weights, and adds each finite distance d(u, v) to the sums of
//! v. That gives every node's incoming distances without reversing a digraph, in O(nm)
//! time without weights and O(n(m + n log n)) with them, and O(n + m) space.
//!
//! # The check
//!
//! No small certificate proves a closeness: the result does not show every distance it
//! comes from. [`Instance::check_closeness`] instead recomputes every value from the
//! Floyd-Warshall distances of [`DistanceMatrix`](crate::brute_force::DistanceMatrix),
//! which share nothing with the solve's searches, and compares them: the closeness and the
//! distance total exactly, and the harmonic closeness within its rounding. A pass means
//! that the two computations agree. The check takes O(n³) time and O(n²) space, so it
//! suits small and medium graphs and tests. [`Closeness::new`] builds a result from
//! elsewhere for it to compare.

use campion_graph::{NodeId, Ratio};

use crate::distance::{Instance, SearchWorkspace};

mod check;

pub use check::ClosenessViolation;

/// Finds the closeness and the harmonic closeness of every node of `instance`.
pub fn solve(instance: &Instance<'_>) -> Closeness {
    let mut workspace = ClosenessWorkspace::new();
    workspace.solve(instance);
    workspace.closeness
}

/// Each node's closeness and harmonic closeness, and the total distance they come from.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Closeness {
    /// The Wasserman-Faust closeness of node v at index v.
    by_node: Vec<Ratio>,
    /// The harmonic closeness of node v at index v.
    harmonic: Vec<f64>,
    /// The sum of every finite distance between two different nodes.
    distance_total: u128,
}

impl Closeness {
    /// Creates a result from each node's closeness and harmonic closeness, indexed by node
    /// id, and the distance total, such as a result from elsewhere for
    /// [`Instance::check_closeness`] to compare.
    pub fn new(by_node: Vec<Ratio>, harmonic: Vec<f64>, distance_total: u128) -> Self {
        Self {
            by_node,
            harmonic,
            distance_total,
        }
    }

    /// Returns each node's closeness, indexed by node id.
    pub fn as_slice(&self) -> &[Ratio] {
        &self.by_node
    }

    /// Returns the closeness of `node`. Panics if it is not a node.
    pub fn of(&self, node: NodeId) -> Ratio {
        self.by_node[node.index()]
    }

    /// Returns each node's harmonic closeness, indexed by node id.
    pub fn harmonic(&self) -> &[f64] {
        &self.harmonic
    }

    /// Returns the sum of every finite distance from one node to another, over ordered
    /// pairs.
    pub fn distance_total(&self) -> u128 {
        self.distance_total
    }
}

/// The buffers of [`solve`] and its last result, reused between calls.
///
/// Once it has solved an instance, a solve of an instance of the same kind, graph or
/// digraph, unweighted or weighted, with no more nodes and no more edges, allocates
/// nothing. A result replaces the one before it.
#[derive(Debug, Clone, Default)]
pub struct ClosenessWorkspace {
    search: SearchWorkspace,
    /// The sum of each node's distances from the other nodes that reach it.
    distance_sums: Vec<u128>,
    /// How many other nodes reach each node.
    reacher_counts: Vec<u32>,
    /// The result, whose harmonic closeness accumulates during the searches.
    closeness: Closeness,
}

impl ClosenessWorkspace {
    /// Creates a workspace with no buffers yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`solve`] does, and returns the result, which replaces the
    /// previous one.
    pub fn solve(&mut self, instance: &Instance<'_>) -> &Closeness {
        let nodes = instance.node_count();
        self.distance_sums.clear();
        self.distance_sums.resize(nodes as usize, 0);
        self.reacher_counts.clear();
        self.reacher_counts.resize(nodes as usize, 0);
        self.closeness.harmonic.clear();
        self.closeness.harmonic.resize(nodes as usize, 0.0);

        for source in (0..nodes).map(NodeId::new) {
            self.search.search(instance, source);
            self.add_distances_from(source);
        }

        let Closeness {
            by_node,
            distance_total,
            ..
        } = &mut self.closeness;
        by_node.clear();
        by_node.extend(
            (self.distance_sums.iter().zip(&self.reacher_counts))
                .map(|(&sum, &reachers)| wasserman_faust(nodes, reachers, sum)),
        );
        *distance_total = self.distance_sums.iter().sum();
        &self.closeness
    }

    /// Adds the distance from `source` to each other node it reached, by the last search,
    /// to that node's sums.
    fn add_distances_from(&mut self, source: NodeId) {
        let targets = (self.distance_sums.iter_mut())
            .zip(&mut self.reacher_counts)
            .zip(&mut self.closeness.harmonic)
            .enumerate();
        for (target, ((sum, reachers), harmonic)) in targets {
            let target = NodeId::new(target as u32);
            let Some(distance) = self.search.distance(target).filter(|_| target != source) else {
                continue;
            };
            *sum += u128::from(distance);
            *reachers += 1;
            *harmonic += 1.0 / distance as f64;
        }
    }
}

/// Returns the closeness of a node that `reachers` other nodes, of `nodes` in all, reach
/// at a total distance of `distance_sum`, or 0 if none reaches it.
fn wasserman_faust(nodes: u32, reachers: u32, distance_sum: u128) -> Ratio {
    if reachers == 0 {
        return Ratio::from_integer(0);
    }
    // Another node reaches this one, so there are two nodes at least and the distance sum
    // is positive, and below 2⁹⁴, so the parts are positive and fit, as the module
    // describes.
    let reachers = i128::from(reachers);
    let numerator = reachers * reachers;
    let denominator = distance_sum as i128 * i128::from(nodes - 1);
    Ratio::new(numerator, denominator).expect("the denominator is positive")
}
