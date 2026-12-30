//! The left-right planarity test and the embedding it gives, on a simple graph.
//!
//! The names follow Brandes' statement of the algorithm. A *return edge* is an edge outside
//! the depth-first search tree, oriented from a node to its ancestor. The return edges of a
//! tree edge are those that leave the subtree under it for a node above it. The *low point*
//! of an edge is the least height that it or one of its return edges reaches.

use std::convert::Infallible;
use std::ops::ControlFlow;

use super::nodes;
use crate::{ArcId, DfsEvent, EdgeId, Graph, NodeId, dfs_visit};

/// Returns whether `graph`, which must be simple, is planar.
pub(super) fn is_planar(graph: &Graph) -> bool {
    !exceeds_planar_edge_count(graph) && Constraints::of(&Orientation::new(graph)).is_ok()
}

/// Returns the arcs that leave each node in clockwise order, node after node, starting with
/// the first of [`Graph::arcs`], or `None` if `graph`, which must be simple, is not planar.
pub(super) fn rotation(graph: &Graph) -> Option<Vec<ArcId>> {
    if exceeds_planar_edge_count(graph) {
        return None;
    }
    let orientation = Orientation::new(graph);
    let is_left = Constraints::of(&orientation).ok()?.into_sides();
    Some(embed(&orientation, &is_left))
}

/// Returns whether a simple graph has more edges than any planar one of its size.
fn exceeds_planar_edge_count(graph: &Graph) -> bool {
    let node_count = u64::from(graph.node_count());
    node_count > 2 && u64::from(graph.edge_count()) > 3 * node_count - 6
}

/// A depth-first search forest of a simple graph, with each edge oriented as the search
/// followed it: a tree edge away from the root and a return edge towards it.
struct Orientation<'a> {
    graph: &'a Graph,
    /// Each node's distance from its root in the forest.
    heights: Vec<u32>,
    /// The tree arc that enters each node, or `None` for a root.
    entries: Vec<Option<ArcId>>,
    /// Each edge's arc in its orientation.
    oriented: Vec<ArcId>,
    low_points: Vec<u32>,
    /// The order in which a node's edges must be nested: twice the low point, plus one if the
    /// edge returns to a second height below its tail.
    nesting_depths: Vec<u32>,
    /// The arcs that leave each node in their edge's orientation, by nesting depth.
    out_arcs: OutArcs,
}

impl<'a> Orientation<'a> {
    fn new(graph: &'a Graph) -> Self {
        let (node_count, edge_count) = (graph.node_count() as usize, graph.edge_count() as usize);
        let mut orientation = Self {
            graph,
            heights: vec![0; node_count],
            entries: vec![None; node_count],
            oriented: vec![ArcId::new(0); edge_count],
            low_points: vec![0; edge_count],
            nesting_depths: vec![0; edge_count],
            out_arcs: OutArcs::default(),
        };
        // The second least height that each edge returns to.
        let mut second_low_points = vec![0; edge_count];
        let ControlFlow::Continue(()) = dfs_visit(graph, nodes(graph), |event| {
            orientation.record(event, &mut second_low_points);
            ControlFlow::<Infallible>::Continue(())
        });
        let mut out_arcs = OutArcs::new(graph, &orientation.oriented);
        out_arcs.sort_by_key(|arc| orientation.nesting_depths[arc.edge().index()]);
        Self {
            out_arcs,
            ..orientation
        }
    }

    fn record(&mut self, event: DfsEvent, second_low_points: &mut [u32]) {
        match event {
            DfsEvent::Tree(arc) => {
                let tail_height = self.heights[self.tail(arc).index()];
                let head = self.graph.head(arc);
                self.heights[head.index()] = tail_height + 1;
                self.entries[head.index()] = Some(arc);
                self.oriented[arc.edge().index()] = arc;
                self.low_points[arc.edge().index()] = tail_height;
                second_low_points[arc.edge().index()] = tail_height;
            }
            DfsEvent::Back(arc) => {
                self.oriented[arc.edge().index()] = arc;
                self.low_points[arc.edge().index()] = self.heights[self.graph.head(arc).index()];
                second_low_points[arc.edge().index()] = self.heights[self.tail(arc).index()];
                self.finish_edge(arc, second_low_points);
            }
            DfsEvent::Finish { entry: Some(arc), .. } => self.finish_edge(arc, second_low_points),
            DfsEvent::Discover(_) | DfsEvent::Finish { entry: None, .. } => {}
            DfsEvent::Forward(_) | DfsEvent::Cross(_) => unreachable!("only a digraph has these arcs"),
        }
    }

