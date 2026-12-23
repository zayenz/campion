//! Shifting bottleneck against the brute-force oracle and Giffler and
//! Thompson's schedule, its steps on hand-worked instances, the cycles that
//! its one-machine sequences can close, its limits and its refusals.

use std::num::NonZeroU32;
use std::path::Path;
use std::time::Duration;

use campion_core::{Limits, SolutionChecker, Status, StopReason};
use campion_shop_scheduling::formats::shop;
use campion_shop_scheduling::generators::{Parameters, generate};
use campion_shop_scheduling::giffler_thompson::{self, Rule};
use campion_shop_scheduling::shifting_bottleneck::{self, BottleneckOrder, ReoptimisedOrder, Run, SolveError, Step};
use campion_shop_scheduling::{
    ClassError, DisjunctiveGraph, EvaluationError, Instance, MachineId, OperationId, Shop, Visit, brute_force,
};
use proptest::prelude::*;
use proptest::test_runner::TestCaseError;

fn visit(machine: usize, processing_time: i64) -> Visit {
    Visit {
        machine: MachineId::new(machine),
        processing_time,
    }
}

fn ids(operations: &[usize]) -> Vec<OperationId> {
    operations.iter().copied().map(OperationId::new).collect()
}

/// Builds a job shop on `machines` machines from routes of (machine,
/// processing time) pairs.
fn job_shop(machines: usize, routes: &[&[(usize, i64)]]) -> Instance {
    let mut builder = Instance::builder(Shop::Job, machines);
    for route in routes {
        let visits: Vec<Visit> = route
            .iter()
            .map(|&(machine, processing_time)| visit(machine, processing_time))
            .collect();
        builder.add_job(&visits).unwrap();
    }
    builder.build().unwrap()
}

fn fixture(name: &str) -> Instance {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    shop::read(&std::fs::read(path).unwrap()[..]).unwrap()
}

fn bottleneck(machine: usize, one_machine_makespan: i64, order: BottleneckOrder, makespan: i64) -> Step {
    Step::Bottleneck {
        machine: MachineId::new(machine),
        one_machine_makespan,
        order,
        makespan,
    }
}

fn reoptimisation(machine: usize, cycle: usize, one_machine_makespan: i64, makespan: i64) -> Step {
    Step::Reoptimisation {
        machine: MachineId::new(machine),
        cycle,
        one_machine_makespan,
        order: ReoptimisedOrder::Carlier,
        makespan,
    }
}

fn machine_orders(run: &Run) -> &[Vec<OperationId>] {
    &run.report.outcome.solution().unwrap().assignment().machine_orders
}

/// Checks the run's schedule with the instance's checker and against
/// Giffler and Thompson's schedule and the oracle's optimum, and that a
/// second run repeats it.
fn check_against_oracle(instance: &Instance) -> Result<(), TestCaseError> {
    let run = shifting_bottleneck::solve(instance, Limits::default()).unwrap();
    let incumbent = giffler_thompson::solve(instance, Rule::Mwkr).unwrap();
    let oracle = brute_force::solve(instance, Limits::default()).unwrap();
    let optimum = oracle.outcome.solution().unwrap().cost();

    let solution = run.report.outcome.solution().unwrap();
    prop_assert_eq!(instance.check(solution), Ok(()));
    prop_assert!(solution.cost() <= incumbent.makespan);
    prop_assert!(solution.cost() >= optimum);
    prop_assert!(run.report.outcome.bound().unwrap() <= optimum);
    if run.report.outcome.status() == Status::Optimal {
        prop_assert_eq!(solution.cost(), optimum);
    }

    let again = shifting_bottleneck::solve(instance, Limits::default()).unwrap();
    prop_assert_eq!(&again.report.outcome, &run.report.outcome);
    prop_assert_eq!(again.report.statistics.nodes, run.report.statistics.nodes);
    prop_assert_eq!(again.stop, run.stop);
    prop_assert_eq!(again.steps, run.steps);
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
        check_against_oracle(&generate(&parameters, seed).unwrap())?;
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
    proptest::collection::vec(route, 1..=4)
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(128))]

    /// Operations of zero length are where one-machine sequences close
    /// cycles.
    #[test]
    fn agrees_with_the_oracle_with_empty_operations(routes in routes_with_empty_operations()) {
        let mut builder = Instance::builder(Shop::Job, 3);
        for route in &routes {
            builder.add_job(route).unwrap();
        }
        check_against_oracle(&builder.build().unwrap())?;
    }
}

