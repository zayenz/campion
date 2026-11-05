//! The primal-dual core of the weighted blossom, which sees the graph, its doubled
//! weights and nothing else of the input.
//!
//! This is a port of `mwmatching.py` by Joris van Rantwijk, in its version of 2013-04-07.
//! The [module documentation](super::super#attribution) gives the attribution in full.
//! Its stages, labels and delta rules are kept line for line, since they are the
//! proven part, and "even" and "odd" here are its S and T. Three things differ:
//!
//! - An endpoint of the reference is an arc here, whose head is the endpoint's node.
//! - A blossom's children are a linked cycle, and least-slack lists are linked per arc,
//!   so that no solve allocates. See [`BlossomTree`] and [`NeighbourList`].
//! - An explicit stack replaces each recursion, so no step recurses, however deep
//!   blossoms nest.
//!
//! Duals are stored doubled, as twice the dual of a node and the plain dual of a blossom,
//! and all node duals start equal. So the slack between two even nodes is even on `i64`,
//! and the reference's parity argument makes [`half`](HalvableCost::half) exact. Weights
//! must be in the range of [`confirm_input`](super::confirm_input), so nothing saturates.

use campion_core::HalvableCost;

use super::tree::{BlossomId, BlossomTree};
use crate::{ArcId, EdgeId, Graph, Mask, NodeId};

/// What a solve maximises.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// The weight, of a matching of any size.
    MaximumWeight,
    /// The size, and then the weight.
    MaximumCardinality,
}

/// The label of a top-level blossom. A node inside an odd blossom also has a label of
/// its own, which is `Odd` if it has been reached from an even node outside that blossom.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Unlabelled,
    Even,
    Odd,
}

/// The least-slack arcs from an even blossom to its neighbouring even blossoms.
///
/// An arc in a list has its tail in that list's blossom, and a tail has one top-level
/// blossom, so an arc is in at most one live list. So one link per arc is enough, with no
/// pool. Resetting this at the start of a stage kills every list, with their links left
/// stale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NeighbourList {
    /// Not built yet, so the arcs of the blossom's nodes stand in for it.
    Unbuilt,
    /// Built, and `first` is `None` if the blossom has no neighbours.
    Built { first: Option<ArcId> },
}

/// The change of duals that a search needs next, and what it makes possible.
#[derive(Debug, Clone, Copy)]
struct DualStep<C> {
    delta: C,
    event: Event,
}

#[derive(Debug, Clone, Copy)]
enum Event {
    /// No matching is better, so the search is over.
    Optimum,
    /// This arc, with its tail at an even node, has no slack left.
    TightArc(ArcId),
    /// This odd blossom has reached a dual of zero, so it must open.
    Spent(BlossomId),
}

/// A stretch of a blossom whose matching must flip: it must end up based at `node`.
#[derive(Debug, Clone, Copy)]
struct Detour {
    blossom: BlossomId,
    node: NodeId,
}

/// The state of a solve. Arrays hold 2n entries, indexed by [`BlossomId`], unless noted.
#[derive(Debug, Clone)]
pub(super) struct Search<C> {
    tree: BlossomTree,
    /// Per node, the arc leaving it along its matched edge.
    mates: Vec<Option<ArcId>>,
    labels: Vec<Label>,
    /// The arc through which a blossom or a reached node got its label: its tail in the
    /// labelled blossom, its head at the node that gave the label. A free root has `None`.
    label_arcs: Vec<Option<ArcId>>,
    /// Twice the dual of a node, and the dual of a non-trivial blossom.
    duals: Vec<C>,
    /// Per edge, twice its weight.
    doubled_weights: Vec<C>,
    /// Shows the edges that can be matched, which leaves out self-loops and infinite weights.
    usable_edges: Mask,
    /// Per edge, whether it is known to have no slack in this stage.
    is_allowed: Vec<bool>,
    /// The least-slack arc, always with its tail at the even end: to a different even
    /// blossom from a top-level even blossom, and to an unlabelled or unreached node from
    /// any even node.
    best_arcs: Vec<Option<ArcId>>,
    neighbour_lists: Vec<NeighbourList>,
    /// Per arc, the next arc of the list that holds it.
    next_in_list: Vec<Option<ArcId>>,
    /// Scratch of [`close_blossom`](Self::close_blossom), empty between calls.
    best_to: Vec<Option<ArcId>>,
    /// The even nodes to scan, last in first out.
    queue: Vec<NodeId>,
    /// The breadcrumbs of [`find_base`](Self::find_base).
    is_crumbed: Vec<bool>,
    trail: Vec<BlossomId>,
    /// The explicit stack of [`augment_blossom`](Self::augment_blossom).
    detours: Vec<Detour>,
    /// The explicit stack of [`expand_spent_even_blossoms`](Self::expand_spent_even_blossoms).
    spent: Vec<BlossomId>,
    stages: u64,
    blossoms: u64,
}

