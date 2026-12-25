//! Bottleneck assignment by a threshold search over Hopcroft-Karp matchings.

use campion_core::Cost;

use super::{AssignmentError, AssignmentOutcome, Instance, Model};
use crate::matching::MatchingWorkspace;
use crate::{EdgeId, Graph, Mask, NodeId, Sides, View};

/// Why the matching workspace accepts the instance's sides under any edge mask.
const SIDES_FIT: &str = "the instance confirmed that its sides fit every edge";

/// An assignment of a [`Graph`] whose largest pair cost is least.
#[derive(Debug, Clone, PartialEq)]
pub struct BottleneckAssignment<C> {
    /// The chosen edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The largest cost of `edges`, or zero if the smaller side is empty.
    pub bottleneck: C,
    /// Nodes of the smaller side, in ascending id order, with fewer neighbours than
    /// members along the pairs that cost less than `bottleneck`, so no assignment has a
    /// smaller largest cost. [`Instance::check_bottleneck`] takes it as the certificate.
    /// It is empty if the smaller side is.
    pub violator: Vec<NodeId>,
}

/// Finds an assignment of `graph` whose largest pair cost is least, as the
/// [module documentation](super#bottleneck-assignment) describes. `costs` has one cost
/// per edge, indexed by [`EdgeId`].
///
/// ```
/// use campion_graph::assignment::{AssignmentOutcome, Instance, bottleneck_assignment};
/// use campion_graph::{EdgeId, Graph, NodeId, Sides};
///
/// // The least-cost assignment, edges 0 and 1, costs 5 with a largest cost of 5.
/// let graph = Graph::from_edges(4, &[0, 1, 0, 1], &[2, 3, 3, 2])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
/// let costs = [0_i64, 5, 3, 3];
///
/// let AssignmentOutcome::Optimal(found) = bottleneck_assignment(&graph, &sides, &costs)? else {
///     panic!("the graph has a perfect matching");
/// };
/// assert_eq!(found.edges, [EdgeId::new(2), EdgeId::new(3)]);
/// assert_eq!(found.bottleneck, 3);
///
/// let instance = Instance::new(&graph, &sides, &costs)?;
/// assert_eq!(instance.check_bottleneck(&found.edges, &found.violator), Ok(3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn bottleneck_assignment<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
) -> Result<AssignmentOutcome<BottleneckAssignment<C>>, AssignmentError> {
    let instance = Instance::new(graph, sides, costs)?;
    Ok(ThresholdSearch::new(instance).run())
}

/// The state of one threshold search: the pairs that the current threshold shows, and
/// the matching of them that each probe repairs.
struct ThresholdSearch<'a, C> {
    instance: Instance<'a, C>,
    workspace: MatchingWorkspace,
    shown: Mask,
}

impl<'a, C: Cost + Copy> ThresholdSearch<'a, C> {
    fn new(instance: Instance<'a, C>) -> Self {
        Self {
            instance,
            workspace: MatchingWorkspace::new(),
            shown: Mask::showing_all(instance.graph.edge_count()),
        }
    }

    /// Matches every finite pair to see whether an assignment exists, and if one does,
    /// searches the thresholds for the least.
    fn run(mut self) -> AssignmentOutcome<BottleneckAssignment<C>> {
        if self.instance.side_sizes()[0] == 0 {
            return AssignmentOutcome::Optimal(BottleneckAssignment {
                edges: Vec::new(),
                bottleneck: C::ZERO,
                violator: Vec::new(),
            });
        }
        self.show_up_to(C::INFINITY);
        let view = View {
            nodes: None,
            edges: Some(&self.shown),
        };
        self.workspace
            .maximum_bipartite_in(self.instance.graph, self.instance.sides, view)
            .expect(SIDES_FIT);
        if !self.is_complete() {
            return AssignmentOutcome::Infeasible {
                violator: self.violator(),
            };
        }
        AssignmentOutcome::Optimal(self.search_thresholds())
    }

