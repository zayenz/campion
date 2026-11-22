//! McNaughton's rule, list scheduling, LPT and SPT against their guarantees and
//! the brute-force oracle, and their refusals.

use campion_core::{Limits, Solution, SolutionChecker};
use campion_machine_scheduling::generators::{Environment, Parameters, generate};
use campion_machine_scheduling::{
    Approximation, ClassError, Instance, JobId, Machines, Objective, ParallelSchedule, Schedule, brute_force, list,
    lpt, mcnaughton, spt,
};
use proptest::prelude::*;

type Heuristic = fn(&Instance) -> Result<Approximation, ClassError>;

fn assert_checked(instance: &Instance, schedule: &Schedule, value: i64) {
    let solution = Solution::new(schedule.clone(), value).unwrap();
    assert_eq!(instance.check(&solution), Ok(()));
}

fn oracle_value(instance: &Instance) -> i64 {
    let report = brute_force::solve(instance, Limits::default()).unwrap();
    report.outcome.solution().unwrap().cost()
}

/// A generated instance on identical machines without release dates, due
/// dates, weights or precedences.
fn identical(objective: Objective, jobs: usize, machines: usize, preemptive: bool, seed: u64) -> Instance {
    let parameters = Parameters {
        jobs,
        environment: Environment::Identical { machines },
        objective,
        max_processing_time: 9,
        max_release_date: None,
        max_due_date: None,
        max_weight: None,
        max_steps: None,
        precedence_percent: 0,
        preemptive,
    };
    generate(&parameters, seed).unwrap()
}

/// Returns max(p_max, ⌈Σp / m⌉).
fn expected_makespan(instance: &Instance, machines: usize) -> i64 {
    let times: Vec<i64> = (0..instance.job_count())
        .map(|job| instance.processing_time(JobId::new(job)).unwrap())
        .collect();
    let total: i64 = times.iter().sum();
    let longest = times.iter().copied().max().unwrap_or(0);
    longest.max((total + machines as i64 - 1) / machines as i64)
}

proptest! {
    #[test]
    fn mcnaughton_reaches_the_bound_and_splits_each_job_at_most_once(
        jobs in 0..=30_usize,
        machines in 1..=5_usize,
        seed in any::<u64>(),
    ) {
        let instance = identical(Objective::Makespan, jobs, machines, true, seed);
        let ParallelSchedule { schedule, value } = mcnaughton::solve(&instance).unwrap();
        assert_checked(&instance, &schedule, value);
        prop_assert_eq!(value, expected_makespan(&instance, machines));
        for job in 0..jobs {
            let pieces = schedule.iter().filter(|piece| piece.job.index() == job).count();
            prop_assert!(pieces <= 2, "job {} has {} pieces", job, pieces);
        }
    }

    #[test]
    fn list_and_lpt_stay_within_their_guarantees(
        jobs in 0..=6_usize,
        machines in 1..=3_usize,
        seed in any::<u64>(),
    ) {
        let instance = identical(Objective::Makespan, jobs, machines, false, seed);
        let optimum = oracle_value(&instance);
        let m = machines as i64;
        // value ≤ (2 − 1/m)·optimum and value ≤ (4/3 − 1/(3m))·optimum.
        let heuristics: [(Heuristic, i64, i64); 2] = [(list::solve, 2 * m - 1, m), (lpt::solve, 4 * m - 1, 3 * m)];
        for (heuristic, numerator, denominator) in heuristics {
            let approximation = heuristic(&instance).unwrap();
            assert_checked(&instance, &approximation.schedule, approximation.value);
            prop_assert!(approximation.value * denominator <= optimum * numerator);
            prop_assert!(approximation.lower_bound <= optimum);
            prop_assert_eq!(approximation.lower_bound, expected_makespan(&instance, machines));
        }
    }

    #[test]
    fn spt_agrees_with_the_oracle(jobs in 0..=6_usize, machines in 1..=3_usize, seed in any::<u64>()) {
        let instance = identical(Objective::WeightedCompletion, jobs, machines, false, seed);
        let ParallelSchedule { schedule, value } = spt::solve(&instance).unwrap();
        assert_checked(&instance, &schedule, value);
        prop_assert_eq!(value, oracle_value(&instance));
    }
}

