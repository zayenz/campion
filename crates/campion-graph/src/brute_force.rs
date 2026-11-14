//! The exhaustive solvers of the crate, which are its oracles.
//!
//! They try every candidate answer, so the algorithms and their checkers can be
//! compared with them on small instances. The oracles of the network measures, such as
//! [`simple_adjacency`], [`degree_assortativity`], [`triangle_counts`] and [`truss_numbers`], compute from the definition
//! instead, by the plainest means:
//!
//! ```
//! use campion_graph::{EdgeId, Graph, brute_force};
//!
//! let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
//!
//! let forest = brute_force::minimum_spanning_forest(&triangle, &[4, 1, 2])?;
//!
//! assert_eq!(forest.edges, [EdgeId::new(1), EdgeId::new(2)]);
//! assert_eq!(forest.weight, 3);
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt::{self, Display, Formatter};
use std::iter::zip;

use campion_core::Cost;

use crate::assignment::{self, AssignmentError, DenseInstance, Model};
use crate::degree::{DegreeStatistics, DegreeSummary};
use crate::spanning::{Forest, ForestError, Instance, checked_total};
use crate::triangles::TriangleCounts;
use crate::{Digraph, EdgeId, Graph, NodeId, Ratio, Sides, UnionFind, arborescence, components, cut, flow};

/// The most candidate edges an oracle agrees to enumerate. For
/// [`minimum_spanning_forest`], [`minimum_one_tree_weight`], [`maximum_weight_matching`]
/// and [`maximum_cardinality_matching`] a candidate is an edge that is neither a self-loop
/// nor infinite, for [`maximum_matching_size`] an edge that is not a
/// self-loop, and for [`simple_cycles`] any edge.
pub const MAX_EDGES: usize = 24;

/// The most nodes on either side that the assignment oracles agree to enumerate.
pub const MAX_ASSIGNMENT_NODES: u32 = 10;

/// The most nodes that [`minimum_cut`], [`global_minimum_cut`], [`vertex_connectivity`]
/// and [`directed_vertex_connectivity`] agree to enumerate the subsets of.
pub const MAX_CUT_NODES: u32 = 18;

/// The most nodes whose reachability [`strong_components`] agrees to compute.
pub const MAX_REACHABILITY_NODES: u32 = 64;

/// The most nodes that [`core_numbers`] agrees to enumerate the subsets of.
pub const MAX_CORE_NODES: u32 = 20;

/// The most nodes that [`chromatic_number`] agrees to enumerate the subsets of.
pub const MAX_CHROMATIC_NODES: u32 = 16;

/// The most nodes that [`is_chordal`], [`clique_number`] and [`independence_number`] agree
/// to enumerate the subsets of.
pub const MAX_INDUCED_NODES: u32 = 16;

/// The most nodes that [`treewidth`] agrees to enumerate the subsets of.
pub const MAX_TREEWIDTH_NODES: u32 = 16;

/// The most ways to choose an entering arc for every node that
/// [`minimum_arborescence_weight`] agrees to try.
pub const MAX_ARBORESCENCE_CHOICES: u64 = 1 << 22;

/// Finds the minimum spanning forest of `graph` by trying every set of candidate
/// edges of the right size, with the meaning of
/// [`spanning::minimum_spanning_forest`](crate::spanning::minimum_spanning_forest).
///
/// The sets are tried in lexicographic order of the (cost, edge id) tie rule, and
/// the first of equal totals is kept, so the two functions return the same edges.
/// The weight is a plain sum in that order rather than in id order, so with `f64`
/// it can differ from theirs by rounding.
///
/// Every candidate is summed before the search, which keeps each set's sum from
/// saturating. Unlike the algorithm, this returns
/// [`ForestError::Overflow`] if the sum of all candidates overflows, even when
/// the forest's total would fit.
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more
/// than [`MAX_EDGES`] candidates.
pub fn minimum_spanning_forest<C: Cost>(graph: &Graph, weights: &[C]) -> Result<Forest<C>, BruteForceError> {
    let instance = Instance::new(graph, weights)?;
    let mut candidates = instance.candidates();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    let cost = |edge: &EdgeId| weights[edge.index()];
    candidates.sort_unstable_by(|&first, &second| instance.edge_order(first, second));
    // Checked in the order the search sums, because `f64` rounding depends on it.
    checked_total(candidates.iter().map(cost)).ok_or(ForestError::Overflow)?;

    let costs: Vec<C> = candidates.iter().map(cost).collect();
    let (positions, weight) = cheapest_forest(&CompactEnds::new(graph, &candidates), &costs);
    let mut edges: Vec<EdgeId> = positions.iter().map(|&position| candidates[position]).collect();
    edges.sort_unstable();
    Ok(Forest { edges, weight })
}

/// Returns the positions and the total of the cheapest spanning forest, keeping
/// the first of equal totals in lexicographic order. `costs` is parallel to the
/// edges of `ends`.
fn cheapest_forest<C: Cost>(ends: &CompactEnds, costs: &[C]) -> (Vec<usize>, C) {
    let mut positions: Vec<usize> = (0..ends.forest_size()).collect();
    let mut best: Option<(Vec<usize>, C)> = None;
    loop {
        if ends.is_forest(&positions) {
            let total = positions
                .iter()
                .fold(C::ZERO, |sum, &position| sum.plus(costs[position]));
            if best.as_ref().is_none_or(|&(_, lowest)| total < lowest) {
                best = Some((positions.clone(), total));
            }
        }
        if !advance(&mut positions, costs.len()) {
            return best.expect("the edges contain a spanning forest of their own graph");
        }
    }
}

/// Moves `positions` to the next combination of `0..candidates` in lexicographic
/// order. Returns `false` after the last one.
fn advance(positions: &mut [usize], candidates: usize) -> bool {
    let size = positions.len();
    let Some(slot) = (0..size).rev().find(|&slot| positions[slot] < candidates - size + slot) else {
        return false;
    };
    let first = positions[slot] + 1;
    for (offset, position) in positions[slot..].iter_mut().enumerate() {
        *position = first + offset;
    }
    true
}

/// Finds the weight of a minimum 1-tree of `graph` for `special`, with the meaning of
/// [`spanning::minimum_one_tree`](crate::spanning::minimum_one_tree), by trying every
/// set of as many candidate edges as `graph` has nodes. A set is a 1-tree when exactly
/// two of its edges meet `special` and the others have no cycle. Returns `None` if no
/// set is.
///
/// As in [`minimum_spanning_forest`], every candidate is summed before the search, and
/// [`ForestError::Overflow`] reports a sum that overflows.
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more than
/// [`MAX_EDGES`] candidates. Panics if `special` is not a node of `graph`.
pub fn minimum_one_tree_weight<C: Cost>(
    graph: &Graph,
    weights: &[C],
    special: NodeId,
) -> Result<Option<C>, BruteForceError> {
    assert!(
        special.index() < graph.node_count() as usize,
        "the special node is in the graph"
    );
    let instance = Instance::new(graph, weights)?;
    let candidates = instance.candidates();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    let costs: Vec<C> = candidates.iter().map(|edge| weights[edge.index()]).collect();
    checked_total(costs.iter().copied()).ok_or(ForestError::Overflow)?;
    let size = graph.node_count() as usize;
    if candidates.len() < size {
        return Ok(None);
    }

    let meets_special: Vec<bool> = candidates
        .iter()
        .map(|&edge| graph.ends(edge).contains(&special))
        .collect();
    let ends = CompactEnds::new(graph, &candidates);
    let mut positions: Vec<usize> = (0..size).collect();
    let mut lowest: Option<C> = None;
    loop {
        let (at_special, others): (Vec<usize>, Vec<usize>) =
            positions.iter().partition(|&&position| meets_special[position]);
        if at_special.len() == 2 && ends.is_forest(&others) {
            let total = positions
                .iter()
                .fold(C::ZERO, |sum, &position| sum.plus(costs[position]));
            if lowest.is_none_or(|lowest| total < lowest) {
                lowest = Some(total);
            }
        }
        if !advance(&mut positions, candidates.len()) {
            return Ok(lowest);
        }
    }
}