/// Operations 0, 1, 2 are job 0's, on machines 0, 2, 1; 3, 4, 5 job 1's, on
/// machines 2, 0, 1; and 6, 7, 8 job 2's, on machines 2, 0, 1. Giffler and
/// Thompson's schedule takes 16, against a bound of 12, job 2's length.
///
/// 1. With job arcs only, machine 0 has heads 0, 3, 4, times 1, 4, 5 and
///    tails 4, 2, 3, so it needs 15; machines 1 and 2 need 12 and 13. The
///    bound rises to 15, and machine 0 takes [0, 4, 7].
/// 2. Machine 1, with heads 3, 7, 12, and machine 2, with tails 2, 12, 8,
///    both need 15, so machine 1 takes [2, 5, 8]. Reoptimising machines 0
///    and 1 leaves 15.
/// 3. Machine 2, with tails 7, 12, 8, needs 16 with [3, 6, 1], which makes
///    the selection 16. Reoptimising machine 1 on heads 9, 7, 12 gives
///    [5, 2, 8] and 15, and a second cycle changes nothing.
#[test]
fn follows_the_bottleneck_and_reoptimisation_steps() {
    let instance = fixture("reoptimised.shop");
    assert_eq!(giffler_thompson::solve(&instance, Rule::Mwkr).unwrap().makespan, 16);

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(
        run.steps,
        [
            bottleneck(0, 15, BottleneckOrder::Carlier, 15),
            bottleneck(1, 15, BottleneckOrder::Carlier, 15),
            reoptimisation(0, 1, 15, 15),
            reoptimisation(1, 1, 15, 15),
            bottleneck(2, 16, BottleneckOrder::Carlier, 16),
            reoptimisation(0, 1, 15, 16),
            reoptimisation(1, 1, 15, 15),
            reoptimisation(2, 1, 15, 15),
            reoptimisation(0, 2, 15, 15),
            reoptimisation(1, 2, 15, 15),
            reoptimisation(2, 2, 15, 15),
        ]
    );
    assert_eq!(
        machine_orders(&run),
        [ids(&[0, 4, 7]), ids(&[5, 2, 8]), ids(&[3, 6, 1])]
    );
    assert_eq!(run.report.outcome.status(), Status::Optimal);
    assert_eq!(run.report.outcome.solution().unwrap().cost(), 15);
    assert_eq!(run.stop, StopReason::Completed);
    // Each of the 14 one-machine solves evaluates at least its root.
    assert!(run.report.statistics.nodes >= 14);
}

