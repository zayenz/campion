//! The oracles of assignments.

use campion_core::Cost;

use super::{BruteForceError, MAX_ASSIGNMENT_NODES};
use crate::assignment::{self, DenseInstance, Model};
use crate::{Graph, NodeId, Sides};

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
/// assert_eq!(brute_force::assignment_cost(&graph, &sides, &[5_i64, 1]), Ok(Some(1)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// The total is a plain sum in the order of the smaller side, so with `f64` it can
/// differ from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyNodes`] without searching if either side has
/// more than [`MAX_ASSIGNMENT_NODES`] nodes.
pub fn assignment_cost<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
) -> Result<Option<C>, BruteForceError> {
    lowest_assignment_cost(&assignment::Instance::new(graph, sides, costs)?)
}

/// Finds the cost of a least-cost assignment of a matrix, with the meaning of
/// [`assignment::dense_minimum_assignment`], as [`assignment_cost`] does.
pub fn dense_assignment_cost<C: Cost + Copy>(
    rows: u32,
    columns: u32,
    costs: &[C],
) -> Result<Option<C>, BruteForceError> {
    lowest_assignment_cost(&DenseInstance::new(rows, columns, costs)?)
}

/// Finds the least largest pair cost of an assignment of `graph`, with the meaning of
/// [`assignment::bottleneck_assignment`], by trying every way to give the nodes of the
/// smaller side distinct partners. Returns `None` if no complete assignment exists, and
/// zero if the smaller side is empty.
///
/// ```
/// use campion_graph::{Graph, Sides, brute_force};
///
/// let graph = Graph::from_edges(4, &[0, 1, 0, 1], &[2, 3, 3, 2])?;
/// let sides = Sides::new(&graph, vec![false, false, true, true])?;
///
/// assert_eq!(brute_force::bottleneck_assignment_cost(&graph, &sides, &[0_i64, 5, 3, 3]), Ok(Some(3)));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Returns [`BruteForceError::TooManyNodes`] without searching if either side has
/// more than [`MAX_ASSIGNMENT_NODES`] nodes.
pub fn bottleneck_assignment_cost<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
) -> Result<Option<C>, BruteForceError> {
    let choices = searchable_choices(&assignment::Instance::new(graph, sides, costs)?)?;
    if choices.is_empty() {
        return Ok(Some(C::ZERO));
    }
    Ok(least_bottleneck(&choices, 0, None))
}

/// Finds the costs of the `k` cheapest distinct assignments of `graph`, in ascending
/// order, with the meaning of [`assignment::k_best_assignments`], by trying every way to
/// give the nodes of the smaller side distinct partners along distinct edges. Parallel
/// edges are distinct choices, so assignments that differ only in one count apart.
/// Returns all of them if fewer than `k` exist, and none if no complete assignment
/// exists.
///
/// ```
/// use campion_graph::{Graph, Sides, brute_force};
///
/// // Edges 0 and 1 join the same pair at different costs.
/// let graph = Graph::from_edges(3, &[0, 0, 0], &[1, 1, 2])?;
/// let sides = Sides::new(&graph, vec![false, true, true])?;
///
/// assert_eq!(brute_force::k_best_assignment_costs(&graph, &sides, &[5_i64, 1, 3], 5), Ok(vec![1, 3, 5]));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
///
/// Each total is a plain sum in the order of the smaller side, so with `f64` it can
/// differ from the solver's by rounding.
///
/// Returns [`BruteForceError::TooManyNodes`] without searching if either side has
/// more than [`MAX_ASSIGNMENT_NODES`] nodes.
pub fn k_best_assignment_costs<C: Cost + Copy>(
    graph: &Graph,
    sides: &Sides,
    costs: &[C],
    k: usize,
) -> Result<Vec<C>, BruteForceError> {
    let instance = assignment::Instance::new(graph, sides, costs)?;
    let [_, larger] = instance.side_sizes();
    if larger > MAX_ASSIGNMENT_NODES {
        return Err(BruteForceError::TooManyNodes { nodes: larger });
    }
    let mut lowest = Vec::new();
    collect_lowest_totals(&edge_choices(&instance), 0, C::ZERO, k, &mut lowest);
    Ok(lowest)
}

