use campion_project_scheduling::{ActivityId, BuildError, Precedence, Project, ResourceId};

#[test]
fn a_built_project_reads_back() {
    let mut builder = Project::builder();
    let pool = builder.add_resource(2).unwrap();
    let machine = builder.add_resource(1).unwrap();
    let setup = builder.add_activity(3).unwrap();
    let milestone = builder.add_activity(0).unwrap();
    let drill = builder.add_activity(2).unwrap();
    builder.set_demand(setup, pool, 1).unwrap();
    builder.set_demand(drill, pool, 1).unwrap();
    builder.set_demand(drill, pool, 2).unwrap();
    builder.set_demand(drill, machine, 1).unwrap();
    builder.set_demand(milestone, machine, 1).unwrap();
    let finish_start = builder.add_precedence(setup, drill, 3).unwrap();
    let negative = builder.add_precedence(setup, milestone, -1).unwrap();
    let maximum = builder.add_maximum_lag(setup, drill, 5).unwrap();
    builder.set_deadline(10).unwrap();
    let project = builder.build().unwrap();

    assert_eq!(project.activity_count(), 3);
    assert_eq!(
        [setup, milestone, drill].map(|activity| project.duration(activity)),
        [3, 0, 2]
    );
    assert_eq!(project.resource_count(), 2);
    assert_eq!(project.capacity(pool), 2);
    assert_eq!(project.capacity(machine), 1);
    assert_eq!(project.demand(setup, pool), 1);
    assert_eq!(project.demand(setup, machine), 0);
    assert_eq!(project.demand(drill, pool), 2);
    assert_eq!(project.demand(milestone, machine), 1);
    assert_eq!(
        project.precedence(finish_start),
        Precedence {
            from: setup,
            to: drill,
            lag: 3
        }
    );
    assert_eq!(project.precedence(negative).lag, -1);
    assert_eq!(
        project.precedence(maximum),
        Precedence {
            from: drill,
            to: setup,
            lag: -5
        }
    );
    assert_eq!(project.precedences().len(), 3);
    assert_eq!(project.deadline(), Some(10));
}

#[test]
fn unknown_activities_are_refused() {
    let mut builder = Project::builder();
    let known = builder.add_activity(1).unwrap();
    let resource = builder.add_resource(1).unwrap();
    let unknown = ActivityId::new(1);
    assert_eq!(
        builder.add_precedence(known, unknown, 0),
        Err(BuildError::UnknownActivity(unknown))
    );
    assert_eq!(
        builder.add_maximum_lag(unknown, known, 0),
        Err(BuildError::UnknownActivity(unknown))
    );
    assert_eq!(
        builder.set_demand(unknown, resource, 1),
        Err(BuildError::UnknownActivity(unknown))
    );
    assert_eq!(
        builder.set_demand(known, ResourceId::new(1), 1),
        Err(BuildError::UnknownResource(ResourceId::new(1)))
    );
}

#[test]
fn negative_durations_are_refused() {
    let mut builder = Project::builder();
    assert_eq!(builder.add_activity(-1), Err(BuildError::NegativeDuration(-1)));
}

#[test]
fn demands_above_capacity_are_refused() {
    let mut builder = Project::builder();
    let activity = builder.add_activity(1).unwrap();
    let resource = builder.add_resource(2).unwrap();
    assert_eq!(
        builder.set_demand(activity, resource, 3),
        Err(BuildError::DemandAboveCapacity {
            activity,
            resource,
            demand: 3,
            capacity: 2
        })
    );
}

#[test]
fn time_sums_that_could_overflow_are_refused() {
    let mut durations = Project::builder();
    durations.add_activity(i64::MAX / 2 + 1).unwrap();
    durations.add_activity(i64::MAX / 2 + 1).unwrap();
    assert_eq!(durations.build(), Err(BuildError::TimeRange));

    let mut lags = Project::builder();
    let first = lags.add_activity(1).unwrap();
    let second = lags.add_activity(0).unwrap();
    lags.add_precedence(first, second, -(i64::MAX - 1)).unwrap();
    assert_eq!(lags.build(), Err(BuildError::TimeRange));

    let mut maximum = Project::builder();
    let first = maximum.add_activity(0).unwrap();
    let second = maximum.add_activity(0).unwrap();
    assert_eq!(
        maximum.add_maximum_lag(first, second, i64::MIN),
        Err(BuildError::TimeRange)
    );
}

#[test]
fn demand_sums_that_could_overflow_are_refused() {
    let mut builder = Project::builder();
    let resource = builder.add_resource(i64::MAX).unwrap();
    for _ in 0..2 {
        let activity = builder.add_activity(1).unwrap();
        builder.set_demand(activity, resource, i64::MAX / 2 + 1).unwrap();
    }
    assert_eq!(builder.build(), Err(BuildError::DemandRange(resource)));
}
