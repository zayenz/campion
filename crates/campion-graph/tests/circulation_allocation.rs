//! Shows that a warm [`CirculationWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::EdgeId;
use campion_graph::circulation::{CirculationStatus, CirculationWorkspace};
use campion_graph::generators::planted_circulation;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

#[test]
fn a_warm_workspace_closes_and_reopens_edges_without_allocating() {
    let planted = planted_circulation(200, 300, 0).unwrap();
    let original = planted.instance.upper_bounds().to_vec();
    let lower_bounds = planted.instance.lower_bounds().to_vec();
    let mut workspace = CirculationWorkspace::new(planted.instance).unwrap();
    assert_eq!(workspace.solve(&original), Ok(CirculationStatus::Feasible));
    let mut upper_bounds = original.clone();
    let mut statuses = Vec::with_capacity(200);

    let allocations = allocations_in(|| {
        for edge in 0..100 {
            upper_bounds[edge] = lower_bounds[edge];
            statuses.push(workspace.solve(&upper_bounds).unwrap());
            upper_bounds[edge] = original[edge];
            statuses.push(workspace.solve(&upper_bounds).unwrap());
        }
    });

    assert_eq!(allocations, 0);
    assert!(statuses.contains(&CirculationStatus::Feasible));
    assert!(statuses.contains(&CirculationStatus::Infeasible));
}

#[test]
fn separating_sets_fill_a_warm_buffer_without_allocating() {
    let planted = planted_circulation(200, 300, 1).unwrap();
    let edge_count = planted.instance.graph().edge_count();
    let upper_bounds = planted.instance.upper_bounds().to_vec();
    let mut workspace = CirculationWorkspace::new(planted.instance).unwrap();
    assert_eq!(workspace.solve(&upper_bounds), Ok(CirculationStatus::Feasible));
    let mut set = Vec::with_capacity(200);
    let mut found = 0;

    let allocations = allocations_in(|| {
        for edge in (0..edge_count).map(EdgeId::new) {
            found += usize::from(workspace.separating_set(edge, &mut set).is_some());
        }
    });

    assert_eq!(allocations, 0);
    assert!(found > 0);
}
