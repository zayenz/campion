use std::iter::zip;

use campion_core::Cost;

use super::{CutOutcome, GlobalCut, Network};
use crate::flow::buckets::Buckets;
use crate::flow::{self, RELABEL_WORK, Selection, global_relabelling_threshold, is_infinite_arc};
use crate::{ArcId, EdgeId, NodeId};

/// Finds a global minimum cut of `network` by Hao and Orlin's algorithm, as the
/// [module documentation](super#hao-orlin) describes.
///
/// ```
/// use campion_core::{Solution, SolutionChecker};
/// use campion_graph::Digraph;
/// use campion_graph::cut::{CutOutcome, Network, hao_orlin};
///
/// // Strong arcs from node 0 round a cycle, and weak arcs back into node 0.
/// let graph = Digraph::from_edges(3, &[0, 1, 2, 1], &[1, 2, 0, 0])?;
/// let capacities = [5_i64, 5, 1, 3];
/// let network = Network::directed(&graph, &capacities)?;
///
/// let CutOutcome::Optimal(found) = hao_orlin(&network) else {
///     panic!("every capacity is finite");
/// };
/// // Only the arc from node 2 to node 0 enters nodes 0 and 1.
/// assert_eq!(found.value, 1);
/// assert_eq!(found.side, [true, true, false]);
///
/// let claimed = Solution::new(found.side, found.value).unwrap();
/// assert_eq!(network.check(&claimed), Ok(()));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn hao_orlin<C: Cost + Copy>(network: &Network<'_, C>) -> CutOutcome<C> {
    let side = match reach_along_infinite_arcs(network) {
        InfiniteReach::Everywhere { edges } => return CutOutcome::Infeasible { edges },
        InfiniteReach::Closed { side } => side,
    };
    let mut lightest = Lightest {
        value: crossing_total(network, &side),
        side,
    };
    Run::new(network, Orientation::Out).record_lighter_cuts(&mut lightest);
    if network.is_directed() {
        Run::new(network, Orientation::In).record_lighter_cuts(&mut lightest);
    }
    let value = crossing_total(network, &lightest.side);
    CutOutcome::Optimal(GlobalCut {
        side: lightest.side,
        value,
    })
}

/// What a search along infinite arcs from and into node 0 found.
enum InfiniteReach {
    /// Along these edges, in ascending id order, every node reaches every other.
    Everywhere { edges: Vec<EdgeId> },
    /// No infinite arc enters the side of `true`, so it gives a cut.
    Closed { side: Vec<bool> },
}

/// Searches along infinite arcs forward from node 0, and then backward into it. A node
/// that the forward search misses gives the side it does not reach, and one that the
/// backward search misses gives the side it does reach. If neither misses a node, the
/// two trees of the searches connect every node to every other.
fn reach_along_infinite_arcs<C: Cost + Copy>(network: &Network<'_, C>) -> InfiniteReach {
    let forward = InfiniteSearch::from_first_node(network, ArcDirection::Forward);
    if forward.reached.contains(&false) {
        let side = forward.reached.iter().map(|&reached| !reached).collect();
        return InfiniteReach::Closed { side };
    }
    let backward = InfiniteSearch::from_first_node(network, ArcDirection::Backward);
    if backward.reached.contains(&false) {
        return InfiniteReach::Closed { side: backward.reached };
    }
    let mut edges = forward.tree;
    edges.extend(backward.tree);
    edges.sort_unstable();
    edges.dedup();
    InfiniteReach::Everywhere { edges }
}

/// Which way a search follows an arc.
#[derive(Clone, Copy)]
enum ArcDirection {
    Forward,
    Backward,
}

/// The nodes that a breadth-first search along infinite arcs reached, and the edges by
/// which it reached them.
struct InfiniteSearch {
    reached: Vec<bool>,
    tree: Vec<EdgeId>,
}

impl InfiniteSearch {
    /// Searches from node 0 along infinite arcs followed in `direction`.
    fn from_first_node<C: Cost + Copy>(network: &Network<'_, C>, direction: ArcDirection) -> Self {
        let graph = network.graph();
        let mut reached = vec![false; network.node_count() as usize];
        let mut tree = Vec::new();
        let mut queue = vec![NodeId::new(0)];
        reached[0] = true;
        let mut next = 0;
        while let Some(&node) = queue.get(next) {
            next += 1;
            for &arc in graph.arcs(node) {
                let head = graph.head(arc);
                let followed = match direction {
                    ArcDirection::Forward => arc,
                    ArcDirection::Backward => arc.rev(),
                };
                if !reached[head.index()] && is_infinite_arc(graph, network.capacities(), followed) {
                    reached[head.index()] = true;
                    tree.push(arc.edge());
                    queue.push(head);
                }
            }
        }
        Self { reached, tree }
    }
}

