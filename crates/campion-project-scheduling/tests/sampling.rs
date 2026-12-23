//! Seeded sampling against the forward-backward schedule it starts from, the
//! brute-force oracle, the lower bounds and its budget.

use campion_core::{Limits, Outcome, Report, Solution, SolutionChecker, Status};
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::sampling::{self, Options};
use campion_project_scheduling::serial_sgs::{Rule, SgsError};
use campion_project_scheduling::{Project, Schedule, brute_force, forward_backward, lower_bounds};

const GENERATED: ResourceConstrained = ResourceConstrained {
    activities: 30,
    max_duration: 8,
    arc_percent: 10,
    max_extra_lag: 2,
    resources: 3,
    max_capacity: 6,
    demand_percent: 60,
};

const SMALL: ResourceConstrained = ResourceConstrained {
    activities: 8,
    max_duration: 6,
    arc_percent: 20,
    max_extra_lag: 2,
    resources: 2,
    max_capacity: 4,
    demand_percent: 50,
};

/// A generated project on which neither forward-backward nor 100 sampled
/// decodes reach the lower bound, so every budget up to 100 is spent.
const UNREACHED_BOUND_SEED: u64 = 0;

/// A generated project on which 100 sampled decodes shorten the
/// forward-backward schedule.
const SHORTENED_BY_SAMPLING_SEED: u64 = 3;

/// A generated project whose bound forward-backward misses and seed 0 of the
/// sampling reaches within 100 decodes.
const BOUND_REACHED_BY_SAMPLING_SEED: u64 = 83;

fn options(max_schedules: u64, seed: u64) -> Options {
    Options {
        max_schedules,
        seed,
        ..Options::default()
    }
}

fn solve(project: &Project, max_schedules: u64, seed: u64) -> Report<i64, Schedule> {
    sampling::solve(project, options(max_schedules, seed), Limits::default()).unwrap()
}

/// Returns the report's schedule after checking it against `project`.
fn checked(project: &Project, report: &Report<i64, Schedule>) -> Solution<i64, Schedule> {
    let solution = report.outcome.solution().unwrap().clone();
    assert_eq!(project.check(&solution), Ok(()));
    solution
}

fn node_limit(nodes: u64) -> Limits {
    Limits {
        nodes: Some(nodes),
        ..Limits::default()
    }
}

#[test]
fn sampled_schedules_lie_between_the_lower_bound_and_forward_backward() {
    for seed in 0..20 {
        let project = resource_constrained(&GENERATED, seed).unwrap();
        let start = forward_backward::solve(&project).unwrap().makespan;
        let bound = lower_bounds::lower_bound(&project).unwrap();
        // The odd budgets end on a right step, whose mirrored schedule counts.
        for budget in [0, 1, 2, 3, 10, 100] {
            let makespan = checked(&project, &solve(&project, budget, seed)).cost();

            assert!(makespan <= start, "seed {seed}, budget {budget}");
            assert!(makespan >= bound, "seed {seed}, budget {budget}");
        }
    }
}

#[test]
fn sampling_never_beats_the_oracle_on_small_projects() {
    for seed in 0..20 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let oracle = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = oracle.outcome.solution().unwrap().cost();

        for sampling_seed in 0..3 {
            let makespan = checked(&project, &solve(&project, 100, sampling_seed)).cost();
            assert!(makespan >= optimum, "seed {seed}, sampling seed {sampling_seed}");
        }
    }
}

#[test]
fn the_same_seed_and_budget_repeat_the_report_and_other_seeds_vary_it() {
    let project = resource_constrained(&GENERATED, SHORTENED_BY_SAMPLING_SEED).unwrap();

    let first = solve(&project, 100, 5);
    let second = solve(&project, 100, 5);
    assert_eq!(first.outcome, second.outcome);
    assert_eq!(first.statistics.nodes, second.statistics.nodes);

    let mut schedules: Vec<Schedule> = (0..10)
        .map(|seed| checked(&project, &solve(&project, 100, seed)).into_assignment())
        .collect();
    schedules.dedup();
    assert!(schedules.len() > 1, "every seed gave the same schedule");
}

