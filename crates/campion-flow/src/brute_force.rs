//! The oracle of the crate, which tests compare the solvers with.
//!
//! [`solve`] finds a minimum-cost flow by cycle cancelling, the plainest correct method,
//! with no regard for speed. It shares no code with the solvers, and each of its results
//! carries the certificate that [the network's checks](crate::network#certificates)
//! confirm, so it is trusted for what the checks accept rather than for its code:
//!
//! ```
//! use campion_flow::brute_force::solve;
//! use campion_flow::{Arc, FlowOutcome, Network};
//! use campion_graph::Digraph;
//!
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

use std::collections::VecDeque;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_graph::{ArcId, NodeId};

use crate::network::{FlowOutcome, InfeasibleCut, Network, OptimalFlow, UnboundedCycle};

/// The most arcs that [`solve`] agrees to examine.
pub const MAX_ARC_STEPS: u64 = 1 << 24;

/// Finds a minimum-cost flow of `network`, or the certificate that it is infeasible or
/// unbounded. Costs are `i64`, so every step is exact.
///
/// It works in three phases:
///
/// 1. It starts from the lower bounds and sends what each node still has to send to the
///    nodes that still demand some, along shortest augmenting paths of the residual
///    network. When no such path is left before every supply is met, the nodes that the
///    unsent supply cannot reach form an [`InfeasibleCut`].
/// 2. It looks for a negative cycle of infinite edges with Bellman-Ford. Such a cycle is
///    always residual, so with the feasible flow it is an [`UnboundedCycle`].
/// 3. Otherwise the cost is bounded below, and it cancels negative residual cycles, each
///    by the most its arcs allow, until Bellman-Ford finds none. Each cancellation lowers
///    the cost by at least one, so this ends, and the final distances from a virtual
///    source joined to every node are the potentials of an [`OptimalFlow`].
///
/// Each arc examined is a step. Beyond [`MAX_ARC_STEPS`] steps it returns
/// [`BruteForceError::TooManyArcSteps`].
pub fn solve(network: &Network<i64>) -> Result<FlowOutcome<i64>, BruteForceError> {
    let mut steps = StepBudget { used: 0 };
    let mut flows = match feasible_flow(network, &mut steps)? {
        Feasibility::Flow(flows) => flows,
        Feasibility::Cut(cut) => return Ok(FlowOutcome::Infeasible(cut)),
    };
    let is_infinite_forward = |arc: ArcId| arc.is_forward() && network.arcs()[arc.edge().index()].is_infinite();
    if let CycleSearch::Cycle(arcs) = find_negative_cycle(network, is_infinite_forward, &mut steps)? {
        let cycle = arcs.iter().map(|arc| arc.edge()).collect();
        return Ok(FlowOutcome::Unbounded(UnboundedCycle { flows, cycle }));
    }
    loop {
        let is_residual = |arc: ArcId| residual(network, &flows, arc) > 0;
        match find_negative_cycle(network, is_residual, &mut steps)? {
            CycleSearch::Potentials(potentials) => {
                return Ok(FlowOutcome::Optimal(OptimalFlow { flows, potentials }));
            }
            CycleSearch::Cycle(arcs) => cancel(network, &mut flows, &arcs),
        }
    }
}

/// A feasible flow, or the cut that proves there is none.
enum Feasibility {
    Flow(Vec<i64>),
    Cut(InfeasibleCut),
}