impl<C> Default for Search<C> {
    fn default() -> Self {
        Self {
            tree: BlossomTree::default(),
            mates: Vec::new(),
            labels: Vec::new(),
            label_arcs: Vec::new(),
            duals: Vec::new(),
            doubled_weights: Vec::new(),
            usable_edges: Mask::showing_all(0),
            is_allowed: Vec::new(),
            best_arcs: Vec::new(),
            neighbour_lists: Vec::new(),
            next_in_list: Vec::new(),
            best_to: Vec::new(),
            queue: Vec::new(),
            is_crumbed: Vec::new(),
            trail: Vec::new(),
            detours: Vec::new(),
            spent: Vec::new(),
            stages: 0,
            blossoms: 0,
        }
    }
}

impl<C: HalvableCost> Search<C> {
    /// Finds the matching of `graph` that `mode` asks for, with its duals.
    pub(super) fn run(&mut self, graph: &Graph, weights: &[C], mode: Mode) {
        self.reset(graph, weights);
        // Each stage but the last augments, and a matching has at most n / 2 edges, so
        // the last stage always runs. That stage is the one that settles the free nodes.
        for _ in 0..graph.node_count() {
            self.begin_stage(graph);
            if !self.grow_until_augmented(graph, mode) {
                break;
            }
            self.expand_spent_even_blossoms();
        }
    }

    pub(super) fn mates(&self) -> &[Option<ArcId>] {
        &self.mates
    }

    pub(super) fn into_mates(self) -> Vec<Option<ArcId>> {
        self.mates
    }

    pub(super) fn usable_edges(&self) -> &Mask {
        &self.usable_edges
    }

    pub(super) fn stages(&self) -> u64 {
        self.stages
    }

    pub(super) fn blossoms(&self) -> u64 {
        self.blossoms
    }

    /// Returns the doubled dual of each node.
    pub(super) fn doubled_nodes(&self) -> &[C] {
        &self.duals[..self.mates.len()]
    }

    /// Calls `visit` with the nodes and the dual of each blossom with a positive dual. A
    /// blossom with a dual of zero constrains nothing, so a certificate can leave it out.
    /// The last stage keeps its blossoms, so these are the ones that the duals belong to.
    pub(super) fn for_each_blossom(&self, mut visit: impl FnMut(Vec<NodeId>, C)) {
        let mut pending = Vec::new();
        for blossom in self.tree.non_trivial_ids() {
            let dual = self.duals[blossom.index()];
            if self.tree.is_live(blossom) && dual > C::ZERO {
                let mut nodes = Vec::new();
                self.tree.collect_leaves(blossom, &mut pending, &mut nodes);
                visit(nodes, dual);
            }
        }
    }

