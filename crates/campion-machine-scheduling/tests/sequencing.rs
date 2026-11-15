//! Smith's rule and the EDD rule against the brute-force oracle, their order,
//! their refusals and their independence from the input order of the jobs.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{
    ClassError, Instance, JobId, MachineId, Machines, Objective, Sequence, brute_force, edd, smith,
};
use proptest::prelude::*;

type Rule = fn(&Instance) -> Result<Sequence, ClassError>;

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

/// A small generated 1‖γ instance with due dates and weights.
fn single_machine(objective: Objective, jobs: usize, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective,
        max_processing_time: 6,
        max_release_date: None,
        max_due_date: Some(15),
        max_weight: Some(4),
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Rebuilds a 1‖γ instance with its jobs in a new order: job k of the result
/// is job `order[k]` of `instance`.
fn reordered(instance: &Instance, order: &[usize]) -> Instance {
    let mut builder = Instance::builder(Machines::Single, instance.objective());
    for &old in order {
        let old = JobId::new(old);
        let new = builder.add_job(instance.processing_time(old).unwrap()).unwrap();
        if let Some(due_date) = instance.due_date(old) {
            builder.set_due_date(new, due_date).unwrap();
        }
        builder.set_weight(new, instance.weight(old)).unwrap();
    }
    builder.build().unwrap()
}

/// A rule with its objective, a small instance of that objective and an order
/// of its jobs.
fn rule_instance_and_order() -> impl Strategy<Value = (Rule, Instance, Vec<usize>)> {
    (0..=6_usize, any::<bool>(), any::<u64>()).prop_flat_map(|(jobs, is_smith, seed)| {
        let (rule, objective): (Rule, Objective) = if is_smith {
            (smith::solve, Objective::WeightedCompletion)
        } else {
            (edd::solve, Objective::MaxLateness)
        };
        let order = Just((0..jobs).collect::<Vec<_>>()).prop_shuffle();
        (Just(rule), Just(single_machine(objective, jobs, seed)), order)
    })
}

proptest! {
    #[test]
    fn each_rule_agrees_with_the_oracle((rule, instance, _order) in rule_instance_and_order()) {
        let sequence = rule(&instance).unwrap();
        assert_checked(&instance, &sequence);
        prop_assert_eq!(sequence.value, oracle_value(&instance));
    }

    #[test]
    fn the_optimum_does_not_depend_on_the_order_of_the_jobs(
        (rule, instance, order) in rule_instance_and_order()
    ) {
        prop_assert_eq!(rule(&reordered(&instance, &order)).unwrap().value, rule(&instance).unwrap().value);
    }

    #[test]
    fn smith_orders_by_non_increasing_ratio_then_id(jobs in 0..=12_usize, seed in any::<u64>()) {
        let instance = single_machine(Objective::WeightedCompletion, jobs, seed);
        let order = smith::solve(&instance).unwrap().order;
        let time = |job: JobId| i128::from(instance.duration(job, MachineId::new(0)));
        let weight = |job: JobId| i128::from(instance.weight(job));
        for pair in order.windows(2) {
            let (first, second) = (pair[0], pair[1]);
            // Jobs of time 0 lead, and w_1 / p_1 ≥ w_2 / p_2 is w_1·p_2 ≥ w_2·p_1.
            let is_tie = match (time(first) == 0, time(second) == 0) {
                (true, true) => true,
                (true, false) => false,
                (false, true) => panic!("job {second:?} of time 0 follows {first:?}"),
                (false, false) => {
                    let (lhs, rhs) = (weight(first) * time(second), weight(second) * time(first));
                    prop_assert!(lhs >= rhs, "{first:?} comes before {second:?} of higher ratio");
                    lhs == rhs
                }
            };
            prop_assert!(!is_tie || first < second, "tied jobs {first:?} and {second:?} are out of id order");
        }
    }
}

#[test]
fn smith_breaks_ties_by_job_id() {
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
    for (time, weight) in [(4, 2), (2, 1), (1, 3), (6, 3)] {
        let job = builder.add_job(time).unwrap();
        builder.set_weight(job, weight).unwrap();
    }
    let instance = builder.build().unwrap();

    let sequence = smith::solve(&instance).unwrap();
    assert_eq!(sequence.order, [2, 0, 1, 3].map(JobId::new));
    // Completions 5, 7, 1 and 13: 2·5 + 1·7 + 3·1 + 3·13.
    assert_eq!(sequence.value, 59);
    assert_checked(&instance, &sequence);
}

#[test]
fn edd_breaks_ties_by_job_id() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    for (time, due_date) in [(3, 5), (2, 1), (1, 5)] {
        let job = builder.add_job(time).unwrap();
        builder.set_due_date(job, due_date).unwrap();
    }
    let instance = builder.build().unwrap();

    let sequence = edd::solve(&instance).unwrap();
    assert_eq!(sequence.order, [1, 0, 2].map(JobId::new));
    // Completions 5, 2 and 6 against due dates 5, 1 and 5.
    assert_eq!(sequence.value, 1);
    assert_checked(&instance, &sequence);
}

#[test]
fn an_instance_without_jobs_costs_nothing() {
    let smith_instance = Instance::builder(Machines::Single, Objective::WeightedCompletion)
        .build()
        .unwrap();
    let edd_instance = Instance::builder(Machines::Single, Objective::MaxLateness)
        .build()
        .unwrap();

    assert_eq!(smith::solve(&smith_instance).unwrap().value, 0);
    assert_eq!(edd::solve(&edd_instance).unwrap().value, 0);
}

#[test]
fn a_preemptive_instance_gets_an_unpreempted_optimum() {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    let job = builder.add_job(2).unwrap();
    builder.set_due_date(job, 1).unwrap();
    builder.allow_preemption();
    let instance = builder.build().unwrap();

    let sequence = edd::solve(&instance).unwrap();
    assert_eq!(sequence.value, 1);
    assert_checked(&instance, &sequence);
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
fn each_rule_refuses_instances_outside_its_class() {
    let rules: [(Rule, Objective, Objective); 2] = [
        (smith::solve, Objective::WeightedCompletion, Objective::MaxLateness),
        (edd::solve, Objective::MaxLateness, Objective::WeightedCompletion),
    ];
    for (rule, objective, other) in rules {
        let identical = refused(Machines::Identical { count: 1 }, objective, 0, false);
        assert_eq!(rule(&identical), Err(ClassError::MachineEnvironment));
        let released = refused(Machines::Single, objective, 2, false);
        assert_eq!(rule(&released), Err(ClassError::ReleaseDates));
        let preceded = refused(Machines::Single, objective, 0, true);
        assert_eq!(rule(&preceded), Err(ClassError::Precedences));
        let elsewhere = refused(Machines::Single, other, 0, false);
        assert_eq!(
            rule(&elsewhere),
            Err(ClassError::Objective {
                required: objective,
                found: other
            })
        );
    }
}

#[test]
fn a_refusal_names_its_reason() {
    let error = ClassError::Objective {
        required: Objective::MaxLateness,
        found: Objective::Makespan,
    };
    assert_eq!(error.to_string(), "the rule minimises MaxLateness, not Makespan");
    assert_eq!(
        ClassError::ReleaseDates.to_string(),
        "the rule does not allow release dates"
    );
}