/// Finds a feasible flow by augmenting from the lower bounds, as [`solve`] describes.
fn feasible_flow(network: &Network<i64>, steps: &mut StepBudget) -> Result<Feasibility, BruteForceError> {
    let graph = network.graph();
    let mut flows: Vec<i64> = network.arcs().iter().map(|arc| arc.lower).collect();
    // What each node still has to send, or with a negative sign still demands.
    let mut excesses = network.supplies().to_vec();
    for (&[tail, head], &lower) in graph.edges().iter().zip(&flows) {
        excesses[tail.index()] -= lower;
        excesses[head.index()] += lower;
    }
    loop {
        let parents = residual_forest(network, &flows, &excesses, steps)?;
        let demanding = (0..excesses.len()).find(|&node| parents[node].is_some() && excesses[node] < 0);
        let Some(end) = demanding else {
            if excesses.iter().all(|&excess| excess == 0) {
                return Ok(Feasibility::Flow(flows));
            }
            let inside = parents.iter().map(Option::is_none).collect();
            return Ok(Feasibility::Cut(InfeasibleCut { inside }));
        };
        // `end` demands, so it is not a root, and its path has at least one arc.
        let path = forest_path(network, &parents, NodeId::new(end as u32));
        let start = graph.head(path[0].rev()).index();
        let amount = path
            .iter()
            .map(|&arc| residual(network, &flows, arc))
            .fold(excesses[start].min(-excesses[end]), i64::min);
        push(&mut flows, &path, amount);
        excesses[start] -= amount;
        excesses[end] += amount;
    }
}

/// How a node joined the breadth-first forest of [`residual_forest`].
#[derive(Clone, Copy)]
enum Parent {
    /// The node still has supply to send, so it is a root.
    Root,
    /// The node was reached along this residual arc.
    Arc(ArcId),
}

/// Grows a breadth-first forest along residual arcs from every node with supply left to
/// send, and returns how each node joined it, or `None` for a node it does not reach.
fn residual_forest(
    network: &Network<i64>,
    flows: &[i64],
    excesses: &[i64],
    steps: &mut StepBudget,
) -> Result<Vec<Option<Parent>>, BruteForceError> {
    let graph = network.graph();
    let mut parents: Vec<Option<Parent>> = excesses
        .iter()
        .map(|&excess| (excess > 0).then_some(Parent::Root))
        .collect();
    let mut queue: VecDeque<NodeId> = (0..excesses.len() as u32)
        .map(NodeId::new)
        .filter(|node| parents[node.index()].is_some())
        .collect();
    while let Some(node) = queue.pop_front() {
        let arcs = graph.all_arcs(node);
        steps.take(arcs.len())?;
        for &arc in arcs {
            let head = graph.head(arc);
            if parents[head.index()].is_none() && residual(network, flows, arc) > 0 {
                parents[head.index()] = Some(Parent::Arc(arc));
                queue.push_back(head);
            }
        }
    }
    Ok(parents)
}

/// Returns the arcs of the forest path from its root to `end`, in path order.
fn forest_path(network: &Network<i64>, parents: &[Option<Parent>], end: NodeId) -> Vec<ArcId> {
    let mut path = Vec::new();
    let mut node = end;
    while let Some(Parent::Arc(arc)) = parents[node.index()] {
        path.push(arc);
        node = network.graph().head(arc.rev());
    }
    path.reverse();
    path
}

/// The result of a Bellman-Ford search over some of the residual arcs.
enum CycleSearch {
    /// No cycle of the arcs searched is negative, and each node's distance from a
    /// virtual source joined to every node by an arc of cost zero is its potential.
    Potentials(Vec<i64>),
    /// The arcs of a negative cycle in cycle order. It is simple, so it has at most n
    /// arcs.
    Cycle(Vec<ArcId>),
}

/// Runs Bellman-Ford over the arcs for which `is_usable` holds, with each arc's cost,
/// negated for a backward arc, as [`CycleSearch`] describes.
///
/// Distances are `i128`, because they keep falling while a negative cycle is present.
/// Without one, a distance is at least −(n − 1)C for the largest cost magnitude C, which
/// the [range](crate::network#range) of the network keeps within `i64`.
fn find_negative_cycle(
    network: &Network<i64>,
    is_usable: impl Fn(ArcId) -> bool,
    steps: &mut StepBudget,
) -> Result<CycleSearch, BruteForceError> {
    let graph = network.graph();
    let nodes = graph.node_count() as usize;
    let arcs = 2 * graph.edge_count();
    let mut distances = vec![0_i128; nodes];
    let mut parents: Vec<Option<ArcId>> = vec![None; nodes];
    // A shortest path from the virtual source has at most n − 1 arcs after its first,
    // so a distance that still falls in round n shows a negative cycle.
    let mut last_lowered = None;
    for _ in 0..nodes {
        steps.take(arcs as usize)?;
        last_lowered = None;
        for arc in (0..arcs).map(ArcId::new).filter(|&arc| is_usable(arc)) {
            let tail = graph.head(arc.rev()).index();
            let head = graph.head(arc).index();
            let distance = distances[tail] + i128::from(arc_cost(network, arc));
            if distance < distances[head] {
                distances[head] = distance;
                parents[head] = Some(arc);
                last_lowered = Some(head);
            }
        }
        if last_lowered.is_none() {
            break;
        }
    }
    let Some(lowered) = last_lowered else {
        let potentials = distances
            .into_iter()
            .map(|distance| i64::try_from(distance).expect("the range keeps a shortest distance within i64"))
            .collect();
        return Ok(CycleSearch::Potentials(potentials));
    };
    Ok(CycleSearch::Cycle(parent_cycle(network, &parents, lowered)))
}