    /// Sizes every buffer for `graph`. Each stack reserves its limit, so that a warm
    /// search never grows: a node enters the queue when it turns even, once per stage,
    /// and a tight arc adds one more only when the queue is empty, while the stacks hold
    /// disjoint blossoms.
    fn reset(&mut self, graph: &Graph, weights: &[C]) {
        let nodes = graph.node_count() as usize;
        let ids = 2 * nodes;
        let edges = graph.edge_count() as usize;
        self.tree.reset(graph.node_count());
        self.stages = 0;
        self.blossoms = 0;
        let heaviest = self.read_weights(graph, weights);
        self.mates.clear();
        self.mates.resize(nodes, None);
        self.labels.clear();
        self.labels.resize(ids, Label::Unlabelled);
        self.label_arcs.clear();
        self.label_arcs.resize(ids, None);
        self.duals.clear();
        self.duals.resize(nodes, heaviest);
        self.duals.resize(ids, C::ZERO);
        self.is_allowed.clear();
        self.is_allowed.resize(edges, false);
        self.best_arcs.clear();
        self.best_arcs.resize(ids, None);
        self.neighbour_lists.clear();
        self.neighbour_lists.resize(ids, NeighbourList::Unbuilt);
        self.next_in_list.clear();
        self.next_in_list.resize(2 * edges, None);
        self.best_to.clear();
        self.best_to.resize(ids, None);
        self.queue.clear();
        self.queue.reserve(nodes + 1);
        self.is_crumbed.clear();
        self.is_crumbed.resize(ids, false);
        self.trail.clear();
        self.trail.reserve(ids);
        self.detours.clear();
        self.detours.reserve(nodes);
        self.spent.clear();
        self.spent.reserve(nodes);
    }

    /// Doubles the usable weights, hides the other edges, and returns the larger of zero
    /// and the largest usable weight.
    fn read_weights(&mut self, graph: &Graph, weights: &[C]) -> C {
        self.usable_edges.reset(graph.edge_count());
        self.doubled_weights.clear();
        let mut heaviest = C::ZERO;
        for (position, (&[first, second], &weight)) in graph.edges().iter().zip(weights).enumerate() {
            if first == second || weight.is_infinite() {
                self.usable_edges.hide(position);
                self.doubled_weights.push(C::ZERO);
                continue;
            }
            if weight > heaviest {
                heaviest = weight;
            }
            self.doubled_weights.push(weight.plus(weight));
        }
        heaviest
    }

    /// Forgets the labels and least-slack arcs of the last stage, and starts a tree at
    /// each free node. Edges that were tight may not stay so once labels go.
    fn begin_stage(&mut self, graph: &Graph) {
        self.stages += 1;
        self.labels.fill(Label::Unlabelled);
        self.best_arcs.fill(None);
        self.neighbour_lists.fill(NeighbourList::Unbuilt);
        self.is_allowed.fill(false);
        self.queue.clear();
        for node in (0..graph.node_count()).map(NodeId::new) {
            let is_unlabelled = self.labels[self.tree.top(node).index()] == Label::Unlabelled;
            if self.mates[node.index()].is_none() && is_unlabelled {
                self.label_even(node, None);
            }
        }
    }

    /// Scans and moves the duals until the matching grows, and returns whether it did.
    fn grow_until_augmented(&mut self, graph: &Graph, mode: Mode) -> bool {
        loop {
            if self.scan_queue(graph) {
                return true;
            }
            let DualStep { delta, event } = self.next_dual_step(graph, mode);
            self.apply_delta(graph, delta);
            match event {
                Event::Optimum => return false,
                Event::TightArc(arc) => {
                    self.is_allowed[arc.edge().index()] = true;
                    self.queue.push(tail(graph, arc));
                }
                Event::Spent(blossom) => self.expand_odd_blossom(graph, blossom),
            }
        }
    }

    /// Scans the queue until it is empty or the matching grows, and returns whether it
    /// did. The top-level blossom of a node can change during its scan, so each arc reads
    /// it again.
    fn scan_queue(&mut self, graph: &Graph) -> bool {
        while let Some(node) = self.queue.pop() {
            for &arc in graph.arcs(node) {
                let edge = arc.edge();
                if !self.usable_edges.shows(edge.index()) || self.tree.top(node) == self.tree.top(graph.head(arc)) {
                    continue;
                }
                if !self.is_allowed[edge.index()] {
                    let slack = self.slack(graph, edge);
                    if slack > C::ZERO {
                        self.note_least_slack(graph, arc, slack);
                        continue;
                    }
                    self.is_allowed[edge.index()] = true;
                }
                if self.follow_tight_arc(graph, arc) {
                    return true;
                }
            }
        }
        false
    }

