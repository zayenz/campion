//! The k cheapest spanning trees, by partitioning over best edge swaps.

use std::collections::VecDeque;

use campion_core::Cost;

use super::{Forest, ForestError, Instance, checked_total, minimum_spanning_forest};
use crate::assignment::fits_range;
use crate::traversal::bfs_forest;
use crate::{EdgeId, Graph, NodeId, UnionFind};

/// Lists the `k` cheapest distinct spanning trees of `graph` in ascending order of
/// (weight, edge ids), as the [module documentation](super#k-best-spanning-trees)
/// describes. `weights` has one weight per edge, indexed by [`EdgeId`]. If fewer than `k`
/// trees exist, the list holds them all, so a disconnected graph gives an empty list.
///
/// Returns [`ForestError::Overflow`] if a finite weight is outside the range that the
/// module documentation gives, whether or not one of the `k` trees uses its edge.
///
/// ```
/// use campion_graph::spanning::k_best_spanning_trees;
/// use campion_graph::{EdgeId, Graph};
///
/// // A triangle, which has three spanning trees.
/// let graph = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// let trees = k_best_spanning_trees(&graph, &[4_i64, 1, 2], 10)?;
///
/// let weights: Vec<i64> = trees.iter().map(|tree| tree.weight).collect();
/// assert_eq!(weights, [3, 5, 6]);
/// assert_eq!(trees[1].edges, [EdgeId::new(0), EdgeId::new(1)]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn k_best_spanning_trees<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
    k: usize,
) -> Result<Vec<Forest<C>>, ForestError> {
    let instance = Instance::new(graph, weights)?;
    let mut ranked = instance.candidates();
    if !fits_range(graph.node_count(), ranked.iter().map(|edge| weights[edge.index()])) {
        return Err(ForestError::Overflow);
    }
    ranked.sort_unstable_by(|&first, &second| instance.edge_order(first, second));

    let cheapest = minimum_spanning_forest(graph, weights)?;
    let is_disconnected = cheapest.edges.len() + 1 < graph.node_count() as usize;
    if is_disconnected || k == 0 {
        return Ok(Vec::new());
    }
    let mut queue = VecDeque::from([Part {
        weight: cheapest.weight,
        edges: cheapest.edges,
        forced: Vec::new(),
        forbidden: Vec::new(),
    }]);
    let mut trees = Vec::new();
    while let Some(part) = queue.pop_front() {
        let room = k - trees.len() - 1;
        if room > 0 {
            queue_children(&instance, &ranked, &part, &mut queue, room);
        }
        trees.push(Forest {
            edges: part.edges,
            weight: part.weight,
        });
    }
    Ok(trees)
}

/// The spanning trees that use every forced edge and no forbidden one, represented by the
/// first of them in the order of the result.
///
/// The derived order compares fields from the top, so it is the order of the result. Two
/// parts share no tree, so a comparison never gets past `edges`.
#[derive(PartialEq, PartialOrd)]
struct Part<C> {
    /// The total weight of `edges`.
    weight: C,
    /// The edges of the part's first tree, in ascending id order.
    edges: Vec<EdgeId>,
    forced: Vec<EdgeId>,
    forbidden: Vec<EdgeId>,
}

/// Splits the trees of `part` other than its first into parts, and keeps in `queue` those
/// that can still be listed when `room` more trees are wanted after that first one.
///
/// With e_1 to e_r the edges of the first tree that `part` does not force, child t forbids
/// e_t and forces e_1 to e_(t-1). `ranked` holds the candidate edges of `instance` by
/// (cost, edge id).
fn queue_children<C: Cost + Copy>(
    instance: &Instance<'_, C>,
    ranked: &[EdgeId],
    part: &Part<C>,
    queue: &mut VecDeque<Part<C>>,
    room: usize,
) {
    let replacements = cheapest_replacements(instance.graph, ranked, &part.edges, &part.forbidden);
    let mut forced = part.forced.clone();
    for (position, (&edge, replacement)) in part.edges.iter().zip(replacements).enumerate() {
        if part.forced.contains(&edge) {
            continue;
        }
        // Without a replacement, every tree of the part uses `edge`, so this child is empty.
        if let Some(replacement) = replacement {
            let mut edges = part.edges.clone();
            edges.remove(position);
            edges.insert(edges.partition_point(|&kept| kept < replacement), replacement);
            let weight = checked_total(edges.iter().map(|edge| instance.weights[edge.index()]))
                .expect("the range check bounds the weight of every tree");
            let mut forbidden = part.forbidden.clone();
            forbidden.push(edge);
            let child = Part {
                weight,
                edges,
                forced: forced.clone(),
                forbidden,
            };
            keep_least(queue, child, room);
        }
        forced.push(edge);
    }
}

/// Returns, parallel to the edges of the spanning tree `tree`, the first edge of `ranked`
/// that joins the two halves the tree falls into without that edge, or `None` if there is
/// none. Edges of `tree` and `forbidden` replace nothing.
///
/// An edge outside the tree can replace exactly the tree edges on the path between its
/// ends. So this takes the edges as ranked, gives each to the edges of its path that have
/// no replacement yet, and contracts those, which later paths then skip.
fn cheapest_replacements(
    graph: &Graph,
    ranked: &[EdgeId],
    tree: &[EdgeId],
    forbidden: &[EdgeId],
) -> Vec<Option<EdgeId>> {
    let (sources, targets): (Vec<u32>, Vec<u32>) = tree
        .iter()
        .map(|&edge| {
            let [source, target] = graph.ends(edge);
            (source.index() as u32, target.index() as u32)
        })
        .unzip();
    // An edge id of this graph is a position in `tree`.
    let tree_graph = Graph::from_edges(graph.node_count(), &sources, &targets).expect("the ends come from a graph");
    let rooted = bfs_forest(&tree_graph);

    let mut is_excluded = vec![false; graph.edge_count() as usize];
    for edge in tree.iter().chain(forbidden) {
        is_excluded[edge.index()] = true;
    }
    let mut contracted = UnionFind::new(graph.node_count());
    // The node nearest the root of each contracted set, indexed by its representative.
    let mut tops: Vec<NodeId> = (0..graph.node_count()).map(NodeId::new).collect();
    let mut replacements = vec![None; tree.len()];
    let mut missing = tree.len();
    for &edge in ranked.iter().filter(|edge| !is_excluded[edge.index()]) {
        if missing == 0 {
            break;
        }
        let [mut lower, mut upper] = graph.ends(edge).map(|end| tops[contracted.find(end).index()]);
        while lower != upper {
            if rooted.levels[lower.index()] < rooted.levels[upper.index()] {
                std::mem::swap(&mut lower, &mut upper);
            }
            let parent = rooted.parents[lower.index()].expect("the lower of two nodes of a tree is not its root");
            replacements[parent.arc.edge().index()] = Some(edge);
            missing -= 1;
            let top = tops[contracted.find(parent.node).index()];
            contracted.union(lower, top);
            tops[contracted.find(top).index()] = top;
            lower = top;
        }
    }
    replacements
}

/// Inserts `item` into `queue`, which is in ascending order, and keeps the least `room`
/// entries.
///
/// Dropping the rest is safe only when every entry is sure to yield a result that comes
/// before those of all later entries, and `room` results are wanted.
pub(crate) fn keep_least<T: PartialOrd>(queue: &mut VecDeque<T>, item: T, room: usize) {
    let position = queue.partition_point(|held| *held < item);
    if position < room {
        queue.insert(position, item);
        queue.truncate(room);
    }
}