    /// Sets the nesting depth of an edge whose low points are final, and passes the low
    /// points on to the tree edge that enters its tail.
    fn finish_edge(&mut self, arc: ArcId, second_low_points: &mut [u32]) {
        let (edge, tail) = (arc.edge().index(), self.tail(arc));
        let (low, second_low) = (self.low_points[edge], second_low_points[edge]);
        self.nesting_depths[edge] = 2 * low + u32::from(second_low < self.heights[tail.index()]);
        let Some(entry) = self.entries[tail.index()] else {
            return;
        };
        let entry_low = &mut self.low_points[entry.edge().index()];
        let entry_second_low = &mut second_low_points[entry.edge().index()];
        if low < *entry_low {
            *entry_second_low = second_low.min(*entry_low);
            *entry_low = low;
        } else if low > *entry_low {
            *entry_second_low = low.min(*entry_second_low);
        } else {
            *entry_second_low = second_low.min(*entry_second_low);
        }
    }

    fn tail(&self, arc: ArcId) -> NodeId {
        self.graph.head(arc.rev())
    }

    fn low_point(&self, edge: EdgeId) -> u32 {
        self.low_points[edge.index()]
    }

    /// Returns the node that `edge` points to in its orientation.
    fn edge_head(&self, edge: EdgeId) -> NodeId {
        self.graph.head(self.oriented[edge.index()])
    }

    /// Walks over the forest again, taking each node's arcs in the order of `out_arcs`, and
    /// reports each step to `visit` until it breaks. The forest is known, so the walk needs
    /// no stack.
    fn walk<B>(&self, out_arcs: &OutArcs, mut visit: impl FnMut(Step) -> ControlFlow<B>) -> ControlFlow<B> {
        let mut taken_counts = vec![0; self.heights.len()];
        for root in nodes(self.graph).filter(|root| self.entries[root.index()].is_none()) {
            let mut node = root;
            loop {
                let taken_count = &mut taken_counts[node.index()];
                if let Some(&arc) = out_arcs.of(node).get(*taken_count) {
                    *taken_count += 1;
                    let head = self.graph.head(arc);
                    if self.entries[head.index()] == Some(arc) {
                        visit(Step::Descend(arc))?;
                        node = head;
                    } else {
                        visit(Step::Return(arc))?;
                    }
                } else if let Some(entry) = self.entries[node.index()] {
                    visit(Step::Ascend(entry))?;
                    node = self.tail(entry);
                } else {
                    break;
                }
            }
        }
        ControlFlow::Continue(())
    }
}

/// A step of [`Orientation::walk`].
enum Step {
    /// The walk follows this tree arc down to its head.
    Descend(ArcId),
    /// The walk passes this return edge, which leaves the current node.
    Return(ArcId),
    /// The walk has passed everything below this tree arc and goes back to its tail.
    Ascend(ArcId),
}

/// The arcs that leave each node in their edge's orientation.
#[derive(Clone, Default)]
struct OutArcs {
    /// The arcs of node `v` are at positions `offsets[v]..offsets[v + 1]`.
    offsets: Vec<usize>,
    arcs: Vec<ArcId>,
}

impl OutArcs {
    fn new(graph: &Graph, oriented: &[ArcId]) -> Self {
        let mut offsets = vec![0];
        let mut arcs = Vec::with_capacity(oriented.len());
        for node in nodes(graph) {
            let leaving = graph.arcs(node).iter();
            arcs.extend(leaving.filter(|arc| oriented[arc.edge().index()] == **arc));
            offsets.push(arcs.len());
        }
        Self { offsets, arcs }
    }

    fn of(&self, node: NodeId) -> &[ArcId] {
        &self.arcs[self.offsets[node.index()]..self.offsets[node.index() + 1]]
    }

    /// Sorts each node's arcs by `key`, keeping the order of equal ones.
    fn sort_by_key<K: Ord>(&mut self, key: impl Fn(ArcId) -> K) {
        for bounds in self.offsets.windows(2) {
            self.arcs[bounds[0]..bounds[1]].sort_by_key(|&arc| key(arc));
        }
    }
}