/// Finds the size of a maximum matching of `graph`, which need not be bipartite,
/// by trying every set of disjoint edges. Self-loops are inert, so they never
/// count.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// assert_eq!(brute_force::maximum_matching_size(&triangle), Ok(1));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more
/// than [`MAX_EDGES`] candidates.
pub fn maximum_matching_size(graph: &Graph) -> Result<u32, BruteForceError> {
    let candidates: Vec<EdgeId> = (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| {
            let [first, second] = graph.ends(edge);
            first != second
        })
        .collect();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    Ok(largest_matching(&CompactEnds::new(graph, &candidates).ends, 0))
}

/// Returns the size of the largest matching among `ends` that avoids the nodes
/// set in `used`. At most [`MAX_EDGES`] edges touch at most 48 compact nodes, so
/// one bit per node fits, and the recursion is no deeper than the edges.
fn largest_matching(ends: &[[u32; 2]], used: u64) -> u32 {
    let Some((&[first, second], rest)) = ends.split_first() else {
        return 0;
    };
    let size_without_edge = largest_matching(rest, used);
    let edge_nodes = 1 << first | 1 << second;
    if used & edge_nodes != 0 {
        return size_without_edge;
    }
    size_without_edge.max(1 + largest_matching(rest, used | edge_nodes))
}

/// The best matching of an oracle's search, by the oracle's own measure.
#[derive(Debug, Clone, PartialEq)]
pub struct BestMatching<C> {
    /// The matched edges, in ascending id order.
    pub edges: Vec<EdgeId>,
    /// The total weight of `edges`.
    pub weight: C,
}

/// Finds a matching of greatest weight of `graph`, whatever its size, by trying every
/// set of disjoint candidate edges. Weights may be negative, so this can leave nodes
/// free that an edge could match. An infinite weight makes its edge absent, and
/// self-loops are inert.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
///
/// let matching = brute_force::maximum_weight_matching(&path, &[1, 10, 1])?;
///
/// assert_eq!(matching.edges, [EdgeId::new(1)]);
/// assert_eq!(matching.weight, 10);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Of several heaviest matchings this returns one, always the same for the same input.
/// The weight is a plain sum, so with `f64` it can differ from a solver's by rounding.
///
/// Every candidate is summed before the search, which keeps each set's sum from
/// saturating, so this returns [`ForestError::Overflow`] if that sum overflows, even when
/// the matching's total would fit. It returns [`BruteForceError::TooManyEdges`] without
/// searching if there are more than [`MAX_EDGES`] candidates.
pub fn maximum_weight_matching<C: Cost>(graph: &Graph, weights: &[C]) -> Result<BestMatching<C>, BruteForceError> {
    best_matching(graph, weights, |with, without| with.weight > without.weight)
}

/// Finds a heaviest matching among the largest matchings of `graph`, as
/// [`maximum_weight_matching`] does, with the same limits.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let path = Graph::from_edges(4, &[0, 1, 2], &[1, 2, 3])?;
///
/// let matching = brute_force::maximum_cardinality_matching(&path, &[1, 10, 1])?;
///
/// assert_eq!(matching.edges, [EdgeId::new(0), EdgeId::new(2)]);
/// assert_eq!(matching.weight, 2);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn maximum_cardinality_matching<C: Cost>(graph: &Graph, weights: &[C]) -> Result<BestMatching<C>, BruteForceError> {
    best_matching(graph, weights, |with, without| {
        with.size > without.size || (with.size == without.size && with.weight > without.weight)
    })
}

/// Finds a perfect matching of least weight of `graph`, by trying every set of disjoint
/// candidate edges, with the limits of [`maximum_weight_matching`]. Returns `None` if no
/// such set covers every node.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let cycle = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
///
/// let matching = brute_force::minimum_perfect_matching(&cycle, &[1, 3, 8, 4])?.unwrap();
///
/// assert_eq!(matching.edges, [EdgeId::new(1), EdgeId::new(3)]);
/// assert_eq!(matching.weight, 7);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn minimum_perfect_matching<C: Cost>(
    graph: &Graph,
    weights: &[C],
) -> Result<Option<BestMatching<C>>, BruteForceError> {
    let best = best_matching(graph, weights, |with, without| {
        with.size > without.size || (with.size == without.size && with.weight < without.weight)
    })?;
    Ok((2 * best.edges.len() == graph.node_count() as usize).then_some(best))
}

/// Returns the matching of the candidate edges that `is_better` prefers.
fn best_matching<C: Cost>(
    graph: &Graph,
    weights: &[C],
    is_better: fn(&PickedEdges<C>, &PickedEdges<C>) -> bool,
) -> Result<BestMatching<C>, BruteForceError> {
    let candidates = Instance::new(graph, weights)?.candidates();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    let costs: Vec<C> = candidates.iter().map(|edge| weights[edge.index()]).collect();
    // Checked in the order the search sums, because `f64` rounding depends on it.
    checked_total(costs.iter().rev().copied()).ok_or(ForestError::Overflow)?;

    let search = MatchingSearch {
        ends: &CompactEnds::new(graph, &candidates).ends,
        costs: &costs,
        is_better,
    };
    let best = search.best_from(0, 0);
    let is_picked = |position: &usize| best.positions >> position & 1 == 1;
    Ok(BestMatching {
        edges: (0..candidates.len())
            .filter(is_picked)
            .map(|position| candidates[position])
            .collect(),
        weight: best.weight,
    })
}

/// The search of [`best_matching`], over edges parallel to their costs.
struct MatchingSearch<'a, C> {
    ends: &'a [[u32; 2]],
    costs: &'a [C],
    is_better: fn(&PickedEdges<C>, &PickedEdges<C>) -> bool,
}

/// Some disjoint edges, with a bit per position.
struct PickedEdges<C> {
    positions: u32,
    size: u32,
    weight: C,
}

impl<C: Cost> MatchingSearch<'_, C> {
    /// Returns the best matching of the edges from `position` on that avoids the nodes
    /// set in `used`. At most [`MAX_EDGES`] edges touch at most 48 compact nodes, so one
    /// bit per node and per position fits, and the recursion is no deeper than the edges.
    fn best_from(&self, position: usize, used: u64) -> PickedEdges<C> {
        let Some(&[first, second]) = self.ends.get(position) else {
            return PickedEdges {
                positions: 0,
                size: 0,
                weight: C::ZERO,
            };
        };
        let without = self.best_from(position + 1, used);
        let edge_nodes = 1 << first | 1 << second;
        if used & edge_nodes != 0 {
            return without;
        }
        let rest = self.best_from(position + 1, used | edge_nodes);
        let with = PickedEdges {
            positions: rest.positions | 1 << position,
            size: rest.size + 1,
            weight: rest.weight.plus(self.costs[position]),
        };
        if (self.is_better)(&with, &without) {
            with
        } else {
            without
        }
    }
}

/// Finds the cost of a least-cost assignment of `graph`, with the meaning of
/// [`assignment::minimum_assignment`], by trying every way to give the nodes of the
/// smaller side distinct partners. Returns `None` if no complete assignment exists.
///
/// ```
/// use campion_graph::{Graph, Sides, brute_force};
///
/// let graph = Graph::from_edges(3, &[0, 0], &[1, 2])?;
/// let sides = Sides::new(&graph, vec![false, true, true])?;
///
/// assert_eq!(brute_force::assignment_cost(&graph, &sides, &[5, 1]), Ok(Some(1)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// The total is a plain sum in the order of the smaller side, so with `f64` it can
/// differ from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyNodes`] without searching if either side has
/// more than [`MAX_ASSIGNMENT_NODES`] nodes.
pub fn assignment_cost<C: Cost>(graph: &Graph, sides: &Sides, costs: &[C]) -> Result<Option<C>, BruteForceError> {
    lowest_assignment_cost(&assignment::Instance::new(graph, sides, costs)?)
}

