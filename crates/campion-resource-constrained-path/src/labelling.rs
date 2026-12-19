//! Forward labelling, after Feillet, Dejax, Gendreau and Gueguen, "An exact algorithm
//! for the elementary shortest path problem with resource constraints: application to
//! some vehicle routing problems", Networks 44(3), 2004.
//!
//! [`solve`] finds a cheapest elementary path from the source to the sink within every
//! budget, or proves that none exists.
//!
//! # Labels
//!
//! A label is a path from the source: the node it ends at, its cost, its consumption of
//! each resource, the set of nodes it visits, and the label and edge it extends. The
//! search starts from the empty path at the source and extends labels oldest first,
//! along every edge to a node the label has not visited. A label that reaches the sink
//! is a complete path and is never extended.
//!
//! # Dominance
//!
//! At the same node, label A dominates label B when A costs at most as much as B, uses
//! at most as much of each resource, and visits a subset of B's nodes. Every completion
//! of B then also completes A, within the same budgets and at no higher cost. Cost and
//! resources alone are not enough: a label that visits a node that B does not cannot
//! take a completion through that node.
//!
//! Each node keeps a list of the labels that no other label there dominates. A new label
//! that a listed label dominates is dropped; of two equal labels the older stays. A new
//! label removes the listed labels it dominates, which are then never extended. Labels
//! live in an arena that only grows during a solve, so the ancestors of every label stay
//! there to rebuild its path.
//!
//! # Pruning
//!
//! The search drops a label when any of these holds:
//!
//! - Its consumption plus the [instance's](Instance) minimum consumption to the sink
//!   exceeds a budget in some resource.
//! - No walk of at most n - k edges leads from its node to the sink, where n is the
//!   number of nodes and k the number the label visits. A completion enters only nodes
//!   the label has not visited, so it has at most n - k edges.
//! - Its cost plus a lower bound on the cost of any completion is not below the cost of
//!   the best path found. A label's cost alone is never compared with the best path's,
//!   since a negative completion can lower it.
//!
//! The lower bound on a completion is the larger of two bounds, both valid for signed
//! costs, negative cycles and parallel edges:
//!
//! - The sum of all negative costs. A completion takes edges that are not on the label's
//!   path, each at most once, so it costs at least the sum of the negative costs among
//!   them.
//! - The least cost of a walk of at most n - k edges from the label's node to the sink.
//!   A completion is such a walk. At the start of each solve the workspace computes these
//!   costs for every node and edge count by Bellman-Ford rounds that each allow one more
//!   edge, which stay finite with negative cycles.
//!
//! # Limits and outcome
//!
//! Each label extended is a search node. Before it extends a label, the solve stops if
//! it has reached a [`Limits`] limit. The search is deterministic, so a node limit stops
//! it after the same extensions on every run.
//!
//! A solve that runs out of labels returns [`Outcome::Optimal`] with a cheapest path, or
//! [`Outcome::Infeasible`]. A solve that a limit stopped returns [`Outcome::Feasible`]
//! with the cheapest path it found, or [`Outcome::Unknown`] if it found none. Neither
//! carries a bound, since the cost of a waiting label bounds nothing when costs can be
//! negative.

use std::collections::VecDeque;
use std::time::Instant;

use campion_core::{Limits, Outcome, Report, Solution, Statistics};
use campion_graph::{EdgeId, NodeId};

use crate::{Instance, PathReport};

/// Finds a cheapest elementary path within every budget by forward labelling, as the
/// [module documentation](self) describes.
///
/// ```
/// use campion_core::{Limits, SolutionChecker};
/// use campion_graph::{Digraph, NodeId};
/// use campion_resource_constrained_path::{Instance, labelling};
///
/// // Two ways from node 0 to node 2: one edge, or two edges through node 1.
/// let graph = Digraph::from_edges(3, &[0, 0, 1], &[2, 1, 2])?;
/// let consumption = vec![1, 1, 1];
/// let instance = Instance::new(graph, NodeId::new(0), NodeId::new(2), consumption, vec![2], vec![5, 1, 1])?;
///
/// let report = labelling::solve(&instance, Limits::default());
/// let solution = report.outcome.solution().unwrap();
/// assert_eq!(solution.cost(), 2);
/// assert_eq!(instance.check(solution), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn solve(instance: &Instance, limits: Limits) -> PathReport {
    LabellingWorkspace::default().solve(instance, limits)
}

