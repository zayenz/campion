//! The label search that both solvers run, in either direction.
//!
//! A [`LabelSearch`] grows paths from one end of the instance, its root, toward the
//! other, its end, with the dominance and pruning rules of the
//! [`labelling`](crate::labelling) documentation. Forward labels are paths from the
//! source and extend along the edges leaving their last node. Backward labels are paths
//! to the sink and extend along the edges entering their first node. A search can cap
//! the edges of the labels it extends, which the bidirectional join needs.

use std::collections::VecDeque;
use std::time::Instant;

use campion_core::{Limits, Outcome, Solution, Statistics};
use campion_graph::{ArcId, Digraph, EdgeId, NodeId};

use crate::Instance;

/// The work of one solve, read from a workspace after the solve.
///
/// The counts measure work done, not labels removed. A solve that a limit stopped
/// counts the work up to the stop.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct LabelCounts {
    /// The labels stored, counting the empty path that each search starts from and every
    /// complete path that a search kept as its best.
    pub labels: u64,
    /// The dominance tests between a new label and a label listed at the same node. A
    /// test of whether the listed label dominates the new one counts once, and so does a
    /// test of the reverse.
    pub dominance_checks: u64,
    /// The pairs of a forward and a backward label at the same node that the join
    /// examined. Forward labelling has no join, so it reports zero.
    pub join_checks: u64,
}

/// The direction a [`LabelSearch`] grows paths in.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Side {
    /// Paths from the source, extended along the edges leaving their last node.
    #[default]
    Forward,
    /// Paths to the sink, extended along the edges entering their first node.
    Backward,
}

impl Side {
    /// Returns the node where every label of this side starts.
    fn root(self, instance: &Instance) -> NodeId {
        match self {
            Self::Forward => instance.source(),
            Self::Backward => instance.sink(),
        }
    }

    /// Returns the node where a label of this side is a complete path.
    fn end(self, instance: &Instance) -> NodeId {
        match self {
            Self::Forward => instance.sink(),
            Self::Backward => instance.source(),
        }
    }

    /// Returns the arcs along which a label at `node` extends. Each arc's head is the
    /// node the extended label reaches: in [`Digraph::in_arcs`] it is the edge's source.
    fn arcs(self, graph: &Digraph, node: NodeId) -> &[ArcId] {
        match self {
            Self::Forward => graph.out_arcs(node),
            Self::Backward => graph.in_arcs(node),
        }
    }
}

/// How a [`LabelSearch::run`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SearchEnd {
    /// The search ran out of labels to extend.
    Exhausted,
    /// A limit stopped the search before it ran out of labels.
    Interrupted,
}

/// The limits of one solve and the statistics it has used of them, shared by every
/// search the solve runs.
pub(crate) struct Effort {
    limits: Limits,
    start: Instant,
    statistics: Statistics,
}

impl Effort {
    pub(crate) fn new(limits: Limits) -> Self {
        Self {
            limits,
            start: Instant::now(),
            statistics: Statistics::default(),
        }
    }

    /// Returns whether the solve has reached a node or time limit, which forbids
    /// another search node.
    pub(crate) fn is_limit_reached(&mut self) -> bool {
        self.statistics.elapsed = self.start.elapsed();
        self.limits.is_reached_by(&self.statistics)
    }

    /// Returns whether the solve has reached its time limit. Work that is not a search
    /// node checks this alone, so that a node limit equal to the nodes a search needed
    /// does not stop the solve after the search.
    pub(crate) fn is_out_of_time(&mut self) -> bool {
        self.statistics.elapsed = self.start.elapsed();
        self.limits.time.is_some_and(|time| self.statistics.elapsed >= time)
    }

    fn count_node(&mut self) {
        self.statistics.nodes += 1;
    }

    /// Returns the statistics of the solve, with the time it has taken so far.
    pub(crate) fn into_statistics(mut self) -> Statistics {
        self.statistics.elapsed = self.start.elapsed();
        self.statistics
    }
}

/// Returns the outcome of a solve that found `solution`, if any, and ended as `end`.
/// An interrupted solve carries no bound, since the cost of a waiting label bounds
/// nothing when costs can be negative.
pub(crate) fn outcome(solution: Option<Solution<i64, Vec<EdgeId>>>, end: SearchEnd) -> Outcome<i64, Vec<EdgeId>> {
    match (solution, end) {
        (Some(solution), SearchEnd::Exhausted) => Outcome::Optimal { solution, witness: () },
        (None, SearchEnd::Exhausted) => Outcome::Infeasible,
        (Some(solution), SearchEnd::Interrupted) => Outcome::Feasible { solution, bound: None },
        (None, SearchEnd::Interrupted) => Outcome::Unknown { bound: None },
    }
}