    /// Returns twice the slack of `edge`, which must join different top-level blossoms.
    fn slack(&self, graph: &Graph, edge: EdgeId) -> C {
        let [first, second] = graph.ends(edge);
        self.duals[first.index()]
            .plus(self.duals[second.index()])
            .minus(self.doubled_weights[edge.index()])
    }

    /// Acts on `arc`, which has no slack and leaves an even node. Returns whether it
    /// completed an augmenting path.
    fn follow_tight_arc(&mut self, graph: &Graph, arc: ArcId) -> bool {
        let head = graph.head(arc);
        match self.labels[self.tree.top(head).index()] {
            Label::Unlabelled => self.label_odd(graph, head, arc.rev()),
            Label::Even => match self.find_base(graph, tail(graph, arc), head) {
                Some(base) => self.close_blossom(graph, base, arc),
                None => {
                    self.augment(graph, arc);
                    return true;
                }
            },
            // Inside an odd blossom, this notes that `head` can be reached, which
            // relabelling needs if that blossom opens.
            Label::Odd => {
                if self.labels[head.index()] == Label::Unlabelled {
                    self.labels[head.index()] = Label::Odd;
                    self.label_arcs[head.index()] = Some(arc.rev());
                }
            }
        }
        false
    }

    /// Records `arc`, which leaves an even node with this positive `slack`, if it is the
    /// least so far to a different even blossom or to an unreached node.
    fn note_least_slack(&mut self, graph: &Graph, arc: ArcId, slack: C) {
        let head = graph.head(arc);
        if self.labels[self.tree.top(head).index()] == Label::Even {
            let holder = self.tree.top(tail(graph, arc));
            self.keep_if_least(graph, holder, arc, slack);
        } else if self.labels[head.index()] == Label::Unlabelled {
            self.keep_if_least(graph, BlossomId::of(head), arc, slack);
        }
    }

    fn keep_if_least(&mut self, graph: &Graph, holder: BlossomId, arc: ArcId, slack: C) {
        let best = self.best_arcs[holder.index()];
        if best.is_none_or(|best| slack < self.slack(graph, best.edge())) {
            self.best_arcs[holder.index()] = Some(arc);
        }
    }

    /// Labels the top-level blossom of `node` odd, reached by `arc`, and its mate even.
    /// A blossom's base is the only node with a mate outside it.
    fn label_odd(&mut self, graph: &Graph, node: NodeId, arc: ArcId) {
        let blossom = self.tree.top(node);
        self.set_label(node, blossom, Label::Odd, Some(arc));
        let base = self.tree.base(blossom);
        let mate_arc = self.mates[base.index()].expect("a free base is even from the start of a stage");
        self.label_even(graph.head(mate_arc), Some(mate_arc.rev()));
    }

    /// Labels the top-level blossom of `node` even, and queues its nodes. A free root
    /// has no `arc`.
    fn label_even(&mut self, node: NodeId, arc: Option<ArcId>) {
        let blossom = self.tree.top(node);
        self.set_label(node, blossom, Label::Even, arc);
        self.tree.fill_leaves(blossom);
        self.queue.extend_from_slice(self.tree.leaves());
    }

    fn set_label(&mut self, node: NodeId, blossom: BlossomId, label: Label, arc: Option<ArcId>) {
        for index in [node.index(), blossom.index()] {
            self.labels[index] = label;
            self.label_arcs[index] = arc;
            self.best_arcs[index] = None;
        }
    }

