//! Steps 4 and 5 of [the solve](super#the-algorithm) and the recentring of the potentials:
//! the searches over the residual arcs and what they send.

use campion_graph::{ArcId, NodeId};

use super::SspWorkspace;
use crate::FlowCost;
use crate::network::FlowProblem;

/// The kinds of Dijkstra search of [`SspWorkspace::search`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Search {
    /// From every node with excess, until a node with a deficit settles.
    ToDeficit,
    /// From every node, until every node settles.
    FromEveryNode,
}

impl<C: FlowCost> SspWorkspace<C> {
    /// Sends the excesses to the deficits along shortest residual paths, as step 4 of
    /// [the solve](super#the-algorithm) does, and returns whether it sent them all. If not,
    /// the last search settled exactly the nodes outside the cut. No residual arc may have
    /// a negative reduced cost on entry, and none has on return.
    pub(super) fn augment(&mut self, network: &impl FlowProblem<C>) -> bool {
        let mut unsent = self.gather_sources();
        // The potential of a virtual source with an arc of cost zero to each node with
        // excess, which keeps those arcs' reduced costs at least zero.
        let mut level = highest(self.sources.iter().map(|node| self.potentials[node.index()]));
        while unsent > 0 {
            let Some(deficit) = self.search(network, level, Search::ToDeficit) else {
                return false;
            };
            let reach = self.distances[deficit.index()];
            self.lower_settled_potentials(reach);
            level = level.minus(reach);
            unsent -= self.send_along_parents(network, deficit);
            self.drop_spent_sources();
        }
        true
    }

    /// Replaces the potentials with the least cost of a residual path that ends at each
    /// node, from any node, as [the module](super#the-algorithm) describes. No residual arc
    /// may have a negative reduced cost on entry, and none has on return.
    pub(super) fn recentre(&mut self, network: &impl FlowProblem<C>) {
        let level = highest(self.potentials.iter().copied());
        self.search(network, level, Search::FromEveryNode);
        for (potential, &distance) in self.potentials.iter_mut().zip(&self.distances) {
            *potential = distance.minus(root_key(level, *potential));
        }
    }

    /// Finds a feasible flow from the flows of step 1, as step 5 of
    /// [the solve](super#the-algorithm) does, by sending each excess along the fewest
    /// residual arcs to a deficit, and returns whether it sent every excess. If not, the
    /// last search settled exactly the nodes outside the cut.
    ///
    /// The excesses act as arcs from a virtual source and the deficits as arcs to a virtual
    /// sink, so this is Edmonds and Karp's maximum flow, with at most O(nm) paths.
    pub(super) fn find_feasible_flow(&mut self, network: &impl FlowProblem<C>) -> bool {
        let mut unsent = self.gather_sources();
        while unsent > 0 {
            let Some(deficit) = self.breadth_first_search(network) else {
                return false;
            };
            unsent -= self.send_along_parents(network, deficit);
            self.drop_spent_sources();
        }
        true
    }

    /// Lists the nodes with excess and returns their total excess.
    fn gather_sources(&mut self) -> i64 {
        self.sources.clear();
        let mut total = 0;
        for (node, &excess) in self.excesses.iter().enumerate() {
            if excess > 0 {
                self.sources.push(node_id(node));
                total += excess;
            }
        }
        total
    }

    fn drop_spent_sources(&mut self) {
        let excesses = &self.excesses;
        self.sources.retain(|node| excesses[node.index()] > 0);
    }

    /// Lowers the potential of each node the last search settled by `reach`, the distance
    /// of the deficit it reached, minus its own distance.
    fn lower_settled_potentials(&mut self, reach: C) {
        for &node in &self.touched {
            if self.settled[node.index()] {
                let potential = &mut self.potentials[node.index()];
                *potential = potential.plus(self.distances[node.index()].minus(reach));
            }
        }
    }

    /// Clears what the last search left, at the cost of the nodes it reached.
    fn clear_search(&mut self) {
        for &node in &self.touched {
            self.distances[node.index()] = C::INFINITY;
            self.settled[node.index()] = false;
        }
        self.touched.clear();
        self.heap.clear();
    }

