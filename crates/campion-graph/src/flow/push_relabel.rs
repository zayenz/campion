use std::iter::zip;

use campion_core::Cost;

use super::{FlowOutcome, FlowStatus, Instance, MaximumFlow, cuts, finite_total};
use crate::{ArcId, NodeId};

mod buckets;

use buckets::Buckets;

/// The work that a relabelling counts besides the arcs it scans, hi_pr's `BETA`.
const RELABEL_WORK: usize = 12;

/// The order in which [`push_relabel`] takes the nodes that hold excess.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Selection {
    /// The node with the highest label first, as in hi_pr. This does O(n²√m) pushes.
    #[default]
    HighestLabel,
    /// The nodes in the order they gained excess. This does O(n³) pushes.
    Fifo,
}

/// Finds a maximum flow and the minimum cuts of `instance` by push-relabel, taking
/// nodes by `selection`, as the [module documentation](super#push-relabel) describes.
///
/// The value, the cuts and [`is_cut_unique`](MaximumFlow::is_cut_unique) are those of
/// [`maximum_flow`](super::maximum_flow) on `i64`, although the flows may differ, and
/// [`phases`](MaximumFlow::phases) counts the global relabellings.
///
/// ```
/// use campion_graph::flow::{FlowOutcome, Instance, Selection, push_relabel};
/// use campion_graph::{Digraph, NodeId};
///
/// let graph = Digraph::from_edges(4, &[0, 0, 1, 1, 2], &[1, 2, 2, 3, 3])?;
/// let capacities = [3, 2, 1, 2, 3];
/// let instance = Instance::directed(&graph, &capacities, NodeId::new(0), NodeId::new(3))?;
///
/// for selection in [Selection::HighestLabel, Selection::Fifo] {
///     let FlowOutcome::Optimal(found) = push_relabel(&instance, selection) else {
///         panic!("every capacity is finite");
///     };
///     assert_eq!(found.value, 5);
///     assert_eq!(instance.check_cut(&found.flows, &found.closest_to_sink), Ok(()));
/// }
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn push_relabel<C: Cost>(instance: &Instance<'_, C>, selection: Selection) -> FlowOutcome<C> {
    let mut workspace = PushRelabelWorkspace::new();
    let status = workspace.maximum_flow(instance, selection);
    workspace.into_outcome(status)
}

/// The buffers of [`push_relabel`] and its last result, reused between calls.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a network with no
/// more nodes and no more edges than it has seen, whichever the selection, and a result
/// replaces the one before it. After an infeasible solve only
/// [`infinite_path`](Self::infinite_path) has meaning, and after an optimal one that
/// path is empty. Before the first solve, the results are empty.
///
/// ```
/// use campion_graph::flow::{FlowStatus, Instance, PushRelabelWorkspace, Selection};
/// use campion_graph::{Digraph, NodeId};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let (source, sink) = (NodeId::new(0), NodeId::new(2));
/// let mut workspace = PushRelabelWorkspace::new();
///
/// let instance = Instance::directed(&graph, &[4, 2], source, sink)?;
/// assert_eq!(workspace.maximum_flow(&instance, Selection::HighestLabel), FlowStatus::Optimal);
/// assert_eq!(workspace.value(), 2);
///
/// let instance = Instance::directed(&graph, &[4, 7], source, sink)?;
/// assert_eq!(workspace.maximum_flow(&instance, Selection::Fifo), FlowStatus::Optimal);
/// assert_eq!(workspace.value(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct PushRelabelWorkspace<C> {
    /// Per arc, what may still flow along it. During the search an infinite capacity
    /// counts as 2T, and the result holds the true residuals.
    residuals: Vec<C>,
    /// Per edge, the net flow along its forward arc.
    flows: Vec<C>,
    value: C,
    /// Per node, its inflow less its outflow.
    excesses: Vec<C>,
    /// Per node, its label in the current phase. The node count is the top label.
    labels: Vec<u32>,
    /// Per node, the position in its arcs of the next arc to try.
    current_arcs: Vec<u32>,
    buckets: Buckets,
    /// The nodes in the order a breadth-first search reaches them.
    queue: Vec<NodeId>,
    /// The nodes that the source reaches along infinite arcs, in the order a
    /// breadth-first search reaches them, the source first.
    source_set: Vec<NodeId>,
    /// Per node, whether it is in `source_set`.
    is_in_source_set: Vec<bool>,
    /// Per node of `source_set` but the source, the infinite arc that reached it.
    parent_arcs: Vec<Option<ArcId>>,
    /// The relabelling work since the last global relabelling.
    work: usize,
    /// After an infeasible solve, the witness.
    path: Vec<ArcId>,
    closest_to_source: Vec<bool>,
    closest_to_sink: Vec<bool>,
    is_cut_unique: bool,
    phases: u32,
}

