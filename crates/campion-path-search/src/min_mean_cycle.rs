//! Minimum mean cycles of a weighted [`Digraph`], by Howard's policy iteration.
//!
//! The mean of a cycle is its total weight over its number of arcs. [`solve`] finds a
//! cycle of least mean in an [`Instance`], with potentials that prove no cycle has a lower
//! one, or a topological order that proves the digraph has no cycle at all. The instance
//! checks either without trusting the solve:
//!
//! ```
//! use campion_graph::Digraph;
//! use campion_path_search::min_mean_cycle::{Instance, Mean, MinMeanCycleOutcome, solve};
//!
//! // Nodes 0 and 1 form a cycle of mean 3 / 2, and node 2 a self-loop of mean 2.
//! let graph = Digraph::from_edges(3, &[0, 1, 1, 2], &[1, 0, 2, 2])?;
//! let instance = Instance::new(&graph, &[1, 2, 0, 2])?;
//! let MinMeanCycleOutcome::Optimal(found) = solve(&instance) else {
//!     panic!("the digraph has cycles");
//! };
//! assert_eq!(found.mean, Mean::new(3, 2).unwrap());
//! assert_eq!(instance.check_mean_cycle(&found), Ok(()));
//!
//! // Without the arc back to node 0 and the self-loop, nothing closes a cycle.
//! let chain = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
//! let instance = Instance::new(&chain, &[1, 2])?;
//! let MinMeanCycleOutcome::Infeasible { order } = solve(&instance) else {
//!     panic!("the chain has no cycle");
//! };
//! assert_eq!(instance.check_acyclic(&order), Ok(()));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! Weights are `i64`, so that the mean is an exact rational, [`Mean`]. An infinite
//! weight, `i64::MAX`, makes its edge absent, as everywhere in this crate. A self-loop of
//! finite weight is a cycle of one arc, and parallel edges are kept, each with its own
//! id. Only directed graphs are taken: in an undirected one an edge there and back is
//! already a cycle, so the least mean is that of the lightest edge.
//!
//! The mean is a function of the input: permuting the edges leaves it unchanged. The
//! cycle and the potentials can change with the edge order. A repeated call returns the
//! same result.
//!
//! # Certificate
//!
//! A [`MeanCycle`] holds a cycle of mean μ = p / q, weight p over q arcs, and an integer
//! potential d per node under which every arc from u to v of finite weight w has
//! d(v) ≤ d(u) + qw − p, a reduced weight that is not negative. Around any cycle these
//! inequalities add up to q times its weight minus p times its length, at least zero, so
//! no cycle has a mean below μ. The weights qw − p are scaled by q rather than shifted by
//! μ, which keeps the potentials integral.
//!
//! [`Instance::check_mean_cycle`] confirms a claim from the input alone. It requires, in
//! this order:
//!
//! 1. A cycle that [`single_source::Instance::check_cycle`] accepts: at least one edge and
//!    at most n, from a start that is a node, each edge of finite weight and leaving the
//!    node where the one before it ends, the last back into the start.
//! 2. A cycle whose weight over its length equals the claimed mean, as rationals.
//! 3. A potential per node.
//! 4. Every edge of finite weight with a reduced weight that is not negative, for the
//!    claimed mean's weight p and arcs q.
//!
//! The check of potentials computes in `i128`, which holds every q·w − p + d(u) − d(v), so
//! it is exact for any claimed potentials. It shares nothing with the solve but the rule
//! that an infinite weight makes its edge absent.
//!
//! A digraph whose edges of finite weight close no cycle has no mean to minimise. [`solve`]
//! then returns a topological order of its nodes, which [`Instance::check_acyclic`]
//! confirms: each node once, and every edge of finite weight from an earlier node to a
//! later one, so that a self-loop is refused.
//!
//! # The algorithm
//!
//! [`campion_graph::scc`] splits the edges of finite weight into strongly connected
//! components. Every cycle lies inside one, so each component with a cycle, of two nodes
//! or more or with a self-loop, is solved by itself, and the least of their means wins.
//!
//! Howard's policy iteration, as LEMON's `HowardMmc` implements it, chooses one arc out of
//! each node of the component, its policy, starting from the lightest. The policy's arcs
//! form cycles with trees that lead into them. Each iteration:
//!
//! 1. Takes the policy cycle of least mean p / q, and a node on it as the root.
//! 2. Gives each node its distance to the root under the weights qw − p: first along the
//!    policy into the root, then, for the nodes whose policy leads elsewhere, along a
//!    breadth-first tree of the component's arcs into the nodes already reached, which
//!    becomes their policy. The root's cycle stays in the policy, at total zero.
//! 3. Lowers the distance and changes the policy of any node with an arc that leads to a
//!    shorter distance. If none has one, the distances are potentials that certify p / q
//!    within the component, and the root's cycle is returned.
//!
//! Each iteration takes O(n + m) time for n nodes and m edges. The number of iterations
//! has no good bound in theory, but is small in practice, which is why Dasdan et al. found
//! it the fastest. The potentials of the components are then combined:
//!
//! - A component's distances certify its own mean p_c / q_c ≥ p / q. Scaling them by
//!   q / q_c and rounding down certifies p / q within the component, because rounding
//!   down keeps an inequality whose terms differ by an integer.
//! - The components are numbered in a topological order of their condensation, so each
//!   takes an offset, at most zero, that satisfies the arcs into it from earlier ones.
//!
//! - Y. Cochet-Terrasson, G. Cohen, S. Gaubert, M. McGettrick and J.-P. Quadrat, Numerical
//!   computation of spectral elements in max-plus algebra, IFAC Conference on System
//!   Structure and Control, 1998.
//! - A. Dasdan, S. S. Irani and R. K. Gupta, Efficient algorithms for optimum cycle mean
//!   and optimum cost to time ratio problems, Design Automation Conference, 1999.
//! - R. M. Karp, A characterization of the minimum cycle mean in a digraph, Discrete
//!   Mathematics 23, 1978, which [`brute_force::minimum_cycle_mean`] implements as the
//!   oracle.
//!
//! [`brute_force::minimum_cycle_mean`]: crate::brute_force::minimum_cycle_mean
//!
//! # Range
//!
//! The weights qw − p are the original weights scaled by up to n, so [`Instance::new`]
//! applies the [range rule of `single_source`](crate::single_source#range) to them, with
//! 2nW in place of W: with k = 4n rounded up to a power of two, 2knW must stay below
//! `i64::MAX`, and it refuses weights that break the rule as [`PathError::Overflow`]. So
//! with two nodes, k is 8, and the largest magnitude accepted is 2⁵⁸ − 1, where the
//! single-source rule accepts 2⁶⁰ − 1.
//!
//! The rule keeps every sum of a solve below 8n²W ≤ 2knW in magnitude. A cycle's weight
//! p is at most nW and q at most n, so a scaled weight is at most 2nW. A distance is a sum
//! along at most n − 1 arcs, and one improvement step adds at most another n arcs, so it
//! stays below 4n²W, and a distance plus a scaled weight too. Scaled to another mean, a
//! component's potentials span at most 4n²W, and the offsets along a chain of components
//! add at most the spans of its components and one scaled weight per arc between them, so
//! every potential is at least −6n²W. The scaling multiplies by q before it divides, which
//! it does in `i128`, and so are the comparisons of means.