/// Return edges that must all go on one side, in a chain of `references` from the one with
/// the highest low point down to the one with the lowest.
#[derive(Clone, Copy)]
struct Interval {
    lowest: EdgeId,
    highest: EdgeId,
}

/// Two intervals that must go on opposite sides, either of which can be missing, though not
/// both.
#[derive(Clone, Copy)]
struct ConflictPair {
    left: Option<Interval>,
    right: Option<Interval>,
}

impl ConflictPair {
    /// Returns the least height that an edge of the pair ends at.
    fn low_point(&self, orientation: &Orientation<'_>) -> u32 {
        let intervals = [self.left, self.right].into_iter().flatten();
        intervals
            .map(|interval| orientation.low_point(interval.lowest))
            .min()
            .expect("a pair on the stack has an interval")
    }
}

/// The proof that two return edges must go on the same side and on opposite sides.
struct Contradiction;

/// The constraints on the sides of the return edges. An edge's side is given relative to
/// another edge's, which later constraints can still move with everything that refers to it.
struct Constraints<'a> {
    orientation: &'a Orientation<'a>,
    /// The constraints among return edges that end above the current node, those with the
    /// highest low points on top.
    pairs: Vec<ConflictPair>,
    /// The number of `pairs` when the walk came to each edge. Nothing below that is removed
    /// before the walk is done with the edge, so what is above are the edge's own.
    bottoms: Vec<usize>,
    /// The return edge of each edge that has its low point.
    lowest_returns: Vec<EdgeId>,
    /// The edge that each edge's side is relative to, or `None` if it is relative to the right.
    references: Vec<Option<EdgeId>>,
    /// Whether each edge is on the side opposite to its reference.
    is_flipped: Vec<bool>,
}

impl<'a> Constraints<'a> {
    /// Collects the constraints of a whole graph, or finds that they contradict each other,
    /// so that the graph is not planar.
    fn of(orientation: &'a Orientation<'a>) -> Result<Self, Contradiction> {
        let edge_count = orientation.oriented.len();
        let mut constraints = Self {
            orientation,
            pairs: Vec::new(),
            bottoms: vec![0; edge_count],
            lowest_returns: vec![EdgeId::new(0); edge_count],
            references: vec![None; edge_count],
            is_flipped: vec![false; edge_count],
        };
        let walked = orientation.walk(&orientation.out_arcs, |step| match constraints.visit(step) {
            Ok(()) => ControlFlow::Continue(()),
            Err(contradiction) => ControlFlow::Break(contradiction),
        });
        match walked {
            ControlFlow::Continue(()) => Ok(constraints),
            ControlFlow::Break(contradiction) => Err(contradiction),
        }
    }

    fn visit(&mut self, step: Step) -> Result<(), Contradiction> {
        match step {
            Step::Descend(arc) => {
                self.bottoms[arc.edge().index()] = self.pairs.len();
                Ok(())
            }
            Step::Return(arc) => {
                let edge = arc.edge();
                self.bottoms[edge.index()] = self.pairs.len();
                self.lowest_returns[edge.index()] = edge;
                self.pairs.push(ConflictPair {
                    left: None,
                    right: Some(Interval {
                        lowest: edge,
                        highest: edge,
                    }),
                });
                self.integrate(arc)
            }
            Step::Ascend(arc) => {
                self.remove_returns_to(self.orientation.tail(arc));
                self.refer_to_highest_return(arc);
                self.integrate(arc)
            }
        }
    }

    /// Adds the constraints between the return edges of `arc` and those of the arcs that its
    /// tail took before it.
    fn integrate(&mut self, arc: ArcId) -> Result<(), Contradiction> {
        let (edge, tail) = (arc.edge(), self.orientation.tail(arc));
        if self.orientation.low_point(edge) >= self.orientation.heights[tail.index()] {
            return Ok(());
        }
        let entry = self.orientation.entries[tail.index()].expect("an edge returns above its tail, so not from a root");
        if self.orientation.out_arcs.of(tail)[0] == arc {
            self.lowest_returns[entry.edge().index()] = self.lowest_returns[edge.index()];
            return Ok(());
        }
        self.add_constraints(edge, entry.edge())
    }

