//! Howard's policy iteration for a cycle of least ratio, which
//! [`min_mean_cycle`](crate::min_mean_cycle) and [`min_ratio_cycle`](crate::min_ratio_cycle)
//! share, with the parts of their checks that do not depend on which.
//!
//! The ratio of a cycle is its total weight over its total time, and the mean is the ratio
//! when every edge takes time one. [`min_mean_cycle`](crate::min_mean_cycle#the-algorithm)
//! describes the algorithm in those terms, and it is the same with times: the weights
//! q·w − p of a mean p / q become q·w − p·t for an edge of time t.

use campion_graph::scc::SccWorkspace;
use campion_graph::{Digraph, EdgeId, Mask, NodeId, View};

use crate::min_ratio_cycle::{MinRatioCycleOutcome, Ratio, RatioCycle};

mod check;
mod policy;

pub(crate) use check::Fault;

use policy::{Policy, PolicyCycle};

/// A digraph with a weight and a time per edge that an instance has validated: no
/// time is negative, no cycle of edges of finite weight takes zero total time, and the
/// weights and times keep every sum of a solve in range.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CycleNetwork<'a> {
    pub(crate) graph: &'a Digraph,
    pub(crate) weights: &'a [i64],
    /// Each edge's time, indexed by [`EdgeId`], or `None` when every edge takes time one.
    pub(crate) times: Option<&'a [i64]>,
}

impl CycleNetwork<'_> {
    /// Returns whether `edge` has a finite weight, which makes it present.
    pub(crate) fn is_present(&self, edge: EdgeId) -> bool {
        self.weights[edge.index()] != i64::MAX
    }

    pub(crate) fn time(&self, edge: EdgeId) -> i64 {
        self.times.map_or(1, |times| times[edge.index()])
    }

    /// Returns q·w − p·t for the weight w and time t of `edge` and the ratio p / q, which
    /// the instance's range rule keeps in range for the ratio of any cycle.
    pub(crate) fn scaled_weight(&self, edge: EdgeId, ratio: Ratio) -> i64 {
        self.weights[edge.index()] * ratio.time() - ratio.weight() * self.time(edge)
    }

    /// Returns the total weight over the total time of `edges`, or `None` if they take no
    /// time. The range rule keeps both sums in range for at most n edges of finite weight.
    pub(crate) fn ratio_of(&self, edges: &[EdgeId]) -> Option<Ratio> {
        let weight = edges.iter().map(|edge| self.weights[edge.index()]).sum();
        let time = edges.iter().map(|&edge| self.time(edge)).sum();
        Ratio::new(weight, time)
    }
}

/// Finds a cycle of least ratio in `network`, or a topological order if the edges of
/// finite weight close no cycle.
pub(crate) fn solve(network: &CycleNetwork<'_>) -> MinRatioCycleOutcome {
    let components = Components::new(network);
    let mut policy = Policy::new(network, &components.labels);
    let mut ratios: Vec<Option<Ratio>> = vec![None; components.count()];
    let mut best: Option<PolicyCycle> = None;
    for (component, own_ratio) in ratios.iter_mut().enumerate() {
        if !components.has_cycle(network, component) {
            continue;
        }
        let least = policy.minimise(component as u32, components.nodes(component));
        *own_ratio = Some(least.ratio);
        if best.is_none_or(|best| least.ratio < best.ratio) {
            best = Some(least);
        }
    }
    let Some(PolicyCycle { ratio, root }) = best else {
        return MinRatioCycleOutcome::Infeasible {
            order: components.grouped_nodes,
        };
    };
    let potentials = combined_potentials(network, &components, &ratios, policy.distances(), ratio);
    MinRatioCycleOutcome::Optimal(RatioCycle {
        ratio,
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
    fn new(network: &CycleNetwork<'_>) -> Self {
        let graph = network.graph;
        let mut shown_edges = Mask::showing_all(graph.edge_count());
        for position in 0..graph.edge_count() as usize {
            if !network.is_present(EdgeId::new(position as u32)) {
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
    fn has_cycle(&self, network: &CycleNetwork<'_>, component: usize) -> bool {
        match self.nodes(component) {
            &[node] => network
                .graph
                .out_arcs(node)
                .iter()
                .any(|&arc| network.graph.head(arc) == node && network.is_present(arc.edge())),
            _ => true,
        }
    }
}

/// Combines each component's distances to its policy root into potentials for the least
/// ratio `ratio`, as [the algorithm](crate::min_mean_cycle#the-algorithm) describes.
/// `ratios` holds each component's own least ratio, or `None` for a component with no
/// cycle.
fn combined_potentials(
    network: &CycleNetwork<'_>,
    components: &Components,
    ratios: &[Option<Ratio>],
    distances: &[i64],
    ratio: Ratio,
) -> Vec<i64> {
    let local = local_potentials(components, ratios, distances, ratio);
    offset_potentials(network, components, &local, ratio)
}

/// Returns potentials that certify `ratio` along the arcs inside each component: each
/// component's distances, negated, scaled by q / q_c and rounded down, then shifted so that
/// the highest is zero. The nodes of a component with no cycle take zero.
///
/// Scaling is sound because no time is negative: q·w − p·t is at least q / q_c times
/// q_c·w − p_c·t when p / q ≤ p_c / q_c.
fn local_potentials(components: &Components, ratios: &[Option<Ratio>], distances: &[i64], ratio: Ratio) -> Vec<i64> {
    let mut local = vec![0; distances.len()];
    for (component, own_ratio) in ratios.iter().enumerate() {
        let Some(own_ratio) = own_ratio else { continue };
        let nodes = components.nodes(component);
        for &node in nodes {
            // A distance to the root is the negation of a potential.
            let scaled = -i128::from(distances[node.index()]) * i128::from(ratio.time());
            local[node.index()] = i64::try_from(scaled.div_euclid(i128::from(own_ratio.time())))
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
fn offset_potentials(network: &CycleNetwork<'_>, components: &Components, local: &[i64], ratio: Ratio) -> Vec<i64> {
    let graph = network.graph;
    let mut offsets = vec![0; components.count()];
    let mut potentials = vec![0; local.len()];
    for &node in &components.grouped_nodes {
        let component = components.labels[node.index()] as usize;
        potentials[node.index()] = local[node.index()] + offsets[component];
        for &arc in graph.out_arcs(node) {
            let head = graph.head(arc);
            let later = components.labels[head.index()] as usize;
            if later == component || !network.is_present(arc.edge()) {
                continue;
            }
            let allowed = potentials[node.index()] + network.scaled_weight(arc.edge(), ratio) - local[head.index()];
            offsets[later] = offsets[later].min(allowed);
        }
    }
    potentials
}
