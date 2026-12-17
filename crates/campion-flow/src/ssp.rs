//! Minimum-cost flow by successive shortest paths.
//!
//! [`solve`] takes a [`Network`] with `i64` or `f64` costs and returns its
//! [`FlowOutcome`]: an optimal flow with node potentials, a cut that proves it infeasible,
//! or a feasible flow and a negative cycle of infinite edges that prove it unbounded. Each
//! carries the certificate that [the network's checks](crate::network#certificates)
//! confirm:
//!
//! ```
//! use campion_flow::ssp::solve;
//! use campion_flow::{Arc, FlowOutcome, Network};
//! use campion_graph::Digraph;
//!
//! // Node 0 sends 2 units to node 2, directly or more cheaply through node 1, whose
//! // arcs carry one unit each.
//! let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
//! let arcs = vec![
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 1, cost: 1 },
//!     Arc { lower: 0, capacity: 5, cost: 3 },
//! ];
//! let network = Network::new(graph, vec![2, 0, -2], arcs)?;
//!
//! let FlowOutcome::Optimal(optimal) = solve(&network)? else { panic!("the network is feasible") };
//! assert_eq!(optimal.flows, [1, 1, 1]);
//! assert_eq!(network.check_optimal(&optimal), Ok(5));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! [`SspWorkspace`] is the same solve for a caller that repeats it on networks that
//! differ a little. It keeps its buffers, so a repeated solve allocates nothing, and
//! [`solve_warm`](SspWorkspace::solve_warm) starts from the potentials it holds: those of
//! its last solve, or those given to [`set_potentials`](SspWorkspace::set_potentials).
//! It never trusts them. Potentials that are stale after a change of costs, capacities or
//! supplies are repaired, and potentials it cannot use are replaced by zeros, so a warm
//! solve gives the same outcome and optimal cost as a cold one.
//!
//! The workspace also solves a [`NetworkView`], a network over data that the caller owns:
//! [`solve_view`](SspWorkspace::solve_view) from scratch, and
//! [`reoptimise`](SspWorkspace::reoptimise) from the flow and potentials of its last call,
//! as [Re-solving](#re-solving) describes. A caller that changes its columns in place and
//! views them again never rebuilds a network.
//!
//! This solve runs to completion, so it takes no limits.
//!
//! # The algorithm
//!
//! Successive shortest paths keeps node potentials π under which no residual arc has a
//! negative reduced cost, c + π(tail) − π(head) for an arc of cost c, and sends the
//! supplies to the demands along shortest residual paths, one path at a time. A solve
//! takes these steps:
//!
//! 1. It sends each edge's lower bound up front, so every flow starts at its lower
//!    bound and each node has an excess still to send, or with a negative sign a deficit
//!    still to receive. A re-solve starts from the previous flow instead.
//! 2. It fits the potentials to the infinite edges, which are residual whatever the flow.
//!    If one has a negative reduced cost, Bellman-Ford over the infinite edges alone,
//!    from a virtual source joined to every node at distance zero, either lowers each
//!    potential by its distance, or finds a negative cycle of infinite edges. Such a cycle
//!    does not depend on the flow, so the network is unbounded unless it is infeasible.
//! 3. It saturates every finite edge whose reduced cost is negative, and returns every
//!    edge whose reduced cost is positive to its lower bound, which leaves no residual arc
//!    of negative reduced cost. That is where negative costs are paid for, and how stale
//!    warm potentials are repaired. Flows that start at their lower bounds only rise.
//! 4. It augments. Each phase runs Dijkstra's algorithm over the residual arcs with
//!    reduced costs, from every node with excess, until the first node with a deficit
//!    settles. It sends as much as the path, the excess and the deficit allow, and lowers
//!    the potential of each settled node v by D − d(v), for d(v) its distance and D the
//!    deficit's, which keeps every reduced cost at least zero. When no excess is left the
//!    flow is optimal and the potentials prove it. When a search ends before reaching a
//!    deficit, the nodes it did not reach form an [`InfeasibleCut`]: the arcs into them
//!    are saturated, the arcs out of them are at their lower bounds, and they hold every
//!    remaining deficit.
//! 5. For an unbounded network it looks for any feasible flow instead, by sending each
//!    excess left after step 1 along the fewest residual arcs with no regard for cost. A
//!    feasible flow and the cycle form an [`UnboundedCycle`], and otherwise the unreached
//!    nodes form an
//!    [`InfeasibleCut`] as in step 4.
//!
//! Finally it recentres the potentials to π(v) = the least cost of a residual path that
//! ends at v, from any node, with one more search from every node. These depend only on
//! the flow, and they lie in [−(n − 1)C, 0], so the next warm solve accepts them.
//!
//! Each phase sends at least one unit, so the number of phases is at most the total
//! excess after step 3, and each takes O(m log m) time for m edges. Step 2 takes O(nm)
//! time and step 5 O(nm²), as in Edmonds and Karp's maximum flow.
//!
//! - R. G. Busacker and P. J. Gowen, A procedure for determining a family of minimum-cost
//!   network flow patterns, ORO technical paper 15, 1961.
//! - N. Tomizawa, On some techniques useful for solution of transportation network
//!   problems, Networks 1, 1971.
//! - J. Edmonds and R. M. Karp, Theoretical improvements in algorithmic efficiency for
//!   network flow problems, Journal of the ACM 19, 1972.
//! - R. Bellman, On a routing problem, Quarterly of Applied Mathematics 16, 1958.
//!
//! # Warm starts
//!
//! [`solve_warm`](SspWorkspace::solve_warm) uses the held potentials when there is one
//! per node and each is finite and lies in [−(n − 1)C, 0], for C the largest magnitude of
//! a cost of the network being solved, and zeros otherwise. That range holds every
//! recentred result, so the potentials of a solve always serve the next one on a network
//! of the same nodes and no smaller costs. Steps 2 and 3 then repair them for the new
//! network: saturating an edge that has a negative reduced cost under the old potentials
//! is close to what the old optimum did.
//!
//! # Re-solving
//!
//! [`reoptimise`](SspWorkspace::reoptimise) solves a [`NetworkView`] from the flow and the
//! potentials that the workspace holds after its last call, whatever that call returned.
//! It takes the potentials as a warm solve does. It clamps each held flow into the new
//! bounds of its edge, and computes the excesses from those flows and the new supplies, so
//! steps 4 and 5 send only what the change left unbalanced. After a small change that is
//! a few paths, which [`augmentations`](SspWorkspace::augmentations) counts.
//!
//! - Any change of costs, capacities, lower bounds and supplies is allowed, and nothing
//!   needs declaring. Each call checks every edge, in O(m) time.
//! - Any flow within the bounds is a sound start. Step 3 leaves no residual arc of
//!   negative reduced cost from it, and the cuts of steps 4 and 5 hold from it, because
//!   every node with excess is a root of the search, so the nodes not reached hold every
//!   remaining deficit and no excess. So a network over another graph with the same
//!   numbers of nodes and edges is solved correctly, though with little gain.
//! - With another number of edges, or when the held flows break the carry rule of
//!   [Range](#range), the flows start at their lower bounds, and with potentials that it
//!   cannot use, at zeros.
//! - The outcome and the optimal cost are those of a solve from scratch, though the flow
//!   can be another one of the same cost.
//! - Once the workspace has solved a network of as many nodes and edges, building the
//!   view and re-solving allocate nothing.
//!
//! Every result leaves a sound start: the flows of any outcome lie within the bounds of
//! the last network, and the potentials lie in [−P, 0], recentred after an optimal or
//! infeasible result, and as they started after an unbounded one, because step 2 returns
//! its cycle before it changes them.
//!
//! # Range
//!
//! The [range of the network](crate::network#range) keeps kC finite, for k the power of
//! two at or above 4n. Let P = (n − 1)C, the most that a simple path can cost in
//! magnitude. Every potential, reduced cost and distance of a solve stays within
//! nC + 3P < 4nC ≤ kC in magnitude, so no sum saturates:
//!
//! - The starting potentials lie in [−P, 0]. Zeros do, and so do accepted warm ones.
//! - In step 2, a distance in round r of Bellman-Ford is the reduced cost of a walk of at
//!   most r ≤ n arcs, because each round relaxes only from the distances of the round
//!   before. That telescopes to the walk's cost, at least −nC, plus the potential of its
//!   start minus that of its end, at least −P. The fitted potential of v is the least of
//!   π(v) and π(u) plus the cost of a path from u to v, so it lies in [−2P, 0], and in
//!   [−P, 0] on a cold start.
//! - A recentred potential lies in [−P, 0], because no residual cycle is negative, so a
//!   least-cost path is simple. Recentring is a search from a virtual source at the
//!   highest potential L, with an arc to every node v of reduced cost L − π(v). A
//!   tentative distance telescopes to the cost of a path of at most n arcs plus
//!   L − π(v). Step 4 needs its potentials in [−P, 0], so they are recentred before it if
//!   step 2 left one below −P.
//! - In step 4, the searches start from a virtual source at a level λ: the highest
//!   potential of a node with excess, falling by D each phase. Each node with excess has
//!   an arc from it of reduced cost λ − π(v). After a phase that reaches the deficit t
//!   from the excess node r, λ is π(t) minus the cost of the path from r to t. A deficit
//!   never settles before the search ends, so its potential never changes, and λ is at
//!   least −2P. A settled node's new potential is λ plus the cost of its path from its
//!   excess node, at least −3P, and no potential ever rises. A tentative distance
//!   telescopes to the cost of a path of at most n arcs plus λ − π(v), at most nC + 3P.
//!
//! Amounts stay within 4B, which the network's range keeps below `i64::MAX`. Let X be the
//! total by which the starting flows of the infinite edges exceed their lower bounds. It is
//! zero for flows that start at their lower bounds. A re-solve keeps the held flows only
//! when X is at most B, the carry rule, and starts from the lower bounds otherwise, since
//! ties can leave more and more flow on infinite edges over many re-solves. Each starting
//! flow is then at most its finite capacity or its lower bound plus X, so the flows total
//! at most B + X ≤ 2B, and every excess is at most 3B in magnitude. Step 3 keeps each flow
//! within its bounds and only lowers those of infinite edges, so the positive excesses
//! then total at most 2B. Steps 4 and 5 send no more than that, so no flow passes 4B.
//!
//! # `f64`
//!
//! On `i64` every step is exact. On `f64` each operation rounds, so a search clamps a
//! reduced cost or a key that rounding made negative at zero, and the results are optimal
//! in the arithmetic of `f64` as [the network's checks](crate::network#f64) are. They are
//! exact when the costs are integers and every sum stays within 2⁵³. Step 2 may find a
//! cycle that is negative only through rounding. Since the check sums a cycle's costs from
//! zero in cycle order, a solve that finds a cycle whose sum in that order is not negative
//! returns [`Rounding`]. The same error covers a negative residual reduced cost
//! after recentring. An `i64` solve never returns it.