/// Returns `path` with `cost` as a solution.
pub(crate) fn solution(path: Vec<EdgeId>, cost: i64) -> Solution<i64, Vec<EdgeId>> {
    Solution::new(path, cost).expect("the range rule keeps every path's cost below i64::MAX, which is infinity")
}

/// A label search in one direction and its storage, kept between solves.
///
/// [`start`](Self::start) clears it for an instance; [`run`](Self::run) then extends
/// labels until none is left or a limit stops it. Afterwards the arena holds every
/// label stored, each node's list holds the labels there that no other label there
/// dominates, and [`best`](Self::best) is the cheapest complete path found.
#[derive(Debug, Clone, Default)]
pub(crate) struct LabelSearch {
    side: Side,
    /// A label with this many edges is listed but never extended.
    max_edges: usize,
    labels: Vec<Label>,
    /// The consumption of each label, one value per resource, in label order.
    uses: Vec<u64>,
    /// The labels at each node that no other label there dominates.
    nondominated: Vec<Vec<usize>>,
    /// The labels waiting to be extended, oldest first.
    queue: VecDeque<usize>,
    /// The consumption of the label being built.
    child_uses: Vec<u64>,
    resources: usize,
    /// Row h holds, for each node, the least cost of a walk of at most h edges between
    /// the node and the end, or `None` if there is no such walk.
    walk_minima: Vec<Option<i128>>,
    /// The cheapest complete path found, as a label.
    best: Option<usize>,
    /// The cost that a label's path must beat to be kept: the lesser of the cost given
    /// to [`run`](Self::run) and `best`'s cost.
    cost_to_beat: Option<i64>,
    counts: LabelCounts,
}

impl LabelSearch {
    /// The arena index of the empty path at the root, which [`start`](Self::start)
    /// stores first.
    pub(crate) const ROOT: usize = 0;

    /// Clears the search and stores the empty path at `side`'s root. A label with
    /// `max_edges` edges is never extended.
    ///
    /// When the root is the end, the empty path is complete and becomes the best path.
    /// Otherwise it is listed, and queued if `max_edges` is positive, unless the cached
    /// minima show that no path from it fits the budgets.
    pub(crate) fn start(&mut self, instance: &Instance, side: Side, max_edges: usize) {
        let nodes = instance.graph().node_count() as usize;
        self.side = side;
        self.max_edges = max_edges;
        self.resources = instance.resource_count();
        self.labels.clear();
        self.uses.clear();
        self.queue.clear();
        self.nondominated.resize_with(nodes, Vec::new);
        for list in &mut self.nondominated {
            list.clear();
        }
        self.child_uses.clear();
        self.child_uses.resize(self.resources, 0);
        self.best = None;
        self.cost_to_beat = None;
        self.counts = LabelCounts::default();
        self.compute_walk_minima(instance);
        let root = side.root(instance);
        let label = self.push(Label {
            node: root,
            cost: 0,
            visited: Visited::only(root),
            arrival: None,
            is_dominated: false,
        });
        if root == side.end(instance) {
            self.best = Some(label);
        } else if instance.can_complete(side, root, &self.child_uses) {
            self.nondominated[root.index()].push(label);
            if max_edges > 0 {
                self.queue.push_back(label);
            }
        }
    }

    /// Extends labels oldest first until none is left or `effort`'s limits stop the
    /// search. Keeps only labels whose paths may cost less than both `cost_to_beat` and
    /// the best complete path found. Each label extended is one search node.
    pub(crate) fn run(&mut self, instance: &Instance, cost_to_beat: Option<i64>, effort: &mut Effort) -> SearchEnd {
        let best_cost = self.best.map(|best| self.labels[best].cost);
        self.cost_to_beat = [cost_to_beat, best_cost].into_iter().flatten().min();
        while let Some(label) = self.queue.pop_front() {
            let current = self.labels[label];
            if current.is_dominated || !self.may_improve(instance, &current) {
                continue;
            }
            if effort.is_limit_reached() {
                return SearchEnd::Interrupted;
            }
            effort.count_node();
            self.extend(instance, label);
        }
        SearchEnd::Exhausted
    }

    /// Returns the label of the cheapest complete path found, if any.
    pub(crate) fn best(&self) -> Option<usize> {
        self.best
    }

