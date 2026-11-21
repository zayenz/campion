//! Steps 2 and 3 of [the solve](super#the-algorithm), which leave no residual arc with a
//! negative reduced cost or find a negative cycle of infinite edges.

use campion_graph::{ArcId, NodeId};

use super::{InfiniteArcs, Rounding, SspWorkspace};
use crate::FlowCost;
use crate::network::FlowProblem;

impl<C: FlowCost> SspWorkspace<C> {
    /// Lowers the potentials so that no infinite edge has a negative reduced cost, or
    /// stores a negative cycle of infinite edges, by Bellman-Ford over the forward arcs of
    /// the infinite edges with reduced costs, from a virtual source joined to every node at
    /// distance zero.
    ///
    /// Each round relaxes the arcs out of the nodes whose distance fell in the round
    /// before, from that round's distances, so a distance in round r is the reduced cost
    /// of a walk of at most r arcs, as [the range](super#range) needs. Without a negative
    /// cycle, a shortest path has at most n − 1 arcs, so a distance that falls in round n
    /// shows one, and its parents lead to it.
    ///
    /// On `f64` it returns [`Rounding`] for a cycle whose costs, summed from zero in cycle
    /// order, are not below zero.
    pub(super) fn fit_infinite_arcs(&mut self, network: &impl FlowProblem<C>) -> Result<InfiniteArcs, Rounding> {
        let graph = network.graph();
        // Every node starts at distance zero, so only an infinite edge with a negative
        // reduced cost can lower a distance, and the first round scans from their tails.
        for (index, &[tail, _]) in graph.edges().iter().enumerate() {
            let arc = ArcId::new(2 * index as u32);
            if self.is_negative_infinite_arc(network, arc) && !self.is_lowered[tail.index()] {
                self.is_lowered[tail.index()] = true;
                self.lowered.push(tail);
            }
        }
        if self.lowered.is_empty() {
            return Ok(InfiniteArcs::Fitted);
        }
        self.distances.fill(C::ZERO);
        let rounds = graph.node_count();
        for round in 1..=rounds {
            self.frontier.clear();
            for &node in &self.lowered {
                self.is_lowered[node.index()] = false;
                self.frontier.push((node, self.distances[node.index()]));
            }
            self.lowered.clear();
            for position in 0..self.frontier.len() {
                let (tail, distance) = self.frontier[position];
                for &arc in graph.out_arcs(tail) {
                    if !network.arc(arc.edge().index()).is_infinite() {
                        continue;
                    }
                    let head = graph.head(arc);
                    let candidate = distance.plus(self.reduced_cost(network, arc));
                    if candidate >= self.distances[head.index()] {
                        continue;
                    }
                    self.distances[head.index()] = candidate;
                    self.parents[head.index()] = Some(arc);
                    if round == rounds {
                        return self.close_cycle(network, head);
                    }
                    if !self.is_lowered[head.index()] {
                        self.is_lowered[head.index()] = true;
                        self.lowered.push(head);
                    }
                }
            }
            if self.lowered.is_empty() {
                break;
            }
        }
        for (potential, &distance) in self.potentials.iter_mut().zip(&self.distances) {
            *potential = potential.plus(distance);
        }
        self.distances.fill(C::INFINITY);
        Ok(InfiniteArcs::Fitted)
    }

    /// Returns whether `arc` is the forward arc of an infinite edge with a negative reduced
    /// cost.
    fn is_negative_infinite_arc(&self, network: &impl FlowProblem<C>, arc: ArcId) -> bool {
        network.arc(arc.edge().index()).is_infinite() && self.reduced_cost(network, arc) < C::ZERO
    }

    /// Stores the cycle of parent arcs that `lowered`, a node whose distance fell in the
    /// last round, leads back to, in cycle order.
    ///
    /// The round in which a node's distance last fell is at most one more than its
    /// parent's, so following n parents from `lowered` never meets a node without one, and
    /// lands on a cycle. A cycle among the parents is negative in exact arithmetic.
    fn close_cycle(&mut self, network: &impl FlowProblem<C>, lowered: NodeId) -> Result<InfiniteArcs, Rounding> {
        let graph = network.graph();
        let parents = &self.parents;
        let parent_tail = |node: NodeId| {
            let arc = parents[node.index()].expect("a node behind a lowered node has a parent");
            graph.head(arc.rev())
        };
        let mut start = lowered;
        for _ in 0..graph.node_count() {
            start = parent_tail(start);
        }
        self.cycle.clear();
        let mut node = start;
        loop {
            let arc = parents[node.index()].expect("a node on the cycle has a parent");
            self.cycle.push(arc.edge());
            node = parent_tail(node);
            if node == start {
                break;
            }
        }
        self.cycle.reverse();
        let cost = self
            .cycle
            .iter()
            .try_fold(C::ZERO, |sum, edge| sum.checked_plus(network.arc(edge.index()).cost));
        match cost {
            Some(cost) if cost < C::ZERO => Ok(InfiniteArcs::NegativeCycle),
            _ => Err(Rounding),
        }
    }

    /// Moves each edge's flow to fit its reduced cost, and the excesses to match, so that
    /// no residual arc has a negative reduced cost: a finite edge with a negative reduced
    /// cost to its capacity, and an edge with a positive one to its lower bound. An edge of
    /// reduced cost zero keeps its flow, and a self-loop moves no excess. After step 2 no
    /// infinite edge has a negative reduced cost, except through rounding on `f64`, which
    /// the searches absorb.
    ///
    /// Flows that start at their lower bounds only rise, which is how negative costs are
    /// paid for. A carried flow can also fall.
    pub(super) fn fit_flows_to_reduced_costs(&mut self, network: &impl FlowProblem<C>) {
        let graph = network.graph();
        for (index, (&[tail, head], arc)) in graph.edges().iter().zip(network.arcs()).enumerate() {
            let reduced_cost = self.reduced_cost(network, ArcId::new(2 * index as u32));
            let fitted = if reduced_cost < C::ZERO && !arc.is_infinite() {
                arc.capacity
            } else if reduced_cost > C::ZERO {
                arc.lower
            } else {
                continue;
            };
            let rise = fitted - self.flows[index];
            self.flows[index] = fitted;
            self.excesses[tail.index()] -= rise;
            self.excesses[head.index()] += rise;
        }
    }
}
