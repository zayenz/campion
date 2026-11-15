//! The brute-force oracle on hand-solved instances, its refusals and limits,
//! and its independence from the input order of the jobs.

use std::time::Duration;

use campion_core::{Limits, Outcome, SolutionChecker, Status};
use campion_machine_scheduling::brute_force::{BruteForceError, solve};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{
    CostFunction, Instance, InstanceBuilder, JobId, MachineId, Machines, Objective, Step,
};
use proptest::prelude::*;

/// A job's processing time, release date, due date and weight.
struct Job {
    processing_time: i64,
    release_date: i64,
    due_date: Option<i64>,
    weight: i64,
}

const fn job(processing_time: i64) -> Job {
    Job {
        processing_time,
        release_date: 0,
        due_date: None,
        weight: 1,
    }
}

fn instance(machines: Machines, objective: Objective, jobs: &[Job], precedences: &[(usize, usize)]) -> Instance {
    let mut builder = Instance::builder(machines, objective);
    for job in jobs {
        let id = builder.add_job(job.processing_time).unwrap();
        builder.set_release_date(id, job.release_date).unwrap();
        if let Some(due_date) = job.due_date {
            builder.set_due_date(id, due_date).unwrap();
        }
        builder.set_weight(id, job.weight).unwrap();
    }
    add_precedences(&mut builder, precedences);
    builder.build().unwrap()
}

fn add_precedences(builder: &mut InstanceBuilder, precedences: &[(usize, usize)]) {
    for &(before, after) in precedences {
        builder.add_precedence(JobId::new(before), JobId::new(after)).unwrap();
    }
}

/// Solves `instance` without limits, checks that the schedule is optimal and
/// that the checker agrees with its cost, and returns the cost.
fn optimum(instance: &Instance) -> i64 {
    let report = solve(instance, Limits::default()).unwrap();
    let Outcome::Optimal(solution) = report.outcome else {
        panic!("an unlimited solve is optimal, not {:?}", report.outcome.status())
    };
    assert_eq!(instance.check(&solution), Ok(()));
    solution.cost()
}

/// Five jobs of processing times 3, 3, 2, 2 and 2 on two machines would
/// finish by 6 as {3, 3} and {2, 2, 2}, but jobs 0 and 1 cannot start before
/// job 2 completes at 2. Together on one machine they end at 8. Apart, each
/// machine has room for one job of 2 before its job of 3, so one job of 2
/// comes after, and ends at 7.
#[test]
fn finds_the_makespan_on_identical_machines_with_precedences() {
    let jobs = [job(3), job(3), job(2), job(2), job(2)];
    let instance = instance(
        Machines::Identical { count: 2 },
        Objective::Makespan,
        &jobs,
        &[(2, 0), (2, 1)],
    );
    assert_eq!(optimum(&instance), 7);
}

/// Pinedo, Scheduling, example 3.2.5 of 1|r_j|Lmax: the order 0, 2, 3, 1 is
/// optimal with Lmax = 5.
#[test]
fn finds_the_maximum_lateness_with_release_dates() {
    let jobs = [(4, 0, 8), (2, 1, 12), (6, 3, 11), (5, 5, 10)].map(|(processing_time, release_date, due_date)| Job {
        release_date,
        due_date: Some(due_date),
        ..job(processing_time)
    });
    let instance = instance(Machines::Single, Objective::MaxLateness, &jobs, &[]);
    assert_eq!(optimum(&instance), 5);
}

/// Smith's order 1, 2, 0 would cost 15, but job 0 must come before job 1.
/// The orders 0, 1, 2 and 2, 0, 1 then cost 27, and 0, 2, 1 costs 31.
#[test]
fn finds_the_weighted_completion_with_a_precedence() {
    let jobs = [(3, 1), (1, 3), (2, 2)].map(|(processing_time, weight)| Job {
        weight,
        ..job(processing_time)
    });
    let instance = instance(Machines::Single, Objective::WeightedCompletion, &jobs, &[(0, 1)]);
    assert_eq!(optimum(&instance), 27);
}

