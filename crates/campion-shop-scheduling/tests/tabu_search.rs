//! Tabu search against the brute-force oracle and its start, its budget, its
//! determinism, its time limit and its refusal of open shops.

use std::num::NonZeroU32;
use std::time::Duration;

use campion_core::{Limits, Outcome, Solution, SolutionChecker, Status, StopReason};
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::giffler_thompson::{self, Rule};
use campion_shop_scheduling::tabu_search::{self, Options};
use campion_shop_scheduling::{ClassError, Instance, MachineId, Selection, Shop, Visit, brute_force};
use proptest::prelude::*;

fn visit(machine: usize, processing_time: i64) -> Visit {
    Visit {
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn nodes(nodes: u64) -> Limits {
    Limits {
        time: None,
        nodes: Some(nodes),
    }
}

/// Checks the search's result on `instance` against the checker, its
/// Giffler-Thompson start and the oracle's optimum.
fn check_against_the_oracle(instance: &Instance) -> Result<(), TestCaseError> {
    let optimum = brute_force::solve(instance, Limits::default())
        .unwrap()
        .outcome
        .solution()
        .unwrap()
        .cost();
    let start = giffler_thompson::solve(instance, Rule::default()).unwrap();
    let run = tabu_search::solve(instance, Options::default(), nodes(100)).unwrap();
    let outcome = &run.report.outcome;
    let solution = outcome.solution().unwrap();

    prop_assert_eq!(instance.check(solution), Ok(()));
    prop_assert!(solution.cost() <= start.makespan);
    prop_assert!(solution.cost() >= optimum);
    prop_assert!(start.lower_bound <= optimum);
    match outcome {
        Outcome::Optimal { .. } => prop_assert_eq!(solution.cost(), optimum),
        _ => prop_assert_eq!(outcome.bound(), Some(start.lower_bound)),
    }
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(48))]

    /// Short times make ties common.
    #[test]
    fn agrees_with_the_oracle(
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
        check_against_the_oracle(&generate(&parameters, seed).unwrap())?;
    }
}

/// Returns jobs whose routes visit any of three machines in any order, with
/// processing times short enough to make zero lengths and ties common, as in
/// the Giffler-Thompson tests.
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
    proptest::collection::vec(route, 1..=4)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Operations of length zero let an N5 swap close a cycle.
    #[test]
    fn agrees_with_the_oracle_with_empty_operations(routes in routes_with_empty_operations()) {
        let mut builder = Instance::builder(Shop::Job, 3);
        for route in &routes {
            builder.add_job(route).unwrap();
        }
        check_against_the_oracle(&builder.build().unwrap())?;
    }
}

/// The instance of the module example: Giffler-Thompson gives 30, the lower
/// bound is 20 and the optimum 23.
fn three_jobs() -> Instance {
    let mut builder = Instance::builder(Shop::Job, 3);
    builder.add_job(&[visit(2, 6), visit(0, 6), visit(1, 4)]).unwrap();
    builder.add_job(&[visit(2, 5), visit(0, 9), visit(1, 2)]).unwrap();
    builder.add_job(&[visit(0, 5), visit(2, 1), visit(1, 1)]).unwrap();
    builder.build().unwrap()
}

#[test]
fn each_iteration_is_one_node_and_a_zero_budget_returns_the_start() {
    let instance = three_jobs();
    let optimum = brute_force::solve(&instance, Limits::default()).unwrap().outcome;
    assert_eq!(optimum.solution().unwrap().cost(), 23);

    let best_makespans: Vec<i64> = (0..=4)
        .map(|budget| {
            let run = tabu_search::solve(&instance, Options::default(), nodes(budget)).unwrap();
            assert_eq!(run.report.statistics.nodes, budget);
            assert_eq!(run.stop, StopReason::NodeLimit);
            assert_eq!(run.report.outcome.bound(), Some(20));
            run.report.outcome.solution().unwrap().cost()
        })
        .collect();
    assert_eq!(best_makespans, [30, 24, 24, 24, 23]);

    let start = giffler_thompson::solve(&instance, Rule::default()).unwrap();
    let run = tabu_search::solve(&instance, Options::default(), nodes(0)).unwrap();
    assert_eq!(run.report.outcome.solution().unwrap().assignment(), &start.selection);
    assert_eq!(run.report.outcome.status(), Status::Feasible);
}

#[test]
fn max_iterations_caps_the_search_as_a_node_limit_does() {
    let options = Options {
        max_iterations: 2,
        ..Options::default()
    };
    let run = tabu_search::solve(&three_jobs(), options, nodes(100)).unwrap();

    assert_eq!(run.report.statistics.nodes, 2);
    assert_eq!(run.stop, StopReason::NodeLimit);
}

/// Giffler-Thompson gives 24 against a lower bound of 21, and the first
/// iteration swaps operations 5 and 2 on machine 2 to reach the bound.
#[test]
fn stops_once_the_makespan_meets_the_lower_bound() {
    let mut builder = Instance::builder(Shop::Job, 3);
    builder.add_job(&[visit(0, 8), visit(1, 1), visit(2, 4)]).unwrap();
    builder.add_job(&[visit(1, 2), visit(0, 4), visit(2, 8)]).unwrap();
    builder.add_job(&[visit(2, 4), visit(1, 4), visit(0, 9)]).unwrap();
    let instance = builder.build().unwrap();
    assert_eq!(
        giffler_thompson::solve(&instance, Rule::default()).unwrap().makespan,
        24
    );

    let run = tabu_search::solve(&instance, Options::default(), nodes(100)).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Optimal);
    assert_eq!(run.report.outcome.solution().unwrap().cost(), 21);
    assert_eq!(run.report.statistics.nodes, 1);
    assert_eq!(run.stop, StopReason::Completed);
}

fn generated_job_shop(jobs: usize, machines: usize) -> Instance {
    let parameters = Parameters {
        shop: Shop::Job,
        jobs,
        machines,
        max_processing_time: NonZeroU32::new(99).unwrap(),
    };
    generate(&parameters, 1).unwrap()
}

#[test]
fn repeats_under_a_node_budget_without_a_time_limit() {
    let instance = generated_job_shop(15, 15);
    let solve = || tabu_search::solve(&instance, Options::default(), nodes(300)).unwrap();

    let (first, second) = (solve(), solve());

    assert_eq!(first.report.outcome, second.report.outcome);
    assert_eq!(first.report.statistics.nodes, 300);
    assert_eq!(second.report.statistics.nodes, 300);
    let solution: &Solution<i64, Selection> = first.report.outcome.solution().unwrap();
    assert_eq!(instance.check(solution), Ok(()));
}

#[test]
fn a_time_limit_ends_the_search() {
    let instance = generated_job_shop(20, 15);
    let options = Options {
        max_iterations: u64::MAX,
        ..Options::default()
    };
    let limits = Limits {
        time: Some(Duration::from_millis(200)),
        nodes: None,
    };

    let run = tabu_search::solve(&instance, options, limits).unwrap();

    assert_eq!(run.stop, StopReason::TimeLimit);
    assert!(run.report.statistics.elapsed >= Duration::from_millis(200));
    assert_eq!(run.report.outcome.status(), Status::Feasible);
}

#[test]
fn refuses_open_shops() {
    let mut builder = Instance::builder(Shop::Open, 2);
    builder.add_job(&[visit(0, 3), visit(1, 6)]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(
        tabu_search::solve(&instance, Options::default(), Limits::default()),
        Err(ClassError::Shop {
            required: Shop::Job,
            found: Shop::Open,
        })
    );
}
