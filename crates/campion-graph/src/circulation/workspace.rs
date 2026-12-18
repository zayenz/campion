use std::iter::zip;

use campion_core::Cost;

use super::{CirculationError, Instance};
use crate::builder::MAX_EDGES;
use crate::flow::{self, FlowError, FlowStatus, FlowWorkspace};
use crate::scc::SccWorkspace;
use crate::{Digraph, EdgeId, Mask, NodeId, View};

/// How the last [`CirculationWorkspace::solve`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CirculationStatus {
    /// The workspace holds a flow that meets every bound and every supply, and the
    /// strongly connected components of its residual graph.
    Feasible,
    /// The workspace holds a barrier for the current bounds.
    Infeasible,
}

/// A circulation instance whose upper bounds change between solves, and which repairs
/// its previous flow rather than solving from scratch, as the
/// [module documentation](super#re-solving) describes.
///
/// Once a solve has warmed it up, a solve allocates nothing, and neither does
/// [`separating_set`](Self::separating_set) into a buffer with room for every node. The
/// methods that take an [`EdgeId`] panic if the graph has no such edge.
///
/// ```
/// use campion_graph::circulation::{CirculationStatus, CirculationWorkspace, Instance};
/// use campion_graph::{Digraph, EdgeId, NodeId};
///
/// // Node 0 sends 1 to node 2, through node 1 or directly. Each arc carries 0 or 1.
/// let graph = Digraph::from_edges(3, &[0, 1, 0], &[1, 2, 2])?;
/// let instance = Instance::new(graph, vec![1, 0, -1], vec![0; 3], vec![1; 3])?;
/// let mut workspace = CirculationWorkspace::new(instance)?;
///
/// assert_eq!(workspace.solve(&[1, 1, 1])?, CirculationStatus::Feasible);
/// // Either route can carry the unit, so no arc is fixed.
/// assert!((0..3).all(|edge| workspace.can_leave_bound(EdgeId::new(edge)) == Some(true)));
///
/// // Closing the direct arc fixes the route through node 1.
/// assert_eq!(workspace.solve(&[1, 1, 0])?, CirculationStatus::Feasible);
/// assert_eq!(workspace.flows(), [1, 1, 0]);
/// assert_eq!(workspace.can_leave_bound(EdgeId::new(0)), Some(false));
/// // The direct arc's bounds are equal now, so it is not reported.
/// assert_eq!(workspace.can_leave_bound(EdgeId::new(2)), None);
///
/// // The flow on arc 0 is at its upper bound, and its tail reaches no more than this.
/// let mut set = Vec::new();
/// let separating = workspace.separating_set(EdgeId::new(0), &mut set);
/// assert_eq!(separating, Some(&[NodeId::new(0)][..]));
///
/// // Closing the route through node 1 as well leaves node 2 short.
/// assert_eq!(workspace.solve(&[0, 1, 0])?, CirculationStatus::Infeasible);
/// assert_eq!(workspace.instance().check_barrier(workspace.barrier()), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct CirculationWorkspace {
    /// The digraph, the supplies, the lower bounds and the upper bounds of the last
    /// solve.
    instance: Instance,
    /// The repair's network: n + 2 nodes, the last two the super source and the super
    /// sink, and four blocks of edges. Edges `0..m` are the input's edges, `m..2m` the
    /// same edges reversed, `2m..2m+n` run from the super source to each node, and
    /// `2m+n..2m+2n` from each node to the super sink.
    network: Digraph,
    /// Per edge of the input, its flow. It stays within the bounds of the last solve.
    flows: Vec<i64>,
    /// Per node, what it still has to send under `flows`: its supply minus its net
    /// outflow, negative for a node that has to receive.
    imbalances: Vec<i64>,
    /// Per edge of `network`, its capacity in the repair.
    capacities: Vec<i64>,
    flow_workspace: FlowWorkspace<i64>,
    /// How the last solve ended, or `None` before the first one.
    status: Option<CirculationStatus>,
    barrier: Vec<NodeId>,
    /// Hides the super source and the super sink, and with them the edges at them.
    input_nodes: Mask,
    /// Shows the edges of `network` with residual capacity under `flows`.
    residual_edges: Mask,
    components: SccWorkspace,
    /// Per node of the input, whether the search of a separating set has reached it. It
    /// is all false between calls.
    is_reached: Vec<bool>,
}

