//! Shows that a warm [`AssignmentWorkspace`] or [`DenseAssignmentWorkspace`] allocates
//! nothing, whether it solves from scratch or again after a change, or computes
//! forced-pair costs. This binary installs the counting allocator, so it holds only
//! what needs it.

use campion_graph::assignment::{
    AssignmentStatus, AssignmentWorkspace, DenseAssignmentWorkspace, DenseInstance, Instance,
};
use campion_graph::generators::{RandomBipartite, fill_weights, random_bipartite};
use campion_graph::{EdgeId, NodeId};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

use AssignmentStatus::{Infeasible, Optimal};

const FORBIDDEN: i64 = i64::MAX;

/// A cost far below the others, so that a pair that gets it displaces a chosen one.
const CHEAP: i64 = -1000;

fn costs(count: usize, seed: u64) -> Vec<i64> {
    let mut costs = vec![0; count];
    fill_weights(&mut costs, -50..=50, seed).unwrap();
    costs
}

fn finite_count(costs: &[i64]) -> usize {
    costs.iter().filter(|&&cost| cost != FORBIDDEN).count()
}

/// Solves a matrix, then repeats the solve and re-solves after a row change, a
/// column change, a newly forbidden pair, and a change that makes it infeasible and
/// back, all while counting allocations. Forced-pair costs follow the solve, the
/// first re-solve and the infeasible one.
fn assert_dense_reuse_allocates_nothing(rows: u32, columns: u32, seed: u64) {
    let mut costs = costs((rows * columns) as usize, seed);
    let mut saved = costs.clone();
    let at = |row: usize, column: usize| row * columns as usize + column;
    // The first line of the smaller side, which an assignment has to cover.
    let (covered, covered_node): (Vec<usize>, NodeId) = if rows <= columns {
        (
            (0..columns as usize).map(|column| at(0, column)).collect(),
            NodeId::new(0),
        )
    } else {
        ((0..rows as usize).map(|row| at(row, 0)).collect(), NodeId::new(rows))
    };
    let mut workspace = DenseAssignmentWorkspace::new();
    let instance = DenseInstance::new(rows, columns, &costs).unwrap();
    workspace.solve(&instance);
    workspace.compute_forced_costs(&instance);
    let mut statuses = [Optimal; 6];
    let mut searches = 0;
    let mut finite_counts = [0; 3];

    let allocations = allocations_in(|| {
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[0] = workspace.solve(&instance);
        workspace.compute_forced_costs(&instance);
        finite_counts[0] = finite_count(workspace.forced_costs());

        let unchosen = workspace.columns()[1].map_or(0, |column| (column as usize + 1) % columns as usize);
        costs[at(1, unchosen)] = CHEAP;
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[1] = workspace.reoptimise(&instance, &[NodeId::new(1)]).unwrap();
        searches = workspace.searches();
        workspace.compute_forced_costs(&instance);
        finite_counts[1] = finite_count(workspace.forced_costs());

        costs[at(2, 0)] = CHEAP;
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[2] = workspace.reoptimise(&instance, &[NodeId::new(rows)]).unwrap();

        let row = workspace.columns().iter().position(Option::is_some).unwrap();
        costs[at(row, workspace.columns()[row].unwrap() as usize)] = FORBIDDEN;
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[3] = workspace.reoptimise(&instance, &[]).unwrap();

        saved.copy_from_slice(&costs);
        for &position in &covered {
            costs[position] = FORBIDDEN;
        }
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[4] = workspace.reoptimise(&instance, &[]).unwrap();
        workspace.compute_forced_costs(&instance);
        finite_counts[2] = finite_count(workspace.forced_costs());

        costs.copy_from_slice(&saved);
        let instance = DenseInstance::new(rows, columns, &costs).unwrap();
        statuses[5] = workspace.reoptimise(&instance, &[covered_node]).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(searches > 0);
    assert_eq!(statuses, [Optimal, Optimal, Optimal, Optimal, Infeasible, Optimal]);
    assert_eq!(finite_counts.map(|count| count > 0), [true, true, false]);
}

/// Does for a graph what [`assert_dense_reuse_allocates_nothing`] does for a matrix.
fn assert_sparse_reuse_allocates_nothing(left: u32, right: u32, seed: u64) {
    let RandomBipartite { graph, sides } = random_bipartite(left, right, 15 * left.max(right), seed).unwrap();
    let mut costs = costs(graph.edge_count() as usize, seed + 1);
    let mut saved = costs.clone();
    let (smaller, larger) = if left <= right {
        (NodeId::new(0), NodeId::new(left))
    } else {
        (NodeId::new(left), NodeId::new(0))
    };
    let edges_of = |node: NodeId| graph.arcs(node).iter().map(|arc| arc.edge());
    let mut workspace = AssignmentWorkspace::new();
    let instance = Instance::new(&graph, &sides, &costs).unwrap();
    workspace.solve(&instance);
    workspace.compute_forced_costs(&instance);
    let mut statuses = [Optimal; 6];
    let mut searches = 0;
    let mut finite_counts = [0; 3];

    let allocations = allocations_in(|| {
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[0] = workspace.solve(&instance);
        workspace.compute_forced_costs(&instance);
        finite_counts[0] = finite_count(workspace.forced_costs());

        let is_unchosen = |edge: &EdgeId| workspace.edges().binary_search(edge).is_err();
        let unchosen = edges_of(smaller).find(is_unchosen).unwrap();
        costs[unchosen.index()] = CHEAP;
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[1] = workspace.reoptimise(&instance, &[smaller]).unwrap();
        searches = workspace.searches();
        workspace.compute_forced_costs(&instance);
        finite_counts[1] = finite_count(workspace.forced_costs());

        let edge = edges_of(larger).next().unwrap();
        costs[edge.index()] = CHEAP;
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[2] = workspace.reoptimise(&instance, &[larger]).unwrap();

        costs[workspace.edges()[0].index()] = FORBIDDEN;
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[3] = workspace.reoptimise(&instance, &[]).unwrap();

        saved.copy_from_slice(&costs);
        for edge in edges_of(smaller) {
            costs[edge.index()] = FORBIDDEN;
        }
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[4] = workspace.reoptimise(&instance, &[]).unwrap();
        workspace.compute_forced_costs(&instance);
        finite_counts[2] = finite_count(workspace.forced_costs());

        costs.copy_from_slice(&saved);
        let instance = Instance::new(&graph, &sides, &costs).unwrap();
        statuses[5] = workspace.reoptimise(&instance, &[smaller]).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(searches > 0);
    assert_eq!(statuses, [Optimal, Optimal, Optimal, Optimal, Infeasible, Optimal]);
    assert_eq!(finite_counts.map(|count| count > 0), [true, true, false]);
}

#[test]
fn a_warm_dense_workspace_on_a_wide_matrix_allocates_nothing() {
    assert_dense_reuse_allocates_nothing(40, 60, 0);
}

#[test]
fn a_warm_dense_workspace_on_a_tall_matrix_allocates_nothing() {
    assert_dense_reuse_allocates_nothing(60, 40, 1);
}

#[test]
fn a_warm_sparse_workspace_with_the_smaller_side_on_the_left_allocates_nothing() {
    assert_sparse_reuse_allocates_nothing(40, 60, 2);
}

#[test]
fn a_warm_sparse_workspace_with_the_smaller_side_on_the_right_allocates_nothing() {
    assert_sparse_reuse_allocates_nothing(60, 40, 3);
}

#[test]
fn a_warm_workspace_solves_a_smaller_problem_without_allocating() {
    let large = costs(60 * 50, 4);
    let small = costs(20 * 30, 5);
    let mut dense = DenseAssignmentWorkspace::new();
    dense.solve(&DenseInstance::new(60, 50, &large).unwrap());

    let allocations = allocations_in(|| {
        dense.solve(&DenseInstance::new(20, 30, &small).unwrap());
        dense.solve(&DenseInstance::new(30, 20, &small).unwrap());
    });

    assert_eq!(allocations, 0);

    let large = random_bipartite(60, 50, 900, 6).unwrap();
    let large_costs = costs(large.graph.edge_count() as usize, 7);
    let small = random_bipartite(20, 30, 300, 8).unwrap();
    let small_costs = costs(small.graph.edge_count() as usize, 9);
    let mut sparse = AssignmentWorkspace::new();
    sparse.solve(&Instance::new(&large.graph, &large.sides, &large_costs).unwrap());

    let allocations = allocations_in(|| {
        sparse.solve(&Instance::new(&small.graph, &small.sides, &small_costs).unwrap());
    });

    assert_eq!(allocations, 0);
}
