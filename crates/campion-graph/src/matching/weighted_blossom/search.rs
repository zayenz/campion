//! The primal-dual core of the weighted blossom.
//!
//! This is the method of J. Edmonds, Paths, trees, and flowers, and Maximum matching and a
//! polyhedron with 0,1-vertices (1965), with the O(n³) bookkeeping that Z. Galil surveys
//! in Efficient algorithms for finding maximum matching in graphs (1986).
//!
//! A solve is a run of stages. A stage roots a tree at every free blossom, then examines
//! even nodes, moves the duals and acts, until it augments or nothing more can be gained.
//! Node duals are doubled, so a step of δ moves a node's stored dual by δ and a top-level
//! blossom's dual by δ. Integer weights then keep every value an integer: all even nodes
//! share one parity, because all duals start equal and one δ serves every tree.
//!
//! The forest names no blossoms. An odd blossom keeps the arc that entered it, an even one
//! has the matched edge of its base, and either end resolves through the node's current
//! top-level blossom, so closing and expanding leave the relations right.
//!
//! The arithmetic forms only twice a weight, a sum of two node duals less that, half of
//! such a slack, and a dual moved by a step. The range rule of
//! [`confirm_input`](super::confirm_input) covers those and nothing larger.

use std::iter::{successors, zip};

use campion_core::HalvableCost;

use crate::{ArcId, Graph, Mask, NodeId};

use family::{BlossomId, Direction, Family};

mod family;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    MaximumWeight,
    MaximumCardinality,
}

/// The status of a top-level blossom in a stage. A blossom below top level is
/// `Unlabelled`, so a label also says that its blossom is top-level.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Label {
    Unlabelled,
    Even,
    /// `entry` is the tree edge from the even parent, into this blossom.
    Odd {
        entry: ArcId,
    },
}

/// What ends a dual step.
#[derive(Debug, Clone, Copy)]
enum Action {
    Finish,
    Expand(BlossomId),
    /// Closes a blossom or augments along an arc between two even blossoms.
    Join(ArcId),
    /// Grows along an arc from an even blossom to an unlabelled one.
    Grow(ArcId),
}

/// Whether a step of a stage augmented, which ends the stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Outcome {
    Augmented,
    NotAugmented,
}

#[derive(Debug, Clone, Copy)]
struct Problem<'a, C> {
    graph: &'a Graph,
    weights: &'a [C],
}

/// The state of a solve, and its result.
#[derive(Debug, Clone)]
pub(super) struct Search<C> {
    usable: Mask,
    /// Per node, the arc leaving it along its matched edge.
    mates: Vec<Option<ArcId>>,
    /// Per node, its doubled dual.
    node_duals: Vec<C>,
    family: Family,
    /// Per blossom number, its dual. Only non-trivial blossoms use theirs.
    blossom_duals: Vec<C>,
    /// Per blossom number, its label.
    labels: Vec<Label>,
    /// The nodes that have become even and await examination.
    pending: Vec<NodeId>,
    /// Per node, a least-slack arc into it from any examined even node, kept wherever the
    /// node lies. All such arcs change slack together, so only a new arc can beat this
    /// one, even after the node falls out of an odd blossom. A record of zero slack then
    /// gives a step of zero that follows it, so expansion needs no relabelling.
    nearest_even: Vec<Option<ArcId>>,
    /// Per even top-level blossom, the first arc of its summary: the arcs seen leaving it
    /// for another even blossom. Each pair of even blossoms joined by an edge has an arc
    /// of least slack on at least one side, whichever node was examined later.
    summaries: Vec<Option<ArcId>>,
    /// Per arc, the arc after it in its summary. An arc leaves one top-level blossom and
    /// joins a summary once a stage, so the lists need no other storage.
    summary_links: Vec<Option<ArcId>>,
    /// Per even top-level blossom, a least-slack arc of its summary.
    least_summary_arcs: Vec<Option<ArcId>>,
    /// Per blossom number, the arc that a merge is keeping to that neighbour, and the
    /// neighbours that have one.
    kept_arcs: Vec<Option<ArcId>>,
    neighbours: Vec<BlossomId>,
    /// The blossoms that the end of a stage has still to remove.
    spent: Vec<BlossomId>,
    stages: u64,
    blossoms: u64,
}