/// Job 0 runs operations 0, 1, 2 for 3, 0, 0 on machines 0, 1, 2; job 1
/// runs 3, 4, 5 for 3, 0, 1 on machines 2, 0, 1; job 2 runs 6, 7 for 3 each
/// on machines 0, 1; and job 3 runs 8, 9 for 1 and 2 on machines 2 and 1.
/// Giffler and Thompson's schedule takes 9, and the first step's bound is 7,
/// machine 1's.
///
/// Machine 1 takes [9, 1, 5, 7] and machine 0 [0, 4, 6]. Machine 2 then has
/// heads 3, 0, 0 and tails 0, 6, 6 for operations 2, 3, 8. Carlier runs 3
/// over [0, 3) and 8 over [3, 4), a makespan of 10, and starts the empty
/// operation 2 at its head, 3, which sorts it before 8. The arc from 2 to 8
/// closes the cycle 2, 8, 9, 1, 2 through job 3, machine 1 and job 0, so
/// machine 2 takes the incumbent's [3, 8, 2], and the selection takes 10.
/// Reoptimisation brings it back to 9, no shorter than the incumbent, which
/// the run returns.
#[test]
fn a_bottleneck_whose_sequence_closes_a_cycle_takes_the_incumbents_order() {
    let instance = job_shop(
        3,
        &[
            &[(0, 3), (1, 0), (2, 0)],
            &[(2, 3), (0, 0), (1, 1)],
            &[(0, 3), (1, 3)],
            &[(2, 1), (1, 2)],
        ],
    );
    let incumbent = giffler_thompson::solve(&instance, Rule::Mwkr).unwrap();
    assert_eq!(incumbent.selection.machine_orders[2], ids(&[3, 8, 2]));

    let mut graph = DisjunctiveGraph::new();
    let sequenced = |machine_2: &[usize]| vec![ids(&[0, 4, 6]), ids(&[9, 1, 5, 7]), ids(machine_2)];
    assert_eq!(
        graph.evaluate(&instance, &sequenced(&[3, 2, 8])),
        Err(EvaluationError::Cycle)
    );
    assert_eq!(graph.evaluate(&instance, &sequenced(&[3, 8, 2])), Ok(()));

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(
        run.steps,
        [
            bottleneck(1, 7, BottleneckOrder::Carlier, 7),
            bottleneck(0, 9, BottleneckOrder::Carlier, 9),
            reoptimisation(1, 1, 9, 9),
            reoptimisation(0, 1, 9, 9),
            bottleneck(2, 10, BottleneckOrder::GifflerThompson, 10),
            reoptimisation(1, 1, 9, 9),
            reoptimisation(0, 1, 9, 9),
            reoptimisation(2, 1, 9, 9),
            reoptimisation(1, 2, 9, 9),
            reoptimisation(0, 2, 9, 9),
            reoptimisation(2, 2, 9, 9),
        ]
    );
    assert_eq!(machine_orders(&run), incumbent.selection.machine_orders);
    assert_eq!(run.report.outcome.status(), Status::Feasible);
    assert_eq!(run.report.outcome.bound(), Some(7));
    assert_eq!(run.stop, StopReason::Completed);
}

/// Job 0 runs operations 0, 1, 2 for 0, 2, 0 on machines 2, 1, 0; job 1
/// runs 3, 4, 5 for 2 each on machines 1, 2, 0; job 2 runs 6, 7, 8 for 2, 1,
/// 0 on machines 1, 0, 2; and job 3 runs 9, 10, 11 for 2, 0, 0 on machines
/// 2, 0, 1. Giffler and Thompson's schedule takes 7, and every machine needs
/// 6 in the first step.
///
/// Machine 0 takes [2, 7, 10, 5]. Machine 1 then has heads 0, 0, 0, 3 and
/// tails 3, 4, 3, 0 for operations 1, 3, 6, 11. Carlier runs 3, 1 and 6 from
/// 0, a makespan of 9, and starts the empty operation 11 at its head, 3,
/// before 6 starts at 4. The arc from 11 to 6 closes the cycle 11, 6, 7, 10,
/// 11 through job 2, machine 0 and job 3, and the incumbent's [3, 11, 6, 1]
/// also runs 11 before 6.
#[test]
fn an_attempt_whose_fallback_also_closes_a_cycle_is_abandoned() {
    let instance = job_shop(
        3,
        &[
            &[(2, 0), (1, 2), (0, 0)],
            &[(1, 2), (2, 2), (0, 2)],
            &[(1, 2), (0, 1), (2, 0)],
            &[(2, 2), (0, 0), (1, 0)],
        ],
    );
    let incumbent = giffler_thompson::solve(&instance, Rule::Mwkr).unwrap();
    assert_eq!(incumbent.makespan, 7);
    assert_eq!(incumbent.selection.machine_orders[1], ids(&[3, 11, 6, 1]));

    let mut graph = DisjunctiveGraph::new();
    for machine_1 in [&[3, 1, 11, 6], &[3, 11, 6, 1]] {
        let orders = [ids(&[2, 7, 10, 5]), ids(machine_1), Vec::new()];
        assert_eq!(graph.evaluate(&instance, &orders), Err(EvaluationError::Cycle));
    }

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(
        run.steps,
        [
            bottleneck(0, 6, BottleneckOrder::Carlier, 6),
            bottleneck(1, 9, BottleneckOrder::Abandoned, 6),
        ]
    );
    assert_eq!(machine_orders(&run), incumbent.selection.machine_orders);
    assert_eq!(run.report.outcome.status(), Status::Feasible);
    assert_eq!(run.report.outcome.bound(), Some(6));
    assert_eq!(run.stop, StopReason::Completed);
}