impl<C: Cost> Default for PushRelabelWorkspace<C> {
    fn default() -> Self {
        Self {
            residuals: Vec::new(),
            flows: Vec::new(),
            value: C::ZERO,
            excesses: Vec::new(),
            labels: Vec::new(),
            current_arcs: Vec::new(),
            buckets: Buckets::default(),
            queue: Vec::new(),
            source_set: Vec::new(),
            is_in_source_set: Vec::new(),
            parent_arcs: Vec::new(),
            work: 0,
            path: Vec::new(),
            closest_to_source: Vec::new(),
            closest_to_sink: Vec::new(),
            is_cut_unique: false,
            phases: 0,
        }
    }
}

impl<C: Cost> PushRelabelWorkspace<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`push_relabel`] does, and replaces the previous result.
    pub fn maximum_flow(&mut self, instance: &Instance<'_, C>, selection: Selection) -> FlowStatus {
        self.reset(instance, selection);
        self.find_source_set(instance);
        if self.is_in_source_set[instance.sink.index()] {
            self.record_infinite_path(instance);
            return FlowStatus::Infeasible;
        }
        self.saturate_source_set(instance);
        self.build_preflow(instance, selection);
        self.return_excess(instance);
        self.route_through_source_set(instance);
        self.record_results(instance);
        FlowStatus::Optimal
    }

    /// Returns, per edge, the net flow along its forward arc, as
    /// [`MaximumFlow::flows`] describes.
    pub fn flows(&self) -> &[C] {
        &self.flows
    }

    /// Returns the value of the flow, as [`MaximumFlow::value`] describes.
    pub fn value(&self) -> C {
        self.value
    }

    /// Returns, per node, whether it is on the source side of the minimum cut closest to
    /// the source.
    pub fn closest_to_source(&self) -> &[bool] {
        &self.closest_to_source
    }

    /// Returns, per node, whether it is on the source side of the minimum cut closest to
    /// the sink.
    pub fn closest_to_sink(&self) -> &[bool] {
        &self.closest_to_sink
    }

    /// Returns whether exactly one set of nodes gives a minimum cut, as the
    /// [module documentation](super#minimum-cuts) defines it.
    pub fn is_cut_unique(&self) -> bool {
        self.is_cut_unique
    }

    /// Returns the path of an infeasible solve, as [`FlowOutcome::Infeasible`] describes.
    pub fn infinite_path(&self) -> &[ArcId] {
        &self.path
    }

    /// Returns how many global relabellings the last solve ran.
    pub fn phases(&self) -> u32 {
        self.phases
    }

    /// Turns the result of a solve that ended in `status` into an outcome.
    fn into_outcome(self, status: FlowStatus) -> FlowOutcome<C> {
        match status {
            FlowStatus::Optimal => FlowOutcome::Optimal(MaximumFlow {
                flows: self.flows,
                value: self.value,
                closest_to_source: self.closest_to_source,
                closest_to_sink: self.closest_to_sink,
                is_cut_unique: self.is_cut_unique,
                phases: self.phases,
            }),
            FlowStatus::Infeasible => FlowOutcome::Infeasible { path: self.path },
        }
    }

    /// Empties every buffer and sizes it for `instance`, with the residuals of the
    /// search: each infinite capacity counts as 2T, where T is
    /// [the total of the finite ones](super#range). Sizing the buckets here is what
    /// keeps a solve after an infeasible one from allocating.
    fn reset(&mut self, instance: &Instance<'_, C>, selection: Selection) {
        let node_count = instance.node_count() as usize;
        let is_directed = instance.is_directed();
        let total = finite_total(instance.network, instance.capacities());
        let stand_in = total.plus(total);
        self.residuals.clear();
        self.residuals
            .extend(instance.capacities().iter().flat_map(|&capacity| {
                let forward = if capacity.is_infinite() { stand_in } else { capacity };
                [forward, if is_directed { C::ZERO } else { forward }]
            }));
        self.flows.clear();
        self.flows.resize(instance.edges().len(), C::ZERO);
        self.value = C::ZERO;
        self.excesses.clear();
        self.excesses.resize(node_count, C::ZERO);
        self.labels.clear();
        self.labels.resize(node_count, node_count as u32);
        self.current_arcs.clear();
        self.current_arcs.resize(node_count, 0);
        self.buckets.clear(node_count, selection);
        self.queue.clear();
        self.queue.reserve(node_count);
        self.source_set.clear();
        self.source_set.reserve(node_count);
        self.is_in_source_set.clear();
        self.is_in_source_set.resize(node_count, false);
        self.parent_arcs.clear();
        self.parent_arcs.resize(node_count, None);
        self.work = 0;
        self.path.clear();
        self.path.reserve(node_count);
        self.closest_to_source.clear();
        self.closest_to_source.resize(node_count, false);
        self.closest_to_sink.clear();
        self.closest_to_sink.resize(node_count, true);
        self.is_cut_unique = false;
        self.phases = 0;
    }

    /// Finds the source set, the nodes the source reaches along arcs of infinite
    /// capacity, by a breadth-first search, which stops if it reaches the sink. Each node
    /// it reaches has a parent arc on a shortest path.
    fn find_source_set(&mut self, instance: &Instance<'_, C>) {
        let network = instance.network;
        self.is_in_source_set[instance.source.index()] = true;
        self.source_set.push(instance.source);
        let mut next = 0;
        while let Some(&node) = self.source_set.get(next) {
            next += 1;
            for &arc in network.arcs(node) {
                let head = network.head(arc);
                if self.is_in_source_set[head.index()] || !is_infinite_arc(instance, arc) {
                    continue;
                }
                self.is_in_source_set[head.index()] = true;
                self.parent_arcs[head.index()] = Some(arc);
                if head == instance.sink {
                    return;
                }
                self.source_set.push(head);
            }
        }
    }

    /// Records the path of parent arcs from the source to the sink.
    fn record_infinite_path(&mut self, instance: &Instance<'_, C>) {
        let mut node = instance.sink;
        while let Some(arc) = self.parent_arcs[node.index()] {
            self.path.push(arc);
            node = instance.network.head(arc.rev());
        }
        self.path.reverse();
    }

    /// Saturates every arc that leaves the source set, which starts the preflow. No
    /// infinite arc leaves it, so the excess this creates is at most T.
    fn saturate_source_set(&mut self, instance: &Instance<'_, C>) {
        let network = instance.network;
        for position in 0..self.source_set.len() {
            let node = self.source_set[position];
            for &arc in network.arcs(node) {
                let head = network.head(arc);
                let residual = self.residuals[arc.index()];
                if !self.is_in_source_set[head.index()] && residual > C::ZERO {
                    self.push(arc, [node, head], residual);
                }
            }
        }
    }

    /// The first phase: pushes excess towards the sink until no node below the top label
    /// holds any, which leaves the value of a minimum cut at the sink. A global
    /// relabelling starts it and recurs whenever the relabelling work since the last one
    /// passes hi_pr's threshold.
    fn build_preflow(&mut self, instance: &Instance<'_, C>, selection: Selection) {
        let threshold = global_relabelling_threshold(instance);
        self.relabel_globally(instance, selection);
        while let Some(node) = self.buckets.pop_active(&self.labels) {
            self.discharge(instance, node);
            if self.work > threshold {
                self.relabel_globally(instance, selection);
            }
        }
    }

    /// Labels each node with its distance to the sink along open arcs, or the top label
    /// if it has no such path or is in the source set, and rebuilds the buckets from
    /// those labels.
    fn relabel_globally(&mut self, instance: &Instance<'_, C>, selection: Selection) {
        let network = instance.network;
        let top = instance.node_count();
        self.phases += 1;
        self.work = 0;
        self.labels.fill(top);
        self.labels[instance.sink.index()] = 0;
        self.queue.clear();
        self.queue.push(instance.sink);
        let mut next = 0;
        while let Some(&node) = self.queue.get(next) {
            next += 1;
            let label = self.labels[node.index()] + 1;
            for &arc in network.arcs(node) {
                let tail = network.head(arc);
                let is_new = self.labels[tail.index()] == top && !self.is_in_source_set[tail.index()];
                if is_new && self.residuals[arc.rev().index()] > C::ZERO {
                    self.labels[tail.index()] = label;
                    self.queue.push(tail);
                }
            }
        }

        self.buckets.clear(top as usize, selection);
        for &node in &self.queue {
            let label = self.labels[node.index()];
            self.buckets.insert(node, label);
            if node != instance.sink && self.excesses[node.index()] > C::ZERO {
                self.buckets.activate(node, label);
            }
        }
        self.current_arcs.fill(0);
    }

    /// Pushes and relabels `node` until it holds no excess or has the top label.
    fn discharge(&mut self, instance: &Instance<'_, C>, node: NodeId) {
        while !self.push_downhill(instance, node) && self.relabel(instance, node) {}
    }

    /// Pushes `node`'s excess along open arcs to nodes one label lower, from its current
    /// arc on, and returns whether that emptied it. A node that gains its first excess
    /// becomes active.
    fn push_downhill(&mut self, instance: &Instance<'_, C>, node: NodeId) -> bool {
        let network = instance.network;
        let arcs = network.arcs(node);
        let lower = self.labels[node.index()] - 1;
        while let Some(&arc) = arcs.get(self.current_arcs[node.index()] as usize) {
            let head = network.head(arc);
            let residual = self.residuals[arc.index()];
            if residual > C::ZERO && self.labels[head.index()] == lower {
                let excess = self.excesses[node.index()];
                let is_idle = self.excesses[head.index()] <= C::ZERO;
                self.push(arc, [node, head], if residual < excess { residual } else { excess });
                if is_idle && head != instance.sink {
                    self.buckets.activate(head, lower);
                }
                if self.excesses[node.index()] <= C::ZERO {
                    return true;
                }
            }
            self.current_arcs[node.index()] += 1;
        }
        false
    }

    /// Raises `node`'s label to one more than the lowest label it has an open arc to, and
    /// returns whether that is below the top. If no other node had its label, the gap
    /// heuristic lifts every node above that label, `node` too, to the top instead.
    fn relabel(&mut self, instance: &Instance<'_, C>, node: NodeId) -> bool {
        let network = instance.network;
        let top = instance.node_count();
        let old = self.labels[node.index()];
        self.buckets.remove(node, old);
        if self.buckets.is_empty(old) {
            self.buckets.lift_above(old, &mut self.labels);
            self.labels[node.index()] = top;
            return false;
        }
        let arcs = network.arcs(node);
        let lowest = arcs
            .iter()
            .filter(|&&arc| self.residuals[arc.index()] > C::ZERO && network.head(arc) != node)
            .map(|&arc| self.labels[network.head(arc).index()])
            .min()
            .unwrap_or(top);
        self.work += RELABEL_WORK + arcs.len();
        self.current_arcs[node.index()] = 0;
        let label = if lowest < top { lowest + 1 } else { top };
        self.labels[node.index()] = label;
        if label == top {
            return false;
        }
        self.buckets.insert(node, label);
        true
    }

    /// The second phase: returns the excess left outside the source set and the sink to
    /// the source set, by first in, first out push and relabel along arcs that cancel
    /// flow, so that no flow grows. Labels start at each node's distance to the source
    /// set. On exact types every excess gets back. Rounding on `f64` can leave some that
    /// no arc can cancel, and a node lifted to the top keeps it.
    fn return_excess(&mut self, instance: &Instance<'_, C>) {
        self.label_by_distance_to_source_set(instance);
        let top = instance.node_count();
        self.buckets.clear(top as usize, Selection::Fifo);
        self.current_arcs.fill(0);
        for index in 0..top {
            let node = NodeId::new(index);
            let is_stranded =
                !self.is_in_source_set[node.index()] && node != instance.sink && self.excesses[node.index()] > C::ZERO;
            if is_stranded && self.labels[node.index()] < top {
                self.buckets.activate(node, self.labels[node.index()]);
            }
        }
        while let Some(node) = self.buckets.pop_active(&self.labels) {
            while !self.cancel_downhill(instance, node) && self.relabel_for_return(instance, node) {}
        }
    }

    /// Labels each node with its distance to the source set along arcs that cancel flow,
    /// or the top label if it has no such path.
    fn label_by_distance_to_source_set(&mut self, instance: &Instance<'_, C>) {
        let network = instance.network;
        let top = instance.node_count();
        self.labels.fill(top);
        self.queue.clear();
        for &node in &self.source_set {
            self.labels[node.index()] = 0;
            self.queue.push(node);
        }
        let mut next = 0;
        while let Some(&node) = self.queue.get(next) {
            next += 1;
            let label = self.labels[node.index()] + 1;
            for &arc in network.arcs(node) {
                let tail = network.head(arc);
                if self.labels[tail.index()] == top && self.cancellable(arc.rev()) > C::ZERO {
                    self.labels[tail.index()] = label;
                    self.queue.push(tail);
                }
            }
        }
    }

    /// Moves `node`'s excess along arcs that cancel flow, to nodes one label lower, from
    /// its current arc on, and returns whether that emptied it. A node outside the
    /// source set that gains its first excess becomes active.
    fn cancel_downhill(&mut self, instance: &Instance<'_, C>, node: NodeId) -> bool {
        let network = instance.network;
        let arcs = network.arcs(node);
        let lower = self.labels[node.index()] - 1;
        while let Some(&arc) = arcs.get(self.current_arcs[node.index()] as usize) {
            let head = network.head(arc);
            let cancellable = self.cancellable(arc);
            if cancellable > C::ZERO && self.labels[head.index()] == lower {
                let excess = self.excesses[node.index()];
                let is_idle = self.excesses[head.index()] <= C::ZERO;
                self.move_excess(
                    arc,
                    [node, head],
                    if cancellable < excess { cancellable } else { excess },
                );
                if is_idle && !self.is_in_source_set[head.index()] {
                    self.buckets.activate(head, lower);
                }
                if self.excesses[node.index()] <= C::ZERO {
                    return true;
                }
            }
            self.current_arcs[node.index()] += 1;
        }
        false
    }

    /// Raises `node`'s label to one more than the lowest label it has an arc that cancels
    /// flow to, and returns whether that is below the top. A label at the top means that
    /// no such path leads to the source set, which happens only by rounding.
    fn relabel_for_return(&mut self, instance: &Instance<'_, C>, node: NodeId) -> bool {
        let network = instance.network;
        let top = instance.node_count();
        let lowest = network
            .arcs(node)
            .iter()
            .filter(|&&arc| self.cancellable(arc) > C::ZERO)
            .map(|&arc| self.labels[network.head(arc).index()])
            .min()
            .unwrap_or(top);
        self.current_arcs[node.index()] = 0;
        let label = if lowest < top { lowest + 1 } else { top };
        self.labels[node.index()] = label;
        label < top
    }

    /// Balances every node of the source set but the source, by routing each one's
    /// deficit to it along its parent arc, children before parents. Those arcs are
    /// infinite, and the second phase leaves no node of the set with a surplus, so this
    /// only adds flow along them.
    fn route_through_source_set(&mut self, instance: &Instance<'_, C>) {
        for position in (1..self.source_set.len()).rev() {
            let node = self.source_set[position];
            let arc = self.parent_arcs[node.index()].expect("each node of the source set but the source has a parent");
            let deficit = C::ZERO.minus(self.excesses[node.index()]);
            if deficit > C::ZERO {
                self.move_excess(arc, [instance.network.head(arc.rev()), node], deficit);
            }
        }
    }

    /// Replaces the residuals of the search by those of the flow under the true
    /// capacities, and records the cuts and the value from them.
    fn record_results(&mut self, instance: &Instance<'_, C>) {
        let is_directed = instance.is_directed();
        self.residuals.clear();
        self.residuals
            .extend(zip(instance.capacities(), &self.flows).flat_map(|(&capacity, &flow)| {
                let backward = if is_directed { C::ZERO } else { capacity };
                [capacity.minus(flow), backward.plus(flow)]
            }));
        self.is_cut_unique = cuts::record_closest_cuts(
            instance,
            &self.residuals,
            &mut self.queue,
            &mut self.closest_to_source,
            &mut self.closest_to_sink,
        );
        self.value = cuts::net_outflow(instance, &self.flows);
    }

    /// Moves `amount` along `arc` in the search's residuals, and then as
    /// [`move_excess`](Self::move_excess) does.
    fn push(&mut self, arc: ArcId, ends: [NodeId; 2], amount: C) {
        self.residuals[arc.index()] = self.residuals[arc.index()].minus(amount);
        self.residuals[arc.rev().index()] = self.residuals[arc.rev().index()].plus(amount);
        self.move_excess(arc, ends, amount);
    }

    /// Moves `amount` of flow along `arc`, from the excess of the first of `ends`, its
    /// tail, to that of the second, its head.
    fn move_excess(&mut self, arc: ArcId, [tail, head]: [NodeId; 2], amount: C) {
        let flow = &mut self.flows[arc.edge().index()];
        *flow = if arc.is_forward() {
            flow.plus(amount)
        } else {
            flow.minus(amount)
        };
        self.excesses[tail.index()] = self.excesses[tail.index()].minus(amount);
        self.excesses[head.index()] = self.excesses[head.index()].plus(amount);
    }

    /// Returns how much flow runs against `arc`, into its tail along its edge, which a
    /// push along `arc` can cancel. It is not positive when none does.
    fn cancellable(&self, arc: ArcId) -> C {
        let flow = self.flows[arc.edge().index()];
        if arc.is_forward() { C::ZERO.minus(flow) } else { flow }
    }
}

/// Returns how much relabelling work the first phase allows between global
/// relabellings: hi_pr's 6n + m, with n nodes and m edges, over its frequency of one half.
fn global_relabelling_threshold<C: Cost>(instance: &Instance<'_, C>) -> usize {
    2 * (6 * instance.node_count() as usize + instance.edges().len())
}

/// Returns whether `arc` has infinite capacity, as an edge's forward arc or either arc of
/// an undirected edge does when the edge's capacity is infinite.
fn is_infinite_arc<C: Cost>(instance: &Instance<'_, C>, arc: ArcId) -> bool {
    let is_open = arc.is_forward() || !instance.is_directed();
    is_open && instance.capacities()[arc.edge().index()].is_infinite()
}