/// Jobs 0 and 1 both take 2 and are due at 3, so one of them is late. Jobs 2
/// and 3 fit after the other, job 3 from its release date 4.
#[test]
fn finds_the_late_jobs_with_a_release_date() {
    let jobs = [(2, 0, 3), (2, 0, 3), (2, 0, 6), (3, 4, 7)].map(|(processing_time, release_date, due_date)| Job {
        release_date,
        due_date: Some(due_date),
        ..job(processing_time)
    });
    let instance = instance(Machines::Single, Objective::LateJobs, &jobs, &[]);
    assert_eq!(optimum(&instance), 1);
}

/// Three jobs of 3 due at 3 on two machines. Job 0 waits for job 2, so it is
/// late whatever the schedule, and jobs 1 and 2 can both be on time.
#[test]
fn finds_the_weighted_late_jobs_on_identical_machines_with_a_precedence() {
    let jobs = [4, 5, 1].map(|weight| Job {
        due_date: Some(3),
        weight,
        ..job(3)
    });
    let instance = instance(
        Machines::Identical { count: 2 },
        Objective::WeightedLateJobs,
        &jobs,
        &[(2, 0)],
    );
    assert_eq!(optimum(&instance), 4);
}

/// Of the six orders, 2, 1, 0 costs 4, 2, 0, 1 costs 5 and the others 7 or
/// more.
#[test]
fn finds_the_weighted_tardiness() {
    let instance = weighted_tardiness();
    assert_eq!(optimum(&instance), 4);
}

fn weighted_tardiness() -> Instance {
    let jobs = [(2, 2, 1), (3, 4, 2), (1, 2, 3)].map(|(processing_time, due_date, weight)| Job {
        due_date: Some(due_date),
        weight,
        ..job(processing_time)
    });
    instance(Machines::Single, Objective::WeightedTardiness, &jobs, &[])
}

/// On two unrelated machines, job 0 completes by 2 on machine 0 at step cost
/// 0, and job 1 must follow it. Job 1 then completes at 3 on machine 1 at
/// weighted lateness 2·(3 − 1) = 4, and later anywhere else.
#[test]
fn finds_the_maximum_cost_on_unrelated_machines_with_a_precedence() {
    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::MaxCost);
    let stepped = builder.add_unrelated_job(&[2, 4]).unwrap();
    let steps = [Step { time: 0, cost: 0 }, Step { time: 3, cost: 10 }];
    builder.set_step_cost(stepped, &steps).unwrap();
    let late = builder.add_unrelated_job(&[3, 1]).unwrap();
    builder.set_due_date(late, 1).unwrap();
    builder.set_weight(late, 2).unwrap();
    add_precedences(&mut builder, &[(0, 1)]);
    let instance = builder.build().unwrap();

    assert_eq!(optimum(&instance), 4);
}

#[test]
fn an_instance_without_jobs_costs_nothing() {
    let instance = instance(Machines::Identical { count: 3 }, Objective::Makespan, &[], &[]);
    assert_eq!(optimum(&instance), 0);
}

#[test]
fn refuses_a_preemptive_instance() {
    let mut builder = Instance::builder(Machines::Single, Objective::Makespan);
    builder.add_job(1).unwrap();
    builder.allow_preemption();
    let instance = builder.build().unwrap();

    assert_eq!(
        solve(&instance, Limits::default()),
        Err(BruteForceError::PreemptionAllowed)
    );
}

/// 12! is above the limit of 2²⁶ schedules, and so is 9!·2⁹.
#[test]
fn refuses_an_instance_with_too_many_schedules() {
    let single = instance(Machines::Single, Objective::Makespan, &[(); 12].map(|()| job(1)), &[]);
    let parallel = instance(
        Machines::Identical { count: 2 },
        Objective::Makespan,
        &[(); 9].map(|()| job(1)),
        &[],
    );
    for instance in [single, parallel] {
        assert_eq!(
            solve(&instance, Limits::default()),
            Err(BruteForceError::TooManySchedules)
        );
    }
}

#[test]
fn stopping_on_a_node_limit_keeps_the_best_schedule_so_far() {
    let instance = weighted_tardiness();
    let limits = Limits {
        nodes: Some(5),
        ..Limits::default()
    };

    let report = solve(&instance, limits).unwrap();

    // The first five orders are 0, 1, 2 to 2, 0, 1, of which 2, 0, 1 is best.
    let Outcome::Feasible { solution, lower_bound } = report.outcome else {
        panic!("a stopped solve is not {:?}", report.outcome.status())
    };
    assert_eq!((solution.cost(), lower_bound), (5, None));
    assert_eq!(instance.check(&solution), Ok(()));
    assert_eq!(report.statistics.nodes, 5);
}

