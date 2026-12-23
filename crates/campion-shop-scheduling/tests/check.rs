use campion_core::{CheckError, Solution, SolutionChecker};
use campion_shop_scheduling::{Instance, JobId, MachineId, OperationId, Order, Selection, Shop, Violation, Visit};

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

fn routed(machine_orders: &[&[usize]]) -> Selection {
    Selection {
        machine_orders: orders(machine_orders),
        job_orders: None,
    }
}

fn open(machine_orders: &[&[usize]], job_orders: &[&[usize]]) -> Selection {
    Selection {
        machine_orders: orders(machine_orders),
        job_orders: Some(orders(job_orders)),
    }
}

/// Three jobs on two machines in a flow shop:
///
/// | Job | Operations | p on M0 | p on M1 |
/// |---|---|---|---|
/// | 0 | 0, 1 | 3 | 2 |
/// | 1 | 2, 3 | 1 | 4 |
/// | 2 | 4, 5 | 2 | 1 |
fn flow_shop() -> Instance {
    instance(
        Shop::Flow,
        2,
        &[&[(0, 3), (1, 2)], &[(0, 1), (1, 4)], &[(0, 2), (1, 1)]],
    )
}

/// Three jobs on three machines in a job shop, with each visit as
/// (operation) machine p:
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

/// M0 runs 0, 3; M1 runs 6, 1, 5; M2 runs 2, 4, 7. Operation 5 completes last,
/// at 9 + 4 = 13.
fn job_shop_selection() -> Selection {
    routed(&[&[0, 3], &[6, 1, 5], &[2, 4, 7]])
}

/// Two jobs on two machines in an open shop:
///
/// | Job | Operations | p on M0 | p on M1 |
/// |---|---|---|---|
/// | 0 | 0, 1 | 3 | 2 |
/// | 1 | 2, 3 | 1 | 4 |
fn open_shop() -> Instance {
    instance(Shop::Open, 2, &[&[(0, 3), (1, 2)], &[(0, 1), (1, 4)]])
}

/// Job 0 visits M1 first, job 1 visits M0 first. Operation 3 completes last,
/// at 2 + 4 = 6.
fn open_shop_selection() -> Selection {
    open(&[&[2, 0], &[1, 3]], &[&[1, 0], &[2, 3]])
}

fn violation(instance: &Instance, selection: Selection) -> Violation {
    instance.recompute_cost(&selection).unwrap_err()
}

#[test]
fn accepts_a_permutation_flow_schedule() {
    let selection = routed(&[&[0, 2, 4], &[1, 3, 5]]);
    assert_eq!(flow_shop().start_times(&selection), Ok(vec![0, 3, 3, 5, 4, 9]));
    assert_eq!(flow_shop().check(&Solution::new(selection, 10).unwrap()), Ok(()));
}

#[test]
fn accepts_a_flow_schedule_that_reorders_jobs_between_machines() {
    // M0 runs jobs 1, 0, 2 and M1 runs jobs 1, 2, 0.
    let selection = routed(&[&[2, 0, 4], &[3, 5, 1]]);
    assert_eq!(flow_shop().start_times(&selection), Ok(vec![1, 7, 0, 1, 4, 6]));
    assert_eq!(flow_shop().check(&Solution::new(selection, 9).unwrap()), Ok(()));
}

#[test]
fn accepts_a_job_shop_schedule() {
    let selection = job_shop_selection();
    assert_eq!(job_shop().start_times(&selection), Ok(vec![0, 4, 6, 3, 8, 9, 0, 9]));
    assert_eq!(job_shop().check(&Solution::new(selection, 13).unwrap()), Ok(()));
}

#[test]
fn accepts_an_open_shop_schedule() {
    let selection = open_shop_selection();
    assert_eq!(open_shop().start_times(&selection), Ok(vec![2, 0, 0, 2]));
    assert_eq!(open_shop().check(&Solution::new(selection, 6).unwrap()), Ok(()));
}

#[test]
fn an_instance_without_jobs_has_makespan_zero() {
    let instance = instance(Shop::Job, 2, &[]);
    assert_eq!(instance.recompute_cost(&routed(&[&[], &[]])), Ok(0));
}

#[test]
fn rejects_a_wrong_claimed_makespan() {
    let claimed = Solution::new(job_shop_selection(), 12).unwrap();
    assert_eq!(
        job_shop().check(&claimed),
        Err(CheckError::WrongCost {
            claimed: 12,
            recomputed: 13
        })
    );
}