/// Finds the cost of a least-cost assignment of a matrix, with the meaning of
/// [`assignment::dense_minimum_assignment`], as [`assignment_cost`] does.
pub fn dense_assignment_cost<C: Cost>(rows: u32, columns: u32, costs: &[C]) -> Result<Option<C>, BruteForceError> {
    lowest_assignment_cost(&DenseInstance::new(rows, columns, costs)?)
}

fn lowest_assignment_cost<C: Cost>(model: &impl Model<C>) -> Result<Option<C>, BruteForceError> {
    let [_, larger] = model.side_sizes();
    if larger > MAX_ASSIGNMENT_NODES {
        return Err(BruteForceError::TooManyNodes { nodes: larger });
    }
    Ok(cheapest_completion(&cheapest_choices(model), 0, C::ZERO))
}

/// Returns, per node of the smaller side, the lowest cost to each node of the larger
/// side, or `None` where they have no pair.
fn cheapest_choices<C: Cost>(model: &impl Model<C>) -> Vec<Vec<Option<C>>> {
    let (rows, columns): (Vec<NodeId>, Vec<NodeId>) = (0..model.node_count())
        .map(NodeId::new)
        .partition(|&node| model.is_on_smaller_side(node));
    let position = |side: &[NodeId], node| side.binary_search(&node).expect("every end is on its side");

    let mut choices = vec![vec![None; columns.len()]; rows.len()];
    for pair in model.pairs() {
        let [row, column] = pair.ends;
        let choice: &mut Option<C> = &mut choices[position(&rows, row)][position(&columns, column)];
        if choice.is_none_or(|lowest| pair.cost < lowest) {
            *choice = Some(pair.cost);
        }
    }
    choices
}

/// Returns the lowest `total` that gives each of `rows` a column outside `used`, or
/// `None` if they cannot all have one. At most [`MAX_ASSIGNMENT_NODES`] columns fit
/// the bits of `used`, and the recursion is no deeper than the rows.
fn cheapest_completion<C: Cost>(rows: &[Vec<Option<C>>], used: u32, total: C) -> Option<C> {
    let Some((row, rest)) = rows.split_first() else {
        return Some(total);
    };
    let mut lowest = None;
    for (column, &cost) in row.iter().enumerate() {
        let Some(cost) = cost.filter(|_| used & 1 << column == 0) else {
            continue;
        };
        let completed = cheapest_completion(rest, used | 1 << column, total.plus(cost));
        if let Some(completed) = completed.filter(|&completed| lowest.is_none_or(|lowest| completed < lowest)) {
            lowest = Some(completed);
        }
    }
    lowest
}

/// What [`minimum_cut`] found out about the minimum s-t cuts of a network.
#[derive(Debug, Clone, PartialEq)]
pub struct CutSummary<C> {
    /// The value of a minimum cut.
    pub value: C,
    /// Per node, whether it is on the source side of every minimum cut.
    pub closest_to_source: Vec<bool>,
    /// Per node, whether it is on the source side of some minimum cut.
    pub closest_to_sink: Vec<bool>,
    /// How many sets of nodes give a minimum cut.
    pub count: u64,
}

/// Finds the minimum s-t cuts of `instance`, with the meaning of [`flow`], by trying
/// every set of nodes that holds the source and not the sink. Returns `None` if every
/// such set is crossed by an infinite edge.
///
/// ```
/// use campion_graph::flow::Instance;
/// use campion_graph::{Digraph, NodeId, brute_force};
///
/// let graph = Digraph::from_edges(3, &[0, 1], &[1, 2])?;
/// let instance = Instance::directed(&graph, &[4, 2], NodeId::new(0), NodeId::new(2))?;
///
/// let summary = brute_force::minimum_cut(&instance)?.unwrap();
/// assert_eq!(summary.value, 2);
/// assert_eq!(summary.count, 1);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A value is a plain sum in ascending id order, so with `f64` two sets that the
/// solver sees as tied can differ here by rounding.
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn minimum_cut<C: Cost>(instance: &flow::Instance<'_, C>) -> Result<Option<CutSummary<C>>, BruteForceError> {
    let nodes = instance.node_count();
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let (source, sink) = (1 << instance.source().index(), 1 << instance.sink().index());
    let mut lowest: Option<TiedCuts<C>> = None;
    for side in (0..1 << nodes).filter(|side| side & source != 0 && side & sink == 0) {
        let value = crossing_capacity(instance, side);
        if value.is_infinite() {
            continue;
        }
        match &mut lowest {
            Some(tied) if value == tied.value => tied.add(side),
            Some(tied) if value > tied.value => {}
            _ => lowest = Some(TiedCuts::new(value, side)),
        }
    }
    Ok(lowest.map(|tied| tied.into_summary(nodes)))
}

/// Returns the total capacity of the edges that cross `side`, which holds a bit per
/// node, and that is infinite if an infinite edge crosses. This sums for itself, so
/// that a defect in the flow checker cannot hide here too.
fn crossing_capacity<C: Cost>(instance: &flow::Instance<'_, C>, side: u32) -> C {
    let is_inside = |node: NodeId| side >> node.index() & 1 == 1;
    let mut total = C::ZERO;
    for (&[first, second], &capacity) in zip(instance.edges(), instance.capacities()) {
        let leaves = is_inside(first) && !is_inside(second);
        let enters = is_inside(second) && !is_inside(first);
        if leaves || (enters && !instance.is_directed()) {
            total = total.plus(capacity);
        }
    }
    total
}

/// Finds the value of a global minimum cut of `instance`, with the meaning of [`cut`],
/// by trying every set of nodes that leaves node 0 out. Returns `None` if every such
/// set is crossed by an infinite edge.
///
/// ```
/// use campion_graph::cut::Instance;
/// use campion_graph::{Graph, brute_force};
///
/// let path = Graph::from_edges(3, &[0, 1], &[1, 2])?;
/// let instance = Instance::new(&path, &[4, 2])?;
///
/// assert_eq!(brute_force::global_minimum_cut(&instance), Ok(Some(2)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A value is a plain sum in ascending id order, so with `f64` the lowest can differ
/// from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn global_minimum_cut<C: Cost>(instance: &cut::Instance<'_, C>) -> Result<Option<C>, BruteForceError> {
    let nodes = instance.node_count();
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let mut lowest = None;
    for side in (1..1 << nodes).filter(|side| side & 1 == 0) {
        let value = crossing_weight(instance, side);
        if !value.is_infinite() && lowest.is_none_or(|lowest| value < lowest) {
            lowest = Some(value);
        }
    }
    Ok(lowest)
}

/// Returns the total weight of the edges that cross `side`, which holds a bit per node,
/// and that is infinite if an infinite edge crosses. This sums for itself, so that a
/// defect in the cut checker cannot hide here too.
fn crossing_weight<C: Cost>(instance: &cut::Instance<'_, C>, side: u32) -> C {
    let is_inside = |node: NodeId| side >> node.index() & 1 == 1;
    let mut total = C::ZERO;
    for (&[first, second], &weight) in zip(instance.edges(), instance.weights()) {
        if is_inside(first) != is_inside(second) {
            total = total.plus(weight);
        }
    }
    total
}