use std::cmp::Ordering;

use campion_graph::scc::SccWorkspace;
use campion_graph::{Digraph, EdgeId, Mask, NodeId, View};

use crate::single_source::{self, Cycle, Network, PathError};

mod check;
mod howard;

pub use check::Violation;

use howard::{Policy, PolicyCycle};

/// A digraph with validated weights, which is what a solve takes and what a claimed result
/// is checked against. It borrows both.
#[derive(Debug, Clone, Copy)]
pub struct Instance<'a> {
    graph: &'a Digraph,
    /// The same digraph and weights as a single-source instance, for its check of a cycle.
    paths: single_source::Instance<'a, i64>,
}

impl<'a> Instance<'a> {
    /// Prepares a solve on `graph`. It checks, in this order, that there is one weight per
    /// edge, that no weight is `i64::MIN`, and that the weights are in the range that
    /// [the module](self#range) gives. It allocates nothing.
    pub fn new(graph: &'a Digraph, weights: &'a [i64]) -> Result<Self, PathError> {
        let paths = single_source::Instance::for_every_source(Network::Directed(graph), weights)?;
        let nodes = graph.node_count();
        let largest_scaled = single_source::largest_magnitude(weights)
            .checked_mul(2 * i64::from(nodes))
            .ok_or(PathError::Overflow)?;
        single_source::distance_limit(largest_scaled, nodes).ok_or(PathError::Overflow)?;
        Ok(Self { graph, paths })
    }