/// Returns the total capacity of the edges that enter the side of `true`, in ascending
/// id order. No infinite edge crosses the sides this module finds.
fn crossing_total<C: Cost + Copy>(network: &Network<'_, C>, side: &[bool]) -> C {
    let is_directed = network.is_directed();
    let crosses = |&[tail, head]: &[NodeId; 2]| {
        let (is_tail_inside, is_head_inside) = (side[tail.index()], side[head.index()]);
        let enters = is_head_inside && !is_tail_inside;
        let leaves = is_tail_inside && !is_head_inside;
        enters || (leaves && !is_directed)
    };
    let total = zip(network.edges(), network.capacities())
        .filter(|&(ends, _)| crosses(ends))
        .fold(C::ZERO, |total, (_, &capacity)| total.plus(capacity));
    debug_assert!(!total.is_infinite(), "no infinite edge crosses a cut of the search");
    total
}

/// The lightest cut found so far, with its value under the capacities of the search.
struct Lightest<C> {
    value: C,
    side: Vec<bool>,
}

/// Which cuts a run finds.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Orientation {
    /// The cuts whose side of `false` holds node 0.
    Out,
    /// The cuts whose side of `true` holds node 0, found on the reversed arcs of a
    /// digraph.
    In,
}

/// Where a node is during a run.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Place {
    /// In the source set S, for the rest of the run.
    Source,
    /// In a layer of dormant nodes.
    Dormant,
    /// Awake: in W, which holds the sink.
    Awake,
}

/// One run of Hao and Orlin's algorithm from node 0, with node 0 as the first source
/// set, under the capacities of the search.
///
/// The labels of the awake nodes are valid: an open arc between two awake nodes climbs at
/// most one label. They run without a gap from the sink's label, the lowest, so every
/// awake label is less than the sink's plus the number of awake nodes, and that sum never
/// passes the node count less one. A layer keeps the labels it had when it was set aside,
/// so it keeps that bound when it wakes.
///
/// A node is active, and waits in the buckets for a discharge, when it is awake, holds
/// excess and is not the sink. The buckets can also hold a node that became the sink
/// while active, and later joined the source set. A discharge skips such a node, and
/// nothing activates it again.
struct Run<'a, C> {
    graph: flow::Network<'a>,
    orientation: Orientation,
    /// Per arc, what may still flow along it, with each infinite capacity as 2T.
    residuals: Vec<C>,
    /// Per node, its inflow less its outflow.
    excesses: Vec<C>,
    /// Per node, its label. Labels never decrease during a run.
    labels: Vec<u32>,
    places: Vec<Place>,
    /// Per node, the position in its arcs of the next arc to try.
    current_arcs: Vec<u32>,
    /// The lists of the awake nodes by label, and the active nodes.
    buckets: Buckets,
    sink: NodeId,
    /// The dormant nodes, layer after layer, the latest last.
    dormant: Vec<NodeId>,
    /// Per layer, where its nodes start in `dormant`.
    layer_starts: Vec<usize>,
    /// The awake nodes, gathered for a global relabelling.
    awake: Vec<NodeId>,
    /// The nodes in the order a global relabelling reaches them.
    queue: Vec<NodeId>,
    /// Per node, whether the current global relabelling has reached it.
    is_reached: Vec<bool>,
    /// The relabelling work since the last global relabelling.
    work: usize,
    /// The work that triggers a global relabelling.
    threshold: usize,
}

impl<'a, C: Cost + Copy> Run<'a, C> {
    /// Sets up a run of `orientation`. Each infinite capacity counts as 2T, where T is
    /// [the total of the finite ones](super#range), and on reversed arcs each edge's
    /// capacity lies on its backward arc.
    fn new(network: &Network<'a, C>, orientation: Orientation) -> Self {
        let graph = network.graph();
        let node_count = network.node_count() as usize;
        let total = flow::finite_total(graph, network.capacities());
        let stand_in = total.plus(total);
        let is_directed = network.is_directed();
        let residuals = network
            .capacities()
            .iter()
            .flat_map(|&capacity| {
                let capacity = if capacity.is_infinite() { stand_in } else { capacity };
                match (is_directed, orientation) {
                    (false, _) => [capacity, capacity],
                    (true, Orientation::Out) => [capacity, C::ZERO],
                    (true, Orientation::In) => [C::ZERO, capacity],
                }
            })
            .collect();
        let mut buckets = Buckets::default();
        buckets.clear(node_count, Selection::HighestLabel);
        Self {
            graph,
            orientation,
            residuals,
            excesses: vec![C::ZERO; node_count],
            labels: vec![0; node_count],
            places: vec![Place::Awake; node_count],
            current_arcs: vec![0; node_count],
            buckets,
            sink: NodeId::new(1),
            dormant: Vec::with_capacity(node_count),
            layer_starts: Vec::new(),
            awake: Vec::with_capacity(node_count),
            queue: Vec::with_capacity(node_count),
            is_reached: vec![false; node_count],
            work: 0,
            threshold: global_relabelling_threshold(graph),
        }
    }

