//! The brute-force oracle on hand-solved instances, its refusals and limits,
//! and its independence from the input order of the jobs.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_shop_scheduling::brute_force::{BruteForceError, solve};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::{Instance, JobId, MachineId, Shop, Visit};
use proptest::prelude::*;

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

/// Solves `instance` without limits, checks that the selection is optimal and
/// that the checker agrees with its makespan, and returns the makespan.
fn optimum(instance: &Instance) -> i64 {
    let report = solve(instance, Limits::default()).unwrap();
    let Outcome::Optimal { solution, .. } = report.outcome else {
        panic!("an unlimited solve is optimal, not {:?}", report.outcome.status())
    };
    assert_eq!(instance.check(&solution), Ok(()));
    solution.cost()
}

/// Two machines, with processing times (3, 6), (5, 2) and (1, 2). Johnson's
/// rule orders the jobs 2, 0, 1, which completes at 12, and its order is
/// optimal for F2||Cmax.
#[test]
fn finds_the_makespan_of_a_flow_shop() {
    let flow_shop = instance(
        Shop::Flow,
        2,
        &[&[(0, 3), (1, 6)], &[(0, 5), (1, 2)], &[(0, 1), (1, 2)]],
    );
    assert_eq!(optimum(&flow_shop), 12);
}

/// Each job visits the three machines in its own route:
///
/// | Job | Route as machine (p) |
/// |---|---|
/// | 0 | 0 (3), 1 (2), 2 (2) |
/// | 1 | 1 (3), 0 (2), 2 (1) |
/// | 2 | 2 (4), 1 (1), 0 (2) |
///
/// Machine 0 carries 7, so a makespan of 7 keeps it busy from 0, and jobs 0
/// and 2, each of length 7, start at 0 and never wait. Then job 0 is on
/// machine 1 over [3, 5) and job 2 over [4, 5), which clash, so the optimum
/// is at least 8. Machine 0 running jobs 0, 1, 2, machine 1 running 1, 0, 2
/// and machine 2 running 2, 0, 1 completes at 8.
#[test]
fn finds_the_makespan_of_a_job_shop() {
    let job_shop = instance(
        Shop::Job,
        3,
        &[
            &[(0, 3), (1, 2), (2, 2)],
            &[(1, 3), (0, 2), (2, 1)],
            &[(2, 4), (1, 1), (0, 2)],
        ],
    );
    assert_eq!(optimum(&job_shop), 8);
}

/// Two machines, with processing times (3, 1), (1, 3) and (2, 2). Each
/// machine carries 6, which bounds the makespan, and an open shop on two
/// machines reaches the larger of its machine loads and job lengths
/// (Gonzalez and Sahni, 1976). With the visits as fixed routes, the jobs would
/// form a flow shop whose least makespan is 7.
#[test]
fn finds_the_makespan_of_an_open_shop() {
    let jobs: &[&[(usize, i64)]] = &[&[(0, 3), (1, 1)], &[(0, 1), (1, 3)], &[(0, 2), (1, 2)]];
    assert_eq!(optimum(&instance(Shop::Open, 2, jobs)), 6);
    assert_eq!(optimum(&instance(Shop::Flow, 2, jobs)), 7);
}

#[test]
fn an_instance_without_jobs_has_makespan_zero() {
    assert_eq!(optimum(&instance(Shop::Job, 2, &[])), 0);
}

/// Six jobs that each visit all three machines give 720³ machine orders.
#[test]
fn refuses_an_instance_with_too_many_selections() {
    let job: &[(usize, i64)] = &[(0, 1), (1, 1), (2, 1)];
    let too_large = instance(Shop::Flow, 3, &[job; 6]);
    assert_eq!(
        solve(&too_large, Limits::default()).unwrap_err(),
        BruteForceError::TooManySelections
    );
}

/// The job shop of `finds_the_makespan_of_a_job_shop`.
fn job_shop() -> Instance {
    instance(
        Shop::Job,
        3,
        &[
            &[(0, 3), (1, 2), (2, 2)],
            &[(1, 3), (0, 2), (2, 1)],
            &[(2, 4), (1, 1), (0, 2)],
        ],
    )
}

#[test]
fn a_node_limit_stops_short_of_optimal() {
    let five_nodes = Limits {
        nodes: Some(5),
        ..Limits::default()
    };
    let report = solve(&job_shop(), five_nodes).unwrap();
    assert_eq!(report.outcome.status(), Status::Feasible);
    assert_eq!(report.statistics.nodes, 5);

    let no_nodes = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let report = solve(&job_shop(), no_nodes).unwrap();
    assert_eq!(report.outcome.status(), Status::Unknown);
    assert_eq!(report.statistics.nodes, 0);
}

#[test]
fn a_time_limit_never_reports_optimal() {
    let no_time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    let report = solve(&job_shop(), no_time).unwrap();
    assert_eq!(report.outcome.status(), Status::Unknown);
}

/// Builds `instance` again with its jobs in `order`: the new job i is the old
/// job `order[i]`.
fn reordered(instance: &Instance, order: &[usize]) -> Instance {
    let mut builder = Instance::builder(instance.shop(), instance.machine_count());
    for &old in order {
        let visits: Vec<Visit> = instance
            .job_operations(JobId::new(old))
            .map(|operation| {
                let operation = instance.operation(operation);
                Visit {
                    machine: operation.machine,
                    processing_time: operation.processing_time,
                }
            })
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

const SHOPS: [Shop; 3] = [Shop::Flow, Shop::Job, Shop::Open];

/// A small generated shop of at most six operations, with an order of its
/// jobs.
fn instance_and_order() -> impl Strategy<Value = (Instance, Vec<usize>)> {
    (0..SHOPS.len(), 1..=3_usize, any::<u64>())
        .prop_flat_map(|(shop, machines, seed)| (Just((shop, machines, seed)), 0..=6 / machines))
        .prop_flat_map(|((shop, machines, seed), jobs)| {
            let parameters = Parameters {
                shop: SHOPS[shop],
                jobs,
                machines,
                max_processing_time: NonZeroU32::new(6).unwrap(),
            };
            let instance = generate(&parameters, seed).unwrap();
            let order = Just((0..jobs).collect::<Vec<_>>()).prop_shuffle();
            (Just(instance), order)
        })
}

proptest! {
    #[test]
    fn the_optimum_does_not_depend_on_the_order_of_the_jobs((instance, order) in instance_and_order()) {
        prop_assert_eq!(optimum(&reordered(&instance, &order)), optimum(&instance));
    }
}