impl<C> Default for Search<C> {
    fn default() -> Self {
        Self {
            usable: Mask::showing_all(0),
            mates: Vec::new(),
            node_duals: Vec::new(),
            family: Family::default(),
            blossom_duals: Vec::new(),
            labels: Vec::new(),
            pending: Vec::new(),
            nearest_even: Vec::new(),
            summaries: Vec::new(),
            summary_links: Vec::new(),
            least_summary_arcs: Vec::new(),
            kept_arcs: Vec::new(),
            neighbours: Vec::new(),
            spent: Vec::new(),
            stages: 0,
            blossoms: 0,
        }
    }
}

impl<C: HalvableCost> Search<C> {
    /// Solves from nothing, on input that [`confirm_input`](super::confirm_input) passed.
    pub(super) fn run(&mut self, graph: &Graph, weights: &[C], mode: Mode) {
        let problem = Problem { graph, weights };
        self.reset(problem);
        if graph.node_count() == 0 {
            return;
        }
        loop {
            self.stages += 1;
            match self.run_stage(problem, mode) {
                Outcome::Augmented => self.remove_spent_blossoms(),
                Outcome::NotAugmented => return,
            }
        }
    }

    pub(super) fn mates(&self) -> &[Option<ArcId>] {
        &self.mates
    }

    pub(super) fn into_mates(self) -> Vec<Option<ArcId>> {
        self.mates
    }

    pub(super) fn usable_edges(&self) -> &Mask {
        &self.usable
    }

    pub(super) fn doubled_nodes(&self) -> &[C] {
        &self.node_duals
    }

    /// Calls `visit` with the nodes and the dual of each blossom of positive dual.
    pub(super) fn for_each_blossom(&self, mut visit: impl FnMut(Vec<NodeId>, C)) {
        for blossom in self.family.non_trivial_numbers() {
            let dual = self.blossom_duals[blossom.index()];
            if self.family.is_non_trivial(blossom) && dual > C::ZERO {
                let mut nodes = Vec::new();
                self.family.for_each_node(blossom, |node| nodes.push(node));
                visit(nodes, dual);
            }
        }
    }

    pub(super) fn stages(&self) -> u64 {
        self.stages
    }

    pub(super) fn blossoms(&self) -> u64 {
        self.blossoms
    }

    /// Sets every dual to the greatest usable weight, or zero, and reserves all that the
    /// solve can use.
    fn reset(&mut self, Problem { graph, weights }: Problem<'_, C>) {
        let nodes = graph.node_count() as usize;
        let numbers = 2 * nodes;
        let arcs = 2 * graph.edge_count() as usize;

        self.usable.reset(graph.edge_count());
        let mut greatest_weight = C::ZERO;
        for (position, (&[first, second], &weight)) in zip(graph.edges(), weights).enumerate() {
            if first == second || weight.is_infinite() {
                self.usable.hide(position);
            } else if weight > greatest_weight {
                greatest_weight = weight;
            }
        }

        refill(&mut self.mates, nodes, None);
        refill(&mut self.node_duals, nodes, greatest_weight);
        self.family.reset(graph.node_count());
        refill(&mut self.blossom_duals, numbers, C::ZERO);
        refill(&mut self.labels, numbers, Label::Unlabelled);
        refill(&mut self.nearest_even, nodes, None);
        refill(&mut self.summaries, numbers, None);
        refill(&mut self.summary_links, arcs, None);
        refill(&mut self.least_summary_arcs, numbers, None);
        refill(&mut self.kept_arcs, numbers, None);
        self.pending.clear();
        self.pending.reserve(nodes);
        self.neighbours.clear();
        self.neighbours.reserve(numbers);
        self.spent.clear();
        self.spent.reserve(nodes);
        self.stages = 0;
        self.blossoms = 0;
    }

