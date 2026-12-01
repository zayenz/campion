//! Shows that a warm [`LeidenWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::Ratio;
use campion_network::generators::planted_partition;
use campion_network::leiden::{LeidenWorkspace, Options};
use campion_network::modularity::{Instance, Objective};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn planted_instance(sizes: &[u32], seed: u64) -> Instance {
    let within = Ratio::new(3, 10).unwrap();
    let between = Ratio::new(1, 50).unwrap();
    let planted = planted_partition(sizes, within, between, seed).unwrap();
    Instance::unweighted((&planted.graph).into()).unwrap()
}

/// Modularity at resolution 1, and CPM at a resolution below the planted density.
fn both_objectives() -> [Options; 2] {
    let cpm = Options {
        objective: Objective::Cpm,
        resolution: Ratio::new(1, 10).unwrap(),
        seed: 0,
    };
    [Options::default(), cpm]
}

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let instance = planted_instance(&[20; 8], 1);
    for options in both_objectives() {
        let mut workspace = LeidenWorkspace::new();
        let first = workspace.solve(&instance, &options).unwrap().clone();

        let allocations = allocations_in(|| {
            for _ in 0..3 {
                workspace.solve(&instance, &options).unwrap();
            }
        });

        assert_eq!(allocations, 0, "{:?}", options.objective);
        assert_eq!(workspace.solve(&instance, &options).unwrap(), &first);
    }
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let (large, small) = (planted_instance(&[20; 8], 1), planted_instance(&[10; 4], 2));
    for options in both_objectives() {
        let mut workspace = LeidenWorkspace::new();
        workspace.solve(&large, &options).unwrap();

        let allocations = allocations_in(|| {
            workspace.solve(&small, &options).unwrap();
        });

        assert_eq!(allocations, 0, "{:?}", options.objective);
    }
}