/// Job 0 runs operations 0, 1, 2 for 2, 0, 0 on machines 2, 1, 0; job 1
/// runs 3, 4, 5 for 1, 0, 1 on machines 1, 2, 0; and job 2 runs 6, 7, 8 for
/// nothing on machines 2, 0, 1. Giffler and Thompson's schedule takes 3,
/// and every machine needs 2 in the first step.
///
/// The machines take [7, 5, 2], [3, 8, 1] and [0, 6, 4], and the selection
/// takes 3. When machine 0 is reoptimised, its operations 2, 5, 7 all have
/// head 2, and Carlier returns [2, 5, 7]. That order closes the cycle 2, 5,
/// 7, 8, 1, 2 through job 2, machine 1 and job 0, so machine 0 keeps
/// [7, 5, 2].
#[test]
fn a_reoptimised_machine_whose_sequence_closes_a_cycle_keeps_its_order() {
    let instance = job_shop(
        3,
        &[
            &[(2, 2), (1, 0), (0, 0)],
            &[(1, 1), (2, 0), (0, 1)],
            &[(2, 0), (0, 0), (1, 0)],
        ],
    );
    let incumbent = giffler_thompson::solve(&instance, Rule::Mwkr).unwrap();
    assert_eq!(incumbent.makespan, 3);

    let mut graph = DisjunctiveGraph::new();
    let sequenced = |machine_0: &[usize]| vec![ids(machine_0), ids(&[3, 8, 1]), ids(&[0, 6, 4])];
    assert_eq!(
        graph.evaluate(&instance, &sequenced(&[2, 5, 7])),
        Err(EvaluationError::Cycle)
    );
    assert_eq!(graph.evaluate(&instance, &sequenced(&[7, 5, 2])), Ok(()));

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(
        run.steps,
        [
            bottleneck(0, 2, BottleneckOrder::Carlier, 2),
            bottleneck(1, 2, BottleneckOrder::Carlier, 2),
            reoptimisation(0, 1, 2, 2),
            reoptimisation(1, 1, 2, 2),
            bottleneck(2, 2, BottleneckOrder::Carlier, 3),
            Step::Reoptimisation {
                machine: MachineId::new(0),
                cycle: 1,
                one_machine_makespan: 3,
                order: ReoptimisedOrder::KeptOnCycle,
                makespan: 3,
            },
            reoptimisation(1, 1, 2, 3),
            reoptimisation(2, 1, 2, 3),
        ]
    );
    assert_eq!(machine_orders(&run), incumbent.selection.machine_orders);
    assert_eq!(run.report.outcome.status(), Status::Feasible);
    assert_eq!(run.report.outcome.bound(), Some(2));
    assert_eq!(run.stop, StopReason::Completed);
}

#[test]
fn a_zero_node_budget_returns_the_incumbent() {
    let instance = fixture("reoptimised.shop");
    let incumbent = giffler_thompson::solve(&instance, Rule::Mwkr).unwrap();
    let limits = Limits {
        nodes: Some(0),
        ..Limits::default()
    };

    let run = shifting_bottleneck::solve(&instance, limits).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Feasible);
    assert_eq!(machine_orders(&run), incumbent.selection.machine_orders);
    assert_eq!(run.report.outcome.bound(), Some(12));
    assert_eq!(run.report.statistics.nodes, 0);
    assert_eq!(run.stop, StopReason::NodeLimit);
    assert_eq!(run.steps, []);
}

