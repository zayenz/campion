//! Shows that assignment workspaces, warmed by a solve and a first forced-cost
//! computation, allocate nothing across solves, re-solves that name changed nodes,
//! forced costs and refusals. This binary installs the counting allocator, so it
//! holds only what needs it.

use campion_ffi::graph::assignments::ffi::{Int64AssignmentWorkspace, Int64DenseAssignmentWorkspace};
use campion_ffi::graph::ffi::{AssignmentError, Graph};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const SIDE: u32 = 4;

/// The costs of a `SIDE` by `SIDE` matrix in row-major order, and those costs with
/// the first row made cheaper.
fn matrix_costs() -> (Vec<i64>, Vec<i64>) {
    let costs: Vec<i64> = (0..SIDE * SIDE).map(|pair| i64::from(pair * 7 % 11)).collect();
    let mut cheaper = costs.clone();
    cheaper[..SIDE as usize].iter_mut().for_each(|cost| *cost -= 1);
    (costs, cheaper)
}

#[test]
fn a_warm_sparse_workspace_allocates_nothing() {
    // The complete bipartite graph with rows 0..SIDE on the left and columns on the
    // right, with edge `r * SIDE + c` joining row r to column c.
    let sources: Vec<u32> = (0..SIDE * SIDE).map(|pair| pair / SIDE).collect();
    let targets: Vec<u32> = (0..SIDE * SIDE).map(|pair| SIDE + pair % SIDE).collect();
    let Ok(graph) = Graph::create(2 * SIDE, &sources, &targets) else {
        panic!("a complete bipartite graph is a graph");
    };
    let is_right: Vec<bool> = (0..2 * SIDE).map(|node| node >= SIDE).collect();
    let (costs, cheaper) = matrix_costs();
    let every_node: Vec<u32> = (0..2 * SIDE).collect();
    let mut workspace = Int64AssignmentWorkspace::create();
    assert!(workspace.solve(&graph, &is_right, &costs).is_ok());
    assert!(workspace.compute_forced_costs(&graph, &is_right, &costs).is_ok());

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            assert!(workspace.solve(&graph, &is_right, &costs).is_ok());
            assert!(workspace.reoptimise(&graph, &is_right, &cheaper, &every_node).is_ok());
            assert!(workspace.compute_forced_costs(&graph, &is_right, &cheaper).is_ok());
            assert!(matches!(
                workspace.solve(&graph, &is_right[1..], &costs),
                Err(AssignmentError::FlagCount)
            ));
            assert!(matches!(
                workspace.reoptimise(&graph, &is_right, &costs, &[2 * SIDE]),
                Err(AssignmentError::UnknownNode)
            ));
            assert!(matches!(
                workspace.compute_forced_costs(&graph, &is_right, &costs[1..]),
                Err(AssignmentError::CostCount)
            ));
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.edges().len(), SIDE as usize);
}

#[test]
fn a_warm_dense_workspace_allocates_nothing() {
    let (costs, cheaper) = matrix_costs();
    let every_node: Vec<u32> = (0..2 * SIDE).collect();
    let mut workspace = Int64DenseAssignmentWorkspace::create();
    assert!(workspace.solve(SIDE, SIDE, &costs).is_ok());
    assert!(workspace.compute_forced_costs(SIDE, SIDE, &costs).is_ok());

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            assert!(workspace.solve(SIDE, SIDE, &costs).is_ok());
            assert!(workspace.reoptimise(SIDE, SIDE, &cheaper, &every_node).is_ok());
            assert!(workspace.compute_forced_costs(SIDE, SIDE, &cheaper).is_ok());
            assert!(matches!(
                workspace.reoptimise(SIDE, SIDE, &costs, &[2 * SIDE]),
                Err(AssignmentError::UnknownNode)
            ));
            assert!(matches!(
                workspace.compute_forced_costs(SIDE, SIDE, &costs[1..]),
                Err(AssignmentError::CostCount)
            ));
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.columns().len(), SIDE as usize);
}