#[test]
fn a_limit_that_allows_every_schedule_is_optimal() {
    let limits = Limits {
        nodes: Some(6),
        ..Limits::default()
    };
    let report = solve(&weighted_tardiness(), limits).unwrap();
    assert_eq!(report.outcome.status(), Status::Optimal);
}

#[test]
fn stopping_before_any_schedule_is_unknown() {
    let no_nodes = Limits {
        nodes: Some(0),
        ..Limits::default()
    };
    let no_time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };
    for limits in [no_nodes, no_time] {
        let report = solve(&weighted_tardiness(), limits).unwrap();
        assert_eq!(report.outcome, Outcome::Unknown { lower_bound: None });
    }
}

/// Rebuilds `instance` with its jobs in a new order: job k of the result is
/// job `order[k]` of `instance`.
fn reordered(instance: &Instance, order: &[usize]) -> Instance {
    let new_ids: Vec<JobId> = {
        let mut ids = vec![JobId::new(0); order.len()];
        for (new, &old) in order.iter().enumerate() {
            ids[old] = JobId::new(new);
        }
        ids
    };
    let mut builder = Instance::builder(instance.machines().clone(), instance.objective());
    for &old in order {
        let old = JobId::new(old);
        let new = match instance.processing_time(old) {
            Some(processing_time) => builder.add_job(processing_time),
            None => {
                let times: Vec<i64> = (0..instance.machine_count())
                    .map(|machine| instance.duration(old, MachineId::new(machine)))
                    .collect();
                builder.add_unrelated_job(&times)
            }
        }
        .unwrap();
        builder.set_release_date(new, instance.release_date(old)).unwrap();
        if let Some(due_date) = instance.due_date(old) {
            builder.set_due_date(new, due_date).unwrap();
        }
        builder.set_weight(new, instance.weight(old)).unwrap();
        if instance.objective() == Objective::MaxCost
            && let Some(CostFunction::Steps(steps)) = instance.cost_function(old)
        {
            builder.set_step_cost(new, steps).unwrap();
        }
    }
    for precedence in instance.precedences() {
        let (before, after) = (new_ids[precedence.before.index()], new_ids[precedence.after.index()]);
        builder.add_precedence(before, after).unwrap();
    }
    builder.build().unwrap()
}

const ENVIRONMENTS: [Environment; 4] = [
    Environment::Single,
    Environment::Identical { machines: 2 },
    Environment::Uniform {
        machines: 2,
        max_speed: 3,
    },
    Environment::Unrelated { machines: 2 },
];

const OBJECTIVES: [Objective; 7] = [
    Objective::Makespan,
    Objective::MaxLateness,
    Objective::WeightedCompletion,
    Objective::LateJobs,
    Objective::WeightedLateJobs,
    Objective::WeightedTardiness,
    Objective::MaxCost,
];

/// A small generated instance with release dates, due dates, weights,
/// precedences and, under fmax, step costs, with an order of its jobs.
fn instance_and_order() -> impl Strategy<Value = (Instance, Vec<usize>)> {
    (0..=5_usize, 0..ENVIRONMENTS.len(), 0..OBJECTIVES.len(), any::<u64>()).prop_flat_map(
        |(jobs, environment, objective, seed)| {
            let objective = OBJECTIVES[objective];
            let parameters = Parameters {
                jobs,
                environment: ENVIRONMENTS[environment],
                objective,
                max_processing_time: 6,
                max_release_date: Some(8),
                max_due_date: Some(15),
                max_weight: Some(4),
                max_steps: (objective == Objective::MaxCost).then_some(3),
                precedence_percent: 25,
                preemptive: false,
            };
            let instance = generate(&parameters, seed).unwrap();
            let order = Just((0..jobs).collect::<Vec<_>>()).prop_shuffle();
            (Just(instance), order)
        },
    )
}

proptest! {
    #[test]
    fn the_optimum_does_not_depend_on_the_order_of_the_jobs((instance, order) in instance_and_order()) {
        prop_assert_eq!(optimum(&reordered(&instance, &order)), optimum(&instance));
    }
}