    /// Runs Dijkstra's algorithm over the residual arcs with reduced costs, which are at
    /// least zero, from a virtual source at potential `level`. Its arc to each root has the
    /// reduced cost `level` minus the root's potential. On `f64` a reduced cost that
    /// rounding made negative counts as zero.
    ///
    /// Returns the deficit that settled for [`Search::ToDeficit`], and `None` when the heap
    /// ran out first or for [`Search::FromEveryNode`].
    fn search(&mut self, network: &impl FlowProblem<C>, level: C, search: Search) -> Option<NodeId> {
        self.clear_search();
        match search {
            Search::ToDeficit => {
                for position in 0..self.sources.len() {
                    self.push_root(self.sources[position], level);
                }
            }
            Search::FromEveryNode => {
                for node in 0..self.potentials.len() {
                    self.push_root(node_id(node), level);
                }
            }
        }
        let graph = network.graph();
        while let Some((distance, node)) = self.heap.pop() {
            if self.settled[node.index()] || distance > self.distances[node.index()] {
                continue;
            }
            self.settled[node.index()] = true;
            if search == Search::ToDeficit && self.excesses[node.index()] < 0 {
                return Some(node);
            }
            for &arc in graph.all_arcs(node) {
                let head = graph.head(arc);
                if self.settled[head.index()] || self.residual(network, arc) == 0 {
                    continue;
                }
                let candidate = distance.plus(at_least_zero(self.reduced_cost(network, arc)));
                self.lower_tentative(head, candidate, Some(arc));
            }
        }
        None
    }

    fn push_root(&mut self, root: NodeId, level: C) {
        let key = root_key(level, self.potentials[root.index()]);
        self.lower_tentative(root, key, None);
    }

    /// Records `distance` as `node`'s tentative distance, by way of `parent`, if it is
    /// below the one it has.
    fn lower_tentative(&mut self, node: NodeId, distance: C, parent: Option<ArcId>) {
        let current = self.distances[node.index()];
        if distance >= current {
            return;
        }
        if current.is_infinite() {
            self.touched.push(node);
        }
        self.distances[node.index()] = distance;
        self.parents[node.index()] = parent;
        self.heap.push((distance, node));
    }

    /// Searches breadth first along residual arcs from every node with excess, and returns
    /// the first node with a deficit that it reaches, or `None` if it reaches none.
    fn breadth_first_search(&mut self, network: &impl FlowProblem<C>) -> Option<NodeId> {
        self.clear_search();
        for position in 0..self.sources.len() {
            let source = self.sources[position];
            self.settled[source.index()] = true;
            self.parents[source.index()] = None;
            self.touched.push(source);
        }
        let graph = network.graph();
        let mut next = 0;
        while let Some(&node) = self.touched.get(next) {
            next += 1;
            for &arc in graph.all_arcs(node) {
                let head = graph.head(arc);
                if self.settled[head.index()] || self.residual(network, arc) == 0 {
                    continue;
                }
                self.settled[head.index()] = true;
                self.parents[head.index()] = Some(arc);
                self.touched.push(head);
                if self.excesses[head.index()] < 0 {
                    return Some(head);
                }
            }
        }
        None
    }
}

/// Returns the highest of `potentials`, or zero for none.
fn highest<C: FlowCost>(potentials: impl Iterator<Item = C>) -> C {
    potentials
        .reduce(|highest, potential| if potential > highest { potential } else { highest })
        .unwrap_or(C::ZERO)
}

/// Returns the reduced cost of the arc from a virtual source at potential `level` to a
/// node of potential `potential`, counting a negative one, which only rounding gives, as
/// zero.
fn root_key<C: FlowCost>(level: C, potential: C) -> C {
    at_least_zero(level.minus(potential))
}

fn at_least_zero<C: FlowCost>(cost: C) -> C {
    if cost < C::ZERO { C::ZERO } else { cost }
}

fn node_id(index: usize) -> NodeId {
    NodeId::new(index as u32)
}
