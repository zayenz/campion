use std::cmp::Reverse;
use std::collections::BinaryHeap;
use std::error::Error;
use std::fmt::{self, Display, Formatter};

use campion_core::{Direction, Report, SolutionChecker};
use campion_graph::{ArcId, Digraph, EdgeId, NodeId};

use crate::search::Side;

/// The most nodes an [`Instance`] accepts, so that a set of visited nodes fits in one
/// `u64`.
pub const MAX_NODES: u32 = 64;

/// What a solver of this crate returns. A path is the ids of the edges it takes, in
/// order from the source, and its cost is the sum of their costs.
pub type PathReport = Report<i64, Vec<EdgeId>>;

/// An elementary resource-constrained shortest path problem: find the cheapest path from
/// the source to the sink that visits each node at most once and whose consumption of
/// each resource stays within that resource's budget.
///
/// [`Instance::new`] validates the graph, the source and sink, the resources and the
/// costs once. The graph, the source, the sink and the resources stay fixed. The costs
/// can change: [`Instance::set_costs`] replaces them in place, so a pricing loop solves,
/// reprices and solves again without rebuilding the instance.
///
/// The instance caches, per node and resource, the least consumption of that resource on
/// any path from the node to the sink, and on any path from the source to the node.
/// Both depend on the resources alone, so repricing keeps them. Solvers use them to drop
/// a partial path that cannot be completed within every budget.
///
/// Edges keep their ids, so parallel edges with different costs or consumptions stay
/// distinct. A self-loop never lies on an elementary path.
///
/// # Range
///
/// Costs are `i64` and may be negative. Let P be the sum of the positive costs and N the
/// sum of the negative ones. [`Instance::new`] and [`Instance::set_costs`] refuse costs
/// when P or N does not fit in an `i64`, or when P is `i64::MAX`, which is the infinity
/// of [`campion_core::Cost`] for `i64`. An elementary path takes each edge at most once,
/// so the cost of a path and of each of its prefixes is a sum of distinct edges' costs,
/// between N and P, and every such sum is exact. Solvers compare a prefix cost plus a
/// lower bound on its completion with the best path's cost in `i128`.
///
/// Consumptions and budgets are `u64`, so a consumption is never negative. Resource sums
/// are checked: a sum that overflows `u64` exceeds every budget, and that is how the
/// solvers and the checker treat it. No sum saturates or clamps.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instance {
    graph: Digraph,
    source: NodeId,
    sink: NodeId,
    budgets: Vec<u64>,
    /// The consumption of each edge, one value per resource, in edge order.
    consumption: Vec<u64>,
    /// The least consumption of each resource on a path from each node to the sink, one
    /// value per resource, in node order. `None` means that every path from the node
    /// exceeds that resource's budget, or that there is no path.
    minimum_to_sink: Vec<Option<u64>>,
    /// The least consumption of each resource on a path from the source to each node, in
    /// the layout of `minimum_to_sink`.
    minimum_from_source: Vec<Option<u64>>,
    costs: Vec<i64>,
    /// N of the range rule: the sum of every negative cost.
    negative_cost_sum: i64,
}

impl Instance {
    /// Creates an instance on `graph` from `source` to `sink`.
    ///
    /// `budgets` holds one upper budget per resource, and its length is the number of
    /// resources. `consumption` holds, for each edge in edge order, its consumption of
    /// each resource. `costs` holds one cost per edge and must satisfy the
    /// [range rule](Self#range).
    ///
    /// The source may be the sink. The only elementary path is then the empty one, of
    /// cost zero.
    pub fn new(
        graph: Digraph,
        source: NodeId,
        sink: NodeId,
        consumption: Vec<u64>,
        budgets: Vec<u64>,
        costs: Vec<i64>,
    ) -> Result<Self, InstanceError> {
        let nodes = graph.node_count();
        if nodes > MAX_NODES {
            return Err(InstanceError::TooManyNodes { nodes });
        }
        for node in [source, sink] {
            if node.index() >= nodes as usize {
                return Err(InstanceError::UnknownNode { node });
            }
        }
        let edges = graph.edge_count();
        let resources = budgets.len();
        if (edges as usize).checked_mul(resources) != Some(consumption.len()) {
            return Err(InstanceError::ConsumptionLength {
                edges,
                resources,
                found: consumption.len(),
            });
        }
        let negative_cost_sum = negative_cost_sum(&costs, edges).map_err(InstanceError::Costs)?;
        let minimum_to_sink = minimum_consumption(&graph, sink, Digraph::in_arcs, &consumption, &budgets);
        let minimum_from_source = minimum_consumption(&graph, source, Digraph::out_arcs, &consumption, &budgets);
        Ok(Self {
            graph,
            source,
            sink,
            budgets,
            consumption,
            minimum_to_sink,
            minimum_from_source,
            costs,
            negative_cost_sum,
        })
    }