    /// Traces back from two even nodes in turn, leaving breadcrumbs. Returns the base of
    /// the blossom their paths close, or `None` if they reach different free roots, which
    /// makes an augmenting path.
    fn find_base(&mut self, graph: &Graph, first: NodeId, second: NodeId) -> Option<NodeId> {
        let mut base = None;
        let (mut current, mut other) = (Some(first), Some(second));
        while let Some(node) = current {
            let blossom = self.tree.top(node);
            if self.is_crumbed[blossom.index()] {
                base = Some(self.tree.base(blossom));
                break;
            }
            self.is_crumbed[blossom.index()] = true;
            self.trail.push(blossom);
            current = self.even_node_before(graph, blossom);
            if other.is_some() {
                std::mem::swap(&mut current, &mut other);
            }
        }
        for blossom in self.trail.drain(..) {
            self.is_crumbed[blossom.index()] = false;
        }
        base
    }

    /// Returns the even node two steps nearer the root than the even `blossom`, or `None`
    /// if `blossom` holds the root.
    fn even_node_before(&self, graph: &Graph, blossom: BlossomId) -> Option<NodeId> {
        let to_odd = self.label_arcs[blossom.index()]?;
        let odd = self.tree.top(graph.head(to_odd));
        let to_even = self.label_arcs[odd.index()].expect("an odd blossom has a label arc");
        Some(graph.head(to_even))
    }

    /// Closes a new even blossom with base node `base` round the cycle that `bridge`, an
    /// arc between two even nodes, makes in the tree. Its odd children turn even, and its
    /// dual starts at zero.
    fn close_blossom(&mut self, graph: &Graph, base: NodeId, bridge: ArcId) {
        self.blossoms += 1;
        let base_child = self.tree.top(base);
        let blossom = self.tree.create(base_child, base);
        self.link_children(graph, blossom, base_child, bridge);

        self.labels[blossom.index()] = Label::Even;
        self.label_arcs[blossom.index()] = self.label_arcs[base_child.index()];
        self.duals[blossom.index()] = C::ZERO;
        self.tree.fill_leaves(blossom);
        for position in 0..self.tree.leaves().len() {
            let leaf = self.tree.leaves()[position];
            if self.labels[self.tree.top(leaf).index()] == Label::Odd {
                self.queue.push(leaf);
            }
        }
        self.tree.claim_leaves(blossom);
        self.gather_neighbours(graph, blossom);
    }

    /// Links the children of the new `blossom` in a cycle, from the base along the side of
    /// the tail of `bridge`, across it, and back along the side of its head.
    fn link_children(&mut self, graph: &Graph, blossom: BlossomId, base_child: BlossomId, bridge: ArcId) {
        let mut near = self.tree.top(tail(graph, bridge));
        let mut far = self.tree.top(graph.head(bridge));
        self.tree.link_siblings(blossom, near, far, bridge);
        while near != base_child {
            let towards_base = self.label_arcs[near.index()].expect("only the base can be a root");
            let before = self.tree.top(graph.head(towards_base));
            self.tree.link_siblings(blossom, before, near, towards_base.rev());
            near = before;
        }
        while far != base_child {
            let towards_base = self.label_arcs[far.index()].expect("only the base can be a root");
            let after = self.tree.top(graph.head(towards_base));
            self.tree.link_siblings(blossom, far, after, towards_base);
            far = after;
        }
    }

    /// Builds the neighbour list and the best arc of the new `blossom` from those of its
    /// children, keeping the least-slack arc into each other top-level even blossom. Every
    /// old list is read before the new one is built, because they share `next_in_list`.
    fn gather_neighbours(&mut self, graph: &Graph, blossom: BlossomId) {
        let first = self.tree.first_child(blossom);
        let mut child = first;
        loop {
            self.read_neighbours(graph, blossom, child);
            self.neighbour_lists[child.index()] = NeighbourList::Unbuilt;
            self.best_arcs[child.index()] = None;
            child = self.tree.next_sibling(child);
            if child == first {
                break;
            }
        }

        let mut list = None;
        let mut best: Option<ArcId> = None;
        for position in 0..self.best_to.len() {
            let Some(arc) = self.best_to[position].take() else {
                continue;
            };
            self.next_in_list[arc.index()] = list;
            list = Some(arc);
            if best.is_none_or(|best| self.slack(graph, arc.edge()) < self.slack(graph, best.edge())) {
                best = Some(arc);
            }
        }
        self.neighbour_lists[blossom.index()] = NeighbourList::Built { first: list };
        self.best_arcs[blossom.index()] = best;
    }