/// The storage of [`solve`], kept between solves.
///
/// A pricing loop that solves many instances, or one instance repriced many times, can
/// reuse one workspace, so that its buffers grow to the largest search and stay. Each
/// solve clears it first, so earlier solves never change a result.
#[derive(Debug, Clone, Default)]
pub struct LabellingWorkspace {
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
    /// Row h holds, for each node, the least cost of a walk of at most h edges from the
    /// node to the sink, or `None` if there is no such walk.
    walk_minima: Vec<Option<i128>>,
}

impl LabellingWorkspace {
    /// Solves as [`solve`] does, reusing this workspace's buffers.
    pub fn solve(&mut self, instance: &Instance, limits: Limits) -> PathReport {
        let start = Instant::now();
        let mut statistics = Statistics::default();
        let root = self.start(instance);
        // The label of the cheapest complete path found.
        let mut best = None;
        if instance.source() == instance.sink() {
            best = Some(root);
        } else if instance.can_reach_sink(instance.source(), uses_of(&self.uses, root, self.resources)) {
            self.nondominated[instance.source().index()].push(root);
            self.queue.push_back(root);
        }
        let mut is_interrupted = false;
        while let Some(label) = self.queue.pop_front() {
            let current = self.labels[label];
            if current.is_dominated || !self.may_improve(instance, &current, best) {
                continue;
            }
            statistics.elapsed = start.elapsed();
            if limits.is_reached_by(&statistics) {
                is_interrupted = true;
                break;
            }
            statistics.nodes += 1;
            self.extend(instance, label, &mut best);
        }
        statistics.elapsed = start.elapsed();
        Report {
            outcome: self.outcome(best, is_interrupted),
            statistics,
        }
    }

    /// Clears the workspace for `instance` and adds the label of the empty path at the
    /// source.
    fn start(&mut self, instance: &Instance) -> usize {
        let nodes = instance.graph().node_count() as usize;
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
        self.compute_walk_minima(instance);
        let source = instance.source();
        self.push(Label {
            node: source,
            cost: 0,
            visited: Visited::only(source),
            arrival: None,
            is_dominated: false,
        })
    }

