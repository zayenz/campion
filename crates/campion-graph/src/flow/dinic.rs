use campion_core::Cost;

use super::{FlowOutcome, FlowStatus, Instance, MaximumFlow, cuts};
use crate::{ArcId, NodeId};

/// The level of a node that a layering has not reached.
const UNREACHED: u32 = u32::MAX;

/// The buffers of [`maximum_flow`](super::maximum_flow) and its last result, reused
/// between calls.
///
/// Once a solve has warmed it up, a workspace allocates nothing for a network with no
/// more nodes and no more edges than it has seen, and a result replaces the one before
/// it. After an infeasible solve only [`infinite_path`](Self::infinite_path) has
/// meaning, and after an optimal one that path is empty. Before the first solve, the
/// results are empty.
///
/// ```
/// use campion_graph::flow::{FlowStatus, FlowWorkspace, Instance};
/// use campion_graph::{Digraph, NodeId};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let (source, sink) = (NodeId::new(0), NodeId::new(2));
/// let mut workspace = FlowWorkspace::new();
///
/// let status = workspace.maximum_flow(&Instance::directed(&graph, &[4_i64, 2], source, sink)?);
/// assert_eq!(status, FlowStatus::Optimal);
/// assert_eq!(workspace.value(), 2);
///
/// let status = workspace.maximum_flow(&Instance::directed(&graph, &[4_i64, 7], source, sink)?);
/// assert_eq!(status, FlowStatus::Optimal);
/// assert_eq!(workspace.value(), 4);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct FlowWorkspace<C> {
    /// Per arc, what may still flow along it.
    residuals: Vec<C>,
    /// Per edge, the net flow along its forward arc.
    flows: Vec<C>,
    value: C,
    /// Per node, its distance from the source in the last layering.
    levels: Vec<u32>,
    /// Per node, the position in its arcs of the next arc to try in this phase.
    next_arcs: Vec<u32>,
    /// The nodes in the order a breadth-first search reaches them.
    queue: Vec<NodeId>,
    /// The current search path, which after an infeasible solve is the witness.
    path: Vec<ArcId>,
    closest_to_source: Vec<bool>,
    closest_to_sink: Vec<bool>,
    is_cut_unique: bool,
    phases: u32,
    /// How many paths the last solve augmented along.
    augmentations: u64,
    /// How many arcs the last solve's searches examined.
    scanned_arcs: u64,
}

impl<C: Cost + Copy> Default for FlowWorkspace<C> {
    fn default() -> Self {
        Self {
            residuals: Vec::new(),
            flows: Vec::new(),
            value: C::ZERO,
            levels: Vec::new(),
            next_arcs: Vec::new(),
            queue: Vec::new(),
            path: Vec::new(),
            closest_to_source: Vec::new(),
            closest_to_sink: Vec::new(),
            is_cut_unique: false,
            phases: 0,
            augmentations: 0,
            scanned_arcs: 0,
        }
    }
}