    /// Runs one stage. A stage that does not augment is the last.
    fn run_stage(&mut self, problem: Problem<'_, C>, mode: Mode) -> Outcome {
        self.plant_forest();
        loop {
            if self.examine_pending(problem) == Outcome::Augmented {
                return Outcome::Augmented;
            }
            let (delta, action) = self.next_step(problem, mode);
            self.move_duals(delta);
            match action {
                Action::Finish => return Outcome::NotAugmented,
                Action::Expand(blossom) => self.expand_odd(problem.graph, blossom),
                Action::Grow(arc) => self.grow(problem.graph, arc),
                Action::Join(arc) => {
                    if self.join(problem, arc) == Outcome::Augmented {
                        return Outcome::Augmented;
                    }
                }
            }
        }
    }

    /// Forgets the last forest, and roots a tree at each blossom with a free base.
    fn plant_forest(&mut self) {
        self.labels.fill(Label::Unlabelled);
        self.nearest_even.fill(None);
        self.summaries.fill(None);
        self.least_summary_arcs.fill(None);
        self.pending.clear();
        for position in 0..self.mates.len() {
            if self.mates[position].is_none() {
                self.make_even(self.family.top(NodeId::new(position as u32)));
            }
        }
    }

    fn make_even(&mut self, blossom: BlossomId) {
        self.labels[blossom.index()] = Label::Even;
        self.family.for_each_node(blossom, |node| self.pending.push(node));
    }

    /// Looks at every edge of every pending node, follows the tight ones, and records the
    /// rest. A close can change the top-level blossom of `node` between two of its arcs.
    fn examine_pending(&mut self, problem: Problem<'_, C>) -> Outcome {
        let graph = problem.graph;
        while let Some(node) = self.pending.pop() {
            for &arc in graph.arcs(node) {
                let head = graph.head(arc);
                let (own_top, head_top) = (self.family.top(node), self.family.top(head));
                if own_top == head_top || !self.usable.shows(arc.edge().index()) {
                    continue;
                }
                let is_tight = self.slack(problem, arc) <= C::ZERO;
                match self.labels[head_top.index()] {
                    Label::Even if is_tight => {
                        if self.join(problem, arc) == Outcome::Augmented {
                            return Outcome::Augmented;
                        }
                    }
                    Label::Even => self.add_to_summary(problem, own_top, arc),
                    Label::Unlabelled if is_tight => self.grow(graph, arc),
                    Label::Unlabelled | Label::Odd { .. } => self.record_nearest(problem, head, arc),
                }
            }
        }
        Outcome::NotAugmented
    }

    /// Returns π(e) for an edge between two top-level blossoms, which is all that the
    /// solve ever asks about, so no blossom dual enters it.
    fn slack(&self, Problem { graph, weights }: Problem<'_, C>, arc: ArcId) -> C {
        let weight = weights[arc.edge().index()];
        let [first, second] = graph.ends(arc.edge());
        let duals = self.node_duals[first.index()].plus(self.node_duals[second.index()]);
        duals.minus(weight.plus(weight))
    }

    fn add_to_summary(&mut self, problem: Problem<'_, C>, blossom: BlossomId, arc: ArcId) {
        self.summary_links[arc.index()] = self.summaries[blossom.index()];
        self.summaries[blossom.index()] = Some(arc);
        let least = self.least_summary_arcs[blossom.index()];
        if least.is_none_or(|least| self.slack(problem, arc) < self.slack(problem, least)) {
            self.least_summary_arcs[blossom.index()] = Some(arc);
        }
    }

    fn record_nearest(&mut self, problem: Problem<'_, C>, node: NodeId, arc: ArcId) {
        let nearest = self.nearest_even[node.index()];
        if nearest.is_none_or(|nearest| self.slack(problem, arc) < self.slack(problem, nearest)) {
            self.nearest_even[node.index()] = Some(arc);
        }
    }