#[test]
fn the_node_count_is_the_budget_while_the_bound_is_unreached() {
    let project = resource_constrained(&GENERATED, UNREACHED_BOUND_SEED).unwrap();

    for budget in [1, 10, 100] {
        assert_eq!(solve(&project, budget, 0).statistics.nodes, budget);
    }
    let tighter_limit = sampling::solve(&project, options(100, 0), node_limit(7)).unwrap();
    assert_eq!(tighter_limit.statistics.nodes, 7);
    let tighter_option = sampling::solve(&project, options(7, 0), node_limit(100)).unwrap();
    assert_eq!(tighter_option.statistics.nodes, 7);
}

#[test]
fn a_zero_budget_returns_the_forward_backward_schedule() {
    let project = resource_constrained(&GENERATED, UNREACHED_BOUND_SEED).unwrap();
    let start = forward_backward::solve(&project).unwrap();

    let report = solve(&project, 0, 0);

    assert_eq!(report.statistics.nodes, 0);
    let solution = checked(&project, &report);
    assert_eq!(solution.cost(), start.makespan);
    assert_eq!(solution.assignment(), &start.starts);
}

/// Two independent activities of duration 3 that each need the whole machine,
/// so the critical path lasts 3 and the machine's energy needs 6.
fn competing_pair(deadline: i64) -> Project {
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    for _ in 0..2 {
        let activity = builder.add_activity(3).unwrap();
        builder.set_demand(activity, machine, 1).unwrap();
    }
    builder.set_deadline(deadline).unwrap();
    builder.build().unwrap()
}

#[test]
fn a_deadline_below_the_bound_is_infeasible_without_a_decode() {
    let report = solve(&competing_pair(4), 100, 0);

    assert_eq!(report.outcome, Outcome::Infeasible);
    assert_eq!(report.statistics.nodes, 0);
}

#[test]
fn a_start_at_the_bound_is_optimal_without_a_decode() {
    let report = solve(&competing_pair(6), 100, 0);

    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(report.statistics.nodes, 0);
}

#[test]
fn sampling_stops_once_it_reaches_the_bound() {
    let project = resource_constrained(&GENERATED, BOUND_REACHED_BY_SAMPLING_SEED).unwrap();
    let bound = lower_bounds::lower_bound(&project).unwrap();
    assert!(forward_backward::solve(&project).unwrap().makespan > bound);

    let report = solve(&project, 100, 0);

    assert_eq!(report.outcome.status(), Status::Optimal);
    assert_eq!(checked(&project, &report).cost(), bound);
    assert!(report.statistics.nodes < 100);
}

#[test]
fn a_maximum_lag_is_refused() {
    let mut builder = Project::builder();
    let first = builder.add_activity(3).unwrap();
    let second = builder.add_activity(2).unwrap();
    builder.add_maximum_lag(first, second, 4).unwrap();
    let project = builder.build().unwrap();

    assert!(matches!(
        sampling::solve(&project, Options::default(), Limits::default()),
        Err(SgsError::LagBelowDuration { .. })
    ));
}

#[test]
fn sampling_sometimes_shortens_the_forward_backward_schedule() {
    let shortened = (0..40)
        .filter(|&seed| {
            let project = resource_constrained(&GENERATED, seed).unwrap();
            let start = forward_backward::solve(&project).unwrap().makespan;
            checked(&project, &solve(&project, 100, 0)).cost() < start
        })
        .count();

    assert!(shortened > 0, "sampling never beat forward-backward");
}

#[test]
fn weights_past_u64_still_give_a_schedule() {
    // Under GRPW, each of 31 sources weighs 31 long durations of nearly 2^55,
    // so the eligible weights at the first position sum past 2^64, while the
    // 63 activities keep the critical path method in range. The machine makes
    // the bound unreachable, so every decode is made.
    const SIDE: usize = 31;
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    let longs: Vec<_> = (0..SIDE)
        .map(|_| builder.add_activity((1 << 55) - 1).unwrap())
        .collect();
    for _ in 0..SIDE {
        let source = builder.add_activity(1).unwrap();
        builder.set_demand(source, machine, 1).unwrap();
        for &long in &longs {
            builder.add_precedence(source, long, 1).unwrap();
        }
    }
    let independent = builder.add_activity(1).unwrap();
    builder.set_demand(independent, machine, 1).unwrap();
    let project = builder.build().unwrap();

    let options = Options {
        rule: Rule::Grpw,
        ..options(10, 0)
    };
    let report = sampling::solve(&project, options, Limits::default()).unwrap();

    checked(&project, &report);
    assert_eq!(report.statistics.nodes, 10);
}