/// Finds the connectivity of `graph`, with the meaning of
/// [`connectivity`](crate::connectivity#vertex-connectivity), by trying every set of nodes
/// to remove.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
///
/// assert_eq!(brute_force::vertex_connectivity(&square), Ok(2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyCutNodes`] without searching if there are more
/// than [`MAX_CUT_NODES`] nodes.
pub fn vertex_connectivity(graph: &Graph) -> Result<u32, BruteForceError> {
    let reversed = graph.edges().iter().map(|&[first, second]| [second, first]);
    let arcs: Vec<[NodeId; 2]> = graph.edges().iter().copied().chain(reversed).collect();
    fewest_removed_nodes(graph.node_count(), &arcs)
}

/// Finds the connectivity of `graph`, as [`vertex_connectivity`] does. Removal must leave
/// a graph that is not strongly connected.
pub fn directed_vertex_connectivity(graph: &Digraph) -> Result<u32, BruteForceError> {
    fewest_removed_nodes(graph.node_count(), graph.edges())
}

/// Lists, in ascending order, the bridges of `graph`, with the meaning of
/// [`biconnectivity`](crate::biconnectivity), by removing each edge in turn and asking
/// whether its ends are still joined.
pub fn bridges(graph: &Graph) -> Vec<EdgeId> {
    (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| {
            let [first, second] = graph.ends(edge);
            let mut joined = joined_without(graph, Some(edge), None);
            joined.find(first) != joined.find(second)
        })
        .collect()
}

/// Lists, in ascending order, the cut vertices of `graph`, with the meaning of
/// [`biconnectivity`](crate::biconnectivity), by removing each node in turn and asking
/// whether its other neighbours are still joined.
pub fn cut_vertices(graph: &Graph) -> Vec<NodeId> {
    (0..graph.node_count())
        .map(NodeId::new)
        .filter(|&node| {
            let mut joined = joined_without(graph, None, Some(node));
            let mut neighbours = graph.neighbours(node).iter().filter(|&&neighbour| neighbour != node);
            let Some(&first) = neighbours.next() else {
                return false;
            };
            let first_set = joined.find(first);
            neighbours.any(|&neighbour| joined.find(neighbour) != first_set)
        })
        .collect()
}

/// Labels each edge of `graph` with its block, numbered as
/// [`biconnectivity`](crate::biconnectivity) numbers them, and each self-loop `None`. Two
/// edges share a block when removing no single node separates what remains of them, which
/// this tries for every node.
pub fn block_labels(graph: &Graph) -> Vec<Option<u32>> {
    let mut joined_without_node: Vec<UnionFind> = (0..graph.node_count())
        .map(|node| joined_without(graph, None, Some(NodeId::new(node))))
        .collect();
    let mut shares_block = |edge: EdgeId, other: EdgeId| {
        (0..graph.node_count()).map(NodeId::new).all(|removed| {
            let kept_end = |edge: EdgeId| match graph.ends(edge) {
                [first, second] if first == removed => second,
                [first, _] => first,
            };
            let joined = &mut joined_without_node[removed.index()];
            joined.find(kept_end(edge)) == joined.find(kept_end(other))
        })
    };
    let mut labels: Vec<Option<u32>> = vec![None; graph.edge_count() as usize];
    let mut count = 0;
    for edge in (0..graph.edge_count()).map(EdgeId::new) {
        let [first, second] = graph.ends(edge);
        if first == second {
            continue;
        }
        let earlier =
            (0..edge.index()).find(|&other| labels[other].is_some() && shares_block(edge, EdgeId::new(other as u32)));
        labels[edge.index()] = Some(match earlier {
            Some(other) => labels[other].expect("only labelled edges are compared"),
            None => {
                count += 1;
                count - 1
            }
        });
    }
    labels
}

/// Labels each node of `graph` with its 2-edge-connected component, numbered as
/// [`biconnectivity`](crate::biconnectivity) numbers them. Two nodes share a component
/// when they stay joined after removing any single edge, which this tries for every edge.
pub fn two_edge_component_labels(graph: &Graph) -> Vec<u32> {
    let mut joined_without_edge: Vec<UnionFind> = (0..graph.edge_count())
        .map(|edge| joined_without(graph, Some(EdgeId::new(edge)), None))
        .collect();
    let mut joined = joined_without(graph, None, None);
    let mut labels = vec![0; graph.node_count() as usize];
    let mut count = 0;
    for node in (0..graph.node_count()).map(NodeId::new) {
        let mut stays_joined = |other: NodeId| {
            joined.find(node) == joined.find(other)
                && joined_without_edge
                    .iter_mut()
                    .all(|sets| sets.find(node) == sets.find(other))
        };
        labels[node.index()] = match (0..node.index()).find(|&other| stays_joined(NodeId::new(other as u32))) {
            Some(other) => labels[other],
            None => {
                count += 1;
                count - 1
            }
        };
    }
    labels
}

/// Joins the ends of each edge of `graph` but `removed_edge` and those touching
/// `removed_node`.
fn joined_without(graph: &Graph, removed_edge: Option<EdgeId>, removed_node: Option<NodeId>) -> UnionFind {
    let mut joined = UnionFind::new(graph.node_count());
    for (edge, &[first, second]) in (0..).map(EdgeId::new).zip(graph.edges()) {
        let touches_removed = removed_node.is_some_and(|node| node == first || node == second);
        if Some(edge) != removed_edge && !touches_removed {
            joined.union(first, second);
        }
    }
    joined
}

/// Labels each node of `graph` with its strongly connected component, from the closure
/// of the reachability relation by Warshall's algorithm. Two nodes share a label exactly
/// when each reaches the other. Labels count from zero in order of each component's
/// smallest node, which differs from the numbering of [`scc`](crate::scc).
///
/// Returns [`BruteForceError::TooManyReachabilityNodes`] without searching if there are
/// more than [`MAX_REACHABILITY_NODES`] nodes.
pub fn strong_components(graph: &Digraph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_REACHABILITY_NODES {
        return Err(BruteForceError::TooManyReachabilityNodes { nodes });
    }
    // Bit `b` of a node's entry says that the node reaches node `b`.
    let mut reaches: Vec<u64> = (0..nodes).map(|node| 1 << node).collect();
    for &[source, target] in graph.edges() {
        reaches[source.index()] |= 1 << target.index();
    }
    for middle in 0..nodes as usize {
        for node in 0..nodes as usize {
            if reaches[node] >> middle & 1 == 1 {
                reaches[node] |= reaches[middle];
            }
        }
    }

    let mut labels = vec![0; nodes as usize];
    let mut count = 0;
    for node in 0..nodes as usize {
        let is_mutual = |&earlier: &usize| reaches[node] >> earlier & 1 == 1 && reaches[earlier] >> node & 1 == 1;
        labels[node] = match (0..node).find(is_mutual) {
            Some(earlier) => labels[earlier],
            None => {
                count += 1;
                count - 1
            }
        };
    }
    Ok(labels)
}

