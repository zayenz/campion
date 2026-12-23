//! Giffler and Thompson's algorithm against the brute-force oracle, its
//! dispatching rules, its active schedules, its tie-breaking and its refusal of open shops.

use std::num::NonZeroU32;

use campion_core::{Limits, Solution, SolutionChecker, Status};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::giffler_thompson::{self, Rule};
use campion_shop_scheduling::{ClassError, Instance, MachineId, Operation, OperationId, Shop, Visit, brute_force};
use proptest::prelude::*;

fn visit(machine: usize, processing_time: i64) -> Visit {
    Visit {
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn ids(operations: &[usize]) -> Vec<OperationId> {
    operations.iter().copied().map(OperationId::new).collect()
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Short times make ties common. Every rule's schedule passes the
    /// checker, is no shorter than the optimum, and is reported optimal only
    /// at the optimum, while the lower bound never exceeds it.
    #[test]
    fn every_rule_agrees_with_the_oracle(
        is_flow_shop in any::<bool>(),
        jobs in 0_usize..=4,
        machines in 1_usize..=3,
        max_processing_time in 1_u32..=6,
        seed in any::<u64>(),
    ) {
        let parameters = Parameters {
            shop: if is_flow_shop { Shop::Flow } else { Shop::Job },
            jobs,
            machines,
            max_processing_time: NonZeroU32::new(max_processing_time).unwrap(),
        };
        let instance = generate(&parameters, seed).unwrap();
        let oracle = brute_force::solve(&instance, Limits::default()).unwrap();
        let optimum = oracle.outcome.solution().unwrap().cost();

        prop_assert!(giffler_thompson::solve(&instance, Rule::Spt).unwrap().lower_bound <= optimum);
        for rule in Rule::ALL {
            let schedule = giffler_thompson::solve(&instance, rule).unwrap();
            let checked = Solution::new(schedule.selection.clone(), schedule.makespan).unwrap();
            prop_assert_eq!(instance.check(&checked), Ok(()));
            prop_assert!(schedule.makespan >= optimum, "{rule:?}");

            let outcome = schedule.into_outcome();
            if outcome.status() == Status::Optimal {
                prop_assert_eq!(outcome.solution().unwrap().cost(), optimum);
            }
        }
    }
}

/// Returns jobs whose routes visit any of three machines in any order, with
/// processing times short enough to make zero lengths and ties common.
fn routes_with_empty_operations() -> impl Strategy<Value = Vec<Vec<Visit>>> {
    let route = (
        1_usize..=3,
        Just(vec![0, 1, 2]).prop_shuffle(),
        [0_i64..=2, 0..=2, 0..=2],
    )
        .prop_map(|(length, machines, processing_times)| {
            let visits = machines.into_iter().zip(processing_times);
            visits
                .take(length)
                .map(|(machine, processing_time)| visit(machine, processing_time))
                .collect()
        });
    proptest::collection::vec(route, 1..=5)
}

/// Returns an operation that could start earlier than in `starts` while every
/// other operation keeps its start, or `None` if the schedule is active.
fn early_operation(instance: &Instance, starts: &[i64]) -> Option<OperationId> {
    let operations = || (0..instance.operation_count()).map(OperationId::new);
    let completion = |operation: OperationId| starts[operation.index()] + instance.operation(operation).processing_time;
    operations().find(|&operation| {
        let Operation {
            job,
            machine,
            processing_time,
        } = instance.operation(operation);
        let ready = instance
            .job_operations(job)
            .take_while(|&earlier| earlier != operation)
            .map(completion)
            .max()
            .unwrap_or(0);
        let others: Vec<OperationId> = operations()
            .filter(|&other| other != operation && instance.operation(other).machine == machine)
            .collect();
        (ready..starts[operation.index()]).any(|start| {
            others
                .iter()
                .all(|&other| start + processing_time <= starts[other.index()] || completion(other) <= start)
        })
    })
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn every_rule_builds_an_active_schedule(routes in routes_with_empty_operations()) {
        let mut builder = Instance::builder(Shop::Job, 3);
        for route in &routes {
            builder.add_job(route).unwrap();
        }
        let instance = builder.build().unwrap();

        for rule in Rule::ALL {
            let schedule = giffler_thompson::solve(&instance, rule).unwrap();
            let starts = instance.start_times(&schedule.selection).unwrap();
            prop_assert_eq!(early_operation(&instance, &starts), None, "{:?}", rule);
        }
    }
}

/// Once operation 0 is scheduled, operations 1 and 2 both can complete at
/// time 1. Operation 1 is empty, so running it first would leave an idle gap
/// ahead of it that operation 2 fits in, and a makespan of 2.
#[test]
fn an_empty_operation_does_not_hold_back_a_longer_one() {
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 1), visit(1, 0)]).unwrap();
    builder.add_job(&[visit(1, 1), visit(0, 0)]).unwrap();
    let instance = builder.build().unwrap();

    for rule in Rule::ALL {
        assert_eq!(
            giffler_thompson::solve(&instance, rule).unwrap().makespan,
            1,
            "{rule:?}"
        );
    }
}