    /// Replaces every edge's cost, keeping the graph, the resources and the cached
    /// minima. On an error the instance keeps its previous costs.
    pub fn set_costs(&mut self, costs: &[i64]) -> Result<(), CostError> {
        self.negative_cost_sum = negative_cost_sum(costs, self.graph.edge_count())?;
        self.costs.copy_from_slice(costs);
        Ok(())
    }

    /// Returns the graph.
    pub fn graph(&self) -> &Digraph {
        &self.graph
    }

    /// Returns the node where every path starts.
    pub fn source(&self) -> NodeId {
        self.source
    }

    /// Returns the node where every path ends.
    pub fn sink(&self) -> NodeId {
        self.sink
    }

    /// Returns the cost of each edge, in edge order.
    pub fn costs(&self) -> &[i64] {
        &self.costs
    }

    /// Returns the budget of each resource.
    pub fn budgets(&self) -> &[u64] {
        &self.budgets
    }

    /// Returns the number of resources.
    pub fn resource_count(&self) -> usize {
        self.budgets.len()
    }

    /// Returns `edge`'s consumption of each resource. Panics if the graph has no such
    /// edge.
    pub fn consumption(&self, edge: EdgeId) -> &[u64] {
        let resources = self.resource_count();
        &self.consumption[edge.index() * resources..][..resources]
    }

    /// Returns N of the [range rule](Self#range), the sum of every negative cost.
    pub(crate) fn negative_cost_sum(&self) -> i64 {
        self.negative_cost_sum
    }

    /// Returns whether a partial path of `side` at `node` that consumes `uses` of each
    /// resource can still be completed within every budget, judged by the cached minima:
    /// a path from the source can still reach the sink, and a path to the sink can still
    /// be reached from the source. A `false` is a proof; a `true` is not, since the
    /// minima of different resources may come from different paths.
    pub(crate) fn can_complete(&self, side: Side, node: NodeId, uses: &[u64]) -> bool {
        let resources = self.resource_count();
        let all_minima = match side {
            Side::Forward => &self.minimum_to_sink,
            Side::Backward => &self.minimum_from_source,
        };
        let minima = &all_minima[node.index() * resources..][..resources];
        minima
            .iter()
            .zip(uses)
            .zip(&self.budgets)
            .all(|((minimum, &used), &budget)| {
                minimum
                    .and_then(|minimum| used.checked_add(minimum))
                    .is_some_and(|total| total <= budget)
            })
    }
}

/// Returns N of the range rule for `costs`, or the reason they break the rule.
fn negative_cost_sum(costs: &[i64], edges: u32) -> Result<i64, CostError> {
    if costs.len() != edges as usize {
        return Err(CostError::Count {
            expected: edges as usize,
            found: costs.len(),
        });
    }
    let mut positive = 0_i64;
    let mut negative = 0_i64;
    for &cost in costs {
        let sum = if cost < 0 { &mut negative } else { &mut positive };
        *sum = sum.checked_add(cost).ok_or(CostError::OutOfRange)?;
    }
    if positive == i64::MAX {
        return Err(CostError::OutOfRange);
    }
    Ok(negative)
}

/// Returns, for each node and resource, the least consumption of that resource on a path
/// between `end` and the node, or `None` where every such path exceeds the resource's
/// budget. Each resource has its own Dijkstra search from `end` along `arcs`, which
/// keeps only sums within the budget. Along [`Digraph::in_arcs`] it finds paths from
/// each node to `end`; along [`Digraph::out_arcs`], paths from `end` to each node.
fn minimum_consumption(
    graph: &Digraph,
    end: NodeId,
    arcs: fn(&Digraph, NodeId) -> &[ArcId],
    consumption: &[u64],
    budgets: &[u64],
) -> Vec<Option<u64>> {
    let resources = budgets.len();
    let mut minima = vec![None; graph.node_count() as usize * resources];
    let mut heap = BinaryHeap::new();
    for (resource, &budget) in budgets.iter().enumerate() {
        let slot = |node: NodeId| node.index() * resources + resource;
        minima[slot(end)] = Some(0);
        heap.push(Reverse((0_u64, end)));
        while let Some(Reverse((used, node))) = heap.pop() {
            if minima[slot(node)].is_some_and(|minimum| minimum < used) {
                continue;
            }
            for &arc in arcs(graph, node) {
                let next = graph.head(arc);
                let step = consumption[arc.edge().index() * resources + resource];
                let Some(total) = used.checked_add(step).filter(|&total| total <= budget) else {
                    continue;
                };
                if minima[slot(next)].is_none_or(|minimum| total < minimum) {
                    minima[slot(next)] = Some(total);
                    heap.push(Reverse((total, next)));
                }
            }
        }
    }
    minima
}