/// Finds the core number of each node of `graph`, with the meaning of
/// [`degeneracy`](crate::degeneracy#degree), by trying every set of nodes: a node's core
/// number is the largest minimum degree of a subgraph that the set induces and that holds
/// the node.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// // A triangle with a pendant node 3 on node 0.
/// let graph = Graph::from_edges(4, &[0, 1, 2, 0], &[1, 2, 0, 3])?;
///
/// assert_eq!(brute_force::core_numbers(&graph), Ok(vec![2, 2, 2, 1]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyCoreNodes`] without searching if there are more than
/// [`MAX_CORE_NODES`] nodes.
pub fn core_numbers(graph: &Graph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_CORE_NODES {
        return Err(BruteForceError::TooManyCoreNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let members = |set: u32| (0..nodes as usize).filter(move |&node| set >> node & 1 == 1);
    let mut core_numbers = vec![0; nodes as usize];
    for set in 1..1_u64 << nodes {
        let set = set as u32;
        let minimum_degree = members(set)
            .map(|node| (adjacent[node] & set).count_ones())
            .min()
            .expect("a set from one up has a member");
        for node in members(set) {
            core_numbers[node] = core_numbers[node].max(minimum_degree);
        }
    }
    Ok(core_numbers)
}

/// Finds the chromatic number of `graph`, the fewest colours in which no edge joins two
/// nodes of one colour, with the meaning of [`colouring`](crate::colouring#neighbours):
/// a self-loop is inert. It tries every set of nodes: the fewest colours for a set is one
/// more than the fewest for what remains after taking out an independent subset that holds
/// the set's lowest node.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// // A five-cycle needs three colours.
/// let graph = Graph::from_edges(5, &[0, 1, 2, 3, 4], &[1, 2, 3, 4, 0])?;
///
/// assert_eq!(brute_force::chromatic_number(&graph), Ok(3));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyChromaticNodes`] without searching if there are more
/// than [`MAX_CHROMATIC_NODES`] nodes.
pub fn chromatic_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_CHROMATIC_NODES {
        return Err(BruteForceError::TooManyChromaticNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let sets = 1_usize << nodes;
    // Whether no edge joins two nodes of the set: the set without its lowest node is
    // independent, and the lowest node is joined to none of the rest.
    let mut independent = vec![true; sets];
    for set in 1..sets {
        let lowest = set.trailing_zeros() as usize;
        let rest = set & (set - 1);
        independent[set] = independent[rest] && adjacent[lowest] as usize & rest == 0;
    }
    let mut fewest = vec![0_u32; sets];
    for set in 1..sets {
        let lowest = set & set.wrapping_neg();
        let rest = set ^ lowest;
        let mut best = u32::MAX;
        // Every subset of `rest`, from `rest` itself down to the empty set.
        let mut subset = rest;
        loop {
            let class = subset | lowest;
            if independent[class] {
                best = best.min(fewest[set ^ class] + 1);
            }
            if subset == 0 {
                break;
            }
            subset = (subset - 1) & rest;
        }
        fewest[set] = best;
    }
    Ok(fewest[sets - 1])
}

/// Decides whether `graph` is chordal, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of four or more nodes for
/// a chordless cycle: a connected set in which each node is joined to exactly two others.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// assert_eq!(brute_force::is_chordal(&square), Ok(false));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn is_chordal(graph: &Graph) -> Result<bool, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    let induces_cycle = |set: u32| {
        let mut members = (0..adjacent.len()).filter(|&node| set >> node & 1 == 1);
        members.all(|node| (adjacent[node] & set).count_ones() == 2) && is_connected(&adjacent, set)
    };
    Ok(!(1..1_u32 << adjacent.len()).any(|set| set.count_ones() >= 4 && induces_cycle(set)))
}

/// Finds the most nodes of `graph` that are all joined to each other, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of nodes.
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn clique_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    Ok(largest_set(&adjacent, |node, rest| rest & !adjacent[node] == 0))
}

/// Finds the most nodes of `graph` of which no two are joined, with the meaning of
/// [`chordal`](crate::chordal#neighbours), by trying every set of nodes.
///
/// Returns [`BruteForceError::TooManyInducedNodes`] without searching if there are more
/// than [`MAX_INDUCED_NODES`] nodes.
pub fn independence_number(graph: &Graph) -> Result<u32, BruteForceError> {
    let adjacent = induced_adjacency_masks(graph)?;
    Ok(largest_set(&adjacent, |node, rest| rest & adjacent[node] == 0))
}

/// Finds the treewidth of `graph`, with the meaning of
/// [`tree_decomposition`](crate::tree_decomposition#neighbours), as the least width over
/// all elimination orders. It finds, for every set of nodes, the least width of
/// eliminating that set first: the best choice of its last node, which in the fill graph
/// is joined to the nodes outside the set that it reaches through the set.
///
/// ```
/// use campion_graph::{Graph, brute_force};
///
/// let square = Graph::from_edges(4, &[0, 1, 2, 3], &[1, 2, 3, 0])?;
/// assert_eq!(brute_force::treewidth(&square), Ok(2));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyTreewidthNodes`] without searching if there are more
/// than [`MAX_TREEWIDTH_NODES`] nodes.
pub fn treewidth(graph: &Graph) -> Result<u32, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_TREEWIDTH_NODES {
        return Err(BruteForceError::TooManyTreewidthNodes { nodes });
    }
    let adjacent = adjacency_masks(graph);
    let sets = 1_usize << adjacent.len();
    let mut least_width = vec![0; sets];
    for set in 1..sets {
        let set = set as u32;
        let members = (0..adjacent.len()).filter(|&node| set >> node & 1 == 1);
        let width_ending_with = |node: usize| {
            let earlier = set & !(1 << node);
            least_width[earlier as usize].max(fill_degree(&adjacent, earlier, node))
        };
        least_width[set as usize] = members.map(width_ending_with).min().expect("the set is not empty");
    }
    Ok(least_width[sets - 1])
}

/// Returns the degree of `node` in the fill graph when it is eliminated right after the
/// nodes of `eliminated`: the nodes outside `eliminated` that it reaches through it.
fn fill_degree(adjacent: &[u32], eliminated: u32, node: usize) -> u32 {
    let start = 1 << node;
    let mut reached = start;
    loop {
        let through = reached & (eliminated | start);
        let grown = (0..adjacent.len())
            .filter(|&member| through >> member & 1 == 1)
            .fold(reached, |grown, member| grown | adjacent[member]);
        if grown == reached {
            return (reached & !eliminated & !start).count_ones();
        }
        reached = grown;
    }
}

/// Returns [`adjacency_masks`] for a graph of at most [`MAX_INDUCED_NODES`] nodes.
fn induced_adjacency_masks(graph: &Graph) -> Result<Vec<u32>, BruteForceError> {
    let nodes = graph.node_count();
    if nodes > MAX_INDUCED_NODES {
        return Err(BruteForceError::TooManyInducedNodes { nodes });
    }
    Ok(adjacency_masks(graph))
}

/// Returns the size of the largest set of nodes in which each node fits with the members
/// above it, as `fits(node, members_above)` says.
fn largest_set(adjacent: &[u32], fits: impl Fn(usize, u32) -> bool) -> u32 {
    let sets = 1_usize << adjacent.len();
    let mut accepted = vec![true; sets];
    let mut largest = 0;
    for set in 1..sets {
        let lowest = set.trailing_zeros() as usize;
        let rest = (set & (set - 1)) as u32;
        accepted[set] = accepted[rest as usize] && fits(lowest, rest);
        if accepted[set] {
            largest = largest.max(set.count_ones());
        }
    }
    largest
}

/// Returns whether the nodes of `set`, which is not empty, are connected among
/// themselves.
fn is_connected(adjacent: &[u32], set: u32) -> bool {
    let mut reached = set & set.wrapping_neg();
    loop {
        let grown = (0..adjacent.len())
            .filter(|&node| reached >> node & 1 == 1)
            .fold(reached, |grown, node| grown | adjacent[node] & set);
        if grown == reached {
            return reached == set;
        }
        reached = grown;
    }
}

/// Returns per node a mask in which bit `b` says that the node and node `b` are joined,
/// for a graph of at most 32 nodes. A self-loop sets no bit, and a parallel edge sets one
/// bit twice.
fn adjacency_masks(graph: &Graph) -> Vec<u32> {
    let mut adjacent = vec![0_u32; graph.node_count() as usize];
    for &[first, second] in graph.edges() {
        if first != second {
            adjacent[first.index()] |= 1 << second.index();
            adjacent[second.index()] |= 1 << first.index();
        }
    }
    adjacent
}

