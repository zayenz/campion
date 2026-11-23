//! Multipass against every single pass, the brute-force oracle and the
//! critical path method.

mod common;

use campion_core::{Limits, Solution, SolutionChecker};
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::multipass::{self, Scheme};
use campion_project_scheduling::serial_sgs::{Rule, SgsError};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, brute_force, cpm, parallel_sgs, serial_sgs};
use common::unlimited;

const GENERATED: ResourceConstrained = ResourceConstrained {
    activities: 20,
    max_duration: 8,
    arc_percent: 15,
    max_extra_lag: 2,
    resources: 3,
    max_capacity: 6,
    demand_percent: 50,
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

/// Returns the makespan of `scheme` under `rule`.
fn pass_makespan(project: &Project, scheme: Scheme, rule: Rule) -> i64 {
    let schedule = match scheme {
        Scheme::Serial => serial_sgs::solve(project, rule),
        Scheme::Parallel => parallel_sgs::solve(project, rule),
    };
    schedule.unwrap().makespan
}

#[test]
fn multipass_keeps_the_first_best_pass_on_generated_projects() {
    for seed in 0..40 {
        let project = resource_constrained(&GENERATED, seed).unwrap();

        let best = multipass::solve(&project).unwrap();

        let solution = Solution::new(best.schedule.starts.clone(), best.schedule.makespan).unwrap();
        assert_eq!(project.check(&solution), Ok(()), "seed {seed}");
        let passes: Vec<(Scheme, Rule)> = Scheme::ALL
            .into_iter()
            .flat_map(|scheme| Rule::ALL.map(|rule| (scheme, rule)))
            .collect();
        let makespans: Vec<i64> = passes
            .iter()
            .map(|&(scheme, rule)| pass_makespan(&project, scheme, rule))
            .collect();
        let least = *makespans.iter().min().unwrap();
        let first = makespans.iter().position(|&makespan| makespan == least).unwrap();
        assert_eq!(best.schedule.makespan, least, "seed {seed}");
        assert_eq!((best.scheme, best.rule), passes[first], "seed {seed}");
    }
}

#[test]
fn multipass_never_beats_the_oracle_on_small_projects() {
    for seed in 0..20 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let report = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = report.outcome.solution().unwrap().cost();

        assert!(
            multipass::solve(&project).unwrap().schedule.makespan >= optimum,
            "seed {seed}"
        );
    }
}

#[test]
fn multipass_finds_the_pass_that_beats_lft() {
    // Activity 0 precedes activity 1, which needs the whole resource, and
    // activity 2 is long. Serial LFT delays activity 2 until activity 1
    // finishes, for 5, while serial LST starts activity 2 first, for 4.
    let mut builder = Project::builder();
    let resource = builder.add_resource(2).unwrap();
    for (duration, demand) in [(1, 1), (1, 2), (3, 1)] {
        let activity = builder.add_activity(duration).unwrap();
        builder.set_demand(activity, resource, demand).unwrap();
    }
    builder
        .add_precedence(ActivityId::new(0), ActivityId::new(1), 1)
        .unwrap();
    let project = builder.build().unwrap();

    let best = multipass::solve(&project).unwrap();

    assert_eq!(pass_makespan(&project, Scheme::Serial, Rule::Lft), 5);
    assert_eq!(best.schedule.starts, [0, 3, 0]);
    assert_eq!(best.schedule.makespan, 4);
    assert_eq!((best.scheme, best.rule), (Scheme::Serial, Rule::Lst));
}

#[test]
fn with_unlimited_capacities_multipass_reaches_the_critical_path_duration() {
    for seed in 0..10 {
        let project = unlimited(&resource_constrained(&GENERATED, seed).unwrap());

        let best = multipass::solve(&project).unwrap();

        assert_eq!(best.schedule.makespan, cpm::solve(&project).unwrap().duration);
        assert_eq!((best.scheme, best.rule), (Scheme::Serial, Rule::Lft));
    }
}

#[test]
fn a_lag_below_the_predecessor_duration_is_refused() {
    let mut builder = Project::builder();
    let first = builder.add_activity(3).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 2).unwrap();
    let project = builder.build().unwrap();

    assert_eq!(
        multipass::solve(&project),
        Err(SgsError::LagBelowDuration {
            precedence: PrecedenceId::new(0)
        })
    );
}