    /// Runs a phase for each sink, and replaces `lightest` by each cut that is strictly
    /// lighter.
    fn record_lighter_cuts(mut self, lightest: &mut Lightest<C>) {
        let first = NodeId::new(0);
        self.places[first.index()] = Place::Source;
        self.relabel_globally();
        self.saturate_from(first);
        loop {
            self.discharge_active_nodes();
            let value = self.excesses[self.sink.index()];
            if value < lightest.value {
                *lightest = Lightest {
                    value,
                    side: self.side(),
                };
            }
            if !self.advance_sink() {
                return;
            }
        }
    }

    /// Discharges active nodes, the highest label first, until none is left. This ends
    /// the phase with every excess of an awake node at the sink.
    fn discharge_active_nodes(&mut self) {
        while let Some(node) = self.buckets.pop_active(&self.labels) {
            if node == self.sink || self.places[node.index()] != Place::Awake {
                continue;
            }
            while !self.push_downhill(node) && self.relabel(node) {}
            if self.work > self.threshold {
                self.relabel_globally();
            }
        }
    }

    /// Returns the side of the phase's cut: the awake nodes, which the cut's arcs enter,
    /// or on reversed arcs the other nodes.
    fn side(&self) -> Vec<bool> {
        let is_reversed = self.orientation == Orientation::In;
        self.places
            .iter()
            .map(|&place| (place == Place::Awake) != is_reversed)
            .collect()
    }

    /// Moves the sink into the source set and picks the next sink: the first awake node
    /// of the least label, or after waking the latest layer, its first node of the least
    /// label. Returns `false` if every node is then in the source set, which ends the run.
    fn advance_sink(&mut self) -> bool {
        let old = self.sink;
        let label = self.labels[old.index()];
        let top = self.labels.len() as u32;
        self.buckets.remove(old, label);
        self.places[old.index()] = Place::Source;
        match (label..top).find_map(|label| self.buckets.first(label)) {
            Some(next) => self.sink = next,
            None if self.layer_starts.is_empty() => return false,
            None => self.wake_latest_layer(),
        }
        self.saturate_from(old);
        true
    }

    /// Makes the latest layer the awake nodes, picks its first node of the least label as
    /// the sink, and relabels from there. The awake nodes ran out, so every list of the
    /// buckets is empty.
    fn wake_latest_layer(&mut self) {
        let start = self.layer_starts.pop().expect("a layer is left to wake");
        self.awake.clear();
        self.awake.extend(self.dormant.drain(start..));
        for &node in &self.awake {
            self.places[node.index()] = Place::Awake;
        }
        let labels = &self.labels;
        self.sink = *self
            .awake
            .iter()
            .min_by_key(|node| (labels[node.index()], node.index()))
            .expect("a layer holds a node");
        self.relabel_awake_nodes();
    }

    /// Saturates every open arc from `node`, which joins the source set, to a node outside
    /// it. Nothing flows back into the source set, so these arcs stay saturated. A node
    /// that gains its first excess becomes active if it is awake and not the sink.
    fn saturate_from(&mut self, node: NodeId) {
        let graph = self.graph;
        for &arc in graph.arcs(node) {
            let head = graph.head(arc);
            let residual = self.residuals[arc.index()];
            if self.places[head.index()] == Place::Source || residual <= C::ZERO {
                continue;
            }
            let is_idle = self.excesses[head.index()] <= C::ZERO;
            self.push(arc, [node, head], residual);
            if is_idle && self.places[head.index()] == Place::Awake && head != self.sink {
                self.buckets.activate(head, self.labels[head.index()]);
            }
        }
    }

    /// Pushes `node`'s excess along open arcs to awake nodes one label lower, from its
    /// current arc on, and returns whether that emptied it. A node that gains its first
    /// excess becomes active, unless it is the sink.
    fn push_downhill(&mut self, node: NodeId) -> bool {
        let graph = self.graph;
        let arcs = graph.arcs(node);
        let label = self.labels[node.index()];
        while let Some(&arc) = arcs.get(self.current_arcs[node.index()] as usize) {
            let head = graph.head(arc);
            let residual = self.residuals[arc.index()];
            let is_admissible = residual > C::ZERO
                && self.places[head.index()] == Place::Awake
                && self.labels[head.index()] + 1 == label;
            if is_admissible {
                let excess = self.excesses[node.index()];
                let is_idle = self.excesses[head.index()] <= C::ZERO;
                self.push(arc, [node, head], if residual < excess { residual } else { excess });
                if is_idle && head != self.sink {
                    self.buckets.activate(head, self.labels[head.index()]);
                }
                if self.excesses[node.index()] <= C::ZERO {
                    return true;
                }
            }
            self.current_arcs[node.index()] += 1;
        }
        false
    }

