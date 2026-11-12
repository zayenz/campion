//! Howard's policy iteration within one strongly connected component, as
//! [the module](super#the-algorithm) describes.

use campion_graph::{EdgeId, NodeId};

use super::{Instance, Mean};
use crate::single_source::Cycle;

/// Marks a node that no walk of [`Policy::least_policy_cycle`] has passed. A walk number
/// is a position in a component's nodes, below the node count, so none equals this.
const UNSEEN: u32 = u32::MAX;

/// A cycle of the policy with its mean, and the node on it from which the distances are
/// measured.
#[derive(Debug, Clone, Copy)]
pub(super) struct PolicyCycle {
    pub(super) mean: Mean,
    pub(super) root: NodeId,
}

/// Which edges [`Policy::reach_backwards`] may follow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reach {
    /// Only each tail's policy edge, which keeps the policy.
    AlongPolicy,
    /// Any edge of the component, which becomes the tail's policy.
    AnyEdge,
}

/// The policy and distances of every node, kept between components so that the buffers
/// are allocated once. Each component's entries are its own once it has been minimised.
pub(super) struct Policy<'i, 'a> {
    instance: &'i Instance<'a>,
    labels: &'i [u32],
    /// Each node's chosen edge out of it, inside its component.
    edges: Vec<Option<EdgeId>>,
    /// Each node's distance to the root under the scaled weights of the current mean.
    distances: Vec<i64>,
    /// Which walk of the cycle search passed each node, or [`UNSEEN`].
    walks: Vec<u32>,
    is_reached: Vec<bool>,
    queue: Vec<NodeId>,
}

impl<'i, 'a> Policy<'i, 'a> {
    pub(super) fn new(instance: &'i Instance<'a>, labels: &'i [u32]) -> Self {
        let nodes = instance.graph().node_count() as usize;
        Self {
            instance,
            labels,
            edges: vec![None; nodes],
            distances: vec![0; nodes],
            walks: vec![UNSEEN; nodes],
            is_reached: vec![false; nodes],
            queue: Vec::with_capacity(nodes),
        }
    }

    /// Returns each node's distance to its component's root, indexed by [`NodeId`], which
    /// certifies the component's least mean for the nodes of every minimised component.
    pub(super) fn distances(&self) -> &[i64] {
        &self.distances
    }

    /// Finds a cycle of least mean in `component`, whose nodes are `nodes`, which
    /// [`cycle_from`](Self::cycle_from) follows from its root. The component must have a
    /// cycle.
    pub(super) fn minimise(&mut self, component: u32, nodes: &[NodeId]) -> PolicyCycle {
        self.choose_lightest_edges(component, nodes);
        loop {
            let least = self.least_policy_cycle(nodes);
            self.measure_distances(component, nodes, least);
            if !self.improve(component, nodes, least.mean) {
                return least;
            }
        }
    }

    /// Returns the cycle that the policy follows from `root`, which must lie on one.
    pub(super) fn cycle_from(&self, root: NodeId) -> Cycle {
        let mut edges = Vec::new();
        let mut node = root;
        loop {
            let edge = self.edge_of(node);
            edges.push(edge);
            node = self.instance.graph().ends(edge)[1];
            if node == root {
                return Cycle { start: root, edges };
            }
        }
    }

    fn edge_of(&self, node: NodeId) -> EdgeId {
        self.edges[node.index()].expect("every node of a component with a cycle has a policy edge")
    }

    /// Starts each node of the component on its lightest edge, the first among equals.
    fn choose_lightest_edges(&mut self, component: u32, nodes: &[NodeId]) {
        let weights = self.instance.weights();
        for &node in nodes {
            self.edges[node.index()] = component_edges(self.instance, self.labels, component, node)
                .min_by_key(|&(edge, _)| weights[edge.index()])
                .map(|(edge, _)| edge);
        }
    }