/// Checks a path given as edge ids in order from the source. The checker shares nothing
/// with the solvers. It requires, in this order:
///
/// 1. At each position, an edge of the graph that leaves the node the path has reached,
///    starting from the source, and enters a node the path has not visited.
/// 2. An end at the sink.
/// 3. A consumption of each resource, summed with checked `u64` arithmetic, within its
///    budget. A sum that overflows exceeds the budget.
///
/// It then returns the sum of the edges' costs, which the [range rule](Instance#range)
/// keeps exact. A feasible path is not a proof that the path is optimal.
impl SolutionChecker for Instance {
    type Cost = i64;
    type Assignment = Vec<EdgeId>;
    type Violation = Violation;

    fn direction(&self) -> Direction {
        Direction::Minimise
    }

    fn recompute_cost(&self, path: &Vec<EdgeId>) -> Result<i64, Violation> {
        let mut is_visited = vec![false; self.graph.node_count() as usize];
        is_visited[self.source.index()] = true;
        let mut node = self.source;
        for (position, &edge) in path.iter().enumerate() {
            if edge.index() >= self.graph.edge_count() as usize {
                return Err(Violation::UnknownEdge { position });
            }
            let [tail, head] = self.graph.ends(edge);
            if tail != node {
                return Err(Violation::Disconnected { position });
            }
            if is_visited[head.index()] {
                return Err(Violation::RepeatedNode { node: head });
            }
            is_visited[head.index()] = true;
            node = head;
        }
        if node != self.sink {
            return Err(Violation::WrongEnd { node });
        }
        for (resource, &budget) in self.budgets.iter().enumerate() {
            let used = path
                .iter()
                .try_fold(0_u64, |used, &edge| used.checked_add(self.consumption(edge)[resource]));
            if !used.is_some_and(|used| used <= budget) {
                return Err(Violation::OverBudget { resource });
            }
        }
        let cost = path
            .iter()
            .try_fold(0_i64, |cost, &edge| cost.checked_add(self.costs[edge.index()]))
            .expect("an elementary path takes each edge once, so the range rule keeps its cost exact");
        Ok(cost)
    }
}

/// The reason [`Instance::new`] refused its input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstanceError {
    /// The graph has more than [`MAX_NODES`] nodes.
    TooManyNodes { nodes: u32 },
    /// The source or the sink is not a node of the graph.
    UnknownNode { node: NodeId },
    /// The consumption does not hold one value per edge and resource.
    ConsumptionLength { edges: u32, resources: usize, found: usize },
    /// The costs break a rule of [`Instance::set_costs`].
    Costs(CostError),
}

impl Display for InstanceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooManyNodes { nodes } => {
                write!(
                    formatter,
                    "the graph has {nodes} nodes, more than the {MAX_NODES} allowed"
                )
            }
            Self::UnknownNode { node } => write!(formatter, "node {} is not in the graph", node.index()),
            Self::ConsumptionLength {
                edges,
                resources,
                found,
            } => write!(
                formatter,
                "{edges} edges and {resources} resources need {} consumption values, but {found} were given",
                *edges as u128 * *resources as u128
            ),
            Self::Costs(error) => write!(formatter, "invalid costs: {error}"),
        }
    }
}

impl Error for InstanceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Costs(error) => Some(error),
            Self::TooManyNodes { .. } | Self::UnknownNode { .. } | Self::ConsumptionLength { .. } => None,
        }
    }
}

/// The reason an instance refused a set of costs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CostError {
    /// The costs do not hold one value per edge.
    Count { expected: usize, found: usize },
    /// The costs break the [range rule](Instance#range).
    OutOfRange,
}

impl Display for CostError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count { expected, found } => {
                write!(
                    formatter,
                    "the graph has {expected} edges, but {found} costs were given"
                )
            }
            Self::OutOfRange => write!(
                formatter,
                "the positive costs sum to i64::MAX or more, or the negative costs sum below i64::MIN"
            ),
        }
    }
}

impl Error for CostError {}

/// The reason the checker rejected a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Violation {
    /// The edge at `position` is not an edge of the graph.
    UnknownEdge { position: usize },
    /// The edge at `position` does not leave the node the path has reached.
    Disconnected { position: usize },
    /// The path enters `node` a second time.
    RepeatedNode { node: NodeId },
    /// The path ends at `node`, which is not the sink.
    WrongEnd { node: NodeId },
    /// The path consumes more of `resource` than its budget.
    OverBudget { resource: usize },
}

impl Display for Violation {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownEdge { position } => write!(formatter, "the edge at position {position} is not in the graph"),
            Self::Disconnected { position } => write!(
                formatter,
                "the edge at position {position} does not leave the node the path has reached"
            ),
            Self::RepeatedNode { node } => write!(formatter, "the path visits node {} twice", node.index()),
            Self::WrongEnd { node } => write!(formatter, "the path ends at node {}, not at the sink", node.index()),
            Self::OverBudget { resource } => {
                write!(formatter, "the path exceeds the budget of resource {resource}")
            }
        }
    }
}

impl Error for Violation {}