    /// Raises `node`'s label to one more than the lowest label of an awake node it has an
    /// open arc to, and returns whether it stays awake. If no other awake node had its
    /// label, the gap rule sets aside every awake node above that label, and `node`, as a
    /// new layer instead. If it has no such arc, it goes dormant alone.
    fn relabel(&mut self, node: NodeId) -> bool {
        let graph = self.graph;
        let old = self.labels[node.index()];
        self.buckets.remove(node, old);
        if self.buckets.is_empty(old) {
            self.layer_starts.push(self.dormant.len());
            let (places, dormant) = (&mut self.places, &mut self.dormant);
            self.buckets.lift_above(old, |lifted| {
                places[lifted.index()] = Place::Dormant;
                dormant.push(lifted);
            });
            self.set_aside(node);
            return false;
        }
        let arcs = graph.arcs(node);
        let lowest = arcs
            .iter()
            .filter(|&&arc| {
                let head = graph.head(arc);
                self.residuals[arc.index()] > C::ZERO && self.places[head.index()] == Place::Awake && head != node
            })
            .map(|&arc| self.labels[graph.head(arc).index()])
            .min();
        self.work += RELABEL_WORK + arcs.len();
        self.current_arcs[node.index()] = 0;
        let Some(lowest) = lowest else {
            self.layer_starts.push(self.dormant.len());
            self.set_aside(node);
            return false;
        };
        self.labels[node.index()] = lowest + 1;
        self.buckets.insert(node, lowest + 1);
        true
    }

    /// Puts `node` in the latest layer.
    fn set_aside(&mut self, node: NodeId) {
        self.places[node.index()] = Place::Dormant;
        self.dormant.push(node);
    }

    /// Gathers the awake nodes and relabels them from the sink, at hi_pr's frequency.
    fn relabel_globally(&mut self) {
        self.buckets.clear(self.labels.len(), Selection::HighestLabel);
        self.awake.clear();
        let places = &self.places;
        self.awake.extend(
            (0..places.len() as u32)
                .map(NodeId::new)
                .filter(|node| places[node.index()] == Place::Awake),
        );
        self.relabel_awake_nodes();
    }

    /// Labels each node of `awake` with the sink's label plus its distance to the sink
    /// along open arcs through awake nodes, sets those it does not reach aside as a new
    /// layer, and lists the others in the buckets, which must hold none of them. By the
    /// validity of the labels, no label decreases.
    fn relabel_awake_nodes(&mut self) {
        let graph = self.graph;
        self.work = 0;
        self.queue.clear();
        self.queue.push(self.sink);
        self.is_reached[self.sink.index()] = true;
        let mut next = 0;
        while let Some(&node) = self.queue.get(next) {
            next += 1;
            let label = self.labels[node.index()] + 1;
            for &arc in graph.arcs(node) {
                let tail = graph.head(arc);
                let is_new = self.places[tail.index()] == Place::Awake && !self.is_reached[tail.index()];
                if is_new && self.residuals[arc.rev().index()] > C::ZERO {
                    debug_assert!(self.labels[tail.index()] <= label, "labels never decrease");
                    self.is_reached[tail.index()] = true;
                    self.labels[tail.index()] = label;
                    self.queue.push(tail);
                }
            }
        }

        if self.awake.len() > self.queue.len() {
            self.layer_starts.push(self.dormant.len());
            for index in 0..self.awake.len() {
                let node = self.awake[index];
                if !self.is_reached[node.index()] {
                    self.set_aside(node);
                }
            }
        }
        for &node in &self.queue {
            self.is_reached[node.index()] = false;
            self.current_arcs[node.index()] = 0;
            let label = self.labels[node.index()];
            self.buckets.insert(node, label);
            if node != self.sink && self.excesses[node.index()] > C::ZERO {
                self.buckets.activate(node, label);
            }
        }
    }

    /// Moves `amount` along `arc`, from the excess of the first of `ends`, its tail, to
    /// that of the second, its head.
    fn push(&mut self, arc: ArcId, [tail, head]: [NodeId; 2], amount: C) {
        self.residuals[arc.index()] = self.residuals[arc.index()].minus(amount);
        self.residuals[arc.rev().index()] = self.residuals[arc.rev().index()].plus(amount);
        self.excesses[tail.index()] = self.excesses[tail.index()].minus(amount);
        self.excesses[head.index()] = self.excesses[head.index()].plus(amount);
    }
}