    /// Puts all return edges of `edge` on one side, and those of its earlier siblings that
    /// end above the low point of `edge` on the other. `entry` is the tree edge that enters
    /// the tail of `edge`.
    fn add_constraints(&mut self, edge: EdgeId, entry: EdgeId) -> Result<(), Contradiction> {
        let mut own = None;
        while self.pairs.len() > self.bottoms[edge.index()] {
            let pair = self.pairs.pop().expect("the stack is above the edge's bottom");
            let interval = match (pair.left, pair.right) {
                (Some(_), Some(_)) => return Err(Contradiction),
                (interval, None) | (None, interval) => interval.expect("a pair on the stack has an interval"),
            };
            if self.orientation.low_point(interval.lowest) > self.orientation.low_point(entry) {
                own = self.join(own, Some(interval));
            } else {
                // These edges end at the low point of `entry`, so nothing can lie between
                // them and its lowest return edge.
                self.references[interval.lowest.index()] = Some(self.lowest_returns[entry.index()]);
            }
        }

        let mut opposite = None;
        while let Some(&ConflictPair { left, right }) = self.pairs.last() {
            let (conflicting, compatible) = match (self.conflicts(left, edge), self.conflicts(right, edge)) {
                (false, false) => break,
                (true, true) => return Err(Contradiction),
                (true, false) => (left, right),
                (false, true) => (right, left),
            };
            self.pairs.pop();
            own = self.join(own, compatible);
            opposite = self.join(opposite, conflicting);
        }
        if own.is_some() || opposite.is_some() {
            self.pairs.push(ConflictPair {
                left: opposite,
                right: own,
            });
        }
        Ok(())
    }

    /// Joins two intervals of one side, where `upper` has the higher low points.
    fn join(&mut self, upper: Option<Interval>, lower: Option<Interval>) -> Option<Interval> {
        let (Some(upper), Some(lower)) = (upper, lower) else {
            return upper.or(lower);
        };
        self.references[upper.lowest.index()] = Some(lower.highest);
        Some(Interval {
            lowest: lower.lowest,
            highest: upper.highest,
        })
    }

    /// Returns whether an edge of `interval` ends above the low point of `edge`, so that the
    /// two cannot be on one side.
    fn conflicts(&self, interval: Option<Interval>, edge: EdgeId) -> bool {
        interval.is_some_and(|interval| self.orientation.low_point(interval.highest) > self.orientation.low_point(edge))
    }

    /// Drops the return edges that end at `node` from the stack, once the walk goes back to
    /// `node`: no later edge can conflict with them.
    fn remove_returns_to(&mut self, node: NodeId) {
        let orientation = self.orientation;
        let height = orientation.heights[node.index()];
        while let Some(pair) = self.pairs.pop_if(|pair| pair.low_point(orientation) == height) {
            if let Some(left) = pair.left {
                self.is_flipped[left.lowest.index()] = true;
            }
        }
        if let Some(pair) = self.pairs.pop() {
            let left = self.trim(pair.left, pair.right, node);
            let right = self.trim(pair.right, left, node);
            self.pairs.push(ConflictPair { left, right });
        }
    }

    /// Drops the edges that end at `node` from the high end of `interval`. If none are left,
    /// the interval's side is given relative to the `opposite` interval.
    fn trim(&mut self, interval: Option<Interval>, opposite: Option<Interval>, node: NodeId) -> Option<Interval> {
        let Interval { lowest, highest } = interval?;
        let mut kept = Some(highest);
        while let Some(edge) = kept.filter(|&edge| self.orientation.edge_head(edge) == node) {
            kept = self.references[edge.index()];
        }
        if kept.is_none() {
            let opposite = opposite.expect("a pair with an edge that ends above `node` keeps an interval");
            self.references[lowest.index()] = Some(opposite.lowest);
            self.is_flipped[lowest.index()] = true;
        }
        kept.map(|highest| Interval { lowest, highest })
    }

    /// Gives the tree arc `arc`, whose return edges are now all known, the side of its return
    /// edge with the highest low point. One without return edges can go on either side.
    fn refer_to_highest_return(&mut self, arc: ArcId) {
        let (edge, tail) = (arc.edge(), self.orientation.tail(arc));
        if self.orientation.low_point(edge) >= self.orientation.heights[tail.index()] {
            return;
        }
        let pair = self.pairs.last().expect("the arc has a return edge on the stack");
        let highest = |interval: Option<Interval>| interval.map(|interval| interval.highest);
        // On equal low points this takes the right one, as Brandes does.
        self.references[edge.index()] = [highest(pair.left), highest(pair.right)]
            .into_iter()
            .flatten()
            .max_by_key(|&edge| self.orientation.low_point(edge));
    }