    /// Binary-searches the distinct finite costs for the least that covers the smaller
    /// side, starting from a complete matching of every finite pair.
    fn search_thresholds(&mut self) -> BottleneckAssignment<C> {
        let thresholds = distinct_finite_costs(&self.instance);
        // Every threshold below index `low` leaves the smaller side uncovered, and the one
        // at `high` covers it, with `edges` and `violator` the evidence of each.
        let (mut low, mut high) = (0, thresholds.len() - 1);
        let mut edges = self.workspace.edges().to_vec();
        let mut violator = None;
        while low < high {
            let middle = low + (high - low) / 2;
            if self.covers_at(thresholds[middle]) {
                high = middle;
                edges = self.workspace.edges().to_vec();
            } else {
                low = middle + 1;
                violator = Some(self.violator());
            }
        }
        // If no probe failed, the bottleneck is the least cost, so no pair costs less and
        // any node of the smaller side has no neighbour along them.
        let violator = violator.unwrap_or_else(|| vec![self.first_of_smaller_side()]);
        BottleneckAssignment {
            edges,
            bottleneck: thresholds[high],
            violator,
        }
    }

    /// Shows the finite pairs that cost at most `threshold`, repairs the matching held
    /// into a maximum matching of them, and returns whether it covers the smaller side.
    /// The repair keeps the visible pairs of the matching, so after a higher threshold
    /// it restores what the hidden pairs cost, and after a lower one it augments.
    fn covers_at(&mut self, threshold: C) -> bool {
        self.show_up_to(threshold);
        let view = View {
            nodes: None,
            edges: Some(&self.shown),
        };
        self.workspace
            .repair(self.instance.graph, self.instance.sides, view)
            .expect(SIDES_FIT);
        self.is_complete()
    }

    /// Shows exactly the edges of finite cost at most `threshold`. Self-loops never
    /// match, whatever the mask shows of them.
    fn show_up_to(&mut self, threshold: C) {
        for (index, &cost) in self.instance.costs.iter().enumerate() {
            if !cost.is_infinite() && cost <= threshold {
                self.shown.show(index);
            } else {
                self.shown.hide(index);
            }
        }
    }

    /// Returns whether the matching held covers the smaller side. Each matched edge
    /// uses one node of that side, so it does when it has as many edges as that side has
    /// nodes.
    fn is_complete(&self) -> bool {
        self.workspace.edges().len() == self.instance.side_sizes()[0] as usize
    }

    /// Returns, in ascending id order, the Hall set of the first node of the smaller side
    /// that the matching held, which is maximum for the pairs shown, leaves free.
    fn violator(&mut self) -> Vec<NodeId> {
        let mates = self.workspace.mates();
        let free = (0..self.instance.graph.node_count())
            .map(NodeId::new)
            .find(|&node| self.instance.is_on_smaller_side(node) && mates[node.index()].is_none())
            .expect("a matching that misses a node of the smaller side leaves it free");
        let view = View {
            nodes: None,
            edges: Some(&self.shown),
        };
        let mut violator = self
            .workspace
            .hall_set(self.instance.graph, view, free)
            .expect("the free node is visible, and the matching is maximum for the view")
            .to_vec();
        violator.sort_unstable();
        violator
    }

    fn first_of_smaller_side(&self) -> NodeId {
        (0..self.instance.graph.node_count())
            .map(NodeId::new)
            .find(|&node| self.instance.is_on_smaller_side(node))
            .expect("the smaller side is not empty")
    }
}

/// Returns the distinct costs of the pairs, in ascending order.
fn distinct_finite_costs<C: Cost + Copy>(instance: &Instance<'_, C>) -> Vec<C> {
    let mut costs: Vec<C> = instance.pairs().map(|pair| pair.cost).collect();
    costs.sort_unstable_by(|first, second| first.partial_cmp(second).expect("valid finite costs are ordered"));
    costs.dedup();
    costs
}