/// Jobs 0 and 1 both start on machine 0 with the same time and the same
/// remaining work, so every rule ties and runs job 0 first.
#[test]
fn breaks_ties_by_operation_id() {
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 2), visit(1, 3)]).unwrap();
    builder.add_job(&[visit(0, 2), visit(1, 3)]).unwrap();
    let instance = builder.build().unwrap();

    for rule in Rule::ALL {
        let schedule = giffler_thompson::solve(&instance, rule).unwrap();
        assert_eq!(
            schedule.selection.machine_orders,
            [ids(&[0, 2]), ids(&[1, 3])],
            "{rule:?}"
        );
    }
}

/// All three jobs start on machine 0 and so form the first conflict set. Job
/// 0 is one long operation; jobs 1 and 2 hold a short first operation and
/// more work on machine 1.
#[test]
fn each_rule_picks_its_own_operation_from_the_conflict_set() {
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 5)]).unwrap(); // operation 0, work 5
    builder.add_job(&[visit(0, 1), visit(1, 6)]).unwrap(); // operations 1 and 2, work 7
    builder.add_job(&[visit(0, 2), visit(1, 1)]).unwrap(); // operations 3 and 4, work 3
    let instance = builder.build().unwrap();

    let first_on_machine_0 = |rule| {
        giffler_thompson::solve(&instance, rule)
            .unwrap()
            .selection
            .machine_orders[0][0]
    };

    assert_eq!(first_on_machine_0(Rule::Spt), OperationId::new(1));
    assert_eq!(first_on_machine_0(Rule::Lpt), OperationId::new(0));
    assert_eq!(first_on_machine_0(Rule::Mwkr), OperationId::new(1));
    assert_eq!(first_on_machine_0(Rule::Lwkr), OperationId::new(3));
}

#[test]
fn reports_feasible_with_the_lower_bound_short_of_it() {
    // Both jobs need machine 0 then machine 1 for 2 each: the bound is 4 but
    // every schedule takes 6.
    let mut builder = Instance::builder(Shop::Job, 2);
    builder.add_job(&[visit(0, 2), visit(1, 2)]).unwrap();
    builder.add_job(&[visit(0, 2), visit(1, 2)]).unwrap();
    let instance = builder.build().unwrap();

    let schedule = giffler_thompson::solve(&instance, Rule::default()).unwrap();

    assert_eq!((schedule.makespan, schedule.lower_bound), (6, 4));
    let outcome = schedule.into_outcome();
    assert_eq!(outcome.status(), Status::Feasible);
    assert_eq!(outcome.bound(), Some(4));
}

#[test]
fn refuses_open_shops() {
    let mut builder = Instance::builder(Shop::Open, 2);
    builder.add_job(&[visit(0, 3), visit(1, 6)]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(
        giffler_thompson::solve(&instance, Rule::default()),
        Err(ClassError::Shop {
            required: Shop::Job,
            found: Shop::Open,
        })
    );
}
