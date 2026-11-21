//! Lawler's backward algorithm against the brute-force oracle and EDD, and its
//! refusals.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{
    ClassError, Instance, JobId, Machines, Objective, Sequence, brute_force, edd, lawler,
};
use proptest::prelude::*;

/// Checks the sequence's schedule, value and precedences with the instance's
/// checker, and that the schedule runs the jobs back to back from 0 in the
/// sequence's order.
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

/// The costs of a generated fmax instance.
#[derive(Debug, Clone, Copy)]
enum Costs {
    /// Weighted lateness, with weights unless `max_weight` is `None`.
    WeightedLateness { max_weight: Option<u32> },
    /// A step table for every job.
    Steps,
}

/// A generated single-machine fmax instance with due dates about the total
/// processing time.
fn single_machine(costs: Costs, jobs: usize, precedence_percent: u32, seed: u64) -> Instance {
    let (max_weight, max_steps) = match costs {
        Costs::WeightedLateness { max_weight } => (max_weight, None),
        Costs::Steps => (None, Some(3)),
    };
    let parameters = Parameters {
        jobs,
        environment: Environment::Single,
        objective: Objective::MaxCost,
        max_processing_time: 6,
        max_release_date: None,
        max_due_date: Some(3 * jobs as u32),
        max_weight,
        max_steps,
        precedence_percent,
        preemptive: false,
    };
    generate(&parameters, seed).unwrap()
}

/// Rebuilds an fmax instance without precedences or step tables under Lmax.
fn as_max_lateness(instance: &Instance) -> Instance {
    let mut builder = Instance::builder(Machines::Single, Objective::MaxLateness);
    for job in (0..instance.job_count()).map(JobId::new) {
        let new = builder.add_job(instance.processing_time(job).unwrap()).unwrap();
        builder.set_due_date(new, instance.due_date(job).unwrap()).unwrap();
    }
    builder.build().unwrap()
}

fn costs() -> impl Strategy<Value = Costs> {
    prop_oneof![
        Just(Costs::WeightedLateness { max_weight: Some(5) }),
        Just(Costs::Steps),
    ]
}

proptest! {
    #[test]
    fn lawler_agrees_with_the_oracle(costs in costs(), jobs in 0..=7_usize, seed in any::<u64>()) {
        let instance = single_machine(costs, jobs, 30, seed);
        let sequence = lawler::solve(&instance).unwrap();
        assert_checked(&instance, &sequence);
        prop_assert_eq!(sequence.value, oracle_value(&instance));
    }

    #[test]
    fn without_precedences_lawler_matches_edd(jobs in 0..=40_usize, seed in any::<u64>()) {
        let instance = single_machine(Costs::WeightedLateness { max_weight: None }, jobs, 0, seed);
        let sequence = lawler::solve(&instance).unwrap();
        assert_checked(&instance, &sequence);
        prop_assert_eq!(sequence.value, edd::solve(&as_max_lateness(&instance)).unwrap().value);
    }
}

/// Builds two jobs of time 1 and due date 1, the second released at
/// `release_date`.
fn refused(machines: Machines, objective: Objective, release_date: i64) -> Instance {
    let mut builder = Instance::builder(machines, objective);
    let first = builder.add_job(1).unwrap();
    let second = builder.add_job(1).unwrap();
    for job in [first, second] {
        builder.set_due_date(job, 1).unwrap();
    }
    builder.set_release_date(second, release_date).unwrap();
    builder.build().unwrap()
}

#[test]
fn lawler_refuses_instances_outside_its_class() {
    let errors = [
        refused(Machines::Identical { count: 1 }, Objective::MaxCost, 0),
        refused(Machines::Single, Objective::MaxCost, 2),
        refused(Machines::Single, Objective::MaxLateness, 0),
    ]
    .map(|instance| lawler::solve(&instance).unwrap_err());

    assert_eq!(
        errors,
        [
            ClassError::MachineEnvironment,
            ClassError::ReleaseDates,
            ClassError::Objective {
                required: Objective::MaxCost,
                found: Objective::MaxLateness
            },
        ]
    );
}