    /// Chooses the size of the next dual step and the action that ends it. The order of
    /// the terms is the rule for ties: stop first, then expand, then join, then grow.
    fn next_step(&self, problem: Problem<'_, C>, mode: Mode) -> (C, Action) {
        let lower = |lowest: C, dual: C| if dual < lowest { dual } else { lowest };
        let lowest_dual = self.node_duals.iter().copied().reduce(lower);
        let lowest_dual = lowest_dual.expect("a stage runs only on a graph with nodes");
        let terms = [
            (mode == Mode::MaximumWeight).then_some((lowest_dual, Action::Finish)),
            self.least_odd_dual(),
            self.least_even_slack(problem),
            self.least_unlabelled_slack(problem),
        ];
        // With no term left, maximum cardinality takes positive free duals to zero, and
        // `move_duals` turns a dual at or below zero into a step of zero.
        least(terms.into_iter().flatten()).unwrap_or((lowest_dual, Action::Finish))
    }

    fn least_odd_dual(&self) -> Option<(C, Action)> {
        let is_odd = |blossom: &BlossomId| matches!(self.labels[blossom.index()], Label::Odd { .. });
        let odd_blossoms = self.family.non_trivial_numbers().filter(is_odd);
        least(odd_blossoms.map(|blossom| (self.blossom_duals[blossom.index()], Action::Expand(blossom))))
    }

    /// Only an even top-level blossom has a least arc, and its other end is even and
    /// outside it, because a close rebuilds the arcs of the blossoms it merges.
    fn least_even_slack(&self, problem: Problem<'_, C>) -> Option<(C, Action)> {
        let arcs = self.least_summary_arcs.iter().flatten();
        let (slack, arc) = least(arcs.map(|&arc| (self.slack(problem, arc), arc)))?;
        Some((slack.half(), Action::Join(arc)))
    }

    /// Goes up the nodes, so that the unlabelled end of the arc chosen has the lowest id.
    fn least_unlabelled_slack(&self, problem: Problem<'_, C>) -> Option<(C, Action)> {
        let is_unlabelled = |node: NodeId| self.labels[self.family.top(node).index()] == Label::Unlabelled;
        let arcs = self
            .nearest_even
            .iter()
            .flatten()
            .filter(|&&arc| is_unlabelled(problem.graph.head(arc)));
        least(arcs.map(|&arc| (self.slack(problem, arc), Action::Grow(arc))))
    }

    /// Applies a step to the forest. Rounding can make the step chosen negative, and it
    /// then counts as zero.
    fn move_duals(&mut self, delta: C) {
        let delta = if delta > C::ZERO { delta } else { C::ZERO };
        for (position, dual) in self.node_duals.iter_mut().enumerate() {
            let top = self.family.top(NodeId::new(position as u32));
            match self.labels[top.index()] {
                Label::Even => *dual = dual.minus(delta),
                Label::Odd { .. } => *dual = dual.plus(delta),
                Label::Unlabelled => {}
            }
        }
        for blossom in self.family.non_trivial_numbers() {
            let dual = &mut self.blossom_duals[blossom.index()];
            match self.labels[blossom.index()] {
                Label::Even => *dual = dual.plus(delta),
                Label::Odd { .. } => *dual = dual.minus(delta),
                Label::Unlabelled => {}
            }
        }
    }

    /// Labels the unlabelled blossom at the head of `arc` odd, and its matched partner
    /// even.
    fn grow(&mut self, graph: &Graph, arc: ArcId) {
        let odd = self.family.top(graph.head(arc));
        self.labels[odd.index()] = Label::Odd { entry: arc };
        let base = self.family.base(odd);
        let mate = self.mates[base.index()].expect("an unlabelled blossom has a matched base");
        self.make_even(self.family.top(graph.head(mate)));
    }

    /// Closes a blossom if `arc` joins two even blossoms of one tree, and augments if it
    /// joins two trees.
    fn join(&mut self, problem: Problem<'_, C>, arc: ArcId) -> Outcome {
        let graph = problem.graph;
        let tail_top = self.family.top(graph.head(arc.rev()));
        let head_top = self.family.top(graph.head(arc));
        match self.common_ancestor(graph, tail_top, head_top) {
            Some(ancestor) => {
                self.close(problem, arc, ancestor);
                Outcome::NotAugmented
            }
            None => {
                self.flip_leg(graph, arc);
                self.flip_leg(graph, arc.rev());
                Outcome::Augmented
            }
        }
    }

