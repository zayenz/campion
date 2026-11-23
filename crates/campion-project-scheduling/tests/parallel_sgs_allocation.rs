//! Shows that a warm parallel-scheme [`Workspace`], with its timetable profiles, schedules
//! priority lists again without allocating. This binary installs the counting allocator,
//! so it holds only what needs it.

use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::parallel_sgs::{self, Rule, Workspace};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

const GENERATED: ResourceConstrained = ResourceConstrained {
    activities: 60,
    max_duration: 10,
    arc_percent: 8,
    max_extra_lag: 3,
    resources: 4,
    max_capacity: 8,
    demand_percent: 50,
};

#[test]
fn a_warm_workspace_repeats_a_schedule_without_allocating() {
    let project = resource_constrained(&GENERATED, 1).unwrap();
    let lists: Vec<_> = Rule::ALL
        .iter()
        .map(|&rule| parallel_sgs::priority_list(&project, rule).unwrap())
        .collect();
    let mut workspace = Workspace::new();
    for list in &lists {
        workspace.schedule(&project, list).unwrap();
    }
    let expected = parallel_sgs::solve(&project, Rule::Lft).unwrap();

    let mut makespans = 0;
    let allocations = allocations_in(|| {
        for _ in 0..3 {
            for list in &lists {
                workspace.schedule(&project, list).unwrap();
                makespans += workspace.makespan();
            }
        }
        workspace.schedule(&project, &lists[0]).unwrap();
    });

    assert_eq!(allocations, 0);
    assert!(makespans > 0);
    assert_eq!(workspace.starts(), expected.starts);
    assert_eq!(workspace.makespan(), expected.makespan);
}
