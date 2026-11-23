mod common;

use std::fs;
use std::path::Path;

use campion_core::{Limits, Solution, SolutionChecker};
use campion_project_scheduling::formats::project as native;
use campion_project_scheduling::generators::{ResourceConstrained, resource_constrained};
use campion_project_scheduling::parallel_sgs::{self, Rule, SgsError, SgsSchedule, Workspace};
use campion_project_scheduling::{ActivityId, PrecedenceId, Project, ResourceId, brute_force, cpm, serial_sgs};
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

fn fixture(name: &str) -> Project {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").join(name);
    native::read(&fs::read(path).unwrap()).unwrap()
}

fn activities(indices: &[usize]) -> Vec<ActivityId> {
    indices.iter().map(|&index| ActivityId::new(index)).collect()
}

fn check(project: &Project, schedule: &SgsSchedule) {
    let solution = Solution::new(schedule.starts.clone(), schedule.makespan).unwrap();
    assert_eq!(project.check(&solution), Ok(()));
}

/// Returns whether `activity` keeps every resource within its capacity when it
/// starts at `start` among the other activities of `starts`, summing the loads
/// time by time.
fn fits_among_others(project: &Project, starts: &[i64], activity: ActivityId, start: i64) -> bool {
    let others = (0..project.activity_count())
        .map(ActivityId::new)
        .filter(|&other| other != activity);
    (start..start + project.duration(activity)).all(|time| {
        (0..project.resource_count()).map(ResourceId::new).all(|resource| {
            let load: i64 = others
                .clone()
                .filter(|&other| {
                    let other_start = starts[other.index()];
                    other_start <= time && time < other_start + project.duration(other)
                })
                .map(|other| project.demand(other, resource))
                .sum();
            load + project.demand(activity, resource) <= project.capacity(resource)
        })
    })
}

#[test]
fn the_lft_rule_gives_the_hand_worked_schedule() {
    // The LFT priorities are 1, 0, then 2 and 3, which tie at latest finish 4.
    let project = fixture("rcpsp.project");

    assert_eq!(
        parallel_sgs::priority_list(&project, Rule::Lft).unwrap(),
        activities(&[1, 0, 2, 3])
    );
    let schedule = parallel_sgs::solve(&project, Rule::Lft).unwrap();
    assert_eq!(schedule.starts, [2, 0, 5, 7]);
    assert_eq!(schedule.makespan, 8);
    check(&project, &schedule);
}

#[test]
fn the_scheme_never_leaves_a_resource_idle_for_a_later_activity() {
    // Activity 2 takes no resource and releases activity 1 at time 1. Under the
    // priorities 2, 1, 0 the serial scheme puts activity 1 at 1 and activity 0
    // after it, while the parallel scheme starts activity 0 at once.
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    let long = builder.add_activity(2).unwrap();
    let short = builder.add_activity(1).unwrap();
    let release = builder.add_activity(1).unwrap();
    builder.set_demand(long, machine, 1).unwrap();
    builder.set_demand(short, machine, 1).unwrap();
    builder.add_precedence(release, short, 1).unwrap();
    let project = builder.build().unwrap();
    let priorities = activities(&[2, 1, 0]);

    let serial = serial_sgs::decode(&project, &priorities).unwrap();
    let mut workspace = Workspace::new();
    workspace.schedule(&project, &priorities).unwrap();

    assert_eq!((serial.starts.as_slice(), serial.makespan), (&[2, 1, 0][..], 4));
    assert_eq!(workspace.starts(), [0, 2, 0]);
    assert_eq!(workspace.makespan(), 3);
}

#[test]
fn every_rule_gives_checked_non_delay_schedules_on_generated_projects() {
    for seed in 0..40 {
        let project = resource_constrained(&GENERATED, seed).unwrap();
        let analysis = cpm::solve(&project).unwrap();
        for rule in Rule::ALL {
            let schedule = parallel_sgs::solve(&project, rule).unwrap();
            check(&project, &schedule);
            for activity in (0..project.activity_count()).map(ActivityId::new) {
                let ready = project
                    .precedences()
                    .iter()
                    .filter(|precedence| precedence.to == activity)
                    .map(|precedence| schedule.starts[precedence.from.index()] + precedence.lag)
                    .fold(0, i64::max);
                let start = schedule.starts[activity.index()];
                assert!(
                    (ready..start).all(|time| !fits_among_others(&project, &schedule.starts, activity, time)),
                    "seed {seed}, {rule:?}: activity {} could start before {start}",
                    activity.index()
                );
            }
            assert!(schedule.makespan >= analysis.duration, "seed {seed}");
        }
    }
}