    fn read_neighbours(&mut self, graph: &Graph, blossom: BlossomId, child: BlossomId) {
        match self.neighbour_lists[child.index()] {
            NeighbourList::Built { first } => {
                let mut next = first;
                while let Some(arc) = next {
                    self.consider_neighbour(graph, blossom, arc);
                    next = self.next_in_list[arc.index()];
                }
            }
            NeighbourList::Unbuilt => {
                self.tree.fill_leaves(child);
                for position in 0..self.tree.leaves().len() {
                    for &arc in graph.arcs(self.tree.leaves()[position]) {
                        if self.usable_edges.shows(arc.edge().index()) {
                            self.consider_neighbour(graph, blossom, arc);
                        }
                    }
                }
            }
        }
    }

    /// Keeps `arc`, which leaves `blossom`, if it is the least so far into its head's
    /// top-level blossom, and that blossom is a different even one.
    fn consider_neighbour(&mut self, graph: &Graph, blossom: BlossomId, arc: ArcId) {
        let neighbour = self.tree.top(graph.head(arc));
        if neighbour == blossom || self.labels[neighbour.index()] != Label::Even {
            return;
        }
        let best = self.best_to[neighbour.index()];
        if best.is_none_or(|best| self.slack(graph, arc.edge()) < self.slack(graph, best.edge())) {
            self.best_to[neighbour.index()] = Some(arc);
        }
    }

    /// Returns the smallest change of duals that lets the search go on. On equal deltas
    /// the first candidate in the order of the reference wins.
    fn next_dual_step(&self, graph: &Graph, mode: Mode) -> DualStep<C> {
        let lowest = self.lowest_node_dual();
        let mut step = match mode {
            Mode::MaximumWeight => Some(DualStep {
                delta: lowest,
                event: Event::Optimum,
            }),
            Mode::MaximumCardinality => None,
        };
        let mut offer = |delta: C, event: Event| {
            if step.is_none_or(|best: DualStep<C>| delta < best.delta) {
                step = Some(DualStep { delta, event });
            }
        };

        for node in (0..graph.node_count()).map(NodeId::new) {
            if self.labels[self.tree.top(node).index()] == Label::Unlabelled
                && let Some(arc) = self.best_arcs[node.index()]
            {
                offer(self.slack(graph, arc.edge()), Event::TightArc(arc));
            }
        }
        for id in 0..self.labels.len() {
            let blossom = BlossomId::new(id as u32);
            if self.tree.is_top_level(blossom)
                && self.labels[id] == Label::Even
                && let Some(arc) = self.best_arcs[id]
            {
                offer(self.slack(graph, arc.edge()).half(), Event::TightArc(arc));
            }
        }
        for blossom in self.tree.non_trivial_ids() {
            if self.tree.is_live(blossom)
                && self.tree.is_top_level(blossom)
                && self.labels[blossom.index()] == Label::Odd
            {
                offer(self.duals[blossom.index()], Event::Spent(blossom));
            }
        }

        // With no step left, only maximum cardinality gets here. Taking positive free
        // duals down to zero is what makes its free nodes pass the checker.
        step.unwrap_or(DualStep {
            delta: if lowest > C::ZERO { lowest } else { C::ZERO },
            event: Event::Optimum,
        })
    }

    fn lowest_node_dual(&self) -> C {
        let doubled_nodes = self.doubled_nodes();
        let lower = |lowest: C, &dual: &C| if dual < lowest { dual } else { lowest };
        doubled_nodes.iter().fold(doubled_nodes[0], lower)
    }

