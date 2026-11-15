//! Moore and Hodgson's algorithm and Lawler and Moore's dynamic program
//! against the brute-force oracle and each other, their refusals and their
//! independence from the input order of the jobs.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::lawler_moore::{self, LawlerMooreError, MAX_TABLE_CELLS};
use campion_machine_scheduling::{
    ClassError, Instance, JobId, Machines, Objective, Sequence, brute_force, moore_hodgson,
};
use proptest::prelude::*;

/// Checks the sequence's schedule and value with the instance's checker, and
/// that the schedule runs the jobs back to back from 0 in the sequence's order.
fn assert_checked(instance: &Instance, sequence: &Sequence) {
    let solution = Solution::new(sequence.schedule.clone(), sequence.value).unwrap();
    assert_eq!(instance.check(&solution), Ok(()));
    let mut time = 0;
    for job in &sequence.order {
        let piece = sequence.schedule[job.index()];
        assert_eq!(piece.start, time, "job {job:?} does not follow the one before");
        time = piece.end;
    }
}

fn oracle_value(instance: &Instance) -> i64 {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    report.outcome.solution().unwrap().cost()
}

/// A small generated single-machine instance with due dates about the total
/// processing time, and weights unless `max_weight` is `None`.
fn single_machine(objective: Objective, jobs: usize, max_weight: Option<u32>, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective,
        max_processing_time: 6,
        max_release_date: None,
        max_due_date: Some(3 * jobs as u32),
        max_weight,
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Rebuilds a single-machine instance under `objective` with its jobs in a new
/// order: job k of the result is job `order[k]` of `instance`.
fn rebuilt(instance: &Instance, objective: Objective, order: &[usize]) -> Instance {
    let mut builder = Instance::builder(Machines::Single, objective);
    for &old in order {
        let old = JobId::new(old);
        let new = builder.add_job(instance.processing_time(old).unwrap()).unwrap();
        builder.set_due_date(new, instance.due_date(old).unwrap()).unwrap();
        builder.set_weight(new, instance.weight(old)).unwrap();
    }
    builder.build().unwrap()
}

/// A small instance of `objective` and an order of its jobs.
fn instance_and_order(objective: Objective, max_weight: Option<u32>) -> impl Strategy<Value = (Instance, Vec<usize>)> {
    (0..=7_usize, any::<u64>()).prop_flat_map(move |(jobs, seed)| {
        let order = Just((0..jobs).collect::<Vec<_>>()).prop_shuffle();
        (Just(single_machine(objective, jobs, max_weight, seed)), order)
    })
}

proptest! {
    #[test]
    fn moore_hodgson_agrees_with_the_oracle((instance, _order) in instance_and_order(Objective::LateJobs, None)) {
        let sequence = moore_hodgson::solve(&instance).unwrap();
        assert_checked(&instance, &sequence);
        prop_assert_eq!(sequence.value, oracle_value(&instance));
    }

    #[test]
    fn lawler_moore_agrees_with_the_oracle(
        (instance, _order) in instance_and_order(Objective::WeightedLateJobs, Some(5))
    ) {
        let sequence = lawler_moore::solve(&instance).unwrap();
        assert_checked(&instance, &sequence);
        prop_assert_eq!(sequence.value, oracle_value(&instance));
    }

    #[test]
    fn with_unit_weights_lawler_moore_equals_moore_hodgson(jobs in 0..=40_usize, seed in any::<u64>()) {
        let weighted = single_machine(Objective::WeightedLateJobs, jobs, None, seed);
        let unweighted = rebuilt(&weighted, Objective::LateJobs, &(0..jobs).collect::<Vec<_>>());
        let sequence = lawler_moore::solve(&weighted).unwrap();
        assert_checked(&weighted, &sequence);
        prop_assert_eq!(sequence.value, moore_hodgson::solve(&unweighted).unwrap().value);
    }

    #[test]
    fn the_optimum_does_not_depend_on_the_order_of_the_jobs(
        (instance, order) in instance_and_order(Objective::LateJobs, None),
        (weighted, weighted_order) in instance_and_order(Objective::WeightedLateJobs, Some(5)),
    ) {
        let reordered = rebuilt(&instance, Objective::LateJobs, &order);
        prop_assert_eq!(
            moore_hodgson::solve(&reordered).unwrap().value,
            moore_hodgson::solve(&instance).unwrap().value
        );
        let reordered = rebuilt(&weighted, Objective::WeightedLateJobs, &weighted_order);
        prop_assert_eq!(
            lawler_moore::solve(&reordered).unwrap().value,
            lawler_moore::solve(&weighted).unwrap().value
        );
    }
}

#[test]
fn an_instance_without_jobs_costs_nothing() {
    let unweighted = Instance::builder(Machines::Single, Objective::LateJobs)
        .build()
        .unwrap();
    let weighted = Instance::builder(Machines::Single, Objective::WeightedLateJobs)
        .build()
        .unwrap();

    assert_eq!(moore_hodgson::solve(&unweighted).unwrap().value, 0);
    assert_eq!(lawler_moore::solve(&weighted).unwrap().value, 0);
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

/// Returns the class errors of `rule`, minimising `objective`, on one
/// identical machine, with a release date, with a precedence and under
/// `other`.
fn class_errors<E>(rule: fn(&Instance) -> Result<Sequence, E>, objective: Objective, other: Objective) -> [E; 4] {
    [
        refused(Machines::Identical { count: 1 }, objective, 0, false),
        refused(Machines::Single, objective, 2, false),
        refused(Machines::Single, objective, 0, true),
        refused(Machines::Single, other, 0, false),
    ]
    .map(|instance| rule(&instance).err().unwrap())
}

#[test]
fn each_algorithm_refuses_instances_outside_its_class() {
    let expected = |required, found| {
        [
            ClassError::MachineEnvironment,
            ClassError::ReleaseDates,
            ClassError::Precedences,
            ClassError::Objective { required, found },
        ]
    };
    let unweighted = Objective::LateJobs;
    let weighted = Objective::WeightedLateJobs;

    assert_eq!(
        class_errors(moore_hodgson::solve, unweighted, weighted),
        expected(unweighted, weighted)
    );
    assert_eq!(
        class_errors(lawler_moore::solve, weighted, unweighted),
        expected(weighted, unweighted).map(LawlerMooreError::OutsideClass)
    );
}

#[test]
fn lawler_moore_refuses_a_table_above_its_limit() {
    // Two jobs of time and due date 2^26 need 2·(2^26 + 1) cells.
    let size = i64::try_from(MAX_TABLE_CELLS).unwrap();
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedLateJobs);
    for _ in 0..2 {
        let job = builder.add_job(size).unwrap();
        builder.set_due_date(job, size).unwrap();
    }
    let instance = builder.build().unwrap();

    let error = lawler_moore::solve(&instance).unwrap_err();
    let cells = 2 * (u128::from(MAX_TABLE_CELLS) + 1);
    assert_eq!(error, LawlerMooreError::TableTooLarge { cells });
    assert_eq!(
        error.to_string(),
        format!("the dynamic program needs {cells} table cells, more than its limit of {MAX_TABLE_CELLS}")
    );
}