#[test]
fn no_rule_beats_the_oracle_on_small_projects() {
    for seed in 0..20 {
        let project = resource_constrained(&SMALL, seed).unwrap();
        let report = brute_force::solve(&project, Limits::default()).unwrap();
        let optimum = report.outcome.solution().unwrap().cost();
        for rule in Rule::ALL {
            let schedule = parallel_sgs::solve(&project, rule).unwrap();
            check(&project, &schedule);
            assert!(schedule.makespan >= optimum, "seed {seed}");
        }
    }
}

#[test]
fn with_unlimited_capacities_the_scheme_reaches_the_critical_path_duration() {
    for seed in 0..20 {
        let project = unlimited(&resource_constrained(&GENERATED, seed).unwrap());
        let analysis = cpm::solve(&project).unwrap();
        for rule in Rule::ALL {
            let schedule = parallel_sgs::solve(&project, rule).unwrap();
            assert_eq!(schedule.makespan, analysis.duration, "seed {seed}");
            assert_eq!(schedule.starts, analysis.earliest_starts, "seed {seed}");
        }
    }
}

#[test]
fn a_chain_of_zero_durations_starts_together() {
    // Activities 0 and 1 take no time, so activity 2 may start at 0 too, and
    // its priority puts it before activity 3, which competes for the resource.
    let mut builder = Project::builder();
    let machine = builder.add_resource(1).unwrap();
    let ids = [0, 0, 2, 2].map(|duration| builder.add_activity(duration).unwrap());
    builder.set_demand(ids[2], machine, 1).unwrap();
    builder.set_demand(ids[3], machine, 1).unwrap();
    builder.add_precedence(ids[0], ids[1], 0).unwrap();
    builder.add_precedence(ids[1], ids[2], 0).unwrap();
    let project = builder.build().unwrap();

    let mut workspace = Workspace::new();
    workspace.schedule(&project, &activities(&[2, 1, 0, 3])).unwrap();

    assert_eq!(workspace.starts(), [0, 0, 0, 2]);
}

#[test]
fn a_priority_list_that_is_not_a_permutation_is_refused() {
    let project = fixture("rcpsp.project");
    let mut workspace = Workspace::new();

    assert_eq!(
        workspace.schedule(&project, &activities(&[1, 0, 2])),
        Err(SgsError::ListLength { expected: 4, found: 3 })
    );
    assert_eq!(
        workspace.schedule(&project, &activities(&[1, 0, 2, 4])),
        Err(SgsError::UnknownActivity(ActivityId::new(4)))
    );
    assert_eq!(
        workspace.schedule(&project, &activities(&[1, 0, 1, 3])),
        Err(SgsError::RepeatedActivity(ActivityId::new(1)))
    );
}

#[test]
fn a_maximum_lag_is_refused() {
    let project = fixture("maximum-lag.project");

    assert_eq!(
        parallel_sgs::solve(&project, Rule::Lst),
        Err(SgsError::LagBelowDuration {
            precedence: PrecedenceId::new(1)
        })
    );
}

#[test]
fn a_cycle_of_zero_lags_is_refused() {
    let mut builder = Project::builder();
    let first = builder.add_activity(0).unwrap();
    let second = builder.add_activity(0).unwrap();
    builder.add_activity(1).unwrap();
    builder.add_precedence(first, second, 0).unwrap();
    builder.add_precedence(second, first, 0).unwrap();
    let project = builder.build().unwrap();

    assert!(matches!(
        parallel_sgs::solve(&project, Rule::Mts),
        Err(SgsError::Cpm(cpm::CpmError::Cyclic { .. }))
    ));
    let mut workspace = Workspace::new();
    assert_eq!(
        workspace.schedule(&project, &activities(&[0, 1, 2])),
        Err(SgsError::PrecedenceCycle)
    );
}

#[test]
fn a_project_without_activities_has_makespan_zero() {
    let project = Project::builder().build().unwrap();

    assert_eq!(
        parallel_sgs::solve(&project, Rule::Grpw).unwrap(),
        SgsSchedule {
            starts: Vec::new(),
            makespan: 0
        }
    );
}