#[test]
fn rejects_the_wrong_number_of_orders() {
    assert_eq!(
        violation(&job_shop(), routed(&[&[0, 3], &[6, 1, 5]])),
        Violation::MachineOrderCount { expected: 3, found: 2 }
    );
    assert_eq!(
        violation(&open_shop(), open(&[&[2, 0], &[1, 3]], &[&[1, 0]])),
        Violation::JobOrderCount { expected: 2, found: 1 }
    );
}

#[test]
fn requires_job_orders_in_an_open_shop_only() {
    assert_eq!(
        violation(&open_shop(), routed(&[&[2, 0], &[1, 3]])),
        Violation::MissingJobOrders
    );
    let mut selection = job_shop_selection();
    selection.job_orders = Some(orders(&[&[0, 1, 2], &[3, 4, 5], &[6, 7]]));
    assert_eq!(violation(&job_shop(), selection), Violation::UnexpectedJobOrders);
}

#[test]
fn rejects_a_machine_order_with_a_wrong_operation() {
    let first_machine = Order::Machine(MachineId::new(0));
    let operation = OperationId::new;
    let cases = [
        (
            routed(&[&[0, 8], &[6, 1, 5], &[2, 4, 7]]),
            Violation::UnknownOperation {
                order: first_machine,
                operation: operation(8),
            },
        ),
        (
            routed(&[&[0, 3, 1], &[6, 1, 5], &[2, 4, 7]]),
            Violation::MisplacedOperation {
                order: first_machine,
                operation: operation(1),
            },
        ),
        (
            routed(&[&[0, 3, 0], &[6, 1, 5], &[2, 4, 7]]),
            Violation::RepeatedOperation {
                order: first_machine,
                operation: operation(0),
            },
        ),
        (
            routed(&[&[0, 3], &[6, 5], &[2, 4, 7]]),
            Violation::MissingOperation {
                order: Order::Machine(MachineId::new(1)),
                operation: operation(1),
            },
        ),
    ];
    for (selection, expected) in cases {
        assert_eq!(violation(&job_shop(), selection), expected);
    }
}

#[test]
fn rejects_a_job_order_with_a_wrong_operation() {
    let machine_orders: &[&[usize]] = &[&[2, 0], &[1, 3]];
    let first_job = Order::Job(JobId::new(0));
    let operation = OperationId::new;
    let cases = [
        (
            open(machine_orders, &[&[1, 4], &[2, 3]]),
            Violation::UnknownOperation {
                order: first_job,
                operation: operation(4),
            },
        ),
        (
            open(machine_orders, &[&[1, 2], &[2, 3]]),
            Violation::MisplacedOperation {
                order: first_job,
                operation: operation(2),
            },
        ),
        (
            open(machine_orders, &[&[1, 1], &[2, 3]]),
            Violation::RepeatedOperation {
                order: first_job,
                operation: operation(1),
            },
        ),
        (
            open(machine_orders, &[&[1, 0], &[3]]),
            Violation::MissingOperation {
                order: Order::Job(JobId::new(1)),
                operation: operation(2),
            },
        ),
    ];
    for (selection, expected) in cases {
        assert_eq!(violation(&open_shop(), selection), expected);
    }
}

#[test]
fn rejects_machine_orders_that_close_a_cycle() {
    // Job 0 visits M0 then M1 (operations 0, 1), job 1 visits M1 then M0
    // (operations 2, 3). M0 runs 3 before 0 and M1 runs 1 before 2.
    let instance = instance(Shop::Job, 2, &[&[(0, 1), (1, 1)], &[(1, 1), (0, 1)]]);
    assert_eq!(
        violation(&instance, routed(&[&[3, 0], &[1, 2]])),
        Violation::Cycle {
            operations: ids(&[0, 1, 2, 3])
        }
    );
}

#[test]
fn reports_the_cycle_and_not_the_operations_it_blocks() {
    // Operation 0 of job 0 waits on M1 behind the cycle 1 → 2 → 3 → 4 of jobs
    // 1 and 2.
    let instance = instance(Shop::Job, 2, &[&[(1, 1)], &[(0, 1), (1, 1)], &[(1, 1), (0, 1)]]);
    assert_eq!(
        violation(&instance, routed(&[&[4, 1], &[2, 3, 0]])),
        Violation::Cycle {
            operations: ids(&[1, 2, 3, 4])
        }
    );
}

#[test]
fn rejects_open_shop_job_orders_that_close_a_cycle() {
    // The machine orders alone are acyclic. Job 0 then runs 0 before 1 and
    // job 1 runs 3 before 2, which closes 0 → 1 → 3 → 2 → 0.
    assert_eq!(
        violation(&open_shop(), open(&[&[2, 0], &[1, 3]], &[&[0, 1], &[3, 2]])),
        Violation::Cycle {
            operations: ids(&[0, 1, 3, 2])
        }
    );
}