    /// Moves the duals by `delta`. A rounded `f64` slack can make `delta` negative, and
    /// clamping it keeps blossom duals from going below zero. A tight arc is allowed
    /// whatever its slack says, so the search still moves on.
    fn apply_delta(&mut self, graph: &Graph, delta: C) {
        let delta = if delta < C::ZERO { C::ZERO } else { delta };
        for node in (0..graph.node_count()).map(NodeId::new) {
            let dual = &mut self.duals[node.index()];
            match self.labels[self.tree.top(node).index()] {
                Label::Even => *dual = dual.minus(delta),
                Label::Odd => *dual = dual.plus(delta),
                Label::Unlabelled => {}
            }
        }
        for blossom in self.tree.non_trivial_ids() {
            if !self.tree.is_live(blossom) || !self.tree.is_top_level(blossom) {
                continue;
            }
            let dual = &mut self.duals[blossom.index()];
            match self.labels[blossom.index()] {
                Label::Even => *dual = dual.plus(delta),
                Label::Odd => *dual = dual.minus(delta),
                Label::Unlabelled => {}
            }
        }
    }

    /// Opens the top-level odd `blossom`. The children on the even path from its entry
    /// to its base take over its place in the tree, and the others lose their labels
    /// unless an even node outside has already reached them.
    fn expand_odd_blossom(&mut self, graph: &Graph, blossom: BlossomId) {
        let mut arc = self.label_arcs[blossom.index()].expect("an odd blossom has a label arc");
        self.tree.promote_children(blossom);
        let entry = self.tree.top(tail(graph, arc));
        let way = self.tree.way_to_base(blossom, entry);
        let base_child = self.tree.first_child(blossom);

        let mut child = entry;
        while child != base_child {
            let (even_child, to_even) = self.tree.step(child, way);
            let (next, to_next) = self.tree.step(even_child, way);
            self.labels[tail(graph, arc).index()] = Label::Unlabelled;
            self.labels[graph.head(to_even).index()] = Label::Unlabelled;
            self.label_odd(graph, tail(graph, arc), arc);
            self.is_allowed[to_even.edge().index()] = true;
            arc = to_next.rev();
            self.is_allowed[arc.edge().index()] = true;
            child = next;
        }

        // The base child keeps the mate it has, which is already in the tree, so it takes
        // the odd label without stepping to that mate.
        let reached = tail(graph, arc).index();
        for index in [reached, child.index()] {
            self.labels[index] = Label::Odd;
            self.label_arcs[index] = Some(arc);
        }
        self.best_arcs[child.index()] = None;

        let (mut next, _) = self.tree.step(child, way);
        while next != entry {
            let sibling = next;
            (next, _) = self.tree.step(sibling, way);
            self.relabel_if_reached(graph, sibling);
        }
        self.recycle(blossom);
    }

    /// Labels the former child `sibling` of an opened blossom odd if an even node outside
    /// reached it, as if the search had found it through the arc that reached it.
    fn relabel_if_reached(&mut self, graph: &Graph, sibling: BlossomId) {
        if self.labels[sibling.index()] == Label::Even {
            return; // It just took that label through a neighbour.
        }
        self.tree.fill_leaves(sibling);
        let is_reached = |leaf: &&NodeId| self.labels[leaf.index()] != Label::Unlabelled;
        let Some(&node) = self.tree.leaves().iter().find(is_reached) else {
            return;
        };
        let arc = self.label_arcs[node.index()].expect("a reached node has a label arc");
        let base = self.tree.base(sibling);
        let mate_arc = self.mates[base.index()].expect("the base of a child of an odd blossom is matched");
        self.labels[node.index()] = Label::Unlabelled;
        self.labels[graph.head(mate_arc).index()] = Label::Unlabelled;
        self.label_odd(graph, node, arc);
    }