    /// Returns the digraph.
    pub fn graph(&self) -> &'a Digraph {
        self.graph
    }

    /// Returns the weight of each edge, indexed by [`EdgeId`].
    pub fn weights(&self) -> &'a [i64] {
        self.paths.weights()
    }

    /// Returns whether `edge` has a finite weight, which makes it present.
    fn is_present(&self, edge: EdgeId) -> bool {
        self.weights()[edge.index()] != i64::MAX
    }

    /// Returns q·w − p for the weight w of `edge` and the mean p / q, which the
    /// [range rule](self#range) keeps in range for any mean of a cycle.
    fn scaled_weight(&self, edge: EdgeId, mean: Mean) -> i64 {
        self.weights()[edge.index()] * i64::from(mean.arcs) - mean.weight
    }
}

/// The mean of a cycle: its weight over its number of arcs, an exact rational.
///
/// Means compare and equal as rationals, so 2 / 4 equals 1 / 2, while
/// [`weight`](Self::weight) and [`arcs`](Self::arcs) keep the cycle's own numbers.
#[derive(Debug, Clone, Copy)]
pub struct Mean {
    weight: i64,
    arcs: u32,
}

impl Mean {
    /// Returns the mean of `weight` over `arcs`, or `None` if `arcs` is zero.
    pub fn new(weight: i64, arcs: u32) -> Option<Self> {
        (arcs > 0).then_some(Self { weight, arcs })
    }

    /// Returns the total weight p of the mean p / q.
    pub fn weight(self) -> i64 {
        self.weight
    }

    /// Returns the number of arcs q of the mean p / q, which is at least one.
    pub fn arcs(self) -> u32 {
        self.arcs
    }
}

impl PartialEq for Mean {
    fn eq(&self, other: &Self) -> bool {
        self.cmp(other) == Ordering::Equal
    }
}

impl Eq for Mean {}

impl PartialOrd for Mean {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Mean {
    /// Compares p₁ / q₁ with p₂ / q₂ as p₁q₂ with p₂q₁, which `i128` holds exactly.
    fn cmp(&self, other: &Self) -> Ordering {
        let cross = |mean: &Self, by: &Self| i128::from(mean.weight) * i128::from(by.arcs);
        cross(self, other).cmp(&cross(other, self))
    }
}

/// A cycle of least mean, with the potentials that prove it, as
/// [the module](self#certificate) describes.
#[derive(Debug, Clone, PartialEq)]
pub struct MeanCycle {
    /// The cycle's own weight over its number of edges.
    pub mean: Mean,
    /// The cycle, its edges in order from its start back to it.
    pub cycle: Cycle,
    /// Each node's potential, indexed by [`NodeId`], under which every edge of finite
    /// weight w from u to v has d(v) ≤ d(u) + qw − p for the mean p / q. None is above zero.
    pub potentials: Vec<i64>,
}

/// The result of a solve.
#[derive(Debug, Clone, PartialEq)]
pub enum MinMeanCycleOutcome {
    /// A cycle of least mean.
    Optimal(MeanCycle),
    /// The edges of finite weight close no cycle, as `order` shows: every node once, and
    /// every edge of finite weight from an earlier node to a later one.
    Infeasible { order: Vec<NodeId> },
}

/// Finds a cycle of least mean in the instance, or a topological order if the edges of
/// finite weight close no cycle, by [the algorithm](self#the-algorithm) of the module.
pub fn solve(instance: &Instance<'_>) -> MinMeanCycleOutcome {
    let components = Components::new(instance);
    let mut policy = Policy::new(instance, &components.labels);
    let mut means: Vec<Option<Mean>> = vec![None; components.count()];
    let mut best: Option<PolicyCycle> = None;
    for (component, own_mean) in means.iter_mut().enumerate() {
        if !components.has_cycle(instance, component) {
            continue;
        }
        let least = policy.minimise(component as u32, components.nodes(component));
        *own_mean = Some(least.mean);
        if best.is_none_or(|best| least.mean < best.mean) {
            best = Some(least);
        }
    }
    let Some(PolicyCycle { mean, root }) = best else {
        return MinMeanCycleOutcome::Infeasible {
            order: components.grouped_nodes,
        };
    };
    let potentials = combined_potentials(instance, &components, &means, policy.distances(), mean);
    MinMeanCycleOutcome::Optimal(MeanCycle {
        mean,
        cycle: policy.cycle_from(root),
        potentials,
    })
}

/// The strongly connected components of the edges of finite weight.
struct Components {
    /// Each node's component, numbered in a topological order of the condensation.
    labels: Vec<u32>,
    /// The nodes in order of their component.
    grouped_nodes: Vec<NodeId>,
    /// Where each component's nodes start in `grouped_nodes`, and their end last.
    starts: Vec<usize>,
}

impl Components {
    fn new(instance: &Instance<'_>) -> Self {
        let graph = instance.graph();
        let mut shown_edges = Mask::showing_all(graph.edge_count());
        for position in 0..graph.edge_count() as usize {
            if !instance.is_present(EdgeId::new(position as u32)) {
                shown_edges.hide(position);
            }
        }
        let view = View {
            nodes: None,
            edges: Some(&shown_edges),
        };
        let mut workspace = SccWorkspace::new();
        workspace
            .solve_in(graph, view)
            .expect("the mask has one flag per edge of the graph");
        let labels: Vec<u32> = workspace
            .labels()
            .iter()
            .map(|label| label.expect("every node is shown"))
            .collect();
        let grouped_nodes = workspace.grouped_nodes().to_vec();
        let mut starts = vec![0; workspace.count() as usize + 1];
        for &node in &grouped_nodes {
            starts[labels[node.index()] as usize + 1] += 1;
        }
        for component in 0..workspace.count() as usize {
            starts[component + 1] += starts[component];
        }
        Self {
            labels,
            grouped_nodes,
            starts,
        }
    }