    /// Returns the arc from a labelled top-level blossom to its parent in the forest, or
    /// `None` at a root. An even blossom hangs by the matched edge of its base.
    fn arc_to_parent(&self, blossom: BlossomId) -> Option<ArcId> {
        match self.labels[blossom.index()] {
            Label::Even => self.mates[self.family.base(blossom).index()],
            Label::Odd { entry } => Some(entry.rev()),
            Label::Unlabelled => unreachable!("only a labelled blossom lies in the forest"),
        }
    }

    /// Returns the nearest blossom that both are at or below, if they share a tree. Equal
    /// numbers of ancestors line the two walks up, so they meet there if at all.
    fn common_ancestor(&self, graph: &Graph, first: BlossomId, second: BlossomId) -> Option<BlossomId> {
        let parent = |blossom: &BlossomId| {
            let arc = self.arc_to_parent(*blossom)?;
            Some(self.family.top(graph.head(arc)))
        };
        let ancestors = |blossom| successors(Some(blossom), parent);
        let (first_depth, second_depth) = (ancestors(first).count(), ancestors(second).count());
        let first_ancestors = ancestors(first).skip(first_depth.saturating_sub(second_depth));
        let second_ancestors = ancestors(second).skip(second_depth.saturating_sub(first_depth));
        zip(first_ancestors, second_ancestors)
            .find(|(first, second)| first == second)
            .map(|(ancestor, _)| ancestor)
    }

    /// Makes one blossom of the cycle that `arc` closes through `ancestor`, which is its
    /// base child. Forward round the cycle runs down to the tail of `arc`, across it, and
    /// up from its head.
    fn close(&mut self, problem: Problem<'_, C>, arc: ArcId, ancestor: BlossomId) {
        let graph = problem.graph;
        let tail_top = self.family.top(graph.head(arc.rev()));
        let head_top = self.family.top(graph.head(arc));
        self.link_leg(graph, tail_top, ancestor, Direction::Backward);
        self.link_leg(graph, head_top, ancestor, Direction::Forward);
        self.family.link(tail_top, arc, head_top);
        self.absorb(ancestor);

        let blossom = self.family.enclose(ancestor);
        self.blossom_duals[blossom.index()] = C::ZERO;
        self.labels[blossom.index()] = Label::Even;
        self.blossoms += 1;
        self.merge_summaries(problem, blossom);
    }

    /// Links the cycle along the forest from `start` up to `ancestor`, which is `direction`
    /// round the cycle, and absorbs all but `ancestor`.
    fn link_leg(&mut self, graph: &Graph, start: BlossomId, ancestor: BlossomId, direction: Direction) {
        let mut child = start;
        while child != ancestor {
            let arc = self.arc_to_parent(child).expect("the ancestor lies above");
            let parent = self.family.top(graph.head(arc));
            match direction {
                Direction::Forward => self.family.link(child, arc, parent),
                Direction::Backward => self.family.link(parent, arc.rev(), child),
            }
            self.absorb(child);
            child = parent;
        }
    }

    /// Takes the label from a blossom that a close is merging. The nodes of an odd one
    /// are now even, so they await examination.
    fn absorb(&mut self, blossom: BlossomId) {
        if matches!(self.labels[blossom.index()], Label::Odd { .. }) {
            self.family.for_each_node(blossom, |node| self.pending.push(node));
        }
        self.labels[blossom.index()] = Label::Unlabelled;
    }

