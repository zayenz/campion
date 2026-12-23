//! Shows that a warm [`DisjunctiveGraph`] allocates nothing. This binary
//! installs the counting allocator, so it holds only what needs it.

use std::num::NonZeroU32;

use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{DisjunctiveGraph, EvaluationError, Instance, MachineId, OperationId, Shop, Visit};
use campion_testkit::{CountingAllocator, allocations_in};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator;

/// Orders every machine's operations by id. Every arc then leads to a higher
/// operation id, so the orders have no cycle.
fn ascending_orders(instance: &Instance) -> Vec<Vec<OperationId>> {
    let mut machine_orders = vec![Vec::new(); instance.machine_count()];
    for index in 0..instance.operation_count() {
        let operation = OperationId::new(index);
        machine_orders[instance.operation(operation).machine.index()].push(operation);
    }
    machine_orders
}

#[test]
fn a_warm_graph_evaluates_and_swaps_without_allocating() {
    let parameters = Parameters {
        shop: Shop::Job,
        jobs: 20,
        machines: 15,
        max_processing_time: NonZeroU32::new(99).unwrap(),
    };
    let instance = generate(&parameters, 0).unwrap();
    let complete = ascending_orders(&instance);
    let mut partial = complete.clone();
    for (machine, order) in partial.iter_mut().enumerate() {
        order.truncate(machine);
    }
    let mut graph = DisjunctiveGraph::new();
    graph.evaluate(&instance, &complete).unwrap();

    let mut swaps = 0;
    let mut block_lengths = 0;
    let allocations = allocations_in(|| {
        graph.evaluate(&instance, &complete).unwrap();
        graph.evaluate(&instance, &partial).unwrap();
        graph.evaluate(&instance, &complete).unwrap();
        for _ in 0..10 {
            let Some(block) = graph.critical_blocks().find(|block| block.len() >= 2) else {
                break;
            };
            let (first, second) = (block[0], block[1]);
            // Every time is positive, so exchanging two adjacent critical
            // operations closes no cycle.
            assert_eq!(graph.swap(first, second), Ok(()));
            swaps += 1;
        }
        block_lengths = graph.critical_blocks().map(<[OperationId]>::len).sum();
    });

    assert_eq!(allocations, 0);
    assert!(swaps > 0);
    assert_eq!(block_lengths, graph.critical_path().len());
}

#[test]
fn a_warm_graph_rejects_cycles_without_allocating() {
    let visit = |machine, processing_time| Visit {
        machine: MachineId::new(machine),
        processing_time,
    };
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 2), visit(1, 2)]).unwrap();
    builder.add_job(&[visit(1, 2), visit(0, 2)]).unwrap();
    let instance = builder.build().unwrap();
    let ids = |operations: [usize; 2]| operations.map(OperationId::new).to_vec();
    let acyclic = [ids([0, 3]), ids([1, 2])];
    let cyclic = [ids([3, 0]), ids([1, 2])];
    let mut graph = DisjunctiveGraph::new();
    graph.evaluate(&instance, &acyclic).unwrap();

    let allocations = allocations_in(|| {
        assert!(graph.swap(OperationId::new(0), OperationId::new(3)).is_err());
        assert_eq!(graph.evaluate(&instance, &cyclic), Err(EvaluationError::Cycle));
        graph.evaluate(&instance, &acyclic).unwrap();
    });

    assert_eq!(allocations, 0);
    assert_eq!(graph.makespan(), 8);
}
