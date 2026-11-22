//! The assignment reduction for R‖ΣCj against the brute-force oracle, its
//! certificate, and its refusals.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_graph::assignment::DenseInstance;
use campion_machine_scheduling::assignment::{self, AssignmentError, AssignmentSchedule, MAX_MATRIX_CELLS};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{ClassError, Instance, Machines, Objective, brute_force, spt};
use proptest::prelude::*;

/// A generated R‖ΣCj instance on `environment`, with unit weights.
fn generated(environment: Environment, jobs: usize, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment,
        objective: Objective::WeightedCompletion,
        max_processing_time: 9,
        max_release_date: None,
        max_due_date: None,
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Checks the schedule against the instance and the potentials against the
/// slot costs.
fn assert_certified(instance: &Instance, result: &AssignmentSchedule) {
    let solution = Solution::new(result.schedule.clone(), result.value).unwrap();
    assert_eq!(instance.check(&solution), Ok(()));
    let costs = assignment::slot_costs(instance).unwrap();
    let job_count = u32::try_from(instance.job_count()).unwrap();
    let matrix = DenseInstance::new(job_count, assignment::slot_count(instance), &costs).unwrap();
    let certificate = &result.certificate;
    let proof = matrix.check_potentials(
        &certificate.columns,
        &certificate.row_potentials,
        &certificate.column_potentials,
    );
    assert_eq!(proof, Ok(()));
    assert_eq!(certificate.cost, result.value);
}

proptest! {
    #[test]
    fn the_assignment_agrees_with_the_oracle(jobs in 0..=5_usize, machines in 1..=3_usize, seed in any::<u64>()) {
        let instance = generated(Environment::Unrelated { machines }, jobs, seed);
        let result = assignment::solve(&instance).unwrap();
        assert_certified(&instance, &result);
        let report = brute_force::solve(&instance, Limits::default()).unwrap();
        prop_assert_eq!(result.value, report.outcome.solution().unwrap().cost());
    }

    #[test]
    fn identical_machines_agree_with_spt(jobs in 0..=30_usize, machines in 1..=4_usize, seed in any::<u64>()) {
        let instance = generated(Environment::Identical { machines }, jobs, seed);
        let result = assignment::solve(&instance).unwrap();
        assert_certified(&instance, &result);
        prop_assert_eq!(result.value, spt::solve(&instance).unwrap().value);
    }
}

#[test]
fn equal_weights_scale_the_value_but_not_the_certificate() {
    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, Objective::WeightedCompletion);
    for times in [[1, 4], [2, 1], [3, 3]] {
        let job = builder.add_unrelated_job(&times).unwrap();
        builder.set_weight(job, 3).unwrap();
    }
    let instance = builder.build().unwrap();

    let result = assignment::solve(&instance).unwrap();
    assert_eq!(result.value, 3 * 6);
    assert_eq!(result.certificate.cost, 6);
}

/// Builds two jobs of time 1 on two unrelated machines, or two identical ones
/// if `preemptive`, the second released at `release_date` and after the first
/// if `precedence`.
fn refused(objective: Objective, release_date: i64, precedence: bool, preemptive: bool) -> Instance {
    let machines = if preemptive {
        Machines::Identical { count: 2 }
    } else {
        Machines::Unrelated { count: 2 }
    };
    let times: &[i64] = if preemptive { &[1] } else { &[1, 1] };
    let mut builder = Instance::builder(machines, objective);
    let first = builder.add_unrelated_job(times).unwrap();
    let second = builder.add_unrelated_job(times).unwrap();
    builder.set_release_date(second, release_date).unwrap();
    if precedence {
        builder.add_precedence(first, second).unwrap();
    }
    if preemptive {
        builder.allow_preemption();
    }
    builder.build().unwrap()
}

#[test]
fn the_assignment_refuses_instances_outside_its_class() {
    let completion = Objective::WeightedCompletion;
    let outside = |error| Err(AssignmentError::OutsideClass(error));
    let released = refused(completion, 2, false, false);
    assert_eq!(assignment::solve(&released), outside(ClassError::ReleaseDates));
    let preceded = refused(completion, 0, true, false);
    assert_eq!(assignment::solve(&preceded), outside(ClassError::Precedences));
    let preemptive = refused(completion, 0, false, true);
    assert_eq!(assignment::solve(&preemptive), outside(ClassError::Preemption));
    let makespan = refused(Objective::Makespan, 0, false, false);
    assert_eq!(
        assignment::solve(&makespan),
        outside(ClassError::Objective {
            required: completion,
            found: Objective::Makespan
        })
    );

    let mut builder = Instance::builder(Machines::Unrelated { count: 2 }, completion);
    builder.add_unrelated_job(&[1, 1]).unwrap();
    let heavy = builder.add_unrelated_job(&[1, 1]).unwrap();
    builder.set_weight(heavy, 2).unwrap();
    let weighted = builder.build().unwrap();
    assert_eq!(assignment::solve(&weighted), outside(ClassError::UnequalWeights));
}

#[test]
fn the_assignment_refuses_costs_that_could_overflow() {
    // Three jobs fit the builder's horizon, but the last slot costs 3·p.
    let mut builder = Instance::builder(Machines::Unrelated { count: 1 }, Objective::WeightedCompletion);
    builder.add_unrelated_job(&[i64::MAX / 4]).unwrap();
    builder.add_unrelated_job(&[0]).unwrap();
    builder.add_unrelated_job(&[0]).unwrap();
    let instance = builder.build().unwrap();
    assert_eq!(assignment::solve(&instance), Err(AssignmentError::CostRange));

    // The products fit, but not the assignment's arithmetic on them.
    let mut builder = Instance::builder(Machines::Unrelated { count: 1 }, Objective::WeightedCompletion);
    builder.add_unrelated_job(&[i64::MAX / 8]).unwrap();
    let instance = builder.build().unwrap();
    assert_eq!(assignment::solve(&instance), Err(AssignmentError::CostRange));
}

#[test]
fn the_assignment_refuses_a_matrix_above_its_limit() {
    let jobs = 2049;
    let mut builder = Instance::builder(Machines::Unrelated { count: 4 }, Objective::WeightedCompletion);
    for _ in 0..jobs {
        builder.add_unrelated_job(&[1, 1, 1, 1]).unwrap();
    }
    let instance = builder.build().unwrap();

    let cells = jobs as u128 * 4 * jobs as u128;
    assert!(cells > u128::from(MAX_MATRIX_CELLS));
    assert_eq!(
        assignment::solve(&instance),
        Err(AssignmentError::MatrixTooLarge { cells })
    );
}