use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{ArcId, EdgeId, FourAryHeap, NodeId};

use crate::FlowCost;
use crate::network::{
    FlowOutcome, FlowProblem, InfeasibleCut, Network, NetworkView, OptimalFlow, UnboundedCycle, amount_bound,
};

mod augment;
mod start;

/// Finds a minimum-cost flow of `network`, or the certificate that it is infeasible or
/// unbounded, as [the module](self) describes. It returns [`Rounding`] only on `f64`.
pub fn solve<C: FlowCost>(network: &Network<C>) -> Result<FlowOutcome<C>, Rounding> {
    let mut workspace = SspWorkspace::new();
    Ok(workspace.solve(network)?.to_outcome())
}

/// The buffers of [`solve`] and the potentials of its last result, reused between calls.
///
/// Once it has solved a network, a solve of a network with no more nodes and no more
/// edges allocates nothing. Its result borrows the workspace until the next call.
///
/// ```
/// use campion_flow::ssp::{SspOutcome, SspWorkspace};
/// use campion_flow::{Arc, Network, NetworkView};
/// use campion_graph::Digraph;
///
/// let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
/// let arc = |capacity, cost| Arc { lower: 0, capacity, cost };
/// let mut workspace = SspWorkspace::new();
///
/// let network = Network::new(graph.clone(), vec![2, 0, -2], vec![arc(1, 1), arc(1, 1), arc(5, 3)])?;
/// let SspOutcome::Optimal { flows, .. } = workspace.solve(&network)? else { panic!("feasible") };
/// assert_eq!(flows, [1, 1, 1]);
///
/// // The direct edge gets cheaper, and the warm solve starts from the last potentials.
/// let network = Network::new(graph.clone(), vec![2, 0, -2], vec![arc(1, 1), arc(1, 1), arc(5, 1)])?;
/// let SspOutcome::Optimal { flows, .. } = workspace.solve_warm(&network)? else { panic!("feasible") };
/// assert_eq!(flows, [0, 0, 2]);
///
/// // Over columns that the caller owns, the direct edge closes, and the re-solve starts
/// // from the last flow, sending its two units along the one path through node 1.
/// let (supplies, lower_bounds, mut capacities, costs) = ([2, 0, -2], [0; 3], [2, 2, 5], [1, 1, 1]);
/// workspace.solve_view(&NetworkView::new(&graph, &supplies, &lower_bounds, &capacities, &costs)?)?;
/// capacities[2] = 0;
/// let view = NetworkView::new(&graph, &supplies, &lower_bounds, &capacities, &costs)?;
/// let SspOutcome::Optimal { flows, .. } = workspace.reoptimise(&view)? else { panic!("feasible") };
/// assert_eq!(flows, [2, 2, 0]);
/// assert_eq!(workspace.augmentations(), 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct SspWorkspace<C> {
    /// Each edge's flow, indexed by [`EdgeId`].
    flows: Vec<i64>,
    /// What each node still has to send, or with a negative sign still has to receive.
    excesses: Vec<i64>,
    /// Each node's potential: the start of a warm solve, and then its result.
    potentials: Vec<C>,
    /// The nodes with excess during steps 4 and 5.
    sources: Vec<NodeId>,
    /// Each node's distance in the current search, or infinity if it has not reached the
    /// node. Bellman-Ford starts every node at zero instead.
    distances: Vec<C>,
    /// The arc by which the current search last reached each node. A root of the search
    /// has none.
    parents: Vec<Option<ArcId>>,
    /// Whether the current search has settled each node: Dijkstra's when it leaves the
    /// heap, the breadth-first one when it is first reached.
    settled: Vec<bool>,
    /// The nodes that the current search has reached, in order, which is also the queue
    /// of the breadth-first search.
    touched: Vec<NodeId>,
    /// Nodes with their distance when pushed. It is cleared before each search.
    heap: FourAryHeap<(C, NodeId)>,
    /// The nodes whose Bellman-Ford distance fell in the previous round, each with that
    /// distance.
    frontier: Vec<(NodeId, C)>,
    /// The nodes whose Bellman-Ford distance falls in the current round.
    lowered: Vec<NodeId>,
    /// Whether each node is in `lowered`.
    is_lowered: Vec<bool>,
    /// The cut of an infeasible result, indexed by [`NodeId`].
    inside: Vec<bool>,
    /// The negative cycle of infinite edges of an unbounded result, in cycle order.
    cycle: Vec<EdgeId>,
    /// The number of paths that steps 4 and 5 of the last call sent flow along.
    augmentations: u64,
}