    /// Gives a new `blossom` the summaries of its children, without the arcs now inside
    /// it, and with one arc of least slack per neighbour. All arcs between two even
    /// blossoms lose slack together, so a choice made earlier still stands.
    fn merge_summaries(&mut self, problem: Problem<'_, C>, blossom: BlossomId) {
        for child in self.family.children(blossom) {
            self.least_summary_arcs[child.index()] = None;
            let mut next_arc = self.summaries[child.index()].take();
            while let Some(arc) = next_arc {
                next_arc = self.summary_links[arc.index()];
                let neighbour = self.family.top(problem.graph.head(arc));
                if neighbour == blossom {
                    continue;
                }
                match self.kept_arcs[neighbour.index()] {
                    None => {
                        self.neighbours.push(neighbour);
                        self.kept_arcs[neighbour.index()] = Some(arc);
                    }
                    Some(kept) if self.slack(problem, arc) < self.slack(problem, kept) => {
                        self.kept_arcs[neighbour.index()] = Some(arc);
                    }
                    Some(_) => {}
                }
            }
        }
        while let Some(neighbour) = self.neighbours.pop() {
            let arc = self.kept_arcs[neighbour.index()].take();
            self.add_to_summary(problem, blossom, arc.expect("a neighbour has an arc kept"));
        }
    }

    /// Flips the alternating path from the tail of `outward` to its root, leaving that
    /// tail matched along `outward`. The tree above a blossom is read before re-basing
    /// moves its base.
    fn flip_leg(&mut self, graph: &Graph, outward: ArcId) {
        let mut outward = outward;
        loop {
            let node = graph.head(outward.rev());
            let even = self.family.top(node);
            let arc_to_parent = self.mates[self.family.base(even).index()];
            self.family.rebase(graph, &mut self.mates, even, node);
            self.mates[node.index()] = Some(outward);

            let Some(arc_to_parent) = arc_to_parent else {
                return;
            };
            let odd = self.family.top(graph.head(arc_to_parent));
            let Label::Odd { entry } = self.labels[odd.index()] else {
                unreachable!("the parent of an even blossom is odd");
            };
            let entry_node = graph.head(entry);
            self.family.rebase(graph, &mut self.mates, odd, entry_node);
            self.mates[entry_node.index()] = Some(entry.rev());
            outward = entry;
        }
    }

    /// Removes an odd blossom of dual zero, and keeps the forest through it along the even
    /// side of its cycle, from the child that holds its entry to its base child. The base
    /// child stays odd, and the even blossom that hung from `blossom` hangs from it by the
    /// same matched edge. The children off that side are left unlabelled.
    fn expand_odd(&mut self, graph: &Graph, blossom: BlossomId) {
        let Label::Odd { entry } = self.labels[blossom.index()] else {
            unreachable!("only an odd blossom expands during a stage");
        };
        let entered = self.family.child_holding(blossom, graph.head(entry));
        let last = self.family.base_child(blossom);
        let direction = self.family.even_side(blossom, entered);
        self.labels[blossom.index()] = Label::Unlabelled;
        self.family.dissolve(blossom);

        let mut odd = entered;
        self.labels[odd.index()] = Label::Odd { entry };
        while odd != last {
            let (_, even) = self.family.step(odd, direction);
            self.make_even(even);
            let (entry, next_odd) = self.family.step(even, direction);
            self.labels[next_odd.index()] = Label::Odd { entry };
            odd = next_odd;
        }
    }

    /// Removes each even blossom of the stage that has a dual of zero, and each child of
    /// such a blossom that has one too, at every depth.
    fn remove_spent_blossoms(&mut self) {
        for blossom in self.family.non_trivial_numbers() {
            let is_even = self.labels[blossom.index()] == Label::Even;
            if is_even && self.blossom_duals[blossom.index()] == C::ZERO {
                self.spent.push(blossom);
            }
        }
        while let Some(blossom) = self.spent.pop() {
            for child in self.family.children(blossom) {
                let is_spent = self.blossom_duals[child.index()] == C::ZERO;
                if self.family.is_non_trivial(child) && is_spent {
                    self.spent.push(child);
                }
            }
            self.family.dissolve(blossom);
        }
    }
}

/// Makes `values` hold `len` copies of `value`, in the storage that it has if that is
/// enough.
fn refill<T: Clone>(values: &mut Vec<T>, len: usize, value: T) {
    values.clear();
    values.resize(len, value);
}

/// Returns the candidate with the least value, and the first of equals.
fn least<C: PartialOrd, T>(candidates: impl Iterator<Item = (C, T)>) -> Option<(C, T)> {
    candidates.reduce(|best, candidate| if candidate.0 < best.0 { candidate } else { best })
}