impl<C: Cost + Copy> FlowWorkspace<C> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Solves `instance`, as [`maximum_flow`](super::maximum_flow) does, and replaces the
    /// previous result.
    pub fn maximum_flow(&mut self, instance: &Instance<'_, C>) -> FlowStatus {
        self.reset(instance);
        let is_infinite = |residual: C| residual.is_infinite();
        if self.layer(instance, is_infinite) {
            self.find_path(instance, is_infinite);
            return FlowStatus::Infeasible;
        }
        let is_open = |residual: C| residual > C::ZERO;
        while self.layer(instance, is_open) {
            self.phases += 1;
            self.next_arcs.fill(0);
            while self.find_path(instance, is_open) {
                self.augment();
            }
        }
        self.is_cut_unique = cuts::record_closest_cuts(
            instance,
            &self.residuals,
            &mut self.queue,
            &mut self.closest_to_source,
            &mut self.closest_to_sink,
        );
        self.value = cuts::net_outflow(instance, &self.flows);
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

    /// Returns how many blocking flows the last solve pushed.
    pub fn phases(&self) -> u32 {
        self.phases
    }

    /// Returns how many paths the last solve augmented along.
    pub(crate) fn augmentations(&self) -> u64 {
        self.augmentations
    }

    /// Returns how many arcs the last solve's searches examined: those its layerings
    /// looked at, and those its path searches tried. The closing search for the cuts is
    /// not counted.
    pub(crate) fn scanned_arcs(&self) -> u64 {
        self.scanned_arcs
    }

    /// Turns the result of a solve that ended in `status` into an outcome.
    pub(super) fn into_outcome(self, status: FlowStatus) -> FlowOutcome<C> {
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

    /// Empties every buffer and sizes it for `instance`. The reserves are what keep a
    /// later solve with longer paths from allocating.
    fn reset(&mut self, instance: &Instance<'_, C>) {
        let node_count = instance.node_count() as usize;
        let is_directed = instance.is_directed();
        self.residuals.clear();
        self.residuals
            .extend(instance.capacities().iter().flat_map(|&capacity| {
                let reverse = if is_directed { C::ZERO } else { capacity };
                [capacity, reverse]
            }));
        self.flows.clear();
        self.flows.resize(instance.edges().len(), C::ZERO);
        self.value = C::ZERO;
        self.levels.clear();
        self.levels.resize(node_count, UNREACHED);
        self.next_arcs.clear();
        self.next_arcs.resize(node_count, 0);
        self.queue.clear();
        self.queue.reserve(node_count);
        self.path.clear();
        self.path.reserve(node_count);
        self.closest_to_source.clear();
        self.closest_to_source.resize(node_count, false);
        self.closest_to_sink.clear();
        self.closest_to_sink.resize(node_count, true);
        self.is_cut_unique = false;
        self.phases = 0;
        self.augmentations = 0;
        self.scanned_arcs = 0;
    }

    /// Labels nodes with their distance from the source along arcs with a `usable`
    /// residual, and returns whether that reaches the sink.
    ///
    /// It stops the moment it labels the sink, when every node below the sink's level
    /// has its label, so all shortest paths survive. A failed call has run to
    /// exhaustion, so its labels are exactly the nodes the source reaches.
    fn layer(&mut self, instance: &Instance<'_, C>, usable: impl Fn(C) -> bool) -> bool {
        self.levels.fill(UNREACHED);
        self.levels[instance.source.index()] = 0;
        self.queue.clear();
        self.queue.push(instance.source);
        let mut next = 0;
        while let Some(&node) = self.queue.get(next) {
            next += 1;
            let level = self.levels[node.index()] + 1;
            for &arc in instance.network.arcs(node) {
                self.scanned_arcs += 1;
                let head = instance.network.head(arc);
                if self.levels[head.index()] != UNREACHED || !usable(self.residuals[arc.index()]) {
                    continue;
                }
                self.levels[head.index()] = level;
                if head == instance.sink {
                    return true;
                }
                self.queue.push(head);
            }
        }
        false
    }

    /// Extends `path` to the sink along arcs that climb one level and have a `usable`
    /// residual, and returns whether it got there. It starts where `path` ends, and it
    /// leaves `path` empty if the source has no way on.
    fn find_path(&mut self, instance: &Instance<'_, C>, usable: impl Fn(C) -> bool + Copy) -> bool {
        let end_of_path = self.path.last().map(|&arc| instance.network.head(arc));
        let mut node = end_of_path.unwrap_or(instance.source);
        while node != instance.sink {
            if let Some(arc) = self.next_arc(instance, node, usable) {
                self.path.push(arc);
                node = instance.network.head(arc);
                continue;
            }
            let Some(arc) = self.path.pop() else {
                return false;
            };
            node = instance.network.head(arc.rev());
            self.next_arcs[node.index()] += 1;
        }
        true
    }

    /// Returns the first arc from `node`'s current position that climbs one level and
    /// has a `usable` residual, and moves the position to it.
    fn next_arc(&mut self, instance: &Instance<'_, C>, node: NodeId, usable: impl Fn(C) -> bool) -> Option<ArcId> {
        let arcs = instance.network.arcs(node);
        let wanted_level = self.levels[node.index()] + 1;
        let position = &mut self.next_arcs[node.index()];
        while let Some(&arc) = arcs.get(*position as usize) {
            self.scanned_arcs += 1;
            let head = instance.network.head(arc);
            if self.levels[head.index()] == wanted_level && usable(self.residuals[arc.index()]) {
                return Some(arc);
            }
            *position += 1;
        }
        None
    }

    /// Pushes the lowest residual of `path` along it, then cuts `path` back to the first
    /// arc this saturated, so that the next search resumes from there. The
    /// [range](super#range) makes the amount finite, and [`Cost::minus`] would panic if
    /// it were not.
    fn augment(&mut self) {
        self.augmentations += 1;
        let amount = self.lowest_residual_on_path();
        for &arc in &self.path {
            self.residuals[arc.index()] = self.residuals[arc.index()].minus(amount);
            self.residuals[arc.rev().index()] = self.residuals[arc.rev().index()].plus(amount);
            let flow = &mut self.flows[arc.edge().index()];
            *flow = if arc.is_forward() {
                flow.plus(amount)
            } else {
                flow.minus(amount)
            };
        }
        let saturated = self
            .path
            .iter()
            .position(|arc| self.residuals[arc.index()] <= C::ZERO)
            .expect("x - x = 0 for the arc that set the amount");
        self.path.truncate(saturated);
    }

    fn lowest_residual_on_path(&self) -> C {
        let mut lowest = C::INFINITY;
        for arc in &self.path {
            let residual = self.residuals[arc.index()];
            if residual < lowest {
                lowest = residual;
            }
        }
        lowest
    }
}