    /// Extends `label` along every edge to a node it has not visited, and keeps each new
    /// label that may still lead to a path cheaper than `best`.
    fn extend(&mut self, instance: &Instance, label: usize, best: &mut Option<usize>) {
        let parent = self.labels[label];
        let graph = instance.graph();
        for &arc in graph.out_arcs(parent.node) {
            let head = graph.head(arc);
            if parent.visited.contains(head) {
                continue;
            }
            let edge = arc.edge();
            if !self.add_consumption(instance, label, edge) || !instance.can_reach_sink(head, &self.child_uses) {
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
            if !self.may_improve(instance, &child, *best) {
                continue;
            }
            if head == instance.sink() {
                *best = Some(self.push(child));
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

    /// Returns whether `label` may lead to a path cheaper than `best`: whether its cost
    /// plus the lower bound on its completion is below `best`'s cost. A label at the sink
    /// is complete, so its bound is zero.
    fn may_improve(&self, instance: &Instance, label: &Label, best: Option<usize>) -> bool {
        let bound = if label.node == instance.sink() {
            Some(0)
        } else {
            self.completion_bound(instance, label)
        };
        bound.is_some_and(|bound| {
            best.is_none_or(|best| i128::from(label.cost) + bound < i128::from(self.labels[best].cost))
        })
    }

    /// Returns the lower bound of the [module documentation](self#pruning) on the cost of
    /// any completion of `label`, which is not at the sink, or `None` if it has none.
    fn completion_bound(&self, instance: &Instance, label: &Label) -> Option<i128> {
        let nodes = instance.graph().node_count() as usize;
        let hops = nodes - label.visited.len();
        let walk = self.walk_minima[hops * nodes + label.node.index()]?;
        Some(walk.max(i128::from(instance.negative_cost_sum())))
    }

    /// Fills `walk_minima` by Bellman-Ford rounds that each allow one more edge, for up
    /// to n - 1 edges. A walk may repeat edges, so its sum can leave `i64`, but n - 1 ≤
    /// 63 costs fit in `i128`. Walks stop at the sink, since a completion does.
    fn compute_walk_minima(&mut self, instance: &Instance) {
        let graph = instance.graph();
        let nodes = graph.node_count() as usize;
        let sink = instance.sink();
        self.walk_minima.clear();
        self.walk_minima.resize(nodes * nodes, None);
        self.walk_minima[sink.index()] = Some(0);
        for hops in 1..nodes {
            let (earlier, later) = self.walk_minima.split_at_mut(hops * nodes);
            let previous = &earlier[(hops - 1) * nodes..];
            let current = &mut later[..nodes];
            current.copy_from_slice(previous);
            for node in (0..nodes as u32).map(NodeId::new).filter(|&node| node != sink) {
                for &arc in graph.out_arcs(node) {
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

    /// Adds `child`, whose consumption `child_uses` holds, to its node's list and to the
    /// queue, unless a listed label dominates it. Removes the listed labels it dominates.
    fn insert_nondominated(&mut self, child: Label) {
        let resources = self.resources;
        let list = &mut self.nondominated[child.node.index()];
        let is_dominated = list.iter().any(|&kept| {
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
        self.queue.push_back(label);
    }

    /// Adds `label`, whose consumption `child_uses` holds, to the arena and returns its
    /// index.
    fn push(&mut self, label: Label) -> usize {
        self.labels.push(label);
        self.uses.extend_from_slice(&self.child_uses);
        self.labels.len() - 1
    }

    fn outcome(&self, best: Option<usize>, is_interrupted: bool) -> Outcome<i64, Vec<EdgeId>> {
        let solution = best.map(|label| {
            Solution::new(self.path_to(label), self.labels[label].cost)
                .expect("the range rule keeps every path's cost below i64::MAX, which is infinity")
        });
        match (solution, is_interrupted) {
            (Some(solution), false) => Outcome::Optimal { solution, witness: () },
            (None, false) => Outcome::Infeasible,
            (Some(solution), true) => Outcome::Feasible { solution, bound: None },
            (None, true) => Outcome::Unknown { bound: None },
        }
    }

    /// Returns the edges of `label`'s path, in order from the source.
    fn path_to(&self, label: usize) -> Vec<EdgeId> {
        let mut path = Vec::new();
        let mut arrival = self.labels[label].arrival;
        while let Some(Arrival { parent, edge }) = arrival {
            path.push(edge);
            arrival = self.labels[parent].arrival;
        }
        path.reverse();
        path
    }
}

/// Returns whether label `a` dominates label `b` at the same node, by the rule of the
/// [module documentation](self#dominance).
fn dominates(a: &Label, a_uses: &[u64], b: &Label, b_uses: &[u64]) -> bool {
    a.cost <= b.cost && a.visited.is_subset_of(b.visited) && a_uses.iter().zip(b_uses).all(|(a, b)| a <= b)
}

fn uses_of(uses: &[u64], label: usize, resources: usize) -> &[u64] {
    &uses[label * resources..][..resources]
}

/// A path from the source, as the search stores it.
#[derive(Debug, Clone, Copy)]
struct Label {
    node: NodeId,
    cost: i64,
    visited: Visited,
    /// How the path reached `node`, or `None` for the empty path at the source.
    arrival: Option<Arrival>,
    /// Whether a later label at the same node dominates this one, so that it is never
    /// extended.
    is_dominated: bool,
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
struct Visited(u64);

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

    fn len(self) -> usize {
        self.0.count_ones() as usize
    }
}