/// Lists the simple cycles of `graph`, with the meaning of
/// [`cycles`](crate::cycles), by trying every set of edges and keeping those that form
/// one closed walk with no repeated node. Each cycle starts with the edge that leaves
/// its lowest node, as there, but the cycles come in a different order.
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more than
/// [`MAX_EDGES`] edges.
pub fn simple_cycles(graph: &Digraph) -> Result<Vec<Vec<EdgeId>>, BruteForceError> {
    let edges = graph.edge_count() as usize;
    if edges > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges { edges });
    }
    Ok((1..1u32 << edges).filter_map(|set| cycle_of(graph, set)).collect())
}

/// Returns the edges of bit set `set` in cycle order from its lowest node, if they form
/// one simple cycle: every node they touch has one of them leaving it and one entering
/// it, and a walk from the lowest node takes all of them before it returns.
fn cycle_of(graph: &Digraph, set: u32) -> Option<Vec<EdgeId>> {
    let members: Vec<EdgeId> = (0..graph.edge_count())
        .filter(|&edge| set >> edge & 1 == 1)
        .map(EdgeId::new)
        .collect();
    let mut leaving = vec![None; graph.node_count() as usize];
    let mut entering = vec![0u32; graph.node_count() as usize];
    for &edge in &members {
        let [source, target] = graph.ends(edge);
        if leaving[source.index()].replace(edge).is_some() {
            return None;
        }
        entering[target.index()] += 1;
    }
    let is_balanced = |node: usize| u32::from(leaving[node].is_some()) == entering[node];
    if !(0..leaving.len()).all(is_balanced) {
        return None;
    }
    let lowest = (members.iter().map(|&edge| graph.ends(edge)[0]).min()).expect("the set is not empty");
    let mut walk = Vec::new();
    let mut node = lowest;
    loop {
        let edge = leaving[node.index()].expect("every touched node has an edge leaving it");
        walk.push(edge);
        node = graph.ends(edge)[1];
        if node == lowest {
            break;
        }
    }
    (walk.len() == members.len()).then_some(walk)
}

/// Finds the weight of a minimum arborescence of `instance`, with the meaning of
/// [`arborescence`], by trying every way to give each node but the root a usable arc
/// entering it, and keeping those that lead every node back to the root. Returns `None`
/// if no arborescence exists.
///
/// ```
/// use campion_graph::arborescence::Instance;
/// use campion_graph::{Digraph, NodeId, brute_force};
///
/// let graph = Digraph::from_edges(3, &[0, 1, 2, 0], &[1, 2, 1, 2])?;
/// let weights = [4, 1, 1, 9];
/// let instance = Instance::new(&graph, &weights, NodeId::new(0))?;
///
/// assert_eq!(brute_force::minimum_arborescence_weight(&instance), Ok(Some(5)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// A total is a plain sum in ascending node order, so with `f64` the lowest can differ from
/// the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyArborescenceChoices`] without searching if there are
/// more than [`MAX_ARBORESCENCE_CHOICES`] ways to choose.
pub fn minimum_arborescence_weight<C: Cost>(
    instance: &arborescence::Instance<'_, C>,
) -> Result<Option<C>, BruteForceError> {
    let (graph, weights, root) = (instance.graph(), instance.weights(), instance.root().index());
    let mut entering = vec![Vec::new(); graph.node_count() as usize];
    for edge in (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| instance.is_usable(edge))
    {
        let [tail, head] = graph.ends(edge);
        entering[head.index()].push(EnteringArc {
            tail: tail.index(),
            weight: weights[edge.index()],
        });
    }
    let choosing = |node: &usize| *node != root;
    let nodes: Vec<usize> = (0..entering.len()).filter(choosing).collect();
    if nodes.iter().any(|&node| entering[node].is_empty()) {
        return Ok(None);
    }
    let choices = nodes.iter().fold(1, |product: u64, &node| {
        product.saturating_mul(entering[node].len() as u64)
    });
    if choices > MAX_ARBORESCENCE_CHOICES {
        return Err(BruteForceError::TooManyArborescenceChoices { choices });
    }

    let mut positions = vec![0; entering.len()];
    let mut lowest = None;
    loop {
        let parent = |node: usize| {
            if node == root {
                root
            } else {
                entering[node][positions[node]].tail
            }
        };
        if (0..entering.len()).all(|node| leads_to(root, node, entering.len(), parent)) {
            let chosen = nodes.iter().map(|&node| entering[node][positions[node]].weight);
            let total = chosen.fold(C::ZERO, |sum, weight| sum.plus(weight));
            if lowest.is_none_or(|lowest| total < lowest) {
                lowest = Some(total);
            }
        }
        if !advance_choices(&mut positions, &nodes, &entering) {
            return Ok(lowest);
        }
    }
}

/// An arc entering a node, which is one choice of [`minimum_arborescence_weight`].
#[derive(Clone)]
struct EnteringArc<C> {
    tail: usize,
    weight: C,
}

/// Returns whether `steps` moves along `parent` lead from `node` to `root`.
fn leads_to(root: usize, node: usize, steps: usize, parent: impl Fn(usize) -> usize) -> bool {
    let mut current = node;
    for _ in 0..steps {
        current = parent(current);
    }
    current == root
}

/// Moves `positions` to the next way to choose an entry of `entering` for each of `nodes`,
/// counting like an odometer. Returns `false` after the last one.
fn advance_choices<C>(positions: &mut [usize], nodes: &[usize], entering: &[Vec<EnteringArc<C>>]) -> bool {
    for &node in nodes {
        positions[node] += 1;
        if positions[node] < entering[node].len() {
            return true;
        }
        positions[node] = 0;
    }
    false
}

/// Returns the size of the smallest set of nodes whose removal leaves at most one node,
/// or two with no way from one to the other along `arcs`.
fn fewest_removed_nodes(nodes: u32, arcs: &[[NodeId; 2]]) -> Result<u32, BruteForceError> {
    if nodes > MAX_CUT_NODES {
        return Err(BruteForceError::TooManyCutNodes { nodes });
    }
    let mut successors = vec![0_u32; nodes as usize];
    for &[tail, head] in arcs {
        successors[tail.index()] |= 1 << head.index();
    }
    let all: u32 = (1 << nodes) - 1;
    let separates = |removed: &u32| {
        let kept = all & !removed;
        kept.count_ones() <= 1
            || (0..nodes).any(|node| kept >> node & 1 == 1 && reached(&successors, kept, node) != kept)
    };
    let fewest = (0..=all).filter(separates).map(u32::count_ones).min();
    Ok(fewest.expect("removing every node leaves at most one"))
}

/// Returns the nodes of `kept` that `start` reaches through `kept`, with a bit per node.
fn reached(successors: &[u32], kept: u32, start: u32) -> u32 {
    let mut seen = 1 << start;
    loop {
        let grown = (0..successors.len())
            .filter(|&node| seen >> node & 1 == 1)
            .fold(seen, |set, node| set | successors[node] & kept);
        if grown == seen {
            return seen;
        }
        seen = grown;
    }
}

/// The cuts of the lowest value so far, with a bit per node in each set.
struct TiedCuts<C> {
    value: C,
    intersection: u32,
    union: u32,
    count: u64,
}

impl<C: Cost> TiedCuts<C> {
    fn new(value: C, side: u32) -> Self {
        Self {
            value,
            intersection: side,
            union: side,
            count: 1,
        }
    }

    fn add(&mut self, side: u32) {
        self.intersection &= side;
        self.union |= side;
        self.count += 1;
    }

    fn into_summary(self, nodes: u32) -> CutSummary<C> {
        let flags = |set: u32| (0..nodes).map(|node| set >> node & 1 == 1).collect();
        CutSummary {
            value: self.value,
            closest_to_source: flags(self.intersection),
            closest_to_sink: flags(self.union),
            count: self.count,
        }
    }
}

