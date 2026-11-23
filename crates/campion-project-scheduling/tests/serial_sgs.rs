use std::fs;
use std::path::Path;

use campion_core::{Solution, SolutionChecker};
use campion_project_scheduling::cpm::{self, CpmError};
use campion_project_scheduling::formats::project as native;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::serial_sgs::{self, Rule, SerialSchedule, SgsError};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, ResourceId};

const GENERATED: ResourceConstrained = ResourceConstrained {
    activities: 20,
    max_duration: 8,
    arc_percent: 15,
    max_extra_lag: 2,
    resources: 3,
    max_capacity: 6,
    demand_percent: 50,
};

fn fixture(name: &str) -> Project {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    native::read(&fs::read(path).unwrap()).unwrap()
}

fn activities(indices: &[usize]) -> Vec<ActivityId> {
    indices.iter().map(|&index| ActivityId::new(index)).collect()
}

fn check(project: &Project, schedule: &SerialSchedule) {
    let solution = Solution::new(schedule.starts.clone(), schedule.makespan).unwrap();
    assert_eq!(project.check(&solution), Ok(()));
}

/// Returns `project` with each capacity raised to the sum of its demands, so that no
/// resource ever delays an activity.
fn unlimited(project: &Project) -> Project {
    let mut builder = Project::builder();
    let resources: Vec<ResourceId> = (0..project.resource_count())
        .map(|index| {
            let resource = ResourceId::new(index);
            let total = (0..project.activity_count())
                .map(|activity| project.demand(ActivityId::new(activity), resource))
                .sum();
            builder.add_resource(total).unwrap()
        })
        .collect();
    for activity in (0..project.activity_count()).map(ActivityId::new) {
        builder.add_activity(project.duration(activity)).unwrap();
        for &resource in &resources {
            builder
                .set_demand(activity, resource, project.demand(activity, resource))
                .unwrap();
        }
    }
    for precedence in project.precedences() {
        builder
            .add_precedence(precedence.from, precedence.to, precedence.lag)
            .unwrap();
    }
    builder.build().unwrap()
}

#[test]
fn decoding_a_list_gives_the_hand_worked_schedule() {
    let project = fixture("rcpsp.project");

    let schedule = serial_sgs::decode(&project, &activities(&[1, 0, 2, 3])).unwrap();

    assert_eq!(schedule.starts, [2, 0, 5, 7]);
    assert_eq!(schedule.makespan, 8);
    check(&project, &schedule);
}

#[test]
fn the_lft_rule_takes_the_hand_worked_order() {
    let project = fixture("rcpsp.project");

    assert_eq!(
        serial_sgs::activity_list(&project, Rule::Lft).unwrap(),
        activities(&[1, 0, 2, 3])
    );
    assert_eq!(serial_sgs::solve(&project, Rule::Lft).unwrap().starts, [2, 0, 5, 7]);
}

#[test]
fn the_rules_order_by_their_own_priorities() {
    // Activity 0 precedes 1 and 2; activity 3 is long and precedes nothing.
    let mut builder = Project::builder();
    let durations = [1, 1, 1, 5];
    let ids = durations.map(|duration| builder.add_activity(duration).unwrap());
    builder.add_precedence(ids[0], ids[1], 1).unwrap();
    builder.add_precedence(ids[0], ids[2], 1).unwrap();
    let project = builder.build().unwrap();

    // Latest finishes 4, 5, 5, 5 and latest starts 3, 4, 4, 0.
    assert_eq!(
        serial_sgs::activity_list(&project, Rule::Lft).unwrap(),
        activities(&[0, 1, 2, 3])
    );
    assert_eq!(
        serial_sgs::activity_list(&project, Rule::Lst).unwrap(),
        activities(&[3, 0, 1, 2])
    );
    // Total successors 2, 0, 0, 0 and rank positional weights 3, 1, 1, 5.
    assert_eq!(
        serial_sgs::activity_list(&project, Rule::Mts).unwrap(),
        activities(&[0, 1, 2, 3])
    );
    assert_eq!(
        serial_sgs::activity_list(&project, Rule::Grpw).unwrap(),
        activities(&[3, 0, 1, 2])
    );
}