impl<C: FlowCost> Default for SspWorkspace<C> {
    fn default() -> Self {
        Self {
            flows: Vec::new(),
            excesses: Vec::new(),
            potentials: Vec::new(),
            sources: Vec::new(),
            distances: Vec::new(),
            parents: Vec::new(),
            settled: Vec::new(),
            touched: Vec::new(),
            heap: FourAryHeap::new(),
            frontier: Vec::new(),
            lowered: Vec::new(),
            is_lowered: Vec::new(),
            inside: Vec::new(),
            cycle: Vec::new(),
            augmentations: 0,
        }
    }
}

impl<C: FlowCost> SspWorkspace<C> {
    /// Creates a workspace with no buffers and no potentials yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `network` from zero potentials, as [`solve`] does.
    pub fn solve(&mut self, network: &Network<C>) -> Result<SspOutcome<'_, C>, Rounding> {
        self.zero_potentials(network);
        self.run(network, FlowStart::AtLowerBounds)
    }

    /// Solves `network` from the held potentials, as [the module](self#warm-starts)
    /// describes, or from zero potentials if it cannot use them. The outcome and the
    /// optimal cost are those of [`solve`](Self::solve), though the flow can be another
    /// one of the same cost.
    pub fn solve_warm(&mut self, network: &Network<C>) -> Result<SspOutcome<'_, C>, Rounding> {
        self.zero_unusable_potentials(network);
        self.run(network, FlowStart::AtLowerBounds)
    }

    /// Solves the borrowed `network` from zero potentials, as [`solve`](Self::solve) does
    /// for an owned one.
    pub fn solve_view(&mut self, network: &NetworkView<'_, C>) -> Result<SspOutcome<'_, C>, Rounding> {
        self.zero_potentials(network);
        self.run(network, FlowStart::AtLowerBounds)
    }

    /// Solves a borrowed network from the held potentials, as [`solve_warm`](Self::solve_warm) does.
    pub fn solve_warm_view(&mut self, network: &NetworkView<'_, C>) -> Result<SspOutcome<'_, C>, Rounding> {
        self.zero_unusable_potentials(network);
        self.run(network, FlowStart::AtLowerBounds)
    }

    /// Solves the borrowed `network` again from the held flow and potentials, those of the
    /// last call, after any change of its costs, bounds or supplies, as
    /// [the module](self#re-solving) describes. The outcome and the optimal cost are those
    /// of [`solve_view`](Self::solve_view), though the flow can be another one of the same
    /// cost.
    pub fn reoptimise(&mut self, network: &NetworkView<'_, C>) -> Result<SspOutcome<'_, C>, Rounding> {
        self.zero_unusable_potentials(network);
        self.run(network, FlowStart::Carried)
    }

    /// Replaces the held potentials with a copy of `potentials`, one per node, for the
    /// next [`solve_warm`](Self::solve_warm) or [`reoptimise`](Self::reoptimise).
    pub fn set_potentials(&mut self, potentials: &[C]) {
        self.potentials.clear();
        self.potentials.extend_from_slice(potentials);
    }

    /// Returns the number of paths that the last call sent flow along, in steps 4 and 5
    /// of [the algorithm](self#the-algorithm).
    pub fn augmentations(&self) -> u64 {
        self.augmentations
    }

    /// Runs the steps of [the module](self#the-algorithm), with the flows starting as
    /// `start` says, from the held potentials, which lie in [−P, 0].
    fn run(&mut self, network: &impl FlowProblem<C>, start: FlowStart) -> Result<SspOutcome<'_, C>, Rounding> {
        self.reset(network, start);
        if self.fit_infinite_arcs(network)? == InfiniteArcs::NegativeCycle {
            if self.find_feasible_flow(network) {
                return Ok(SspOutcome::Unbounded {
                    flows: &self.flows,
                    cycle: &self.cycle,
                });
            }
            self.mark_unsettled_inside();
            return Ok(SspOutcome::Infeasible { inside: &self.inside });
        }
        self.fit_flows_to_reduced_costs(network);
        let floor = C::ZERO.minus(path_cost_bound(network));
        if self.potentials.iter().any(|&potential| potential < floor) {
            self.recentre(network);
        }
        let is_balanced = self.augment(network);
        if !is_balanced {
            self.mark_unsettled_inside();
        }
        self.recentre(network);
        if is_balanced {
            if !C::EXACT {
                crate::network::confirm_reduced_costs(network, &self.flows, &self.potentials).map_err(|_| Rounding)?;
            }
            Ok(SspOutcome::Optimal {
                flows: &self.flows,
                potentials: &self.potentials,
            })
        } else {
            Ok(SspOutcome::Infeasible { inside: &self.inside })
        }
    }

    fn zero_potentials(&mut self, network: &impl FlowProblem<C>) {
        self.potentials.clear();
        self.potentials.resize(network.supplies().len(), C::ZERO);
    }

    /// Keeps the held potentials if they can start a solve of `network`, and replaces them
    /// with zeros otherwise.
    fn zero_unusable_potentials(&mut self, network: &impl FlowProblem<C>) {
        if !self.has_usable_potentials(network) {
            self.zero_potentials(network);
        }
    }

    /// Returns whether the held potentials can start a warm solve of `network`: one per
    /// node, each finite and in [−P, 0].
    fn has_usable_potentials(&self, network: &impl FlowProblem<C>) -> bool {
        let floor = C::ZERO.minus(path_cost_bound(network));
        self.potentials.len() == network.supplies().len()
            && self.potentials.iter().all(|&potential| {
                potential.is_valid() && !potential.is_infinite() && floor <= potential && potential <= C::ZERO
            })
    }

    /// Starts the flows as `start` says, sets each node's excess to match, clears the
    /// count of augmentations, and sizes the buffers for `network` without allocating once
    /// they are large enough.
    fn reset(&mut self, network: &impl FlowProblem<C>, start: FlowStart) {
        let graph = network.graph();
        let nodes = graph.node_count() as usize;
        let edges = graph.edge_count() as usize;
        self.augmentations = 0;
        self.start_flows(network, start);
        self.excesses.clear();
        self.excesses.extend_from_slice(network.supplies());
        for (&[tail, head], &flow) in graph.edges().iter().zip(&self.flows) {
            self.excesses[tail.index()] -= flow;
            self.excesses[head.index()] += flow;
        }
        self.distances.clear();
        self.distances.resize(nodes, C::INFINITY);
        self.parents.clear();
        self.parents.resize(nodes, None);
        self.settled.clear();
        self.settled.resize(nodes, false);
        self.is_lowered.clear();
        self.is_lowered.resize(nodes, false);
        for list in [&mut self.sources, &mut self.touched, &mut self.lowered] {
            list.clear();
            list.reserve(nodes);
        }
        self.frontier.clear();
        self.frontier.reserve(nodes);
        self.cycle.clear();
        self.cycle.reserve(nodes);
        self.inside.clear();
        self.inside.reserve(nodes);
        // A search pushes its roots, at most n, and then at most once per arc.
        self.heap.clear();
        self.heap.reserve(nodes + 2 * edges);
    }

    /// Sets each edge's starting flow: for [`FlowStart::Carried`], the held flow clamped
    /// into the edge's bounds when there is one per edge and they keep to
    /// [the carry rule](self#range), and otherwise its lower bound.
    fn start_flows(&mut self, network: &impl FlowProblem<C>, start: FlowStart) {
        let edges = network.graph().edge_count() as usize;
        if start == FlowStart::Carried && self.flows.len() == edges {
            for (edge, flow) in self.flows.iter_mut().enumerate() {
                let arc = network.arc(edge);
                *flow = (*flow).clamp(arc.lower, arc.capacity);
            }
            if self.is_carry_in_range(network) {
                return;
            }
        }
        self.flows.clear();
        self.flows.extend(network.arcs().map(|arc| arc.lower));
    }

    /// Returns whether the held flows of the infinite edges of `network` exceed their lower
    /// bounds by at most B in total, the carry rule of [the range](self#range).
    fn is_carry_in_range(&self, network: &impl FlowProblem<C>) -> bool {
        let above_lower: i128 = network
            .arcs()
            .zip(&self.flows)
            .filter(|(arc, _)| arc.is_infinite())
            .map(|(arc, &flow)| i128::from(flow - arc.lower))
            .sum();
        above_lower <= amount_bound(network)
    }

    /// Sets the cut to the nodes that the last search did not settle.
    fn mark_unsettled_inside(&mut self) {
        self.inside.clear();
        self.inside.extend(self.settled.iter().map(|&is_settled| !is_settled));
    }

    /// Returns the reduced cost of `arc` under the held potentials. For an edge from u to v
    /// of cost c it is (c + π(u)) − π(v) forward, computed in that order as the checks do,
    /// and its negation backward.
    fn reduced_cost(&self, network: &impl FlowProblem<C>, arc: ArcId) -> C {
        let edge = arc.edge();
        let [tail, head] = network.graph().ends(edge);
        let forward = network
            .arc(edge.index())
            .cost
            .plus(self.potentials[tail.index()])
            .minus(self.potentials[head.index()]);
        if arc.is_forward() {
            forward
        } else {
            C::ZERO.minus(forward)
        }
    }

    /// Returns how much more `arc` can carry, or `i64::MAX` for the forward arc of an
    /// infinite edge.
    fn residual(&self, network: &impl FlowProblem<C>, arc: ArcId) -> i64 {
        let edge = arc.edge().index();
        let terms = network.arc(edge);
        match (arc.is_forward(), terms.is_infinite()) {
            (true, true) => i64::MAX,
            (true, false) => terms.capacity - self.flows[edge],
            (false, _) => self.flows[edge] - terms.lower,
        }
    }

    /// Sends as much as it can from the root of the current search to `end`, along the
    /// parents that lead back to the root, and returns the amount: the least of the root's
    /// excess, the end's deficit and the residual of each arc. It counts the path as an
    /// augmentation.
    fn send_along_parents(&mut self, network: &impl FlowProblem<C>, end: NodeId) -> i64 {
        let graph = network.graph();
        let mut amount = -self.excesses[end.index()];
        let mut node = end;
        while let Some(arc) = self.parents[node.index()] {
            amount = amount.min(self.residual(network, arc));
            node = graph.head(arc.rev());
        }
        let root = node;
        amount = amount.min(self.excesses[root.index()]);
        let mut node = end;
        while let Some(arc) = self.parents[node.index()] {
            let flow = &mut self.flows[arc.edge().index()];
            if arc.is_forward() {
                *flow += amount;
            } else {
                *flow -= amount;
            }
            node = graph.head(arc.rev());
        }
        self.excesses[root.index()] -= amount;
        self.excesses[end.index()] += amount;
        self.augmentations += 1;
        amount
    }
}

/// Returns P = (n − 1)C, the most that a simple path of `network` can cost in magnitude,
/// for C the largest magnitude of a cost.
pub(crate) fn path_cost_bound<C: FlowCost>(network: &impl FlowProblem<C>) -> C {
    let magnitude = |cost: C| if cost < C::ZERO { C::ZERO.minus(cost) } else { cost };
    let largest = network
        .arcs()
        .map(|arc| magnitude(arc.cost))
        .fold(C::ZERO, |largest, cost| if cost > largest { cost } else { largest });
    let edges_of_path = i64::from(network.graph().node_count().saturating_sub(1));
    largest
        .times(edges_of_path)
        .expect("the range of the network keeps (n - 1)C finite")
}

/// Where the flows of a solve start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FlowStart {
    /// Every flow at its lower bound.
    AtLowerBounds,
    /// The held flows, clamped into the new bounds, if [the carry rule](self#range)
    /// allows, and otherwise every flow at its lower bound.
    Carried,
}