/// The ends of the candidate edges, with the nodes they touch numbered from zero.
/// The cost of the search then depends on the edges alone, however many isolated
/// nodes the graph has.
struct CompactEnds {
    ends: Vec<[u32; 2]>,
    node_count: u32,
}

impl CompactEnds {
    fn new(graph: &Graph, candidates: &[EdgeId]) -> Self {
        let mut touched: Vec<NodeId> = candidates.iter().flat_map(|&edge| graph.ends(edge)).collect();
        touched.sort_unstable();
        touched.dedup();
        let compact = |node| touched.binary_search(&node).expect("every end was collected") as u32;
        Self {
            ends: candidates.iter().map(|&edge| graph.ends(edge).map(compact)).collect(),
            node_count: touched.len() as u32,
        }
    }

    /// Returns how many edges a spanning forest of these edges has.
    fn forest_size(&self) -> usize {
        let (sources, targets): (Vec<u32>, Vec<u32>) = self.ends.iter().map(|&[first, second]| (first, second)).unzip();
        let graph = Graph::from_edges(self.node_count, &sources, &targets).expect("the ends come from a graph");
        (self.node_count - components(&graph).count) as usize
    }

    /// Returns whether the edges at `positions` have no cycle. This relabels
    /// nodes rather than using [`UnionFind`](crate::UnionFind), so that the
    /// oracle shares nothing with the algorithm it tests.
    fn is_forest(&self, positions: &[usize]) -> bool {
        let mut labels: Vec<u32> = (0..self.node_count).collect();
        for &position in positions {
            let [first, second] = self.ends[position].map(|node| labels[node as usize]);
            if first == second {
                return false;
            }
            for label in &mut labels {
                if *label == second {
                    *label = first;
                }
            }
        }
        true
    }
}

/// Each node's neighbours in the simple graph underneath `graph`, with the meaning of
/// [`SimpleGraph`](crate::SimpleGraph): a map from each neighbour other than the node
/// itself to the ascending ids of the edges that join them. It looks at every edge.
pub fn simple_adjacency(graph: &Graph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let both_ways = graph
        .edges()
        .iter()
        .flat_map(|&[first, second]| [[first, second], [second, first]]);
    let edges = (0..graph.edge_count()).flat_map(|edge| [EdgeId::new(edge); 2]);
    adjacency_of(graph.node_count(), zip(both_ways, edges))
}

/// Each node's successors in the simple digraph underneath `graph`, as
/// [`simple_adjacency`] gives neighbours, with the meaning of
/// [`SimpleDigraph`](crate::SimpleDigraph).
pub fn simple_out_adjacency(graph: &Digraph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let edges = (0..graph.edge_count()).map(EdgeId::new);
    adjacency_of(graph.node_count(), zip(graph.edges().iter().copied(), edges))
}

/// Each node's predecessors in the simple digraph underneath `graph`, as
/// [`simple_adjacency`] gives neighbours.
pub fn simple_in_adjacency(graph: &Digraph) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let reversed = graph.edges().iter().map(|&[source, target]| [target, source]);
    let edges = (0..graph.edge_count()).map(EdgeId::new);
    adjacency_of(graph.node_count(), zip(reversed, edges))
}

/// Gathers the ids of the links from each node to each other node. A link is the ordered
/// ends of an edge, and its id; links come in ascending id order.
fn adjacency_of(
    node_count: u32,
    links: impl Iterator<Item = ([NodeId; 2], EdgeId)>,
) -> Vec<BTreeMap<NodeId, Vec<EdgeId>>> {
    let mut adjacency = vec![BTreeMap::new(); node_count as usize];
    for ([from, to], edge) in links.filter(|([from, to], _)| from != to) {
        adjacency[from.index()].entry(to).or_insert_with(Vec::new).push(edge);
    }
    adjacency
}

/// Finds the degree statistics of `graph`, with the meaning of
/// [`degree::statistics`](crate::degree::statistics), from [`simple_adjacency`], counting
/// the nodes of each degree one degree at a time.
pub fn degree_statistics(graph: &Graph) -> DegreeStatistics {
    statistics_of_degrees(simple_adjacency(graph).iter().map(BTreeMap::len).collect())
}

/// Finds the statistics of the out-degrees of `graph`, as [`degree_statistics`] does.
pub fn out_degree_statistics(graph: &Digraph) -> DegreeStatistics {
    statistics_of_degrees(simple_out_adjacency(graph).iter().map(BTreeMap::len).collect())
}

/// Finds the statistics of the in-degrees of `graph`, as [`degree_statistics`] does.
pub fn in_degree_statistics(graph: &Digraph) -> DegreeStatistics {
    statistics_of_degrees(simple_in_adjacency(graph).iter().map(BTreeMap::len).collect())
}

fn statistics_of_degrees(degrees: Vec<usize>) -> DegreeStatistics {
    let (minimum, maximum) = (degrees.iter().min().copied(), degrees.iter().max().copied());
    let histogram = maximum.map_or(Vec::new(), |maximum| {
        let count_of = |degree| degrees.iter().filter(|&&other| other == degree).count() as u32;
        (0..=maximum).map(count_of).collect()
    });
    let summary = minimum.zip(maximum).map(|(minimum, maximum)| DegreeSummary {
        minimum: minimum as u32,
        maximum: maximum as u32,
        mean: Ratio::new(degrees.iter().sum::<usize>() as i128, degrees.len() as i128).expect("there is a node"),
    });
    DegreeStatistics {
        degrees: degrees.iter().map(|&degree| degree as u32).collect(),
        histogram,
        summary,
    }
}

/// Finds the degree assortativity of `graph`, with the meaning of
/// [`degree::assortativity`](crate::degree::assortativity), as the Pearson correlation
/// `(N·Σxy − Σx·Σy) / √((N·Σx² − (Σx)²)(N·Σy² − (Σy)²))` of the `N` pairs `(x, y)` of
/// degrees at the tail and the head of each orientation of each edge of
/// [`simple_adjacency`]. The pairs are symmetric, so the two factors under the root are
/// equal and the root is exact. Returns `None` where the correlation divides by zero.
///
/// It computes in plain `i128`, which no graph small enough for an oracle overflows.
pub fn degree_assortativity(graph: &Graph) -> Option<Ratio> {
    let adjacency = simple_adjacency(graph);
    let degree = |node: usize| adjacency[node].len() as i128;
    let pairs: Vec<(i128, i128)> = (adjacency.iter().enumerate())
        .flat_map(|(tail, heads)| heads.keys().map(move |head| (tail, head.index())))
        .map(|(tail, head)| (degree(tail), degree(head)))
        .collect();
    let count = pairs.len() as i128;
    let sum_x: i128 = pairs.iter().map(|&(x, _)| x).sum();
    let sum_y: i128 = pairs.iter().map(|&(_, y)| y).sum();
    let sum_xy: i128 = pairs.iter().map(|&(x, y)| x * y).sum();
    let sum_xx: i128 = pairs.iter().map(|&(x, _)| x * x).sum();
    Ratio::new(count * sum_xy - sum_x * sum_y, count * sum_xx - sum_x * sum_x)
}

/// Counts the triangles of `graph`, with the meaning of
/// [`triangles::count`](crate::triangles::count), by trying every triple of nodes in
/// [`simple_adjacency`]. It takes O(n³) time.
pub fn triangle_counts(graph: &Graph) -> TriangleCounts {
    let adjacency = simple_adjacency(graph);
    let adjacent = |first: usize, second: usize| adjacency[first].contains_key(&NodeId::new(second as u32));
    let nodes = graph.node_count() as usize;
    let mut per_node = vec![0; nodes];
    let mut total = 0;
    for first in 0..nodes {
        for second in first + 1..nodes {
            for third in second + 1..nodes {
                if adjacent(first, second) && adjacent(second, third) && adjacent(first, third) {
                    for node in [first, second, third] {
                        per_node[node] += 1;
                    }
                    total += 1;
                }
            }
        }
    }
    TriangleCounts { per_node, total }
}