/// The two ends of an edge whose flow sits at a bound, named for the residual path that
/// would let the flow leave it: the edge's own residual arc runs from `to` to `from`, so
/// a path from `from` to `to` closes a cycle that moves the flow off the bound.
#[derive(Debug, Clone, Copy)]
struct Detour {
    from: NodeId,
    to: NodeId,
}

impl CirculationWorkspace {
    /// Builds the repair's network for `instance` and sizes every buffer. The flow starts
    /// at the lower bounds, so the first [`solve`](Self::solve) is a solve from scratch.
    ///
    /// Returns [`CirculationError::TooLarge`] if the network's 2m + 2n edges do not fit a
    /// [`Digraph`].
    pub fn new(instance: Instance) -> Result<Self, CirculationError> {
        let node_count = instance.graph.node_count();
        let edge_count = instance.graph.edge_count();
        if 2 * (edge_count as usize + node_count as usize) > MAX_EDGES {
            return Err(CirculationError::TooLarge);
        }
        let network = repair_network(&instance.graph);
        let mut input_nodes = Mask::showing_all(node_count + 2);
        input_nodes.hide(node_count as usize);
        input_nodes.hide(node_count as usize + 1);
        Ok(Self {
            flows: instance.lower_bounds.clone(),
            imbalances: vec![0; node_count as usize],
            capacities: vec![0; network.edge_count() as usize],
            flow_workspace: FlowWorkspace::new(),
            status: None,
            barrier: Vec::with_capacity(node_count as usize),
            input_nodes,
            residual_edges: Mask::showing_all(network.edge_count()),
            components: SccWorkspace::new(),
            is_reached: vec![false; node_count as usize],
            network,
            instance,
        })
    }

    /// Replaces the upper bounds with `upper_bounds`, one per edge, and repairs the flow
    /// for them. The supplies and the lower bounds stay those of the instance.
    ///
    /// Bounds that [`Instance::new`] would refuse alongside the supplies and the lower
    /// bounds are refused with its error, `BoundCount`, `InvalidBounds` or `Overflow`,
    /// and leave the workspace as it was.
    pub fn solve(&mut self, upper_bounds: &[i64]) -> Result<CirculationStatus, CirculationError> {
        self.instance.replace_upper_bounds(upper_bounds)?;
        // Lower bounds never change, so this brings every flow within its new bounds.
        for (flow, &upper) in zip(&mut self.flows, upper_bounds) {
            *flow = (*flow).min(upper);
        }
        let required = self.repair();
        let status = if self.flow_workspace.value() < required {
            self.record_barrier();
            CirculationStatus::Infeasible
        } else {
            self.barrier.clear();
            self.label_residual_components();
            CirculationStatus::Feasible
        };
        self.status = Some(status);
        Ok(status)
    }

    /// Returns the instance with the upper bounds of the last solve, against which
    /// [`flows`](Self::flows) and [`barrier`](Self::barrier) are checked.
    pub fn instance(&self) -> &Instance {
        &self.instance
    }

    /// Returns the flow per edge, indexed by [`EdgeId`]. It is within the bounds of the
    /// last solve, and meets the supplies only after a feasible one.
    pub fn flows(&self) -> &[i64] {
        &self.flows
    }

    /// Returns the nodes of the last solve's barrier in ascending order, or nothing after
    /// a feasible solve. [`Instance::check_barrier`] on [`instance`](Self::instance)
    /// confirms it.
    pub fn barrier(&self) -> &[NodeId] {
        &self.barrier
    }

    /// Returns, per node, its strongly connected component in the residual graph of the
    /// last solve's flow, numbered as [`SccWorkspace`] numbers them. Every entry is a
    /// `Some` after a feasible solve, and the slice is empty after an infeasible one.
    pub fn residual_labels(&self) -> &[Option<u32>] {
        match self.status {
            Some(CirculationStatus::Feasible) => &self.components.labels()[..self.instance.graph.node_count() as usize],
            _ => &[],
        }
    }

    /// Returns whether some feasible flow moves `edge` off the bound its flow sits at,
    /// which is when its two ends share a residual component. Returns `None` after an
    /// infeasible solve or before the first, for an edge whose bounds are equal, and for
    /// an edge whose flow lies strictly between its bounds, for which the components
    /// do not decide it.
    pub fn can_leave_bound(&self, edge: EdgeId) -> Option<bool> {
        self.detour(edge).map(|detour| self.has_residual_path(detour))
    }