    pub(crate) fn counts(&self) -> LabelCounts {
        self.counts
    }

    /// Returns the labels at `node` that no other label there dominates.
    pub(crate) fn listed(&self, node: NodeId) -> &[usize] {
        &self.nondominated[node.index()]
    }

    pub(crate) fn cost(&self, label: usize) -> i64 {
        self.labels[label].cost
    }

    pub(crate) fn visited(&self, label: usize) -> Visited {
        self.labels[label].visited
    }

    /// Returns `label`'s consumption of each resource.
    pub(crate) fn uses(&self, label: usize) -> &[u64] {
        uses_of(&self.uses, label, self.resources)
    }

    /// Returns the edges of `label`'s path from its node back to the root: in reverse
    /// path order for a forward label, and in path order for a backward one.
    pub(crate) fn edges_to_root(&self, label: usize) -> impl Iterator<Item = EdgeId> + '_ {
        std::iter::successors(self.labels[label].arrival, |arrival| {
            self.labels[arrival.parent].arrival
        })
        .map(|arrival| arrival.edge)
    }

    /// Extends `label` along every arc to a node it has not visited, and keeps each new
    /// label that may still lead to a path cheaper than the cost to beat.
    fn extend(&mut self, instance: &Instance, label: usize) {
        let parent = self.labels[label];
        let graph = instance.graph();
        let end = self.side.end(instance);
        for &arc in self.side.arcs(graph, parent.node) {
            let head = graph.head(arc);
            if parent.visited.contains(head) {
                continue;
            }
            let edge = arc.edge();
            if !self.add_consumption(instance, label, edge) || !instance.can_complete(self.side, head, &self.child_uses)
            {
                continue;
            }
            let cost = parent
                .cost
                .checked_add(instance.costs()[edge.index()])
                .expect("an elementary path takes each edge once, so the range rule keeps its cost exact");
            let child = Label {
                node: head,
                cost,
                visited: parent.visited.with(head),
                arrival: Some(Arrival { parent: label, edge }),
                is_dominated: false,
            };
            if !self.may_improve(instance, &child) {
                continue;
            }
            if head == end {
                self.best = Some(self.push(child));
                self.cost_to_beat = Some(cost);
            } else {
                self.insert_nondominated(child);
            }
        }
    }

    /// Sets `child_uses` to `parent`'s consumption plus `edge`'s. Returns `false` if a
    /// sum overflows, which exceeds every budget.
    fn add_consumption(&mut self, instance: &Instance, parent: usize, edge: EdgeId) -> bool {
        let parent_uses = uses_of(&self.uses, parent, self.resources);
        self.child_uses.clear();
        for (&used, &step) in parent_uses.iter().zip(instance.consumption(edge)) {
            let Some(total) = used.checked_add(step) else {
                return false;
            };
            self.child_uses.push(total);
        }
        true
    }

    /// Returns whether `label` may lead to a path cheaper than the cost to beat: whether
    /// its cost plus the lower bound on its completion is below that cost. A label at
    /// the end is complete, so its bound is zero.
    fn may_improve(&self, instance: &Instance, label: &Label) -> bool {
        let bound = if label.node == self.side.end(instance) {
            Some(0)
        } else {
            self.completion_bound(instance, label)
        };
        bound.is_some_and(|bound| {
            self.cost_to_beat
                .is_none_or(|cost_to_beat| i128::from(label.cost) + bound < i128::from(cost_to_beat))
        })
    }

    /// Returns the lower bound of the [labelling documentation](crate::labelling#pruning)
    /// on the cost of any completion of `label`, which is not at the end, or `None` if it
    /// has none.
    fn completion_bound(&self, instance: &Instance, label: &Label) -> Option<i128> {
        let nodes = instance.graph().node_count() as usize;
        let hops = nodes - label.visited.len();
        let walk = self.walk_minima[hops * nodes + label.node.index()]?;
        Some(walk.max(i128::from(instance.negative_cost_sum())))
    }

    /// Fills `walk_minima` by Bellman-Ford rounds that each allow one more edge, for up
    /// to n - 1 edges. A walk may repeat edges, so its sum can leave `i64`, but n - 1 ≤
    /// 63 costs fit in `i128`. Walks stop at the end, since a completion does.
    fn compute_walk_minima(&mut self, instance: &Instance) {
        let graph = instance.graph();
        let nodes = graph.node_count() as usize;
        let end = self.side.end(instance);
        self.walk_minima.clear();
        self.walk_minima.resize(nodes * nodes, None);
        self.walk_minima[end.index()] = Some(0);
        for hops in 1..nodes {
            let (earlier, later) = self.walk_minima.split_at_mut(hops * nodes);
            let previous = &earlier[(hops - 1) * nodes..];
            let current = &mut later[..nodes];
            current.copy_from_slice(previous);
            for node in (0..nodes as u32).map(NodeId::new).filter(|&node| node != end) {
                for &arc in self.side.arcs(graph, node) {
                    let Some(rest) = previous[graph.head(arc).index()] else {
                        continue;
                    };
                    let total = rest + i128::from(instance.costs()[arc.edge().index()]);
                    if current[node.index()].is_none_or(|minimum| total < minimum) {
                        current[node.index()] = Some(total);
                    }
                }
            }
        }
    }

    /// Adds `child`, whose consumption `child_uses` holds, to its node's list unless a
    /// listed label dominates it, and removes the listed labels it dominates. Queues it
    /// if it has fewer than `max_edges` edges.
    fn insert_nondominated(&mut self, child: Label) {
        let resources = self.resources;
        let counts = &mut self.counts;
        let list = &mut self.nondominated[child.node.index()];
        let is_dominated = list.iter().any(|&kept| {
            counts.dominance_checks += 1;
            dominates(
                &self.labels[kept],
                uses_of(&self.uses, kept, resources),
                &child,
                &self.child_uses,
            )
        });
        if is_dominated {
            return;
        }
        let labels = &mut self.labels;
        list.retain(|&kept| {
            counts.dominance_checks += 1;
            let is_dominated = dominates(
                &child,
                &self.child_uses,
                &labels[kept],
                uses_of(&self.uses, kept, resources),
            );
            labels[kept].is_dominated |= is_dominated;
            !is_dominated
        });
        let label = self.push(child);
        self.nondominated[child.node.index()].push(label);
        if child.edge_count() < self.max_edges {
            self.queue.push_back(label);
        }
    }

    /// Adds `label`, whose consumption `child_uses` holds, to the arena and returns its
    /// index.
    fn push(&mut self, label: Label) -> usize {
        self.labels.push(label);
        self.uses.extend_from_slice(&self.child_uses);
        self.counts.labels += 1;
        self.labels.len() - 1
    }
}

