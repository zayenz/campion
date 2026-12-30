//! The oracles of spanning forests, 1-trees and arborescences.

use campion_core::Cost;

use super::{BruteForceError, CompactEnds, MAX_ARBORESCENCE_CHOICES, MAX_EDGES};
use crate::arborescence::WeightedArborescence;
use crate::spanning::{Forest, ForestError, Instance, checked_total};
use crate::{EdgeId, Graph, NodeId, arborescence};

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
pub fn minimum_spanning_forest<C: Cost + Copy>(graph: &Graph, weights: &[C]) -> Result<Forest<C>, BruteForceError> {
    let instance = Instance::new(graph, weights)?;
    let mut candidates = enumerable_candidates(&instance)?;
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

/// Returns the candidate edges of `instance` in id order, or
/// [`BruteForceError::TooManyEdges`] if there are more than [`MAX_EDGES`].
fn enumerable_candidates<C: Cost + Copy>(instance: &Instance<'_, C>) -> Result<Vec<EdgeId>, BruteForceError> {
    let candidates = instance.candidates();
    if candidates.len() > MAX_EDGES {
        return Err(BruteForceError::TooManyEdges {
            edges: candidates.len(),
        });
    }
    Ok(candidates)
}

/// Returns the positions and the total of the cheapest spanning forest, keeping
/// the first of equal totals in lexicographic order. `costs` is parallel to the
/// edges of `ends`.
fn cheapest_forest<C: Cost + Copy>(ends: &CompactEnds, costs: &[C]) -> (Vec<usize>, C) {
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

/// Lists the `k` cheapest spanning trees of `graph` in ascending order of (weight, edge
/// ids), by trying every set of candidate edges of the right size. Two trees are distinct
/// when their sets of edges differ. If fewer than `k` exist, the list holds them all, and
/// a disconnected graph gives an empty list.
///
/// ```
/// use campion_graph::{EdgeId, Graph, brute_force};
///
/// let triangle = Graph::from_edges(3, &[0, 1, 2], &[1, 2, 0])?;
///
/// let trees = brute_force::k_best_spanning_trees(&triangle, &[4_i64, 1, 2], 2)?;
///
/// assert_eq!(trees[0].edges, [EdgeId::new(1), EdgeId::new(2)]);
/// assert_eq!(trees[1].edges, [EdgeId::new(0), EdgeId::new(1)]);
/// assert_eq!([trees[0].weight, trees[1].weight], [3, 5]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// As in [`minimum_spanning_forest`], every candidate is summed before the search, and
/// [`ForestError::Overflow`] reports a sum that overflows. A tree's weight is a plain sum
/// in id order.
///
/// Returns [`BruteForceError::TooManyEdges`] without searching if there are more than
/// [`MAX_EDGES`] candidates.
pub fn k_best_spanning_trees<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
    k: usize,
) -> Result<Vec<Forest<C>>, BruteForceError> {
    let candidates = enumerable_candidates(&Instance::new(graph, weights)?)?;
    checked_total(candidates.iter().map(|edge| weights[edge.index()])).ok_or(ForestError::Overflow)?;
    let ends = CompactEnds::new(graph, &candidates);
    // `ends` leaves out isolated nodes, so the graph's own node count decides this.
    let is_disconnected = ends.forest_size() + 1 < graph.node_count() as usize;
    if is_disconnected {
        return Ok(Vec::new());
    }

    let mut positions: Vec<usize> = (0..ends.forest_size()).collect();
    let mut trees = Vec::new();
    loop {
        if ends.is_forest(&positions) {
            let edges: Vec<EdgeId> = positions.iter().map(|&position| candidates[position]).collect();
            let weight = weight_of(&edges, weights);
            trees.push(Forest { edges, weight });
        }
        if !advance(&mut positions, candidates.len()) {
            break;
        }
    }
    trees.sort_by(|first, second| {
        (first.weight, &first.edges)
            .partial_cmp(&(second.weight, &second.edges))
            .expect("the order is total on validated costs")
    });
    trees.truncate(k);
    Ok(trees)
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
pub fn minimum_one_tree_weight<C: Cost + Copy>(
    graph: &Graph,
    weights: &[C],
    special: NodeId,
) -> Result<Option<C>, BruteForceError> {
    assert!(
        special.index() < graph.node_count() as usize,
        "the special node is in the graph"
    );
    let instance = Instance::new(graph, weights)?;
    let candidates = enumerable_candidates(&instance)?;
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
/// let weights = [4_i64, 1, 1, 9];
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
pub fn minimum_arborescence_weight<C: Cost + Copy>(
    instance: &arborescence::Instance<'_, C>,
) -> Result<Option<C>, BruteForceError> {
    let mut lowest = None;
    for_each_arborescence(instance, |edges| {
        let total = weight_of(&edges, instance.weights());
        if lowest.is_none_or(|lowest| total < lowest) {
            lowest = Some(total);
        }
    })?;
    Ok(lowest)
}

/// Lists the `k` cheapest arborescences of `instance` in ascending order of (weight, edge
/// ids), with the meaning of [`arborescence`], by trying the same choices as
/// [`minimum_arborescence_weight`]. If fewer than `k` exist, the list holds them all, and an
/// instance with a node that the root cannot reach gives an empty list.
///
/// ```
/// use campion_graph::arborescence::Instance;
/// use campion_graph::{Digraph, EdgeId, NodeId, brute_force};
///
/// let graph = Digraph::from_edges(3, &[0, 1, 2, 0], &[1, 2, 1, 2])?;
/// let weights = [4_i64, 1, 1, 9];
/// let instance = Instance::new(&graph, &weights, NodeId::new(0))?;
///
/// let found = brute_force::k_best_arborescences(&instance, 2)?;
///
/// assert_eq!(found[0].edges, [EdgeId::new(0), EdgeId::new(1)]);
/// assert_eq!(found[1].edges, [EdgeId::new(2), EdgeId::new(3)]);
/// assert_eq!([found[0].weight, found[1].weight], [5, 10]);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// An arborescence's weight is a plain sum in id order.
///
/// Returns [`BruteForceError::TooManyArborescenceChoices`] without searching if there are
/// more than [`MAX_ARBORESCENCE_CHOICES`] ways to choose.
pub fn k_best_arborescences<C: Cost + Copy>(
    instance: &arborescence::Instance<'_, C>,
    k: usize,
) -> Result<Vec<WeightedArborescence<C>>, BruteForceError> {
    let mut found = Vec::new();
    for_each_arborescence(instance, |mut edges| {
        edges.sort_unstable();
        let weight = weight_of(&edges, instance.weights());
        found.push(WeightedArborescence { edges, weight });
    })?;
    found.sort_by(|first, second| {
        (first.weight, &first.edges)
            .partial_cmp(&(second.weight, &second.edges))
            .expect("the order is total on validated costs")
    });
    found.truncate(k);
    Ok(found)
}

/// Calls `visit` once with the edges of each arborescence of `instance`, in ascending order
/// of the nodes they enter.
fn for_each_arborescence<C: Cost + Copy>(
    instance: &arborescence::Instance<'_, C>,
    mut visit: impl FnMut(Vec<EdgeId>),
) -> Result<(), BruteForceError> {
    let (graph, root) = (instance.graph(), instance.root().index());
    let mut entering = vec![Vec::new(); graph.node_count() as usize];
    for edge in (0..graph.edge_count())
        .map(EdgeId::new)
        .filter(|&edge| instance.is_usable(edge))
    {
        entering[graph.ends(edge)[1].index()].push(edge);
    }
    let choosing = |node: &usize| *node != root;
    let nodes: Vec<usize> = (0..entering.len()).filter(choosing).collect();
    if nodes.iter().any(|&node| entering[node].is_empty()) {
        return Ok(());
    }
    let choices = nodes.iter().fold(1, |product: u64, &node| {
        product.saturating_mul(entering[node].len() as u64)
    });
    if choices > MAX_ARBORESCENCE_CHOICES {
        return Err(BruteForceError::TooManyArborescenceChoices { choices });
    }

    let mut positions = vec![0; entering.len()];
    loop {
        let chosen = |node: usize| entering[node][positions[node]];
        let parent = |node: usize| {
            if node == root {
                root
            } else {
                graph.ends(chosen(node))[0].index()
            }
        };
        if (0..entering.len()).all(|node| leads_to(root, node, entering.len(), parent)) {
            visit(nodes.iter().map(|&node| chosen(node)).collect());
        }
        if !advance_choices(&mut positions, &nodes, &entering) {
            return Ok(());
        }
    }
}

/// Returns the plain sum of the weights of `edges`, in their order.
fn weight_of<C: Cost + Copy>(edges: &[EdgeId], weights: &[C]) -> C {
    edges.iter().fold(C::ZERO, |sum, edge| sum.plus(weights[edge.index()]))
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
fn advance_choices(positions: &mut [usize], nodes: &[usize], entering: &[Vec<EdgeId>]) -> bool {
    for &node in nodes {
        positions[node] += 1;
        if positions[node] < entering[node].len() {
            return true;
        }
        positions[node] = 0;
    }
    false
}