    /// For an edge whose flow [cannot leave its bound](Self::can_leave_bound), fills `set`
    /// with the nodes that one end of `edge` reaches in the residual graph, in the order
    /// a breadth-first search reaches them, and returns them. That end is the tail at the
    /// upper bound and the head at the lower bound. The set holds that end and not the
    /// other, and no residual arc leaves it. Otherwise returns `None` and leaves `set` as
    /// it was.
    pub fn separating_set<'b>(&mut self, edge: EdgeId, set: &'b mut Vec<NodeId>) -> Option<&'b [NodeId]> {
        let detour = self.detour(edge).filter(|&detour| !self.has_residual_path(detour))?;
        set.clear();
        self.collect_residual_reach(detour.from, set);
        Some(set)
    }

    /// Returns how many paths the last solve's maximum flow augmented along.
    pub fn augmentations(&self) -> u64 {
        self.flow_workspace.augmentations()
    }

    /// Returns how many arcs the last solve's maximum flow examined in its searches. The
    /// fixed O(n + m) work around it, of clamping, setting capacities, the closest cuts
    /// and the components, is not counted.
    pub fn scanned_arcs(&self) -> u64 {
        self.flow_workspace.scanned_arcs()
    }

    /// Sends flow from the nodes with a surplus to those with a deficit along residual
    /// arcs, by one maximum flow, adds it to `flows`, and returns the total surplus, which
    /// the maximum flow reaches exactly when the flows now meet every supply.
    fn repair(&mut self) -> i64 {
        let required = match self.fill_capacities() {
            Some(required) if repair_instance(&self.network, &self.capacities).is_ok() => required,
            // The range rule of the instance bounds a solve from scratch, not the
            // capacities of a repair: flows on edges with no upper bound can grow from
            // one repair to the next, and a clamp leaves imbalances measured against
            // earlier bounds. Restarting from the lower bounds solves from scratch, whose
            // capacities total at most T.
            _ => {
                self.flows.copy_from_slice(&self.instance.lower_bounds);
                self.fill_capacities()
                    .expect("the balances at the lower bounds are within the instance's range")
            }
        };
        let instance = repair_instance(&self.network, &self.capacities)
            .expect("the capacities passed the range check, or are those of a solve from scratch");
        let status = self.flow_workspace.maximum_flow(&instance);
        assert_eq!(
            status,
            FlowStatus::Optimal,
            "every arc at a terminal of the repair's network is finite"
        );
        let edge_count = self.flows.len();
        let (forward, backward) = self.flow_workspace.flows().split_at(edge_count);
        for (flow, (&added, &cancelled)) in zip(&mut self.flows, zip(forward, backward)) {
            *flow += added - cancelled;
        }
        required
    }

    /// Sets the capacities of the repair for the current flows and bounds: each edge's
    /// room up to its upper bound, its room down to its lower bound on the reversed copy,
    /// and each node's surplus or deficit on its arc at a terminal. Returns the total
    /// surplus, or `None` if a node's balance leaves the range of `i64`.
    fn fill_capacities(&mut self) -> Option<i64> {
        let instance = &self.instance;
        self.imbalances.copy_from_slice(&instance.supplies);
        for (&[tail, head], &flow) in zip(instance.graph.edges(), &self.flows) {
            let sender = &mut self.imbalances[tail.index()];
            *sender = sender.checked_sub(flow)?;
            let receiver = &mut self.imbalances[head.index()];
            *receiver = receiver.checked_add(flow)?;
        }

        let edge_count = self.flows.len();
        let (forward, rest) = self.capacities.split_at_mut(edge_count);
        let (backward, terminal_arcs) = rest.split_at_mut(edge_count);
        let bounds = zip(&instance.lower_bounds, &instance.upper_bounds);
        for ((forward, backward), (&flow, (&lower, &upper))) in zip(zip(forward, backward), zip(&self.flows, bounds)) {
            *forward = if upper.is_infinite() { upper } else { upper - flow };
            *backward = flow - lower;
        }

        let (from_source, to_sink) = terminal_arcs.split_at_mut(self.imbalances.len());
        let mut required = 0_i64;
        for (&imbalance, (from_source, to_sink)) in zip(&self.imbalances, zip(from_source, to_sink)) {
            *from_source = imbalance.max(0);
            *to_sink = imbalance.checked_neg()?.max(0);
            required = required.checked_add(*from_source)?;
        }
        Some(required)
    }

    /// Puts the nodes outside the minimum cut closest to the super source into the
    /// barrier.
    fn record_barrier(&mut self) {
        let node_count = self.instance.graph.node_count() as usize;
        let closest_to_source = &self.flow_workspace.closest_to_source()[..node_count];
        self.barrier.clear();
        let outside_cut = |index: &usize| !closest_to_source[*index];
        let barrier = (0..node_count)
            .filter(outside_cut)
            .map(|index| NodeId::new(index as u32));
        self.barrier.extend(barrier);
    }

    /// Shows each edge of the network that has residual capacity under the flows, and
    /// labels the components of what that shows of the input's nodes.
    fn label_residual_components(&mut self) {
        let edge_count = self.flows.len();
        let bounds = zip(&self.instance.lower_bounds, &self.instance.upper_bounds);
        for (index, (&flow, (&lower, &upper))) in zip(&self.flows, bounds).enumerate() {
            show_if(&mut self.residual_edges, index, flow < upper);
            show_if(&mut self.residual_edges, edge_count + index, flow > lower);
        }
        let view = View {
            nodes: Some(&self.input_nodes),
            edges: Some(&self.residual_edges),
        };
        self.components
            .solve_in(&self.network, view)
            .expect("the masks have one flag per node and per edge of the network");
    }

    /// Returns the ends of `edge` as a [`Detour`], after a feasible solve, if its bounds
    /// differ and its flow sits at one of them.
    fn detour(&self, edge: EdgeId) -> Option<Detour> {
        let [tail, head] = self.instance.graph.ends(edge);
        if self.status != Some(CirculationStatus::Feasible) {
            return None;
        }
        let index = edge.index();
        let (lower, upper) = (self.instance.lower_bounds[index], self.instance.upper_bounds[index]);
        let flow = self.flows[index];
        if lower == upper {
            None
        } else if flow == upper {
            Some(Detour { from: tail, to: head })
        } else if flow == lower {
            Some(Detour { from: head, to: tail })
        } else {
            None
        }
    }

    /// Returns whether the residual graph has a path along `detour`, which is when its
    /// ends share a component, as one residual arc already runs back.
    fn has_residual_path(&self, detour: Detour) -> bool {
        let labels = self.components.labels();
        labels[detour.from.index()] == labels[detour.to.index()]
    }

    /// Appends to `reached`, which is empty, the nodes that `start` reaches along
    /// residual arcs, by a breadth-first search that uses `reached` as its queue.
    fn collect_residual_reach(&mut self, start: NodeId, reached: &mut Vec<NodeId>) {
        let view = View {
            nodes: Some(&self.input_nodes),
            edges: Some(&self.residual_edges),
        };
        self.is_reached[start.index()] = true;
        reached.push(start);
        let mut next = 0;
        while let Some(&node) = reached.get(next) {
            next += 1;
            for (&arc, &head) in zip(self.network.out_arcs(node), self.network.out_neighbours(node)) {
                if !view.shows_edge(arc.edge(), [node, head]) || self.is_reached[head.index()] {
                    continue;
                }
                self.is_reached[head.index()] = true;
                reached.push(head);
            }
        }
        for node in reached.iter() {
            self.is_reached[node.index()] = false;
        }
    }
}