/// Finds each node's local clustering coefficient, with the meaning of
/// [`triangles::clustering`](crate::triangles::clustering): of every pair of distinct
/// neighbours in [`simple_adjacency`], the fraction that are adjacent, or zero for a
/// node with fewer than two neighbours.
pub fn local_clustering(graph: &Graph) -> Vec<Ratio> {
    let adjacency = simple_adjacency(graph);
    let clustering_of = |neighbours: &BTreeMap<NodeId, Vec<EdgeId>>| {
        let neighbours: Vec<NodeId> = neighbours.keys().copied().collect();
        let (mut pairs, mut adjacent_pairs) = (0, 0);
        for (index, first) in neighbours.iter().enumerate() {
            for second in &neighbours[index + 1..] {
                pairs += 1;
                adjacent_pairs += i128::from(adjacency[first.index()].contains_key(second));
            }
        }
        Ratio::new(adjacent_pairs, pairs).unwrap_or(Ratio::from_integer(0))
    };
    adjacency.iter().map(clustering_of).collect()
}

/// Finds the transitivity of `graph`, with the meaning of
/// [`triangles::clustering`](crate::triangles::clustering): three times the
/// [`triangle_counts`] total over the number of connected triples, each a node with a
/// pair of its distinct neighbours in [`simple_adjacency`], counted one by one. It is
/// zero for a graph with no connected triple.
pub fn transitivity(graph: &Graph) -> Ratio {
    let triples: i128 = simple_adjacency(graph)
        .iter()
        .map(|neighbours| {
            let degree = neighbours.len();
            (0..degree)
                .flat_map(|first| (first + 1..degree).map(move |second| (first, second)))
                .count() as i128
        })
        .sum();
    let triangles = i128::from(triangle_counts(graph).total);
    Ratio::new(3 * triangles, triples).unwrap_or(Ratio::from_integer(0))
}

/// Finds each edge's truss number, with the meaning of
/// [`truss::truss_decomposition`](crate::truss::truss_decomposition), from the
/// definition. Every pair of [`simple_adjacency`] has truss number 2 or more. For each k
/// from 3 up, it deletes the pairs in fewer than k − 2 triangles among those left, again
/// and again until none is, and the pairs left have truss number k or more. A self-loop
/// has none. It takes O(n³) time per deletion round.
pub fn truss_numbers(graph: &Graph) -> Vec<Option<u32>> {
    let adjacency = simple_adjacency(graph);
    let pair_of = |first: NodeId, second: NodeId| (first.min(second), first.max(second));
    let mut truss_numbers: BTreeMap<(NodeId, NodeId), u32> = adjacency
        .iter()
        .enumerate()
        .flat_map(|(node, neighbours)| {
            neighbours
                .keys()
                .map(move |&neighbour| (NodeId::new(node as u32), neighbour))
        })
        .map(|(node, neighbour)| (pair_of(node, neighbour), 2))
        .collect();
    let mut left: Vec<(NodeId, NodeId)> = truss_numbers.keys().copied().collect();
    let mut k = 3;
    while !left.is_empty() {
        loop {
            let present: BTreeSet<(NodeId, NodeId)> = left.iter().copied().collect();
            let support = |&(first, second): &(NodeId, NodeId)| {
                let nodes = (0..graph.node_count()).map(NodeId::new);
                nodes
                    .filter(|&other| {
                        present.contains(&pair_of(first, other)) && present.contains(&pair_of(second, other))
                    })
                    .count()
            };
            let before = left.len();
            left.retain(|pair| support(pair) + 2 >= k as usize);
            if left.len() == before {
                break;
            }
        }
        for pair in &left {
            truss_numbers.insert(*pair, k);
        }
        k += 1;
    }
    graph
        .edges()
        .iter()
        .map(|&[first, second]| (first != second).then(|| truss_numbers[&pair_of(first, second)]))
        .collect()
}

/// The reason the oracle gave no answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BruteForceError {
    /// The weights are refused, or their sum overflows.
    Invalid(ForestError),
    /// The graph has more than [`MAX_EDGES`] candidate edges.
    TooManyEdges { edges: usize },
    /// The costs or the shape of an assignment are refused.
    InvalidAssignment(AssignmentError),
    /// A side of an assignment has more than [`MAX_ASSIGNMENT_NODES`] nodes.
    TooManyNodes { nodes: u32 },
    /// A network or a graph has more than [`MAX_CUT_NODES`] nodes.
    TooManyCutNodes { nodes: u32 },
    /// A graph has more than [`MAX_REACHABILITY_NODES`] nodes.
    TooManyReachabilityNodes { nodes: u32 },
    /// A digraph has more than [`MAX_ARBORESCENCE_CHOICES`] ways to choose an arc entering
    /// each node, and `choices` is their number, or `u64::MAX` if it does not fit.
    TooManyArborescenceChoices { choices: u64 },
    /// A graph has more than [`MAX_CORE_NODES`] nodes.
    TooManyCoreNodes { nodes: u32 },
    /// A graph has more than [`MAX_CHROMATIC_NODES`] nodes.
    TooManyChromaticNodes { nodes: u32 },
    /// A graph has more than [`MAX_INDUCED_NODES`] nodes.
    TooManyInducedNodes { nodes: u32 },
    /// A graph has more than [`MAX_TREEWIDTH_NODES`] nodes.
    TooManyTreewidthNodes { nodes: u32 },
}

impl From<ForestError> for BruteForceError {
    fn from(error: ForestError) -> Self {
        Self::Invalid(error)
    }
}

impl From<AssignmentError> for BruteForceError {
    fn from(error: AssignmentError) -> Self {
        Self::InvalidAssignment(error)
    }
}

impl Display for BruteForceError {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        match self {
            Self::Invalid(error) => write!(formatter, "{error}"),
            Self::TooManyEdges { edges } => {
                write!(formatter, "{edges} candidate edges exceed the limit of {MAX_EDGES}")
            }
            Self::InvalidAssignment(error) => write!(formatter, "{error}"),
            Self::TooManyNodes { nodes } => {
                write!(
                    formatter,
                    "{nodes} nodes on a side exceed the limit of {MAX_ASSIGNMENT_NODES}"
                )
            }
            Self::TooManyCutNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CUT_NODES}")
            }
            Self::TooManyReachabilityNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_REACHABILITY_NODES}")
            }
            Self::TooManyArborescenceChoices { choices } => {
                write!(
                    formatter,
                    "{choices} choices exceed the limit of {MAX_ARBORESCENCE_CHOICES}"
                )
            }
            Self::TooManyCoreNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CORE_NODES}")
            }
            Self::TooManyChromaticNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_CHROMATIC_NODES}")
            }
            Self::TooManyInducedNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_INDUCED_NODES}")
            }
            Self::TooManyTreewidthNodes { nodes } => {
                write!(formatter, "{nodes} nodes exceed the limit of {MAX_TREEWIDTH_NODES}")
            }
        }
    }
}

impl Error for BruteForceError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Invalid(error) => Some(error),
            Self::InvalidAssignment(error) => Some(error),
            Self::TooManyEdges { .. }
            | Self::TooManyNodes { .. }
            | Self::TooManyCutNodes { .. }
            | Self::TooManyReachabilityNodes { .. }
            | Self::TooManyArborescenceChoices { .. }
            | Self::TooManyCoreNodes { .. }
            | Self::TooManyChromaticNodes { .. }
            | Self::TooManyInducedNodes { .. }
            | Self::TooManyTreewidthNodes { .. } => None,
        }
    }
}