/// Returns whether label `a` dominates label `b` at the same node, by the rule of the
/// [labelling documentation](crate::labelling#dominance).
fn dominates(a: &Label, a_uses: &[u64], b: &Label, b_uses: &[u64]) -> bool {
    a.cost <= b.cost && a.visited.is_subset_of(b.visited) && a_uses.iter().zip(b_uses).all(|(a, b)| a <= b)
}

fn uses_of(uses: &[u64], label: usize, resources: usize) -> &[u64] {
    &uses[label * resources..][..resources]
}

/// A path from the root, as the search stores it.
#[derive(Debug, Clone, Copy)]
struct Label {
    node: NodeId,
    cost: i64,
    visited: Visited,
    /// How the path reached `node`, or `None` for the empty path at the root.
    arrival: Option<Arrival>,
    /// Whether a later label at the same node dominates this one, so that it is never
    /// extended.
    is_dominated: bool,
}

impl Label {
    /// Returns the number of edges of the path, one fewer than the nodes it visits.
    fn edge_count(&self) -> usize {
        self.visited.len() - 1
    }
}

/// The label a label extends and the edge it takes.
#[derive(Debug, Clone, Copy)]
struct Arrival {
    parent: usize,
    edge: EdgeId,
}

/// A set of nodes, one bit per node. [`MAX_NODES`](crate::MAX_NODES) keeps every node
/// below 64.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Visited(u64);

impl Visited {
    fn only(node: NodeId) -> Self {
        Self(1 << node.index())
    }

    fn contains(self, node: NodeId) -> bool {
        self.0 & (1 << node.index()) != 0
    }

    fn with(self, node: NodeId) -> Self {
        Self(self.0 | 1 << node.index())
    }

    fn is_subset_of(self, other: Self) -> bool {
        self.0 & !other.0 == 0
    }

    /// Returns whether this set and `other` have `node` as their only common node.
    pub(crate) fn meets_only_at(self, other: Self, node: NodeId) -> bool {
        self.0 & other.0 == 1 << node.index()
    }

    fn len(self) -> usize {
        self.0.count_ones() as usize
    }
}