    /// Returns the policy cycle of least mean, the first found among equals, rooted where
    /// the walk that found it entered it. Each node follows its policy edge, so a walk from
    /// every node in turn, stopping at a node already passed, finds every cycle once.
    fn least_policy_cycle(&mut self, nodes: &[NodeId]) -> PolicyCycle {
        for &node in nodes {
            self.walks[node.index()] = UNSEEN;
        }
        let mut least: Option<PolicyCycle> = None;
        for (walk, &start) in nodes.iter().enumerate() {
            let walk = walk as u32;
            let mut node = start;
            while self.walks[node.index()] == UNSEEN {
                self.walks[node.index()] = walk;
                node = self.instance.graph().ends(self.edge_of(node))[1];
            }
            if self.walks[node.index()] != walk {
                continue;
            }
            let mean = self.policy_cycle_mean(node);
            if least.is_none_or(|lowest| mean < lowest.mean) {
                least = Some(PolicyCycle { mean, root: node });
            }
        }
        least.expect("a component's policy has a cycle")
    }

    /// Returns the mean of the policy cycle through `root`.
    fn policy_cycle_mean(&self, root: NodeId) -> Mean {
        let mut weight = 0;
        let mut arcs = 0;
        let mut node = root;
        loop {
            let edge = self.edge_of(node);
            weight += self.instance.weights()[edge.index()];
            arcs += 1;
            node = self.instance.graph().ends(edge)[1];
            if node == root {
                return Mean::new(weight, arcs).expect("a cycle has an arc");
            }
        }
    }

    /// Gives each node of the component its distance to the root of `cycle` under the
    /// weights scaled by its mean: along the policy where it leads to the root, and
    /// otherwise along a breadth-first tree into the nodes already reached, which becomes
    /// the policy.
    fn measure_distances(&mut self, component: u32, nodes: &[NodeId], cycle: PolicyCycle) {
        let PolicyCycle { mean, root } = cycle;
        for &node in nodes {
            self.is_reached[node.index()] = false;
        }
        self.queue.clear();
        self.queue.push(root);
        self.is_reached[root.index()] = true;
        self.distances[root.index()] = 0;
        self.reach_backwards(component, mean, Reach::AlongPolicy);
        self.reach_backwards(component, mean, Reach::AnyEdge);
        debug_assert_eq!(self.queue.len(), nodes.len(), "every node reaches the root");
    }

    /// Reaches the unreached tails of the edges into the queued nodes, in breadth-first
    /// order from the start of the queue, by the edges that `reach` allows.
    fn reach_backwards(&mut self, component: u32, mean: Mean, reach: Reach) {
        let graph = self.instance.graph();
        let mut front = 0;
        while let Some(&node) = self.queue.get(front) {
            front += 1;
            for &arc in graph.in_arcs(node) {
                let (edge, tail) = (arc.edge(), graph.head(arc));
                let is_usable = match reach {
                    Reach::AlongPolicy => self.edges[tail.index()] == Some(edge),
                    Reach::AnyEdge => self.labels[tail.index()] == component && self.instance.is_present(edge),
                };
                if !is_usable || self.is_reached[tail.index()] {
                    continue;
                }
                self.is_reached[tail.index()] = true;
                self.edges[tail.index()] = Some(edge);
                self.distances[tail.index()] = self.distances[node.index()] + self.instance.scaled_weight(edge, mean);
                self.queue.push(tail);
            }
        }
    }

    /// Lowers the distance of each node with an edge to a node whose distance plus the
    /// scaled weight is lower, in node order and taking effect at once, and makes that edge
    /// its policy. Returns whether any distance fell.
    fn improve(&mut self, component: u32, nodes: &[NodeId], mean: Mean) -> bool {
        let mut is_improved = false;
        for &node in nodes {
            for (edge, head) in component_edges(self.instance, self.labels, component, node) {
                let candidate = self.distances[head.index()] + self.instance.scaled_weight(edge, mean);
                if candidate < self.distances[node.index()] {
                    self.distances[node.index()] = candidate;
                    self.edges[node.index()] = Some(edge);
                    is_improved = true;
                }
            }
        }
        is_improved
    }
}

/// Returns the edges of finite weight out of `node` whose heads are in `component`, with
/// those heads, in [`out_arcs`](campion_graph::Digraph::out_arcs) order.
fn component_edges<'i>(
    instance: &'i Instance<'_>,
    labels: &'i [u32],
    component: u32,
    node: NodeId,
) -> impl Iterator<Item = (EdgeId, NodeId)> + 'i {
    let graph = instance.graph();
    graph
        .out_arcs(node)
        .iter()
        .map(move |&arc| (arc.edge(), graph.head(arc)))
        .filter(move |&(edge, head)| labels[head.index()] == component && instance.is_present(edge))
}