    /// Returns whether each edge goes on the left, by following its references to the end.
    /// A chain of references can be as long as the graph, so this does not recurse.
    fn into_sides(self) -> Vec<bool> {
        let Self {
            mut references,
            is_flipped: mut is_left,
            ..
        } = self;
        let mut chain = Vec::new();
        for first in 0..references.len() {
            let mut last = first;
            while let Some(reference) = references[last].take() {
                chain.push(last);
                last = reference.index();
            }
            // An edge without a reference is already relative to the right.
            let mut is_reference_left = is_left[last];
            while let Some(edge) = chain.pop() {
                is_left[edge] ^= is_reference_left;
                is_reference_left = is_left[edge];
            }
        }
        is_left
    }
}

/// Returns the clockwise order of the arcs around every node, node after node, given the side
/// of every edge.
fn embed(orientation: &Orientation<'_>, is_left: &[bool]) -> Vec<ArcId> {
    let graph = orientation.graph;
    let mut out_arcs = orientation.out_arcs.clone();
    // From the deepest nested on the left, through the least nested, to the deepest on the
    // right.
    out_arcs.sort_by_key(|arc| {
        let depth = i64::from(orientation.nesting_depths[arc.edge().index()]);
        if is_left[arc.edge().index()] { -depth } else { depth }
    });
    let mut order = ClockwiseOrder::new(graph, &out_arcs);
    // The arcs at each node that the next edge to return to it goes beside: the leftmost edge
    // to have returned on the left of the tree arc the walk last took down, and that tree arc.
    let mut left_of = vec![ArcId::new(0); graph.node_count() as usize];
    let mut right_of = left_of.clone();
    let ControlFlow::Continue(()) = orientation.walk(&out_arcs, |step| {
        match step {
            Step::Descend(arc) => {
                let (tail, head) = (orientation.tail(arc), graph.head(arc));
                if let Some(&first) = out_arcs.of(head).first() {
                    order.insert_before(first, arc.rev());
                }
                left_of[tail.index()] = arc;
                right_of[tail.index()] = arc;
            }
            Step::Return(arc) => {
                let head = graph.head(arc).index();
                if is_left[arc.edge().index()] {
                    order.insert_before(left_of[head], arc.rev());
                    left_of[head] = arc.rev();
                } else {
                    order.insert_after(right_of[head], arc.rev());
                }
            }
            Step::Ascend(_) => {}
        }
        ControlFlow::<Infallible>::Continue(())
    });
    order.into_rotation(graph)
}

/// The arcs around each node as a circular list in clockwise order.
struct ClockwiseOrder {
    next: Vec<ArcId>,
    previous: Vec<ArcId>,
}

impl ClockwiseOrder {
    /// Starts each node's list with its arcs in `out_arcs`. Every other arc starts alone.
    fn new(graph: &Graph, out_arcs: &OutArcs) -> Self {
        let next: Vec<ArcId> = (0..2 * graph.edge_count()).map(ArcId::new).collect();
        let mut order = Self {
            previous: next.clone(),
            next,
        };
        for node in nodes(graph) {
            for pair in out_arcs.of(node).windows(2) {
                order.insert_after(pair[0], pair[1]);
            }
        }
        order
    }

    /// Puts `arc`, which must be alone in its list, clockwise after `anchor`.
    fn insert_after(&mut self, anchor: ArcId, arc: ArcId) {
        let following = self.next[anchor.index()];
        self.next[anchor.index()] = arc;
        self.previous[arc.index()] = anchor;
        self.next[arc.index()] = following;
        self.previous[following.index()] = arc;
    }

    /// Puts `arc`, which must be alone in its list, clockwise before `anchor`.
    fn insert_before(&mut self, anchor: ArcId, arc: ArcId) {
        self.insert_after(self.previous[anchor.index()], arc);
    }

    fn into_rotation(self, graph: &Graph) -> Vec<ArcId> {
        let mut rotation = Vec::with_capacity(self.next.len());
        for node in nodes(graph) {
            let mut arc = graph.arcs(node).first().copied();
            for _ in graph.arcs(node) {
                rotation.extend(arc);
                arc = arc.map(|arc| self.next[arc.index()]);
            }
        }
        rotation
    }
}