fn lowest_assignment_cost<C: Cost + Copy>(model: &impl Model<C>) -> Result<Option<C>, BruteForceError> {
    Ok(cheapest_completion(&searchable_choices(model)?, 0, C::ZERO))
}

/// Returns the [`cheapest_choices`] of `model`, or an error if a side is too large to
/// search.
fn searchable_choices<C: Cost + Copy>(model: &impl Model<C>) -> Result<Vec<Vec<Option<C>>>, BruteForceError> {
    let [_, larger] = model.side_sizes();
    if larger > MAX_ASSIGNMENT_NODES {
        return Err(BruteForceError::TooManyNodes { nodes: larger });
    }
    Ok(cheapest_choices(model))
}

/// Returns, per node of the smaller side, the lowest cost to each node of the larger
/// side, or `None` where they have no pair.
fn cheapest_choices<C: Cost + Copy>(model: &impl Model<C>) -> Vec<Vec<Option<C>>> {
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
fn cheapest_completion<C: Cost + Copy>(rows: &[Vec<Option<C>>], used: u32, total: C) -> Option<C> {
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

/// Returns the least largest cost, counting `largest` so far, of giving each of `rows` a
/// column outside `used`, or `None` if they cannot all have one, as [`cheapest_completion`]
/// does for the total.
fn least_bottleneck<C: Cost + Copy>(rows: &[Vec<Option<C>>], used: u32, largest: Option<C>) -> Option<C> {
    let Some((row, rest)) = rows.split_first() else {
        return largest;
    };
    let mut least = None;
    for (column, &cost) in row.iter().enumerate() {
        let Some(cost) = cost.filter(|_| used & 1 << column == 0) else {
            continue;
        };
        let raised = largest.filter(|&largest| largest > cost).unwrap_or(cost);
        let completed = least_bottleneck(rest, used | 1 << column, Some(raised));
        if let Some(completed) = completed.filter(|&completed| least.is_none_or(|least| completed < least)) {
            least = Some(completed);
        }
    }
    least
}

/// Returns, per node of the smaller side, the position of the other end and the cost of
/// each of its pairs, parallel edges apart.
fn edge_choices<C: Cost + Copy>(model: &impl Model<C>) -> Vec<Vec<(usize, C)>> {
    let (rows, columns): (Vec<NodeId>, Vec<NodeId>) = (0..model.node_count())
        .map(NodeId::new)
        .partition(|&node| model.is_on_smaller_side(node));
    let position = |side: &[NodeId], node| side.binary_search(&node).expect("every end is on its side");

    let mut choices = vec![Vec::new(); rows.len()];
    for pair in model.pairs() {
        let [row, column] = pair.ends;
        choices[position(&rows, row)].push((position(&columns, column), pair.cost));
    }
    choices
}

/// Adds to `lowest`, which it keeps sorted and no longer than `k`, the `total` of each
/// way to give each of `rows` a column outside `used`. At most [`MAX_ASSIGNMENT_NODES`]
/// columns fit the bits of `used`, and the recursion is no deeper than the rows.
fn collect_lowest_totals<C: Cost + Copy>(rows: &[Vec<(usize, C)>], used: u32, total: C, k: usize, lowest: &mut Vec<C>) {
    let Some((row, rest)) = rows.split_first() else {
        if lowest.len() < k || lowest.last().is_some_and(|&highest| total < highest) {
            let position = lowest.partition_point(|&cost| cost <= total);
            lowest.insert(position, total);
            lowest.truncate(k);
        }
        return;
    };
    for &(column, cost) in row {
        if used & 1 << column == 0 {
            collect_lowest_totals(rest, used | 1 << column, total.plus(cost), k, lowest);
        }
    }
}
