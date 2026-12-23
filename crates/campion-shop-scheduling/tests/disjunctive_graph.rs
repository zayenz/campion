use std::num::NonZeroU32;

use campion_core::SolutionChecker;
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{
    CycleError, DisjunctiveGraph, EvaluationError, Instance, JobId, MachineId, OperationId, Selection, Shop, Violation,
    Visit,
};
use campion_testkit::{scrambled, shuffled};

/// Builds a `shop` on `machine_count` machines whose jobs make the visits
/// given as (machine, processing time) pairs.
fn instance(shop: Shop, machine_count: usize, jobs: &[&[(usize, i64)]]) -> Instance {
    let mut builder = Instance::builder(shop, machine_count);
    for job in jobs {
        let visits: Vec<Visit> = job
            .iter()
            .map(|&(machine, processing_time)| Visit {
                machine: MachineId::new(machine),
                processing_time,
            })
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

fn ids(operations: &[usize]) -> Vec<OperationId> {
    operations.iter().copied().map(OperationId::new).collect()
}

fn orders(orders: &[&[usize]]) -> Vec<Vec<OperationId>> {
    orders.iter().map(|order| ids(order)).collect()
}

/// The job shop of the checker's tests, with each visit as (operation)
/// machine p:
///
/// | Job | Route |
/// |---|---|
/// | 0 | (0) M0 3, (1) M1 2, (2) M2 2 |
/// | 1 | (3) M0 2, (4) M2 1, (5) M1 4 |
/// | 2 | (6) M1 4, (7) M2 3 |
fn job_shop() -> Instance {
    instance(
        Shop::Job,
        3,
        &[&[(0, 3), (1, 2), (2, 2)], &[(0, 2), (2, 1), (1, 4)], &[(1, 4), (2, 3)]],
    )
}

/// Two jobs that cross: job 0 is (0) M0 2 then (1) M1 2, and job 1 is (2) M1 2
/// then (3) M0 2.
fn crossing_shop() -> Instance {
    instance(Shop::Job, 2, &[&[(0, 2), (1, 2)], &[(1, 2), (0, 2)]])
}

/// Everything a caller can read from a graph.
#[derive(Debug, PartialEq)]
struct Snapshot {
    machine_orders: Vec<Vec<OperationId>>,
    heads: Vec<i64>,
    tails: Vec<i64>,
    makespan: i64,
    critical_path: Vec<OperationId>,
    blocks: Vec<Vec<OperationId>>,
}

impl Snapshot {
    fn of(graph: &DisjunctiveGraph, machine_count: usize) -> Self {
        Self {
            machine_orders: (0..machine_count)
                .map(|machine| graph.machine_order(MachineId::new(machine)).collect())
                .collect(),
            heads: graph.heads().to_vec(),
            tails: graph.tails().to_vec(),
            makespan: graph.makespan(),
            critical_path: graph.critical_path().to_vec(),
            blocks: blocks(graph),
        }
    }
}

fn blocks(graph: &DisjunctiveGraph) -> Vec<Vec<OperationId>> {
    graph.critical_blocks().map(<[OperationId]>::to_vec).collect()
}

fn evaluated(instance: &Instance, machine_orders: &[Vec<OperationId>]) -> DisjunctiveGraph {
    let mut graph = DisjunctiveGraph::new();
    graph.evaluate(instance, machine_orders).unwrap();
    graph
}

fn assert_holds_no_result(graph: &DisjunctiveGraph) {
    assert!(graph.heads().is_empty());
    assert!(graph.tails().is_empty());
    assert_eq!(graph.makespan(), 0);
    assert!(graph.critical_path().is_empty());
    assert_eq!(graph.critical_blocks().len(), 0);
}

#[test]
fn evaluates_a_hand_worked_job_shop() {
    let graph = evaluated(&job_shop(), &orders(&[&[0, 3], &[6, 1, 5], &[2, 4, 7]]));

    assert_eq!(graph.heads(), [0, 4, 6, 3, 8, 9, 0, 9]);
    assert_eq!(graph.tails(), [9, 7, 5, 5, 4, 0, 9, 0]);
    assert_eq!(graph.makespan(), 13);
    assert_eq!(graph.critical_path(), ids(&[6, 1, 2, 4, 5]));
    assert_eq!(blocks(&graph), orders(&[&[6, 1], &[2, 4], &[5]]));
}

#[test]
fn the_path_ends_at_the_smallest_id_and_prefers_machine_predecessors() {
    let graph = evaluated(&crossing_shop(), &orders(&[&[0, 3], &[2, 1]]));

    assert_eq!(graph.heads(), [0, 2, 0, 2]);
    assert_eq!(graph.tails(), [2, 0, 2, 0]);
    assert_eq!(graph.makespan(), 4);
    // Operations 1 and 3 both complete at 4. At 1 both predecessors are
    // tight, and the walk takes the machine predecessor 2.
    assert_eq!(graph.critical_path(), ids(&[2, 1]));
    assert_eq!(blocks(&graph), orders(&[&[2, 1]]));
}

#[test]
fn a_swap_that_closes_a_cycle_changes_nothing() {
    let instance = crossing_shop();
    let mut graph = evaluated(&instance, &orders(&[&[0, 3], &[1, 2]]));
    assert_eq!(graph.makespan(), 8);
    let before = Snapshot::of(&graph, 2);

    // Running 3 before 0 closes 0 -> 1 -> 2 -> 3 -> 0.
    assert_eq!(graph.swap(OperationId::new(0), OperationId::new(3)), Err(CycleError));
    assert_eq!(Snapshot::of(&graph, 2), before);

    graph.swap(OperationId::new(1), OperationId::new(2)).unwrap();
    let crossed = evaluated(&instance, &orders(&[&[0, 3], &[2, 1]]));
    assert_eq!(Snapshot::of(&graph, 2), Snapshot::of(&crossed, 2));

    assert_eq!(
        graph.evaluate(&instance, &orders(&[&[3, 0], &[1, 2]])),
        Err(EvaluationError::Cycle)
    );
    assert_holds_no_result(&graph);
}

#[test]
fn reports_the_first_problem_with_the_orders() {
    let instance = job_shop();
    let mut graph = DisjunctiveGraph::new();
    let machine = MachineId::new(1);
    let operation = OperationId::new(1);
    let cases = [
        (
            orders(&[&[0, 3], &[6, 1, 5]]),
            EvaluationError::MachineOrderCount { expected: 3, found: 2 },
        ),
        (
            orders(&[&[0, 3], &[6, 8, 5], &[2, 4, 7]]),
            EvaluationError::UnknownOperation {
                machine,
                operation: OperationId::new(8),
            },
        ),
        (
            orders(&[&[0, 3], &[6, 1, 2], &[2, 4, 7]]),
            EvaluationError::MisplacedOperation {
                machine,
                operation: OperationId::new(2),
            },
        ),
        (
            orders(&[&[0, 3], &[1, 6, 1], &[]]),
            EvaluationError::RepeatedOperation { machine, operation },
        ),
        (orders(&[&[0, 3], &[5, 1], &[2, 4]]), EvaluationError::Cycle),
    ];
    for (machine_orders, expected) in cases {
        graph.evaluate(&instance, &orders(&[&[0, 3], &[], &[]])).unwrap();
        assert_eq!(graph.evaluate(&instance, &machine_orders), Err(expected));
        assert_holds_no_result(&graph);
    }
}

#[test]
fn refuses_an_open_shop() {
    let parameters = Parameters {
        shop: Shop::Open,
        jobs: 3,
        machines: 2,
        max_processing_time: NonZeroU32::new(9).unwrap(),
    };
    let instance = generate(&parameters, 0).unwrap();
    let mut graph = DisjunctiveGraph::new();
    assert_eq!(
        graph.evaluate(&instance, &[Vec::new(), Vec::new()]),
        Err(EvaluationError::OpenShop)
    );
}

/// A generated flow or job shop with up to 7 jobs on up to 5 machines. Half of
/// them take processing times from 0 to 2, so that zero lengths are common.
fn random_instance(seed: u64) -> Instance {
    let parameters = Parameters {
        shop: if seed.is_multiple_of(2) { Shop::Flow } else { Shop::Job },
        jobs: 1 + (scrambled(seed, 0) % 7) as usize,
        machines: 1 + (scrambled(seed, 1) % 5) as usize,
        max_processing_time: NonZeroU32::new(3).unwrap(),
    };
    let instance = generate(&parameters, seed).unwrap();
    if seed % 4 < 2 {
        instance
    } else {
        with_shorter_operations(&instance)
    }
}

/// Rebuilds `instance` with every processing time one less.
fn with_shorter_operations(instance: &Instance) -> Instance {
    let mut builder = Instance::builder(instance.shop(), instance.machine_count());
    for job in 0..instance.job_count() {
        let visits: Vec<Visit> = instance
            .job_operations(JobId::new(job))
            .map(|operation| {
                let operation = instance.operation(operation);
                Visit {
                    machine: operation.machine,
                    processing_time: operation.processing_time - 1,
                }
            })
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

/// Complete orders without a cycle: the jobs take turns in a random sequence,
/// and each turn appends the job's next operation to its machine's order.
/// Every arc then agrees with the sequence of turns.
fn acyclic_orders(instance: &Instance, salt: u64) -> Vec<Vec<OperationId>> {
    let mut routes: Vec<_> = (0..instance.job_count())
        .map(|job| instance.job_operations(JobId::new(job)))
        .collect();
    let turns: Vec<usize> = (0..routes.len())
        .flat_map(|job| std::iter::repeat_n(job, routes[job].len()))
        .collect();
    let mut machine_orders = vec![Vec::new(); instance.machine_count()];
    for turn in shuffled(turns.len(), salt) {
        let operation = routes[turns[turn]].next().unwrap();
        machine_orders[instance.operation(operation).machine.index()].push(operation);
    }
    machine_orders
}

/// Acyclic orders with some machines left unsequenced and some operations
/// left out.
fn partial_orders(instance: &Instance, salt: u64) -> Vec<Vec<OperationId>> {
    let mut machine_orders = acyclic_orders(instance, salt);
    let machine_count = machine_orders.len();
    for (machine, order) in machine_orders.iter_mut().enumerate() {
        if scrambled(salt, machine).is_multiple_of(4) {
            order.clear();
        }
        order.retain(|operation| !scrambled(salt, machine_count + operation.index()).is_multiple_of(3));
    }
    machine_orders
}

/// Complete orders that shuffle each machine's operations independently, so
/// they often form a cycle.
fn shuffled_orders(instance: &Instance, salt: u64) -> Vec<Vec<OperationId>> {
    let mut machine_orders = acyclic_orders(instance, salt);
    for (machine, order) in machine_orders.iter_mut().enumerate() {
        let shuffled_order = shuffled(order.len(), salt.wrapping_add(machine as u64 + 1));
        *order = shuffled_order.into_iter().map(|position| order[position]).collect();
    }
    machine_orders
}

fn routed(machine_orders: &[Vec<OperationId>]) -> Selection {
    Selection {
        machine_orders: machine_orders.to_vec(),
        job_orders: None,
    }
}

/// Heads, tails and makespan by a depth-first search over the arcs, sharing
/// no code with the evaluator.
#[derive(Debug, PartialEq)]
struct Reference {
    heads: Vec<i64>,
    tails: Vec<i64>,
    makespan: i64,
}

/// Returns the reference result for `machine_orders`, or `None` if the arcs
/// form a cycle.
fn reference(instance: &Instance, machine_orders: &[Vec<OperationId>]) -> Option<Reference> {
    let count = instance.operation_count();
    let mut predecessors = vec![Vec::new(); count];
    let mut successors = vec![Vec::new(); count];
    let routes = (0..instance.job_count()).map(|job| instance.job_operations(JobId::new(job)).collect::<Vec<_>>());
    for sequence in routes.chain(machine_orders.iter().cloned()) {
        for pair in sequence.windows(2) {
            predecessors[pair[1].index()].push(pair[0].index());
            successors[pair[0].index()].push(pair[1].index());
        }
    }
    let processing_times: Vec<i64> = (0..count)
        .map(|index| instance.operation(OperationId::new(index)).processing_time)
        .collect();
    let heads = longest_paths(&predecessors, &processing_times)?;
    let tails = longest_paths(&successors, &processing_times)?;
    let makespan = (0..count)
        .map(|operation| heads[operation] + processing_times[operation])
        .max()
        .unwrap_or(0);
    Some(Reference { heads, tails, makespan })
}

#[derive(Clone, Copy)]
enum Visited {
    Not,
    OnStack,
    Done(i64),
}

/// For each operation, the longest path through `neighbours`, adding each
/// neighbour's processing time, or `None` on a cycle.
fn longest_paths(neighbours: &[Vec<usize>], processing_times: &[i64]) -> Option<Vec<i64>> {
    fn visit(
        operation: usize,
        neighbours: &[Vec<usize>],
        processing_times: &[i64],
        visited: &mut [Visited],
    ) -> Option<i64> {
        match visited[operation] {
            Visited::Done(length) => return Some(length),
            Visited::OnStack => return None,
            Visited::Not => {}
        }
        visited[operation] = Visited::OnStack;
        let mut length = 0;
        for &neighbour in &neighbours[operation] {
            length = length.max(visit(neighbour, neighbours, processing_times, visited)? + processing_times[neighbour]);
        }
        visited[operation] = Visited::Done(length);
        Some(length)
    }

    let mut visited = vec![Visited::Not; neighbours.len()];
    (0..neighbours.len())
        .map(|operation| visit(operation, neighbours, processing_times, &mut visited))
        .collect()
}

const SEEDS: u64 = 400;

#[test]
fn complete_orders_agree_with_the_checker() {
    let mut graph = DisjunctiveGraph::new();
    let mut cycles = 0;
    for seed in 0..SEEDS {
        let instance = random_instance(seed);
        let machine_orders = acyclic_orders(&instance, seed);
        let selection = routed(&machine_orders);
        graph.evaluate(&instance, &machine_orders).unwrap();
        assert_eq!(instance.start_times(&selection).unwrap(), graph.heads(), "seed {seed}");
        assert_eq!(instance.recompute_cost(&selection), Ok(graph.makespan()), "seed {seed}");

        let machine_orders = shuffled_orders(&instance, seed);
        let checked = instance.start_times(&routed(&machine_orders));
        match graph.evaluate(&instance, &machine_orders) {
            Ok(()) => assert_eq!(checked.unwrap(), graph.heads(), "seed {seed}"),
            Err(error) => {
                assert_eq!(error, EvaluationError::Cycle, "seed {seed}");
                assert!(matches!(checked, Err(Violation::Cycle { .. })), "seed {seed}");
                cycles += 1;
            }
        }
    }
    assert!(cycles > 0);
}

#[test]
fn partial_orders_agree_with_the_reference() {
    let mut graph = DisjunctiveGraph::new();
    for seed in 0..SEEDS {
        let instance = random_instance(seed);
        let machine_orders = partial_orders(&instance, seed);
        graph.evaluate(&instance, &machine_orders).unwrap();
        let evaluation = Reference {
            heads: graph.heads().to_vec(),
            tails: graph.tails().to_vec(),
            makespan: graph.makespan(),
        };
        assert_eq!(Some(evaluation), reference(&instance, &machine_orders), "seed {seed}");
    }
}

#[test]
fn adjacent_swaps_match_an_evaluation_from_scratch() {
    let (mut accepted, mut rejected) = (0, 0);
    for seed in 0..SEEDS {
        let instance = random_instance(seed);
        let is_complete = !seed.is_multiple_of(3);
        let machine_orders = if is_complete {
            acyclic_orders(&instance, seed)
        } else {
            partial_orders(&instance, seed)
        };
        let mut graph = evaluated(&instance, &machine_orders);
        for step in 0..30 {
            let operation = OperationId::new(scrambled(seed, 1000 + step) as usize % instance.operation_count());
            let before = Snapshot::of(&graph, instance.machine_count());
            let mut swapped = before.machine_orders.clone();
            let order = &mut swapped[instance.operation(operation).machine.index()];
            let Some(position) = order.iter().position(|&listed| listed == operation) else {
                continue;
            };
            let Some(&next) = order.get(position + 1) else {
                continue;
            };
            order.swap(position, position + 1);

            match graph.swap(operation, next) {
                Ok(()) => {
                    let from_scratch = evaluated(&instance, &swapped);
                    assert_eq!(
                        Snapshot::of(&graph, instance.machine_count()),
                        Snapshot::of(&from_scratch, instance.machine_count()),
                        "seed {seed} step {step}"
                    );
                    accepted += 1;
                }
                Err(CycleError) => {
                    assert_eq!(
                        Snapshot::of(&graph, instance.machine_count()),
                        before,
                        "seed {seed} step {step}"
                    );
                    let has_cycle = if is_complete {
                        matches!(instance.start_times(&routed(&swapped)), Err(Violation::Cycle { .. }))
                    } else {
                        reference(&instance, &swapped).is_none()
                    };
                    assert!(has_cycle, "seed {seed} step {step}");
                    rejected += 1;
                }
            }
        }
    }
    assert!(accepted > 0 && rejected > 0, "{accepted} accepted, {rejected} rejected");
}

#[test]
fn critical_paths_are_tight_and_blocks_split_them_by_machine() {
    let mut graph = DisjunctiveGraph::new();
    for seed in 0..SEEDS {
        let instance = random_instance(seed);
        let machine_orders = if scrambled(seed, 2).is_multiple_of(2) {
            acyclic_orders(&instance, seed)
        } else {
            partial_orders(&instance, seed)
        };
        graph.evaluate(&instance, &machine_orders).unwrap();
        let path = graph.critical_path();
        let heads = graph.heads();
        let operation = |id: OperationId| instance.operation(id);

        assert_eq!(heads[path[0].index()], 0, "seed {seed}");
        let length: i64 = path.iter().map(|&id| operation(id).processing_time).sum();
        assert_eq!(length, graph.makespan(), "seed {seed}");
        for pair in path.windows(2) {
            let (from, to) = (pair[0], pair[1]);
            assert_eq!(
                heads[from.index()] + operation(from).processing_time,
                heads[to.index()],
                "seed {seed}"
            );
            let is_job_arc = operation(from).job == operation(to).job && to.index() == from.index() + 1;
            let machine_order = &machine_orders[operation(from).machine.index()];
            let is_machine_arc = machine_order.windows(2).any(|arc| arc == pair);
            assert!(is_job_arc || is_machine_arc, "seed {seed}: {pair:?}");
        }

        let blocks = blocks(&graph);
        assert_eq!(blocks.concat(), path, "seed {seed}");
        let block_machines: Vec<MachineId> = blocks
            .iter()
            .map(|block| {
                let machine = operation(block[0]).machine;
                assert!(block.iter().all(|&id| operation(id).machine == machine), "seed {seed}");
                machine
            })
            .collect();
        assert!(block_machines.windows(2).all(|pair| pair[0] != pair[1]), "seed {seed}");
    }
}