#[test]
fn list_follows_the_job_order_and_lpt_the_longest_first() {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    for time in [2, 2, 3, 3, 2] {
        builder.add_job(time).unwrap();
    }
    let instance = builder.build().unwrap();

    // List: machines end at 2 and 2, then 5 and 5, then job 4 ends at 7.
    let listed = list::solve(&instance).unwrap();
    assert_eq!(listed.value, 7);
    assert_eq!(listed.lower_bound, 6);
    // LPT: jobs 2 and 3 first, then jobs 0, 1 and 4 bring the loads to 7 and 5,
    // where the optimum splits the jobs 3 + 3 and 2 + 2 + 2.
    let longest_first = lpt::solve(&instance).unwrap();
    assert_eq!(longest_first.value, 7);
    let starts: Vec<i64> = longest_first.schedule.iter().map(|piece| piece.start).collect();
    assert_eq!(starts, [3, 3, 0, 0, 5]);
}

#[test]
fn one_machine_counts_as_one_identical_machine() {
    let mut builder = Instance::builder(Machines::Single, Objective::WeightedCompletion);
    for time in [3, 1] {
        builder.add_job(time).unwrap();
    }
    let instance = builder.build().unwrap();

    assert_eq!(spt::solve(&instance).unwrap().value, 1 + 4);
}

type Rule = fn(&Instance) -> Result<(), ClassError>;

/// Each rule, without its result, with the objective it minimises and another.
fn rules() -> [(Rule, Objective, Objective); 4] {
    let (makespan, completion) = (Objective::Makespan, Objective::WeightedCompletion);
    [
        (|instance| mcnaughton::solve(instance).map(drop), makespan, completion),
        (|instance| list::solve(instance).map(drop), makespan, completion),
        (|instance| lpt::solve(instance).map(drop), makespan, completion),
        (|instance| spt::solve(instance).map(drop), completion, makespan),
    ]
}

/// Builds two jobs of time 1 that may be preempted except on uniform
/// machines, the second released at `release_date` and after the first if
/// `precedence`.
fn refused(machines: Machines, objective: Objective, release_date: i64, precedence: bool) -> Instance {
    let is_uniform = matches!(machines, Machines::Uniform { .. });
    let mut builder = Instance::builder(machines, objective);
    let first = builder.add_job(1).unwrap();
    let second = builder.add_job(1).unwrap();
    builder.set_release_date(second, release_date).unwrap();
    if precedence {
        builder.add_precedence(first, second).unwrap();
    }
    if !is_uniform {
        builder.allow_preemption();
    }
    builder.build().unwrap()
}

#[test]
fn each_rule_refuses_instances_outside_its_class() {
    let identical = || Machines::Identical { count: 2 };
    for (rule, objective, other) in rules() {
        let uniform = refused(Machines::Uniform { speeds: vec![1, 2] }, objective, 0, false);
        assert_eq!(rule(&uniform), Err(ClassError::NonIdenticalMachines));
        let released = refused(identical(), objective, 2, false);
        assert_eq!(rule(&released), Err(ClassError::ReleaseDates));
        let preceded = refused(identical(), objective, 0, true);
        assert_eq!(rule(&preceded), Err(ClassError::Precedences));
        let elsewhere = refused(identical(), other, 0, false);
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
fn mcnaughton_refuses_a_non_preemptive_instance() {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::Makespan);
    builder.add_job(1).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(mcnaughton::solve(&instance), Err(ClassError::NonPreemptive));
}

#[test]
fn spt_refuses_unequal_weights() {
    let mut builder = Instance::builder(Machines::Identical { count: 2 }, Objective::WeightedCompletion);
    builder.add_job(1).unwrap();
    let heavy = builder.add_job(1).unwrap();
    builder.set_weight(heavy, 2).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(spt::solve(&instance), Err(ClassError::UnequalWeights));
}