#[test]
fn every_rule_gives_checked_schedules_on_generated_projects() {
    for seed in 0..40 {
        let project = resource_constrained(&GENERATED, seed).unwrap();
        for rule in Rule::ALL {
            let list = serial_sgs::activity_list(&project, rule).unwrap();
            let schedule = serial_sgs::solve(&project, rule).unwrap();
            check(&project, &schedule);
            assert_eq!(schedule, serial_sgs::decode(&project, &list).unwrap(), "seed {seed}");
        }
    }
}

#[test]
fn with_unlimited_capacities_the_scheme_reaches_the_critical_path_duration() {
    for seed in 0..20 {
        let project = unlimited(&resource_constrained(&GENERATED, seed).unwrap());
        let analysis = cpm::solve(&project).unwrap();
        for rule in Rule::ALL {
            let schedule = serial_sgs::solve(&project, rule).unwrap();
            assert_eq!(schedule.makespan, analysis.duration, "seed {seed}");
            assert_eq!(schedule.starts, analysis.earliest_starts, "seed {seed}");
        }
    }
}

#[test]
fn a_list_that_breaks_a_precedence_is_refused() {
    let project = fixture("rcpsp.project");

    assert_eq!(
        serial_sgs::decode(&project, &activities(&[0, 2, 1, 3])),
        Err(SgsError::ListBreaksPrecedence {
            precedence: PrecedenceId::new(1)
        })
    );
}

#[test]
fn a_list_that_is_not_a_permutation_is_refused() {
    let project = fixture("rcpsp.project");

    assert_eq!(
        serial_sgs::decode(&project, &activities(&[1, 0, 2])),
        Err(SgsError::ListLength { expected: 4, found: 3 })
    );
    assert_eq!(
        serial_sgs::decode(&project, &activities(&[1, 0, 2, 4])),
        Err(SgsError::UnknownActivity(ActivityId::new(4)))
    );
    assert_eq!(
        serial_sgs::decode(&project, &activities(&[1, 0, 1, 3])),
        Err(SgsError::RepeatedActivity(ActivityId::new(1)))
    );
}

#[test]
fn a_maximum_lag_is_refused() {
    let project = fixture("maximum-lag.project");

    let refusal = Err(SgsError::LagBelowDuration {
        precedence: PrecedenceId::new(1),
    });
    assert_eq!(serial_sgs::solve(&project, Rule::Lft), refusal);
    assert_eq!(serial_sgs::decode(&project, &activities(&[0, 1])), refusal);
}

#[test]
fn a_lag_below_the_predecessor_duration_is_refused() {
    let mut builder = Project::builder();
    let first = builder.add_activity(3).unwrap();
    let second = builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 2).unwrap();
    let project = builder.build().unwrap();

    assert_eq!(
        serial_sgs::solve(&project, Rule::Mts),
        Err(SgsError::LagBelowDuration {
            precedence: PrecedenceId::new(0)
        })
    );
}

#[test]
fn a_cycle_of_zero_lags_is_the_critical_path_methods_error() {
    let mut builder = Project::builder();
    let first = builder.add_activity(0).unwrap();
    let second = builder.add_activity(0).unwrap();
    builder.add_precedence(first, second, 0).unwrap();
    builder.add_precedence(second, first, 0).unwrap();
    let project = builder.build().unwrap();

    assert!(matches!(
        serial_sgs::solve(&project, Rule::Grpw),
        Err(SgsError::Cpm(CpmError::Cyclic { .. }))
    ));
}

#[test]
fn a_project_without_activities_has_makespan_zero() {
    let project = Project::builder().build().unwrap();

    let schedule = serial_sgs::solve(&project, Rule::Lft).unwrap();

    assert_eq!(
        schedule,
        SerialSchedule {
            starts: Vec::new(),
            makespan: 0
        }
    );
}
