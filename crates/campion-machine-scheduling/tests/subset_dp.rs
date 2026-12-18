//! The dynamic program over job subsets for 1‖ΣwjTj against the brute-force
//! oracle, its independence from the input order of the jobs, its limits and
//! its refusals.

use std::time::Duration;

use campion_core::{Limits, Outcome, Solution, SolutionChecker, Status};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::subset_dp::{self, MAX_TABLE_BYTES, SubsetDpError};
use campion_machine_scheduling::{ClassError, Instance, JobId, Machines, Objective, brute_force};
use proptest::prelude::*;

/// Solves `instance` without limits and returns the optimum, after checking
/// the schedule with the instance's checker.
fn checked_optimum(instance: &Instance) -> i64 {
    let report = subset_dp::solve(instance, Limits::default()).unwrap();
    assert_eq!(report.outcome.status(), Status::Optimal);
    let solution = report.outcome.solution().unwrap();
    let checked = Solution::new(solution.assignment().clone(), solution.cost()).unwrap();
    assert_eq!(instance.check(&checked), Ok(()));
    solution.cost()
}

fn oracle_value(instance: &Instance) -> i64 {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    report.outcome.solution().unwrap().cost()
}

/// A small generated 1‖ΣwjTj instance with due dates about half the total
/// processing time.
fn weighted_tardiness(jobs: usize, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::WeightedTardiness,
        max_processing_time: 6,
        max_release_date: None,
        max_due_date: Some(3 * jobs as u32),
        max_weight: Some(5),
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Rebuilds `instance` with its jobs in a new order: job k of the result is
/// job `order[k]` of `instance`.
fn rebuilt(instance: &Instance, order: &[usize]) -> Instance {
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedTardiness);
    for &old in order {
        let old = JobId::new(old);
        let new = builder.add_job(instance.processing_time(old).unwrap()).unwrap();
        builder.set_due_date(new, instance.due_date(old).unwrap()).unwrap();
        builder.set_weight(new, instance.weight(old)).unwrap();
    }
    builder.build().unwrap()
}

/// A small instance and an order of its jobs.
fn instance_and_order() -> impl Strategy<Value = (Instance, Vec<usize>)> {
    (0..=7_usize, any::<u64>()).prop_flat_map(|(jobs, seed)| {
        let order = Just((0..jobs).collect::<Vec<_>>()).prop_shuffle();
        (Just(weighted_tardiness(jobs, seed)), order)
    })
}

proptest! {
    #[test]
    fn agrees_with_the_oracle((instance, _order) in instance_and_order()) {
        prop_assert_eq!(checked_optimum(&instance), oracle_value(&instance));
    }

    #[test]
    fn the_optimum_does_not_depend_on_the_order_of_the_jobs((instance, order) in instance_and_order()) {
        prop_assert_eq!(checked_optimum(&rebuilt(&instance, &order)), checked_optimum(&instance));
    }
}

#[test]
fn an_instance_without_jobs_costs_nothing() {
    let instance = Instance::builder(Machines::Single, Objective::WeightedTardiness)
        .build()
        .unwrap();

    let report = subset_dp::solve(&instance, Limits::default()).unwrap();
    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(report.outcome.solution().unwrap().cost(), 0);
    assert_eq!(report.statistics.nodes, 0);
}

#[test]
fn counts_each_non_empty_subset_as_a_node() {
    let report = subset_dp::solve(&weighted_tardiness(5, 1), Limits::default()).unwrap();

    assert_eq!(report.statistics.nodes, (1 << 5) - 1);
}

#[test]
fn a_node_or_time_limit_stops_it_with_an_unknown_outcome() {
    let instance = weighted_tardiness(5, 1);
    let nodes = Limits {
        nodes: Some(10),
        ..Limits::default()
    };
    let time = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };

    let report = subset_dp::solve(&instance, nodes).unwrap();
    assert_eq!(report.outcome, Outcome::Unknown { bound: None });
    assert_eq!(report.statistics.nodes, 10);
    let report = subset_dp::solve(&instance, time).unwrap();
    assert_eq!(report.outcome, Outcome::Unknown { bound: None });
    assert_eq!(report.statistics.nodes, 0);
}

/// Builds two jobs of time 1 and due date 1, the second released at
/// `release_date` and after the first if `precedence`.
fn refused(machines: Machines, objective: Objective, release_date: i64, precedence: bool) -> Instance {
    let mut builder = Instance::builder(machines, objective);
    let first = builder.add_job(1).unwrap();
    let second = builder.add_job(1).unwrap();
    for job in [first, second] {
        builder.set_due_date(job, 1).unwrap();
    }
    builder.set_release_date(second, release_date).unwrap();
    if precedence {
        builder.add_precedence(first, second).unwrap();
    }
    builder.build().unwrap()
}

#[test]
fn refuses_instances_outside_its_class() {
    let tardiness = Objective::WeightedTardiness;
    let instances = [
        refused(Machines::Identical { count: 2 }, tardiness, 0, false),
        refused(Machines::Single, tardiness, 2, false),
        refused(Machines::Single, tardiness, 0, true),
        refused(Machines::Single, Objective::WeightedLateJobs, 0, false),
    ];
    let expected = [
        ClassError::MachineEnvironment,
        ClassError::ReleaseDates,
        ClassError::Precedences,
        ClassError::Objective {
            required: tardiness,
            found: Objective::WeightedLateJobs,
        },
    ];

    let errors = instances.map(|instance| subset_dp::solve(&instance, Limits::default()).unwrap_err());
    assert_eq!(errors, expected.map(SubsetDpError::OutsideClass));
}

/// Builds `jobs` jobs of time 1 and due date 0 under the weighted tardiness.
fn unit_jobs(jobs: usize) -> Instance {
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedTardiness);
    for _ in 0..jobs {
        let job = builder.add_job(1).unwrap();
        builder.set_due_date(job, 0).unwrap();
    }
    builder.build().unwrap()
}

#[test]
fn refuses_a_table_above_its_byte_limit() {
    // 23 jobs take 8·2^23 bytes, exactly the limit, and 24 jobs twice that.
    assert_eq!(MAX_TABLE_BYTES, 8 << 23);
    let error = subset_dp::solve(&unit_jobs(24), Limits::default()).unwrap_err();

    assert_eq!(error, SubsetDpError::TableTooLarge { jobs: 24 });
    assert_eq!(
        error.to_string(),
        format!(
            "the dynamic program needs 8·2^24 table bytes for 24 jobs, more than its limit of {MAX_TABLE_BYTES} bytes"
        )
    );
}

#[test]
fn refuses_a_job_count_whose_subsets_do_not_fit_in_64_bits() {
    let error = subset_dp::solve(&unit_jobs(64), Limits::default()).unwrap_err();

    assert_eq!(error, SubsetDpError::TableTooLarge { jobs: 64 });
}