/// Builds the network that [`CirculationWorkspace`] repairs flows on, as its `network`
/// field describes.
fn repair_network(graph: &Digraph) -> Digraph {
    let node_count = graph.node_count();
    let source = NodeId::new(node_count);
    let sink = NodeId::new(node_count + 1);
    let nodes = (0..node_count).map(NodeId::new);
    let forward = graph.edges().iter().copied();
    let backward = graph.edges().iter().map(|&[tail, head]| [head, tail]);
    let from_source = nodes.clone().map(|node| [source, node]);
    let to_sink = nodes.map(|node| [node, sink]);
    let ends = forward.chain(backward).chain(from_source).chain(to_sink).collect();
    Digraph::from_ends(node_count + 2, ends)
}

/// Returns the maximum flow problem of a repair on `network` with `capacities`, from the
/// super source to the super sink.
fn repair_instance<'a>(network: &'a Digraph, capacities: &'a [i64]) -> Result<flow::Instance<'a, i64>, FlowError> {
    let node_count = network.node_count();
    flow::Instance::directed(
        network,
        capacities,
        NodeId::new(node_count - 2),
        NodeId::new(node_count - 1),
    )
}

fn show_if(mask: &mut Mask, index: usize, is_shown: bool) {
    if is_shown {
        mask.show(index);
    } else {
        mask.hide(index);
    }
}