    fn count(&self) -> usize {
        self.starts.len() - 1
    }

    fn nodes(&self, component: usize) -> &[NodeId] {
        &self.grouped_nodes[self.starts[component]..self.starts[component + 1]]
    }

    /// Returns whether the component has a cycle: two nodes or more, or a self-loop of
    /// finite weight.
    fn has_cycle(&self, instance: &Instance<'_>, component: usize) -> bool {
        match self.nodes(component) {
            &[node] => instance
                .graph()
                .out_arcs(node)
                .iter()
                .any(|&arc| instance.graph().head(arc) == node && instance.is_present(arc.edge())),
            _ => true,
        }
    }
}

/// Combines each component's distances to its policy root into potentials for the least
/// mean `mean`, as [the algorithm](self#the-algorithm) describes. `means` holds each
/// component's own least mean, or `None` for a component with no cycle.
fn combined_potentials(
    instance: &Instance<'_>,
    components: &Components,
    means: &[Option<Mean>],
    distances: &[i64],
    mean: Mean,
) -> Vec<i64> {
    let local = local_potentials(components, means, distances, mean);
    offset_potentials(instance, components, &local, mean)
}

/// Returns potentials that certify `mean` along the arcs inside each component: each
/// component's distances, negated, scaled by q / q_c and rounded down, then shifted so that
/// the highest is zero. The nodes of a component with no cycle take zero.
fn local_potentials(components: &Components, means: &[Option<Mean>], distances: &[i64], mean: Mean) -> Vec<i64> {
    let mut local = vec![0; distances.len()];
    for (component, own_mean) in means.iter().enumerate() {
        let Some(own_mean) = own_mean else { continue };
        let nodes = components.nodes(component);
        for &node in nodes {
            // A distance to the root is the negation of a potential.
            let scaled = -i128::from(distances[node.index()]) * i128::from(mean.arcs);
            local[node.index()] = i64::try_from(scaled.div_euclid(i128::from(own_mean.arcs)))
                .expect("the range rule bounds a scaled potential");
        }
        let highest = nodes.iter().map(|node| local[node.index()]).max().unwrap_or(0);
        for &node in nodes {
            local[node.index()] -= highest;
        }
    }
    local
}

/// Adds to each component's `local` potentials an offset, at most zero, that satisfies the
/// arcs into it from earlier components, taking the components in their topological
/// numbering so that every such arc has been seen first.
fn offset_potentials(instance: &Instance<'_>, components: &Components, local: &[i64], mean: Mean) -> Vec<i64> {
    let graph = instance.graph();
    let mut offsets = vec![0; components.count()];
    let mut potentials = vec![0; local.len()];
    for &node in &components.grouped_nodes {
        let component = components.labels[node.index()] as usize;
        potentials[node.index()] = local[node.index()] + offsets[component];
        for &arc in graph.out_arcs(node) {
            let head = graph.head(arc);
            let later = components.labels[head.index()] as usize;
            if later == component || !instance.is_present(arc.edge()) {
                continue;
            }
            let allowed = potentials[node.index()] + instance.scaled_weight(arc.edge(), mean) - local[head.index()];
            offsets[later] = offsets[later].min(allowed);
        }
    }
    potentials
}