/// What step 2 found among the infinite edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum InfiniteArcs {
    /// The potentials now leave every infinite edge a reduced cost of at least zero.
    Fitted,
    /// The workspace's cycle is a negative cycle of infinite edges.
    NegativeCycle,
}

/// The result of an [`SspWorkspace`] solve, borrowing the workspace's buffers until its
/// next call. Each alternative holds what the matching part of [`FlowOutcome`] does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SspOutcome<'a, C> {
    /// An optimal flow per edge and the potentials per node that prove it, as
    /// [`OptimalFlow`] has them.
    Optimal { flows: &'a [i64], potentials: &'a [C] },
    /// Whether each node is in a cut that proves the network infeasible, as
    /// [`InfeasibleCut`] has it.
    Infeasible { inside: &'a [bool] },
    /// A feasible flow per edge and a negative cycle of infinite edges, in cycle order, as
    /// [`UnboundedCycle`] has them.
    Unbounded { flows: &'a [i64], cycle: &'a [EdgeId] },
}

impl<C: Copy> SspOutcome<'_, C> {
    /// Returns a copy of this result that owns its vectors, for the checks of
    /// [`Network`].
    pub fn to_outcome(&self) -> FlowOutcome<C> {
        match *self {
            Self::Optimal { flows, potentials } => FlowOutcome::Optimal(OptimalFlow {
                flows: flows.to_vec(),
                potentials: potentials.to_vec(),
            }),
            Self::Infeasible { inside } => FlowOutcome::Infeasible(InfeasibleCut {
                inside: inside.to_vec(),
            }),
            Self::Unbounded { flows, cycle } => FlowOutcome::Unbounded(UnboundedCycle {
                flows: flows.to_vec(),
                cycle: cycle.to_vec(),
            }),
        }
    }
}

/// Rounding invalidated the negative cycle or the final potentials of an `f64` solve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rounding;

impl Display for Rounding {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        write!(formatter, "rounding invalidated the cycle or optimality certificate")
    }
}

impl Error for Rounding {}
