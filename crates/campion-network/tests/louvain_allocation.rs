//! Shows that a warm [`LouvainWorkspace`] allocates nothing. This binary installs the
//! counting allocator, so it holds only what needs it.

use campion_graph::Ratio;
use campion_network::generators::planted_partition;
use campion_network::louvain::{LouvainWorkspace, Options};
use campion_network::modularity::Instance;
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn planted_instance(sizes: &[u32], seed: u64) -> Instance {
    let within = Ratio::new(3, 10).unwrap();
    let between = Ratio::new(1, 50).unwrap();
    let planted = planted_partition(sizes, within, between, seed).unwrap();
    Instance::unweighted((&planted.graph).into()).unwrap()
}

#[test]
fn a_warm_workspace_repeats_a_solve_without_allocating() {
    let instance = planted_instance(&[20; 8], 1);
    let options = Options::default();
    let mut workspace = LouvainWorkspace::new();
    let first = workspace.solve(&instance, &options).unwrap().clone();

    let allocations = allocations_in(|| {
        for _ in 0..3 {
            workspace.solve(&instance, &options).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(workspace.solve(&instance, &options).unwrap(), &first);
}

#[test]
fn a_warm_workspace_solves_a_smaller_graph_without_allocating() {
    let (large, small) = (planted_instance(&[20; 8], 1), planted_instance(&[10; 4], 2));
    let mut workspace = LouvainWorkspace::new();
    workspace.solve(&large, &Options::default()).unwrap();

    let allocations = allocations_in(|| {
        workspace.solve(&small, &Options::default()).unwrap();
    });

    assert_eq!(allocations, 0);
}