/// Returns the cycle of the parent arcs that a node lowered in the last round of
/// Bellman-Ford leads back to, in cycle order. Following n parents from that node is
/// certain to land on the cycle.
fn parent_cycle(network: &Network<i64>, parents: &[Option<ArcId>], lowered: usize) -> Vec<ArcId> {
    let graph = network.graph();
    let tail_of_parent = |node: usize| {
        let arc = parents[node].expect("every node behind a lowered node has a parent");
        graph.head(arc.rev()).index()
    };
    let mut start = lowered;
    for _ in 0..parents.len() {
        start = tail_of_parent(start);
    }
    let mut cycle = Vec::new();
    let mut node = start;
    loop {
        cycle.push(parents[node].expect("a node on the cycle has a parent"));
        node = tail_of_parent(node);
        if node == start {
            break;
        }
    }
    cycle.reverse();
    cycle
}

/// Sends as much as the arcs of a negative residual cycle allow around it. Phase 2 of
/// [`solve`] has ruled out a cycle of infinite arcs alone, so the amount is finite.
fn cancel(network: &Network<i64>, flows: &mut [i64], cycle: &[ArcId]) {
    let amount = cycle
        .iter()
        .map(|&arc| residual(network, flows, arc))
        .min()
        .filter(|&amount| amount != i64::MAX)
        .expect("a negative residual cycle has a finite arc");
    push(flows, cycle, amount);
}

/// Sends `amount` along each of `arcs`.
fn push(flows: &mut [i64], arcs: &[ArcId], amount: i64) {
    for &arc in arcs {
        let flow = &mut flows[arc.edge().index()];
        if arc.is_forward() {
            *flow += amount;
        } else {
            *flow -= amount;
        }
    }
}

/// Returns how much more `arc` can carry under `flows`, or `i64::MAX` for the forward arc
/// of an infinite edge.
fn residual(network: &Network<i64>, flows: &[i64], arc: ArcId) -> i64 {
    let edge = arc.edge().index();
    let terms = network.arcs()[edge];
    match (arc.is_forward(), terms.is_infinite()) {
        (true, true) => i64::MAX,
        (true, false) => terms.capacity - flows[edge],
        (false, _) => flows[edge] - terms.lower,
    }
}

/// Returns the cost per unit of sending along `arc`, which is negative on a backward arc.
fn arc_cost(network: &Network<i64>, arc: ArcId) -> i64 {
    let cost = network.arcs()[arc.edge().index()].cost;
    if arc.is_forward() { cost } else { -cost }
}

/// Counts the arcs examined against [`MAX_ARC_STEPS`].
struct StepBudget {
    used: u64,
}

impl StepBudget {
    fn take(&mut self, arcs: usize) -> Result<(), BruteForceError> {
        self.used += arcs as u64;
        if self.used > MAX_ARC_STEPS {
            return Err(BruteForceError::TooManyArcSteps);
        }
        Ok(())
    }
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The solve would examine more than [`MAX_ARC_STEPS`] arcs.
    TooManyArcSteps,
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyArcSteps => write!(formatter, "the solve needs more than {MAX_ARC_STEPS} arc steps"),
        }
    }
}

impl Error for BruteForceError {}