/// The first step's three solves close at their roots, which raises the
/// bound to 15, and machine 0 takes its order before the budget runs out.
#[test]
fn a_node_budget_keeps_the_bounds_it_paid_for() {
    let instance = fixture("reoptimised.shop");
    let limits = Limits {
        nodes: Some(3),
        ..Limits::default()
    };

    let run = shifting_bottleneck::solve(&instance, limits).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Feasible);
    assert_eq!(run.report.outcome.solution().unwrap().cost(), 16);
    assert_eq!(run.report.outcome.bound(), Some(15));
    assert_eq!(run.report.statistics.nodes, 3);
    assert_eq!(run.stop, StopReason::NodeLimit);
    assert_eq!(run.steps, [bottleneck(0, 15, BottleneckOrder::Carlier, 15)]);
}

#[test]
fn a_spent_time_limit_returns_the_incumbent() {
    let instance = fixture("reoptimised.shop");
    let limits = Limits {
        time: Some(Duration::ZERO),
        ..Limits::default()
    };

    let run = shifting_bottleneck::solve(&instance, limits).unwrap();

    assert_eq!(run.report.outcome.solution().unwrap().cost(), 16);
    assert_eq!(run.stop, StopReason::TimeLimit);
}

/// The first step proves Giffler and Thompson's 8 optimal: machine 1 alone
/// needs 8, above the bound of 7.
#[test]
fn stops_once_the_first_bounds_prove_the_incumbent_optimal() {
    let instance = fixture("three-routes.shop");
    let incumbent = giffler_thompson::solve(&instance, Rule::Mwkr).unwrap();
    assert_eq!((incumbent.makespan, incumbent.lower_bound), (8, 7));

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(run.report.outcome.status(), Status::Optimal);
    assert_eq!(machine_orders(&run), incumbent.selection.machine_orders);
    assert_eq!(run.stop, StopReason::Completed);
    assert_eq!(run.steps, []);
}

#[test]
fn proves_an_empty_shop_and_a_single_machine_optimal_without_nodes() {
    let empty = Instance::builder(Shop::Job, 2).build().unwrap();
    let single_machine = job_shop(1, &[&[(0, 3)], &[(0, 2)], &[(0, 4)]]);

    for (instance, makespan) in [(empty, 0), (single_machine, 9)] {
        let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();
        assert_eq!(run.report.outcome.status(), Status::Optimal);
        assert_eq!(run.report.outcome.solution().unwrap().cost(), makespan);
        assert_eq!(run.report.statistics.nodes, 0);
        assert_eq!(run.steps, []);
    }
}

/// The hand-worked job shop with its machine 2 moved to machine 3, so that
/// machine 2 has no operations.
#[test]
fn a_machine_without_operations_takes_no_step() {
    let instance = job_shop(
        4,
        &[
            &[(0, 1), (3, 2), (1, 2)],
            &[(3, 3), (0, 4), (1, 2)],
            &[(3, 4), (0, 5), (1, 3)],
        ],
    );

    let run = shifting_bottleneck::solve(&instance, Limits::default()).unwrap();

    assert_eq!(run.report.outcome.solution().unwrap().cost(), 15);
    assert_eq!(machine_orders(&run)[2], []);
    let machines = run.steps.iter().map(|step| match step {
        Step::Bottleneck { machine, .. } | Step::Reoptimisation { machine, .. } => machine.index(),
    });
    assert!(machines.clone().any(|machine| machine == 3));
    assert!(machines.clone().all(|machine| machine != 2));
}

#[test]
fn refuses_open_shops() {
    let mut builder = Instance::builder(Shop::Open, 2);
    builder.add_job(&[visit(0, 3), visit(1, 6)]).unwrap();
    let instance = builder.build().unwrap();

    assert_eq!(
        shifting_bottleneck::solve(&instance, Limits::default()),
        Err(SolveError::OutsideClass(ClassError::Shop {
            required: Shop::Job,
            found: Shop::Open,
        }))
    );
}

#[test]
fn refuses_processing_times_beyond_the_one_machine_range() {
    let instance = job_shop(2, &[&[(0, i64::MAX / 12), (1, 1)]]);

    assert_eq!(
        shifting_bottleneck::solve(&instance, Limits::default()),
        Err(SolveError::TimeRange)
    );
}
