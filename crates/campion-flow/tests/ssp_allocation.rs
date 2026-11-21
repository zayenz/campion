//! Shows that a warm [`SspWorkspace`] allocates nothing, on owned networks and on borrowed
//! data that changes between re-solves. This binary installs the counting allocator, so it
//! holds only what needs it.

use campion_flow::generators::{Netgen, small_network};
use campion_flow::ssp::{SspOutcome, SspWorkspace};
use campion_flow::{Arc, INFINITE_CAPACITY, Network, NetworkView};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

fn netgen(seed: u64) -> Network<i64> {
    let netgen = Netgen {
        nodes: 300,
        arcs: 1500,
        sources: 10,
        sinks: 10,
        supply: 400,
        min_cost: 1,
        max_cost: 100,
        max_capacity: 30,
    };
    netgen.generate(seed).unwrap()
}

#[test]
fn a_warm_workspace_repeats_a_netgen_solve_without_allocating() {
    let network = netgen(1);
    // Negative costs and infinite edges make the solve fit potentials and saturate edges.
    let arcs = network
        .arcs()
        .iter()
        .enumerate()
        .map(|(index, &terms)| Arc {
            capacity: if index % 9 == 0 {
                INFINITE_CAPACITY
            } else {
                terms.capacity
            },
            cost: if index % 3 == 1 { -terms.cost } else { terms.cost },
            ..terms
        })
        .collect();
    let mixed = Network::new(network.graph().clone(), network.supplies().to_vec(), arcs).unwrap();
    let mut workspace = SspWorkspace::new();
    workspace.solve(&network).unwrap();
    workspace.solve(&mixed).unwrap();

    let mut optima = 0;
    let allocations = allocations_in(|| {
        for current in [&network, &mixed, &network] {
            let cold = workspace.solve(current).unwrap();
            optima += usize::from(matches!(cold, SspOutcome::Optimal { .. }));
            let warm = workspace.solve_warm(current).unwrap();
            optima += usize::from(matches!(warm, SspOutcome::Optimal { .. }));
        }
    });

    assert_eq!(allocations, 0);
    assert_eq!(optima, 6);
}

/// Small networks meet every outcome, and a workspace that has solved the largest of them
/// solves them all again without allocating.
#[test]
fn a_warm_workspace_meets_every_outcome_without_allocating() {
    let networks: Vec<Network<i64>> = (0..300).map(|seed| small_network(5, 9, seed).unwrap()).collect();
    let mut workspace = SspWorkspace::new();
    workspace.solve(&netgen(2)).unwrap();

    let mut kinds = [0; 3];
    let allocations = allocations_in(|| {
        for network in &networks {
            let kind = match workspace.solve_warm(network).unwrap() {
                SspOutcome::Optimal { .. } => 0,
                SspOutcome::Infeasible { .. } => 1,
                SspOutcome::Unbounded { .. } => 2,
            };
            kinds[kind] += 1;
            workspace.solve(network).unwrap();
        }
    });

    assert_eq!(allocations, 0);
    assert!(kinds.iter().all(|&count| count > 0), "{kinds:?}");
}

/// The columns of a NETGEN network with negative costs and infinite edges are built once,
/// changed in place, and viewed again before each re-solve and solve.
#[test]
fn a_warm_workspace_re_solves_changed_borrowed_data_without_allocating() {
    let network = netgen(3);
    let graph = network.graph().clone();
    let supplies = network.supplies().to_vec();
    let arcs = network.arcs();
    let lower_bounds: Vec<i64> = arcs.iter().map(|arc| arc.lower).collect();
    let original: Vec<i64> = arcs
        .iter()
        .enumerate()
        .map(|(index, arc)| {
            if index % 9 == 0 {
                INFINITE_CAPACITY
            } else {
                arc.capacity
            }
        })
        .collect();
    let mut capacities = original.clone();
    let mut costs: Vec<i64> = arcs
        .iter()
        .enumerate()
        .map(|(index, arc)| if index % 3 == 1 { -arc.cost } else { arc.cost })
        .collect();
    let mut workspace = SspWorkspace::new();
    let view = NetworkView::new(&graph, &supplies, &lower_bounds, &capacities, &costs).unwrap();
    workspace.solve_view(&view).unwrap();
    workspace.reoptimise(&view).unwrap();

    let mut optima = 0;
    let allocations = allocations_in(|| {
        for round in 0..6 {
            // Even rounds close every 40th finite edge and raise its cost, odd ones reopen
            // it a unit wider and lower its cost again.
            for edge in (round / 2..capacities.len()).step_by(40) {
                if original[edge] != INFINITE_CAPACITY {
                    capacities[edge] = if round % 2 == 0 {
                        lower_bounds[edge]
                    } else {
                        original[edge] + 1
                    };
                }
                costs[edge] += if round % 2 == 0 { 5 } else { -5 };
            }
            let view = NetworkView::new(&graph, &supplies, &lower_bounds, &capacities, &costs).unwrap();
            let re_solve = workspace.reoptimise(&view).unwrap();
            optima += usize::from(matches!(re_solve, SspOutcome::Optimal { .. }));
            let scratch = workspace.solve_view(&view).unwrap();
            optima += usize::from(matches!(scratch, SspOutcome::Optimal { .. }));
        }
    });

    assert_eq!(allocations, 0);
    assert!(optima > 0);
}