    /// Opens every top-level even blossom whose dual is zero, and any such blossom this
    /// frees. No labels survive a stage, so nothing needs relabelling.
    fn expand_spent_even_blossoms(&mut self) {
        for blossom in self.tree.non_trivial_ids() {
            if self.tree.is_live(blossom)
                && self.tree.is_top_level(blossom)
                && self.labels[blossom.index()] == Label::Even
                && self.duals[blossom.index()] == C::ZERO
            {
                self.spent.push(blossom);
                while let Some(spent) = self.spent.pop() {
                    self.free_children_of_spent(spent);
                }
            }
        }
    }

    fn free_children_of_spent(&mut self, blossom: BlossomId) {
        let first = self.tree.first_child(blossom);
        let mut child = first;
        loop {
            if !self.tree.is_trivial(child) && self.duals[child.index()] == C::ZERO {
                self.spent.push(child);
            }
            self.tree.promote(child);
            child = self.tree.next_sibling(child);
            if child == first {
                break;
            }
        }
        self.recycle(blossom);
    }

    fn recycle(&mut self, blossom: BlossomId) {
        self.tree.recycle(blossom);
        self.labels[blossom.index()] = Label::Unlabelled;
        self.label_arcs[blossom.index()] = None;
        self.neighbour_lists[blossom.index()] = NeighbourList::Unbuilt;
        self.best_arcs[blossom.index()] = None;
    }

    /// Flips the augmenting path through `bridge`, an arc between two even nodes, from
    /// each of its ends back to a free root.
    fn augment(&mut self, graph: &Graph, bridge: ArcId) {
        self.flip_path_from(graph, tail(graph, bridge), bridge);
        self.flip_path_from(graph, graph.head(bridge), bridge.rev());
    }

    /// Matches the even `node` along `arc`, which leaves it, then flips the tree path from
    /// `node` to its root.
    fn flip_path_from(&mut self, graph: &Graph, node: NodeId, arc: ArcId) {
        let (mut even, mut outgoing) = (node, arc);
        loop {
            let even_top = self.tree.top(even);
            self.augment_blossom(graph, even_top, even);
            self.mates[even.index()] = Some(outgoing);
            let Some(to_odd) = self.label_arcs[even_top.index()] else {
                return; // The root, which was free.
            };
            let odd_top = self.tree.top(graph.head(to_odd));
            let entering = self.label_arcs[odd_top.index()].expect("an odd blossom has a label arc");
            let entry = tail(graph, entering);
            self.augment_blossom(graph, odd_top, entry);
            self.mates[entry.index()] = Some(entering);
            even = graph.head(entering);
            outgoing = entering.rev();
        }
    }

    /// Flips the even path inside `blossom` from `node` to the base, and makes `node` the
    /// base. Each stretch touches a subtree of its own and only writes mates, so the order
    /// of the work list does not matter.
    fn augment_blossom(&mut self, graph: &Graph, blossom: BlossomId, node: NodeId) {
        self.push_detour(blossom, node);
        while let Some(Detour { blossom, node }) = self.detours.pop() {
            let entry = self.tree.child_holding(blossom, node);
            self.push_detour(entry, node);
            let way = self.tree.way_to_base(blossom, entry);
            let base_child = self.tree.first_child(blossom);
            let mut child = entry;
            while child != base_child {
                let (middle, _) = self.tree.step(child, way);
                let (next, link) = self.tree.step(middle, way);
                let (link_tail, link_head) = (tail(graph, link), graph.head(link));
                self.push_detour(middle, link_tail);
                self.push_detour(next, link_head);
                self.mates[link_tail.index()] = Some(link);
                self.mates[link_head.index()] = Some(link.rev());
                child = next;
            }
            self.tree.rotate(blossom, entry, node);
        }
    }

    /// Asks for a flip inside `blossom`, which a node never needs.
    fn push_detour(&mut self, blossom: BlossomId, node: NodeId) {
        if !self.tree.is_trivial(blossom) {
            self.detours.push(Detour { blossom, node });
        }
    }
}

fn tail(graph: &Graph, arc: ArcId) -> NodeId {
    graph.head(arc.rev())
}
